# `apps/desktop/src-tauri`

Thin Tauri v2 IPC bridge, Auto-Record controller, 3-state system tray, and composition root for Khairn.

- **Responsibility**: Wire concrete `crates/khairn-*` adapters, run the 6-state `AutoRecordStateMachine` on a background metadata poller, manage the 3-state system tray (`Idle`, `Armed`, `Recording`) with hide-to-tray on close, coordinate `quick-notes` and non-focus-stealing `call-toast` companion windows, stage/promote/discard WAV recordings, and expose typed IPC commands and `khairn://` events per [`docs/IPC_CONTRACTS.md`](../../../docs/IPC_CONTRACTS.md).
- **Allowed dependencies**: `tauri` (`tray-icon`), all `crates/khairn-*` crates, `flate2`, `serde`, `serde_json`, `tracing`.
- **Forbidden dependencies**: No SQL queries, prompt templates, or audio DSP inside command handlers.
- **Files and naming**: `src/app_state.rs`, `src/auto_record.rs`, `src/tray.rs`, `src/quick_notes_window.rs`, `src/call_toast_window.rs`, `src/events.rs`, `src/ipc_error.rs`, and `src/commands/<domain>.rs`.
