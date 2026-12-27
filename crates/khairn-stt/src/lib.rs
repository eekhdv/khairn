#![forbid(unsafe_code)]

pub mod mock_engine;
pub mod stabilizer;
pub mod vad_gate;
pub mod whisper_cpp_adapter;

pub use mock_engine::MockSttEngine;
pub use stabilizer::TranscriptStabilizer;
pub use vad_gate::VadGate;
pub use whisper_cpp_adapter::{
    default_whisper_filename, discover_whisper_runtime, discover_whisper_runtime_for_profile,
    find_whisper_model_for_profile, find_whisper_model_in_dir, normalize_pcm_for_stt,
    parse_whisper_stdout, WhisperCppEngine, WhisperRuntimeConfig,
};
