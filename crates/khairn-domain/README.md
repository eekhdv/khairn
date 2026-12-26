# `crates/khairn-domain`

Pure core domain crate (innermost hexagon).

- **Responsibility**: Entities, value objects, strongly-typed IDs, layered note AST types, citation structs, `modality` enum (`Text | Image | Slide`), domain errors (`thiserror`), and hexagonal port traits (`AudioCapturePort`, `SttEngine`, `LlmEngine`, `EmbeddingEngine`, `KnowledgeStore`, `MeetingRepository`).
- **Allowed Dependencies**: Pure standard library and serialization/ID helpers (`serde`, `thiserror`, `uuid` behind clean derives).
- **Forbidden Dependencies**: Zero sibling `khairn-*` crates, zero I/O, zero `tokio`, zero SQLite, zero PipeWire/PulseAudio, zero HTTP clients, zero Tauri types.
- **Files & Naming Convention**: `snake_case.rs` in `src/`; port traits in `src/ports/<capability>_port.rs`; `#![forbid(unsafe_code)]`; re-export public surface from `src/lib.rs`.
