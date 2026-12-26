# ADR-0004: Use SQLite WAL with FTS5 + sqlite-vec Hybrid Search Fused via RRF

**Date**: 2026-12-26
**Status**: accepted
**Deciders**: Project owner, Lead Architect

## Context

**Khairn** (`khairn`) needs a single, zero-daemon embedded store for meetings, transcripts, layered notes, local document chunks, full-text keyword search (acronyms, error codes, proper nouns), and dense semantic search (paraphrased concepts in live conversations). We also want day-1 readiness for future **image & slide indexing** and clean handling when users switch embedding models across hardware tiers.

## Decision

Store all application state and RAG indexes inside a single **SQLite** database running in **WAL mode** with `foreign_keys = ON`, combining **`FTS5`** (BM25 lexical search) and **`sqlite-vec`** (dense vector similarity) fused via **Reciprocal Rank Fusion (RRF)**, plus **BLAKE3 content-addressed chunking**. Include `modality` (`'text' | 'image' | 'slide'`) on `document_chunks` and `embedding_index_meta` (`embedding_model_id`, `embedding_dim`) from Migration `0001`.

## Alternatives Considered

### Alternative 1: External Vector DB (Qdrant / Chroma / Postgres + pgvector)
- **Pros**: Rich distributed features and mature indexing.
- **Cons**: Requires running a separate daemon or Python server, breaks single-user desktop simplicity and atomic backup/deletion.
- **Why not**: Massively over-engineered for a local desktop app indexing tens of thousands of personal chunks.

### Alternative 2: Pure Vector Search Only (No FTS5)
- **Pros**: Simpler schema and query path.
- **Cons**: Weak recall on exact identifiers (`ADR-0004`, ticket IDs, people's names, pricing numbers) commonly spoken in meetings.
- **Why not**: Hybrid lexical + semantic retrieval via RRF consistently outperforms either method alone on meeting transcripts.

## Consequences

### Positive
- Atomic single-file backup/deletion and optional SQLCipher encryption at rest.
- Sub-50 ms hybrid retrieval with zero background database daemons.
- Adding image/slide indexing and switching embedding models later will not require destructive schema rewrites.

### Negative
- Switching embedding model dimensions requires triggering a controlled re-index of `chunk_embeddings_vec`.
- Very large corpora (>500k chunks) may eventually benefit from quantized ANN indexes.

### Risks
- Concurrent writes from live STT (`P0`) and background indexing (`P3`) can cause lock contention; mitigate via WAL mode, `busy_timeout`, short write transactions, and a dedicated writer queue in `khairn-storage`.
