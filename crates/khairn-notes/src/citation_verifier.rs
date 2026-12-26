use std::collections::HashSet;

use khairn_domain::{verify_grounded_citations, Citation, NotesError};

/// Enforces Khairn's Grounded Citations Law (ADR-0004): every citation must point to an
/// actual local transcript segment ID or indexed document chunk ID.
pub fn verify_citations(
    citations: &[Citation],
    valid_segment_ids: &HashSet<String>,
    valid_chunk_ids: &HashSet<String>,
) -> Result<(), NotesError> {
    verify_grounded_citations(citations, valid_segment_ids, valid_chunk_ids)
        .map_err(NotesError::UngroundedCitation)
}

#[cfg(test)]
mod tests {
    use khairn_domain::{CitationId, CitationSourceKind};

    use super::*;

    #[test]
    fn given_hallucinated_chunk_id_when_verified_then_returns_ungrounded_error() {
        let citations = vec![Citation {
            id: CitationId::new(),
            source_kind: CitationSourceKind::KnowledgeChunk,
            source_id: "ghost-chunk-999".to_owned(),
            span: "p.4".to_owned(),
            quote_excerpt: "invented fact".to_owned(),
        }];
        let res = verify_citations(&citations, &HashSet::new(), &HashSet::new());
        assert_eq!(
            res,
            Err(NotesError::UngroundedCitation("ghost-chunk-999".to_owned()))
        );
    }

    #[test]
    fn given_real_segment_and_chunk_ids_when_verified_then_succeeds() {
        let seg_ids = HashSet::from(["seg-1".to_owned()]);
        let chunk_ids = HashSet::from(["chunk-1".to_owned()]);
        let citations = vec![
            Citation {
                id: CitationId::new(),
                source_kind: CitationSourceKind::TranscriptSegment,
                source_id: "seg-1".to_owned(),
                span: "00:12".to_owned(),
                quote_excerpt: "Agreed on June 15".to_owned(),
            },
            Citation {
                id: CitationId::new(),
                source_kind: CitationSourceKind::KnowledgeChunk,
                source_id: "chunk-1".to_owned(),
                span: "L1-L4".to_owned(),
                quote_excerpt: "Enterprise tier".to_owned(),
            },
        ];
        assert!(verify_citations(&citations, &seg_ids, &chunk_ids).is_ok());
    }
}
