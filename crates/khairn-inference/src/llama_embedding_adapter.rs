use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use khairn_domain::{EmbeddingEngine, HardwareProfile, InferenceError};

pub const DEFAULT_EMBEDDING_GGUF_FILENAME: &str = "embeddinggemma-300M-Q8_0.gguf";
pub const DEFAULT_EMBEDDING_GGUF_DIM: usize = 768;
pub const EMBEDDING_PROMPT_SEPARATOR: &str = "<#khairn_embd_sep#>";

const MAX_EMBEDDING_INPUT_CHARS: usize = 4_000;

/// Returns the default self-contained GGUF embedding model filename.
pub fn default_embedding_gguf_filename() -> &'static str {
    DEFAULT_EMBEDDING_GGUF_FILENAME
}

/// Discovers a local `llama-embedding` binary checking `KHAIRN_LLAMA_EMBEDDING_BIN`,
/// standard install paths, and `PATH`.
pub fn find_llama_embedding_binary() -> Option<PathBuf> {
    let env_override = std::env::var_os("KHAIRN_LLAMA_EMBEDDING_BIN");
    let path_var = std::env::var_os("PATH");
    let fixed = [
        Path::new("/opt/homebrew/bin/llama-embedding"),
        Path::new("/usr/local/bin/llama-embedding"),
        Path::new("/usr/bin/llama-embedding"),
    ];
    find_llama_embedding_binary_from(env_override.as_deref(), &fixed, path_var.as_deref())
}

fn is_regular_non_symlink(path: &Path) -> bool {
    std::fs::symlink_metadata(path)
        .map(|meta| !meta.file_type().is_symlink() && meta.is_file())
        .unwrap_or(false)
}

/// Pure helper for deterministic `llama-embedding` binary lookup testing.
pub fn find_llama_embedding_binary_from(
    env_override: Option<&OsStr>,
    fixed_candidates: &[&Path],
    path_var: Option<&OsStr>,
) -> Option<PathBuf> {
    if let Some(raw) = env_override {
        let trimmed = raw.to_string_lossy();
        let clean = trimmed.trim();
        if !clean.is_empty() {
            let candidate = PathBuf::from(clean);
            return candidate.is_file().then_some(candidate);
        }
    }
    for candidate in fixed_candidates {
        if candidate.is_file() {
            return Some((*candidate).to_path_buf());
        }
    }
    if let Some(path_val) = path_var {
        for dir in std::env::split_paths(path_val) {
            let candidate = dir.join("llama-embedding");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Finds the preferred `EmbeddingGemma` GGUF model in `models_dir`, falling back
/// deterministically to any non-hidden regular `*embeddinggemma*.gguf` file.
pub fn find_embedding_gguf_model(models_dir: &Path) -> Option<PathBuf> {
    let preferred = models_dir.join(DEFAULT_EMBEDDING_GGUF_FILENAME);
    if is_regular_non_symlink(&preferred) {
        return Some(preferred);
    }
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
        if lower.ends_with(".gguf") && lower.contains("embeddinggemma") {
            candidates.push(path);
        }
    }
    candidates.sort();
    candidates.into_iter().next()
}

fn sanitize_embedding_input(text: &str) -> String {
    let cleaned = text
        .replace('\0', "")
        .replace(EMBEDDING_PROMPT_SEPARATOR, " ");
    let mut chars = cleaned.chars();
    let truncated: String = chars.by_ref().take(MAX_EMBEDDING_INPUT_CHARS).collect();
    truncated
}

/// Builds explicit argv flags for `llama-embedding` with zero shell interpolation.
pub fn build_llama_embedding_args(
    model_path: &Path,
    profile: HardwareProfile,
    text: &str,
) -> Vec<String> {
    let gpu_layers = match profile {
        HardwareProfile::Lite => "0",
        HardwareProfile::Balanced | HardwareProfile::Pro => "99",
    };
    let sanitized = sanitize_embedding_input(text);

    vec![
        "-m".to_owned(),
        model_path.to_string_lossy().into_owned(),
        "-ngl".to_owned(),
        gpu_layers.to_owned(),
        "-c".to_owned(),
        "2048".to_owned(),
        "-b".to_owned(),
        "2048".to_owned(),
        "-ub".to_owned(),
        "2048".to_owned(),
        "--no-warmup".to_owned(),
        "--no-escape".to_owned(),
        "--log-verbosity".to_owned(),
        "0".to_owned(),
        "--embd-normalize".to_owned(),
        "2".to_owned(),
        "--embd-output-format".to_owned(),
        "json".to_owned(),
        "--embd-separator".to_owned(),
        EMBEDDING_PROMPT_SEPARATOR.to_owned(),
        "-p".to_owned(),
        sanitized,
    ]
}

/// L2-normalizes `values` in place using `f64` accumulation; rejects zero-norm or non-finite values.
pub fn l2_normalize_vector(values: &mut [f32]) -> Result<(), InferenceError> {
    if values.is_empty() {
        return Err(InferenceError::Failed(
            "llama-embedding returned an empty embedding vector".to_owned(),
        ));
    }
    let mut norm_sq = 0.0_f64;
    for value in values.iter() {
        if !value.is_finite() {
            return Err(InferenceError::Failed(
                "llama-embedding vector contains non-finite value".to_owned(),
            ));
        }
        let vf = f64::from(*value);
        norm_sq += vf * vf;
    }
    let norm = norm_sq.sqrt();
    if !norm.is_finite() || norm <= f64::EPSILON {
        return Err(InferenceError::Failed(
            "llama-embedding returned a zero-norm vector".to_owned(),
        ));
    }
    for value in values.iter_mut() {
        *value = (f64::from(*value) / norm) as f32;
    }
    Ok(())
}

fn extract_json_slice(raw: &str) -> &str {
    let trimmed = raw.trim();
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        return trimmed;
    }
    let first_obj = trimmed.find('{');
    let first_arr = trimmed.find('[');
    let start = match (first_obj, first_arr) {
        (Some(o), Some(a)) => o.min(a),
        (Some(o), None) => o,
        (None, Some(a)) => a,
        (None, None) => return trimmed,
    };
    &trimmed[start..]
}

fn extract_embedding_array(value: &serde_json::Value) -> Option<&[serde_json::Value]> {
    if let Some(data_arr) = value.get("data").and_then(serde_json::Value::as_array) {
        if let Some(first) = data_arr.first() {
            if let Some(emb) = first.get("embedding").and_then(serde_json::Value::as_array) {
                return Some(emb.as_slice());
            }
        }
    }
    if let Some(emb) = value.get("embedding").and_then(serde_json::Value::as_array) {
        return Some(emb.as_slice());
    }
    if let Some(arr) = value.as_array() {
        if let Some(first_nested) = arr.first().and_then(serde_json::Value::as_array) {
            return Some(first_nested.as_slice());
        }
        return Some(arr.as_slice());
    }
    None
}

/// Parses `llama-embedding` stdout (OpenAI JSON, `{"embedding":[...]}`, or JSON array),
/// validates dimension equality, and returns an L2-normalized vector.
pub fn parse_llama_embedding_output(
    raw: &str,
    expected_dim: usize,
) -> Result<Vec<f32>, InferenceError> {
    let json_text = extract_json_slice(raw);
    let value: serde_json::Value = serde_json::from_str(json_text)
        .map_err(|err| InferenceError::Failed(format!("parse llama-embedding JSON: {err}")))?;

    let Some(array) = extract_embedding_array(&value) else {
        return Err(InferenceError::Failed(
            "llama-embedding JSON output missing embedding array".to_owned(),
        ));
    };
    if array.is_empty() {
        return Err(InferenceError::Failed(
            "llama-embedding returned an empty embedding vector".to_owned(),
        ));
    }
    if expected_dim > 0 && array.len() != expected_dim {
        return Err(InferenceError::DimensionMismatch {
            expected: expected_dim,
            actual: array.len(),
        });
    }

    let mut vector = Vec::with_capacity(array.len());
    for item in array {
        let Some(num) = item.as_f64() else {
            return Err(InferenceError::Failed(
                "llama-embedding vector contains non-numeric entry".to_owned(),
            ));
        };
        let f = num as f32;
        if !f.is_finite() {
            return Err(InferenceError::Failed(
                "llama-embedding vector contains non-finite value".to_owned(),
            ));
        }
        vector.push(f);
    }

    l2_normalize_vector(&mut vector)?;
    Ok(vector)
}

/// Local `llama-embedding` subprocess adapter for `EmbeddingGemma` GGUF models.
#[derive(Debug, Clone)]
pub struct LlamaCppEmbeddingEngine {
    binary_path: PathBuf,
    model_path: PathBuf,
    profile: HardwareProfile,
    model_id: String,
    dimension: usize,
}

impl LlamaCppEmbeddingEngine {
    /// Validates that both local `llama-embedding` binary and `.gguf` weights exist.
    pub fn new(
        binary_path: PathBuf,
        model_path: PathBuf,
        profile: HardwareProfile,
        dimension: usize,
    ) -> Result<Self, InferenceError> {
        if !binary_path.is_file() {
            return Err(InferenceError::ModelNotInstalled(format!(
                "llama-embedding binary not found: {}",
                binary_path.display()
            )));
        }
        if !model_path.is_file() {
            return Err(InferenceError::ModelNotInstalled(format!(
                "embedding GGUF model not found: {}",
                model_path.display()
            )));
        }
        let model_id = model_path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "embeddinggemma-local".to_owned());
        Ok(Self {
            binary_path,
            model_path,
            profile,
            model_id,
            dimension: if dimension == 0 {
                DEFAULT_EMBEDDING_GGUF_DIM
            } else {
                dimension
            },
        })
    }
}

impl EmbeddingEngine for LlamaCppEmbeddingEngine {
    fn model_id(&self) -> &str {
        &self.model_id
    }

    fn dimension(&self) -> usize {
        self.dimension
    }

    #[tracing::instrument(skip(self, text), fields(model = %self.model_id, profile = self.profile.as_str(), chars = text.len()))]
    fn embed(&self, text: &str) -> Result<Vec<f32>, InferenceError> {
        if text.trim().is_empty() {
            return Err(InferenceError::Failed("cannot embed empty text".to_owned()));
        }

        let args = build_llama_embedding_args(&self.model_path, self.profile, text);
        let output = Command::new(&self.binary_path)
            .args(&args)
            .env("LLAMA_ARG_OFFLINE", "1")
            .stdin(Stdio::null())
            .output()
            .map_err(|err| InferenceError::Failed(format!("spawn llama-embedding: {err}")))?;

        if !output.status.success() {
            return Err(InferenceError::Failed(format!(
                "llama-embedding exited with status {}",
                output.status
            )));
        }

        let stdout = String::from_utf8(output.stdout).map_err(|err| {
            InferenceError::Failed(format!("decode llama-embedding stdout: {err}"))
        })?;
        parse_llama_embedding_output(&stdout, self.dimension)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_profiles_and_multiline_text_when_building_args_then_sets_safe_flags_and_sanitizes() {
        let raw = format!(
            "line one\nline two\0with {} sep\n{}",
            EMBEDDING_PROMPT_SEPARATOR,
            "a".repeat(MAX_EMBEDDING_INPUT_CHARS + 50)
        );
        let lite = build_llama_embedding_args(
            Path::new("/models/embeddinggemma-300M-Q8_0.gguf"),
            HardwareProfile::Lite,
            &raw,
        );
        let balanced = build_llama_embedding_args(
            Path::new("/models/embeddinggemma-300M-Q8_0.gguf"),
            HardwareProfile::Balanced,
            "short query",
        );

        assert!(lite.windows(2).any(|w| w == ["-ngl", "0"]));
        assert!(balanced.windows(2).any(|w| w == ["-ngl", "99"]));
        assert!(lite
            .windows(2)
            .any(|w| w == ["-m", "/models/embeddinggemma-300M-Q8_0.gguf"]));
        assert!(lite.windows(2).any(|w| w == ["-c", "2048"]));
        assert!(lite.windows(2).any(|w| w == ["-b", "2048"]));
        assert!(lite.windows(2).any(|w| w == ["-ub", "2048"]));
        assert!(lite.iter().any(|a| a == "--no-warmup"));
        assert!(lite.iter().any(|a| a == "--no-escape"));
        assert!(lite.windows(2).any(|w| w == ["--log-verbosity", "0"]));
        assert!(!lite.iter().any(|a| a == "--log-disable"));
        assert!(lite.windows(2).any(|w| w == ["--embd-normalize", "2"]));
        assert!(lite
            .windows(2)
            .any(|w| w == ["--embd-output-format", "json"]));
        assert!(lite
            .windows(2)
            .any(|w| w == ["--embd-separator", EMBEDDING_PROMPT_SEPARATOR]));

        let prompt_idx = lite.iter().position(|a| a == "-p");
        assert!(prompt_idx.is_some());
        let prompt = &lite[prompt_idx.unwrap_or(0) + 1];
        assert!(!prompt.contains('\0'));
        assert!(!prompt.contains(EMBEDDING_PROMPT_SEPARATOR));
        assert!(prompt.chars().count() <= MAX_EMBEDDING_INPUT_CHARS);
        assert!(prompt.contains("line one\nline two"));
    }

    #[test]
    fn given_openai_and_array_json_outputs_when_parsed_then_returns_unit_vectors() {
        let openai = r#"{"object":"list","data":[{"object":"embedding","embedding":[3.0,4.0]}]}"#;
        let parsed = parse_llama_embedding_output(openai, 2);
        assert!(parsed.is_ok());
        if let Ok(vec) = parsed {
            assert_eq!(vec.len(), 2);
            assert!((vec[0] - 0.6).abs() < 1e-5);
            assert!((vec[1] - 0.8).abs() < 1e-5);
        }

        let flat = "[0.0, 5.0, 0.0]";
        let parsed_flat = parse_llama_embedding_output(flat, 3);
        assert!(parsed_flat.is_ok());
        if let Ok(vec) = parsed_flat {
            assert!((vec[1] - 1.0).abs() < 1e-5);
        }

        let nested = "[[1.0, 0.0, 0.0]]";
        assert!(parse_llama_embedding_output(nested, 3).is_ok());

        let legacy = r#"{"embedding":[1.0, 1.0]}"#;
        let parsed_legacy = parse_llama_embedding_output(legacy, 2);
        assert!(parsed_legacy.is_ok());
        if let Ok(vec) = parsed_legacy {
            let norm: f32 = vec.iter().map(|v| v * v).sum::<f32>().sqrt();
            assert!((norm - 1.0).abs() < 1e-5);
        }
    }

    #[test]
    fn given_prefixed_diagnostic_noise_when_parsed_then_extracts_json_payload() {
        let noisy = "loaded model\n{\"object\":\"list\",\"data\":[{\"embedding\":[0.0,2.0]}]}\n";
        let res = parse_llama_embedding_output(noisy, 2);
        assert_eq!(res, Ok(vec![0.0, 1.0]));
    }

    #[test]
    fn given_bad_dimension_or_zero_norm_when_parsed_then_returns_typed_errors() {
        let bad_dim = parse_llama_embedding_output("[1.0, 2.0]", 3);
        assert_eq!(
            bad_dim,
            Err(InferenceError::DimensionMismatch {
                expected: 3,
                actual: 2,
            })
        );

        let zero = parse_llama_embedding_output("[0.0, 0.0]", 2);
        assert!(matches!(zero, Err(InferenceError::Failed(_))));

        let empty = parse_llama_embedding_output("[]", 0);
        assert!(matches!(empty, Err(InferenceError::Failed(_))));

        let non_numeric = parse_llama_embedding_output(r#"["a", 1.0]"#, 2);
        assert!(matches!(non_numeric, Err(InferenceError::Failed(_))));
    }

    #[test]
    fn given_binary_lookup_sources_when_searched_then_honors_env_override_without_fallback() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir failed");
        };
        let env_bin = dir.path().join("env-llama-embedding");
        let fixed_bin = dir.path().join("fixed-llama-embedding");
        let path_dir = dir.path().join("bin");
        let path_bin = path_dir.join("llama-embedding");
        assert!(std::fs::create_dir_all(&path_dir).is_ok());
        assert!(std::fs::write(&env_bin, b"stub").is_ok());
        assert!(std::fs::write(&fixed_bin, b"stub").is_ok());
        assert!(std::fs::write(&path_bin, b"stub").is_ok());

        let found_env = find_llama_embedding_binary_from(
            Some(env_bin.as_os_str()),
            &[fixed_bin.as_path()],
            Some(path_dir.as_os_str()),
        );
        assert_eq!(found_env, Some(env_bin));

        let missing_override = dir.path().join("does-not-exist");
        let no_fallback = find_llama_embedding_binary_from(
            Some(missing_override.as_os_str()),
            &[fixed_bin.as_path()],
            Some(path_dir.as_os_str()),
        );
        assert_eq!(no_fallback, None);

        let found_fixed = find_llama_embedding_binary_from(
            None,
            &[fixed_bin.as_path()],
            Some(path_dir.as_os_str()),
        );
        assert_eq!(found_fixed, Some(fixed_bin));

        let found_path = find_llama_embedding_binary_from(
            None,
            &[Path::new("/nonexistent/llama-embedding")],
            Some(path_dir.as_os_str()),
        );
        assert_eq!(found_path, Some(path_bin));
    }

    #[test]
    fn given_models_dir_when_finding_embedding_gguf_then_prefers_default_and_skips_symlinks() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir failed");
        };
        let fallback = dir.path().join("embeddinggemma-2-Q8_0.gguf");
        let hidden = dir.path().join(".embeddinggemma-300M-Q8_0.gguf.part");
        let other = dir.path().join("Qwen3-1.7B-Q4_K_M.gguf");
        assert!(std::fs::write(&fallback, b"fb").is_ok());
        assert!(std::fs::write(&hidden, b"part").is_ok());
        assert!(std::fs::write(&other, b"llm").is_ok());

        assert_eq!(find_embedding_gguf_model(dir.path()), Some(fallback));

        let preferred = dir.path().join(DEFAULT_EMBEDDING_GGUF_FILENAME);
        assert!(std::fs::write(&preferred, b"pref").is_ok());
        assert_eq!(find_embedding_gguf_model(dir.path()), Some(preferred));
    }

    #[test]
    fn given_missing_files_when_constructed_then_returns_model_not_installed() {
        let res = LlamaCppEmbeddingEngine::new(
            PathBuf::from("/nonexistent/llama-embedding"),
            PathBuf::from("/nonexistent/embeddinggemma-300M-Q8_0.gguf"),
            HardwareProfile::Balanced,
            DEFAULT_EMBEDDING_GGUF_DIM,
        );
        assert!(matches!(res, Err(InferenceError::ModelNotInstalled(_))));
    }

    #[cfg(unix)]
    #[test]
    fn given_stub_llama_embedding_script_when_embedded_then_normalizes_and_handles_exit_errors() {
        use std::os::unix::fs::PermissionsExt;

        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir failed");
        };
        let model = dir.path().join(DEFAULT_EMBEDDING_GGUF_FILENAME);
        assert!(std::fs::write(&model, b"GGUFstub").is_ok());

        let ok_bin = dir.path().join("llama-embedding-ok");
        assert!(std::fs::write(
            &ok_bin,
            "#!/bin/sh\necho '{\"object\":\"list\",\"data\":[{\"embedding\":[3.0,4.0]}]}'\n"
        )
        .is_ok());
        let mut perms = match std::fs::metadata(&ok_bin) {
            Ok(m) => m.permissions(),
            Err(e) => panic!("metadata failed: {e}"),
        };
        perms.set_mode(0o755);
        assert!(std::fs::set_permissions(&ok_bin, perms).is_ok());

        let Ok(engine) =
            LlamaCppEmbeddingEngine::new(ok_bin, model.clone(), HardwareProfile::Lite, 2)
        else {
            panic!("engine init failed");
        };
        assert_eq!(engine.model_id(), "embeddinggemma-300M-Q8_0");
        assert_eq!(engine.dimension(), 2);
        let embedded = engine.embed("hello\nworld");
        assert!(embedded.is_ok());
        if let Ok(vec) = embedded {
            assert!((vec[0] - 0.6).abs() < 1e-5);
            assert!((vec[1] - 0.8).abs() < 1e-5);
        }
        assert!(matches!(
            engine.embed("   "),
            Err(InferenceError::Failed(_))
        ));

        let fail_bin = dir.path().join("llama-embedding-fail");
        assert!(std::fs::write(&fail_bin, "#!/bin/sh\nexit 2\n").is_ok());
        let mut fail_perms = match std::fs::metadata(&fail_bin) {
            Ok(m) => m.permissions(),
            Err(e) => panic!("metadata failed: {e}"),
        };
        fail_perms.set_mode(0o755);
        assert!(std::fs::set_permissions(&fail_bin, fail_perms).is_ok());

        let Ok(fail_engine) =
            LlamaCppEmbeddingEngine::new(fail_bin, model, HardwareProfile::Lite, 2)
        else {
            panic!("fail engine init failed");
        };
        assert!(matches!(
            fail_engine.embed("hello"),
            Err(InferenceError::Failed(_))
        ));
    }
}
