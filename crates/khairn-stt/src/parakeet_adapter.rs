use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use khairn_domain::{AudioFrame, MeetingId, SegmentId, SttEngine, SttError, TranscriptSegment};

use crate::whisper_cpp_adapter::{normalize_pcm_for_stt, write_mono_pcm16_wav};

pub const PARAKEET_MODEL_DIR: &str = "parakeet-tdt-0.6b-v3-int8";

/// Resolved `sherpa-onnx-offline` binary and Parakeet TDT 0.6B v3 ONNX model files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParakeetRuntimeConfig {
    pub binary_path: PathBuf,
    pub encoder_path: PathBuf,
    pub decoder_path: PathBuf,
    pub joiner_path: PathBuf,
    pub tokens_path: PathBuf,
}

fn is_regular_non_symlink(path: &Path) -> bool {
    std::fs::symlink_metadata(path)
        .map(|meta| !meta.file_type().is_symlink() && meta.is_file())
        .unwrap_or(false)
}

/// Finds `sherpa-onnx-offline` honoring an explicit env override with no silent fallback.
pub fn find_sherpa_onnx_binary_from(
    env_override: Option<&str>,
    models_dir: &Path,
    fixed_paths: &[&str],
    path_env: Option<&std::ffi::OsStr>,
) -> Option<PathBuf> {
    if let Some(raw) = env_override.map(str::trim).filter(|s| !s.is_empty()) {
        let p = PathBuf::from(raw);
        return p.is_file().then_some(p);
    }

    let local_bin = models_dir.join("bin").join("sherpa-onnx-offline");
    if is_regular_non_symlink(&local_bin) {
        return Some(local_bin);
    }

    for candidate in fixed_paths {
        let p = PathBuf::from(candidate);
        if p.is_file() {
            return Some(p);
        }
    }

    if let Some(path_var) = path_env {
        for dir in std::env::split_paths(path_var) {
            let candidate = dir.join("sherpa-onnx-offline");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    None
}

/// Finds `sherpa-onnx-offline` using `KHAIRN_SHERPA_ONNX_BIN`, `models_dir/bin`, common install
/// locations, and `PATH`.
pub fn find_sherpa_onnx_binary(models_dir: &Path) -> Option<PathBuf> {
    let env_override = std::env::var("KHAIRN_SHERPA_ONNX_BIN").ok();
    find_sherpa_onnx_binary_from(
        env_override.as_deref(),
        models_dir,
        &[
            "/opt/homebrew/bin/sherpa-onnx-offline",
            "/usr/local/bin/sherpa-onnx-offline",
            "/usr/bin/sherpa-onnx-offline",
        ],
        std::env::var_os("PATH").as_deref(),
    )
}

fn resolve_component(dir: &Path, preferred: &str, fallback: &str) -> Option<PathBuf> {
    let p = dir.join(preferred);
    if is_regular_non_symlink(&p) {
        return Some(p);
    }
    let f = dir.join(fallback);
    is_regular_non_symlink(&f).then_some(f)
}

/// Finds the Parakeet TDT 0.6B v3 model directory containing encoder, decoder, joiner, and tokens.
pub fn find_parakeet_model_dir(models_dir: &Path) -> Option<PathBuf> {
    let candidate = models_dir.join(PARAKEET_MODEL_DIR);
    if candidate.is_dir()
        && resolve_component(&candidate, "encoder.int8.onnx", "encoder.onnx").is_some()
        && resolve_component(&candidate, "decoder.int8.onnx", "decoder.onnx").is_some()
        && resolve_component(&candidate, "joiner.int8.onnx", "joiner.onnx").is_some()
        && is_regular_non_symlink(&candidate.join("tokens.txt"))
    {
        return Some(candidate);
    }
    None
}

/// Auto-discovers a local `sherpa-onnx-offline` binary and Parakeet TDT 0.6B v3 ONNX bundle.
pub fn discover_parakeet_runtime(models_dir: &Path) -> Option<ParakeetRuntimeConfig> {
    let binary_path = find_sherpa_onnx_binary(models_dir)?;
    let dir = find_parakeet_model_dir(models_dir)?;
    Some(ParakeetRuntimeConfig {
        binary_path,
        encoder_path: resolve_component(&dir, "encoder.int8.onnx", "encoder.onnx")?,
        decoder_path: resolve_component(&dir, "decoder.int8.onnx", "decoder.onnx")?,
        joiner_path: resolve_component(&dir, "joiner.int8.onnx", "joiner.onnx")?,
        tokens_path: dir.join("tokens.txt"),
    })
}

/// Builds explicit argv passed to `sherpa-onnx-offline` with zero shell interpolation.
pub fn build_parakeet_cli_args(
    cfg: &ParakeetRuntimeConfig,
    provider: &str,
    num_threads: usize,
    wav_paths: &[&Path],
) -> Vec<String> {
    let mut args = vec![
        format!("--tokens={}", cfg.tokens_path.to_string_lossy()),
        format!("--encoder={}", cfg.encoder_path.to_string_lossy()),
        format!("--decoder={}", cfg.decoder_path.to_string_lossy()),
        format!("--joiner={}", cfg.joiner_path.to_string_lossy()),
        "--model-type=nemo_transducer".to_owned(),
        format!("--provider={provider}"),
        format!("--num-threads={}", num_threads.max(1)),
    ];
    for wav in wav_paths {
        args.push(wav.to_string_lossy().into_owned());
    }
    args
}

/// Parses one JSON object per non-empty line from `sherpa-onnx-offline` stdout.
pub fn parse_parakeet_stdout(raw: &str) -> Result<Vec<Option<String>>, SttError> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let value: serde_json::Value = serde_json::from_str(trimmed)
            .map_err(|err| SttError::Failed(format!("parse sherpa-onnx JSON stdout: {err}")))?;
        let text = value
            .get("text")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        out.push(text);
    }
    Ok(out)
}

fn parse_stderr_seconds(stderr: &str, prefix: &str) -> Option<f64> {
    stderr.lines().find_map(|line| {
        let rest = line.trim().strip_prefix(prefix)?;
        let num = rest.split_whitespace().next()?;
        num.parse::<f64>().ok()
    })
}

/// Output returned by a single batched `sherpa-onnx-offline` run.
#[derive(Debug, Clone, PartialEq)]
pub struct ParakeetBatchResult {
    pub transcripts: Vec<Option<String>>,
    pub init_seconds: Option<f64>,
    pub decode_seconds: Option<f64>,
}

/// Local `sherpa-onnx-offline` subprocess adapter for Parakeet TDT 0.6B v3.
#[derive(Debug, Clone)]
pub struct ParakeetSttEngine {
    cfg: ParakeetRuntimeConfig,
    provider: String,
    num_threads: usize,
}

impl ParakeetSttEngine {
    pub fn new(cfg: ParakeetRuntimeConfig) -> Result<Self, SttError> {
        for (label, path) in [
            ("binary", &cfg.binary_path),
            ("encoder", &cfg.encoder_path),
            ("decoder", &cfg.decoder_path),
            ("joiner", &cfg.joiner_path),
            ("tokens", &cfg.tokens_path),
        ] {
            if !path.is_file() {
                return Err(SttError::Unavailable(format!(
                    "sherpa-onnx Parakeet {label} not found: {}",
                    path.display()
                )));
            }
        }
        Ok(Self {
            cfg,
            provider: "cpu".to_owned(),
            num_threads: 4,
        })
    }

    pub fn with_provider(mut self, provider: impl AsRef<str>) -> Self {
        let p = provider.as_ref().trim().to_ascii_lowercase();
        self.provider = if p == "coreml" {
            "coreml".to_owned()
        } else {
            "cpu".to_owned()
        };
        self
    }

    pub fn with_threads(mut self, num_threads: usize) -> Self {
        self.num_threads = num_threads.max(1);
        self
    }

    pub fn provider(&self) -> &str {
        &self.provider
    }

    pub fn config(&self) -> &ParakeetRuntimeConfig {
        &self.cfg
    }

    /// Runs a single `sherpa-onnx-offline` invocation over multiple WAV files, returning
    /// per-file transcripts plus parsed init and decode timings from stderr.
    pub fn transcribe_wav_batch(
        &self,
        wav_paths: &[&Path],
    ) -> Result<ParakeetBatchResult, SttError> {
        if wav_paths.is_empty() {
            return Ok(ParakeetBatchResult {
                transcripts: Vec::new(),
                init_seconds: None,
                decode_seconds: None,
            });
        }
        let args = build_parakeet_cli_args(&self.cfg, &self.provider, self.num_threads, wav_paths);
        let output = Command::new(&self.cfg.binary_path)
            .args(&args)
            .stdin(Stdio::null())
            .output()
            .map_err(|err| SttError::Failed(format!("spawn sherpa-onnx-offline: {err}")))?;

        if !output.status.success() {
            return Err(SttError::Failed(format!(
                "sherpa-onnx-offline exited with status {}",
                output.status
            )));
        }

        let stdout = String::from_utf8(output.stdout)
            .map_err(|err| SttError::Failed(format!("decode sherpa-onnx stdout: {err}")))?;
        let stderr = String::from_utf8_lossy(&output.stderr);
        let transcripts = parse_parakeet_stdout(&stdout)?;
        let init_seconds = parse_stderr_seconds(&stderr, "recognizer created in ");
        let decode_seconds = parse_stderr_seconds(&stderr, "Elapsed seconds: ");
        Ok(ParakeetBatchResult {
            transcripts,
            init_seconds,
            decode_seconds,
        })
    }
}

impl SttEngine for ParakeetSttEngine {
    fn engine_id(&self) -> &str {
        "parakeet-v3"
    }

    #[tracing::instrument(skip(self, frame), fields(meeting_id = %meeting_id, speaker = frame.speaker.as_str(), provider = %self.provider))]
    fn transcribe_frame(
        &self,
        meeting_id: &MeetingId,
        frame: &AudioFrame,
    ) -> Result<Option<TranscriptSegment>, SttError> {
        let mut temp_wav = tempfile::Builder::new()
            .suffix(".wav")
            .tempfile()
            .map_err(|err| SttError::Failed(format!("create temp wav: {err}")))?;
        let normalized = normalize_pcm_for_stt(&frame.samples);
        write_mono_pcm16_wav(&mut temp_wav, frame.sample_rate_hz, &normalized)?;

        let mut batch = self.transcribe_wav_batch(&[temp_wav.path()])?;
        let text = batch.transcripts.pop().flatten();
        let Some(clean) = text else {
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
            text: clean,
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

    fn write_stub_bundle(dir: &Path) -> ParakeetRuntimeConfig {
        let model_dir = dir.join(PARAKEET_MODEL_DIR);
        let bin_dir = dir.join("bin");
        assert!(std::fs::create_dir_all(&model_dir).is_ok());
        assert!(std::fs::create_dir_all(&bin_dir).is_ok());
        let binary_path = bin_dir.join("sherpa-onnx-offline");
        let encoder_path = model_dir.join("encoder.int8.onnx");
        let decoder_path = model_dir.join("decoder.int8.onnx");
        let joiner_path = model_dir.join("joiner.int8.onnx");
        let tokens_path = model_dir.join("tokens.txt");
        for p in [
            &binary_path,
            &encoder_path,
            &decoder_path,
            &joiner_path,
            &tokens_path,
        ] {
            assert!(std::fs::write(p, b"stub").is_ok());
        }
        ParakeetRuntimeConfig {
            binary_path,
            encoder_path,
            decoder_path,
            joiner_path,
            tokens_path,
        }
    }

    #[test]
    fn given_env_override_when_searching_binary_then_never_falls_back() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir failed");
        };
        let _ = write_stub_bundle(dir.path());
        let missing = find_sherpa_onnx_binary_from(
            Some("/nonexistent/sherpa-onnx-offline"),
            dir.path(),
            &[],
            None,
        );
        assert_eq!(missing, None);

        let override_bin = dir.path().join("bin").join("sherpa-onnx-offline");
        let found =
            find_sherpa_onnx_binary_from(override_bin.to_str(), Path::new("/empty"), &[], None);
        assert_eq!(found, Some(override_bin));
    }

    #[test]
    fn given_config_and_wavs_when_building_args_then_sets_nemo_transducer_and_provider() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir failed");
        };
        let cfg = write_stub_bundle(dir.path());
        let w1 = Path::new("/tmp/a.wav");
        let w2 = Path::new("/tmp/b.wav");
        let args = build_parakeet_cli_args(&cfg, "coreml", 4, &[w1, w2]);
        assert!(args.iter().any(|a| a == "--model-type=nemo_transducer"));
        assert!(args.iter().any(|a| a == "--provider=coreml"));
        assert!(args.iter().any(|a| a == "--num-threads=4"));
        assert!(args
            .iter()
            .any(|a| a.starts_with("--encoder=") && a.ends_with("encoder.int8.onnx")));
        assert_eq!(&args[args.len() - 2..], &["/tmp/a.wav", "/tmp/b.wav"]);
    }

    #[test]
    fn given_json_stdout_lines_when_parsed_then_handles_utf8_empty_and_errors() {
        let ok = parse_parakeet_stdout(
            r#"{"text": "  Привет, staging deploy готов. "}
{"text": "   "}
{"text": "Everything looks good."}
"#,
        );
        assert_eq!(
            ok,
            Ok(vec![
                Some("Привет, staging deploy готов.".to_owned()),
                None,
                Some("Everything looks good.".to_owned()),
            ])
        );
        assert!(matches!(
            parse_parakeet_stdout("not-json"),
            Err(SttError::Failed(_))
        ));
    }

    #[cfg(unix)]
    #[test]
    fn given_shell_stub_when_running_batch_and_frame_then_returns_segments_and_timings() {
        use std::os::unix::fs::PermissionsExt;

        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir failed");
        };
        let cfg = write_stub_bundle(dir.path());
        let script = r#"#!/bin/sh
echo "recognizer created in 0.412 s" >&2
echo '{"text":"Привет team!","timestamps":[0.1,0.5]}'
echo '{"text":"All checks pass.","timestamps":[0.0,0.4]}'
echo "Elapsed seconds: 0.250 s" >&2
"#;
        assert!(std::fs::write(&cfg.binary_path, script).is_ok());
        assert!(
            std::fs::set_permissions(&cfg.binary_path, std::fs::Permissions::from_mode(0o755))
                .is_ok()
        );

        let Ok(engine) = ParakeetSttEngine::new(cfg.clone()).map(|e| e.with_threads(4)) else {
            panic!("engine init failed");
        };
        let dummy = dir.path().join("d.wav");
        assert!(std::fs::write(&dummy, b"wav").is_ok());
        let Ok(batch) = engine.transcribe_wav_batch(&[&dummy, &dummy]) else {
            panic!("batch failed");
        };
        assert_eq!(
            batch.transcripts,
            vec![
                Some("Привет team!".to_owned()),
                Some("All checks pass.".to_owned())
            ]
        );
        assert_eq!(batch.init_seconds, Some(0.412));
        assert_eq!(batch.decode_seconds, Some(0.25));

        let frame = AudioFrame {
            speaker: khairn_domain::Speaker::SelfUser,
            sample_rate_hz: 16_000,
            start_ms: 1_200,
            samples: vec![0.1; 1_600],
        };
        let single_script = r#"#!/bin/sh
echo '{"text":"Hello from stub."}'
"#;
        assert!(std::fs::write(&cfg.binary_path, single_script).is_ok());
        let seg = engine.transcribe_frame(&MeetingId::new(), &frame);
        assert!(matches!(
            seg,
            Ok(Some(TranscriptSegment {
                text,
                start_ms: 1_200,
                end_ms: 1_300,
                is_final: true,
                ..
            })) if text == "Hello from stub."
        ));
    }
}
