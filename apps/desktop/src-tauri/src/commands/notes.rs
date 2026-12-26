use std::time::{SystemTime, UNIX_EPOCH};

use khairn_domain::{
    ContextCardRepository, InferencePriority, MeetingId, MeetingRepository, SettingsRepository,
    ShorthandBlock, ShorthandBlockId,
};
use khairn_inference::{default_ollama_model, resolve_llm_engine, RuntimeStatus};
use khairn_notes::{export_meeting_markdown, synthesize_meeting_notes};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::app_state::AppState;
use crate::events::{emit_models_status, emit_notes_enhanced};
use crate::ipc_error::IpcError;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(0))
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
pub struct DeleteShorthandInput {
    pub meeting_id: String,
    pub block_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnhanceInput {
    pub meeting_id: String,
    pub block_id: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnhanceResponse {
    pub queued_job_id: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeletedShorthandResponse {
    pub deleted: bool,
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
pub fn notes_delete_shorthand(
    state: State<'_, AppState>,
    input: DeleteShorthandInput,
) -> Result<DeletedShorthandResponse, IpcError> {
    let meeting_id = MeetingId::try_from_str(&input.meeting_id).map_err(|e| IpcError {
        code: "VALIDATION_ERROR".to_owned(),
        message: e.to_string(),
        retryable: false,
    })?;
    let block_id = ShorthandBlockId::try_from_str(&input.block_id).map_err(|e| IpcError {
        code: "VALIDATION_ERROR".to_owned(),
        message: e.to_string(),
        retryable: false,
    })?;
    state.db.delete_shorthand(&meeting_id, &block_id)?;
    Ok(DeletedShorthandResponse { deleted: true })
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
    let settings = state.db.get_settings()?;
    let llm = resolve_llm_engine(&settings)?;
    let job = state.scheduler.enqueue(InferencePriority::P1Interactive);

    let active_backend = if settings.loopback_endpoint.is_some() {
        format!("ollama:{}", default_ollama_model(settings.active_profile))
    } else {
        "mock-local".to_owned()
    };
    let snap = state.scheduler.snapshot();
    emit_models_status(
        &app,
        RuntimeStatus {
            active_profile: settings.active_profile,
            active_backend,
            stt_ready: true,
            llm_ready: true,
            embedder_ready: true,
            scheduler_depth: snap.total,
            scheduler: snap,
        },
    );

    let segments = state.db.list_segments(&meeting_id)?;
    let all_shorthand = state.db.list_shorthand(&meeting_id)?;
    let existing = state.db.list_enhanced_blocks(&meeting_id)?;
    let targets: Vec<ShorthandBlock> = match input.block_id {
        Some(ref id_raw) => all_shorthand
            .into_iter()
            .filter(|b| b.id.as_str() == id_raw)
            .collect(),
        None => all_shorthand,
    };

    let created = synthesize_meeting_notes(
        &targets,
        &segments,
        &existing,
        llm.as_ref(),
        || job.is_cancelled(),
        now_ms(),
    )?;

    for enhanced in created {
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
    let citations: Vec<_> = state
        .db
        .list_context_cards(&meeting_id)
        .unwrap_or_default()
        .into_iter()
        .filter(|card| !card.dismissed)
        .flat_map(|card| card.citations)
        .collect();
    let markdown = export_meeting_markdown(&meeting, &shorthand, &enhanced, &citations);
    Ok(ExportMarkdownResponse {
        markdown,
        suggested_filename: format!("{}.md", meeting.id.as_str()),
    })
}
