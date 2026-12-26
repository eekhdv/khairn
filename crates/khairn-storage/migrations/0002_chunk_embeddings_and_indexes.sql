-- Migration 0002: Safe dense chunk embeddings & foreign-key indexes
-- Forward-only migration: never edit once applied.

CREATE TABLE IF NOT EXISTS chunk_embeddings (
    chunk_id TEXT PRIMARY KEY,
    source_id TEXT NOT NULL,
    embedding_model_id TEXT NOT NULL,
    embedding_dim INTEGER NOT NULL,
    vector_blob BLOB NOT NULL,
    FOREIGN KEY (chunk_id) REFERENCES document_chunks (id) ON DELETE CASCADE,
    FOREIGN KEY (source_id) REFERENCES knowledge_sources (id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_document_chunks_source_id
    ON document_chunks (source_id);

CREATE INDEX IF NOT EXISTS idx_chunk_embeddings_source_id
    ON chunk_embeddings (source_id);

CREATE INDEX IF NOT EXISTS idx_chunk_embeddings_model
    ON chunk_embeddings (embedding_model_id, embedding_dim);

CREATE INDEX IF NOT EXISTS idx_context_cards_meeting_id
    ON context_cards (meeting_id, created_at_ms DESC);

CREATE INDEX IF NOT EXISTS idx_citations_owner
    ON citations (owner_kind, owner_id);
