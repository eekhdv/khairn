#![forbid(unsafe_code)]

pub mod mock_engine;
pub mod stabilizer;
pub mod vad_gate;
pub mod whisper_cpp_adapter;

pub use mock_engine::MockSttEngine;
pub use stabilizer::TranscriptStabilizer;
pub use vad_gate::VadGate;
pub use whisper_cpp_adapter::{
    discover_whisper_runtime, find_whisper_model_in_dir, parse_whisper_stdout, WhisperCppEngine,
    WhisperRuntimeConfig,
};
