# `apps/cli` (`khairn-cli`)

Headless CLI for deterministic meeting replay, RAG evaluation, and Linux audio diagnostics.

- **Responsibility**: Provide scriptable commands to probe PipeWire/CoreAudio devices, replay WAV fixtures through STT + note synthesis, test local RAG retrieval/RRF quality, benchmark local STT backends (`bench-stt`), validate loopback guards, and run CI/eval benchmarks without launching WebKitGTK.
- **Allowed Dependencies**: All `crates/khairn-*` crates, CLI argument parser (`clap`), `anyhow` (allowed at binary entrypoint only), `tracing`.
- **Forbidden Dependencies**: Zero Tauri/WebKit/frontend dependencies; zero cloud endpoints.
- **Files & Naming Convention**: `src/main.rs` and `src/commands/<verb>_<noun>.rs` (`snake_case.rs`).
