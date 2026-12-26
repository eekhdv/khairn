use khairn_domain::{
    AudioLevels, DiffOp, EnhancedBlock, MeetingId, MeetingState, TranscriptSegment,
};
use khairn_inference::RuntimeStatus;
use serde::Serialize;
use tauri::{AppHandle, Emitter};

pub const EVENT_MEETING_STATE_CHANGED: &str = "khairn://meeting/state-changed";
pub const EVENT_AUDIO_LEVELS: &str = "khairn://meeting/audio-levels";
pub const EVENT_TRANSCRIPT_SEGMENT: &str = "khairn://transcript/segment";
pub const EVENT_NOTES_ENHANCED: &str = "khairn://notes/enhanced";
pub const EVENT_MODELS_STATUS: &str = "khairn://models/status";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingStatePayload {
    pub meeting_id: MeetingId,
    pub state: MeetingState,
    pub elapsed_ms: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioLevelsPayload {
    pub meeting_id: MeetingId,
    pub mic_rms: f32,
    pub system_rms: f32,
    pub echo_risk: bool,
}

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
    pub diff_ops: Vec<DiffOp>,
}

pub fn emit_meeting_state(
    app: &AppHandle,
    meeting_id: MeetingId,
    state: MeetingState,
    elapsed_ms: i64,
) {
    if let Err(err) = app.emit(
        EVENT_MEETING_STATE_CHANGED,
        MeetingStatePayload {
            meeting_id,
            state,
            elapsed_ms,
        },
    ) {
        tracing::warn!("failed to emit meeting state event: {err}");
    }
}

pub fn emit_audio_levels(app: &AppHandle, meeting_id: MeetingId, levels: AudioLevels) {
    if let Err(err) = app.emit(
        EVENT_AUDIO_LEVELS,
        AudioLevelsPayload {
            meeting_id,
            mic_rms: levels.mic_rms,
            system_rms: levels.system_rms,
            echo_risk: levels.echo_risk,
        },
    ) {
        tracing::warn!("failed to emit audio levels event: {err}");
    }
}

pub fn emit_transcript_segment(app: &AppHandle, meeting_id: MeetingId, segment: TranscriptSegment) {
    if let Err(err) = app.emit(
        EVENT_TRANSCRIPT_SEGMENT,
        TranscriptEventPayload {
            meeting_id,
            segment,
        },
    ) {
        tracing::warn!("failed to emit transcript segment event: {err}");
    }
}

pub fn emit_notes_enhanced(app: &AppHandle, meeting_id: MeetingId, enhanced_block: EnhancedBlock) {
    let diff_ops = enhanced_block.diff_ops.clone();
    if let Err(err) = app.emit(
        EVENT_NOTES_ENHANCED,
        NotesEnhancedPayload {
            meeting_id,
            enhanced_block,
            diff_ops,
        },
    ) {
        tracing::warn!("failed to emit notes enhanced event: {err}");
    }
}

pub fn emit_models_status(app: &AppHandle, status: RuntimeStatus) {
    if let Err(err) = app.emit(EVENT_MODELS_STATUS, status) {
        tracing::warn!("failed to emit models status event: {err}");
    }
}
