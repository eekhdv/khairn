use std::path::Path;

use khairn_domain::{
    ChunkId, EmbeddingEngine, EmbeddingIndexMeta, IndexingStatus, KnowledgeSource, KnowledgeStore,
    RagError, SourceId,
};
use serde::{Deserialize, Serialize};

use crate::parsers::parse_file_chunks;
use crate::watcher::scan_local_path;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexProgress {
    pub source_id: SourceId,
    pub status: IndexingStatus,
    pub processed_files: usize,
    pub total_files: usize,
    pub updated_chunks: usize,
    pub pruned_chunks: usize,
    pub error_message: Option<String>,
}

/// Incrementally parses, chunks, prunes stale chunks, and embeds a local file or folder.
/// Reuses any existing `SourceId` for `path` to preserve foreign-key stability.
pub fn index_local_source<S, E, F>(
    store: &S,
    embedder: &E,
    path: &Path,
    label: Option<&str>,
    now_ms: i64,
    mut on_progress: F,
) -> Result<(KnowledgeSource, IndexProgress), RagError>
where
    S: KnowledgeStore + ?Sized,
    E: EmbeddingEngine + ?Sized,
    F: FnMut(&IndexProgress),
{
    let path_str = path.to_string_lossy().into_owned();
    let default_label = path
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&path_str);
    let resolved_label = label
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(default_label)
        .to_owned();

    let source_id = store
        .find_source_by_path(&path_str)
        .map_err(|err| RagError::IndexFailed(err.to_string()))?
        .map(|s| s.id)
        .unwrap_or_else(SourceId::new);

    let files = match scan_local_path(path) {
        Ok(list) => list,
        Err(err) => {
            let failed_source = KnowledgeSource {
                id: source_id.clone(),
                path: path_str,
                label: resolved_label,
                content_hash: String::new(),
                status: IndexingStatus::Error,
                error_message: Some(err.to_string()),
                updated_at_ms: now_ms,
            };
            let _ = store.upsert_source(&failed_source);
            let progress = IndexProgress {
                source_id,
                status: IndexingStatus::Error,
                processed_files: 0,
                total_files: 0,
                updated_chunks: 0,
                pruned_chunks: 0,
                error_message: Some(err.to_string()),
            };
            on_progress(&progress);
            return Err(err);
        }
    };

    let existing_meta = store
        .get_embedding_index_meta()
        .map_err(|err| RagError::IndexFailed(err.to_string()))?;
    let model_changed = existing_meta.as_ref().is_some_and(|meta| {
        meta.embedding_model_id != embedder.model_id() || meta.embedding_dim != embedder.dimension()
    });

    let total_files = files.len();
    let pending_source = KnowledgeSource {
        id: source_id.clone(),
        path: path_str.clone(),
        label: resolved_label.clone(),
        content_hash: String::new(),
        status: IndexingStatus::Pending,
        error_message: None,
        updated_at_ms: now_ms,
    };
    store
        .upsert_source(&pending_source)
        .map_err(|err| RagError::IndexFailed(err.to_string()))?;

    let existing_hashes: std::collections::HashMap<String, String> = store
        .list_chunks_by_source(&source_id)
        .map_err(|err| RagError::IndexFailed(err.to_string()))?
        .into_iter()
        .map(|c| (c.id.as_str().to_owned(), c.blake3_hash))
        .collect();

    let mut source_hasher = blake3::Hasher::new();
    let mut all_chunks = Vec::new();
    let mut first_error: Option<String> = None;

    for (idx, file_path) in files.iter().enumerate() {
        let rel = file_path
            .strip_prefix(path)
            .ok()
            .filter(|r| !r.as_os_str().is_empty())
            .map(|r| r.to_string_lossy().into_owned())
            .unwrap_or_else(|| {
                file_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("doc")
                    .to_owned()
            });

        match parse_file_chunks(&source_id, file_path) {
            Ok(mut chunks) => {
                source_hasher.update(rel.as_bytes());
                for chunk in &mut chunks {
                    let prefix = format!("[{rel}]\n");
                    if !chunk.content.starts_with(&prefix) {
                        chunk.content = format!("{prefix}{}", chunk.content);
                        chunk.blake3_hash =
                            blake3::hash(chunk.content.as_bytes()).to_hex().to_string();
                        let chunk_id_raw =
                            format!("{}:{}", source_id.as_str(), &chunk.blake3_hash[..16]);
                        chunk.id = ChunkId::try_from_str(&chunk_id_raw).unwrap_or_default();
                    }
                    source_hasher.update(chunk.blake3_hash.as_bytes());
                }
                all_chunks.extend(chunks);
            }
            Err(err) => {
                if first_error.is_none() {
                    first_error = Some(err.to_string());
                }
            }
        }

        let prog = IndexProgress {
            source_id: source_id.clone(),
            status: IndexingStatus::Pending,
            processed_files: idx + 1,
            total_files,
            updated_chunks: 0,
            pruned_chunks: 0,
            error_message: first_error.clone(),
        };
        on_progress(&prog);
    }

    let updated_chunks = store
        .upsert_chunks(&source_id, &all_chunks)
        .map_err(|err| RagError::IndexFailed(err.to_string()))?;

    let keep_ids: Vec<ChunkId> = all_chunks.iter().map(|c| c.id.clone()).collect();
    let pruned_chunks = store
        .prune_stale_chunks(&source_id, &keep_ids)
        .map_err(|err| RagError::IndexFailed(err.to_string()))?;

    for chunk in &all_chunks {
        let unchanged = existing_hashes.get(chunk.id.as_str()) == Some(&chunk.blake3_hash);
        if unchanged && !model_changed {
            continue;
        }
        let vector = embedder
            .embed(&chunk.content)
            .map_err(|err| RagError::IndexFailed(format!("embed chunk {}: {err}", chunk.id)))?;
        store
            .upsert_chunk_embedding(&chunk.id, &source_id, embedder.model_id(), &vector)
            .map_err(|err| RagError::IndexFailed(err.to_string()))?;
    }

    store
        .set_embedding_index_meta(&EmbeddingIndexMeta {
            embedding_model_id: embedder.model_id().to_owned(),
            embedding_dim: embedder.dimension(),
            updated_at_ms: now_ms,
        })
        .map_err(|err| RagError::IndexFailed(err.to_string()))?;

    let final_status = if all_chunks.is_empty() && first_error.is_some() {
        IndexingStatus::Error
    } else {
        IndexingStatus::Indexed
    };

    let indexed_source = KnowledgeSource {
        id: source_id.clone(),
        path: path_str,
        label: resolved_label,
        content_hash: source_hasher.finalize().to_hex().to_string(),
        status: final_status,
        error_message: first_error.clone(),
        updated_at_ms: now_ms,
    };
    store
        .upsert_source(&indexed_source)
        .map_err(|err| RagError::IndexFailed(err.to_string()))?;

    let final_progress = IndexProgress {
        source_id,
        status: final_status,
        processed_files: total_files,
        total_files,
        updated_chunks,
        pruned_chunks,
        error_message: first_error,
    };
    on_progress(&final_progress);

    Ok((indexed_source, final_progress))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmbeddingRebuildReport {
    pub rebuilt_chunks: usize,
    pub pruned_stale_embeddings: usize,
    pub affected_sources: usize,
    pub model_id: String,
    pub dimension: usize,
    pub completed: bool,
}

/// Returns `true` when `embedding_index_meta` mismatches `embedder` or stored chunks
/// lack embeddings for `embedder.model_id()` / `embedder.dimension()`.
pub fn needs_embedding_reindex<S, E>(store: &S, embedder: &E) -> Result<bool, RagError>
where
    S: KnowledgeStore + ?Sized,
    E: EmbeddingEngine + ?Sized,
{
    if let Some(meta) = store
        .get_embedding_index_meta()
        .map_err(|err| RagError::IndexFailed(err.to_string()))?
    {
        if meta.embedding_model_id != embedder.model_id()
            || meta.embedding_dim != embedder.dimension()
        {
            return Ok(true);
        }
    }
    let missing = store
        .list_chunks_missing_embedding(embedder.model_id(), embedder.dimension())
        .map_err(|err| RagError::IndexFailed(err.to_string()))?;
    Ok(!missing.is_empty())
}

/// Rebuilds `chunk_embeddings` from existing `document_chunks` rows without mutating or
/// deleting `document_chunks` or `document_chunks_fts`.
pub fn rebuild_embeddings_for_active_model<S, E, C, F>(
    store: &S,
    embedder: &E,
    now_ms: i64,
    should_abort: C,
    mut on_progress: F,
) -> Result<EmbeddingRebuildReport, RagError>
where
    S: KnowledgeStore + ?Sized,
    E: EmbeddingEngine + ?Sized,
    C: Fn() -> bool,
    F: FnMut(&IndexProgress),
{
    let model_id = embedder.model_id().to_owned();
    let dimension = embedder.dimension();
    let missing = store
        .list_chunks_missing_embedding(&model_id, dimension)
        .map_err(|err| RagError::IndexFailed(err.to_string()))?;

    let mut by_source: std::collections::BTreeMap<String, Vec<khairn_domain::DocumentChunk>> =
        std::collections::BTreeMap::new();
    for chunk in missing {
        by_source
            .entry(chunk.source_id.as_str().to_owned())
            .or_default()
            .push(chunk);
    }

    let affected_sources = by_source.len();
    let mut rebuilt_chunks = 0usize;

    for (_sid_str, chunks) in by_source {
        let Some(first) = chunks.first() else {
            continue;
        };
        let source_id = first.source_id.clone();
        let total = chunks.len();
        let mut updated_for_source = 0usize;

        on_progress(&IndexProgress {
            source_id: source_id.clone(),
            status: IndexingStatus::Pending,
            processed_files: 0,
            total_files: total,
            updated_chunks: 0,
            pruned_chunks: 0,
            error_message: None,
        });

        for (idx, chunk) in chunks.iter().enumerate() {
            if should_abort() {
                on_progress(&IndexProgress {
                    source_id: source_id.clone(),
                    status: IndexingStatus::Indexed,
                    processed_files: idx,
                    total_files: total,
                    updated_chunks: updated_for_source,
                    pruned_chunks: 0,
                    error_message: None,
                });
                return Ok(EmbeddingRebuildReport {
                    rebuilt_chunks,
                    pruned_stale_embeddings: 0,
                    affected_sources,
                    model_id,
                    dimension,
                    completed: false,
                });
            }

            let vector = match embedder.embed(&chunk.content) {
                Ok(v) => v,
                Err(khairn_domain::InferenceError::Cancelled) => {
                    on_progress(&IndexProgress {
                        source_id: source_id.clone(),
                        status: IndexingStatus::Indexed,
                        processed_files: idx,
                        total_files: total,
                        updated_chunks: updated_for_source,
                        pruned_chunks: 0,
                        error_message: None,
                    });
                    return Ok(EmbeddingRebuildReport {
                        rebuilt_chunks,
                        pruned_stale_embeddings: 0,
                        affected_sources,
                        model_id,
                        dimension,
                        completed: false,
                    });
                }
                Err(err) => {
                    return Err(RagError::IndexFailed(format!(
                        "embed chunk {}: {err}",
                        chunk.id
                    )));
                }
            };
            store
                .upsert_chunk_embedding(&chunk.id, &chunk.source_id, &model_id, &vector)
                .map_err(|err| RagError::IndexFailed(err.to_string()))?;
            rebuilt_chunks += 1;
            updated_for_source += 1;

            on_progress(&IndexProgress {
                source_id: source_id.clone(),
                status: IndexingStatus::Pending,
                processed_files: idx + 1,
                total_files: total,
                updated_chunks: updated_for_source,
                pruned_chunks: 0,
                error_message: None,
            });
        }

        on_progress(&IndexProgress {
            source_id,
            status: IndexingStatus::Indexed,
            processed_files: total,
            total_files: total,
            updated_chunks: updated_for_source,
            pruned_chunks: 0,
            error_message: None,
        });
    }

    let pruned_stale_embeddings = store
        .delete_stale_chunk_embeddings(&model_id, dimension)
        .map_err(|err| RagError::IndexFailed(err.to_string()))?;

    store
        .set_embedding_index_meta(&EmbeddingIndexMeta {
            embedding_model_id: model_id.clone(),
            embedding_dim: dimension,
            updated_at_ms: now_ms,
        })
        .map_err(|err| RagError::IndexFailed(err.to_string()))?;

    Ok(EmbeddingRebuildReport {
        rebuilt_chunks,
        pruned_stale_embeddings,
        affected_sources,
        model_id,
        dimension,
        completed: true,
    })
}
