use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use khairn_domain::{
    EmbeddingEngine, InferenceError, InferencePriority, KnowledgeSource, KnowledgeStore,
    RankedChunkHit, SettingsRepository, SourceId,
};
use khairn_inference::{resolve_embedding_engine_with_models_dir, InferenceScheduler};
use khairn_rag::{
    index_local_source, needs_embedding_reindex, rebuild_embeddings_for_active_model,
    retrieve_hybrid, HybridSearchConfig,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::app_state::{ActiveEmbeddingReindex, AppState};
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

/// Wraps an `EmbeddingEngine` so background `P3Ambient` re-indexing yields politely
/// whenever interactive (`P1`) or note synthesis (`P2`) work is active.
struct SchedulerYieldingEmbedder<'a> {
    inner: &'a dyn EmbeddingEngine,
    scheduler: &'a InferenceScheduler,
    cancel: &'a AtomicBool,
}

impl EmbeddingEngine for SchedulerYieldingEmbedder<'_> {
    fn model_id(&self) -> &str {
        self.inner.model_id()
    }

    fn dimension(&self) -> usize {
        self.inner.dimension()
    }

    fn embed(&self, text: &str) -> Result<Vec<f32>, InferenceError> {
        while !self.cancel.load(Ordering::Acquire) {
            let snap = self.scheduler.snapshot();
            if snap.p1 == 0 && snap.p2 == 0 {
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
        if self.cancel.load(Ordering::Acquire) {
            return Err(InferenceError::Cancelled);
        }
        let job = self.scheduler.enqueue(InferencePriority::P3Ambient);
        let result = self.inner.embed(text);
        if job.is_cancelled() && matches!(result, Err(InferenceError::Cancelled)) {
            return Err(InferenceError::Cancelled);
        }
        result
    }
}

/// Checks whether stored knowledge chunks need re-embedding for the active local model
/// and spawns a single-flight background `P3Ambient` rebuild when needed.
pub(crate) fn spawn_background_embedding_reindex_if_needed(app: &AppHandle) {
    let state = app.state::<AppState>();
    let Ok(settings) = state.db.get_settings() else {
        return;
    };
    let Ok(embedder) =
        resolve_embedding_engine_with_models_dir(&settings, &state.paths.models_dir, None)
    else {
        return;
    };
    if !needs_embedding_reindex(&state.db, embedder.as_ref()).unwrap_or(false) {
        return;
    }

    let target_model_id = embedder.model_id().to_owned();
    let target_dimension = embedder.dimension();
    let cancel_flag = Arc::new(AtomicBool::new(false));
    if let Ok(mut guard) = state.embedding_reindex_active.lock() {
        if let Some(ref active) = *guard {
            if active.model_id == target_model_id
                && active.dimension == target_dimension
                && !active.cancel.load(Ordering::Acquire)
            {
                return;
            }
            active.cancel.store(true, Ordering::Release);
        }
        *guard = Some(ActiveEmbeddingReindex {
            model_id: target_model_id,
            dimension: target_dimension,
            cancel: Arc::clone(&cancel_flag),
        });
    }

    let worker_app = app.clone();
    let worker_db = state.db.clone();
    let worker_scheduler = state.scheduler.clone();
    let worker_lock = Arc::clone(&state.embedding_reindex_lock);
    let worker_cancel = Arc::clone(&cancel_flag);
    let worker_models_dir = state.paths.models_dir.clone();
    let worker_settings = settings;

    thread::spawn(move || {
        let _guard = worker_lock.lock().unwrap_or_else(|e| e.into_inner());
        if worker_cancel.load(Ordering::Acquire) {
            return;
        }
        let Ok(worker_embedder) =
            resolve_embedding_engine_with_models_dir(&worker_settings, &worker_models_dir, None)
        else {
            return;
        };
        if !needs_embedding_reindex(&worker_db, worker_embedder.as_ref()).unwrap_or(false) {
            return;
        }

        let yielding = SchedulerYieldingEmbedder {
            inner: worker_embedder.as_ref(),
            scheduler: &worker_scheduler,
            cancel: &worker_cancel,
        };
        let result = rebuild_embeddings_for_active_model(
            &worker_db,
            &yielding,
            now_ms(),
            || worker_cancel.load(Ordering::Acquire),
            |progress| emit_kb_index_progress(&worker_app, progress.clone()),
        );
        match result {
            Ok(report) => {
                tracing::info!(
                    model_id = %report.model_id,
                    dimension = report.dimension,
                    rebuilt_chunks = report.rebuilt_chunks,
                    pruned_stale_embeddings = report.pruned_stale_embeddings,
                    affected_sources = report.affected_sources,
                    completed = report.completed,
                    "background embedding reindex finished"
                );
            }
            Err(err) => {
                tracing::warn!("background embedding reindex stopped: {err}");
            }
        }

        let app_state = worker_app.state::<AppState>();
        if let Ok(mut slot) = app_state.embedding_reindex_active.lock() {
            if let Some(ref current) = *slot {
                if Arc::ptr_eq(&current.cancel, &worker_cancel) {
                    *slot = None;
                }
            }
        };
    });
}

#[tauri::command]
pub fn kb_search(
    app: AppHandle,
    state: State<'_, AppState>,
    input: SearchKbInput,
) -> Result<Vec<RankedChunkHit>, IpcError> {
    let settings = state.db.get_settings()?;
    let embedder =
        resolve_embedding_engine_with_models_dir(&settings, &state.paths.models_dir, None)?;
    if needs_embedding_reindex(&state.db, embedder.as_ref()).unwrap_or(false) {
        spawn_background_embedding_reindex_if_needed(&app);
    }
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
