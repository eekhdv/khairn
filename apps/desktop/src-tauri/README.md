# `apps/desktop/src-tauri`

Thin Tauri v2 IPC bridge and composition root for the **Khairn** desktop application.

- **Responsibility**: Instantiate concrete crate adapters (`PipeWire`/`WavReplay`, `whisper.cpp`/`Mock`, `Mock`/`Ollama`/`llama.cpp`/`LiteRT-LM`, SQLite), manage application state, expose typed Tauri commands (`<domain>_<verb>`), emit `khairn://<domain>/<event>` events, and map errors to the canonical `IpcError` envelope per [`docs/IPC_CONTRACTS.md`](../../../docs/IPC_CONTRACTS.md).
- **Allowed Dependencies**: `tauri`, all `crates/khairn-*` crates, `tokio`, `tracing`.
- **Forbidden Dependencies**: No core business logic, prompt engineering, SQL queries, or audio DSP directly inside command handlers.
- **Files & Naming Convention**: `src/app_state.rs`, `src/events.rs`, `src/ipc_error.rs`, and `src/commands/<domain>.rs` (`snake_case.rs`).
