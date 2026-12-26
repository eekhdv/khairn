use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::ids::{CardId, ChunkId, CitationId, MeetingId, SourceId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Modality {
    Text,
    Image,
    Slide,
}

impl Modality {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Image => "image",
            Self::Slide => "slide",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value {
            "image" => Self::Image,
            "slide" => Self::Slide,
            _ => Self::Text,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum IndexingStatus {
    Pending,
    Indexed,
    Error,
}

impl IndexingStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Indexed => "indexed",
            Self::Error => "error",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value {
            "indexed" => Self::Indexed,
            "error" => Self::Error,
            _ => Self::Pending,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KnowledgeSource {
    pub id: SourceId,
    pub path: String,
    pub label: String,
    pub content_hash: String,
    pub status: IndexingStatus,
    pub error_message: Option<String>,
    pub updated_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentChunk {
    pub id: ChunkId,
    pub source_id: SourceId,
    pub modality: Modality,
    pub content: String,
    pub page: Option<u32>,
    pub line_start: Option<u32>,
    pub line_end: Option<u32>,
    pub blake3_hash: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CitationSourceKind {
    TranscriptSegment,
    KnowledgeChunk,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Citation {
    pub id: CitationId,
    pub source_kind: CitationSourceKind,
    pub source_id: String,
    pub span: String,
    pub quote_excerpt: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextCard {
    pub id: CardId,
    pub meeting_id: MeetingId,
    pub title: String,
    pub summary: String,
    pub citations: Vec<Citation>,
    pub pinned: bool,
    pub dismissed: bool,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RankedChunkHit {
    pub chunk_id: ChunkId,
    pub source_id: SourceId,
    pub score: f64,
    pub snippet: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmbeddingIndexMeta {
    pub embedding_model_id: String,
    pub embedding_dim: usize,
    pub updated_at_ms: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum QaScope {
    CurrentMeeting,
    KnowledgeBase,
    All,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QaAnswer {
    pub request_id: String,
    pub answer: String,
    pub citations: Vec<Citation>,
    pub grounded: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CitationOwnerKind {
    ContextCard,
    EnhancedBlock,
    QaAnswer,
}

impl CitationOwnerKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::ContextCard => "contextCard",
            Self::EnhancedBlock => "enhancedBlock",
            Self::QaAnswer => "qaAnswer",
        }
    }
}

/// Shared Grounded Citations Law validator (ADR-0004): every citation must point to an
/// existing local transcript segment ID or indexed document chunk ID.
pub fn verify_grounded_citations(
    citations: &[Citation],
    valid_segment_ids: &HashSet<String>,
    valid_chunk_ids: &HashSet<String>,
) -> Result<(), String> {
    for citation in citations {
        let exists = match citation.source_kind {
            CitationSourceKind::TranscriptSegment => {
                valid_segment_ids.contains(&citation.source_id)
            }
            CitationSourceKind::KnowledgeChunk => valid_chunk_ids.contains(&citation.source_id),
        };
        if !exists {
            return Err(citation.source_id.clone());
        }
    }
    Ok(())
}
