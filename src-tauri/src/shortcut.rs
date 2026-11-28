//! The global shortcut: start a capture from any app without going through
//! the menu bar. The user can change it in Preferences.
//!
//! Registered system-wide, so while zrop runs the combination no longer
//! reaches other apps (⌘1, for example, stops switching to the first tab in
//! browsers).

use std::str::FromStr;
use std::sync::Mutex;

use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{
    Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutEvent, ShortcutState,
};

use crate::settings::{self, ShortcutSettings};

/// The shortcut in effect, if any.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Bindings {
    pub capture: Option<Shortcut>,
}

impl Bindings {
    /// ⌘1 (Ctrl+1 elsewhere).
    pub fn defaults() -> Self {
        Bindings {
            capture: Some(default_capture()),
        }
    }

    /// From settings.json. The capture shortcut is stored under `region`
    /// (its name before full-screen capture was folded into it); an old
    /// `screen` shortcut is ignored.
    fn from_settings(saved: Option<&ShortcutSettings>) -> Self {
        let Some(saved) = saved else {
            return Self::defaults();
        };
        Bindings {
            capture: if saved.region.is_empty() {
                None
            } else {
                Shortcut::from_str(&saved.region).ok()
            },
        }
    }

    fn to_settings(self) -> ShortcutSettings {
        ShortcutSettings {
            region: self.capture.map(Shortcut::into_string).unwrap_or_default(),
            screen: String::new(),
        }
    }
}

/// The shortcut in effect.
#[derive(Default)]
pub struct State {
    bindings: Mutex<Bindings>,
}

fn default_capture() -> Shortcut {
    #[cfg(target_os = "macos")]
    let modifier = Modifiers::SUPER;
    #[cfg(not(target_os = "macos"))]
    let modifier = Modifiers::CONTROL;
    Shortcut::new(Some(modifier), Code::Digit1)
}

/// The shortcut in effect now.
pub fn current(app: &AppHandle) -> Bindings {
    *app.state::<State>().bindings.lock().unwrap()
}

/// Install the plugin and register the saved shortcut (or the default). A
/// shortcut another app already owns is reported to the user rather than
/// stopping zrop from starting.
pub fn install(app: &AppHandle) -> tauri::Result<()> {
    app.manage(State::default());
    app.plugin(
        tauri_plugin_global_shortcut::Builder::new()
            .with_handler(on_shortcut)
            .build(),
    )?;
    let wanted = Bindings::from_settings(settings::load(app).shortcuts.as_ref());
    *app.state::<State>().bindings.lock().unwrap() = wanted;
    if let Some(shortcut) = wanted.capture
        && let Err(err) = app.global_shortcut().register(shortcut)
    {
        crate::report(
            app,
            Err(crate::i18n::format(
                crate::i18n::current(app),
                crate::i18n::Text::ShortcutUnavailable,
                &[&shortcut.into_string(), &err.to_string()],
            )),
        );
    }
    Ok(())
}

fn on_shortcut(app: &AppHandle, shortcut: &Shortcut, event: ShortcutEvent) {
    if event.state() == ShortcutState::Pressed && current(app).capture == Some(*shortcut) {
        // No menu to wait for: capture right away.
        crate::start_capture(app.clone(), std::time::Duration::ZERO);
    }
}

/// Why a shortcut was not accepted. The preferences page shows a message for
/// each, in the interface language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Rejection {
    /// Not a shortcut the system understands.
    Invalid,
    /// Needs ⌘, ⌃ or ⌥ (Shift alone would swallow ordinary typing), unless
    /// it is a function key.
    NeedsModifier,
    /// The system refused it, usually because another app owns it.
    Unavailable,
}

/// Check a recorded accelerator ("super+shift+Digit2"; "" clears).
pub fn parse(accelerator: &str) -> Result<Option<Shortcut>, Rejection> {
    if accelerator.is_empty() {
        return Ok(None);
    }
    let shortcut = Shortcut::from_str(accelerator).map_err(|_| Rejection::Invalid)?;
    let strong = Modifiers::SUPER | Modifiers::CONTROL | Modifiers::ALT;
    let function_key = matches!(
        shortcut.key,
        Code::F1
            | Code::F2
            | Code::F3
            | Code::F4
            | Code::F5
            | Code::F6
            | Code::F7
            | Code::F8
            | Code::F9
            | Code::F10
            | Code::F11
            | Code::F12
    );
    if !shortcut.mods.intersects(strong) && !function_key {
        return Err(Rejection::NeedsModifier);
    }
    Ok(Some(shortcut))
}

/// Set the capture shortcut (None clears it), register it, and save it. On
/// failure the previous shortcut stays registered.
pub fn set(app: &AppHandle, shortcut: Option<Shortcut>) -> Result<Bindings, Rejection> {
    let old = current(app);
    let new = Bindings { capture: shortcut };
    if let Err(rejection) = register_exactly(app, new) {
        let _ = register_exactly(app, old);
        return Err(rejection);
    }
    *app.state::<State>().bindings.lock().unwrap() = new;

    let mut prefs = settings::load(app);
    prefs.shortcuts = Some(new.to_settings());
    if let Err(err) = settings::store(app, &prefs) {
        eprintln!("zrop: cannot save the shortcut: {err}");
    }
    crate::refresh_tray_menu(app);
    Ok(new)
}

/// Make exactly `bindings` registered.
fn register_exactly(app: &AppHandle, bindings: Bindings) -> Result<(), Rejection> {
    let manager = app.global_shortcut();
    let _ = manager.unregister_all();
    if let Some(shortcut) = bindings.capture {
        manager
            .register(shortcut)
            .map_err(|_| Rejection::Unavailable)?;
    }
    Ok(())
}

/// Stop or restart the global shortcut, while Preferences records one.
pub fn pause(app: &AppHandle, paused: bool) {
    if paused {
        let _ = app.global_shortcut().unregister_all();
    } else {
        let _ = register_exactly(app, current(app));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_os = "macos")]
    fn default_shortcut_is_command_1() {
        let capture = Bindings::defaults().capture.unwrap();
        assert_eq!(capture, Shortcut::new(Some(Modifiers::SUPER), Code::Digit1));
        assert_eq!(capture.into_string(), "super+Digit1");
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn default_shortcut_is_control_1() {
        let capture = Bindings::defaults().capture.unwrap();
        assert_eq!(
            capture,
            Shortcut::new(Some(Modifiers::CONTROL), Code::Digit1)
        );
    }

    #[test]
    fn saved_shortcut_round_trips_and_old_screen_shortcut_is_ignored() {
        let bindings = Bindings {
            capture: Some(Shortcut::new(
                Some(Modifiers::SUPER | Modifiers::SHIFT),
                Code::Digit2,
            )),
        };
        assert_eq!(
            Bindings::from_settings(Some(&bindings.to_settings())),
            bindings
        );
        // Saved before full screen was folded in: only `region` counts.
        let old = ShortcutSettings {
            region: "super+Digit1".into(),
            screen: "super+Digit2".into(),
        };
        assert_eq!(
            Bindings::from_settings(Some(&old))
                .capture
                .map(|s| s.into_string()),
            Some("super+Digit1".to_string())
        );
        // Cleared stays cleared; never changed means the default.
        let cleared = ShortcutSettings::default();
        assert_eq!(Bindings::from_settings(Some(&cleared)).capture, None);
        assert_eq!(Bindings::from_settings(None), Bindings::defaults());
    }

    #[test]
    fn recorded_shortcuts_need_a_real_modifier() {
        assert_eq!(parse(""), Ok(None));
        assert!(matches!(parse("super+shift+Digit2"), Ok(Some(_))));
        assert!(matches!(parse("control+KeyA"), Ok(Some(_))));
        assert!(matches!(parse("F5"), Ok(Some(_))));
        assert_eq!(parse("shift+KeyA"), Err(Rejection::NeedsModifier));
        assert_eq!(parse("KeyA"), Err(Rejection::NeedsModifier));
        assert_eq!(parse("super+NotAKey"), Err(Rejection::Invalid));
    }
}
