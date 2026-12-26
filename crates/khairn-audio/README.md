# `crates/khairn-audio`

Botless dual-channel audio capture, local recording writer, and replay adapter crate.

- **Responsibility**: Implement `AudioCapturePort` using PipeWire (primary Linux backend, manual Start/Stop in v1: mic = `SelfUser`, sink monitor = `RemoteParticipants`), `module-echo-cancel` awareness, acoustic echo-risk estimation, PulseAudio fallback, pre-allocated lock-free ring buffers, optional local recording writer (enabled by default, stored under `$XDG_DATA_HOME/khairn/recordings/`), and deterministic `WavReplayAudioAdapter` for macOS/CI.
- **Allowed Dependencies**: `khairn-domain`, lock-free ring buffer crates, `#[cfg(target_os = "linux")]` PipeWire/Pulse bindings, WAV decoding/encoding helpers.
- **Forbidden Dependencies**: No LLM/STT/SQLite/Tauri imports; zero heap allocations, mutexes, disk I/O, or logging inside real-time audio callbacks.
- **Files & Naming Convention**: `<backend>_adapter.rs` in `src/`; isolate any C FFI `unsafe` code strictly inside `*_ffi.rs` with `// SAFETY:` comments.
