use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use khairn_domain::{
    ContextCardRepository, InferencePriority, MeetingId, MeetingRepository, SettingsRepository,
    ShorthandBlock, ShorthandBlockId,
};
use khairn_inference::resolve_llm_engine_with_models_dir;
use khairn_notes::{export_meeting_markdown, synthesize_meeting_notes, synthesize_meeting_summary};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::app_state::AppState;
use crate::commands::models::build_runtime_status;
use crate::events::{
    emit_models_status, emit_notes_enhanced, emit_shorthand_changed, ShorthandChangedPayload,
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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedMarkdownResponse {
    pub saved_path: String,
    pub filename: String,
    pub markdown: String,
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

fn exports_dir(state: &AppState) -> PathBuf {
    if let Some(home) = std::env::var_os("HOME") {
        let downloads = PathBuf::from(home).join("Downloads");
        if downloads.is_dir() {
            return downloads;
        }
    }
    state.paths.data_dir.join("exports")
}

fn allowed_export_roots(state: &AppState) -> Vec<PathBuf> {
    let mut roots = vec![state.paths.data_dir.join("exports")];
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(home).join("Downloads"));
    }
    roots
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
pub fn notes_save_markdown_file(
    state: State<'_, AppState>,
    input: EnhanceInput,
) -> Result<SavedMarkdownResponse, IpcError> {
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

    let dir = exports_dir(&state);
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
        saved_path: dest.to_string_lossy().into_owned(),
        filename,
        markdown,
    })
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
