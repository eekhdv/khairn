use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use khairn_domain::{HardwareProfile, InferenceError, LlmEngine, LlmRequest, LlmResponse};

/// Returns the default self-contained GGUF LLM filename for a hardware profile.
pub fn default_gguf_filename(profile: HardwareProfile) -> &'static str {
    match profile {
        HardwareProfile::Lite => "Qwen3-1.7B-Q4_K_M.gguf",
        HardwareProfile::Balanced => "Qwen3.5-4B-Q4_K_M.gguf",
        HardwareProfile::Pro => "Qwen3-8B-Q4_K_M.gguf",
    }
}

/// Discovers a local `llama-completion` binary (preferred for clean non-interactive stdout)
/// or falls back to `llama-cli`.
pub fn find_llama_binary() -> Option<PathBuf> {
    for candidate in [
        "/opt/homebrew/bin/llama-completion",
        "/usr/local/bin/llama-completion",
        "/usr/bin/llama-completion",
        "/opt/homebrew/bin/llama-cli",
        "/usr/local/bin/llama-cli",
        "/usr/bin/llama-cli",
    ] {
        let p = PathBuf::from(candidate);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for name in ["llama-completion", "llama-cli"] {
            for dir in std::env::split_paths(&path_var) {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

fn is_regular_non_symlink(path: &Path) -> bool {
    std::fs::symlink_metadata(path)
        .map(|meta| !meta.file_type().is_symlink() && meta.is_file())
        .unwrap_or(false)
}

/// Prefers the profile-matched `.gguf` file in `models_dir`, falling back to any non-embedding `.gguf`.
pub fn find_gguf_model_for_profile(models_dir: &Path, profile: HardwareProfile) -> Option<PathBuf> {
    let preferred = models_dir.join(default_gguf_filename(profile));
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
        if lower.ends_with(".gguf") && !lower.contains("embed") && !lower.contains("whisper") {
            candidates.push(path);
        }
    }
    candidates.sort();
    candidates.into_iter().next()
}

/// Builds explicit argv arguments for `llama-completion` with ChatML formatting,
/// Qwen3 thinking disabled, and quantized `q4_0` KV cache to reduce memory usage.
pub fn build_llama_args(
    model_path: &Path,
    profile: HardwareProfile,
    request: &LlmRequest,
) -> Vec<String> {
    let gpu_layers = match profile {
        HardwareProfile::Lite => "0",
        HardwareProfile::Balanced => "99",
        HardwareProfile::Pro => "99",
    };

    let mut user_body = String::new();
    if let Some(anchor) = &request.shorthand_anchor {
        user_body.push_str("Anchor: ");
        user_body.push_str(anchor.trim());
        user_body.push_str("\n\n");
    }
    user_body.push_str(request.user_prompt.trim());

    let chatml_prompt = format!(
        "<|im_start|>system\n{}<|im_end|>\n<|im_start|>user\n{}<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n",
        request.system_prompt.trim(),
        user_body,
    );

    vec![
        "-m".to_owned(),
        model_path.to_string_lossy().into_owned(),
        "-ngl".to_owned(),
        gpu_layers.to_owned(),
        "-c".to_owned(),
        "4096".to_owned(),
        "-ctk".to_owned(),
        "q4_0".to_owned(),
        "-ctv".to_owned(),
        "q4_0".to_owned(),
        "-n".to_owned(),
        request.max_tokens.max(16).to_string(),
        "-no-cnv".to_owned(),
        "--no-display-prompt".to_owned(),
        "-p".to_owned(),
        chatml_prompt,
    ]
}

fn strip_think_blocks(raw: &str) -> String {
    let mut out = raw.to_owned();
    while let Some(start) = out.find("<think>") {
        if let Some(rel_end) = out[start..].find("</think>") {
            let end = start + rel_end + "</think>".len();
            out.replace_range(start..end, "");
        } else {
            out.truncate(start);
            break;
        }
    }
    out
}

/// Cleans `llama.cpp` stdout by stripping `<think>` blocks and end-of-text / turn markers.
pub fn parse_llama_cpp_stdout(raw: &str) -> Result<String, InferenceError> {
    let no_think = strip_think_blocks(raw);
    let cleaned = no_think
        .replace("[end of text]", "")
        .replace("<|im_end|>", "")
        .replace("<end_of_turn>", "")
        .replace("<eos>", "");
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        return Err(InferenceError::Failed(
            "llama.cpp produced an empty response".to_owned(),
        ));
    }
    Ok(trimmed.to_owned())
}

/// Local `llama.cpp` subprocess adapter for GGUF models on Metal/Vulkan/CUDA/ROCm/CPU.
#[derive(Debug, Clone)]
pub struct LlamaCppEngine {
    binary_path: PathBuf,
    model_path: PathBuf,
    profile: HardwareProfile,
    model_id: String,
}

impl LlamaCppEngine {
    /// Validates that both local `llama-completion`/`llama-cli` binary and `.gguf` weights exist.
    pub fn new(
        binary_path: PathBuf,
        model_path: PathBuf,
        profile: HardwareProfile,
    ) -> Result<Self, InferenceError> {
        if !binary_path.is_file() {
            return Err(InferenceError::ModelNotInstalled(format!(
                "llama.cpp binary not found: {}",
                binary_path.display()
            )));
        }
        if !model_path.is_file() {
            return Err(InferenceError::ModelNotInstalled(format!(
                "GGUF model not found: {}",
                model_path.display()
            )));
        }
        let model_id = model_path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "llama-cpp-local".to_owned());
        Ok(Self {
            binary_path,
            model_path,
            profile,
            model_id,
        })
    }
}

impl LlmEngine for LlamaCppEngine {
    fn model_id(&self) -> &str {
        &self.model_id
    }

    #[tracing::instrument(skip(self, request), fields(model = %self.model_id, profile = self.profile.as_str()))]
    fn generate(&self, request: &LlmRequest) -> Result<LlmResponse, InferenceError> {
        let args = build_llama_args(&self.model_path, self.profile, request);
        let output = Command::new(&self.binary_path)
            .args(&args)
            .stdin(Stdio::null())
            .output()
            .map_err(|err| InferenceError::Failed(format!("spawn llama.cpp: {err}")))?;

        if !output.status.success() {
            return Err(InferenceError::Failed(format!(
                "llama.cpp exited with status {}",
                output.status
            )));
        }

        let stdout = String::from_utf8(output.stdout)
            .map_err(|err| InferenceError::Failed(format!("decode llama.cpp stdout: {err}")))?;
        let text = parse_llama_cpp_stdout(&stdout)?;
        Ok(LlmResponse {
            text,
            model_id: self.model_id.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use khairn_domain::InferencePriority;

    use super::*;

    #[test]
    fn given_profiles_when_building_llama_args_then_uses_kv_q4_and_disables_thinking() {
        let req = LlmRequest {
            priority: InferencePriority::P2Notes,
            system_prompt: "System".to_owned(),
            user_prompt: "User".to_owned(),
            shorthand_anchor: None,
            max_tokens: 192,
        };
        let lite = build_llama_args(Path::new("/models/qwen3.gguf"), HardwareProfile::Lite, &req);
        let pro = build_llama_args(Path::new("/models/qwen3.gguf"), HardwareProfile::Pro, &req);

        assert!(lite.windows(2).any(|w| w == ["-ngl", "0"]));
        assert!(pro.windows(2).any(|w| w == ["-ngl", "99"]));
        assert!(pro.windows(2).any(|w| w == ["-m", "/models/qwen3.gguf"]));
        assert!(pro.windows(2).any(|w| w == ["-ctk", "q4_0"]));
        assert!(pro.windows(2).any(|w| w == ["-ctv", "q4_0"]));
        assert!(pro.windows(2).any(|w| w == ["-n", "192"]));
        assert!(pro.iter().any(|a| a == "-no-cnv"));
        assert!(pro.iter().any(|a| a.contains("<think>\n\n</think>")));
    }

    #[test]
    fn given_models_dir_when_selected_by_profile_then_prefers_matching_qwen3_gguf() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir failed");
        };
        assert!(std::fs::write(dir.path().join("embedding-model.gguf"), b"emb").is_ok());
        assert!(std::fs::write(dir.path().join("Qwen3-1.7B-Q4_K_M.gguf"), b"1.7b").is_ok());
        assert!(std::fs::write(dir.path().join("Qwen3.5-4B-Q4_K_M.gguf"), b"4b").is_ok());

        let lite = find_gguf_model_for_profile(dir.path(), HardwareProfile::Lite);
        assert_eq!(
            lite.as_deref()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str()),
            Some("Qwen3-1.7B-Q4_K_M.gguf")
        );

        let balanced = find_gguf_model_for_profile(dir.path(), HardwareProfile::Balanced);
        assert_eq!(
            balanced
                .as_deref()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str()),
            Some("Qwen3.5-4B-Q4_K_M.gguf")
        );
    }

    #[test]
    fn given_think_blocks_and_end_markers_when_parsed_then_strips_cleanly() {
        assert_eq!(
            parse_llama_cpp_stdout(
                "<think>internal reasoning</think>\nConfirmed June 15. [end of text]\n"
            ),
            Ok("Confirmed June 15.".to_owned())
        );
        assert_eq!(
            parse_llama_cpp_stdout("Alpha beta<|im_end|>"),
            Ok("Alpha beta".to_owned())
        );
    }

    #[test]
    fn given_missing_gguf_when_constructed_then_returns_model_not_installed() {
        let res = LlamaCppEngine::new(
            PathBuf::from("/nonexistent/llama-completion"),
            PathBuf::from("/nonexistent/model.gguf"),
            HardwareProfile::Balanced,
        );
        assert!(matches!(res, Err(InferenceError::ModelNotInstalled(_))));
    }
}
