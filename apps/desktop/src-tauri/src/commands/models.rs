use khairn_domain::{
    HardwareProfile, HardwareProfileProbe, InstalledModel, SettingsRepository, UserSettings,
};
use khairn_inference::{
    default_litert_model_filename, default_ollama_model, discover_installed_models, probe_hardware,
    validate_loopback_endpoint, RuntimeStatus,
};
use khairn_stt::discover_whisper_runtime;
use serde::Deserialize;
use tauri::{AppHandle, State};

use crate::app_state::AppState;
use crate::events::emit_models_status;
use crate::ipc_error::IpcError;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoopbackEndpointInput {
    pub url: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectProfileInput {
    pub profile: HardwareProfile,
}

fn build_status(state: &AppState, settings: &UserSettings) -> RuntimeStatus {
    let active_backend = if settings.loopback_endpoint.is_some() {
        format!("ollama:{}", default_ollama_model(settings.active_profile))
    } else {
        let litert_name = default_litert_model_filename(settings.active_profile);
        if state.paths.models_dir.join(litert_name).is_file() {
            format!("litert-lm:{litert_name}")
        } else {
            "mock-local".to_owned()
        }
    };
    let stt_ready = discover_whisper_runtime(&state.paths.models_dir).is_some();
    let snap = state.scheduler.snapshot();
    RuntimeStatus {
        active_profile: settings.active_profile,
        active_backend,
        stt_ready,
        llm_ready: true,
        embedder_ready: true,
        scheduler_depth: snap.total,
        scheduler: snap,
    }
}

#[tauri::command]
pub fn models_get_hardware_probe() -> HardwareProfileProbe {
    probe_hardware()
}

#[tauri::command]
pub fn models_list(state: State<'_, AppState>) -> Vec<InstalledModel> {
    discover_installed_models(&state.paths.models_dir)
}

#[tauri::command]
pub fn models_get_status(state: State<'_, AppState>) -> Result<RuntimeStatus, IpcError> {
    let settings = state.db.get_settings()?;
    Ok(build_status(&state, &settings))
}

#[tauri::command]
pub fn models_select_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    input: SelectProfileInput,
) -> Result<UserSettings, IpcError> {
    let mut current = state.db.get_settings()?;
    current.active_profile = input.profile;
    let updated = state.db.update_settings(&current)?;
    emit_models_status(&app, build_status(&state, &updated));
    Ok(updated)
}

#[tauri::command]
pub fn models_set_loopback_endpoint(
    app: AppHandle,
    state: State<'_, AppState>,
    input: LoopbackEndpointInput,
) -> Result<UserSettings, IpcError> {
    let validated = match input.url {
        Some(ref raw) if !raw.trim().is_empty() => Some(validate_loopback_endpoint(raw)?),
        _ => None,
    };
    let mut current = state.db.get_settings()?;
    current.loopback_endpoint = validated;
    let updated = state.db.update_settings(&current)?;
    emit_models_status(&app, build_status(&state, &updated));
    Ok(updated)
}
