# `crates/khairn-audio`

Botless dual-channel audio capture, metadata call detection, live microphone probe, and staged WAV recording writer.

- **Responsibility**: Implement `AudioCapturePort` (PipeWire on Linux, CoreAudio Process Tap on macOS 14.2+, `WavReplayAudioAdapter` for offline tests), `CallDetectorPort` (`SystemCallDetector` inspecting PipeWire `pw-dump`/`pactl` and CoreAudio HAL `kAudioHardwarePropertyProcessObjectList` metadata with zero idle audio capture, plus `MockCallDetector`), `MicLevelProbeHandle` (active strictly while `Settings` is open), mid-call device-switch following, and staged `.wav.part` writing with atomic promotion and contained discard cleanup.
- **Allowed dependencies**: `khairn-domain`, `serde`, `serde_json`, WAV helpers, and OS subprocess adapters (`#[cfg(target_os = ...)]`).
- **Forbidden dependencies**: No LLM, STT, SQLite, or Tauri imports. Real-time audio callbacks perform zero heap allocations, mutex locks, disk I/O, or logging.
- **Files and naming**: `<backend>_adapter.rs`, `call_detector.rs`, `mic_meter.rs`, `wav_writer.rs`, and `macos/khairn_audio_tap.swift`.
