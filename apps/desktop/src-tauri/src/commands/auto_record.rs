use std::time::{SystemTime, UNIX_EPOCH};

use khairn_audio::MicLevelProbeHandle;
use khairn_domain::{
    AutoRecordStatus, CaptureMode, MeetingId, MeetingSummary, RecordingTrigger, SettingsRepository,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::app_state::AppState;
use crate::auto_record::format_auto_meeting_title;
use crate::call_toast_window::hide_call_toast_window;
use crate::commands::meeting::{start_meeting_internal, stop_meeting_internal, StartMeetingInput};
use crate::events::{emit_auto_record_state, emit_mic_meter_level};
use crate::ipc_error::IpcError;
use crate::tray::sync_tray_state;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(0))
        .unwrap_or(0)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppIdInput {
    pub app_id: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OkResponse {
    pub ok: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MicMeterStartedResponse {
    pub active: bool,
    pub reused_recording: bool,
}

#[tauri::command]
pub fn auto_record_get_status(state: State<'_, AppState>) -> Result<AutoRecordStatus, IpcError> {
    let sm = state.auto_record.lock().map_err(|_| IpcError {
        code: "STORAGE_IO_ERROR".to_owned(),
        message: "Auto-record state lock unavailable.".to_owned(),
        retryable: true,
    })?;
    Ok(sm.status(now_ms()))
}

#[tauri::command]
pub fn auto_record_accept_prompt(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<MeetingSummary>, IpcError> {
    let pending = state
        .auto_record
        .lock()
        .ok()
        .and_then(|sm| sm.pending_prompt_call());
    hide_call_toast_window(&app);

    let Some(call) = pending else {
        return Ok(None);
    };
    let title = format_auto_meeting_title(&call.app_label, now_ms());
    let summary = start_meeting_internal(
        &app,
        &state,
        StartMeetingInput {
            title: Some(title),
            capture_mode: CaptureMode::Dual,
            resume_draft_meeting_id: None,
            trigger_source: Some(RecordingTrigger::Auto),
            detected_app: Some(call.app_label.clone()),
        },
        Some(call),
    )?;
    Ok(Some(summary))
}

#[tauri::command]
pub fn auto_record_ignore_prompt(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AutoRecordStatus, IpcError> {
    hide_call_toast_window(&app);
    let ts = now_ms();
    let status = state
        .auto_record
        .lock()
        .map_err(|_| IpcError {
            code: "STORAGE_IO_ERROR".to_owned(),
            message: "Auto-record state lock unavailable.".to_owned(),
            retryable: true,
        })
        .map(|mut sm| {
            let _ = sm.on_ignore_prompt(ts);
            sm.status(ts)
        })?;
    emit_auto_record_state(&app, status.clone());
    sync_tray_state(&app);
    Ok(status)
}

#[tauri::command]
pub fn auto_record_keep_recording(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AutoRecordStatus, IpcError> {
    let ts = now_ms();
    let status = state
        .auto_record
        .lock()
        .map_err(|_| IpcError {
            code: "STORAGE_IO_ERROR".to_owned(),
            message: "Auto-record state lock unavailable.".to_owned(),
            retryable: true,
        })
        .map(|mut sm| {
            let _ = sm.on_keep_recording();
            sm.status(ts)
        })?;
    emit_auto_record_state(&app, status.clone());
    sync_tray_state(&app);
    Ok(status)
}

#[tauri::command]
pub fn auto_record_stop_now(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<MeetingSummary>, IpcError> {
    let active_id: Option<MeetingId> = state
        .active_recording
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|s| s.meeting_id.clone()));
    let Some(id) = active_id else {
        return Ok(None);
    };
    Ok(Some(stop_meeting_internal(&app, &state, &id)?))
}

#[tauri::command]
pub fn auto_record_unsuppress_app(
    app: AppHandle,
    state: State<'_, AppState>,
    input: AppIdInput,
) -> Result<AutoRecordStatus, IpcError> {
    let clean = input.app_id.trim();
    let mut settings = state.db.get_settings()?;
    settings
        .suppressed_apps
        .retain(|s| !s.eq_ignore_ascii_case(clean));
    let _ = state.db.update_settings(&settings)?;

    let ts = now_ms();
    let status = state
        .auto_record
        .lock()
        .map_err(|_| IpcError {
            code: "STORAGE_IO_ERROR".to_owned(),
            message: "Auto-record state lock unavailable.".to_owned(),
            retryable: true,
        })
        .map(|mut sm| {
            sm.on_unsuppress_app(clean);
            sm.status(ts)
        })?;
    emit_auto_record_state(&app, status.clone());
    sync_tray_state(&app);
    Ok(status)
}

#[tauri::command]
pub fn audio_start_mic_meter(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<MicMeterStartedResponse, IpcError> {
    // Reuse existing recording stream levels instead of opening a second mic handle.
    let recording_active = state
        .active_recording
        .lock()
        .ok()
        .is_some_and(|g| g.is_some());
    if recording_active {
        return Ok(MicMeterStartedResponse {
            active: true,
            reused_recording: true,
        });
    }

    let mut slot = state.active_mic_meter.lock().map_err(|_| IpcError {
        code: "STORAGE_IO_ERROR".to_owned(),
        message: "Mic meter lock unavailable.".to_owned(),
        retryable: true,
    })?;
    if slot.is_some() {
        return Ok(MicMeterStartedResponse {
            active: true,
            reused_recording: false,
        });
    }

    let emit_app = app.clone();
    let handle = MicLevelProbeHandle::start(move |rms| {
        emit_mic_meter_level(&emit_app, rms);
    })?;
    *slot = Some(handle);
    Ok(MicMeterStartedResponse {
        active: true,
        reused_recording: false,
    })
}

#[tauri::command]
pub fn audio_stop_mic_meter(state: State<'_, AppState>) -> Result<OkResponse, IpcError> {
    state.stop_mic_meter();
    Ok(OkResponse { ok: true })
}
