use khairn_domain::{SettingsRepository, ThemePreference, UserSettings};
use serde::Deserialize;
use tauri::State;

use crate::app_state::AppState;
use crate::ipc_error::IpcError;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSettingsInput {
    pub retain_audio_by_default: Option<bool>,
    pub theme: Option<ThemePreference>,
}

#[tauri::command]
pub fn settings_get(state: State<'_, AppState>) -> Result<UserSettings, IpcError> {
    Ok(state.db.get_settings()?)
}

#[tauri::command]
pub fn settings_update(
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
    Ok(state.db.update_settings(&current)?)
}
