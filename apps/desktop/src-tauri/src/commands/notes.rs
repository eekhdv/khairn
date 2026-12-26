use std::time::{SystemTime, UNIX_EPOCH};

use khairn_domain::{
    InferencePriority, MeetingId, MeetingRepository, ShorthandBlock, ShorthandBlockId,
};
use khairn_notes::{export_meeting_markdown, synthesize_enhanced_block};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::app_state::AppState;
use crate::events::emit_notes_enhanced;
use crate::ipc_error::IpcError;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertShorthandInput {
    pub meeting_id: String,
    pub block_id: Option<String>,
    pub text: String,
    pub order_index: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnhanceInput {
    pub meeting_id: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnhanceResponse {
    pub queued_job_id: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportMarkdownResponse {
    pub markdown: String,
    pub suggested_filename: String,
}

#[tauri::command]
pub fn notes_upsert_shorthand(
    state: State<'_, AppState>,
    input: UpsertShorthandInput,
) -> Result<ShorthandBlock, IpcError> {
    let meeting_id = MeetingId::try_from_str(&input.meeting_id).map_err(|e| IpcError {
        code: "VALIDATION_ERROR".to_owned(),
        message: e.to_string(),
        retryable: false,
    })?;
    let id = match input.block_id {
        Some(raw) => ShorthandBlockId::try_from_str(&raw).map_err(|e| IpcError {
            code: "VALIDATION_ERROR".to_owned(),
            message: e.to_string(),
            retryable: false,
        })?,
        None => ShorthandBlockId::new(),
    };
    let ts = now_ms();
    let block = ShorthandBlock {
        id,
        meeting_id,
        order_index: input.order_index,
        text: input.text,
        created_at_ms: ts,
        updated_at_ms: ts,
    };
    state.db.upsert_shorthand(&block)?;
    Ok(block)
}

#[tauri::command]
pub fn notes_enhance_now(
    app: AppHandle,
    state: State<'_, AppState>,
    input: EnhanceInput,
) -> Result<EnhanceResponse, IpcError> {
    let meeting_id = MeetingId::try_from_str(&input.meeting_id).map_err(|e| IpcError {
        code: "VALIDATION_ERROR".to_owned(),
        message: e.to_string(),
        retryable: false,
    })?;
    let job = state.scheduler.enqueue(InferencePriority::P1Interactive);
    let segments = state.db.list_segments(&meeting_id)?;
    let shorthand = state.db.list_shorthand(&meeting_id)?;

    for block in &shorthand {
        if job.is_cancelled() {
            break;
        }
        let enhanced = synthesize_enhanced_block(block, &segments, &state.llm, 1, now_ms())?;
        state.db.save_enhanced_block(&enhanced)?;
        emit_notes_enhanced(&app, meeting_id.clone(), enhanced);
    }

    Ok(EnhanceResponse {
        queued_job_id: job.id().to_string(),
    })
}

#[tauri::command]
pub fn notes_export_markdown(
    state: State<'_, AppState>,
    input: EnhanceInput,
) -> Result<ExportMarkdownResponse, IpcError> {
    let meeting_id = MeetingId::try_from_str(&input.meeting_id).map_err(|e| IpcError {
        code: "VALIDATION_ERROR".to_owned(),
        message: e.to_string(),
        retryable: false,
    })?;
    let meeting = state.db.get_meeting(&meeting_id)?;
    let shorthand = state.db.list_shorthand(&meeting_id)?;
    let enhanced = state.db.list_enhanced_blocks(&meeting_id)?;
    let markdown = export_meeting_markdown(&meeting, &shorthand, &enhanced, &[]);
    Ok(ExportMarkdownResponse {
        markdown,
        suggested_filename: format!("{}.md", meeting.id.as_str()),
    })
}
