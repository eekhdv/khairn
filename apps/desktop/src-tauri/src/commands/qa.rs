use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use khairn_domain::{InferencePriority, MeetingId, MeetingRepository, QaScope, SettingsRepository};
use khairn_inference::{
    resolve_embedding_engine_with_models_dir, resolve_llm_engine_with_models_dir,
};
use khairn_rag::{answer_question_grounded, needs_embedding_reindex, QaRequest};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::app_state::AppState;
use crate::commands::models::build_runtime_status;
use crate::events::{emit_models_status, emit_qa_complete, emit_qa_error, emit_qa_token};
use crate::ipc_error::IpcError;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AskQaInput {
    pub request_id: String,
    pub meeting_id: Option<String>,
    pub question: String,
    pub scope: QaScope,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CancelQaInput {
    pub request_id: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AskQaResponse {
    pub request_id: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CancelQaResponse {
    pub cancelled: bool,
}

#[tauri::command]
pub fn qa_ask(
    app: AppHandle,
    state: State<'_, AppState>,
    input: AskQaInput,
) -> Result<AskQaResponse, IpcError> {
    if input.request_id.trim().is_empty() {
        return Err(IpcError {
            code: "VALIDATION_ERROR".to_owned(),
            message: "requestId must not be empty.".to_owned(),
            retryable: false,
        });
    }

    let meeting_id = match input.meeting_id.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            Some(MeetingId::try_from_str(raw).map_err(|e| IpcError {
                code: "VALIDATION_ERROR".to_owned(),
                message: e.to_string(),
                retryable: false,
            })?)
        }
        _ => None,
    };

    let cancel_flag = Arc::new(AtomicBool::new(false));
    if let Ok(mut map) = state.qa_cancellations.lock() {
        map.insert(input.request_id.clone(), Arc::clone(&cancel_flag));
    }

    let settings = state.db.get_settings()?;
    let job = state.scheduler.enqueue(InferencePriority::P1Interactive);
    emit_models_status(&app, build_runtime_status(&state, &settings));

    let segments = match meeting_id.as_ref() {
        Some(mid) => state.db.list_segments(mid).unwrap_or_default(),
        None => Vec::new(),
    };

    let request = QaRequest {
        request_id: input.request_id.clone(),
        meeting_id,
        question: input.question,
        scope: input.scope,
    };

    let outcome = (|| -> Result<_, IpcError> {
        let embedder =
            resolve_embedding_engine_with_models_dir(&settings, &state.paths.models_dir, None)?;
        if needs_embedding_reindex(&state.db, embedder.as_ref()).unwrap_or(false) {
            crate::commands::kb::spawn_background_embedding_reindex_if_needed(&app);
        }
        let llm = resolve_llm_engine_with_models_dir(&settings, &state.paths.models_dir, None)?;
        let answer = answer_question_grounded(
            &request,
            &segments,
            &state.db,
            embedder.as_ref(),
            llm.as_ref(),
            || cancel_flag.load(Ordering::Acquire) || job.is_cancelled(),
        )?;
        Ok(answer)
    })();

    if let Ok(mut map) = state.qa_cancellations.lock() {
        map.remove(&input.request_id);
    }

    match outcome {
        Ok(ans) => {
            emit_qa_token(&app, ans.request_id.clone(), ans.answer.clone());
            emit_qa_complete(
                &app,
                ans.request_id.clone(),
                ans.answer,
                ans.citations,
                ans.grounded,
            );
            Ok(AskQaResponse {
                request_id: ans.request_id,
            })
        }
        Err(err) => {
            emit_qa_error(&app, input.request_id.clone(), err.clone());
            Err(err)
        }
    }
}

#[tauri::command]
pub fn qa_cancel(
    state: State<'_, AppState>,
    input: CancelQaInput,
) -> Result<CancelQaResponse, IpcError> {
    let cancelled = if let Ok(map) = state.qa_cancellations.lock() {
        if let Some(flag) = map.get(&input.request_id) {
            flag.store(true, Ordering::Release);
            true
        } else {
            false
        }
    } else {
        false
    };
    Ok(CancelQaResponse { cancelled })
}
