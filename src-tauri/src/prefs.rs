//! The preferences window: shortcuts and interface language.

use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::shortcut::{self, Action, Bindings, Rejection};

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
            .title(crate::i18n::text(
                crate::i18n::current(app),
                crate::i18n::Text::PrefsTitle,
            ))
            .inner_size(480.0, 340.0)
            .resizable(false)
            .minimizable(false)
            .maximizable(false)
            .center()
            .focused(true)
            .build();
    match built {
        Ok(window) => {
            // Never leave the shortcuts paused if the window closes while
            // one is being recorded.
            let handle = app.clone();
            window.on_window_event(move |event| {
                if let tauri::WindowEvent::Destroyed = event {
                    crate::shortcut::pause(&handle, false);
                }
            });
            let _ = window.set_focus();
        }
        Err(err) => crate::report(
            app,
            Err(crate::i18n::format(
                crate::i18n::current(app),
                crate::i18n::Text::CannotOpenPrefs,
                &[&err.to_string()],
            )),
        ),
    }
}

/// Re-title the preferences window after the language changes.
pub fn retitle(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(PREFS_LABEL) {
        let lang = crate::i18n::current(app);
        let _ = window.set_title(crate::i18n::text(lang, crate::i18n::Text::PrefsTitle));
    }
}

/// What the preferences window shows.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Prefs {
    /// Accelerators in effect, e.g. "super+Digit1"; "" for none.
    pub region_shortcut: String,
    pub screen_shortcut: String,
}

impl From<Bindings> for Prefs {
    fn from(b: Bindings) -> Self {
        let text = |s: Option<tauri_plugin_global_shortcut::Shortcut>| {
            s.map(|s| s.into_string()).unwrap_or_default()
        };
        Prefs {
            region_shortcut: text(b.region),
            screen_shortcut: text(b.screen),
        }
    }
}

#[tauri::command]
pub fn prefs_get(app: AppHandle) -> Prefs {
    shortcut::current(&app).into()
}

/// Change the shortcut for `action` to `accelerator` ("" clears it). On
/// success returns the new preferences; otherwise why it was refused, and
/// nothing changes.
#[tauri::command]
pub fn prefs_set_shortcut(
    app: AppHandle,
    action: Action,
    accelerator: String,
) -> Result<Prefs, Rejection> {
    let shortcut = shortcut::parse(&accelerator)?;
    shortcut::set(&app, action, shortcut).map(Prefs::from)
}

/// Pause the global shortcuts while a new one is being recorded, so
/// pressing it does not start a capture.
#[tauri::command]
pub fn prefs_pause_shortcuts(app: AppHandle, paused: bool) {
    shortcut::pause(&app, paused);
}
