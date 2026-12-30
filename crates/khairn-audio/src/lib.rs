#![forbid(unsafe_code)]

pub mod call_detector;
pub mod macos_adapter;
pub mod macos_probe;
pub mod mic_meter;
pub mod pipewire_adapter;
pub mod pipewire_probe;
pub mod ring_buffer;
pub mod wav_replay_adapter;
pub mod wav_writer;

use khairn_domain::{AudioCapturePort, AudioError, CaptureMode};

pub use call_detector::{
    is_media_only_client, is_self_audio_client, match_watched_call,
    parse_macos_active_clients_json, parse_pactl_source_outputs, parse_pw_dump_clients,
    MockCallDetector, SystemCallDetector,
};
pub use macos_adapter::{decode_tagged_pcm_frame, MacOsAudioAdapter, MAX_TAGGED_FRAME_BYTES};
pub use macos_probe::{
    find_audio_tap_binary, parse_macos_probe_json, probe_host_audio, probe_macos_audio,
    HostAudioTopology, MacOsAudioTopology,
};
pub use mic_meter::{parse_mic_meter_line, MicLevelProbeHandle};
pub use pipewire_adapter::PipeWireAudioAdapter;
pub use pipewire_probe::{
    parse_pactl_sources, parse_wpctl_status, probe_linux_audio, PipeWireTopology,
};
pub use ring_buffer::{compute_rms, detect_echo_risk, PcmRingBuffer};
pub use wav_replay_adapter::WavReplayAudioAdapter;
pub use wav_writer::{
    promote_staged_recording, remove_staged_recording_safely, safe_recording_path,
    safe_staging_recording_path, WavRecordingWriter,
};

/// Starts live OS-native audio capture (`PipeWire` on Linux, `CoreAudio Tap` on macOS 14.2+).
pub fn start_live_capture(mode: CaptureMode) -> Result<Box<dyn AudioCapturePort>, AudioError> {
    start_live_capture_with_options(mode, true)
}

/// Starts live OS-native audio capture with configurable mid-call device-switch following.
pub fn start_live_capture_with_options(
    mode: CaptureMode,
    follow_device_switches: bool,
) -> Result<Box<dyn AudioCapturePort>, AudioError> {
    if mode == CaptureMode::Replay {
        return Ok(Box::new(WavReplayAudioAdapter::synthetic_demo()));
    }
    #[cfg(target_os = "linux")]
    {
        Ok(Box::new(PipeWireAudioAdapter::start_with_options(
            mode,
            follow_device_switches,
        )?))
    }
    #[cfg(target_os = "macos")]
    {
        Ok(Box::new(MacOsAudioAdapter::start_with_options(
            mode,
            follow_device_switches,
        )?))
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = follow_device_switches;
        Err(AudioError::DeviceUnavailable(
            "live capture supports Linux (PipeWire) and macOS 14.2+ (CoreAudio Tap)".to_owned(),
        ))
    }
}
