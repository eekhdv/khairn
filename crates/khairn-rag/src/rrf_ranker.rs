use std::collections::HashMap;

use khairn_domain::RankedChunkHit;

/// Fuses lexical (`FTS5`) and dense vector (`sqlite-vec`) ranked hit lists using
/// Reciprocal Rank Fusion (RRF): `score = sum(1 / (k + rank))` (ADR-0004).
pub fn fuse_rrf(
    lexical_hits: &[RankedChunkHit],
    vector_hits: &[RankedChunkHit],
    k: f64,
    limit: usize,
) -> Vec<RankedChunkHit> {
    let mut scores: HashMap<String, (f64, RankedChunkHit)> = HashMap::new();

    for (rank, hit) in lexical_hits.iter().enumerate() {
        let contrib = 1.0 / (k + (rank as f64) + 1.0);
        scores
            .entry(hit.chunk_id.as_str().to_owned())
            .and_modify(|(total, _)| *total += contrib)
            .or_insert_with(|| (contrib, hit.clone()));
    }

    for (rank, hit) in vector_hits.iter().enumerate() {
        let contrib = 1.0 / (k + (rank as f64) + 1.0);
        scores
            .entry(hit.chunk_id.as_str().to_owned())
            .and_modify(|(total, _)| *total += contrib)
            .or_insert_with(|| (contrib, hit.clone()));
    }

    let mut fused: Vec<RankedChunkHit> = scores
        .into_values()
        .map(|(score, mut hit)| {
            hit.score = score;
            hit
        })
        .collect();

    fused.sort_by(|a, b| b.score.total_cmp(&a.score));
    fused.truncate(limit);
    fused
}

#[cfg(test)]
mod tests {
    use khairn_domain::{ChunkId, SourceId};

    use super::*;

    fn hit(id: &str) -> RankedChunkHit {
        RankedChunkHit {
            chunk_id: ChunkId::try_from_str(id).unwrap_or_default(),
            source_id: SourceId::try_from_str("src-1").unwrap_or_default(),
            score: 0.0,
            snippet: id.to_owned(),
        }
    }

    #[test]
    fn given_chunk_in_both_lists_when_fused_then_promotes_shared_hit_to_top() {
        let lexical = vec![hit("lex-only"), hit("shared")];
        let vector = vec![hit("vec-only"), hit("shared")];
        let fused = fuse_rrf(&lexical, &vector, 60.0, 5);
        assert_eq!(fused[0].chunk_id.as_str(), "shared");
        assert!(fused[0].score > fused[1].score);
    }
}
