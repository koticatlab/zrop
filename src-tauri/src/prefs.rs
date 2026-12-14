//! The preferences window: open at login, shortcuts, save folder and
//! interface language.

use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt;

use crate::shortcut::{self, Bindings, Rejection};

pub const PREFS_LABEL: &str = "preferences";

/// Open the preferences window, or bring it to the front if it is open.
const PANEL: crate::panel::Panel = crate::panel::Panel {
    label: PREFS_LABEL,
    page: "preferences.html",
    width: 500.0,
    height: 460.0,
};

/// Open Preferences on the screen the user clicked from, or bring it there.
pub fn open(app: &AppHandle) {
    let lang = crate::i18n::current(app);
    let title = crate::i18n::text(lang, crate::i18n::Text::PrefsTitle);
    let opened = PANEL.open(app, title, |window| {
        // Never leave the shortcuts paused if the window closes while one
        // is being recorded.
        let handle = app.clone();
        window.on_window_event(move |event| {
            if let tauri::WindowEvent::Destroyed = event {
                crate::shortcut::pause(&handle, false);
            }
        });
    });
    if let Err(err) = opened {
        let text = crate::i18n::Text::CannotOpenPrefs;
        crate::report(
            app,
            Err(crate::i18n::format(lang, text, &[&err.to_string()])),
        );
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
    /// The capture shortcut in effect, e.g. "super+Digit1"; "" for none.
    pub shortcut: String,
    /// The folder chosen for saving, shown with `~` for home; `None` uses
    /// the last folder.
    pub save_dir: Option<String>,
    /// Whether zrop opens when the user logs in. Read from the system each
    /// time (on macOS a LaunchAgent), not kept in the settings, so it is
    /// right even when the user removes it in System Settings.
    pub launch_at_login: bool,
}

impl From<Bindings> for Prefs {
    fn from(b: Bindings) -> Self {
        Prefs {
            shortcut: b.capture.map(|s| s.into_string()).unwrap_or_default(),
            save_dir: None,
            launch_at_login: false,
        }
    }
}

/// The preferences as they are now.
fn snapshot(app: &AppHandle) -> Prefs {
    let mut prefs = Prefs::from(shortcut::current(app));
    prefs.save_dir = crate::settings::load(app)
        .save_dir
        .as_deref()
        .map(crate::output::display_path);
    prefs.launch_at_login = app.autolaunch().is_enabled().unwrap_or(false);
    prefs
}

#[tauri::command]
pub fn prefs_get(app: AppHandle) -> Prefs {
    snapshot(&app)
}

/// Pick the folder the save panel should open in. Async so it runs off the
/// main thread, which the folder panel needs. Cancelling changes nothing.
#[tauri::command]
pub async fn prefs_choose_save_dir(app: AppHandle) -> Prefs {
    let settings = crate::settings::load(&app);
    let start = settings
        .save_dir
        .clone()
        .or_else(|| settings.last_save_dir.clone())
        .or_else(dirs::download_dir);
    if let Some(dir) = crate::output::save_dialog::choose_folder(&app, start) {
        // Only this field: the settings may have changed while the panel
        // was open.
        if let Err(err) = crate::settings::update(&app, |s| s.save_dir = Some(dir)) {
            eprintln!("zrop: cannot save the save folder: {err}");
        }
    }
    // The panel took focus; give it back to Preferences.
    if let Some(window) = app.get_webview_window(PREFS_LABEL) {
        let _ = window.set_focus();
    }
    snapshot(&app)
}

/// Go back to opening the save panel in the last folder used.
#[tauri::command]
pub fn prefs_reset_save_dir(app: AppHandle) -> Prefs {
    if let Err(err) = crate::settings::update(&app, |s| s.save_dir = None) {
        eprintln!("zrop: cannot save the save folder: {err}");
    }
    snapshot(&app)
}

/// Change the capture shortcut to `accelerator` ("" clears it). On success
/// returns the new preferences; otherwise why it was refused, and nothing
/// changes.
#[tauri::command]
pub fn prefs_set_shortcut(app: AppHandle, accelerator: String) -> Result<Prefs, Rejection> {
    let shortcut = shortcut::parse(&accelerator)?;
    shortcut::set(&app, shortcut)?;
    Ok(snapshot(&app))
}

/// Turn opening at login on or off. On failure returns why, and nothing
/// changes.
#[tauri::command]
pub fn prefs_set_launch_at_login(app: AppHandle, enabled: bool) -> Result<Prefs, String> {
    let autolaunch = app.autolaunch();
    let changed = if enabled {
        autolaunch.enable()
    } else {
        autolaunch.disable()
    };
    changed.map_err(|err| err.to_string())?;
    Ok(snapshot(&app))
}

/// Pause the global shortcuts while a new one is being recorded, so
/// pressing it does not start a capture.
#[tauri::command]
pub fn prefs_pause_shortcuts(app: AppHandle, paused: bool) {
    shortcut::pause(&app, paused);
}
