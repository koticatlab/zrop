//! A small notice in the top-right corner of the screen after a capture:
//! where the file went, that the clipboard has it, or what went wrong.
//!
//! A menu bar app has no window of its own to say this in, and system
//! notifications need a signed bundle and the user's permission, so the
//! notice is a tiny borderless window that never takes focus.

#[cfg(target_os = "macos")]
mod macos;

use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub const TOAST_LABEL: &str = "toast";

/// Logical size of the toast window. The card inside is smaller; the rest
/// is transparent room for its shadow.
const WIDTH: f64 = 380.0;
const HEIGHT: f64 = 96.0;
/// Distance from the monitor's top-right corner, clearing the menu bar.
const MARGIN_RIGHT: f64 = 8.0;
const MARGIN_TOP: f64 = 30.0;

/// What happened, as the toast page shows it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Notice {
    /// Saved to `path`, in the folder shown as `dir`.
    Saved { path: String, dir: String },
    /// Copied to the clipboard only.
    Copied,
    /// macOS refused to write to `dir`; the user has to allow it in
    /// System Settings.
    NoPermission { dir: String },
    /// Something went wrong.
    Failed { message: String },
}

impl Notice {
    pub fn saved(path: PathBuf) -> Self {
        let dir = path.parent().map(display_path).unwrap_or_default();
        Notice::Saved {
            path: path.to_string_lossy().into_owned(),
            dir,
        }
    }
}

/// Show `~` for the home folder, like Finder and the shell do.
fn display_path(path: &std::path::Path) -> String {
    match dirs::home_dir().and_then(|home| path.strip_prefix(home).ok().map(|p| p.to_owned())) {
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

/// The notice the toast window is currently showing.
#[derive(Default)]
pub struct Current(Mutex<Option<Notice>>);

/// Show `notice`, replacing any toast already on screen. Safe to call from
/// any thread.
pub fn show(app: &AppHandle, notice: Notice) {
    *app.state::<Current>().0.lock().unwrap() = Some(notice);
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(old) = handle.get_webview_window(TOAST_LABEL) {
            let _ = old.destroy();
        }
        if let Err(err) = open(&handle) {
            eprintln!("zrop: cannot show toast: {err}");
        }
    });
}

fn open(app: &AppHandle) -> tauri::Result<()> {
    let position = match crate::capture::monitor_at_cursor() {
        Some(m) => toast_position(&m, crate::capture::BOUNDS_ARE_PHYSICAL),
        None => tauri::LogicalPosition::new(0.0, MARGIN_TOP).into(),
    };

    // Built hidden; the page calls `toast_ready` once it has rendered.
    let window = WebviewWindowBuilder::new(app, TOAST_LABEL, WebviewUrl::App("toast.html".into()))
        .title("zrop")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .accept_first_mouse(true)
        .visible(false)
        .build()?;
    // Place it on the cursor's monitor first, then size it in logical
    // pixels so it gets that monitor's scale.
    window.set_position(position)?;
    window.set_size(tauri::LogicalSize::new(WIDTH, HEIGHT))?;

    #[cfg(target_os = "macos")]
    macos::float(&window)?;
    // Elsewhere always-on-top is enough; the window shows on `toast_ready`.
    #[cfg(not(target_os = "macos"))]
    drop(window);
    Ok(())
}

/// The toast's top-left corner: near the top-right of monitor `m`. The
/// margins and toast size are logical pixels; with physical bounds they are
/// scaled by the monitor's factor.
fn toast_position(m: &crate::capture::MonitorAt, physical: bool) -> tauri::Position {
    let k = if physical { m.scale } else { 1.0 };
    let left = f64::from(m.x) + f64::from(m.width) - (WIDTH + MARGIN_RIGHT) * k;
    let top = f64::from(m.y) + MARGIN_TOP * k;
    if physical {
        tauri::PhysicalPosition::new(left.round() as i32, top.round() as i32).into()
    } else {
        tauri::LogicalPosition::new(left, top).into()
    }
}

#[tauri::command]
pub fn toast_content(state: tauri::State<'_, Current>) -> Option<Notice> {
    state.0.lock().unwrap().clone()
}

/// The page has rendered: show the window without taking focus.
#[tauri::command]
pub fn toast_ready(window: WebviewWindow) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    return macos::show_without_focus(&window).map_err(|e| e.to_string());
    #[cfg(not(target_os = "macos"))]
    window.show().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn toast_close(window: WebviewWindow) {
    let _ = window.destroy();
}

/// Reveal the saved file in Finder. The path comes from the notice Rust
/// stored, never from the page.
#[tauri::command]
pub fn toast_reveal(window: WebviewWindow, state: tauri::State<'_, Current>) -> Result<(), String> {
    let path = match state.0.lock().unwrap().as_ref() {
        Some(Notice::Saved { path, .. }) => PathBuf::from(path),
        _ => return Err("nothing to reveal".into()),
    };
    reveal(&path).map_err(|e| format!("cannot show the file: {e}"))?;
    let _ = window.destroy();
    Ok(())
}

/// Show `path` in the system file manager, selected where possible.
fn reveal(path: &std::path::Path) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut c = std::process::Command::new("open");
        c.arg("-R").arg(path);
        c
    };
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut c = std::process::Command::new("explorer");
        c.arg(format!("/select,{}", path.display()));
        c
    };
    // There is no common "select this file" across Linux file managers;
    // open the folder instead.
    #[cfg(target_os = "linux")]
    let mut command = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(path.parent().unwrap_or(path));
        c
    };
    command.spawn().map(drop)
}

/// Open System Settings at Privacy & Security › Files and Folders, where
/// the user can let zrop write to the folder it was refused.
#[tauri::command]
pub fn toast_open_privacy(window: WebviewWindow) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    std::process::Command::new("open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders")
        .spawn()
        .map_err(|e| format!("cannot open System Settings: {e}"))?;
    let _ = window.destroy();
    Ok(())
}

impl Notice {
    pub fn no_permission(path: &std::path::Path) -> Self {
        Notice::NoPermission {
            dir: path.parent().map(display_path).unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_notice_shows_home_as_tilde() {
        let home = dirs::home_dir().unwrap();
        let notice = Notice::saved(home.join("Pictures/zrop/a.png"));
        match notice {
            Notice::Saved { dir, path } => {
                assert_eq!(dir, "~/Pictures/zrop");
                assert!(path.ends_with("Pictures/zrop/a.png"));
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn toast_sits_top_right_in_the_monitor_units() {
        use crate::capture::MonitorAt;
        // Windows, 150 %, second monitor at x = 1920 physical.
        let m = MonitorAt {
            x: 1920,
            y: 0,
            width: 2880,
            scale: 1.5,
        };
        let tauri::Position::Physical(p) = toast_position(&m, true) else {
            panic!("expected physical");
        };
        assert_eq!(p.x, 1920 + 2880 - ((WIDTH + MARGIN_RIGHT) * 1.5) as i32);
        assert_eq!(p.y, (MARGIN_TOP * 1.5) as i32);
        // macOS points.
        let m = MonitorAt {
            x: 0,
            y: 0,
            width: 1440,
            scale: 2.0,
        };
        let tauri::Position::Logical(p) = toast_position(&m, false) else {
            panic!("expected logical");
        };
        assert_eq!((p.x, p.y), (1440.0 - WIDTH - MARGIN_RIGHT, MARGIN_TOP));
    }

    #[test]
    fn notice_serialises_with_kind_tag() {
        let json = serde_json::to_value(Notice::Copied).unwrap();
        assert_eq!(json, serde_json::json!({ "kind": "copied" }));
    }
}
