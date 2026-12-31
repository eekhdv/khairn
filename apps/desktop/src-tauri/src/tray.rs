use std::sync::atomic::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};

use khairn_domain::{AutoRecordPhase, SettingsRepository};
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::app_state::AppState;
use crate::call_toast_window::hide_call_toast_window;
use crate::commands::meeting::{
    discard_meeting_internal, pause_meeting_internal, resume_meeting_internal,
    stop_meeting_internal,
};
use crate::events::{emit_app_navigate, emit_auto_record_state};
use crate::quick_notes_window::close_quick_notes_window;

const TRAY_ID: &str = "khairn-tray";
const MENU_OPEN_NOTES: &str = "tray_open_notes";
const MENU_PAUSE_RESUME: &str = "tray_pause_resume";
const MENU_STOP_SAVE: &str = "tray_stop_save";
const MENU_DISCARD: &str = "tray_discard";
const MENU_AUTO_RECORD: &str = "tray_auto_record";
const MENU_QUIT: &str = "tray_quit";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayVisualState {
    Idle,
    Armed,
    Recording,
    Paused,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(0))
        .unwrap_or(0)
}

fn paint_ellipse(rgba: &mut [u8], size: usize, cx: f32, cy: f32, rx: f32, ry: f32, color: [u8; 4]) {
    for y in 0..size {
        for x in 0..size {
            let dx = (x as f32 + 0.5 - cx) / rx;
            let dy = (y as f32 + 0.5 - cy) / ry;
            let dist = dx * dx + dy * dy;
            if dist <= 1.0 {
                let alpha = if dist > 0.78 {
                    ((1.0 - dist) / 0.22).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let idx = (y * size + x) * 4;
                let dst_a = f32::from(rgba[idx + 3]) / 255.0;
                let src_a = (f32::from(color[3]) / 255.0) * alpha;
                let out_a = src_a + dst_a * (1.0 - src_a);
                if out_a > 0.0 {
                    for c in 0..3 {
                        let src_c = f32::from(color[c]) / 255.0;
                        let dst_c = f32::from(rgba[idx + c]) / 255.0;
                        let out_c = (src_c * src_a + dst_c * dst_a * (1.0 - src_a)) / out_a;
                        rgba[idx + c] = (out_c.clamp(0.0, 1.0) * 255.0) as u8;
                    }
                    rgba[idx + 3] = (out_a.clamp(0.0, 1.0) * 255.0) as u8;
                }
            }
        }
    }
}

/// Renders a crisp 32x32 RGBA tray icon: 3 stacked cairn stones + optional sage/coral status dot.
pub fn render_tray_icon(state: TrayVisualState) -> Image<'static> {
    let size = 32usize;
    let mut rgba = vec![0u8; size * size * 4];
    let stone = [148, 148, 156, 255];

    // Bottom, middle, and top cairn stones (monochrome base so it reads on light and dark bars).
    paint_ellipse(&mut rgba, size, 15.0, 23.5, 9.0, 3.3, stone);
    paint_ellipse(&mut rgba, size, 15.0, 16.0, 10.5, 2.5, stone);
    paint_ellipse(&mut rgba, size, 15.5, 9.2, 6.2, 2.8, stone);

    match state {
        TrayVisualState::Idle => {}
        TrayVisualState::Armed => {
            paint_ellipse(&mut rgba, size, 25.0, 25.0, 5.4, 5.4, [24, 24, 27, 255]);
            paint_ellipse(&mut rgba, size, 25.0, 25.0, 4.1, 4.1, [63, 158, 126, 255]);
        }
        TrayVisualState::Recording => {
            paint_ellipse(&mut rgba, size, 25.0, 25.0, 5.4, 5.4, [24, 24, 27, 255]);
            paint_ellipse(&mut rgba, size, 25.0, 25.0, 4.1, 4.1, [217, 101, 116, 255]);
        }
        TrayVisualState::Paused => {
            paint_ellipse(&mut rgba, size, 25.0, 25.0, 5.4, 5.4, [24, 24, 27, 255]);
            paint_ellipse(&mut rgba, size, 25.0, 25.0, 4.1, 4.1, [107, 124, 224, 255]);
        }
    }

    Image::new_owned(rgba, size as u32, size as u32)
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(main_win) = app.get_webview_window("main") {
        let _ = main_win.unminimize();
        let _ = main_win.show();
        let _ = main_win.set_focus();
    }
    emit_app_navigate(app, "live");
}

fn build_tray_menu(
    app: &AppHandle,
    is_active: bool,
    is_paused: bool,
    auto_enabled: bool,
) -> Result<Menu<tauri::Wry>, tauri::Error> {
    let open_notes = MenuItem::with_id(app, MENU_OPEN_NOTES, "Open notes", true, None::<&str>)?;
    let pause_label = if is_paused { "Resume" } else { "Pause" };
    let pause_resume = MenuItem::with_id(
        app,
        MENU_PAUSE_RESUME,
        pause_label,
        is_active,
        None::<&str>,
    )?;
    let stop_save = MenuItem::with_id(app, MENU_STOP_SAVE, "Stop & Save", is_active, None::<&str>)?;
    let discard = MenuItem::with_id(app, MENU_DISCARD, "Discard", is_active, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let auto_toggle = CheckMenuItem::with_id(
        app,
        MENU_AUTO_RECORD,
        "Auto-record",
        true,
        auto_enabled,
        None::<&str>,
    )?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, MENU_QUIT, "Quit Khairn", true, None::<&str>)?;
    Menu::with_items(
        app,
        &[
            &open_notes,
            &pause_resume,
            &stop_save,
            &discard,
            &sep1,
            &auto_toggle,
            &sep2,
            &quit,
        ],
    )
}

fn current_tray_snapshot(state: &AppState) -> (TrayVisualState, bool, bool, bool) {
    let sm = state.auto_record.lock().ok();
    let status = sm.as_ref().map(|m| m.status(now_ms()));
    let paused = matches!(status.as_ref().map(|s| s.phase), Some(AutoRecordPhase::Paused));
    let rec = matches!(
        status.as_ref().map(|s| s.phase),
        Some(AutoRecordPhase::Recording | AutoRecordPhase::EndingGrace)
    );
    let armed = status.as_ref().is_some_and(|s| s.enabled);
    let visual = if paused {
        TrayVisualState::Paused
    } else if rec {
        TrayVisualState::Recording
    } else if armed {
        TrayVisualState::Armed
    } else {
        TrayVisualState::Idle
    };
    (visual, rec || paused, paused, armed)
}

fn tray_tooltip(visual: TrayVisualState) -> &'static str {
    match visual {
        TrayVisualState::Idle => "Khairn",
        TrayVisualState::Armed => "Khairn · Watching for meetings",
        TrayVisualState::Recording => "Khairn · Recording",
        TrayVisualState::Paused => "Khairn · Paused",
    }
}

pub fn init_tray(app: &AppHandle) -> Result<(), tauri::Error> {
    let state = app.state::<AppState>();
    let (visual, is_active, is_paused, auto_enabled) = current_tray_snapshot(&state);

    let menu = build_tray_menu(app, is_active, is_paused, auto_enabled)?;
    let icon = render_tray_icon(visual);
    let tooltip = tray_tooltip(visual);

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip(tooltip)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        })
        .on_menu_event(|app, event| {
            let state = app.state::<AppState>();
            match event.id().as_ref() {
                MENU_OPEN_NOTES => show_main_window(app),
                MENU_PAUSE_RESUME => {
                    let snapshot = state.active_recording.lock().ok().and_then(|g| {
                        g.as_ref()
                            .map(|s| (s.meeting_id.clone(), s.is_paused.load(Ordering::Acquire)))
                    });
                    if let Some((id, paused)) = snapshot {
                        if paused {
                            let _ = resume_meeting_internal(app, &state, &id);
                        } else {
                            let _ = pause_meeting_internal(app, &state, &id);
                        }
                    }
                }
                MENU_STOP_SAVE => {
                    let active_id = state
                        .active_recording
                        .lock()
                        .ok()
                        .and_then(|g| g.as_ref().map(|s| s.meeting_id.clone()));
                    if let Some(id) = active_id {
                        let _ = stop_meeting_internal(app, &state, &id);
                    }
                }
                MENU_DISCARD => {
                    let active_id = state
                        .active_recording
                        .lock()
                        .ok()
                        .and_then(|g| g.as_ref().map(|s| s.meeting_id.clone()));
                    if let Some(id) = active_id {
                        let _ = discard_meeting_internal(app, &state, &id);
                    }
                }
                MENU_AUTO_RECORD => {
                    if let Ok(mut settings) = state.db.get_settings() {
                        settings.auto_record_enabled = !settings.auto_record_enabled;
                        if let Ok(updated) = state.db.update_settings(&settings) {
                            if let Ok(mut sm) = state.auto_record.lock() {
                                let _ = sm.sync_settings(&updated);
                                emit_auto_record_state(app, sm.status(now_ms()));
                            }
                            sync_tray_state(app);
                        }
                    }
                }
                MENU_QUIT => {
                    state.is_quitting.store(true, Ordering::Release);
                    state.stop_mic_meter();
                    state.cancel_active_model_install();
                    state.cancel_active_embedding_reindex();
                    let _ = state.stop_active_recording(None, false);
                    crate::commands::notes::flush_queued_exports_sync(&state);
                    close_quick_notes_window(app);
                    hide_call_toast_window(app);
                    app.exit(0);
                }
                _ => {}
            }
        })
        .build(app)?;

    Ok(())
}

pub fn sync_tray_state(app: &AppHandle) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    let state = app.state::<AppState>();
    let (visual, is_active, is_paused, auto_enabled) = current_tray_snapshot(&state);

    let _ = tray.set_icon(Some(render_tray_icon(visual)));
    let _ = tray.set_tooltip(Some(tray_tooltip(visual)));
    if let Ok(menu) = build_tray_menu(app, is_active, is_paused, auto_enabled) {
        let _ = tray.set_menu(Some(menu));
    }
}
