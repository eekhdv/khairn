use std::collections::{HashMap, HashSet};

use khairn_domain::{
    verify_grounded_citations, CardId, Citation, CitationId, CitationSourceKind, ContextCard,
    DocumentChunk, EmbeddingEngine, KnowledgeStore, MeetingId, RagError, TranscriptSegment,
};

use crate::retriever::{content_tokens, retrieve_hybrid, HybridSearchConfig};

/// Sliding-window topic-shift and cooldown gate for calm, proactive Context Cards.
/// Never surfaces duplicate chunks within a meeting and stays silent on small talk.
#[derive(Debug)]
pub struct ContextCardGate {
    window_ms: i64,
    cooldown_ms: i64,
    min_topic_shift: f64,
    min_tokens: usize,
    last_window_tokens: HashSet<String>,
    last_card_at_ms: Option<i64>,
    surfaced_chunk_ids: HashSet<String>,
}

impl Default for ContextCardGate {
    fn default() -> Self {
        Self {
            window_ms: 60_000,
            cooldown_ms: 30_000,
            min_topic_shift: 0.45,
            min_tokens: 4,
            last_window_tokens: HashSet::new(),
            last_card_at_ms: None,
            surfaced_chunk_ids: HashSet::new(),
        }
    }
}

impl ContextCardGate {
    pub fn new(window_ms: i64, cooldown_ms: i64, min_topic_shift: f64) -> Self {
        Self {
            window_ms,
            cooldown_ms,
            min_topic_shift,
            min_tokens: 4,
            last_window_tokens: HashSet::new(),
            last_card_at_ms: None,
            surfaced_chunk_ids: HashSet::new(),
        }
    }

    pub fn evaluate_window<S, E>(
        &mut self,
        meeting_id: &MeetingId,
        segments: &[TranscriptSegment],
        now_ms: i64,
        store: &S,
        embedder: &E,
    ) -> Result<Option<ContextCard>, RagError>
    where
        S: KnowledgeStore + ?Sized,
        E: EmbeddingEngine + ?Sized,
    {
        if segments.is_empty() {
            return Ok(None);
        }

        if let Some(prev_ms) = self.last_card_at_ms {
            if now_ms.saturating_sub(prev_ms) < self.cooldown_ms {
                return Ok(None);
            }
        }

        let max_end = segments.iter().map(|s| s.end_ms).max().unwrap_or(0);
        let cutoff = max_end.saturating_sub(self.window_ms);
        let window_text = segments
            .iter()
            .filter(|s| s.is_final && s.end_ms >= cutoff)
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");

        let tokens = content_tokens(&window_text);
        if tokens.len() < self.min_tokens {
            return Ok(None);
        }

        if !self.last_window_tokens.is_empty() {
            let union = self.last_window_tokens.union(&tokens).count().max(1);
            let inter = self.last_window_tokens.intersection(&tokens).count();
            let jaccard_distance = 1.0 - ((inter as f64) / (union as f64));
            if jaccard_distance < self.min_topic_shift {
                return Ok(None);
            }
        }

        let hits = retrieve_hybrid(
            store,
            embedder,
            &window_text,
            &HybridSearchConfig::default(),
        )?;
        let fresh_hits: Vec<_> = hits
            .into_iter()
            .filter(|h| !self.surfaced_chunk_ids.contains(h.chunk_id.as_str()))
            .take(2)
            .collect();

        if fresh_hits.is_empty() {
            return Ok(None);
        }

        let chunk_ids: Vec<_> = fresh_hits.iter().map(|h| h.chunk_id.clone()).collect();
        let hydrated: HashMap<String, DocumentChunk> = store
            .get_chunks_by_ids(&chunk_ids)
            .map_err(|err| RagError::IndexFailed(err.to_string()))?
            .into_iter()
            .map(|c| (c.id.as_str().to_owned(), c))
            .collect();

        let mut citations = Vec::new();
        let mut valid_chunk_ids = HashSet::new();
        let mut summary_parts = Vec::new();

        for hit in &fresh_hits {
            let Some(chunk) = hydrated.get(hit.chunk_id.as_str()) else {
                continue;
            };
            let span = format_chunk_span(chunk);
            let excerpt = excerpt_line(&chunk.content, 160);
            valid_chunk_ids.insert(chunk.id.as_str().to_owned());
            summary_parts.push(excerpt.clone());
            citations.push(Citation {
                id: CitationId::new(),
                source_kind: CitationSourceKind::KnowledgeChunk,
                source_id: chunk.id.as_str().to_owned(),
                span,
                quote_excerpt: excerpt,
            });
        }

        if citations.is_empty() {
            return Ok(None);
        }

        verify_grounded_citations(&citations, &HashSet::new(), &valid_chunk_ids)
            .map_err(RagError::UngroundedCitation)?;

        let title_source = hydrated
            .get(citations[0].source_id.as_str())
            .map(|c| c.source_id.clone());
        let title = title_source
            .and_then(|sid| store.get_source(&sid).ok())
            .map(|src| src.label)
            .unwrap_or_else(|| "Related context".to_owned());

        for citation in &citations {
            self.surfaced_chunk_ids.insert(citation.source_id.clone());
        }
        self.last_window_tokens = tokens;
        self.last_card_at_ms = Some(now_ms);

        Ok(Some(ContextCard {
            id: CardId::new(),
            meeting_id: meeting_id.clone(),
            title,
            summary: summary_parts.join(" — "),
            citations,
            pinned: false,
            dismissed: false,
            created_at_ms: now_ms,
        }))
    }
}

pub fn format_chunk_span(chunk: &DocumentChunk) -> String {
    match chunk.modality {
        khairn_domain::Modality::Slide => {
            if let Some(slide_no) = chunk.page {
                return format!("Slide {slide_no}");
            }
            return "Slide".to_owned();
        }
        khairn_domain::Modality::Image => return "Image".to_owned(),
        khairn_domain::Modality::Text => {}
    }
    if let Some(page) = chunk.page {
        return format!("p.{page}");
    }
    match (chunk.line_start, chunk.line_end) {
        (Some(start), Some(end)) if start == end => format!("L{start}"),
        (Some(start), Some(end)) => format!("L{start}-L{end}"),
        (Some(start), None) => format!("L{start}"),
        _ => "source".to_owned(),
    }
}

pub fn excerpt_line(content: &str, max_chars: usize) -> String {
    let cleaned = content
        .lines()
        .filter(|line| !(line.starts_with('[') && line.ends_with(']')))
        .collect::<Vec<_>>()
        .join(" ");
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() <= max_chars {
        collapsed
    } else {
        let mut trimmed: String = collapsed.chars().take(max_chars).collect();
        trimmed.push('…');
        trimmed
    }
}
