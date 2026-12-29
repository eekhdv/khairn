use std::collections::HashSet;

use khairn_domain::{
    ChunkId, DocumentChunk, EmbeddingIndexMeta, IndexingStatus, KnowledgeSource, KnowledgeStore,
    Modality, RankedChunkHit, SourceId, StorageError,
};
use rusqlite::{params, params_from_iter, types::Value, OptionalExtension};

use crate::db::StorageDb;

fn encode_f32_le(vector: &[f32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(vector.len().saturating_mul(4));
    for value in vector {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes
}

fn decode_f32_le(bytes: &[u8]) -> Option<Vec<f32>> {
    let (chunks, remainder) = bytes.as_chunks::<4>();
    if !remainder.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(chunks.len());
    for chunk in chunks {
        out.push(f32::from_le_bytes(*chunk));
    }
    Some(out)
}

fn cosine_similarity(a: &[f32], b: &[f32]) -> f64 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let mut dot = 0.0_f64;
    let mut norm_a = 0.0_f64;
    let mut norm_b = 0.0_f64;
    for (x, y) in a.iter().zip(b.iter()) {
        let xf = f64::from(*x);
        let yf = f64::from(*y);
        dot += xf * yf;
        norm_a += xf * xf;
        norm_b += yf * yf;
    }
    let denom = (norm_a * norm_b).sqrt();
    if denom <= f64::EPSILON {
        0.0
    } else {
        dot / denom
    }
}

fn build_safe_fts_query(raw: &str) -> Option<String> {
    let tokens: Vec<String> = raw
        .split(|ch: char| !ch.is_alphanumeric() && ch != '_')
        .filter(|tok| !tok.is_empty())
        .map(|tok| format!("\"{}\"", tok.to_lowercase()))
        .collect();
    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" OR "))
    }
}

fn map_source_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<KnowledgeSource> {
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
}

fn map_chunk_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<DocumentChunk> {
    let id_raw: String = row.get(0)?;
    let sid_raw: String = row.get(1)?;
    let modality_raw: String = row.get(2)?;
    let page: Option<i64> = row.get(4)?;
    let line_start: Option<i64> = row.get(5)?;
    let line_end: Option<i64> = row.get(6)?;
    Ok(DocumentChunk {
        id: ChunkId::try_from_str(&id_raw).unwrap_or_default(),
        source_id: SourceId::try_from_str(&sid_raw).unwrap_or_default(),
        modality: Modality::from_db(&modality_raw),
        content: row.get(3)?,
        page: page.and_then(|v| u32::try_from(v).ok()),
        line_start: line_start.and_then(|v| u32::try_from(v).ok()),
        line_end: line_end.and_then(|v| u32::try_from(v).ok()),
        blake3_hash: row.get(7)?,
    })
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

    fn find_source_by_path(&self, path: &str) -> Result<Option<KnowledgeSource>, StorageError> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT id, path, label, content_hash, status, error_message, updated_at_ms
                 FROM knowledge_sources
                 WHERE path = ?1",
                params![path],
                map_source_row,
            )
            .optional()
            .map_err(|err| StorageError::Database(format!("find source by path: {err}")))
        })
    }

    fn get_source(&self, source_id: &SourceId) -> Result<KnowledgeSource, StorageError> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT id, path, label, content_hash, status, error_message, updated_at_ms
                 FROM knowledge_sources
                 WHERE id = ?1",
                params![source_id.as_str()],
                map_source_row,
            )
            .optional()
            .map_err(|err| StorageError::Database(format!("get knowledge source: {err}")))?
            .ok_or_else(|| {
                StorageError::NotFound(format!("knowledge source {}", source_id.as_str()))
            })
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
                .query_map([], map_source_row)
                .map_err(|err| StorageError::Database(format!("query list sources: {err}")))?;

            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|err| StorageError::Database(format!("map knowledge source: {err}")))
        })
    }

    fn remove_source(&self, source_id: &SourceId) -> Result<(), StorageError> {
        self.with_conn(|conn| {
            let tx = conn
                .transaction()
                .map_err(|err| StorageError::Database(format!("begin remove source tx: {err}")))?;
            tx.execute(
                "DELETE FROM document_chunks_fts WHERE source_id = ?1",
                params![source_id.as_str()],
            )
            .map_err(|err| StorageError::Database(format!("remove chunks fts: {err}")))?;
            tx.execute(
                "DELETE FROM chunk_embeddings WHERE source_id = ?1",
                params![source_id.as_str()],
            )
            .map_err(|err| StorageError::Database(format!("remove chunk embeddings: {err}")))?;
            tx.execute(
                "DELETE FROM knowledge_sources WHERE id = ?1",
                params![source_id.as_str()],
            )
            .map_err(|err| StorageError::Database(format!("remove knowledge source: {err}")))?;
            tx.commit()
                .map_err(|err| StorageError::Database(format!("commit remove source tx: {err}")))?;
            Ok(())
        })
    }

    fn upsert_chunks(
        &self,
        source_id: &SourceId,
        chunks: &[DocumentChunk],
    ) -> Result<usize, StorageError> {
        self.with_conn(|conn| {
            let tx = conn
                .transaction()
                .map_err(|err| StorageError::Database(format!("begin upsert chunks tx: {err}")))?;
            let mut updated_count = 0usize;

            for chunk in chunks {
                let existing_hash: Option<String> = tx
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

                tx.execute(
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

                tx.execute(
                    "DELETE FROM document_chunks_fts WHERE chunk_id = ?1",
                    params![chunk.id.as_str()],
                )
                .map_err(|err| StorageError::Database(format!("refresh chunk fts: {err}")))?;

                tx.execute(
                    "INSERT INTO document_chunks_fts (chunk_id, source_id, content)
                     VALUES (?1, ?2, ?3)",
                    params![chunk.id.as_str(), source_id.as_str(), chunk.content],
                )
                .map_err(|err| StorageError::Database(format!("insert chunk fts: {err}")))?;

                updated_count += 1;
            }

            tx.commit()
                .map_err(|err| StorageError::Database(format!("commit upsert chunks tx: {err}")))?;
            Ok(updated_count)
        })
    }

    fn list_chunks_by_source(
        &self,
        source_id: &SourceId,
    ) -> Result<Vec<DocumentChunk>, StorageError> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT id, source_id, modality, content, page, line_start, line_end, blake3_hash
                     FROM document_chunks
                     WHERE source_id = ?1
                     ORDER BY COALESCE(page, 0), COALESCE(line_start, 0), id",
                )
                .map_err(|err| StorageError::Database(format!("prepare list chunks: {err}")))?;

            let rows = stmt
                .query_map(params![source_id.as_str()], map_chunk_row)
                .map_err(|err| StorageError::Database(format!("query list chunks: {err}")))?;

            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|err| StorageError::Database(format!("map chunk row: {err}")))
        })
    }

    fn get_chunks_by_ids(&self, chunk_ids: &[ChunkId]) -> Result<Vec<DocumentChunk>, StorageError> {
        if chunk_ids.is_empty() {
            return Ok(Vec::new());
        }
        let placeholders = vec!["?"; chunk_ids.len()].join(", ");
        let sql = format!(
            "SELECT id, source_id, modality, content, page, line_start, line_end, blake3_hash
             FROM document_chunks
             WHERE id IN ({placeholders})"
        );
        let values: Vec<Value> = chunk_ids
            .iter()
            .map(|id| Value::Text(id.as_str().to_owned()))
            .collect();

        self.with_conn(|conn| {
            let mut stmt = conn.prepare(&sql).map_err(|err| {
                StorageError::Database(format!("prepare get chunks by ids: {err}"))
            })?;
            let rows = stmt
                .query_map(params_from_iter(values), map_chunk_row)
                .map_err(|err| StorageError::Database(format!("query chunks by ids: {err}")))?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|err| StorageError::Database(format!("map chunk by id row: {err}")))
        })
    }

    fn prune_stale_chunks(
        &self,
        source_id: &SourceId,
        keep_chunk_ids: &[ChunkId],
    ) -> Result<usize, StorageError> {
        let keep_set: HashSet<&str> = keep_chunk_ids.iter().map(ChunkId::as_str).collect();
        self.with_conn(|conn| {
            let tx = conn
                .transaction()
                .map_err(|err| StorageError::Database(format!("begin prune chunks tx: {err}")))?;

            let existing_ids: Vec<String> = {
                let mut stmt = tx
                    .prepare("SELECT id FROM document_chunks WHERE source_id = ?1")
                    .map_err(|err| StorageError::Database(format!("prepare prune scan: {err}")))?;
                let rows = stmt
                    .query_map(params![source_id.as_str()], |row| row.get(0))
                    .map_err(|err| StorageError::Database(format!("query prune scan: {err}")))?;
                rows.collect::<Result<Vec<_>, _>>()
                    .map_err(|err| StorageError::Database(format!("map prune scan id: {err}")))?
            };

            let mut removed = 0usize;
            for cid in existing_ids {
                if keep_set.contains(cid.as_str()) {
                    continue;
                }
                tx.execute(
                    "DELETE FROM document_chunks_fts WHERE chunk_id = ?1",
                    params![cid],
                )
                .map_err(|err| StorageError::Database(format!("prune chunk fts: {err}")))?;
                tx.execute(
                    "DELETE FROM chunk_embeddings WHERE chunk_id = ?1",
                    params![cid],
                )
                .map_err(|err| StorageError::Database(format!("prune chunk embedding: {err}")))?;
                tx.execute("DELETE FROM document_chunks WHERE id = ?1", params![cid])
                    .map_err(|err| StorageError::Database(format!("prune chunk row: {err}")))?;
                removed += 1;
            }

            tx.commit()
                .map_err(|err| StorageError::Database(format!("commit prune chunks tx: {err}")))?;
            Ok(removed)
        })
    }

    fn upsert_chunk_embedding(
        &self,
        chunk_id: &ChunkId,
        source_id: &SourceId,
        model_id: &str,
        vector: &[f32],
    ) -> Result<(), StorageError> {
        let blob = encode_f32_le(vector);
        let dim = i64::try_from(vector.len()).unwrap_or(0);
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO chunk_embeddings
                 (chunk_id, source_id, embedding_model_id, embedding_dim, vector_blob)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(chunk_id) DO UPDATE SET
                   source_id = excluded.source_id,
                   embedding_model_id = excluded.embedding_model_id,
                   embedding_dim = excluded.embedding_dim,
                   vector_blob = excluded.vector_blob",
                params![chunk_id.as_str(), source_id.as_str(), model_id, dim, blob],
            )
            .map_err(|err| StorageError::Database(format!("upsert chunk embedding: {err}")))?;
            Ok(())
        })
    }

    fn list_chunks_missing_embedding(
        &self,
        model_id: &str,
        expected_dim: usize,
    ) -> Result<Vec<DocumentChunk>, StorageError> {
        let dim = i64::try_from(expected_dim).unwrap_or(0);
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT c.id, c.source_id, c.modality, c.content, c.page, c.line_start, c.line_end, c.blake3_hash
                     FROM document_chunks c
                     LEFT JOIN chunk_embeddings e
                       ON e.chunk_id = c.id
                      AND e.embedding_model_id = ?1
                      AND e.embedding_dim = ?2
                     WHERE e.chunk_id IS NULL
                     ORDER BY c.source_id, COALESCE(c.page, 0), COALESCE(c.line_start, 0), c.id",
                )
                .map_err(|err| {
                    StorageError::Database(format!("prepare list missing embeddings: {err}"))
                })?;

            let rows = stmt
                .query_map(params![model_id, dim], map_chunk_row)
                .map_err(|err| {
                    StorageError::Database(format!("query list missing embeddings: {err}"))
                })?;

            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|err| StorageError::Database(format!("map missing embedding row: {err}")))
        })
    }

    fn delete_stale_chunk_embeddings(
        &self,
        keep_model_id: &str,
        keep_dim: usize,
    ) -> Result<usize, StorageError> {
        let dim = i64::try_from(keep_dim).unwrap_or(0);
        self.with_conn(|conn| {
            conn.execute(
                "DELETE FROM chunk_embeddings
                 WHERE embedding_model_id != ?1 OR embedding_dim != ?2",
                params![keep_model_id, dim],
            )
            .map_err(|err| StorageError::Database(format!("delete stale chunk embeddings: {err}")))
        })
    }

    fn get_embedding_index_meta(&self) -> Result<Option<EmbeddingIndexMeta>, StorageError> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT embedding_model_id, embedding_dim, updated_at_ms
                 FROM embedding_index_meta
                 WHERE id = 1",
                [],
                |row| {
                    let dim_raw: i64 = row.get(1)?;
                    Ok(EmbeddingIndexMeta {
                        embedding_model_id: row.get(0)?,
                        embedding_dim: usize::try_from(dim_raw).unwrap_or(0),
                        updated_at_ms: row.get(2)?,
                    })
                },
            )
            .optional()
            .map_err(|err| StorageError::Database(format!("get embedding meta: {err}")))
        })
    }

    fn set_embedding_index_meta(&self, meta: &EmbeddingIndexMeta) -> Result<(), StorageError> {
        let dim = i64::try_from(meta.embedding_dim).unwrap_or(0);
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO embedding_index_meta (id, embedding_model_id, embedding_dim, updated_at_ms)
                 VALUES (1, ?1, ?2, ?3)
                 ON CONFLICT(id) DO UPDATE SET
                   embedding_model_id = excluded.embedding_model_id,
                   embedding_dim = excluded.embedding_dim,
                   updated_at_ms = excluded.updated_at_ms",
                params![meta.embedding_model_id, dim, meta.updated_at_ms],
            )
            .map_err(|err| StorageError::Database(format!("upsert embedding meta: {err}")))?;
            Ok(())
        })
    }

    fn search_chunks_lexical(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<RankedChunkHit>, StorageError> {
        let Some(safe_query) = build_safe_fts_query(query) else {
            return Ok(Vec::new());
        };
        let limit_i64 = i64::try_from(limit).unwrap_or(20);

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
                .query_map(params![safe_query, limit_i64], |row| {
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

    fn search_chunks_vector(
        &self,
        query_vector: &[f32],
        expected_model_id: &str,
        limit: usize,
    ) -> Result<Vec<RankedChunkHit>, StorageError> {
        if query_vector.is_empty() || limit == 0 {
            return Ok(Vec::new());
        }
        let expected_dim = i64::try_from(query_vector.len()).unwrap_or(0);

        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT e.chunk_id, e.source_id, c.content, e.vector_blob
                     FROM chunk_embeddings e
                     INNER JOIN document_chunks c ON c.id = e.chunk_id
                     WHERE e.embedding_model_id = ?1 AND e.embedding_dim = ?2",
                )
                .map_err(|err| StorageError::Database(format!("prepare vector search: {err}")))?;

            let rows = stmt
                .query_map(params![expected_model_id, expected_dim], |row| {
                    let cid: String = row.get(0)?;
                    let sid: String = row.get(1)?;
                    let content: String = row.get(2)?;
                    let blob: Vec<u8> = row.get(3)?;
                    Ok((cid, sid, content, blob))
                })
                .map_err(|err| StorageError::Database(format!("query vector search: {err}")))?;

            let mut hits = Vec::new();
            for row in rows {
                let (cid, sid, content, blob) =
                    row.map_err(|err| StorageError::Database(format!("map vector hit: {err}")))?;
                let Some(vec_f32) = decode_f32_le(&blob) else {
                    continue;
                };
                let score = cosine_similarity(query_vector, &vec_f32);
                hits.push(RankedChunkHit {
                    chunk_id: ChunkId::try_from_str(&cid).unwrap_or_default(),
                    source_id: SourceId::try_from_str(&sid).unwrap_or_default(),
                    score,
                    snippet: content,
                });
            }

            hits.sort_by(|a, b| b.score.total_cmp(&a.score));
            hits.truncate(limit);
            Ok(hits)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_mixed_embeddings_when_rebuilding_then_lists_missing_and_prunes_stale_only() {
        let Ok(db) = StorageDb::open_in_memory() else {
            panic!("open db failed");
        };
        let sid = SourceId::new();
        let source = KnowledgeSource {
            id: sid.clone(),
            path: "/tmp/doc.md".to_owned(),
            label: "Doc".to_owned(),
            content_hash: "hash".to_owned(),
            status: IndexingStatus::Indexed,
            error_message: None,
            updated_at_ms: 1,
        };
        assert!(db.upsert_source(&source).is_ok());

        let c1 = DocumentChunk {
            id: ChunkId::try_from_str("c1").unwrap_or_default(),
            source_id: sid.clone(),
            modality: Modality::Text,
            content: "alpha enterprise SLA".to_owned(),
            page: None,
            line_start: Some(1),
            line_end: Some(1),
            blake3_hash: "h1".to_owned(),
        };
        let c2 = DocumentChunk {
            id: ChunkId::try_from_str("c2").unwrap_or_default(),
            source_id: sid.clone(),
            modality: Modality::Text,
            content: "beta offline audio".to_owned(),
            page: None,
            line_start: Some(2),
            line_end: Some(2),
            blake3_hash: "h2".to_owned(),
        };
        assert!(db.upsert_chunks(&sid, &[c1.clone(), c2.clone()]).is_ok());
        assert!(db
            .upsert_chunk_embedding(&c1.id, &sid, "old-model", &[1.0, 0.0])
            .is_ok());
        assert!(db
            .upsert_chunk_embedding(&c2.id, &sid, "old-model", &[0.0, 1.0])
            .is_ok());
        // c1 already migrated to new-model (3d); c2 still missing.
        assert!(db
            .upsert_chunk_embedding(&c1.id, &sid, "new-model", &[1.0, 0.0, 0.0])
            .is_ok());

        let missing = db.list_chunks_missing_embedding("new-model", 3);
        assert!(matches!(missing, Ok(ref list) if list.len() == 1 && list[0].id == c2.id));

        assert!(db
            .upsert_chunk_embedding(&c2.id, &sid, "new-model", &[0.0, 1.0, 0.0])
            .is_ok());
        assert!(matches!(
            db.list_chunks_missing_embedding("new-model", 3),
            Ok(ref list) if list.is_empty()
        ));

        // Insert a legacy row under old-model on a separate dimension and verify pruning preserves chunks & FTS5.
        assert!(db
            .upsert_chunk_embedding(
                &ChunkId::try_from_str("c1").unwrap_or_default(),
                &sid,
                "new-model",
                &[1.0, 0.0, 0.0],
            )
            .is_ok());
        let c3 = DocumentChunk {
            id: ChunkId::try_from_str("c3").unwrap_or_default(),
            source_id: sid.clone(),
            modality: Modality::Text,
            content: "gamma stale vector".to_owned(),
            page: None,
            line_start: Some(3),
            line_end: Some(3),
            blake3_hash: "h3".to_owned(),
        };
        assert!(db.upsert_chunks(&sid, std::slice::from_ref(&c3)).is_ok());
        assert!(db
            .upsert_chunk_embedding(&c3.id, &sid, "old-model", &[1.0, 0.0])
            .is_ok());

        let pruned = db.delete_stale_chunk_embeddings("new-model", 3);
        assert_eq!(pruned, Ok(1));
        assert!(matches!(
            db.list_chunks_by_source(&sid),
            Ok(ref list) if list.len() == 3
        ));
        assert!(matches!(
            db.search_chunks_lexical("gamma", 5),
            Ok(ref hits) if hits.len() == 1
        ));
    }
}
