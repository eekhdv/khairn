use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use khairn_domain::{
    ContextCardRepository, InferencePriority, MeetingId, MeetingRepository, SettingsRepository,
    ShorthandBlock, ShorthandBlockId,
};
use khairn_inference::resolve_llm_engine_with_models_dir;
use khairn_notes::{export_meeting_markdown, synthesize_meeting_notes, synthesize_meeting_summary};
use khairn_storage::StorageDb;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::app_state::AppState;
use crate::commands::models::build_runtime_status;
use crate::events::{
    emit_markdown_exported, emit_meeting_summary, emit_models_status, emit_notes_enhanced,
    emit_shorthand_changed, MarkdownExportedPayload, ShorthandChangedPayload,
};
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

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveMarkdownInput {
    pub meeting_id: String,
    #[serde(default)]
    pub skip_summary_wait: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedMarkdownResponse {
    pub status: String,
    pub saved_path: Option<String>,
    pub filename: String,
    pub markdown: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CancelExportResponse {
    pub cancelled: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RevealFileInput {
    pub path: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RevealFileResponse {
    pub opened: bool,
}

fn sanitize_filename_slug(title: &str) -> String {
    let mut slug = String::new();
    let mut prev_dash = false;
    for ch in title.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !slug.is_empty() {
            slug.push('-');
            prev_dash = true;
        }
        if slug.len() >= 64 {
            break;
        }
    }
    let trimmed = slug.trim_matches('-');
    if trimmed.is_empty() {
        "khairn-meeting".to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn exports_dir_for_data(data_dir: &Path) -> PathBuf {
    if let Some(home) = std::env::var_os("HOME") {
        let downloads = PathBuf::from(home).join("Downloads");
        if downloads.is_dir() {
            return downloads;
        }
    }
    data_dir.join("exports")
}

fn allowed_export_roots(state: &AppState) -> Vec<PathBuf> {
    let mut roots = vec![state.paths.data_dir.join("exports")];
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(home).join("Downloads"));
    }
    roots
}

/// Writes the latest persisted meeting snapshot (title, summary, notes, transcript, citations)
/// to a Markdown file on disk without running any synchronous LLM inference.
pub(crate) fn write_meeting_markdown_to_disk(
    db: &StorageDb,
    data_dir: &Path,
    meeting_id: &MeetingId,
) -> Result<SavedMarkdownResponse, IpcError> {
    let meeting = db.get_meeting(meeting_id)?;
    let shorthand = db.list_shorthand(meeting_id)?;
    let enhanced = db.list_enhanced_blocks(meeting_id)?;
    let segments = db.list_segments(meeting_id)?;
    let citations: Vec<_> = db
        .list_context_cards(meeting_id)
        .unwrap_or_default()
        .into_iter()
        .filter(|card| !card.dismissed)
        .flat_map(|card| card.citations)
        .collect();
    let markdown = export_meeting_markdown(&meeting, &shorthand, &enhanced, &segments, &citations);

    let dir = exports_dir_for_data(data_dir);
    std::fs::create_dir_all(&dir).map_err(|err| IpcError {
        code: "STORAGE_IO_ERROR".to_owned(),
        message: format!("Unable to create export directory: {err}"),
        retryable: false,
    })?;

    let base = sanitize_filename_slug(&meeting.title);
    let mut filename = format!("{base}.md");
    let mut dest = dir.join(&filename);
    if dest.exists() {
        for idx in 2..=99 {
            let candidate_name = format!("{base}-{idx}.md");
            let candidate = dir.join(&candidate_name);
            if !candidate.exists() {
                filename = candidate_name;
                dest = candidate;
                break;
            }
        }
    }

    std::fs::write(&dest, markdown.as_bytes()).map_err(|err| IpcError {
        code: "STORAGE_IO_ERROR".to_owned(),
        message: format!("Unable to save markdown export: {err}"),
        retryable: false,
    })?;

    Ok(SavedMarkdownResponse {
        status: "saved".to_owned(),
        saved_path: Some(dest.to_string_lossy().into_owned()),
        filename,
        markdown: Some(markdown),
    })
}

/// Flushes any queued Markdown exports synchronously on app exit so `Cmd+Q` never drops them.
pub(crate) fn flush_queued_exports_sync(state: &AppState) {
    let pending: Vec<MeetingId> = state
        .queued_markdown_exports
        .lock()
        .ok()
        .map(|mut guard| guard.drain().collect())
        .unwrap_or_default();

    for meeting_id in pending {
        if let Err(err) =
            write_meeting_markdown_to_disk(&state.db, &state.paths.data_dir, &meeting_id)
        {
            tracing::warn!(
                "failed flushing queued markdown export on exit: {}",
                err.message
            );
        }
    }
}

/// Synthesizes the meeting summary in the background and then automatically writes any queued export.
pub(crate) fn run_summary_and_queued_export(
    app: AppHandle,
    db: StorageDb,
    models_dir: PathBuf,
    data_dir: PathBuf,
    summarizing: Arc<Mutex<HashSet<MeetingId>>>,
    queued_exports: Arc<Mutex<HashSet<MeetingId>>>,
    meeting_id: MeetingId,
) {
    let outcome = (|| -> Result<Option<String>, String> {
        let meeting = match db.get_meeting(&meeting_id) {
            Ok(m) => m,
            Err(_) => return Ok(None),
        };
        let segments = db.list_segments(&meeting_id).map_err(|e| e.to_string())?;
        let shorthand = db.list_shorthand(&meeting_id).map_err(|e| e.to_string())?;
        if segments.is_empty() && shorthand.is_empty() {
            return Ok(None);
        }
        let settings = db.get_settings().map_err(|e| e.to_string())?;
        let llm = resolve_llm_engine_with_models_dir(&settings, &models_dir, None)
            .map_err(|e| e.to_string())?;
        let summary_opt =
            synthesize_meeting_summary(&meeting.title, &segments, &shorthand, llm.as_ref())
                .map_err(|e| e.to_string())?;
        if let Some(ref text) = summary_opt {
            let _ = db
                .set_meeting_summary(&meeting_id, text)
                .map_err(|e| e.to_string())?;
        }
        Ok(summary_opt)
    })();

    if let Ok(mut guard) = summarizing.lock() {
        guard.remove(&meeting_id);
    }

    match outcome {
        Ok(Some(text)) => emit_meeting_summary(&app, meeting_id.clone(), Some(text), "ready"),
        Ok(None) => emit_meeting_summary(&app, meeting_id.clone(), None, "ready"),
        Err(err) => {
            tracing::warn!("automatic meeting summary failed: {err}");
            emit_meeting_summary(&app, meeting_id.clone(), None, "error");
        }
    }

    let should_export = queued_exports
        .lock()
        .ok()
        .map(|mut guard| guard.remove(&meeting_id))
        .unwrap_or(false);

    if should_export {
        match write_meeting_markdown_to_disk(&db, &data_dir, &meeting_id) {
            Ok(saved) => {
                if let Some(saved_path) = saved.saved_path {
                    emit_markdown_exported(
                        &app,
                        MarkdownExportedPayload {
                            meeting_id,
                            saved_path,
                            filename: saved.filename,
                        },
                    );
                }
            }
            Err(err) => {
                tracing::warn!("queued markdown export failed: {}", err.message);
            }
        }
    }
}

#[tauri::command]
pub fn notes_upsert_shorthand(
    app: AppHandle,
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
        meeting_id: meeting_id.clone(),
        order_index: input.order_index,
        text: input.text,
        created_at_ms: ts,
        updated_at_ms: ts,
    };
    state.db.upsert_shorthand(&block)?;
    emit_shorthand_changed(
        &app,
        ShorthandChangedPayload {
            meeting_id,
            action: "upserted".to_owned(),
            block: Some(block.clone()),
            block_id: block.id.as_str().to_owned(),
        },
    );
    Ok(block)
}

#[tauri::command]
pub fn notes_delete_shorthand(
    app: AppHandle,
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
    emit_shorthand_changed(
        &app,
        ShorthandChangedPayload {
            meeting_id,
            action: "deleted".to_owned(),
            block: None,
            block_id: block_id.as_str().to_owned(),
        },
    );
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
    let llm = resolve_llm_engine_with_models_dir(&settings, &state.paths.models_dir, None)?;
    let job = state.scheduler.enqueue(InferencePriority::P1Interactive);

    emit_models_status(&app, build_runtime_status(&state, &settings));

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
    let mut meeting = state.db.get_meeting(&meeting_id)?;
    let shorthand = state.db.list_shorthand(&meeting_id)?;
    let enhanced = state.db.list_enhanced_blocks(&meeting_id)?;
    let segments = state.db.list_segments(&meeting_id)?;
    if meeting.summary.is_none() && (!segments.is_empty() || !shorthand.is_empty()) {
        if let Ok(settings) = state.db.get_settings() {
            if let Ok(llm) =
                resolve_llm_engine_with_models_dir(&settings, &state.paths.models_dir, None)
            {
                if let Ok(Some(summary)) =
                    synthesize_meeting_summary(&meeting.title, &segments, &shorthand, llm.as_ref())
                {
                    if let Ok(updated) = state.db.set_meeting_summary(&meeting_id, &summary) {
                        meeting = updated;
                    } else {
                        meeting.summary = Some(summary);
                    }
                }
            }
        }
    }
    let citations: Vec<_> = state
        .db
        .list_context_cards(&meeting_id)
        .unwrap_or_default()
        .into_iter()
        .filter(|card| !card.dismissed)
        .flat_map(|card| card.citations)
        .collect();
    let markdown = export_meeting_markdown(&meeting, &shorthand, &enhanced, &segments, &citations);
    let slug = sanitize_filename_slug(&meeting.title);
    Ok(ExportMarkdownResponse {
        markdown,
        suggested_filename: format!("{slug}.md"),
    })
}

#[tauri::command]
pub async fn notes_save_markdown_file(
    state: State<'_, AppState>,
    input: SaveMarkdownInput,
) -> Result<SavedMarkdownResponse, IpcError> {
    let meeting_id = MeetingId::try_from_str(&input.meeting_id).map_err(|e| IpcError {
        code: "VALIDATION_ERROR".to_owned(),
        message: e.to_string(),
        retryable: false,
    })?;
    let db = state.db.clone();
    let data_dir = state.paths.data_dir.clone();
    let summarizing = Arc::clone(&state.summarizing_meetings);
    let queued_exports = Arc::clone(&state.queued_markdown_exports);
    let skip_summary_wait = input.skip_summary_wait;

    tauri::async_runtime::spawn_blocking(move || {
        let meeting = db.get_meeting(&meeting_id)?;
        let is_summarizing = summarizing
            .lock()
            .ok()
            .map(|guard| guard.contains(&meeting_id))
            .unwrap_or(false);

        if is_summarizing && !skip_summary_wait && meeting.summary.is_none() {
            if let Ok(mut guard) = queued_exports.lock() {
                guard.insert(meeting_id);
            }
            let slug = sanitize_filename_slug(&meeting.title);
            return Ok(SavedMarkdownResponse {
                status: "queued".to_owned(),
                saved_path: None,
                filename: format!("{slug}.md"),
                markdown: None,
            });
        }

        if let Ok(mut guard) = queued_exports.lock() {
            guard.remove(&meeting_id);
        }
        write_meeting_markdown_to_disk(&db, &data_dir, &meeting_id)
    })
    .await
    .map_err(|err| IpcError {
        code: "STORAGE_IO_ERROR".to_owned(),
        message: format!("Export worker failed: {err}"),
        retryable: true,
    })?
}

#[tauri::command]
pub fn notes_cancel_queued_export(
    state: State<'_, AppState>,
    input: EnhanceInput,
) -> Result<CancelExportResponse, IpcError> {
    let meeting_id = MeetingId::try_from_str(&input.meeting_id).map_err(|e| IpcError {
        code: "VALIDATION_ERROR".to_owned(),
        message: e.to_string(),
        retryable: false,
    })?;
    let cancelled = state
        .queued_markdown_exports
        .lock()
        .ok()
        .map(|mut guard| guard.remove(&meeting_id))
        .unwrap_or(false);
    Ok(CancelExportResponse { cancelled })
}

#[tauri::command]
pub fn notes_reveal_file(
    state: State<'_, AppState>,
    input: RevealFileInput,
) -> Result<RevealFileResponse, IpcError> {
    let target = Path::new(input.path.trim());
    if !target.exists() {
        return Err(IpcError {
            code: "NOT_FOUND".to_owned(),
            message: "The exported file no longer exists.".to_owned(),
            retryable: false,
        });
    }
    let canonical_target = target.canonicalize().map_err(|err| IpcError {
        code: "STORAGE_IO_ERROR".to_owned(),
        message: format!("Unable to resolve export file path: {err}"),
        retryable: false,
    })?;
    let in_allowed_root = allowed_export_roots(&state).into_iter().any(|root| {
        root.canonicalize()
            .map(|r| canonical_target.starts_with(&r))
            .unwrap_or(false)
    });
    if !in_allowed_root {
        return Err(IpcError {
            code: "VALIDATION_ERROR".to_owned(),
            message: "Refusing to reveal a file outside Downloads or Khairn exports.".to_owned(),
            retryable: false,
        });
    }

    #[cfg(target_os = "macos")]
    let status = std::process::Command::new("/usr/bin/open")
        .arg("-R")
        .arg(&canonical_target)
        .status();

    #[cfg(target_os = "linux")]
    let status = {
        let dir = canonical_target.parent().unwrap_or(target);
        std::process::Command::new("xdg-open").arg(dir).status()
    };

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    let status: std::io::Result<std::process::ExitStatus> = Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "revealing files is not supported on this OS",
    ));

    match status {
        Ok(exit) if exit.success() => Ok(RevealFileResponse { opened: true }),
        Ok(exit) => Err(IpcError {
            code: "STORAGE_IO_ERROR".to_owned(),
            message: format!("File manager exited with status {exit}."),
            retryable: false,
        }),
        Err(err) => Err(IpcError {
            code: "STORAGE_IO_ERROR".to_owned(),
            message: format!("Unable to reveal file: {err}"),
            retryable: false,
        }),
    }
}
