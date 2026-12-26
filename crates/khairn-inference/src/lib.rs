#![forbid(unsafe_code)]

pub mod hardware_probe;
pub mod loopback_guard;
pub mod mock_adapter;
pub mod scheduler;

pub use hardware_probe::probe_hardware;
pub use loopback_guard::validate_loopback_endpoint;
pub use mock_adapter::{MockEmbeddingEngine, MockLlmEngine};
pub use scheduler::{InferenceScheduler, ScheduledJob};
