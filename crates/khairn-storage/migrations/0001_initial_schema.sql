-- Migration 0001: Initial Khairn schema (SQLite WAL + FTS5 + day-1 multimodal readiness)
-- Forward-only migration: never edit once applied.

CREATE TABLE IF NOT EXISTS app_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    retain_audio_by_default INTEGER NOT NULL DEFAULT 1,
    theme TEXT NOT NULL DEFAULT 'system' CHECK (theme IN ('system', 'light', 'dark')),
    active_profile TEXT NOT NULL DEFAULT 'balanced' CHECK (active_profile IN ('lite', 'balanced', 'pro')),
    loopback_endpoint TEXT
);

INSERT OR IGNORE INTO app_settings (id, retain_audio_by_default, theme, active_profile, loopback_endpoint)
VALUES (1, 1, 'system', 'balanced', NULL);

CREATE TABLE IF NOT EXISTS meetings (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('recording', 'stopped')),
    capture_mode TEXT NOT NULL CHECK (capture_mode IN ('dual', 'micOnly', 'replay')),
    started_at_ms INTEGER NOT NULL,
    ended_at_ms INTEGER,
    audio_retained INTEGER NOT NULL DEFAULT 1,
    audio_path TEXT,
    profile_used TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS transcript_segments (
    id TEXT PRIMARY KEY,
    meeting_id TEXT NOT NULL,
    speaker TEXT NOT NULL CHECK (speaker IN ('selfUser', 'remoteParticipants')),
    text TEXT NOT NULL,
    start_ms INTEGER NOT NULL,
    end_ms INTEGER NOT NULL,
    is_final INTEGER NOT NULL,
    FOREIGN KEY (meeting_id) REFERENCES meetings (id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_transcript_segments_meeting_start
    ON transcript_segments (meeting_id, start_ms);

CREATE VIRTUAL TABLE IF NOT EXISTS transcript_segments_fts USING fts5(
    segment_id UNINDEXED,
    meeting_id UNINDEXED,
    text
);

CREATE TABLE IF NOT EXISTS note_documents (
    meeting_id TEXT PRIMARY KEY,
    updated_at_ms INTEGER NOT NULL,
    FOREIGN KEY (meeting_id) REFERENCES meetings (id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS shorthand_blocks (
    id TEXT PRIMARY KEY,
    meeting_id TEXT NOT NULL,
    order_index INTEGER NOT NULL,
    text TEXT NOT NULL,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    FOREIGN KEY (meeting_id) REFERENCES meetings (id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_shorthand_blocks_meeting_order
    ON shorthand_blocks (meeting_id, order_index);

CREATE TABLE IF NOT EXISTS enhanced_blocks (
    id TEXT PRIMARY KEY,
    shorthand_block_id TEXT NOT NULL,
    meeting_id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    content TEXT NOT NULL,
    diff_ops_json TEXT NOT NULL,
    source_segment_ids_json TEXT NOT NULL,
    model_id TEXT NOT NULL,
    created_at_ms INTEGER NOT NULL,
    FOREIGN KEY (shorthand_block_id) REFERENCES shorthand_blocks (id) ON DELETE CASCADE,
    FOREIGN KEY (meeting_id) REFERENCES meetings (id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS knowledge_sources (
    id TEXT PRIMARY KEY,
    path TEXT NOT NULL UNIQUE,
    label TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('pending', 'indexed', 'error')),
    error_message TEXT,
    updated_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS document_chunks (
    id TEXT PRIMARY KEY,
    source_id TEXT NOT NULL,
    modality TEXT NOT NULL DEFAULT 'text' CHECK (modality IN ('text', 'image', 'slide')),
    content TEXT NOT NULL,
    page INTEGER,
    line_start INTEGER,
    line_end INTEGER,
    blake3_hash TEXT NOT NULL,
    FOREIGN KEY (source_id) REFERENCES knowledge_sources (id) ON DELETE CASCADE
);

CREATE VIRTUAL TABLE IF NOT EXISTS document_chunks_fts USING fts5(
    chunk_id UNINDEXED,
    source_id UNINDEXED,
    content
);

CREATE TABLE IF NOT EXISTS embedding_index_meta (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    embedding_model_id TEXT NOT NULL,
    embedding_dim INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS context_cards (
    id TEXT PRIMARY KEY,
    meeting_id TEXT NOT NULL,
    title TEXT NOT NULL,
    summary TEXT NOT NULL,
    pinned INTEGER NOT NULL DEFAULT 0,
    dismissed INTEGER NOT NULL DEFAULT 0,
    created_at_ms INTEGER NOT NULL,
    FOREIGN KEY (meeting_id) REFERENCES meetings (id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS citations (
    id TEXT PRIMARY KEY,
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('contextCard', 'enhancedBlock', 'qaAnswer')),
    owner_id TEXT NOT NULL,
    source_kind TEXT NOT NULL CHECK (source_kind IN ('transcriptSegment', 'knowledgeChunk')),
    source_id TEXT NOT NULL,
    span TEXT NOT NULL,
    quote_excerpt TEXT NOT NULL
);
