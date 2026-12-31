use std::time::{SystemTime, UNIX_EPOCH};

use khairn_domain::{
    normalize_grace_period_secs, normalize_stt_language, AutoRecordMode, CalendarSourceConfig,
    MeetingRepository, MeetingState, SettingsRepository, ThemePreference, UserSettings,
    WatchedAppRule,
};
use serde::Deserialize;
use tauri::{AppHandle, State};

use crate::app_state::AppState;
use crate::auto_record::AutoRecordEffect;
use crate::call_toast_window::hide_call_toast_window;
use crate::events::emit_auto_record_state;
use crate::ipc_error::IpcError;
use crate::quick_notes_window::{close_quick_notes_window, open_or_focus_quick_notes_window};
use crate::tray::sync_tray_state;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(0))
        .unwrap_or(0)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSettingsInput {
    pub retain_audio_by_default: Option<bool>,
    pub theme: Option<ThemePreference>,
    pub stt_language: Option<String>,
    pub open_quick_notes_on_record: Option<bool>,
    pub auto_record_enabled: Option<bool>,
    pub auto_record_mode: Option<AutoRecordMode>,
    pub auto_record_grace_secs: Option<u16>,
    pub watched_apps: Option<Vec<WatchedAppRule>>,
    pub suppressed_apps: Option<Vec<String>>,
    pub follow_device_switches: Option<bool>,
    pub calendar_enabled: Option<bool>,
    pub calendar_auto_title: Option<bool>,
    pub calendar_sources: Option<Vec<CalendarSourceConfig>>,
    pub diarization_enabled: Option<bool>,
}

#[tauri::command]
pub fn settings_get(state: State<'_, AppState>) -> Result<UserSettings, IpcError> {
    Ok(state.db.get_settings()?)
}

#[tauri::command]
pub fn settings_update(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateSettingsInput,
) -> Result<UserSettings, IpcError> {
    let mut current = state.db.get_settings()?;
    if let Some(retain) = input.retain_audio_by_default {
        current.retain_audio_by_default = retain;
    }
    if let Some(theme) = input.theme {
        current.theme = theme;
    }
    if let Some(ref lang) = input.stt_language {
        current.stt_language = normalize_stt_language(lang);
    }
    let quick_notes_toggled = input.open_quick_notes_on_record;
    if let Some(open_quick_notes) = quick_notes_toggled {
        current.open_quick_notes_on_record = open_quick_notes;
    }
    if let Some(enabled) = input.auto_record_enabled {
        current.auto_record_enabled = enabled;
    }
    if let Some(mode) = input.auto_record_mode {
        current.auto_record_mode = mode;
    }
    if let Some(grace) = input.auto_record_grace_secs {
        current.auto_record_grace_secs = normalize_grace_period_secs(grace);
    }
    if let Some(rules) = input.watched_apps {
        current.watched_apps = rules;
    }
    if let Some(suppressed) = input.suppressed_apps {
        current.suppressed_apps = suppressed;
    }
    if let Some(follow) = input.follow_device_switches {
        current.follow_device_switches = follow;
    }
    if let Some(cal_enabled) = input.calendar_enabled {
        current.calendar_enabled = cal_enabled;
    }
    if let Some(cal_auto_title) = input.calendar_auto_title {
        current.calendar_auto_title = cal_auto_title;
    }
    if let Some(cal_sources) = input.calendar_sources {
        if let Err(msg) = crate::calendar::validate_calendar_source_configs(&cal_sources) {
            return Err(IpcError {
                code: "NON_LOOPBACK_ENDPOINT_REJECTED".to_owned(),
                message: msg,
                retryable: false,
            });
        }
        current.calendar_sources = cal_sources;
    }
    if let Some(diar_enabled) = input.diarization_enabled {
        current.diarization_enabled = diar_enabled;
    }
    let updated = state.db.update_settings(&current)?;

    if let Ok(mut sm) = state.auto_record.lock() {
        let effects = sm.sync_settings(&updated);
        for effect in effects {
            if matches!(effect, AutoRecordEffect::HidePrompt) {
                hide_call_toast_window(&app);
            }
        }
        emit_auto_record_state(&app, sm.status(now_ms()));
    }
    sync_tray_state(&app);

    if let Some(open_quick_notes) = quick_notes_toggled {
        let has_live_session = state
            .active_recording
            .lock()
            .ok()
            .map(|g| g.is_some())
            .unwrap_or(false);
        let has_recording_meeting = has_live_session
            || state
                .db
                .list_meetings(5)
                .map(|list| {
                    list.iter()
                        .any(|m| matches!(m.state, MeetingState::Recording | MeetingState::Paused))
                })
                .unwrap_or(false);
        if has_recording_meeting {
            if open_quick_notes {
                open_or_focus_quick_notes_window(&app);
            } else {
                close_quick_notes_window(&app);
            }
        }
    }

    Ok(updated)
}
