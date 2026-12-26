use std::collections::{HashMap, HashSet};

use khairn_domain::{
    verify_grounded_citations, Citation, CitationId, CitationSourceKind, DocumentChunk,
    EmbeddingEngine, InferencePriority, KnowledgeStore, LlmEngine, LlmRequest, MeetingId, QaAnswer,
    QaScope, RagError, TranscriptSegment,
};

use crate::context_card_gate::{excerpt_line, format_chunk_span};
use crate::retriever::{
    content_tokens, lexical_overlap_ratio, retrieve_hybrid, HybridSearchConfig,
};

pub const NOT_FOUND_ANSWER: &str = "Not found in the current transcript or linked sources.";

const QA_SYSTEM_PROMPT: &str = "Answer concisely using ONLY the provided local excerpts. \
If the answer is not directly supported by the excerpts, respond with: \
Not found in the current transcript or linked sources.";

#[derive(Debug, Clone)]
pub struct QaRequest {
    pub request_id: String,
    pub meeting_id: Option<MeetingId>,
    pub question: String,
    pub scope: QaScope,
}

fn format_timestamp(ms: i64) -> String {
    let total_secs = ms.max(0) / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{mins:02}:{secs:02}")
}

/// Strictly grounded Q&A across active meeting transcript and/or local Knowledge Base.
/// Refuses to invoke the LLM when no local passage clears the relevance threshold.
pub fn answer_question_grounded<S, E, L, C>(
    request: &QaRequest,
    segments: &[TranscriptSegment],
    store: &S,
    embedder: &E,
    llm: &L,
    is_cancelled: C,
) -> Result<QaAnswer, RagError>
where
    S: KnowledgeStore + ?Sized,
    E: EmbeddingEngine + ?Sized,
    L: LlmEngine + ?Sized,
    C: Fn() -> bool,
{
    if is_cancelled() {
        return Err(RagError::Cancelled);
    }

    let question = request.question.trim();
    let q_tokens = content_tokens(question);
    if question.is_empty() || q_tokens.is_empty() {
        return Ok(QaAnswer {
            request_id: request.request_id.clone(),
            answer: NOT_FOUND_ANSWER.to_owned(),
            citations: Vec::new(),
            grounded: false,
        });
    }

    let mut citations = Vec::new();
    let mut valid_segment_ids = HashSet::new();
    let mut valid_chunk_ids = HashSet::new();
    let mut excerpt_lines = Vec::new();

    if matches!(request.scope, QaScope::CurrentMeeting | QaScope::All) {
        let mut ranked_segments: Vec<(f64, &TranscriptSegment)> = segments
            .iter()
            .filter(|seg| seg.is_final)
            .filter_map(|seg| {
                let overlap = lexical_overlap_ratio(&q_tokens, &seg.text);
                if overlap >= 0.25 {
                    Some((overlap, seg))
                } else {
                    None
                }
            })
            .collect();
        ranked_segments.sort_by(|a, b| b.0.total_cmp(&a.0));
        ranked_segments.truncate(3);

        for (_, seg) in ranked_segments {
            let excerpt = excerpt_line(&seg.text, 160);
            valid_segment_ids.insert(seg.id.as_str().to_owned());
            excerpt_lines.push(format!("- {excerpt}"));
            citations.push(Citation {
                id: CitationId::new(),
                source_kind: CitationSourceKind::TranscriptSegment,
                source_id: seg.id.as_str().to_owned(),
                span: format_timestamp(seg.start_ms),
                quote_excerpt: excerpt,
            });
        }
    }

    if matches!(request.scope, QaScope::KnowledgeBase | QaScope::All) {
        let hits = retrieve_hybrid(store, embedder, question, &HybridSearchConfig::default())?;
        let chunk_ids: Vec<_> = hits.iter().map(|h| h.chunk_id.clone()).collect();
        let hydrated: HashMap<String, DocumentChunk> = store
            .get_chunks_by_ids(&chunk_ids)
            .map_err(|err| RagError::IndexFailed(err.to_string()))?
            .into_iter()
            .map(|c| (c.id.as_str().to_owned(), c))
            .collect();

        for hit in hits.into_iter().take(3) {
            let Some(chunk) = hydrated.get(hit.chunk_id.as_str()) else {
                continue;
            };
            let excerpt = excerpt_line(&chunk.content, 160);
            valid_chunk_ids.insert(chunk.id.as_str().to_owned());
            excerpt_lines.push(format!("- {excerpt}"));
            citations.push(Citation {
                id: CitationId::new(),
                source_kind: CitationSourceKind::KnowledgeChunk,
                source_id: chunk.id.as_str().to_owned(),
                span: format_chunk_span(chunk),
                quote_excerpt: excerpt,
            });
        }
    }

    if citations.is_empty() {
        return Ok(QaAnswer {
            request_id: request.request_id.clone(),
            answer: NOT_FOUND_ANSWER.to_owned(),
            citations: Vec::new(),
            grounded: false,
        });
    }

    verify_grounded_citations(&citations, &valid_segment_ids, &valid_chunk_ids)
        .map_err(RagError::UngroundedCitation)?;

    if is_cancelled() {
        return Err(RagError::Cancelled);
    }

    let user_prompt = format!(
        "Question: {question}\n\nLocal excerpts:\n{}\n",
        excerpt_lines.join("\n")
    );
    let response = llm
        .generate(&LlmRequest {
            priority: InferencePriority::P1Interactive,
            system_prompt: QA_SYSTEM_PROMPT.to_owned(),
            user_prompt,
            shorthand_anchor: None,
            max_tokens: 256,
        })
        .map_err(|err| RagError::IndexFailed(format!("qa inference failed: {err}")))?;

    if is_cancelled() {
        return Err(RagError::Cancelled);
    }

    Ok(QaAnswer {
        request_id: request.request_id.clone(),
        answer: response.text.trim().to_owned(),
        citations,
        grounded: true,
    })
}
