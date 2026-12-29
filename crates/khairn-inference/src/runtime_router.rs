use std::path::Path;

use khairn_domain::{EmbeddingEngine, HardwareProfile, InferenceError, LlmEngine, UserSettings};
use serde::{Deserialize, Serialize};

use crate::litert_adapter::{
    default_litert_embedding_filename, default_litert_model_filename, LiteRtEmbeddingEngine,
    LiteRtLmEngine,
};
use crate::llama_cpp_adapter::{find_gguf_model_for_profile, find_llama_binary, LlamaCppEngine};
use crate::mock_adapter::{MockEmbeddingEngine, MockLlmEngine};
use crate::ollama_loopback_adapter::OllamaLoopbackAdapter;
use crate::scheduler::SchedulerSnapshot;

/// Live runtime status reported over `khairn://models/status` (docs/IPC_CONTRACTS.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeStatus {
    pub active_profile: HardwareProfile,
    pub active_backend: String,
    pub stt_ready: bool,
    pub llm_ready: bool,
    pub embedder_ready: bool,
    pub scheduler_depth: usize,
    pub scheduler: SchedulerSnapshot,
}

/// Maps a hardware profile to the default local Gemma 4 model tag for Ollama.
pub fn default_ollama_model(profile: HardwareProfile) -> &'static str {
    match profile {
        HardwareProfile::Lite => "gemma4:e2b",
        HardwareProfile::Balanced => "gemma4:e4b",
        HardwareProfile::Pro => "gemma4:12b",
    }
}

/// Resolves the active `LlmEngine` from user settings (`OllamaLoopbackAdapter` when
/// a strictly-loopback endpoint is configured, otherwise `MockLlmEngine`).
pub fn resolve_llm_engine(settings: &UserSettings) -> Result<Box<dyn LlmEngine>, InferenceError> {
    match settings.loopback_endpoint.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            let model = default_ollama_model(settings.active_profile);
            let adapter = OllamaLoopbackAdapter::new(raw, model, "embeddinggemma", 384)?;
            Ok(Box::new(adapter))
        }
        _ => Ok(Box::new(MockLlmEngine::new())),
    }
}

/// Resolves the active `LlmEngine` checking loopback Ollama, local LiteRT-LM, local `llama.cpp`
/// GGUF, and finally `MockLlmEngine`.
pub fn resolve_llm_engine_with_models_dir(
    settings: &UserSettings,
    models_dir: &Path,
    litert_bin: Option<&Path>,
) -> Result<Box<dyn LlmEngine>, InferenceError> {
    if let Some(raw) = settings.loopback_endpoint.as_deref() {
        if !raw.trim().is_empty() {
            return resolve_llm_engine(settings);
        }
    }
    if let Some(bin) = litert_bin {
        let model_path = models_dir.join(default_litert_model_filename(settings.active_profile));
        if bin.is_file() && model_path.is_file() {
            let engine = LiteRtLmEngine::new(bin.to_path_buf(), model_path, "cpu")?;
            return Ok(Box::new(engine));
        }
    }
    if let (Some(llama_bin), Some(gguf_path)) = (
        find_llama_binary(),
        find_gguf_model_for_profile(models_dir, settings.active_profile),
    ) {
        if let Ok(engine) = LlamaCppEngine::new(llama_bin, gguf_path, settings.active_profile) {
            return Ok(Box::new(engine));
        }
    }
    Ok(Box::new(MockLlmEngine::new()))
}

/// Resolves the active `EmbeddingEngine` from user settings (`OllamaLoopbackAdapter` when
/// a strictly-loopback endpoint is configured, otherwise `MockEmbeddingEngine`).
pub fn resolve_embedding_engine(
    settings: &UserSettings,
) -> Result<Box<dyn EmbeddingEngine>, InferenceError> {
    match settings.loopback_endpoint.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            let model = default_ollama_model(settings.active_profile);
            let adapter = OllamaLoopbackAdapter::new(raw, model, "embeddinggemma", 384)?;
            Ok(Box::new(adapter))
        }
        _ => Ok(Box::new(MockEmbeddingEngine::new())),
    }
}

/// Resolves the active `EmbeddingEngine` with explicit binary overrides for offline testing.
pub fn resolve_embedding_engine_with_bins(
    settings: &UserSettings,
    models_dir: &Path,
    llama_embed_bin: Option<&Path>,
    litert_bin: Option<&Path>,
) -> Result<Box<dyn EmbeddingEngine>, InferenceError> {
    if let Some(raw) = settings.loopback_endpoint.as_deref() {
        if !raw.trim().is_empty() {
            return resolve_embedding_engine(settings);
        }
    }
    if let Some(bin) = llama_embed_bin {
        if let Some(model_path) =
            crate::llama_embedding_adapter::find_embedding_gguf_model(models_dir)
        {
            if bin.is_file() {
                let engine = crate::llama_embedding_adapter::LlamaCppEmbeddingEngine::new(
                    bin.to_path_buf(),
                    model_path,
                    settings.active_profile,
                    crate::llama_embedding_adapter::DEFAULT_EMBEDDING_GGUF_DIM,
                )?;
                return Ok(Box::new(engine));
            }
        }
    }
    if let Some(bin) = litert_bin {
        let model_path = models_dir.join(default_litert_embedding_filename());
        if bin.is_file() && model_path.is_file() {
            let engine = LiteRtEmbeddingEngine::new(bin.to_path_buf(), model_path, 384)?;
            return Ok(Box::new(engine));
        }
    }
    Ok(Box::new(MockEmbeddingEngine::new()))
}

/// Resolves the active `EmbeddingEngine` preferring loopback Ollama (when configured),
/// then native `llama-embedding` + `EmbeddingGemma` GGUF, then `LiteRT-LM`, then mock fallback.
pub fn resolve_embedding_engine_with_models_dir(
    settings: &UserSettings,
    models_dir: &Path,
    litert_bin: Option<&Path>,
) -> Result<Box<dyn EmbeddingEngine>, InferenceError> {
    let llama_bin = crate::llama_embedding_adapter::find_llama_embedding_binary();
    resolve_embedding_engine_with_bins(settings, models_dir, llama_bin.as_deref(), litert_bin)
}

#[cfg(test)]
mod tests {
    use khairn_domain::ThemePreference;

    use super::*;

    #[test]
    fn given_no_endpoint_when_resolved_then_returns_mock_engine() {
        let settings = UserSettings::default();
        let engine = resolve_llm_engine(&settings);
        assert!(engine.is_ok());
        if let Ok(e) = engine {
            assert_eq!(e.model_id(), "mock-gemma-4-local");
        }
    }

    #[test]
    fn given_loopback_endpoint_when_resolved_then_selects_profile_matched_ollama_model() {
        let settings = UserSettings {
            retain_audio_by_default: true,
            theme: ThemePreference::System,
            active_profile: HardwareProfile::Pro,
            loopback_endpoint: Some("http://127.0.0.1:11434".to_owned()),
            stt_language: "auto".to_owned(),
            open_quick_notes_on_record: true,
        };
        let engine = resolve_llm_engine(&settings);
        assert!(engine.is_ok());
        if let Ok(e) = engine {
            assert_eq!(e.model_id(), "gemma4:12b");
        }
    }

    #[test]
    fn given_cloud_endpoint_in_settings_when_resolved_then_rejects() {
        let settings = UserSettings {
            loopback_endpoint: Some("https://api.openai.com".to_owned()),
            ..UserSettings::default()
        };
        assert!(matches!(
            resolve_llm_engine(&settings),
            Err(InferenceError::NonLoopbackEndpointRejected(_))
        ));
        assert!(matches!(
            resolve_embedding_engine(&settings),
            Err(InferenceError::NonLoopbackEndpointRejected(_))
        ));
    }

    #[test]
    fn given_no_endpoint_when_embedding_resolved_then_returns_mock_embedder() {
        let settings = UserSettings::default();
        let embedder = resolve_embedding_engine(&settings);
        assert!(embedder.is_ok());
        if let Ok(e) = embedder {
            assert_eq!(e.model_id(), "mock-embedding-gemma-2");
            assert_eq!(e.dimension(), 384);
        }
    }

    #[test]
    fn given_loopback_endpoint_when_embedding_resolved_then_returns_ollama_embedder() {
        let settings = UserSettings {
            loopback_endpoint: Some("http://127.0.0.1:11434".to_owned()),
            ..UserSettings::default()
        };
        let embedder = resolve_embedding_engine(&settings);
        assert!(embedder.is_ok());
        if let Ok(e) = embedder {
            assert_eq!(e.model_id(), "embeddinggemma");
            assert_eq!(e.dimension(), 384);
        }
    }

    #[test]
    fn given_installed_litert_bundle_when_resolved_with_models_dir_then_selects_litert() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir failed");
        };
        let bin = dir.path().join("litert_runner");
        let llm_model = dir.path().join("gemma-4-e4b-it.litertlm");
        let embed_model = dir.path().join("embeddinggemma-2-300m.litertlm");
        assert!(std::fs::write(&bin, b"stub").is_ok());
        assert!(std::fs::write(&llm_model, b"llm").is_ok());
        assert!(std::fs::write(&embed_model, b"embed").is_ok());

        let settings = UserSettings::default();
        let llm = resolve_llm_engine_with_models_dir(&settings, dir.path(), Some(&bin));
        assert!(matches!(llm, Ok(ref e) if e.model_id() == "gemma-4-e4b-it.litertlm"));

        let embedder = resolve_embedding_engine_with_models_dir(&settings, dir.path(), Some(&bin));
        assert!(matches!(embedder, Ok(ref e) if e.model_id() == "embeddinggemma-2-300m.litertlm"));
    }

    #[test]
    fn given_llama_embedding_and_gguf_when_resolved_then_prefers_llama_over_litert_and_mock() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir failed");
        };
        let llama_bin = dir.path().join("llama-embedding");
        let litert_bin = dir.path().join("litert_runner");
        let gguf_embed = dir.path().join("embeddinggemma-300M-Q8_0.gguf");
        let litert_embed = dir.path().join("embeddinggemma-2-300m.litertlm");
        assert!(std::fs::write(&llama_bin, b"stub").is_ok());
        assert!(std::fs::write(&litert_bin, b"stub").is_ok());
        assert!(std::fs::write(&gguf_embed, b"gguf").is_ok());
        assert!(std::fs::write(&litert_embed, b"litert").is_ok());

        let settings = UserSettings::default();
        let resolved = resolve_embedding_engine_with_bins(
            &settings,
            dir.path(),
            Some(&llama_bin),
            Some(&litert_bin),
        );
        assert!(
            matches!(resolved, Ok(ref e) if e.model_id() == "embeddinggemma-300M-Q8_0" && e.dimension() == 768)
        );

        let loopback = UserSettings {
            loopback_endpoint: Some("http://127.0.0.1:11434".to_owned()),
            ..UserSettings::default()
        };
        let ollama = resolve_embedding_engine_with_bins(
            &loopback,
            dir.path(),
            Some(&llama_bin),
            Some(&litert_bin),
        );
        assert!(matches!(ollama, Ok(ref e) if e.model_id() == "embeddinggemma"));
    }
}
