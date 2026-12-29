#![forbid(unsafe_code)]

pub mod hardware_probe;
pub mod litert_adapter;
pub mod llama_cpp_adapter;
pub mod llama_embedding_adapter;
pub mod loopback_guard;
pub mod mock_adapter;
pub mod ollama_loopback_adapter;
pub mod runtime_router;
pub mod scheduler;

pub use hardware_probe::{
    detect_gpu_acceleration, parse_proc_meminfo_mb, probe_hardware, recommend_hardware_profile,
};
pub use litert_adapter::{
    build_litert_embed_args, build_litert_generate_args, classify_model,
    default_litert_embedding_filename, default_litert_model_filename, discover_installed_models,
    parse_litert_embedding_json, parse_litert_stdout, LiteRtEmbeddingEngine, LiteRtLmEngine,
};
pub use llama_cpp_adapter::{
    build_llama_args, default_gguf_filename, find_gguf_model_for_profile, find_llama_binary,
    parse_llama_cpp_stdout, LlamaCppEngine,
};
pub use llama_embedding_adapter::{
    build_llama_embedding_args, default_embedding_gguf_filename, find_embedding_gguf_model,
    find_llama_embedding_binary, find_llama_embedding_binary_from, l2_normalize_vector,
    parse_llama_embedding_output, LlamaCppEmbeddingEngine, DEFAULT_EMBEDDING_GGUF_DIM,
    DEFAULT_EMBEDDING_GGUF_FILENAME, EMBEDDING_PROMPT_SEPARATOR,
};
pub use loopback_guard::{parse_loopback_target, validate_loopback_endpoint, LoopbackTarget};
pub use mock_adapter::{MockEmbeddingEngine, MockLlmEngine};
pub use ollama_loopback_adapter::{
    parse_http_json_body, OllamaLoopbackAdapter, MAX_RESPONSE_BYTES,
};
pub use runtime_router::{
    default_ollama_model, resolve_embedding_engine, resolve_embedding_engine_with_bins,
    resolve_embedding_engine_with_models_dir, resolve_llm_engine,
    resolve_llm_engine_with_models_dir, RuntimeStatus,
};
pub use scheduler::{InferenceScheduler, ScheduledJob, SchedulerSnapshot};
