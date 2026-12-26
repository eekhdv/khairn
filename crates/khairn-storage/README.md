# `crates/khairn-storage`

Embedded persistence, migrations, hybrid indexes, recordings metadata, and Linux XDG/Secret Service crate.

- **Responsibility**: Implement `MeetingRepository`, `SettingsRepository`, and `KnowledgeStore` over SQLite (`WAL`, `foreign_keys = ON`, `busy_timeout`), forward-only SQL migrations, `FTS5` lexical index, `sqlite-vec` dense vector table, `embedding_index_meta` (`embedding_model_id` / `embedding_dim`), `document_chunks.modality`, XDG Base Directory resolution (`$XDG_*_HOME/khairn`), and optional `libsecret`/KWallet integration.
- **Allowed Dependencies**: `khairn-domain`, SQLite/`sqlite-vec` bindings, `directories`/XDG helpers, `#[cfg(target_os = "linux")]` secret service crates.
- **Forbidden Dependencies**: No external DB daemons, no PipeWire/LLM/Tauri imports, no string-interpolated SQL queries, no editing applied migrations.
- **Files & Naming Convention**: `<entity>_repo.rs`, `paths.rs`, `secrets.rs` in `src/`; forward-only `migrations/NNNN_short_snake_desc.sql`.
