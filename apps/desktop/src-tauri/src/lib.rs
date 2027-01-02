pub mod app_state;
pub mod auto_record;
pub mod calendar;
pub mod call_toast_window;
pub mod commands;
pub mod events;
pub mod ipc_error;
pub mod quick_notes_window;
pub mod tray;

use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use app_state::AppState;
use auto_record::AutoRecordEffect;
use call_toast_window::{hide_call_toast_window, show_call_toast_window};
use commands::meeting::{start_meeting_internal, stop_meeting_internal, StartMeetingInput};
use events::{emit_auto_record_state, AutoRecordPromptPayload};
use khairn_audio::{match_watched_call, SystemCallDetector};
use khairn_domain::{
    AutoRecordPhase, CallDetectorPort, CaptureMode, RecordingTrigger, SettingsRepository,
};
use quick_notes_window::close_quick_notes_window;
use tauri::{AppHandle, Manager, WindowEvent};
use tracing_subscriber::EnvFilter;
use tray::sync_tray_state;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(0))
        .unwrap_or(0)
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();
}

fn spawn_auto_record_watcher(app: AppHandle) {
    thread::spawn(move || {
        let detector = SystemCallDetector::new();
        let self_pid = std::process::id();
        let mut last_phase: Option<AutoRecordPhase> = None;
        let mut last_grace: Option<u16> = None;

        loop {
            thread::sleep(Duration::from_millis(1_500));
            let state = app.state::<AppState>();
            if state.is_quitting.load(Ordering::Acquire) {
                break;
            }

            let should_poll = state
                .auto_record
                .lock()
                .ok()
                .is_some_and(|sm| sm.should_poll());
            if !should_poll {
                continue;
            }

            let Ok(settings) = state.db.get_settings() else {
                continue;
            };
            let clients = detector.active_clients();
            let detected = match_watched_call(
                &clients,
                &settings.watched_apps,
                &settings.suppressed_apps,
                self_pid,
            );
            let ts = now_ms();
            let (effects, status) = match state.auto_record.lock() {
                Ok(mut sm) => {
                    let fx = sm.poll(detected, ts);
                    let st = sm.status(ts);
                    (fx, st)
                }
                Err(_) => continue,
            };

            if last_phase != Some(status.phase) || last_grace != status.grace_remaining_secs {
                last_phase = Some(status.phase);
                last_grace = status.grace_remaining_secs;
                emit_auto_record_state(&app, status);
                sync_tray_state(&app);
            }

            for effect in effects {
                match effect {
                    AutoRecordEffect::ShowAskPrompt { call } => {
                        show_call_toast_window(
                            &app,
                            AutoRecordPromptPayload {
                                kind: "ask".to_owned(),
                                app_label: call.app_label,
                                meeting_id: None,
                                message: "Start recording this call?".to_owned(),
                                auto_hide_ms: 0,
                            },
                        );
                    }
                    AutoRecordEffect::HidePrompt => {
                        hide_call_toast_window(&app);
                    }
                    AutoRecordEffect::StartAutoRecording {
                        call,
                        suggested_title,
                    } => {
                        let app_label = call.app_label.clone();
                        match start_meeting_internal(
                            &app,
                            &state,
                            StartMeetingInput {
                                title: Some(suggested_title),
                                capture_mode: CaptureMode::Dual,
                                resume_draft_meeting_id: None,
                                trigger_source: Some(RecordingTrigger::Auto),
                                detected_app: Some(app_label.clone()),
                            },
                            Some(call),
                        ) {
                            Ok(summary) => {
                                show_call_toast_window(
                                    &app,
                                    AutoRecordPromptPayload {
                                        kind: "autoStarted".to_owned(),
                                        app_label,
                                        meeting_id: Some(summary.id.to_string()),
                                        message: "Auto-started via OS audio stream".to_owned(),
                                        auto_hide_ms: 6_000,
                                    },
                                );
                            }
                            Err(err) => {
                                tracing::warn!("auto-record failed to start: {}", err.message);
                            }
                        }
                    }
                    AutoRecordEffect::StopAndSave { meeting_id } => {
                        let _ = stop_meeting_internal(&app, &state, &meeting_id);
                    }
                    AutoRecordEffect::SuppressApp { .. } => {}
                }
            }
        }
    });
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
            if let Err(err) = tray::init_tray(app.handle()) {
                tracing::warn!("unable to initialize system tray: {err}");
            }
            spawn_auto_record_watcher(app.handle().clone());
            commands::kb::spawn_background_embedding_reindex_if_needed(app.handle());
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return;
            }
            match event {
                WindowEvent::CloseRequested { api, .. } => {
                    let app_state = window.state::<AppState>();
                    let quitting = app_state.is_quitting.load(Ordering::Acquire);
                    let keep_alive = !quitting
                        && (app_state
                            .db
                            .get_settings()
                            .is_ok_and(|s| s.auto_record_enabled)
                            || app_state
                                .active_recording
                                .lock()
                                .ok()
                                .is_some_and(|g| g.is_some()));
                    if keep_alive {
                        api.prevent_close();
                        app_state.stop_mic_meter();
                        let _ = window.hide();
                    }
                }
                WindowEvent::Destroyed => {
                    let app_state = window.state::<AppState>();
                    app_state.stop_mic_meter();
                    app_state.cancel_active_model_install();
                    app_state.cancel_active_embedding_reindex();
                    let _ = app_state.stop_active_recording(None, false);
                    commands::notes::flush_queued_exports_sync(&app_state);
                    close_quick_notes_window(window.app_handle());
                    hide_call_toast_window(window.app_handle());
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::meeting::meeting_start,
            commands::meeting::meeting_pause,
            commands::meeting::meeting_resume,
            commands::meeting::meeting_stop,
            commands::meeting::meeting_discard,
            commands::meeting::meeting_get_active,
            commands::meeting::meeting_set_quick_notes_pin,
            commands::meeting::meeting_focus_main,
            commands::meeting::meeting_create_draft,
            commands::meeting::meeting_rename,
            commands::meeting::meeting_rename_speaker,
            commands::meeting::meeting_list,
            commands::meeting::meeting_get,
            commands::meeting::meeting_delete,
            commands::meeting::meeting_delete_audio,
            commands::meeting::meeting_open_audio_folder,
            commands::auto_record::auto_record_get_status,
            commands::auto_record::auto_record_accept_prompt,
            commands::auto_record::auto_record_ignore_prompt,
            commands::auto_record::auto_record_keep_recording,
            commands::auto_record::auto_record_stop_now,
            commands::auto_record::auto_record_unsuppress_app,
            commands::auto_record::audio_start_mic_meter,
            commands::auto_record::audio_stop_mic_meter,
            commands::calendar::calendar_list_upcoming,
            commands::calendar::calendar_request_macos_access,
            commands::calendar::calendar_validate_source,
            commands::calendar::calendar_pick_ics_path,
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
