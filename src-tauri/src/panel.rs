//! Small app windows (Preferences, About): opened on the screen the user
//! clicked from, centred there, and brought back there if already open.

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::capture::{self, MonitorAt};

/// A small fixed-size window.
pub struct Panel {
    pub label: &'static str,
    pub page: &'static str,
    /// Logical size.
    pub width: f64,
    pub height: f64,
}

impl Panel {
    /// Open the window centred on the screen under the cursor, or move it
    /// there and bring it to the front if it is already open. `title` is
    /// its window title; `on_created` runs once, for a new window.
    pub fn open(
        &self,
        app: &AppHandle,
        title: &str,
        on_created: impl FnOnce(&WebviewWindow),
    ) -> tauri::Result<()> {
        let screen = capture::monitor_at_cursor();
        if let Some(window) = app.get_webview_window(self.label) {
            let _ = window.unminimize();
            // Centre by the window's real size: its page may have resized it.
            if let Some(m) = &screen
                && let Some((width, height)) = logical_outer_size(&window)
            {
                let _ =
                    window.set_position(centred_on(m, width, height, capture::BOUNDS_ARE_PHYSICAL));
            }
            let _ = window.show();
            let _ = window.set_focus();
            return Ok(());
        }
        let window = WebviewWindowBuilder::new(app, self.label, WebviewUrl::App(self.page.into()))
            .title(title)
            .inner_size(self.width, self.height)
            .resizable(false)
            .minimizable(false)
            .maximizable(false)
            .visible(false)
            .focused(true)
            .build()?;
        on_created(&window);
        // Built hidden, placed, then shown, so it never flashes on the main
        // screen first. Centred by its real outer size (title bar included),
        // then sized again after moving, so a screen with another scale
        // gets the right size.
        match &screen {
            Some(m) => {
                let (width, height) =
                    logical_outer_size(&window).unwrap_or((self.width, self.height));
                window.set_position(centred_on(m, width, height, capture::BOUNDS_ARE_PHYSICAL))?;
                window.set_size(tauri::LogicalSize::new(self.width, self.height))?;
            }
            None => window.center()?,
        }
        window.show()?;
        window.set_focus()?;
        Ok(())
    }
}

/// The window's whole size (title bar included) in logical units.
fn logical_outer_size(window: &WebviewWindow) -> Option<(f64, f64)> {
    let scale = window.scale_factor().ok()?;
    let size = window.outer_size().ok()?.to_logical::<f64>(scale);
    Some((size.width, size.height))
}

/// Where a `width` x `height` (logical) window's top-left corner goes to
/// centre it on monitor `m`. With physical bounds the size is scaled by the
/// monitor's factor.
pub fn centred_on(m: &MonitorAt, width: f64, height: f64, physical: bool) -> tauri::Position {
    let k = if physical { m.scale } else { 1.0 };
    let left = f64::from(m.x) + (f64::from(m.width) - width * k) / 2.0;
    let top = f64::from(m.y) + (f64::from(m.height) - height * k) / 2.0;
    if physical {
        tauri::PhysicalPosition::new(left.round() as i32, top.round() as i32).into()
    } else {
        tauri::LogicalPosition::new(left, top).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let tauri::Position::Logical(p) = centred_on(&side, 500.0, 440.0, false) else {
            panic!("expected logical");
        };
        assert_eq!((p.x, p.y), (1440.0 + 710.0, -100.0 + 320.0));

        // Windows at 150 %: physical bounds, window size scaled.
        let scaled = MonitorAt {
            x: -2880,
            y: 0,
            width: 2880,
            height: 1620,
            scale: 1.5,
        };
        let tauri::Position::Physical(p) = centred_on(&scaled, 500.0, 440.0, true) else {
            panic!("expected physical");
        };
        assert_eq!((p.x, p.y), (-2880 + 1065, 480));
    }
}
