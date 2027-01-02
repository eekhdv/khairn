use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

use khairn_domain::{
    EmbeddingEngine, HardwareProfile, InferenceError, InstalledModel, LlmEngine, LlmRequest,
    LlmResponse,
};

const FINGERPRINT_SAMPLE_BYTES: usize = 64 * 1024;
const DEFAULT_EMBEDDING_DIM: usize = 384;

pub fn default_litert_model_filename(profile: HardwareProfile) -> &'static str {
    match profile {
        HardwareProfile::Lite => "gemma-4-e2b-it.litertlm",
        HardwareProfile::Balanced => "gemma-4-e4b-it.litertlm",
        HardwareProfile::Pro => "gemma-4-12b-it.litertlm",
    }
}

pub fn default_litert_embedding_filename() -> &'static str {
    "embeddinggemma-2-300m.litertlm"
}

/// Builds explicit argv arguments for the local LiteRT-LM runner with zero shell interpolation.
pub fn build_litert_generate_args(
    model_path: &Path,
    backend: &str,
    request: &LlmRequest,
) -> Vec<String> {
    let mut prompt = String::new();
    prompt.push_str(request.system_prompt.trim());
    if let Some(anchor) = &request.shorthand_anchor {
        prompt.push_str("\n\nAnchor: ");
        prompt.push_str(anchor.trim());
    }
    prompt.push_str("\n\n");
    prompt.push_str(request.user_prompt.trim());

    vec![
        "--model".to_owned(),
        model_path.to_string_lossy().into_owned(),
        "--backend".to_owned(),
        backend.to_owned(),
        "--max-tokens".to_owned(),
        request.max_tokens.max(16).to_string(),
        "--prompt".to_owned(),
        prompt,
    ]
}

/// Builds explicit argv arguments for local EmbeddingGemma 2 inference via LiteRT-LM.
pub fn build_litert_embed_args(model_path: &Path, text: &str) -> Vec<String> {
    vec![
        "--model".to_owned(),
        model_path.to_string_lossy().into_owned(),
        "--mode".to_owned(),
        "embed".to_owned(),
        "--format".to_owned(),
        "json".to_owned(),
        "--input".to_owned(),
        text.to_owned(),
    ]
}

/// Cleans LiteRT-LM CLI stdout by stripping status prefixes and Gemma turn markers.
pub fn parse_litert_stdout(raw: &str) -> Result<String, InferenceError> {
    let cleaned = raw
        .lines()
        .filter(|line| !line.trim_start().starts_with("[LiteRT-LM]"))
        .collect::<Vec<_>>()
        .join("\n")
        .replace("<end_of_turn>", "")
        .replace("<eos>", "");
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        return Err(InferenceError::Failed(
            "LiteRT-LM produced an empty response".to_owned(),
        ));
    }
    Ok(trimmed.to_owned())
}

/// Parses a LiteRT-LM embedding JSON output (`[...]` or `{"embedding":[...]}`) and validates
/// finiteness and dimension equality.
pub fn parse_litert_embedding_json(
    raw: &str,
    expected_dim: usize,
) -> Result<Vec<f32>, InferenceError> {
    let value: serde_json::Value = serde_json::from_str(raw.trim())
        .map_err(|err| InferenceError::Failed(format!("parse LiteRT-LM embedding JSON: {err}")))?;

    let array = if let Some(arr) = value.as_array() {
        arr
    } else if let Some(arr) = value.get("embedding").and_then(serde_json::Value::as_array) {
        arr
    } else {
        return Err(InferenceError::Failed(
            "LiteRT-LM embedding JSON missing vector array".to_owned(),
        ));
    };

    if array.is_empty() {
        return Err(InferenceError::Failed(
            "LiteRT-LM returned an empty embedding vector".to_owned(),
        ));
    }
    if expected_dim > 0 && array.len() != expected_dim {
        return Err(InferenceError::Failed(format!(
            "LiteRT-LM embedding dimension mismatch: expected {expected_dim}, got {}",
            array.len()
        )));
    }

    let mut vector = Vec::with_capacity(array.len());
    for item in array {
        let Some(num) = item.as_f64() else {
            return Err(InferenceError::Failed(
                "LiteRT-LM embedding vector contains non-numeric entry".to_owned(),
            ));
        };
        let f = num as f32;
        if !f.is_finite() {
            return Err(InferenceError::Failed(
                "LiteRT-LM embedding vector contains non-finite value".to_owned(),
            ));
        }
        vector.push(f);
    }

    Ok(vector)
}

/// Local `LiteRT-LM` subprocess adapter for Gemma 4 `.litertlm` bundles.
#[derive(Debug, Clone)]
pub struct LiteRtLmEngine {
    binary_path: PathBuf,
    model_path: PathBuf,
    backend: String,
    model_id: String,
}

impl LiteRtLmEngine {
    pub fn new(
        binary_path: PathBuf,
        model_path: PathBuf,
        backend: &str,
    ) -> Result<Self, InferenceError> {
        if !binary_path.is_file() {
            return Err(InferenceError::ModelNotInstalled(format!(
                "LiteRT-LM binary not found: {}",
                binary_path.display()
            )));
        }
        if !model_path.is_file() {
            return Err(InferenceError::ModelNotInstalled(format!(
                "LiteRT-LM model not found: {}",
                model_path.display()
            )));
        }
        let model_id = model_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "litert-lm-local".to_owned());
        Ok(Self {
            binary_path,
            model_path,
            backend: backend.to_owned(),
            model_id,
        })
    }
}

impl LlmEngine for LiteRtLmEngine {
    fn model_id(&self) -> &str {
        &self.model_id
    }

    #[tracing::instrument(skip(self, request), fields(model = %self.model_id, backend = %self.backend))]
    fn generate(&self, request: &LlmRequest) -> Result<LlmResponse, InferenceError> {
        let args = build_litert_generate_args(&self.model_path, &self.backend, request);
        let output = Command::new(&self.binary_path)
            .args(&args)
            .output()
            .map_err(|err| InferenceError::Failed(format!("spawn LiteRT-LM: {err}")))?;
        if !output.status.success() {
            return Err(InferenceError::Failed(format!(
                "LiteRT-LM exited with status {}",
                output.status
            )));
        }
        let stdout = String::from_utf8(output.stdout)
            .map_err(|err| InferenceError::Failed(format!("decode LiteRT-LM stdout: {err}")))?;
        let text = parse_litert_stdout(&stdout)?;
        Ok(LlmResponse {
            text,
            model_id: self.model_id.clone(),
        })
    }
}

/// Local `LiteRT-LM` embedding adapter for EmbeddingGemma 2 `.litertlm` bundles.
#[derive(Debug, Clone)]
pub struct LiteRtEmbeddingEngine {
    binary_path: PathBuf,
    model_path: PathBuf,
    model_id: String,
    dimension: usize,
}

impl LiteRtEmbeddingEngine {
    pub fn new(
        binary_path: PathBuf,
        model_path: PathBuf,
        dimension: usize,
    ) -> Result<Self, InferenceError> {
        if !binary_path.is_file() {
            return Err(InferenceError::ModelNotInstalled(format!(
                "LiteRT-LM binary not found: {}",
                binary_path.display()
            )));
        }
        if !model_path.is_file() {
            return Err(InferenceError::ModelNotInstalled(format!(
                "LiteRT-LM embedding model not found: {}",
                model_path.display()
            )));
        }
        let model_id = model_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "embeddinggemma-2".to_owned());
        Ok(Self {
            binary_path,
            model_path,
            model_id,
            dimension: dimension.max(DEFAULT_EMBEDDING_DIM),
        })
    }
}

impl EmbeddingEngine for LiteRtEmbeddingEngine {
    fn model_id(&self) -> &str {
        &self.model_id
    }

    fn dimension(&self) -> usize {
        self.dimension
    }

    #[tracing::instrument(skip(self, text), fields(model = %self.model_id, chars = text.len()))]
    fn embed(&self, text: &str) -> Result<Vec<f32>, InferenceError> {
        let args = build_litert_embed_args(&self.model_path, text);
        let output = Command::new(&self.binary_path)
            .args(&args)
            .output()
            .map_err(|err| InferenceError::Failed(format!("spawn LiteRT-LM embedder: {err}")))?;
        if !output.status.success() {
            return Err(InferenceError::Failed(format!(
                "LiteRT-LM embedder exited with status {}",
                output.status
            )));
        }
        let stdout = String::from_utf8(output.stdout).map_err(|err| {
            InferenceError::Failed(format!("decode LiteRT-LM embedder stdout: {err}"))
        })?;
        parse_litert_embedding_json(&stdout, self.dimension)
    }
}

fn fast_blake3_prefix(path: &Path, size_bytes: u64) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(&size_bytes.to_le_bytes());
    if let Ok(mut file) = std::fs::File::open(path) {
        let mut buf = vec![0u8; FINGERPRINT_SAMPLE_BYTES];
        if let Ok(read_len) = file.read(&mut buf) {
            hasher.update(&buf[..read_len]);
        }
    }
    hasher.finalize().to_hex()[..16].to_owned()
}

/// Classifies a local model file into `(runtime, role)` from its filename and extension.
pub fn classify_model(file_name: &str, ext: &str) -> Option<(&'static str, &'static str)> {
    let lower = file_name.to_ascii_lowercase();
    let is_embedding = lower.contains("embed")
        || lower.contains("bge-")
        || lower.contains("nomic-embed")
        || lower.contains("mxbai-embed");
    let is_whisper = lower.contains("whisper") || lower.contains("ggml");
    match ext {
        "litertlm" => {
            let role = if is_embedding { "embedding" } else { "llm" };
            Some(("litert-lm", role))
        }
        "tzf" => Some(("tinyasr", "stt")),
        "onnx" if lower.contains("silero") || lower.contains("vad") => Some(("tinyasr", "vad")),
        "onnx" if lower.contains("wespeaker") || lower.contains("speaker") => {
            Some(("tract-onnx", "diarization"))
        }
        "bin" if lower.contains("tinylid") => Some(("tinyasr", "lid")),
        "gguf" => {
            if is_embedding {
                Some(("llama-cpp", "embedding"))
            } else if lower.contains("whisper") {
                Some(("whisper-cpp", "stt"))
            } else {
                Some(("llama-cpp", "llm"))
            }
        }
        "bin" if is_whisper => Some(("whisper-cpp", "stt")),
        _ => None,
    }
}

fn discover_parakeet_bundle_dir(path: &Path, dir_name: &str) -> Option<InstalledModel> {
    let lower = dir_name.to_ascii_lowercase();
    let has_encoder =
        path.join("encoder.int8.onnx").is_file() || path.join("encoder.onnx").is_file();
    let has_tokens = path.join("tokens.txt").is_file();
    if !lower.starts_with("parakeet-tdt-") && !(has_encoder && has_tokens) {
        return None;
    }
    if !(has_encoder && has_tokens) {
        return None;
    }
    let mut size_bytes = 0u64;
    let mut hasher = blake3::Hasher::new();
    let mut files: Vec<PathBuf> = std::fs::read_dir(path)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            std::fs::symlink_metadata(p)
                .map(|m| !m.file_type().is_symlink() && m.is_file())
                .unwrap_or(false)
        })
        .collect();
    files.sort();
    for file in files {
        if let Ok(meta) = std::fs::symlink_metadata(&file) {
            size_bytes = size_bytes.saturating_add(meta.len());
            if let Some(name) = file.file_name().and_then(|n| n.to_str()) {
                hasher.update(name.as_bytes());
            }
            hasher.update(&meta.len().to_le_bytes());
        }
    }
    Some(InstalledModel {
        id: dir_name.to_owned(),
        runtime: "sherpa-onnx".to_owned(),
        role: "stt".to_owned(),
        path: path.to_string_lossy().into_owned(),
        size_bytes,
        blake3_prefix: hasher.finalize().to_hex()[..16].to_owned(),
    })
}

/// Safely scans `models_dir` (skipping symlinks and hidden files) and returns discovered
/// local model bundles sorted deterministically by filename.
pub fn discover_installed_models(models_dir: &Path) -> Vec<InstalledModel> {
    let Ok(entries) = std::fs::read_dir(models_dir) else {
        return Vec::new();
    };
    let mut models = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        let Some(name_os) = path.file_name() else {
            continue;
        };
        let file_name = name_os.to_string_lossy().into_owned();
        if file_name.starts_with('.') {
            continue;
        }
        if meta.is_dir() {
            if let Some(bundle) = discover_parakeet_bundle_dir(&path, &file_name) {
                models.push(bundle);
            }
            continue;
        }
        if !meta.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .unwrap_or_default();
        let Some((runtime, role)) = classify_model(&file_name, &ext) else {
            continue;
        };
        let size_bytes = meta.len();
        models.push(InstalledModel {
            id: file_name,
            runtime: runtime.to_owned(),
            role: role.to_owned(),
            path: path.to_string_lossy().into_owned(),
            size_bytes,
            blake3_prefix: fast_blake3_prefix(&path, size_bytes),
        });
    }

    models.sort_by(|a, b| a.id.cmp(&b.id));
    models
}

#[cfg(test)]
mod tests {
    use khairn_domain::InferencePriority;

    use super::*;

    #[test]
    fn given_litert_request_when_building_args_then_uses_explicit_argv() {
        let req = LlmRequest {
            priority: InferencePriority::P2Notes,
            system_prompt: "Summarize".to_owned(),
            user_prompt: "Notes".to_owned(),
            shorthand_anchor: Some("launch".to_owned()),
            max_tokens: 128,
        };
        let args = build_litert_generate_args(Path::new("/models/gemma-4.litertlm"), "gpu", &req);
        assert!(args.windows(2).any(|w| w == ["--backend", "gpu"]));
        assert!(args.windows(2).any(|w| w == ["--max-tokens", "128"]));

        let embed_args =
            build_litert_embed_args(Path::new("/models/embed.litertlm"), "hello world");
        assert!(embed_args.windows(2).any(|w| w == ["--mode", "embed"]));
        assert!(embed_args
            .windows(2)
            .any(|w| w == ["--input", "hello world"]));
    }

    #[test]
    fn given_litert_stdout_and_embedding_json_when_parsed_then_validates_cleanly() {
        let cleaned = parse_litert_stdout("[LiteRT-LM] loading...\nGrounded reply.<end_of_turn>");
        assert_eq!(cleaned, Ok("Grounded reply.".to_owned()));

        let vec_ok = parse_litert_embedding_json(r#"{"embedding":[0.5,-0.5,0.25]}"#, 3);
        assert_eq!(vec_ok, Ok(vec![0.5, -0.5, 0.25]));

        let vec_bad_dim = parse_litert_embedding_json("[0.1,0.2]", 3);
        assert!(matches!(vec_bad_dim, Err(InferenceError::Failed(_))));
    }

    #[test]
    fn given_missing_litert_files_when_constructed_then_returns_model_not_installed() {
        assert!(matches!(
            LiteRtLmEngine::new(
                PathBuf::from("/nonexistent/litert_runner"),
                PathBuf::from("/nonexistent/gemma-4-e4b-it.litertlm"),
                "cpu"
            ),
            Err(InferenceError::ModelNotInstalled(_))
        ));
        assert!(matches!(
            LiteRtEmbeddingEngine::new(
                PathBuf::from("/nonexistent/litert_runner"),
                PathBuf::from("/nonexistent/embeddinggemma-2-300m.litertlm"),
                384
            ),
            Err(InferenceError::ModelNotInstalled(_))
        ));
    }

    #[test]
    fn given_models_dir_when_discovered_then_classifies_litert_and_gguf_bundles() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir failed");
        };
        assert!(std::fs::write(dir.path().join("gemma-4-e4b-it.litertlm"), b"litert-data").is_ok());
        assert!(std::fs::write(
            dir.path().join("embeddinggemma-2-300m.litertlm"),
            b"embed-data"
        )
        .is_ok());
        assert!(std::fs::write(dir.path().join("qwen-local.gguf"), b"gguf-data").is_ok());
        assert!(std::fs::write(dir.path().join("ggml-base.bin"), b"whisper-data").is_ok());
        assert!(std::fs::write(dir.path().join("README.md"), b"ignored").is_ok());

        let found = discover_installed_models(dir.path());
        assert_eq!(found.len(), 4);
        assert_eq!(found[0].id, "embeddinggemma-2-300m.litertlm");
        assert_eq!(found[0].runtime, "litert-lm");
        assert_eq!(found[0].role, "embedding");
        assert_eq!(found[1].id, "gemma-4-e4b-it.litertlm");
        assert_eq!(found[1].role, "llm");
        assert_eq!(found[2].id, "ggml-base.bin");
        assert_eq!(found[2].runtime, "whisper-cpp");
        assert_eq!(found[2].role, "stt");
        assert_eq!(found[3].runtime, "llama-cpp");
        assert_eq!(found[3].role, "llm");
        assert_eq!(found[0].blake3_prefix.len(), 16);
    }

    #[test]
    fn given_gguf_embedding_and_whisper_names_when_classified_then_maps_runtime_and_role() {
        assert_eq!(
            classify_model("embeddinggemma-300M-Q8_0.gguf", "gguf"),
            Some(("llama-cpp", "embedding"))
        );
        assert_eq!(
            classify_model("embeddinggemma-2-Q8_0.gguf", "gguf"),
            Some(("llama-cpp", "embedding"))
        );
        assert_eq!(
            classify_model("bge-small-en-v1.5-q8_0.gguf", "gguf"),
            Some(("llama-cpp", "embedding"))
        );
        assert_eq!(
            classify_model("nomic-embed-text-v1.5.Q8_0.gguf", "gguf"),
            Some(("llama-cpp", "embedding"))
        );
        assert_eq!(
            classify_model("mxbai-embed-large-v1.Q8_0.gguf", "gguf"),
            Some(("llama-cpp", "embedding"))
        );
        assert_eq!(
            classify_model("ggml-whisper-tiny.gguf", "gguf"),
            Some(("whisper-cpp", "stt"))
        );
        assert_eq!(
            classify_model("Qwen3-1.7B-Q4_K_M.gguf", "gguf"),
            Some(("llama-cpp", "llm"))
        );
        assert_eq!(
            classify_model("wespeaker_en_voxceleb_resnet34_LM.onnx", "onnx"),
            Some(("tract-onnx", "diarization"))
        );
    }

    #[test]
    fn given_tinyasr_files_and_parakeet_dir_when_discovered_then_classifies_all_stt_runtimes() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir failed");
        };
        assert!(std::fs::write(dir.path().join("en-ru-uk.tzf"), b"tzf").is_ok());
        assert!(std::fs::write(dir.path().join("silero_vad.onnx"), b"vad").is_ok());
        assert!(std::fs::write(dir.path().join("tinylid.bin"), b"lid").is_ok());
        let pk = dir.path().join("parakeet-tdt-0.6b-v3-int8");
        assert!(std::fs::create_dir_all(&pk).is_ok());
        assert!(std::fs::write(pk.join("encoder.int8.onnx"), b"enc").is_ok());
        assert!(std::fs::write(pk.join("tokens.txt"), b"tok").is_ok());

        let found = discover_installed_models(dir.path());
        assert_eq!(found.len(), 4);
        assert_eq!(found[0].id, "en-ru-uk.tzf");
        assert_eq!(found[0].runtime, "tinyasr");
        assert_eq!(found[0].role, "stt");
        assert_eq!(found[1].id, "parakeet-tdt-0.6b-v3-int8");
        assert_eq!(found[1].runtime, "sherpa-onnx");
        assert_eq!(found[1].role, "stt");
        assert_eq!(found[1].size_bytes, 6);
        assert_eq!(found[2].id, "silero_vad.onnx");
        assert_eq!(found[2].runtime, "tinyasr");
        assert_eq!(found[2].role, "vad");
        assert_eq!(found[3].id, "tinylid.bin");
        assert_eq!(found[3].runtime, "tinyasr");
        assert_eq!(found[3].role, "lid");
    }
}
