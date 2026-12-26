# `tests/integration`

Cross-crate end-to-end integration tests running completely offline.

- **Responsibility**: Verify multi-crate pipelines end-to-end: `WavReplayAudioAdapter` -> `MockSttEngine` -> `khairn-storage` -> `khairn-notes` (verifying zero Layer 0 mutation) -> `khairn-rag` (verifying grounded citations and RRF ranking) -> `loopback_guard` rejection.
- **Allowed Dependencies**: All `crates/khairn-*` crates and synthetic fixtures in `tests/fixtures/`.
- **Forbidden Dependencies**: No live microphone, no GPU requirement, no internet access, no installed real model weights required for default CI runs.
- **Files & Naming Convention**: `<flow>_test.rs` (`snake_case.rs`), test functions named `given_<context>_when_<action>_then_<outcome>`.
