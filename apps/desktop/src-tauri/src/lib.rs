pub mod app_state;
pub mod commands;
pub mod events;
pub mod ipc_error;

use app_state::AppState;

pub fn run() {
    let state = match AppState::bootstrap() {
        Ok(s) => s,
        Err(err) => {
            tracing::error!("failed to bootstrap khairn state: {err}");
            std::process::exit(1);
        }
    };

    let result = tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::meeting::meeting_start,
            commands::meeting::meeting_stop,
            commands::meeting::meeting_list,
            commands::meeting::meeting_delete_audio,
            commands::history::history_search,
            commands::transcript::transcript_list,
            commands::notes::notes_upsert_shorthand,
            commands::notes::notes_enhance_now,
            commands::notes::notes_export_markdown,
            commands::settings::settings_get,
            commands::settings::settings_update,
            commands::models::models_get_hardware_probe,
            commands::models::models_set_loopback_endpoint,
        ])
        .run(tauri::generate_context!());

    if let Err(err) = result {
        tracing::error!("error running khairn desktop app: {err}");
        std::process::exit(1);
    }
}
