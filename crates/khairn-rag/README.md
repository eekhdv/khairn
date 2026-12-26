# `crates/khairn-rag`

Local knowledge ingestion, chunking, watching, and hybrid retrieval crate.

- **Responsibility**: `inotify` filesystem watching (`notify`), parsers for `PDF`/`DOCX`/`MD`/`TXT`/`HTML`/`.ics` (with `modality` tagging ready for Phase 5 image/slide indexing), BLAKE3 content-addressed chunking, topic-shift gating for ambient Context Cards (`P3`), novelty/cooldown deduplication, and Reciprocal Rank Fusion (RRF) over `FTS5` + `sqlite-vec` hits.
- **Allowed Dependencies**: `khairn-domain`, document parser crates, `blake3`, `notify`, `tracing` (skip raw file text).
- **Forbidden Dependencies**: Zero remote scraping/cloud vector DBs; no concrete SQLite or LLM runtime imports (depend on domain port traits).
- **Files & Naming Convention**: `watcher.rs`, `chunker.rs`, `rrf_ranker.rs`, `context_card_gate.rs`, and `src/parsers/<format>_parser.rs`; `#![forbid(unsafe_code)]`.
