//! Global keyboard shortcuts: start a capture from any app without going
//! through the menu bar.
//!
//! Registered system-wide, so while zrop runs the key combination no longer
//! reaches other apps (⌘1, for example, stops switching to the first tab in
//! browsers).

use tauri::AppHandle;
use tauri_plugin_global_shortcut::{
    Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutEvent, ShortcutState,
};

use crate::region::Mode;

/// ⌘1 on macOS, Ctrl+1 elsewhere: start a region capture.
pub fn region() -> Shortcut {
    #[cfg(target_os = "macos")]
    let modifier = Modifiers::SUPER;
    #[cfg(not(target_os = "macos"))]
    let modifier = Modifiers::CONTROL;
    Shortcut::new(Some(modifier), Code::Digit1)
}

/// The same shortcut as a menu accelerator, so the tray menu shows it.
pub const REGION_ACCELERATOR: &str = "CmdOrCtrl+1";

/// Install the plugin and register the shortcuts. A shortcut another app
/// already owns is reported to the user rather than stopping zrop from
/// starting.
pub fn install(app: &AppHandle) -> tauri::Result<()> {
    app.plugin(
        tauri_plugin_global_shortcut::Builder::new()
            .with_handler(on_shortcut)
            .build(),
    )?;
    if let Err(err) = app.global_shortcut().register(region()) {
        crate::report(
            app,
            Err(format!("快捷键 ⌘1 注册失败（可能已被其他应用占用）：{err}")),
        );
    }
    Ok(())
}

fn on_shortcut(app: &AppHandle, shortcut: &Shortcut, event: ShortcutEvent) {
    if event.state() != ShortcutState::Pressed {
        return;
    }
    if *shortcut == region() {
        // No menu to wait for: capture right away.
        crate::start_capture(app.clone(), Mode::Region, std::time::Duration::ZERO);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_os = "macos")]
    fn region_shortcut_is_command_1() {
        assert_eq!(
            region(),
            Shortcut::new(Some(Modifiers::SUPER), Code::Digit1)
        );
        assert_eq!(region().to_string(), "super+Digit1");
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn region_shortcut_is_control_1() {
        assert_eq!(
            region(),
            Shortcut::new(Some(Modifiers::CONTROL), Code::Digit1)
        );
    }
}
