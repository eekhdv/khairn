use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use khairn_domain::{
    KnowledgeSource, KnowledgeStore, RankedChunkHit, SettingsRepository, SourceId,
};
use khairn_inference::resolve_embedding_engine_with_models_dir;
use khairn_rag::{index_local_source, retrieve_hybrid, HybridSearchConfig};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::app_state::AppState;
use crate::events::emit_kb_index_progress;
use crate::ipc_error::IpcError;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(0))
        .unwrap_or(0)
}

fn parse_source_id(raw: &str) -> Result<SourceId, IpcError> {
    SourceId::try_from_str(raw).map_err(|e| IpcError {
        code: "VALIDATION_ERROR".to_owned(),
        message: e.to_string(),
        retryable: false,
    })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddSourceInput {
    pub path: String,
    pub label: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceIdInput {
    pub source_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchKbInput {
    pub query: String,
    pub limit: Option<usize>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemovedSourceResponse {
    pub removed: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReindexQueuedResponse {
    pub queued: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PickedPathResponse {
    pub path: Option<String>,
}

#[tauri::command]
pub fn kb_add_source(
    app: AppHandle,
    state: State<'_, AppState>,
    input: AddSourceInput,
) -> Result<KnowledgeSource, IpcError> {
    let trimmed = input.path.trim();
    if trimmed.is_empty() {
        return Err(IpcError {
            code: "VALIDATION_ERROR".to_owned(),
            message: "Source path must not be empty.".to_owned(),
            retryable: false,
        });
    }
    let settings = state.db.get_settings()?;
    let embedder =
        resolve_embedding_engine_with_models_dir(&settings, &state.paths.models_dir, None)?;
    let (source, _) = index_local_source(
        &state.db,
        embedder.as_ref(),
        Path::new(trimmed),
        input.label.as_deref(),
        now_ms(),
        |progress| emit_kb_index_progress(&app, progress.clone()),
    )?;
    Ok(source)
}

#[tauri::command]
pub fn kb_remove_source(
    state: State<'_, AppState>,
    input: SourceIdInput,
) -> Result<RemovedSourceResponse, IpcError> {
    let source_id = parse_source_id(&input.source_id)?;
    state.db.remove_source(&source_id)?;
    Ok(RemovedSourceResponse { removed: true })
}

#[tauri::command]
pub fn kb_list_sources(state: State<'_, AppState>) -> Result<Vec<KnowledgeSource>, IpcError> {
    Ok(state.db.list_sources()?)
}

#[tauri::command]
pub fn kb_reindex_source(
    app: AppHandle,
    state: State<'_, AppState>,
    input: SourceIdInput,
) -> Result<ReindexQueuedResponse, IpcError> {
    let source_id = parse_source_id(&input.source_id)?;
    let existing = state.db.get_source(&source_id)?;
    let settings = state.db.get_settings()?;
    let embedder =
        resolve_embedding_engine_with_models_dir(&settings, &state.paths.models_dir, None)?;
    index_local_source(
        &state.db,
        embedder.as_ref(),
        Path::new(&existing.path),
        Some(&existing.label),
        now_ms(),
        |progress| emit_kb_index_progress(&app, progress.clone()),
    )?;
    Ok(ReindexQueuedResponse { queued: true })
}

#[tauri::command]
pub fn kb_search(
    state: State<'_, AppState>,
    input: SearchKbInput,
) -> Result<Vec<RankedChunkHit>, IpcError> {
    let settings = state.db.get_settings()?;
    let embedder =
        resolve_embedding_engine_with_models_dir(&settings, &state.paths.models_dir, None)?;
    let mut cfg = HybridSearchConfig::default();
    if let Some(limit) = input.limit {
        cfg.final_limit = limit.clamp(1, 20);
    }
    Ok(retrieve_hybrid(
        &state.db,
        embedder.as_ref(),
        &input.query,
        &cfg,
    )?)
}

#[tauri::command]
pub fn kb_pick_path() -> Result<PickedPathResponse, IpcError> {
    #[cfg(target_os = "macos")]
    {
        let output = std::process::Command::new("/usr/bin/osascript")
            .args([
                "-e",
                "POSIX path of (choose folder with prompt \"Select a local folder for Khairn\")",
            ])
            .output()
            .map_err(|err| IpcError {
                code: "STORAGE_IO_ERROR".to_owned(),
                message: format!("Unable to open folder picker: {err}"),
                retryable: false,
            })?;
        if !output.status.success() {
            return Ok(PickedPathResponse { path: None });
        }
        let chosen = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        let cleaned = if chosen.len() > 1 {
            chosen.trim_end_matches('/').to_owned()
        } else {
            chosen
        };
        Ok(PickedPathResponse {
            path: if cleaned.is_empty() {
                None
            } else {
                Some(cleaned)
            },
        })
    }

    #[cfg(target_os = "linux")]
    {
        let zenity = std::process::Command::new("zenity")
            .args(["--file-selection", "--directory", "--title=Select folder"])
            .output();
        if let Ok(output) = zenity {
            if output.status.success() {
                let chosen = String::from_utf8_lossy(&output.stdout).trim().to_owned();
                return Ok(PickedPathResponse {
                    path: if chosen.is_empty() {
                        None
                    } else {
                        Some(chosen)
                    },
                });
            }
            return Ok(PickedPathResponse { path: None });
        }
        let kdialog = std::process::Command::new("kdialog")
            .args(["--getexistingdirectory"])
            .output();
        if let Ok(output) = kdialog {
            if output.status.success() {
                let chosen = String::from_utf8_lossy(&output.stdout).trim().to_owned();
                return Ok(PickedPathResponse {
                    path: if chosen.is_empty() {
                        None
                    } else {
                        Some(chosen)
                    },
                });
            }
            return Ok(PickedPathResponse { path: None });
        }
        Ok(PickedPathResponse { path: None })
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        Ok(PickedPathResponse { path: None })
    }
}
