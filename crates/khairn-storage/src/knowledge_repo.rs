use khairn_domain::{
    ChunkId, DocumentChunk, IndexingStatus, KnowledgeSource, KnowledgeStore, RankedChunkHit,
    SourceId, StorageError,
};
use rusqlite::{params, OptionalExtension};

use crate::db::StorageDb;

impl StorageDb {
    pub fn set_embedding_index_meta(
        &self,
        model_id: &str,
        dimension: usize,
        updated_at_ms: i64,
    ) -> Result<(), StorageError> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO embedding_index_meta (id, embedding_model_id, embedding_dim, updated_at_ms)
                 VALUES (1, ?1, ?2, ?3)
                 ON CONFLICT(id) DO UPDATE SET
                   embedding_model_id = excluded.embedding_model_id,
                   embedding_dim = excluded.embedding_dim,
                   updated_at_ms = excluded.updated_at_ms",
                params![model_id, dimension as i64, updated_at_ms],
            )
            .map_err(|err| StorageError::Database(format!("upsert embedding meta: {err}")))?;
            Ok(())
        })
    }
}

impl KnowledgeStore for StorageDb {
    fn upsert_source(&self, source: &KnowledgeSource) -> Result<(), StorageError> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO knowledge_sources
                 (id, path, label, content_hash, status, error_message, updated_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(path) DO UPDATE SET
                   label = excluded.label,
                   content_hash = excluded.content_hash,
                   status = excluded.status,
                   error_message = excluded.error_message,
                   updated_at_ms = excluded.updated_at_ms",
                params![
                    source.id.as_str(),
                    source.path,
                    source.label,
                    source.content_hash,
                    source.status.as_str(),
                    source.error_message.as_deref(),
                    source.updated_at_ms,
                ],
            )
            .map_err(|err| StorageError::Database(format!("upsert knowledge source: {err}")))?;
            Ok(())
        })
    }

    fn list_sources(&self) -> Result<Vec<KnowledgeSource>, StorageError> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT id, path, label, content_hash, status, error_message, updated_at_ms
                     FROM knowledge_sources
                     ORDER BY updated_at_ms DESC",
                )
                .map_err(|err| StorageError::Database(format!("prepare list sources: {err}")))?;

            let rows = stmt
                .query_map([], |row| {
                    let id_raw: String = row.get(0)?;
                    let status_raw: String = row.get(4)?;
                    Ok(KnowledgeSource {
                        id: SourceId::try_from_str(&id_raw).unwrap_or_default(),
                        path: row.get(1)?,
                        label: row.get(2)?,
                        content_hash: row.get(3)?,
                        status: IndexingStatus::from_db(&status_raw),
                        error_message: row.get(5)?,
                        updated_at_ms: row.get(6)?,
                    })
                })
                .map_err(|err| StorageError::Database(format!("query list sources: {err}")))?;

            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|err| StorageError::Database(format!("map knowledge source: {err}")))
        })
    }

    fn remove_source(&self, source_id: &SourceId) -> Result<(), StorageError> {
        self.with_conn(|conn| {
            conn.execute(
                "DELETE FROM document_chunks_fts WHERE source_id = ?1",
                params![source_id.as_str()],
            )
            .map_err(|err| StorageError::Database(format!("remove chunks fts: {err}")))?;
            conn.execute(
                "DELETE FROM knowledge_sources WHERE id = ?1",
                params![source_id.as_str()],
            )
            .map_err(|err| StorageError::Database(format!("remove knowledge source: {err}")))?;
            Ok(())
        })
    }

    fn upsert_chunks(
        &self,
        source_id: &SourceId,
        chunks: &[DocumentChunk],
    ) -> Result<usize, StorageError> {
        let mut updated_count = 0;
        self.with_conn(|conn| {
            for chunk in chunks {
                let existing_hash: Option<String> = conn
                    .query_row(
                        "SELECT blake3_hash FROM document_chunks WHERE id = ?1",
                        params![chunk.id.as_str()],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(|err| StorageError::Database(format!("check chunk hash: {err}")))?;

                if existing_hash.as_deref() == Some(chunk.blake3_hash.as_str()) {
                    continue;
                }

                conn.execute(
                    "INSERT INTO document_chunks
                     (id, source_id, modality, content, page, line_start, line_end, blake3_hash)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                     ON CONFLICT(id) DO UPDATE SET
                       modality = excluded.modality,
                       content = excluded.content,
                       page = excluded.page,
                       line_start = excluded.line_start,
                       line_end = excluded.line_end,
                       blake3_hash = excluded.blake3_hash",
                    params![
                        chunk.id.as_str(),
                        source_id.as_str(),
                        chunk.modality.as_str(),
                        chunk.content,
                        chunk.page.map(i64::from),
                        chunk.line_start.map(i64::from),
                        chunk.line_end.map(i64::from),
                        chunk.blake3_hash,
                    ],
                )
                .map_err(|err| StorageError::Database(format!("upsert chunk: {err}")))?;

                conn.execute(
                    "DELETE FROM document_chunks_fts WHERE chunk_id = ?1",
                    params![chunk.id.as_str()],
                )
                .map_err(|err| StorageError::Database(format!("refresh chunk fts: {err}")))?;

                conn.execute(
                    "INSERT INTO document_chunks_fts (chunk_id, source_id, content)
                     VALUES (?1, ?2, ?3)",
                    params![chunk.id.as_str(), source_id.as_str(), chunk.content],
                )
                .map_err(|err| StorageError::Database(format!("insert chunk fts: {err}")))?;

                updated_count += 1;
            }
            Ok(updated_count)
        })
    }

    fn search_chunks_lexical(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<RankedChunkHit>, StorageError> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }
        let safe_query = trimmed
            .split_whitespace()
            .map(|token| format!("\"{}\"", token.replace('"', "")))
            .collect::<Vec<_>>()
            .join(" ");

        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT chunk_id, source_id, content, bm25(document_chunks_fts)
                     FROM document_chunks_fts
                     WHERE document_chunks_fts MATCH ?1
                     ORDER BY rank
                     LIMIT ?2",
                )
                .map_err(|err| StorageError::Database(format!("prepare kb search: {err}")))?;

            let rows = stmt
                .query_map(params![safe_query, limit as i64], |row| {
                    let cid: String = row.get(0)?;
                    let sid: String = row.get(1)?;
                    let snippet: String = row.get(2)?;
                    let rank: f64 = row.get(3)?;
                    Ok(RankedChunkHit {
                        chunk_id: ChunkId::try_from_str(&cid).unwrap_or_default(),
                        source_id: SourceId::try_from_str(&sid).unwrap_or_default(),
                        score: -rank,
                        snippet,
                    })
                })
                .map_err(|err| StorageError::Database(format!("run kb search: {err}")))?;

            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|err| StorageError::Database(format!("map kb hit: {err}")))
        })
    }
}
