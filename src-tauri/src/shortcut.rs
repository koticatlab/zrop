//! Global keyboard shortcuts: start a capture from any app without going
//! through the menu bar. The user can change them in Preferences.
//!
//! Registered system-wide, so while zrop runs a combination no longer
//! reaches other apps (⌘1, for example, stops switching to the first tab in
//! browsers).

use std::str::FromStr;
use std::sync::Mutex;

use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{
    Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutEvent, ShortcutState,
};

use crate::region::Mode;
use crate::settings::{self, ShortcutSettings};

/// The shortcuts in effect: which action each one starts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Bindings {
    pub region: Option<Shortcut>,
    pub screen: Option<Shortcut>,
}

impl Bindings {
    /// ⌘1 (Ctrl+1 elsewhere) starts a region capture; full screen has none.
    pub fn defaults() -> Self {
        Bindings {
            region: Some(default_region()),
            screen: None,
        }
    }

    fn from_settings(saved: Option<&ShortcutSettings>) -> Self {
        let Some(saved) = saved else {
            return Self::defaults();
        };
        let parse = |s: &str| {
            if s.is_empty() {
                None
            } else {
                Shortcut::from_str(s).ok()
            }
        };
        Bindings {
            region: parse(&saved.region),
            screen: parse(&saved.screen),
        }
    }

    fn to_settings(self) -> ShortcutSettings {
        let text = |s: Option<Shortcut>| s.map(Shortcut::into_string).unwrap_or_default();
        ShortcutSettings {
            region: text(self.region),
            screen: text(self.screen),
        }
    }

    fn all(self) -> impl Iterator<Item = Shortcut> {
        self.region.into_iter().chain(self.screen)
    }
}

/// What a shortcut does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Region,
    Screen,
}

/// The shortcuts in effect.
#[derive(Default)]
pub struct State {
    bindings: Mutex<Bindings>,
}

fn default_region() -> Shortcut {
    #[cfg(target_os = "macos")]
    let modifier = Modifiers::SUPER;
    #[cfg(not(target_os = "macos"))]
    let modifier = Modifiers::CONTROL;
    Shortcut::new(Some(modifier), Code::Digit1)
}

/// The shortcuts in effect now.
pub fn current(app: &AppHandle) -> Bindings {
    *app.state::<State>().bindings.lock().unwrap()
}

/// Install the plugin and register the saved shortcuts (or the defaults).
/// A shortcut another app already owns is reported to the user rather than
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
    for shortcut in wanted.all() {
        if let Err(err) = app.global_shortcut().register(shortcut) {
            crate::report(
                app,
                Err(crate::i18n::format(
                    crate::i18n::current(app),
                    crate::i18n::Text::ShortcutUnavailable,
                    &[&shortcut.into_string(), &err.to_string()],
                )),
            );
        }
    }
    Ok(())
}

fn on_shortcut(app: &AppHandle, shortcut: &Shortcut, event: ShortcutEvent) {
    if event.state() != ShortcutState::Pressed {
        return;
    }
    let bindings = current(app);
    // No menu to wait for: capture right away.
    let start = |mode| crate::start_capture(app.clone(), mode, std::time::Duration::ZERO);
    if bindings.region == Some(*shortcut) {
        start(Mode::Region);
    } else if bindings.screen == Some(*shortcut) {
        start(Mode::Screen);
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
    /// Already used for the other action.
    Duplicate,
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

/// Set the shortcut for `action` (None clears it), register it, and save
/// it. On any failure the previous shortcuts stay registered.
pub fn set(
    app: &AppHandle,
    action: Action,
    shortcut: Option<Shortcut>,
) -> Result<Bindings, Rejection> {
    let old = current(app);
    let mut new = old;
    match action {
        Action::Region => new.region = shortcut,
        Action::Screen => new.screen = shortcut,
    }
    if new.region.is_some() && new.region == new.screen {
        return Err(Rejection::Duplicate);
    }
    if let Err(rejection) = register_exactly(app, new) {
        let _ = register_exactly(app, old);
        return Err(rejection);
    }
    *app.state::<State>().bindings.lock().unwrap() = new;

    let mut prefs = settings::load(app);
    prefs.shortcuts = Some(new.to_settings());
    if let Err(err) = settings::store(app, &prefs) {
        eprintln!("zrop: cannot save the shortcuts: {err}");
    }
    crate::refresh_tray_menu(app);
    Ok(new)
}

/// Make exactly `bindings` registered.
fn register_exactly(app: &AppHandle, bindings: Bindings) -> Result<(), Rejection> {
    let manager = app.global_shortcut();
    let _ = manager.unregister_all();
    for shortcut in bindings.all() {
        manager
            .register(shortcut)
            .map_err(|_| Rejection::Unavailable)?;
    }
    Ok(())
}

/// Stop or restart all global shortcuts, while Preferences records one.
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
    fn default_region_shortcut_is_command_1() {
        let region = Bindings::defaults().region.unwrap();
        assert_eq!(region, Shortcut::new(Some(Modifiers::SUPER), Code::Digit1));
        assert_eq!(region.into_string(), "super+Digit1");
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn default_region_shortcut_is_control_1() {
        let region = Bindings::defaults().region.unwrap();
        assert_eq!(
            region,
            Shortcut::new(Some(Modifiers::CONTROL), Code::Digit1)
        );
    }

    #[test]
    fn full_screen_has_no_shortcut_by_default() {
        assert_eq!(Bindings::defaults().screen, None);
    }

    #[test]
    fn saved_shortcuts_round_trip() {
        let bindings = Bindings {
            region: Some(Shortcut::new(
                Some(Modifiers::SUPER | Modifiers::SHIFT),
                Code::Digit2,
            )),
            screen: None,
        };
        let saved = bindings.to_settings();
        assert_eq!(saved.screen, "");
        assert_eq!(Bindings::from_settings(Some(&saved)), bindings);
        // Never changed: the defaults.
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
