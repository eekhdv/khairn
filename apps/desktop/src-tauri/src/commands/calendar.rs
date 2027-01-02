use std::time::{SystemTime, UNIX_EPOCH};

use khairn_domain::{CalendarSourceConfig, CalendarSourceKind, SettingsRepository};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::app_state::AppState;
use crate::calendar::{
    load_upcoming_calendar_events, validate_calendar_source, CalendarSourceValidation,
    CalendarUpcomingResponse,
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
pub struct ListUpcomingInput {
    pub window_hours: Option<u16>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidateSourceInput {
    pub kind: CalendarSourceKind,
    pub path_or_url: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PickedCalendarPathResponse {
    pub path: Option<String>,
}

#[tauri::command]
pub fn calendar_list_upcoming(
    state: State<'_, AppState>,
    input: Option<ListUpcomingInput>,
) -> Result<CalendarUpcomingResponse, IpcError> {
    let settings = state.db.get_settings()?;
    if !settings.calendar_enabled {
        return Ok(CalendarUpcomingResponse {
            events: Vec::new(),
            next_event: None,
            macos_permission: if cfg!(target_os = "macos") {
                "notDetermined".to_owned()
            } else {
                "unsupported".to_owned()
            },
            warnings: Vec::new(),
        });
    }
    let hours = input.and_then(|i| i.window_hours).unwrap_or(24);
    Ok(load_upcoming_calendar_events(
        &settings,
        now_ms(),
        hours,
        false,
        Some(&state.macos_calendar_permission),
    ))
}

#[tauri::command]
pub fn calendar_request_macos_access(
    state: State<'_, AppState>,
) -> Result<CalendarUpcomingResponse, IpcError> {
    let mut settings = state.db.get_settings()?;
    let resp = load_upcoming_calendar_events(
        &settings,
        now_ms(),
        24,
        true,
        Some(&state.macos_calendar_permission),
    );
    if resp.macos_permission == "authorized"
        && !settings
            .calendar_sources
            .iter()
            .any(|s| s.kind == CalendarSourceKind::MacosEventKit)
    {
        settings.calendar_sources.push(CalendarSourceConfig {
            id: "macos-eventkit".to_owned(),
            kind: CalendarSourceKind::MacosEventKit,
            label: "macOS Calendar".to_owned(),
            path_or_url: "eventkit://local".to_owned(),
            enabled: true,
        });
        let _ = state.db.update_settings(&settings);
    }
    Ok(resp)
}

#[tauri::command]
pub fn calendar_validate_source(
    input: ValidateSourceInput,
) -> Result<CalendarSourceValidation, IpcError> {
    Ok(validate_calendar_source(
        input.kind,
        &input.path_or_url,
        now_ms(),
    ))
}

#[tauri::command]
pub fn calendar_pick_ics_path() -> Result<PickedCalendarPathResponse, IpcError> {
    #[cfg(target_os = "macos")]
    {
        let script = r#"POSIX path of (choose file of type {"ics", "public.calendar-event"} with prompt "Select a local .ics calendar file")"#;
        let output = std::process::Command::new("osascript")
            .args(["-e", script])
            .output()
            .map_err(|err| IpcError {
                code: "STORAGE_IO_ERROR".to_owned(),
                message: format!("Unable to open file picker: {err}"),
                retryable: false,
            })?;
        if !output.status.success() {
            return Ok(PickedCalendarPathResponse { path: None });
        }
        let chosen = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        Ok(PickedCalendarPathResponse {
            path: if chosen.is_empty() {
                None
            } else {
                Some(chosen)
            },
        })
    }

    #[cfg(target_os = "linux")]
    {
        let zenity = std::process::Command::new("zenity")
            .args([
                "--file-selection",
                "--file-filter=Calendar files (*.ics) | *.ics",
                "--title=Select local calendar file",
            ])
            .output();
        if let Ok(output) = zenity {
            if output.status.success() {
                let chosen = String::from_utf8_lossy(&output.stdout).trim().to_owned();
                return Ok(PickedCalendarPathResponse {
                    path: if chosen.is_empty() {
                        None
                    } else {
                        Some(chosen)
                    },
                });
            }
            return Ok(PickedCalendarPathResponse { path: None });
        }
        Ok(PickedCalendarPathResponse { path: None })
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        Ok(PickedCalendarPathResponse { path: None })
    }
}
