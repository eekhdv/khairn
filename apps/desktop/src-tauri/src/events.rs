use khairn_domain::{EnhancedBlock, MeetingId, TranscriptSegment};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

pub const EVENT_TRANSCRIPT_SEGMENT: &str = "khairn://transcript/segment";
pub const EVENT_NOTES_ENHANCED: &str = "khairn://notes/enhanced";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptEventPayload {
    pub meeting_id: MeetingId,
    pub segment: TranscriptSegment,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotesEnhancedPayload {
    pub meeting_id: MeetingId,
    pub enhanced_block: EnhancedBlock,
}

pub fn emit_transcript_segment(app: &AppHandle, meeting_id: MeetingId, segment: TranscriptSegment) {
    let _ = app.emit(
        EVENT_TRANSCRIPT_SEGMENT,
        TranscriptEventPayload {
            meeting_id,
            segment,
        },
    );
}

pub fn emit_notes_enhanced(app: &AppHandle, meeting_id: MeetingId, enhanced_block: EnhancedBlock) {
    let _ = app.emit(
        EVENT_NOTES_ENHANCED,
        NotesEnhancedPayload {
            meeting_id,
            enhanced_block,
        },
    );
}
