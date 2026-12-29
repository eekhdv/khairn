pub mod app_state;
pub mod commands;
pub mod events;
pub mod ipc_error;
pub mod quick_notes_window;

use app_state::AppState;
use quick_notes_window::close_quick_notes_window;
use tauri::{Manager, WindowEvent};
use tracing_subscriber::EnvFilter;

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();
}

pub fn run() {
    init_tracing();

    let state = match AppState::bootstrap() {
        Ok(s) => s,
        Err(err) => {
            tracing::error!("failed to bootstrap khairn state: {err}");
            std::process::exit(1);
        }
    };

    let result = tauri::Builder::default()
        .manage(state)
        .setup(|app| {
            commands::kb::spawn_background_embedding_reindex_if_needed(app.handle());
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" && matches!(event, WindowEvent::Destroyed) {
                let app_state = window.state::<AppState>();
                app_state.cancel_active_model_install();
                app_state.cancel_active_embedding_reindex();
                app_state.stop_active_recording(None, false);
                commands::notes::flush_queued_exports_sync(&app_state);
                close_quick_notes_window(window.app_handle());
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::meeting::meeting_start,
            commands::meeting::meeting_stop,
            commands::meeting::meeting_get_active,
            commands::meeting::meeting_set_quick_notes_pin,
            commands::meeting::meeting_focus_main,
            commands::meeting::meeting_create_draft,
            commands::meeting::meeting_rename,
            commands::meeting::meeting_list,
            commands::meeting::meeting_get,
            commands::meeting::meeting_delete,
            commands::meeting::meeting_delete_audio,
            commands::meeting::meeting_open_audio_folder,
            commands::history::history_search,
            commands::transcript::transcript_list,
            commands::notes::notes_upsert_shorthand,
            commands::notes::notes_delete_shorthand,
            commands::notes::notes_enhance_now,
            commands::notes::notes_export_markdown,
            commands::notes::notes_save_markdown_file,
            commands::notes::notes_cancel_queued_export,
            commands::notes::notes_reveal_file,
            commands::settings::settings_get,
            commands::settings::settings_update,
            commands::models::models_get_hardware_probe,
            commands::models::models_list,
            commands::models::models_get_packs,
            commands::models::models_get_status,
            commands::models::models_select_profile,
            commands::models::models_set_loopback_endpoint,
            commands::models::models_open_folder,
            commands::models::models_import_local_file,
            commands::models::models_cancel_install,
            commands::models::models_install_local,
            commands::models::models_install_profile,
            commands::kb::kb_add_source,
            commands::kb::kb_remove_source,
            commands::kb::kb_list_sources,
            commands::kb::kb_reindex_source,
            commands::kb::kb_search,
            commands::kb::kb_pick_path,
            commands::context::context_list_cards,
            commands::context::context_dismiss_card,
            commands::context::context_pin_card,
            commands::qa::qa_ask,
            commands::qa::qa_cancel,
        ])
        .run(tauri::generate_context!());

    if let Err(err) = result {
        tracing::error!("error running khairn desktop app: {err}");
        std::process::exit(1);
    }
}
