# `crates/khairn-stt`

Voice Activity Detection (VAD), local speech-to-text adapters, and WER/CER evaluation metrics.

- **Responsibility**: Implement `SttEngine` and `StreamingSttSession` (`P0` priority), in-process pure-Rust `tinyasr` streaming (`TinyAsrSttEngine`, `TinyAsrStreamingSession`, `StreamingSegmentTracker`, `tinylid` language selection, `set_context` biasing), `whisper.cpp` subprocess adapter, optional `Parakeet TDT 0.6B v3` (`sherpa-onnx-offline`) discovery adapter, partial-to-final transcript stabilization, pure-Rust WER/CER metrics (`metrics.rs`), and deterministic `MockSttEngine` for offline tests. (Multi-speaker remote diarization is deferred post-v1.)
- **Allowed Dependencies**: `khairn-domain`, vendored `tinyasr` (`vendor/tinyasr`, Apache-2.0, zero Cargo deps), `serde`/`serde_json`, `tempfile`, `tracing` (with `skip(...)` on raw audio and transcript text).
- **Forbidden Dependencies**: No cloud ASR APIs, no direct PipeWire/SQLite/Tauri imports, no logging of audio buffers or transcript contents.
- **Files & Naming Convention**: `<engine>_adapter.rs`, `vad_gate.rs`, `metrics.rs` in `src/`; `#![forbid(unsafe_code)]`.
