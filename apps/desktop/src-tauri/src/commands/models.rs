use khairn_domain::{HardwareProfileProbe, SettingsRepository, UserSettings};
use khairn_inference::{probe_hardware, validate_loopback_endpoint};
use serde::Deserialize;
use tauri::State;

use crate::app_state::AppState;
use crate::ipc_error::IpcError;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoopbackEndpointInput {
    pub url: Option<String>,
}

#[tauri::command]
pub fn models_get_hardware_probe() -> HardwareProfileProbe {
    probe_hardware()
}

#[tauri::command]
pub fn models_set_loopback_endpoint(
    state: State<'_, AppState>,
    input: LoopbackEndpointInput,
) -> Result<UserSettings, IpcError> {
    let validated = match input.url {
        Some(ref raw) if !raw.trim().is_empty() => Some(validate_loopback_endpoint(raw)?),
        _ => None,
    };
    let mut current = state.db.get_settings()?;
    current.loopback_endpoint = validated;
    Ok(state.db.update_settings(&current)?)
}
