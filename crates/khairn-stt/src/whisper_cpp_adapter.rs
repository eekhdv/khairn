use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use khairn_domain::{
    normalize_stt_language, AudioFrame, HardwareProfile, MeetingId, SegmentId, SttEngine, SttError,
    TranscriptSegment,
};

use crate::vad_gate::VadGate;

/// Resolved local `whisper.cpp` binary and model paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhisperRuntimeConfig {
    pub binary_path: PathBuf,
    pub model_path: PathBuf,
}

/// Returns the preferred Whisper GGML filename for a hardware profile.
pub fn default_whisper_filename(profile: HardwareProfile) -> &'static str {
    match profile {
        HardwareProfile::Lite => "ggml-base.bin",
        HardwareProfile::Balanced => "ggml-large-v3-turbo-q5_0.bin",
        HardwareProfile::Pro => "ggml-large-v3-turbo-q8_0.bin",
    }
}

fn is_regular_non_symlink(path: &Path) -> bool {
    std::fs::symlink_metadata(path)
        .map(|meta| !meta.file_type().is_symlink() && meta.is_file())
        .unwrap_or(false)
}

/// Scans `models_dir` for the first non-symlink Whisper/GGML model file sorted deterministically.
pub fn find_whisper_model_in_dir(models_dir: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(models_dir).ok()?;
    let mut candidates = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !is_regular_non_symlink(&path) {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        let is_model_ext = lower.ends_with(".bin") || lower.ends_with(".gguf");
        if is_model_ext && (lower.contains("whisper") || lower.contains("ggml")) {
            candidates.push(path);
        }
    }
    candidates.sort();
    candidates.into_iter().next()
}

/// Prefers the profile-matched Whisper model file in `models_dir`, falling back to any installed
/// Whisper/GGML model.
pub fn find_whisper_model_for_profile(
    models_dir: &Path,
    profile: HardwareProfile,
) -> Option<PathBuf> {
    let preferred = models_dir.join(default_whisper_filename(profile));
    if is_regular_non_symlink(&preferred) {
        return Some(preferred);
    }
    find_whisper_model_in_dir(models_dir)
}

fn find_whisper_binary() -> Option<PathBuf> {
    for candidate in [
        "/opt/homebrew/bin/whisper-cli",
        "/usr/local/bin/whisper-cli",
        "/usr/bin/whisper-cli",
        "/opt/homebrew/bin/whisper-cpp",
        "/usr/local/bin/whisper-cpp",
    ] {
        let p = PathBuf::from(candidate);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            for name in ["whisper-cli", "whisper-cpp"] {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

/// Auto-discovers a local `whisper.cpp` CLI binary and model inside `models_dir`.
pub fn discover_whisper_runtime(models_dir: &Path) -> Option<WhisperRuntimeConfig> {
    let binary_path = find_whisper_binary()?;
    let model_path = find_whisper_model_in_dir(models_dir)?;
    Some(WhisperRuntimeConfig {
        binary_path,
        model_path,
    })
}

/// Auto-discovers a local `whisper.cpp` CLI binary and prefers the model matching `profile`.
pub fn discover_whisper_runtime_for_profile(
    models_dir: &Path,
    profile: HardwareProfile,
) -> Option<WhisperRuntimeConfig> {
    let binary_path = find_whisper_binary()?;
    let model_path = find_whisper_model_for_profile(models_dir, profile)?;
    Some(WhisperRuntimeConfig {
        binary_path,
        model_path,
    })
}

/// Gently boosts quiet conversational speech toward a healthy peak without amplifying dead silence.
pub fn normalize_pcm_for_stt(samples: &[f32]) -> Vec<f32> {
    if samples.is_empty() {
        return Vec::new();
    }
    let rms = VadGate::rms(samples);
    let peak = samples.iter().map(|s| s.abs()).fold(0.0f32, f32::max);

    if rms < 0.003 || rms > 0.08 || peak <= 1e-4 {
        return samples.to_vec();
    }

    let gain = (0.65 / peak).clamp(1.0, 8.0);
    samples
        .iter()
        .map(|s| (s * gain).clamp(-0.98, 0.98))
        .collect()
}

fn is_stage_direction_hallucination(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return true;
    }
    let is_wrapped_parens = trimmed.starts_with('(') && trimmed.ends_with(')');
    let is_wrapped_brackets = trimmed.starts_with('[') && trimmed.ends_with(']');
    if is_wrapped_parens || is_wrapped_brackets {
        let inner = trimmed[1..trimmed.len() - 1].to_ascii_lowercase();
        const HALLUCINATION_KEYWORDS: &[&str] = &[
            "blank_audio",
            "silence",
            "no audio",
            "no speech",
            "speaking in foreign language",
            "foreign language",
            "music",
            "inaudible",
            "applause",
            "coughing",
            "sighs",
            "sighing",
            "laughter",
            "laughing",
            "background noise",
            "static",
            "cheering",
        ];
        return HALLUCINATION_KEYWORDS.iter().any(|kw| inner.contains(kw));
    }
    false
}

/// Cleans raw `whisper.cpp` stdout and drops blank/silence and stage-direction hallucinations.
pub fn parse_whisper_stdout(raw: &str) -> Option<String> {
    let stripped = raw
        .replace("[BLANK_AUDIO]", " ")
        .replace("(BLANK_AUDIO)", " ");
    let normalized = stripped.split_whitespace().collect::<Vec<_>>().join(" ");
    if is_stage_direction_hallucination(&normalized) {
        return None;
    }
    Some(normalized)
}

/// Local `whisper.cpp` subprocess STT engine (zero network, explicit argv execution).
#[derive(Debug, Clone)]
pub struct WhisperCppEngine {
    binary_path: PathBuf,
    model_path: PathBuf,
    language: String,
}

impl WhisperCppEngine {
    /// Validates that both local binary and local GGML model exist on disk.
    pub fn new(binary_path: PathBuf, model_path: PathBuf) -> Result<Self, SttError> {
        if !binary_path.is_file() {
            return Err(SttError::Unavailable(format!(
                "whisper.cpp binary not found: {}",
                binary_path.display()
            )));
        }
        if !model_path.is_file() {
            return Err(SttError::Unavailable(format!(
                "whisper.cpp model not found: {}",
                model_path.display()
            )));
        }
        Ok(Self {
            binary_path,
            model_path,
            language: "auto".to_owned(),
        })
    }

    /// Sets the Whisper language code (`"auto"`, `"en"`, or `"ru"`).
    pub fn with_language(mut self, language: impl AsRef<str>) -> Self {
        self.language = normalize_stt_language(language.as_ref());
        self
    }

    pub fn language(&self) -> &str {
        &self.language
    }

    /// Builds the explicit argv passed to `whisper-cli`, optionally carrying prior transcript text.
    pub fn build_cli_args_with_prompt(&self, wav_path: &Path, prompt: Option<&str>) -> Vec<String> {
        let mut args = vec![
            "-m".to_owned(),
            self.model_path.to_string_lossy().into_owned(),
            "-f".to_owned(),
            wav_path.to_string_lossy().into_owned(),
            "-l".to_owned(),
            self.language.clone(),
            "-t".to_owned(),
            "4".to_owned(),
            "-sns".to_owned(),
            "-nt".to_owned(),
            "-np".to_owned(),
        ];
        if let Some(raw_prompt) = prompt {
            let trimmed = raw_prompt.trim();
            if !trimmed.is_empty() {
                let tail: String = trimmed
                    .chars()
                    .rev()
                    .take(180)
                    .collect::<String>()
                    .chars()
                    .rev()
                    .collect();
                args.push("--prompt".to_owned());
                args.push(tail.trim_start().to_owned());
            }
        }
        args
    }

    /// Builds the explicit argv passed to `whisper-cli`.
    pub fn build_cli_args(&self, wav_path: &Path) -> Vec<String> {
        self.build_cli_args_with_prompt(wav_path, None)
    }
}

pub(crate) fn write_mono_pcm16_wav(
    file: &mut tempfile::NamedTempFile,
    sample_rate_hz: u32,
    samples: &[f32],
) -> Result<(), SttError> {
    let data_bytes = u32::try_from(samples.len().saturating_mul(2)).unwrap_or(u32::MAX);
    let byte_rate = sample_rate_hz.saturating_mul(2);
    let mut bytes = Vec::with_capacity(44 + samples.len().saturating_mul(2));
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&data_bytes.saturating_add(36).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&sample_rate_hz.to_le_bytes());
    bytes.extend_from_slice(&byte_rate.to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_bytes.to_le_bytes());
    for sample in samples {
        let s16 = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
        bytes.extend_from_slice(&s16.to_le_bytes());
    }
    file.write_all(&bytes)
        .map_err(|err| SttError::Failed(format!("write temp wav: {err}")))
}

impl SttEngine for WhisperCppEngine {
    fn engine_id(&self) -> &str {
        "whisper-cpp"
    }

    #[tracing::instrument(skip(self, frame), fields(meeting_id = %meeting_id, speaker = frame.speaker.as_str(), lang = %self.language))]
    fn transcribe_frame(
        &self,
        meeting_id: &MeetingId,
        frame: &AudioFrame,
    ) -> Result<Option<TranscriptSegment>, SttError> {
        self.transcribe_frame_with_prompt(meeting_id, frame, None)
    }

    #[tracing::instrument(skip(self, frame, prompt), fields(meeting_id = %meeting_id, speaker = frame.speaker.as_str(), lang = %self.language))]
    fn transcribe_frame_with_prompt(
        &self,
        meeting_id: &MeetingId,
        frame: &AudioFrame,
        prompt: Option<&str>,
    ) -> Result<Option<TranscriptSegment>, SttError> {
        let mut temp_wav = tempfile::Builder::new()
            .suffix(".wav")
            .tempfile()
            .map_err(|err| SttError::Failed(format!("create temp wav: {err}")))?;
        let normalized = normalize_pcm_for_stt(&frame.samples);
        write_mono_pcm16_wav(&mut temp_wav, frame.sample_rate_hz, &normalized)?;

        let args = self.build_cli_args_with_prompt(temp_wav.path(), prompt);
        let output = Command::new(&self.binary_path)
            .args(&args)
            .output()
            .map_err(|err| SttError::Failed(format!("spawn whisper.cpp: {err}")))?;

        if !output.status.success() {
            return Err(SttError::Failed(format!(
                "whisper.cpp exited with status {}",
                output.status
            )));
        }

        let stdout = String::from_utf8(output.stdout)
            .map_err(|err| SttError::Failed(format!("decode whisper.cpp stdout: {err}")))?;
        let Some(text) = parse_whisper_stdout(&stdout) else {
            return Ok(None);
        };

        let duration_ms = if frame.sample_rate_hz > 0 {
            i64::try_from(frame.samples.len() as u64 * 1000 / u64::from(frame.sample_rate_hz))
                .unwrap_or(0)
        } else {
            0
        };

        Ok(Some(TranscriptSegment {
            id: SegmentId::new(),
            meeting_id: meeting_id.clone(),
            speaker: frame.speaker,
            text,
            start_ms: frame.start_ms,
            end_ms: frame.start_ms.saturating_add(duration_ms),
            is_final: true,
            speaker_id: None,
            speaker_label: None,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_blank_audio_and_hallucination_markers_when_parsed_then_returns_none() {
        assert_eq!(parse_whisper_stdout("  [BLANK_AUDIO]  \n"), None);
        assert_eq!(parse_whisper_stdout("(silence)\n"), None);
        assert_eq!(parse_whisper_stdout("(speaking in foreign language)"), None);
        assert_eq!(parse_whisper_stdout("[speaking in foreign language]"), None);
        assert_eq!(parse_whisper_stdout("(music)"), None);
        assert_eq!(parse_whisper_stdout("[background noise]"), None);
        assert_eq!(parse_whisper_stdout("(inaudible)"), None);
        assert_eq!(parse_whisper_stdout("   "), None);
    }

    #[test]
    fn given_inline_blank_audio_with_real_speech_when_parsed_then_preserves_speech() {
        assert_eq!(
            parse_whisper_stdout("[BLANK_AUDIO] Keep audio   local \n and calm."),
            Some("Keep audio local and calm.".to_owned())
        );
    }

    #[test]
    fn given_quiet_speech_and_silence_when_normalized_then_boosts_only_speech() {
        let quiet_speech = vec![0.02f32, -0.02, 0.03, -0.03];
        let boosted = normalize_pcm_for_stt(&quiet_speech);
        assert!(boosted[2] > 0.2);
        assert!(boosted[2] <= 0.98);

        let dead_silence = vec![0.0005f32, -0.0005, 0.0, 0.0002];
        let untouched = normalize_pcm_for_stt(&dead_silence);
        assert_eq!(untouched, dead_silence);
    }

    #[test]
    fn given_missing_model_path_when_constructed_then_returns_unavailable() {
        let res = WhisperCppEngine::new(
            PathBuf::from("/nonexistent/whisper-cli"),
            PathBuf::from("/nonexistent/ggml-base.bin"),
        );
        assert!(matches!(res, Err(SttError::Unavailable(_))));
    }

    #[test]
    fn given_models_dir_when_selected_by_profile_then_prefers_matching_whisper_model() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir failed");
        };
        assert!(std::fs::write(dir.path().join("README.md"), b"ignore").is_ok());
        assert!(std::fs::write(dir.path().join("ggml-base.bin"), b"base").is_ok());
        assert!(std::fs::write(dir.path().join("ggml-large-v3-turbo-q5_0.bin"), b"turbo").is_ok());

        let lite = find_whisper_model_for_profile(dir.path(), HardwareProfile::Lite);
        assert_eq!(
            lite.as_deref()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str()),
            Some("ggml-base.bin")
        );

        let balanced = find_whisper_model_for_profile(dir.path(), HardwareProfile::Balanced);
        assert_eq!(
            balanced
                .as_deref()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str()),
            Some("ggml-large-v3-turbo-q5_0.bin")
        );

        let pro_fallback = find_whisper_model_for_profile(dir.path(), HardwareProfile::Pro);
        assert_eq!(
            pro_fallback
                .as_deref()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str()),
            Some("ggml-base.bin")
        );
    }

    #[test]
    fn given_language_override_when_cli_args_built_then_passes_expected_flags() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir failed");
        };
        let bin = dir.path().join("whisper-cli");
        let model = dir.path().join("ggml-base.bin");
        assert!(std::fs::write(&bin, b"stub").is_ok());
        assert!(std::fs::write(&model, b"stub").is_ok());

        let Ok(engine) = WhisperCppEngine::new(bin, model) else {
            panic!("engine init failed");
        };
        let default_args = engine.build_cli_args(Path::new("/tmp/a.wav"));
        assert!(default_args.windows(2).any(|w| w == ["-l", "auto"]));
        assert!(default_args.iter().any(|a| a == "-sns"));

        let ru_engine = engine.with_language("ru");
        let ru_args =
            ru_engine.build_cli_args_with_prompt(Path::new("/tmp/a.wav"), Some("prior sentence"));
        assert!(ru_args.windows(2).any(|w| w == ["-l", "ru"]));
        assert!(ru_args
            .windows(2)
            .any(|w| w == ["--prompt", "prior sentence"]));
    }
}
