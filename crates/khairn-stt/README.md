# `crates/khairn-stt`

Voice Activity Detection (VAD) and streaming local speech-to-text crate.

- **Responsibility**: Implement `SttEngine` (`P0` priority), VAD segmentation, sliding-window local ASR (`whisper.cpp` adapter), partial-to-final transcript stabilization, and deterministic `MockSttEngine` for offline tests. (Multi-speaker remote diarization is deferred post-v1.)
- **Allowed Dependencies**: `khairn-domain`, VAD/Whisper feature-gated bindings, `tracing` (with `skip(...)` on raw audio and transcript text).
- **Forbidden Dependencies**: No cloud ASR APIs, no direct PipeWire/SQLite/Tauri imports, no logging of audio buffers or transcript contents.
- **Files & Naming Convention**: `<engine>_engine.rs`, `vad_gate.rs` in `src/`; FFI `unsafe` isolated to `*_ffi.rs` with `// SAFETY:` comments.
