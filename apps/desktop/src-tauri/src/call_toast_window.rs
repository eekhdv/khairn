use tauri::{AppHandle, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder};

use crate::events::{emit_auto_record_prompt, AutoRecordPromptPayload};

pub const CALL_TOAST_WINDOW_LABEL: &str = "call-toast";
const TOAST_WIDTH: f64 = 320.0;
const TOAST_HEIGHT: f64 = 132.0;

pub fn show_call_toast_window(app: &AppHandle, payload: AutoRecordPromptPayload) {
    emit_auto_record_prompt(app, payload.clone());

    if let Some(existing) = app.get_webview_window(CALL_TOAST_WINDOW_LABEL) {
        let _ = existing.set_always_on_top(true);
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
    .always_on_top(true)
    .focused(false)
    .skip_taskbar(true);

    match builder.build() {
        Ok(win) => {
            if let Ok(Some(monitor)) = win.primary_monitor() {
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
