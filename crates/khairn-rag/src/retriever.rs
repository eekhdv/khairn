use std::collections::{HashMap, HashSet};

use khairn_domain::{EmbeddingEngine, KnowledgeStore, RagError, RankedChunkHit};

use crate::rrf_ranker::fuse_rrf;

const STOPWORDS: &[&str] = &[
    "a", "an", "the", "is", "are", "was", "were", "be", "been", "being", "to", "of", "in", "on",
    "at", "for", "with", "by", "from", "as", "and", "or", "but", "if", "then", "than", "that",
    "this", "these", "those", "it", "its", "what", "which", "who", "whom", "when", "where", "why",
    "how", "do", "does", "did", "can", "could", "should", "would", "will", "shall", "may", "might",
    "about", "into", "over", "after", "before", "our", "your", "their", "we", "you", "they", "me",
    "my", "i", "not", "no", "yes", "any", "all", "some", "there", "here", "have", "has", "had",
];

#[derive(Debug, Clone)]
pub struct HybridSearchConfig {
    pub lexical_limit: usize,
    pub vector_limit: usize,
    pub rrf_k: f64,
    pub final_limit: usize,
    pub min_vector_score: f64,
    pub min_lexical_overlap: f64,
    pub strict_embedding_match: bool,
}

impl Default for HybridSearchConfig {
    fn default() -> Self {
        Self {
            lexical_limit: 20,
            vector_limit: 20,
            rrf_k: 60.0,
            final_limit: 5,
            min_vector_score: 0.22,
            min_lexical_overlap: 0.25,
            strict_embedding_match: false,
        }
    }
}

/// Verifies stored `embedding_index_meta` matches `embedder`.
pub fn check_embedding_index_meta<S, E>(store: &S, embedder: &E) -> Result<(), RagError>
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
            return Err(RagError::EmbeddingDimensionMismatch {
                expected_model: embedder.model_id().to_owned(),
                expected_dim: embedder.dimension(),
                found_model: meta.embedding_model_id,
                found_dim: meta.embedding_dim,
            });
        }
    }
    Ok(())
}

/// Tokenizes text into significant lowercase alphanumeric terms excluding common stopwords.
pub fn content_tokens(text: &str) -> HashSet<String> {
    text.split(|ch: char| !ch.is_alphanumeric() && ch != '_')
        .map(str::to_ascii_lowercase)
        .filter(|tok| tok.len() >= 2 && !STOPWORDS.contains(&tok.as_str()))
        .collect()
}

pub fn lexical_overlap_ratio(query_tokens: &HashSet<String>, text: &str) -> f64 {
    if query_tokens.is_empty() {
        return 0.0;
    }
    let doc_tokens = content_tokens(text);
    let matches = query_tokens.intersection(&doc_tokens).count();
    (matches as f64) / (query_tokens.len() as f64)
}

/// Hybrid `FTS5` + dense cosine vector retrieval fused via RRF and pruned/reranked
/// by relevance threshold so weak or unrelated candidates never reach synthesis.
pub fn retrieve_hybrid<S, E>(
    store: &S,
    embedder: &E,
    query: &str,
    config: &HybridSearchConfig,
) -> Result<Vec<RankedChunkHit>, RagError>
where
    S: KnowledgeStore + ?Sized,
    E: EmbeddingEngine + ?Sized,
{
    let trimmed = query.trim();
    if trimmed.is_empty() || config.final_limit == 0 {
        return Ok(Vec::new());
    }

    let mut vector_mismatch = false;
    if let Err(err) = check_embedding_index_meta(store, embedder) {
        if config.strict_embedding_match {
            return Err(err);
        }
        if let RagError::EmbeddingDimensionMismatch {
            ref expected_model,
            expected_dim,
            ref found_model,
            found_dim,
        } = err
        {
            tracing::info!(
                expected_model = %expected_model,
                expected_dim,
                found_model = %found_model,
                found_dim,
                "embedding index rebuild pending; serving FTS5 lexical hits"
            );
        }
        vector_mismatch = true;
    }

    let query_tokens = content_tokens(trimmed);
    if query_tokens.is_empty() {
        return Ok(Vec::new());
    }
    let lexical_query = query_tokens.iter().cloned().collect::<Vec<_>>().join(" ");

    let lexical_hits = store
        .search_chunks_lexical(&lexical_query, config.lexical_limit)
        .map_err(|err| RagError::IndexFailed(err.to_string()))?;

    let raw_vector_hits = if vector_mismatch {
        Vec::new()
    } else {
        let query_vec = embedder
            .embed(trimmed)
            .map_err(|err| RagError::IndexFailed(format!("embed query: {err}")))?;
        store
            .search_chunks_vector(&query_vec, embedder.model_id(), config.vector_limit)
            .map_err(|err| RagError::IndexFailed(err.to_string()))?
    };

    let vector_scores: HashMap<String, f64> = raw_vector_hits
        .iter()
        .map(|h| (h.chunk_id.as_str().to_owned(), h.score))
        .collect();
    let lexical_ids: HashSet<String> = lexical_hits
        .iter()
        .map(|h| h.chunk_id.as_str().to_owned())
        .collect();

    let pruned_vector_hits: Vec<RankedChunkHit> = raw_vector_hits
        .into_iter()
        .filter(|h| h.score >= config.min_vector_score)
        .collect();

    let fused = fuse_rrf(
        &lexical_hits,
        &pruned_vector_hits,
        config.rrf_k,
        config.lexical_limit.max(config.vector_limit),
    );

    let mut reranked: Vec<RankedChunkHit> = fused
        .into_iter()
        .filter_map(|mut hit| {
            let cid = hit.chunk_id.as_str();
            let vec_score = vector_scores.get(cid).copied().unwrap_or(0.0);
            let overlap = lexical_overlap_ratio(&query_tokens, &hit.snippet);
            let in_both = lexical_ids.contains(cid) && vec_score >= config.min_vector_score;

            let passes_gate = overlap >= config.min_lexical_overlap
                || (vec_score >= (config.min_vector_score + 0.16) && overlap > 0.0);
            if !passes_gate {
                return None;
            }

            let dual_bonus = if in_both { 0.05 } else { 0.0 };
            hit.score = hit.score + (overlap * 0.45) + (vec_score.max(0.0) * 0.35) + dual_bonus;
            Some(hit)
        })
        .collect();

    reranked.sort_by(|a, b| b.score.total_cmp(&a.score));
    reranked.truncate(config.final_limit);
    Ok(reranked)
}
