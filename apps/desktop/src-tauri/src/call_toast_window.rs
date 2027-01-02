use tauri::{
    AppHandle, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

use crate::events::{emit_auto_record_prompt, AutoRecordPromptPayload};

pub const CALL_TOAST_WINDOW_LABEL: &str = "call-toast";
const TOAST_WIDTH: f64 = 320.0;
const TOAST_HEIGHT: f64 = 132.0;

fn position_call_toast_window(app: &AppHandle, win: &WebviewWindow) {
    let target_monitor = app
        .cursor_position()
        .ok()
        .and_then(|cursor| win.monitor_from_point(cursor.x, cursor.y).ok().flatten())
        .or_else(|| win.primary_monitor().ok().flatten());

    if let Some(monitor) = target_monitor {
        let scale = monitor.scale_factor();
        let size = monitor.size();
        let pos = monitor.position();
        let margin_px = (20.0 * scale) as i32;
        let top_offset_px = (44.0 * scale) as i32;
        let width_px = (TOAST_WIDTH * scale) as i32;
        let x = pos.x + size.width as i32 - width_px - margin_px;
        let y = pos.y + top_offset_px;
        let _ = win.set_position(PhysicalPosition::new(x, y));
    }
}

pub fn show_call_toast_window(app: &AppHandle, payload: AutoRecordPromptPayload) {
    if let Some(existing) = app.get_webview_window(CALL_TOAST_WINDOW_LABEL) {
        let _ = existing.set_visible_on_all_workspaces(true);
        let _ = existing.set_always_on_top(true);
        position_call_toast_window(app, &existing);
        let _ = existing.show();
        emit_auto_record_prompt(app, payload);
        return;
    }

    let builder = WebviewWindowBuilder::new(
        app,
        CALL_TOAST_WINDOW_LABEL,
        WebviewUrl::App("index.html?window=call-toast".into()),
    )
    .title("Khairn")
    .inner_size(TOAST_WIDTH, TOAST_HEIGHT)
    .resizable(false)
    .decorations(false)
    .transparent(true)
    .shadow(false)
    .visible_on_all_workspaces(true)
    .always_on_top(true)
    .focused(false)
    .skip_taskbar(true);

    match builder.build() {
        Ok(win) => {
            position_call_toast_window(app, &win);
            emit_auto_record_prompt(app, payload);
        }
        Err(err) => {
            tracing::warn!("unable to create call-toast window: {err}");
        }
    }
}

pub fn hide_call_toast_window(app: &AppHandle) {
    if let Some(existing) = app.get_webview_window(CALL_TOAST_WINDOW_LABEL) {
        let _ = existing.close();
    }
}
