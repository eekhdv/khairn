use khairn_domain::{
    AudioLevels, AutoRecordStatus, Citation, ContextCard, DiffOp, EnhancedBlock, MeetingId,
    MeetingSpeaker, MeetingState, ShorthandBlock, TranscriptSegment,
};
use khairn_inference::RuntimeStatus;
use khairn_rag::IndexProgress;
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::ipc_error::IpcError;

pub const EVENT_MEETING_STATE_CHANGED: &str = "khairn://meeting/state-changed";
pub const EVENT_MEETING_SUMMARY: &str = "khairn://meeting/summary";
pub const EVENT_MEETING_SPEAKERS_CHANGED: &str = "khairn://meeting/speakers-changed";
pub const EVENT_AUDIO_LEVELS: &str = "khairn://meeting/audio-levels";
pub const EVENT_TRANSCRIPT_SEGMENT: &str = "khairn://transcript/segment";
pub const EVENT_NOTES_ENHANCED: &str = "khairn://notes/enhanced";
pub const EVENT_NOTES_SHORTHAND_CHANGED: &str = "khairn://notes/shorthand-changed";
pub const EVENT_NOTES_MARKDOWN_EXPORTED: &str = "khairn://notes/markdown-exported";
pub const EVENT_MODELS_STATUS: &str = "khairn://models/status";
pub const EVENT_MODELS_INSTALL_PROGRESS: &str = "khairn://models/install-progress";
pub const EVENT_KB_INDEX_PROGRESS: &str = "khairn://kb/index-progress";
pub const EVENT_CONTEXT_CARD: &str = "khairn://context/card";
pub const EVENT_QA_TOKEN: &str = "khairn://qa/token";
pub const EVENT_QA_COMPLETE: &str = "khairn://qa/complete";
pub const EVENT_QA_ERROR: &str = "khairn://qa/error";
pub const EVENT_AUTO_RECORD_STATE: &str = "khairn://auto-record/state";
pub const EVENT_AUTO_RECORD_PROMPT: &str = "khairn://auto-record/prompt";
pub const EVENT_MIC_METER_LEVEL: &str = "khairn://audio/mic-meter";
pub const EVENT_APP_NAVIGATE: &str = "khairn://app/navigate";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingStatePayload {
    pub meeting_id: MeetingId,
    pub state: MeetingState,
    pub elapsed_ms: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingSummaryPayload {
    pub meeting_id: MeetingId,
    pub summary: Option<String>,
    pub status: String,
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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingSpeakersChangedPayload {
    pub meeting_id: MeetingId,
    pub speakers: Vec<MeetingSpeaker>,
}

pub fn emit_meeting_speakers_changed(
    app: &AppHandle,
    meeting_id: MeetingId,
    speakers: Vec<MeetingSpeaker>,
) {
    if let Err(err) = app.emit(
        EVENT_MEETING_SPEAKERS_CHANGED,
        MeetingSpeakersChangedPayload {
            meeting_id,
            speakers,
        },
    ) {
        tracing::warn!("failed to emit meeting speakers changed event: {err}");
    }
}

pub fn emit_meeting_summary(
    app: &AppHandle,
    meeting_id: MeetingId,
    summary: Option<String>,
    status: &str,
) {
    if let Err(err) = app.emit(
        EVENT_MEETING_SUMMARY,
        MeetingSummaryPayload {
            meeting_id,
            summary,
            status: status.to_owned(),
        },
    ) {
        tracing::warn!("failed to emit meeting summary event: {err}");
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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShorthandChangedPayload {
    pub meeting_id: MeetingId,
    pub action: String,
    pub block: Option<ShorthandBlock>,
    pub block_id: String,
}

pub fn emit_shorthand_changed(app: &AppHandle, payload: ShorthandChangedPayload) {
    if let Err(err) = app.emit(EVENT_NOTES_SHORTHAND_CHANGED, payload) {
        tracing::warn!("failed to emit shorthand changed event: {err}");
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkdownExportedPayload {
    pub meeting_id: MeetingId,
    pub saved_path: String,
    pub filename: String,
}

pub fn emit_markdown_exported(app: &AppHandle, payload: MarkdownExportedPayload) {
    if let Err(err) = app.emit(EVENT_NOTES_MARKDOWN_EXPORTED, payload) {
        tracing::warn!("failed to emit markdown exported event: {err}");
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextCardPayload {
    pub meeting_id: MeetingId,
    pub card: ContextCard,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QaTokenPayload {
    pub request_id: String,
    pub delta: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QaCompletePayload {
    pub request_id: String,
    pub answer: String,
    pub citations: Vec<Citation>,
    pub grounded: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QaErrorPayload {
    pub request_id: String,
    pub error: IpcError,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInstallProgressPayload {
    pub target: String,
    pub stage: String,
    pub message: String,
    pub error: Option<String>,
    pub downloaded_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
    pub percent: Option<u8>,
    pub speed_mbps: Option<f32>,
}

pub fn emit_models_status(app: &AppHandle, status: RuntimeStatus) {
    if let Err(err) = app.emit(EVENT_MODELS_STATUS, status) {
        tracing::warn!("failed to emit models status event: {err}");
    }
}

pub fn emit_models_install_progress(app: &AppHandle, payload: ModelInstallProgressPayload) {
    if let Err(err) = app.emit(EVENT_MODELS_INSTALL_PROGRESS, payload) {
        tracing::warn!("failed to emit models install progress event: {err}");
    }
}

pub fn emit_kb_index_progress(app: &AppHandle, progress: IndexProgress) {
    if let Err(err) = app.emit(EVENT_KB_INDEX_PROGRESS, progress) {
        tracing::warn!("failed to emit kb index progress event: {err}");
    }
}

pub fn emit_context_card(app: &AppHandle, meeting_id: MeetingId, card: ContextCard) {
    if let Err(err) = app.emit(EVENT_CONTEXT_CARD, ContextCardPayload { meeting_id, card }) {
        tracing::warn!("failed to emit context card event: {err}");
    }
}

pub fn emit_qa_token(app: &AppHandle, request_id: String, delta: String) {
    if let Err(err) = app.emit(EVENT_QA_TOKEN, QaTokenPayload { request_id, delta }) {
        tracing::warn!("failed to emit qa token event: {err}");
    }
}

pub fn emit_qa_complete(
    app: &AppHandle,
    request_id: String,
    answer: String,
    citations: Vec<Citation>,
    grounded: bool,
) {
    if let Err(err) = app.emit(
        EVENT_QA_COMPLETE,
        QaCompletePayload {
            request_id,
            answer,
            citations,
            grounded,
        },
    ) {
        tracing::warn!("failed to emit qa complete event: {err}");
    }
}

pub fn emit_qa_error(app: &AppHandle, request_id: String, error: IpcError) {
    if let Err(err) = app.emit(EVENT_QA_ERROR, QaErrorPayload { request_id, error }) {
        tracing::warn!("failed to emit qa error event: {err}");
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoRecordPromptPayload {
    pub kind: String,
    pub app_label: String,
    pub meeting_id: Option<String>,
    pub message: String,
    pub auto_hide_ms: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MicMeterPayload {
    pub mic_rms: f32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppNavigatePayload {
    pub section: String,
}

pub fn emit_auto_record_state(app: &AppHandle, status: AutoRecordStatus) {
    if let Err(err) = app.emit(EVENT_AUTO_RECORD_STATE, status) {
        tracing::warn!("failed to emit auto-record state event: {err}");
    }
}

pub fn emit_auto_record_prompt(app: &AppHandle, payload: AutoRecordPromptPayload) {
    if let Err(err) = app.emit_to(
        crate::call_toast_window::CALL_TOAST_WINDOW_LABEL,
        EVENT_AUTO_RECORD_PROMPT,
        payload,
    ) {
        tracing::warn!("failed to emit auto-record prompt event: {err}");
    }
}

pub fn emit_mic_meter_level(app: &AppHandle, mic_rms: f32) {
    if let Err(err) = app.emit(EVENT_MIC_METER_LEVEL, MicMeterPayload { mic_rms }) {
        tracing::warn!("failed to emit mic meter event: {err}");
    }
}

pub fn emit_app_navigate(app: &AppHandle, section: &str) {
    if let Err(err) = app.emit(
        EVENT_APP_NAVIGATE,
        AppNavigatePayload {
            section: section.to_owned(),
        },
    ) {
        tracing::warn!("failed to emit app navigate event: {err}");
    }
}
