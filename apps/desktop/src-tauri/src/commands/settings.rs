use khairn_domain::{
    normalize_stt_language, MeetingRepository, MeetingState, SettingsRepository, ThemePreference,
    UserSettings,
};
use serde::Deserialize;
use tauri::{AppHandle, State};

use crate::app_state::AppState;
use crate::ipc_error::IpcError;
use crate::quick_notes_window::{close_quick_notes_window, open_or_focus_quick_notes_window};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSettingsInput {
    pub retain_audio_by_default: Option<bool>,
    pub theme: Option<ThemePreference>,
    pub stt_language: Option<String>,
    pub open_quick_notes_on_record: Option<bool>,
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
    let updated = state.db.update_settings(&current)?;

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
                .map(|list| list.iter().any(|m| m.state == MeetingState::Recording))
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
