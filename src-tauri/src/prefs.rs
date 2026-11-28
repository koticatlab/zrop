//! The preferences window: shortcuts and interface language.

use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::shortcut::{self, Action, Bindings, Rejection};

pub const PREFS_LABEL: &str = "preferences";

/// Open the preferences window, or bring it to the front if it is open.
/// The window's size in logical pixels.
const WIDTH: f64 = 500.0;
const HEIGHT: f64 = 440.0;

pub fn open(app: &AppHandle) {
    // Open where the user clicked: centred on the screen under the cursor.
    let position = crate::capture::monitor_at_cursor()
        .map(|m| centred_on(&m, crate::capture::BOUNDS_ARE_PHYSICAL));
    if let Some(window) = app.get_webview_window(PREFS_LABEL) {
        let _ = window.unminimize();
        if let Some(position) = position {
            let _ = window.set_position(position);
        }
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
            .inner_size(WIDTH, HEIGHT)
            .resizable(false)
            .minimizable(false)
            .maximizable(false)
            .visible(false)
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
            // Built hidden, placed, then shown, so it never flashes on the
            // main screen first. Size again after moving, so a screen with
            // another scale gets the right size.
            match position {
                Some(position) => {
                    let _ = window.set_position(position);
                    let _ = window.set_size(tauri::LogicalSize::new(WIDTH, HEIGHT));
                }
                None => {
                    let _ = window.center();
                }
            }
            let _ = window.show();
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

/// Where the window's top-left corner goes to centre it on monitor `m`.
/// The window size is logical; with physical bounds it is scaled by the
/// monitor's factor.
fn centred_on(m: &crate::capture::MonitorAt, physical: bool) -> tauri::Position {
    let k = if physical { m.scale } else { 1.0 };
    let left = f64::from(m.x) + (f64::from(m.width) - WIDTH * k) / 2.0;
    let top = f64::from(m.y) + (f64::from(m.height) - HEIGHT * k) / 2.0;
    if physical {
        tauri::PhysicalPosition::new(left.round() as i32, top.round() as i32).into()
    } else {
        tauri::LogicalPosition::new(left, top).into()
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
    /// The folder chosen for saving, shown with `~` for home; `None` uses
    /// the last folder.
    pub save_dir: Option<String>,
}

impl From<Bindings> for Prefs {
    fn from(b: Bindings) -> Self {
        let text = |s: Option<tauri_plugin_global_shortcut::Shortcut>| {
            s.map(|s| s.into_string()).unwrap_or_default()
        };
        Prefs {
            region_shortcut: text(b.region),
            screen_shortcut: text(b.screen),
            save_dir: None,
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
    let mut settings = crate::settings::load(&app);
    let start = settings
        .save_dir
        .clone()
        .or_else(|| settings.last_save_dir.clone())
        .or_else(dirs::download_dir);
    if let Some(dir) = crate::output::save_dialog::choose_folder(&app, start) {
        settings.save_dir = Some(dir);
        if let Err(err) = crate::settings::store(&app, &settings) {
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
    let mut settings = crate::settings::load(&app);
    settings.save_dir = None;
    if let Err(err) = crate::settings::store(&app, &settings) {
        eprintln!("zrop: cannot save the save folder: {err}");
    }
    snapshot(&app)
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
    shortcut::set(&app, action, shortcut)?;
    Ok(snapshot(&app))
}

/// Pause the global shortcuts while a new one is being recorded, so
/// pressing it does not start a capture.
#[tauri::command]
pub fn prefs_pause_shortcuts(app: AppHandle, paused: bool) {
    shortcut::pause(&app, paused);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::MonitorAt;

    #[test]
    fn centres_on_the_given_monitor() {
        // macOS: a second screen to the right of a 1440 pt main one.
        let side = MonitorAt {
            x: 1440,
            y: -100,
            width: 1920,
            height: 1080,
            scale: 1.0,
        };
        let tauri::Position::Logical(p) = centred_on(&side, false) else {
            panic!("expected logical");
        };
        assert_eq!(
            (p.x, p.y),
            (
                1440.0 + (1920.0 - WIDTH) / 2.0,
                -100.0 + (1080.0 - HEIGHT) / 2.0
            )
        );

        // Windows at 150 %: physical bounds, window size scaled.
        let scaled = MonitorAt {
            x: -2880,
            y: 0,
            width: 2880,
            height: 1620,
            scale: 1.5,
        };
        let tauri::Position::Physical(p) = centred_on(&scaled, true) else {
            panic!("expected physical");
        };
        assert_eq!(p.x, (-2880.0 + (2880.0 - WIDTH * 1.5) / 2.0).round() as i32);
        assert_eq!(p.y, ((1620.0 - HEIGHT * 1.5) / 2.0).round() as i32);
    }
}
