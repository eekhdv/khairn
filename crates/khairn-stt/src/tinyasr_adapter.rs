use std::path::{Path, PathBuf};
use std::sync::Arc;

use khairn_domain::{
    normalize_stt_language, AudioFrame, MeetingId, SegmentId, SttEngine, SttError,
    TranscriptSegment,
};

use crate::whisper_cpp_adapter::normalize_pcm_for_stt;

pub const TINYASR_MODEL_FILENAME: &str = "en-ru-uk.tzf";
pub const TINYASR_VAD_FILENAME: &str = "silero_vad.onnx";
pub const TINYASR_LID_FILENAME: &str = "tinylid.bin";

/// Returns the default uncompressed model filenames expected by `tinyasr`.
pub fn default_tinyasr_files() -> (&'static str, &'static str, &'static str) {
    (
        TINYASR_MODEL_FILENAME,
        TINYASR_VAD_FILENAME,
        TINYASR_LID_FILENAME,
    )
}

/// Discovered local `tinyasr` model, Silero VAD, and optional `tinylid` paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TinyAsrRuntimeConfig {
    pub model_path: PathBuf,
    pub vad_path: PathBuf,
    pub lid_path: Option<PathBuf>,
}

fn is_regular_non_symlink(path: &Path) -> bool {
    std::fs::symlink_metadata(path)
        .map(|meta| !meta.file_type().is_symlink() && meta.is_file())
        .unwrap_or(false)
}

/// Scans `models_dir` for non-symlink `tinyasr` files (`en-ru-uk.tzf` or first sorted `*.tzf`,
/// `silero_vad.onnx`, and optional `tinylid.bin`).
pub fn discover_tinyasr_runtime(models_dir: &Path) -> Option<TinyAsrRuntimeConfig> {
    let vad_path = models_dir.join(TINYASR_VAD_FILENAME);
    if !is_regular_non_symlink(&vad_path) {
        return None;
    }

    let preferred_model = models_dir.join(TINYASR_MODEL_FILENAME);
    let model_path = if is_regular_non_symlink(&preferred_model) {
        preferred_model
    } else {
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
            if name.to_ascii_lowercase().ends_with(".tzf") {
                candidates.push(path);
            }
        }
        candidates.sort();
        candidates.into_iter().next()?
    };

    let lid_candidate = models_dir.join(TINYASR_LID_FILENAME);
    let lid_path = is_regular_non_symlink(&lid_candidate).then_some(lid_candidate);

    Some(TinyAsrRuntimeConfig {
        model_path,
        vad_path,
        lid_path,
    })
}

/// Formats `tinyasr::Word` slices respecting `word.join` spacing rules.
pub fn format_tinyasr_words(words: &[tinyasr::Word]) -> String {
    let mut out = String::new();
    for word in words {
        let piece = word.text.trim();
        if piece.is_empty() {
            continue;
        }
        if !out.is_empty() && !word.join {
            out.push(' ');
        }
        out.push_str(piece);
    }
    out.trim().to_owned()
}

/// Linearly resamples mono f32 PCM samples to 16 kHz for `tinyasr`.
pub fn resample_to_16khz(samples: &[f32], from_hz: u32) -> Vec<f32> {
    let target_hz = tinyasr::SAMPLE_RATE;
    if samples.is_empty() || from_hz == 0 || from_hz == target_hz {
        return samples.to_vec();
    }
    let ratio = f64::from(from_hz) / f64::from(target_hz);
    let out_len = ((samples.len() as f64) / ratio).round().max(1.0) as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = (i as f64) * ratio;
        let idx = pos.floor() as usize;
        if idx + 1 >= samples.len() {
            out.push(samples[samples.len() - 1]);
        } else {
            let frac = (pos - idx as f64) as f32;
            let a = samples[idx];
            let b = samples[idx + 1];
            out.push(a + (b - a) * frac);
        }
    }
    out
}

/// In-process pure-Rust `tinyasr` speech-to-text adapter (zero external CLI, zero network).
#[derive(Clone)]
pub struct TinyAsrSttEngine {
    models: Arc<tinyasr::Models>,
    lid: Option<Arc<tinyasr::lid::Model>>,
    language: String,
    beam: usize,
}

impl std::fmt::Debug for TinyAsrSttEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TinyAsrSttEngine")
            .field("language", &self.language)
            .field("beam", &self.beam)
            .field("has_lid", &self.lid.is_some())
            .finish()
    }
}

impl TinyAsrSttEngine {
    pub fn from_config(cfg: &TinyAsrRuntimeConfig, threads: usize) -> Result<Self, SttError> {
        if !is_regular_non_symlink(&cfg.model_path) {
            return Err(SttError::Unavailable(format!(
                "tinyasr model not found: {}",
                cfg.model_path.display()
            )));
        }
        if !is_regular_non_symlink(&cfg.vad_path) {
            return Err(SttError::Unavailable(format!(
                "tinyasr VAD model not found: {}",
                cfg.vad_path.display()
            )));
        }

        let num_threads = threads.max(1);
        let mut models = tinyasr::Models::load_file(&cfg.model_path, &cfg.vad_path)
            .map_err(|err| SttError::Unavailable(format!("load tinyasr models: {err}")))?;
        models.set_threads(num_threads);

        let lid = if let Some(ref lid_path) = cfg.lid_path {
            if !is_regular_non_symlink(lid_path) {
                return Err(SttError::Unavailable(format!(
                    "tinylid model not found: {}",
                    lid_path.display()
                )));
            }
            let lid_bytes = std::fs::read(lid_path)
                .map_err(|err| SttError::Unavailable(format!("read tinylid model: {err}")))?;
            let vad_bytes = std::fs::read(&cfg.vad_path)
                .map_err(|err| SttError::Unavailable(format!("read VAD for tinylid: {err}")))?;
            let mut lid_model = tinyasr::lid::Model::from_bytes(&lid_bytes)
                .map_err(|err| SttError::Unavailable(format!("load tinylid model: {err}")))?;
            lid_model
                .set_vad(&vad_bytes)
                .map_err(|err| SttError::Unavailable(format!("attach VAD to tinylid: {err}")))?;
            lid_model.set_threads(num_threads);
            Some(Arc::new(lid_model))
        } else {
            None
        };

        Ok(Self {
            models: Arc::new(models),
            lid,
            language: "auto".to_owned(),
            beam: tinyasr::DEFAULT_BEAM,
        })
    }

    pub fn with_language(mut self, language: impl AsRef<str>) -> Self {
        self.language = normalize_stt_language(language.as_ref());
        self
    }

    pub fn with_beam(mut self, beam: usize) -> Self {
        self.beam = beam.max(1);
        self
    }

    pub fn language(&self) -> &str {
        &self.language
    }

    pub fn detect_language(&self, samples: &[f32]) -> String {
        self.detect_language_with_prob(samples).0
    }

    /// Detects `"en"` or `"ru"` when configured for `"auto"`, returning `(code, confidence)`.
    pub fn detect_language_with_prob(&self, samples: &[f32]) -> (String, Option<f32>) {
        if self.language != "auto" {
            return (self.language.clone(), None);
        }
        if let Some(ref lid) = self.lid {
            let candidates = ["en", "ru"];
            if let Some((lang, prob)) = lid.detect(samples, &candidates) {
                return (lang, Some(prob));
            }
        }
        ("en".to_owned(), None)
    }

    /// Transcribes a frame and also returns the language selected for decoding.
    #[tracing::instrument(skip(self, frame, prompt), fields(meeting_id = %meeting_id, speaker = frame.speaker.as_str(), lang = %self.language))]
    pub fn transcribe_frame_detailed(
        &self,
        meeting_id: &MeetingId,
        frame: &AudioFrame,
        prompt: Option<&str>,
    ) -> Result<(Option<TranscriptSegment>, String), SttError> {
        if frame.samples.is_empty() {
            return Ok((None, self.language.clone()));
        }
        let resampled = resample_to_16khz(&frame.samples, frame.sample_rate_hz);
        let normalized = normalize_pcm_for_stt(&resampled);
        let lang = self.detect_language(&normalized);

        let mut transcription = tinyasr::Transcription::new(&self.models, &lang, self.beam)
            .map_err(|err| SttError::Failed(format!("init tinyasr transcription: {err}")))?;
        if let Some(ctx) = prompt.map(str::trim).filter(|s| !s.is_empty()) {
            transcription.set_context(&[(ctx, 1.5)], tinyasr::DEFAULT_CONTEXT_SCORE);
        }
        transcription.push(&normalized);
        transcription.finish();

        let mut words = Vec::new();
        for piece in transcription {
            words.extend(piece);
        }
        let text = format_tinyasr_words(&words);
        if text.is_empty() {
            return Ok((None, lang));
        }

        let duration_ms = if frame.sample_rate_hz > 0 {
            i64::try_from(frame.samples.len() as u64 * 1000 / u64::from(frame.sample_rate_hz))
                .unwrap_or(0)
        } else {
            0
        };

        Ok((
            Some(TranscriptSegment {
                id: SegmentId::new(),
                meeting_id: meeting_id.clone(),
                speaker: frame.speaker,
                text,
                start_ms: frame.start_ms,
                end_ms: frame.start_ms.saturating_add(duration_ms),
                is_final: true,
            }),
            lang,
        ))
    }
}

impl SttEngine for TinyAsrSttEngine {
    fn transcribe_frame(
        &self,
        meeting_id: &MeetingId,
        frame: &AudioFrame,
    ) -> Result<Option<TranscriptSegment>, SttError> {
        self.transcribe_frame_with_prompt(meeting_id, frame, None)
    }

    fn transcribe_frame_with_prompt(
        &self,
        meeting_id: &MeetingId,
        frame: &AudioFrame,
        prompt: Option<&str>,
    ) -> Result<Option<TranscriptSegment>, SttError> {
        let (segment, _) = self.transcribe_frame_detailed(meeting_id, frame, prompt)?;
        Ok(segment)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_missing_files_when_initialized_then_returns_unavailable() {
        let cfg = TinyAsrRuntimeConfig {
            model_path: PathBuf::from("/nonexistent/en-ru-uk.tzf"),
            vad_path: PathBuf::from("/nonexistent/silero_vad.onnx"),
            lid_path: Some(PathBuf::from("/nonexistent/tinylid.bin")),
        };
        assert!(matches!(
            TinyAsrSttEngine::from_config(&cfg, 2),
            Err(SttError::Unavailable(_))
        ));
    }

    #[test]
    fn given_models_dir_with_tzf_vad_and_lid_when_discovered_then_ignores_symlinks_and_hidden() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir failed");
        };
        assert!(std::fs::write(dir.path().join(".en-ru-uk.tzf"), b"hidden").is_ok());
        assert!(std::fs::write(dir.path().join(TINYASR_VAD_FILENAME), b"vad").is_ok());
        assert!(discover_tinyasr_runtime(dir.path()).is_none());

        assert!(std::fs::write(dir.path().join(TINYASR_MODEL_FILENAME), b"tzf").is_ok());
        let found = discover_tinyasr_runtime(dir.path());
        assert_eq!(
            found.as_ref().map(|c| c.model_path.as_path()),
            Some(dir.path().join(TINYASR_MODEL_FILENAME).as_path())
        );
        assert_eq!(found.as_ref().and_then(|c| c.lid_path.as_ref()), None);

        assert!(std::fs::write(dir.path().join(TINYASR_LID_FILENAME), b"lid").is_ok());
        let with_lid = discover_tinyasr_runtime(dir.path());
        assert_eq!(
            with_lid.as_ref().and_then(|c| c.lid_path.as_deref()),
            Some(dir.path().join(TINYASR_LID_FILENAME).as_path())
        );

        #[cfg(unix)]
        {
            let Ok(sym_dir) = tempfile::tempdir() else {
                panic!("tempdir failed");
            };
            let _ = std::os::unix::fs::symlink(
                dir.path().join(TINYASR_MODEL_FILENAME),
                sym_dir.path().join(TINYASR_MODEL_FILENAME),
            );
            let _ = std::os::unix::fs::symlink(
                dir.path().join(TINYASR_VAD_FILENAME),
                sym_dir.path().join(TINYASR_VAD_FILENAME),
            );
            assert!(discover_tinyasr_runtime(sym_dir.path()).is_none());
        }
    }

    #[test]
    fn given_words_with_join_flags_when_formatted_then_preserves_spacing() {
        let words = vec![
            tinyasr::Word {
                text: "Hello".to_owned(),
                start: 0.0,
                end: 0.3,
                join: false,
            },
            tinyasr::Word {
                text: "world,".to_owned(),
                start: 0.35,
                end: 0.7,
                join: false,
            },
            tinyasr::Word {
                text: "re".to_owned(),
                start: 0.8,
                end: 0.9,
                join: false,
            },
            tinyasr::Word {
                text: "sync.".to_owned(),
                start: 0.9,
                end: 1.1,
                join: true,
            },
        ];
        assert_eq!(format_tinyasr_words(&words), "Hello world, resync.");
        assert_eq!(format_tinyasr_words(&[]), "");
    }

    #[test]
    fn given_non_16k_samples_when_resampled_then_matches_expected_length() {
        let base = vec![0.25f32; 160];
        assert_eq!(resample_to_16khz(&base, 16_000), base);

        let up = resample_to_16khz(&[0.0, 1.0, 0.0, 1.0], 8_000);
        assert_eq!(up.len(), 8);

        let down = resample_to_16khz(&vec![0.5; 480], 48_000);
        assert_eq!(down.len(), 160);
    }
}
