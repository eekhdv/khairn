use std::path::{Path, PathBuf};
use std::process::Command;

use khairn_domain::{HardwareProfile, InferenceError, LlmEngine, LlmRequest, LlmResponse};

/// Builds explicit argv arguments for `llama-cli` without any shell interpolation.
pub fn build_llama_args(
    model_path: &Path,
    profile: HardwareProfile,
    request: &LlmRequest,
) -> Vec<String> {
    let gpu_layers = match profile {
        HardwareProfile::Lite => "0",
        HardwareProfile::Balanced => "24",
        HardwareProfile::Pro => "99",
    };

    let mut prompt = String::new();
    prompt.push_str(request.system_prompt.trim());
    if let Some(anchor) = &request.shorthand_anchor {
        prompt.push_str("\n\nAnchor: ");
        prompt.push_str(anchor.trim());
    }
    prompt.push_str("\n\n");
    prompt.push_str(request.user_prompt.trim());

    vec![
        "-m".to_owned(),
        model_path.to_string_lossy().into_owned(),
        "-ngl".to_owned(),
        gpu_layers.to_owned(),
        "-n".to_owned(),
        request.max_tokens.max(16).to_string(),
        "--no-display-prompt".to_owned(),
        "-p".to_owned(),
        prompt,
    ]
}

/// Cleans `llama.cpp` stdout by trimming end-of-text / turn markers.
pub fn parse_llama_cpp_stdout(raw: &str) -> Result<String, InferenceError> {
    let cleaned = raw
        .replace("[end of text]", "")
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

/// Local `llama.cpp` subprocess adapter for GGUF models on Vulkan/CUDA/ROCm/CPU.
#[derive(Debug, Clone)]
pub struct LlamaCppEngine {
    binary_path: PathBuf,
    model_path: PathBuf,
    profile: HardwareProfile,
    model_id: String,
}

impl LlamaCppEngine {
    /// Validates that both local `llama-cli` binary and `.gguf` weights exist on disk.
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
    fn given_profiles_when_building_llama_args_then_tunes_gpu_layers_and_uses_explicit_argv() {
        let req = LlmRequest {
            priority: InferencePriority::P2Notes,
            system_prompt: "System".to_owned(),
            user_prompt: "User".to_owned(),
            shorthand_anchor: None,
            max_tokens: 192,
        };
        let lite = build_llama_args(Path::new("/models/gemma.gguf"), HardwareProfile::Lite, &req);
        let pro = build_llama_args(Path::new("/models/gemma.gguf"), HardwareProfile::Pro, &req);

        assert!(lite.windows(2).any(|w| w == ["-ngl", "0"]));
        assert!(pro.windows(2).any(|w| w == ["-ngl", "99"]));
        assert!(pro.windows(2).any(|w| w == ["-m", "/models/gemma.gguf"]));
        assert!(pro.windows(2).any(|w| w == ["-n", "192"]));
    }

    #[test]
    fn given_end_markers_when_parsed_then_strips_eos_tokens() {
        assert_eq!(
            parse_llama_cpp_stdout("Confirmed June 15. [end of text]\n"),
            Ok("Confirmed June 15.".to_owned())
        );
        assert_eq!(
            parse_llama_cpp_stdout("Alpha beta<end_of_turn>"),
            Ok("Alpha beta".to_owned())
        );
    }

    #[test]
    fn given_missing_gguf_when_constructed_then_returns_model_not_installed() {
        let res = LlamaCppEngine::new(
            PathBuf::from("/nonexistent/llama-cli"),
            PathBuf::from("/nonexistent/model.gguf"),
            HardwareProfile::Balanced,
        );
        assert!(matches!(res, Err(InferenceError::ModelNotInstalled(_))));
    }
}
