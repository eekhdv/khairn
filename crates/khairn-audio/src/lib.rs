#![forbid(unsafe_code)]

pub mod pipewire_adapter;
pub mod pipewire_probe;
pub mod ring_buffer;
pub mod wav_replay_adapter;
pub mod wav_writer;

pub use pipewire_adapter::PipeWireAudioAdapter;
pub use pipewire_probe::{
    parse_pactl_sources, parse_wpctl_status, probe_linux_audio, PipeWireTopology,
};
pub use ring_buffer::{compute_rms, detect_echo_risk, PcmRingBuffer};
pub use wav_replay_adapter::WavReplayAudioAdapter;
pub use wav_writer::{safe_recording_path, WavRecordingWriter};
