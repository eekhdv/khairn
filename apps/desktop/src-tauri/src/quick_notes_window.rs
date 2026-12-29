use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const QUICK_NOTES_WINDOW_LABEL: &str = "quick-notes";

pub fn open_or_focus_quick_notes_window(app: &AppHandle) {
    if let Some(existing) = app.get_webview_window(QUICK_NOTES_WINDOW_LABEL) {
        if let Err(err) = existing.show() {
            tracing::warn!("unable to show quick-notes window: {err}");
        }
        if let Err(err) = existing.set_always_on_top(true) {
            tracing::warn!("unable to pin quick-notes window on top: {err}");
        }
        if let Err(err) = existing.set_focus() {
            tracing::warn!("unable to focus quick-notes window: {err}");
        }
        return;
    }

    match WebviewWindowBuilder::new(
        app,
        QUICK_NOTES_WINDOW_LABEL,
        WebviewUrl::App("index.html?window=quick-notes".into()),
    )
    .title("Khairn — Quick Notes")
    .inner_size(360.0, 420.0)
    .min_inner_size(280.0, 260.0)
    .resizable(true)
    .always_on_top(true)
    .focused(true)
    .build()
    {
        Ok(win) => {
            if let Err(err) = win.set_always_on_top(true) {
                tracing::warn!("always-on-top not supported for quick-notes window: {err}");
            }
        }
        Err(err) => {
            tracing::warn!("unable to create quick-notes window: {err}");
        }
    }
}

pub fn close_quick_notes_window(app: &AppHandle) {
    if let Some(existing) = app.get_webview_window(QUICK_NOTES_WINDOW_LABEL) {
        if let Err(err) = existing.close() {
            tracing::warn!("unable to close quick-notes window: {err}");
        }
    }
}
