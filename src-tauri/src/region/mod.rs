//! Region capture: freeze the monitor under the cursor, let the user drag
//! a rectangle over the frozen image in a borderless overlay window, then
//! crop at physical resolution. The selection stays on screen until the
//! user picks an action: save to a file or copy to the clipboard.
//!
//! The frozen frame is served to the overlay as raw RGBA through the
//! `zrop://` URI scheme, so a 5K screen is never PNG-encoded just to be
//! shown once.

#[cfg(target_os = "macos")]
mod macos;

use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::http::{Response, StatusCode, header};
use tauri::{AppHandle, Manager, Runtime, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::capture::{self, Frame};
use crate::output::save_dialog::{self, SaveError};
use crate::toast::Notice;

pub const OVERLAY_LABEL: &str = "overlay";
pub const FRAME_SCHEME: &str = "zrop";

/// The region capture in progress, while the overlay is open.
#[derive(Default)]
pub struct Pending {
    /// The frozen frame being selected from.
    frame: Mutex<Option<Frame>>,
    /// The app that was in front before the overlay took focus; it gets
    /// focus back when the overlay closes.
    #[cfg(target_os = "macos")]
    previous_app: Mutex<Option<i32>>,
}

/// Start a region capture. Called off the main thread, after the tray menu
/// has had time to close.
pub fn start(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<Pending>();
    if state.frame.lock().unwrap().is_some() || app.get_webview_window(OVERLAY_LABEL).is_some() {
        return Ok(()); // already selecting
    }

    let frame = capture::capture_monitor_at_cursor()?;
    let (x, y, width, height) = (frame.x, frame.y, frame.width, frame.height);
    *state.frame.lock().unwrap() = Some(frame);
    #[cfg(target_os = "macos")]
    {
        *state.previous_app.lock().unwrap() = macos::frontmost_app();
    }

    let handle = app.clone();
    app.run_on_main_thread(move || {
        if let Err(err) = open_overlay(&handle, x, y, width, height) {
            handle.state::<Pending>().frame.lock().unwrap().take();
            crate::report(&handle, Err(format!("无法打开选区窗口：{err}")));
        }
    })
    .map_err(|e| e.to_string())
}

fn open_overlay(app: &AppHandle, x: i32, y: i32, width: u32, height: u32) -> tauri::Result<()> {
    // Built hidden; the page calls `region_ready` once the frozen frame is
    // painted, so the user never sees an empty window flash.
    let window =
        WebviewWindowBuilder::new(app, OVERLAY_LABEL, WebviewUrl::App("index.html".into()))
            .title("zrop")
            .position(x as f64, y as f64)
            .inner_size(width as f64, height as f64)
            .decorations(false)
            .resizable(false)
            .shadow(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .accept_first_mouse(true)
            .visible(false)
            .build()?;

    #[cfg(target_os = "macos")]
    macos::cover_monitor(&window, x, y, width, height)?;

    let handle = app.clone();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::Destroyed = event {
            handle.state::<Pending>().frame.lock().unwrap().take();
        }
    });
    Ok(())
}

/// Serve the pending frame's raw RGBA pixels at `zrop://localhost/frame`.
pub fn serve_frame<R: Runtime>(app: &AppHandle<R>) -> Response<Vec<u8>> {
    let state = app.state::<Pending>();
    let guard = state.frame.lock().unwrap();
    let builder = Response::builder().header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*");
    match guard.as_ref() {
        Some(frame) => builder
            .header(header::CONTENT_TYPE, "application/octet-stream")
            .body(frame.image.as_raw().clone()),
        None => builder.status(StatusCode::NOT_FOUND).body(Vec::new()),
    }
    .expect("static response parts are valid")
}

#[derive(Serialize)]
pub struct FrameSize {
    width: u32,
    height: u32,
}

/// Physical size of the frame the overlay should paint.
#[tauri::command]
pub fn region_frame(state: State<'_, Pending>) -> Result<FrameSize, String> {
    let guard = state.frame.lock().unwrap();
    let frame = guard.as_ref().ok_or("no region capture in progress")?;
    Ok(FrameSize {
        width: frame.image.width(),
        height: frame.image.height(),
    })
}

/// The overlay has painted the frozen frame: show it and take focus.
#[tauri::command]
pub fn region_ready(window: WebviewWindow) -> Result<(), String> {
    window.show().map_err(|e| e.to_string())?;
    window.set_focus().map_err(|e| e.to_string())
}

/// A selection in the overlay's CSS pixels, plus the overlay's own CSS
/// size so the crop does not depend on guessing the scale factor.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Selection {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub view_width: f64,
    pub view_height: f64,
}

/// What to do with the selected area.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    /// Ask where to save, then write a PNG there.
    Save,
    /// Put the image on the clipboard only.
    Copy,
}

#[tauri::command]
pub fn region_finish(app: AppHandle, selection: Selection, action: Action) -> Result<(), String> {
    // Validate before closing the overlay, so a bad selection leaves the
    // user where they were instead of silently dropping the capture.
    let rect = {
        let state = app.state::<Pending>();
        let guard = state.frame.lock().unwrap();
        let frame = guard.as_ref().ok_or("no region capture in progress")?;
        to_pixels(&selection, frame.image.width(), frame.image.height()).ok_or("empty selection")?
    };
    let (frame, previous_app) = close_overlay(&app).ok_or("no region capture in progress")?;
    let screen = (frame.x, frame.y, frame.width, frame.height);
    let (x, y, w, h) = rect;
    let cropped = image::imageops::crop_imm(&frame.image, x, y, w, h).to_image();

    match action {
        Action::Copy => {
            restore_focus(&app, previous_app);
            std::thread::spawn(move || {
                let result = crate::output::copy(&cropped).map(|()| Notice::Copied);
                crate::report(&app, result);
            });
        }
        // zrop stays in front while the save panel is up, so the panel gets
        // the keyboard; focus goes back once the user has chosen.
        Action::Save => {
            std::thread::spawn(move || {
                let result = save_dialog::save_as(&app, &cropped, screen);
                restore_focus(&app, previous_app);
                match result {
                    Ok(Some(path)) => crate::report(&app, Ok(Notice::saved(path, false))),
                    Ok(None) => {} // cancelled in the panel
                    Err(SaveError::PermissionDenied(path)) => {
                        crate::report(&app, Ok(Notice::no_permission(&path)))
                    }
                    Err(SaveError::Failed(message)) => crate::report(&app, Err(message)),
                }
            });
        }
    }
    Ok(())
}

#[tauri::command]
pub fn region_cancel(app: AppHandle) {
    if let Some((_, previous_app)) = close_overlay(&app) {
        restore_focus(&app, previous_app);
    }
}

/// The app that had focus before the overlay (macOS process id).
type PreviousApp = Option<i32>;

/// Close the overlay and hand back the frame that was being selected from,
/// plus the app to return focus to.
fn close_overlay(app: &AppHandle) -> Option<(Frame, PreviousApp)> {
    let state = app.state::<Pending>();
    let frame = state.frame.lock().unwrap().take();
    #[cfg(target_os = "macos")]
    let previous_app = state.previous_app.lock().unwrap().take();
    #[cfg(not(target_os = "macos"))]
    let previous_app = None;
    if let Some(window) = app.get_webview_window(OVERLAY_LABEL) {
        let _ = window.destroy();
    }
    frame.map(|frame| (frame, previous_app))
}

/// Give focus back to the app the user was in before the overlay.
fn restore_focus(app: &AppHandle, previous_app: PreviousApp) {
    #[cfg(target_os = "macos")]
    {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            if !previous_app.is_some_and(macos::activate_app) {
                // Nothing to go back to; hiding zrop lets macOS pick the
                // next app. (This hides zrop's other windows too, so it is
                // only the fallback.)
                let _ = handle.hide();
            }
        });
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, previous_app);
}

/// Map a CSS-pixel selection onto the frame's physical pixels, rounding
/// outwards and clamping to the image. `None` when nothing is left.
fn to_pixels(sel: &Selection, img_w: u32, img_h: u32) -> Option<(u32, u32, u32, u32)> {
    if sel.view_width <= 0.0 || sel.view_height <= 0.0 {
        return None;
    }
    let sx = img_w as f64 / sel.view_width;
    let sy = img_h as f64 / sel.view_height;
    let clamp = |v: f64, max: u32| v.clamp(0.0, max as f64) as u32;
    let x0 = clamp((sel.x * sx).floor(), img_w);
    let y0 = clamp((sel.y * sy).floor(), img_h);
    let x1 = clamp(((sel.x + sel.width) * sx).ceil(), img_w);
    let y1 = clamp(((sel.y + sel.height) * sy).ceil(), img_h);
    (x1 > x0 && y1 > y0).then(|| (x0, y0, x1 - x0, y1 - y0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sel(x: f64, y: f64, width: f64, height: f64) -> Selection {
        Selection {
            x,
            y,
            width,
            height,
            view_width: 2056.0,
            view_height: 1329.0,
        }
    }

    #[test]
    fn retina_selection_doubles() {
        assert_eq!(
            to_pixels(&sel(10.0, 20.0, 100.0, 50.0), 4112, 2658),
            Some((20, 40, 200, 100))
        );
    }

    #[test]
    fn fractional_edges_round_outwards() {
        assert_eq!(
            to_pixels(&sel(10.25, 0.0, 1.5, 1.0), 4112, 2658),
            Some((20, 0, 4, 2))
        );
    }

    #[test]
    fn clamps_to_the_image() {
        assert_eq!(
            to_pixels(&sel(-5.0, 1300.0, 20.0, 100.0), 4112, 2658),
            Some((0, 2600, 30, 58))
        );
    }

    #[test]
    fn empty_or_outside_is_none() {
        assert_eq!(to_pixels(&sel(10.0, 10.0, 0.0, 5.0), 4112, 2658), None);
        assert_eq!(to_pixels(&sel(3000.0, 10.0, 5.0, 5.0), 4112, 2658), None);
    }
}
