#![forbid(unsafe_code)]

pub mod hardware_probe;
pub mod llama_cpp_adapter;
pub mod loopback_guard;
pub mod mock_adapter;
pub mod ollama_loopback_adapter;
pub mod runtime_router;
pub mod scheduler;

pub use hardware_probe::probe_hardware;
pub use llama_cpp_adapter::{build_llama_args, parse_llama_cpp_stdout, LlamaCppEngine};
pub use loopback_guard::{parse_loopback_target, validate_loopback_endpoint, LoopbackTarget};
pub use mock_adapter::{MockEmbeddingEngine, MockLlmEngine};
pub use ollama_loopback_adapter::{
    parse_http_json_body, OllamaLoopbackAdapter, MAX_RESPONSE_BYTES,
};
pub use runtime_router::{
    default_ollama_model, resolve_embedding_engine, resolve_llm_engine, RuntimeStatus,
};
pub use scheduler::{InferenceScheduler, ScheduledJob, SchedulerSnapshot};
