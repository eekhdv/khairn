#![forbid(unsafe_code)]

pub mod ring_buffer;
pub mod wav_replay_adapter;

pub use ring_buffer::{compute_rms, detect_echo_risk, PcmRingBuffer};
pub use wav_replay_adapter::WavReplayAudioAdapter;
