use serde::{Deserialize, Serialize};

use crate::ids::{EnhancedBlockId, MeetingId, SegmentId, ShorthandBlockId};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShorthandBlock {
    pub id: ShorthandBlockId,
    pub meeting_id: MeetingId,
    pub order_index: i64,
    pub text: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DiffOpKind {
    Equal,
    Insert,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffOp {
    pub kind: DiffOpKind,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnhancedBlock {
    pub id: EnhancedBlockId,
    pub shorthand_block_id: ShorthandBlockId,
    pub meeting_id: MeetingId,
    pub revision: u32,
    pub content: String,
    pub diff_ops: Vec<DiffOp>,
    pub source_segment_ids: Vec<SegmentId>,
    pub model_id: String,
    pub created_at_ms: i64,
}
