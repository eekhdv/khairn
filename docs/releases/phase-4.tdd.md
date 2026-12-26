# Phase 4 TDD & Verification Report (`khairn`)

**Date**: 2026-12-26
**Scope**: Local RAG pipeline (multi-format parsers, safe directory scanner & change tracker, SQLite migration `0002` + dense cosine vector store, `ContextCardRepository`, semantic `MockEmbeddingEngine`, hybrid RRF + relevance pruning/reranking, proactive `ContextCardGate`, strictly grounded Q&A, Tauri v2 IPC + CLI `rag-demo`, desktop UI, and golden offline RAG evaluation suite).

---

## 1. TDD Evidence (RED → GREEN → Refactor)

1. **`crates/khairn-storage` (`0002_chunk_embeddings_and_indexes.sql`, `knowledge_repo.rs`, `context_card_repo.rs`)**:
   - **RED**: Added unit tests for idempotent file migrations, cosine vector ranking & model/dimension filtering, `prune_stale_chunks` across table + `FTS5` + embeddings, punctuation-only `FTS5` query safety, and transactional `ContextCardRepository` save/pin/dismiss/not-found. Failed to compile as expected (`E0046` missing trait methods, `E0061` shadowed `set_embedding_index_meta`, `E0599` missing `ContextCardRepository`).
   - **GREEN**: Added forward-only migration `0002`, `schema_migrations` version table, safe little-endian `f32` vector BLOB codec (`as_chunks::<4>()`, zero `unsafe`), transactional writes, FTS5 token sanitizer, and `ContextCardRepository`. All **10/10** storage tests pass.
2. **`crates/khairn-inference` (`mock_adapter.rs`, `runtime_router.rs`)**:
   - **RED**: Added `given_related_and_unrelated_texts_when_embedded_then_cosine_separates_them`; failed with `dot(&doc, &related) > 0.35` assertion under pure-random BLAKE3 XOF bytes.
   - **GREEN**: Upgraded `MockEmbeddingEngine` to deterministic token + character-trigram feature-hashed L2-normalized 384-d vectors and added `resolve_embedding_engine`. All **21/21** inference tests pass.
3. **`crates/khairn-rag` (parsers, `watcher.rs`, `indexer.rs`, `retriever.rs`, `context_card_gate.rs`, `qa_engine.rs`)**:
   - **RED/Fix**: `ics_parser` test caught compiler whitespace stripping on multiline string continuation; switched fixture to `concat!` with RFC 5545 folded line. Fixed `clippy::while-let-on-iterator` in `pdf_parser.rs`. All **8/8** RAG unit tests pass.
4. **Golden Offline RAG Evaluation (`tests/integration/rag_eval_test.rs`)**:
   - Synthetic public corpus under `tests/fixtures/rag-golden/` (`.md`, `.html` with `<script>`/`<style>` noise, `.ics` RFC 5545 `VEVENT`, `.txt`).
   - Verified idempotent re-index (`updated_chunks == 0, pruned_chunks == 0`), stale chunk pruning on edit, embedding model/dimension mismatch error (`RagError::EmbeddingDimensionMismatch`), proactive `ContextCardGate` silence on greetings + single emission on topic shift + SQLite pin/dismiss persistence.
   - **Thresholds asserted & passing**: `context_recall >= 0.85`, `context_precision >= 0.80`, citation faithfulness `== 1.00`, and negative unanswerable queries return `grounded: false`, `citations: []`, and exact `NOT_FOUND_ANSWER`.
5. **Frontend (`apps/desktop`)**:
   - Added unit test suites for `KnowledgeBaseView`, `ContextCardPanel`, and `LiveQaPanel`. All **11/11 test files (19/19 tests)** pass.

---

## 2. Six-Phase Verification Summary

| Gate | Command | Result |
|---|---|---|
| Boundaries & Governance | `./scripts/check-boundaries.sh` | **PASS (7/7 checks)** |
| Rust Format | `cargo fmt --all -- --check` | **PASS** |
| Rust Lint | `cargo clippy --workspace --all-targets --offline -- -D warnings` | **PASS (0 warnings)** |
| Rust Tests | `cargo test --workspace --offline` | **PASS (75/75 tests)** |
| Frontend Typecheck | `cd apps/desktop && pnpm typecheck` | **PASS (0 errors)** |
| Frontend Unit Tests | `cd apps/desktop && pnpm test` | **PASS (11/11 files, 19/19 tests)** |
| Frontend Production Build | `cd apps/desktop && pnpm build` | **PASS (clean Vite bundle)** |
| CLI Smoke (`rag-demo`) | `cargo run --offline -p khairn-cli -- rag-demo tests/fixtures/rag-golden "What is the enterprise SLA uptime target?"` | **PASS (4 files, 9 chunks, grounded answer + 2 verified citations)** |
| CLI Smoke (`replay-demo`) | `cargo run --offline -p khairn-cli -- replay-demo` | **PASS** |

---

## 3. ECC Reviewer Audit Checklist

- **RAG Pipeline (`rag-pipeline-reviewer`)**: Mandatory RRF + relevance-overlap reranking/pruning gate; strict `"Not found in the current transcript or linked sources."` refusal without invoking LLM when ungrounded; canonical `verify_grounded_citations` enforced for both Context Cards and Live Q&A; versioned golden corpus eval test active offline.
- **Database (`database-reviewer`)**: Forward-only `0002_chunk_embeddings_and_indexes.sql` tracked in `schema_migrations`; FK indexes added for `document_chunks`, `chunk_embeddings`, `context_cards`, and `citations`; parameterized SQL only; no `SELECT *`; transactional multi-statement writes.
- **Rust (`rust-reviewer`)**: `#![forbid(unsafe_code)]`, zero `.unwrap()`/`.expect()` in production or tests, safe `as_chunks::<4>()` LE float decoding, clean `clippy -D warnings`.
- **React (`react-reviewer`)**: Strict FSD isolation, `@tauri-apps/api` confined to `shared/api/{kb,context,qa}.ts`, `let active = true;` unmount cleanup guards in `App.tsx`, `requestId` filtering on streaming Q&A events, `ContextCardPanel` returns `null` when idle.
- **Security (`security-reviewer`)**: Explicit `Command::args` (zero shell interpolation) for optional `pdftotext`/`unzip`; symlink refusal & 16 MiB cap in `parse_file_chunks` and `scan_local_path`; zero cloud APIs or external crates added; zero-cloud loopback policy preserved.
