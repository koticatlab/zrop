//! The preferences window: shortcuts and interface language.

use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const PREFS_LABEL: &str = "preferences";

/// Open the preferences window, or bring it to the front if it is open.
pub fn open(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(PREFS_LABEL) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    let built =
        WebviewWindowBuilder::new(app, PREFS_LABEL, WebviewUrl::App("preferences.html".into()))
            .title("首选项")
            .inner_size(480.0, 340.0)
            .resizable(false)
            .minimizable(false)
            .maximizable(false)
            .center()
            .focused(true)
            .build();
    match built {
        Ok(window) => {
            let _ = window.set_focus();
        }
        Err(err) => crate::report(app, Err(format!("无法打开首选项：{err}"))),
    }
}

/// What the preferences window shows.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Prefs {
    /// Accelerators in effect ("" when an action has none).
    pub region_shortcut: String,
    pub screen_shortcut: String,
}

#[tauri::command]
pub fn prefs_get() -> Prefs {
    Prefs {
        region_shortcut: crate::shortcut::region().into_string(),
        screen_shortcut: String::new(),
    }
}
