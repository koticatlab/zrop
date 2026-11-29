//! Screen capture UI: freeze every monitor, cover each with a borderless
//! overlay window showing its frozen image, and let the user pick what to
//! capture on any one of them: a whole screen (click its menu bar), a
//! window (click it) or an area (drag). The selection stays on screen until
//! the user picks an action: save to a file or copy to the clipboard.
//!
//! Each frozen frame is served to its overlay as raw RGBA through the
//! `zrop://` URI scheme, so a 5K screen is never PNG-encoded just to be
//! shown once.

#[cfg(target_os = "macos")]
mod macos;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use image::RgbaImage;
use serde::{Deserialize, Serialize};
use tauri::http::{Response, StatusCode, header};
use tauri::{
    AppHandle, Emitter, Manager, Runtime, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

use crate::capture::{self, Frame};
use crate::output::save_dialog::{self, SaveError};
use crate::toast::Notice;

pub const FRAME_SCHEME: &str = "zrop";
/// Overlay windows are labelled `overlay-0`, `overlay-1`, … by monitor.
const OVERLAY_PREFIX: &str = "overlay-";
/// Sent to the other overlays when a selection starts on one of them.
const CLEAR_EVENT: &str = "region-clear";
/// Where the cursor is on the overlay it is over (fractions of the screen),
/// or null to the one it just left.
const POINTER_EVENT: &str = "region-pointer";
/// How often the cursor is checked.
const FOLLOW_INTERVAL: Duration = Duration::from_millis(40);

/// Tells captures apart, so a cursor-following thread from an earlier
/// capture stops instead of driving a newer one.
static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);
/// Set while a capture is being started (between the first check and the
/// session being stored), so a second trigger in that gap is ignored.
static STARTING: AtomicBool = AtomicBool::new(false);

/// Overlay labels name the capture they belong to and their monitor:
/// `overlay-<session>-<index>`. Windows from an earlier capture that are
/// still closing can then never be mistaken for the current ones, and the
/// labels never clash.
fn overlay_label(session: u64, index: usize) -> String {
    format!("{OVERLAY_PREFIX}{session}-{index}")
}

/// The capture and monitor an overlay label stands for.
fn overlay_index(label: &str) -> Option<(u64, usize)> {
    let (session, index) = label.strip_prefix(OVERLAY_PREFIX)?.split_once('-')?;
    Some((session.parse().ok()?, index.parse().ok()?))
}

impl Session {
    /// The monitor `label` covers, if it is an overlay of this capture.
    fn index_of(&self, label: &str) -> Option<usize> {
        overlay_index(label)
            .filter(|&(session, _)| session == self.id)
            .map(|(_, index)| index)
    }
}

/// Claim the right to start a capture; `None` while another start holds it.
fn begin_start() -> Option<StartingGuard> {
    STARTING
        .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
        .ok()
        .map(|_| StartingGuard)
}

/// Clears [`STARTING`] when the start attempt that set it ends.
struct StartingGuard;

impl Drop for StartingGuard {
    fn drop(&mut self) {
        STARTING.store(false, Ordering::Release);
    }
}

/// A region capture in progress.
struct Session {
    id: u64,
    /// One frozen frame per monitor, indexed like the overlay labels.
    frames: Vec<Frame>,
    /// App windows on screen when the frames were taken, frontmost first:
    /// a click picks one.
    windows: Vec<capture::WindowRect>,
    /// The menu bars: pointing at one outlines that whole screen, and a
    /// click picks it.
    menu_bars: Vec<capture::WindowRect>,
    /// The monitor the cursor was on; its overlay takes keyboard focus.
    cursor_index: usize,
    /// The app that was in front before the overlays took focus; it gets
    /// focus back when they close.
    previous_app: PreviousApp,
    /// The overlay the user has started annotating on. Once set, the
    /// selection stays there: other overlays cannot start a new selection.
    locked_by: Option<usize>,
    /// Annotations drawn on overlay `.0`, as an RGBA layer the size of the
    /// cropped selection in physical pixels.
    layer: Option<(usize, RgbaImage)>,
    /// A picked window drawn into a frame in place of whatever covered it,
    /// with the pixels it replaced, so picking something else can put them
    /// back.
    patch: Option<Patch>,
}

struct Patch {
    frame: usize,
    x: u32,
    y: u32,
    original: RgbaImage,
}

/// The app that had focus before the overlay (macOS process id).
type PreviousApp = Option<i32>;

/// The region capture in progress, while the overlays are open.
#[derive(Default)]
pub struct Pending(Mutex<Option<Session>>);

/// Start a region capture. Called off the main thread, after the tray menu
/// has had time to close.
pub fn start(app: &AppHandle) -> Result<(), String> {
    // Only one start at a time: a shortcut and a menu click arriving
    // together must not both pass the "nothing open" check below.
    let Some(_starting) = begin_start() else {
        return Ok(()); // another capture is starting
    };
    let state = app.state::<Pending>();
    if state.0.lock().unwrap().is_some() {
        return Ok(()); // already selecting
    }

    let (frames, cursor_index) = capture::capture_all_monitors()?;
    // At the same moment as the frames, so window outlines match the image.
    let windows = capture::app_windows();
    let menu_bars = capture::menu_bars();
    let bounds: Vec<_> = frames
        .iter()
        .map(|f| (f.x, f.y, f.width, f.height))
        .collect();
    #[cfg(target_os = "macos")]
    let previous_app = macos::frontmost_app();
    #[cfg(not(target_os = "macos"))]
    let previous_app = None;
    let id = NEXT_SESSION.fetch_add(1, Ordering::Relaxed);
    *state.0.lock().unwrap() = Some(Session {
        id,
        frames,
        windows,
        menu_bars,
        cursor_index,
        previous_app,
        locked_by: None,
        layer: None,
        patch: None,
    });

    let handle = app.clone();
    app.run_on_main_thread(move || {
        for (index, &(x, y, width, height)) in bounds.iter().enumerate() {
            if let Err(err) = open_overlay(&handle, id, index, x, y, width, height) {
                // Clean up this capture only, never a newer one.
                if let Some((_, previous_app)) = close_session(&handle, id) {
                    restore_focus(&handle, previous_app);
                }
                let lang = crate::i18n::current(&handle);
                let text = crate::i18n::Text::CannotOpenOverlay;
                crate::report(
                    &handle,
                    Err(crate::i18n::format(lang, text, &[&err.to_string()])),
                );
                return;
            }
        }
    })
    .map_err(|e| e.to_string())?;

    // Tell the overlay under the cursor where it is, so it can outline the
    // window or screen a click would pick.
    let handle = app.clone();
    std::thread::spawn(move || follow_cursor(&handle, id));
    Ok(())
}

/// Report the cursor to the overlay it is over (as fractions of that
/// screen), and null to the one it just left, so the page can outline the
/// window or screen a click would pick. Polls the cursor rather than
/// relying on mouse-move events, which macOS does not reliably send to
/// overlays that are not key.
fn follow_cursor(app: &AppHandle, id: u64) {
    // The last position sent, so an unmoved cursor sends nothing.
    let mut last: Option<(usize, [f64; 2])> = None;
    loop {
        std::thread::sleep(FOLLOW_INTERVAL);
        let (cx, cy) = capture::cursor_position();
        let target = {
            let state = app.state::<Pending>();
            let guard = state.0.lock().unwrap();
            match guard.as_ref() {
                // Annotating pins the selection to its screen.
                Some(session) if session.id == id && session.locked_by.is_some() => None,
                Some(session) if session.id == id => session
                    .frames
                    .iter()
                    .enumerate()
                    .find(|(_, f)| f.contains(cx, cy))
                    .map(|(i, f)| (i, pointer_fraction(f, cx, cy))),
                _ => return, // this capture has ended
            }
        };
        let Some((target, at)) = target else {
            continue;
        };
        if last == Some((target, at)) {
            continue;
        }
        if let Some((old, _)) = last.filter(|(old, _)| *old != target) {
            let _ = app.emit_to(
                overlay_label(id, old).as_str(),
                POINTER_EVENT,
                None::<[f64; 2]>,
            );
        }
        let _ = app.emit_to(overlay_label(id, target).as_str(), POINTER_EVENT, Some(at));
        last = Some((target, at));
    }
}

/// Fallback menu bar height (points) where none was found, e.g. while a
/// full-screen app hides it: the top strip still picks the screen.
const FALLBACK_TOP_BAR: f64 = 24.0;

/// The menu bar's height on `frame`'s screen, as a fraction of the screen:
/// the tallest menu bar along its top edge, else a fallback strip on macOS
/// (other systems have no top menu bar).
fn top_bar(frame: &Frame, menu_bars: &[capture::WindowRect]) -> f64 {
    let (fx, fy) = (f64::from(frame.x), f64::from(frame.y));
    let (fw, fh) = (f64::from(frame.width), f64::from(frame.height));
    if fh <= 0.0 {
        return 0.0;
    }
    let found = menu_bars
        .iter()
        .filter(|b| (b.y - fy).abs() < 1.0 && b.x < fx + fw && b.x + b.width > fx)
        .map(|b| b.height)
        .fold(0.0_f64, f64::max);
    let height = if found > 0.0 {
        found
    } else if cfg!(target_os = "macos") {
        FALLBACK_TOP_BAR
    } else {
        0.0
    };
    (height / fh).min(1.0)
}

/// Where the cursor is on `frame`'s monitor, as fractions of it.
fn pointer_fraction(frame: &Frame, cx: i32, cy: i32) -> [f64; 2] {
    [
        f64::from(cx - frame.x) / f64::from(frame.width.max(1)),
        f64::from(cy - frame.y) / f64::from(frame.height.max(1)),
    ]
}

fn open_overlay(
    app: &AppHandle,
    session: u64,
    index: usize,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
) -> tauri::Result<()> {
    // Built hidden; the page calls `region_ready` once the frozen frame is
    // painted, so the user never sees an empty window flash.
    let window = WebviewWindowBuilder::new(
        app,
        overlay_label(session, index),
        WebviewUrl::App("index.html".into()),
    )
    .title("zrop")
    .decorations(false)
    .resizable(false)
    .shadow(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .accept_first_mouse(true)
    .focused(false)
    .visible(false)
    .build()?;
    // Position first, then size: on a monitor with a different scale the
    // OS may resize the window as it moves there, and the size set last
    // must win.
    let (position, size) = window_geometry(x, y, width, height, capture::BOUNDS_ARE_PHYSICAL);
    window.set_position(position)?;
    window.set_size(size)?;

    #[cfg(target_os = "macos")]
    macos::cover_monitor(&window, x, y, width, height)?;

    // If an overlay goes away on its own, end its capture (and only that).
    let handle = app.clone();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::Destroyed = event
            && let Some((_, previous_app)) = close_session(&handle, session)
        {
            restore_focus(&handle, previous_app);
        }
    });
    Ok(())
}

/// The overlay windows of capture `session`.
/// Where an overlay goes, from monitor bounds in the units xcap reports:
/// physical pixels (Windows, X11) or logical points (macOS).
fn window_geometry(
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    physical: bool,
) -> (tauri::Position, tauri::Size) {
    use tauri::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize};
    if physical {
        (
            PhysicalPosition::new(x, y).into(),
            PhysicalSize::new(width, height).into(),
        )
    } else {
        (
            LogicalPosition::new(f64::from(x), f64::from(y)).into(),
            LogicalSize::new(f64::from(width), f64::from(height)).into(),
        )
    }
}

fn overlays(app: &AppHandle, session: u64) -> impl Iterator<Item = WebviewWindow> {
    app.webview_windows()
        .into_iter()
        .filter(move |(label, _)| overlay_index(label).is_some_and(|(s, _)| s == session))
        .map(|(_, window)| window)
}

/// The windows that show on `frame`'s monitor, frontmost first, as
/// fractions of it (`[left, top, right, bottom]`) and clipped to it.
/// Fractions keep the page free of monitor units and scale factors.
fn windows_on(frame: &Frame, windows: &[capture::WindowRect]) -> Vec<[f64; 4]> {
    windows_on_indexed(frame, windows)
        .into_iter()
        .map(|(_, fractions)| fractions)
        .collect()
}

/// [`windows_on`], with each window's index in `windows`.
fn windows_on_indexed(frame: &Frame, windows: &[capture::WindowRect]) -> Vec<(usize, [f64; 4])> {
    let (fx, fy) = (f64::from(frame.x), f64::from(frame.y));
    let (fw, fh) = (f64::from(frame.width), f64::from(frame.height));
    if fw <= 0.0 || fh <= 0.0 {
        return Vec::new();
    }
    windows
        .iter()
        .enumerate()
        .filter_map(|(i, w)| {
            let left = ((w.x - fx) / fw).max(0.0);
            let top = ((w.y - fy) / fh).max(0.0);
            let right = ((w.x + w.width - fx) / fw).min(1.0);
            let bottom = ((w.y + w.height - fy) / fh).min(1.0);
            (right > left && bottom > top).then_some((i, [left, top, right, bottom]))
        })
        .collect()
}

/// Window `w` clipped to `frame`'s monitor, in monitor units, and where
/// that lands in the frame's pixels (`x, y, width, height`).
fn window_in_frame(
    frame: &Frame,
    w: &capture::WindowRect,
) -> Option<(capture::WindowRect, [u32; 4])> {
    let (fx, fy) = (f64::from(frame.x), f64::from(frame.y));
    let left = w.x.max(fx);
    let top = w.y.max(fy);
    let right = (w.x + w.width).min(fx + f64::from(frame.width));
    let bottom = (w.y + w.height).min(fy + f64::from(frame.height));
    if right <= left || bottom <= top {
        return None;
    }
    let sx = f64::from(frame.image.width()) / f64::from(frame.width);
    let sy = f64::from(frame.image.height()) / f64::from(frame.height);
    let px = |v: f64, s: f64, max: u32| ((v * s).round().max(0.0) as u32).min(max);
    let x0 = px(left - fx, sx, frame.image.width());
    let y0 = px(top - fy, sy, frame.image.height());
    let x1 = px(right - fx, sx, frame.image.width());
    let y1 = px(bottom - fy, sy, frame.image.height());
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let clipped = capture::WindowRect {
        id: w.id,
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    };
    Some((clipped, [x0, y0, x1 - x0, y1 - y0]))
}

/// Put back the pixels a picked window replaced, if any.
fn unpatch(session: &mut Session) {
    if let Some(patch) = session.patch.take()
        && let Some(frame) = session.frames.get_mut(patch.frame)
    {
        image::imageops::replace(
            &mut frame.image,
            &patch.original,
            i64::from(patch.x),
            i64::from(patch.y),
        );
    }
}

/// Origins the app's own pages are served from. In development the pages
/// come from the Vite dev server instead.
const APP_ORIGINS: [&str; 3] = [
    "tauri://localhost",
    "http://tauri.localhost",
    "https://tauri.localhost",
];
const DEV_ORIGIN: &str = "http://localhost:1420";

/// Serve monitor `i`'s frozen frame as raw RGBA at `zrop://localhost/frame/i`.
///
/// Only the overlay covering monitor `i` may read it, only while its capture
/// is in progress, and only from the app's own origin. Everything else gets
/// 403 (wrong page) or 404 (no such frame, or the capture has ended).
pub fn serve_frame<R: Runtime>(
    app: &AppHandle<R>,
    requester: &str,
    request: &tauri::http::Request<Vec<u8>>,
) -> Response<Vec<u8>> {
    let origin = request
        .headers()
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok());
    let refuse = |status: StatusCode| {
        Response::builder()
            .status(status)
            .body(Vec::new())
            .expect("static response parts are valid")
    };
    let path = request.uri().path();
    let state = app.state::<Pending>();
    let guard = state.0.lock().unwrap();
    let session = guard.as_ref().map(|s| s.id);
    let index = match frame_access(requester, session, path, origin, tauri::is_dev()) {
        Ok(index) => index,
        Err(status) => {
            eprintln!("zrop: refused {path} to {requester:?} (origin {origin:?}): {status}");
            return refuse(status);
        }
    };

    let Some(frame) = guard.as_ref().and_then(|session| session.frames.get(index)) else {
        return refuse(StatusCode::NOT_FOUND);
    };
    let mut builder = Response::builder()
        .header(header::CONTENT_TYPE, "application/octet-stream")
        // The frozen screen must never be kept in a disk cache.
        .header(header::CACHE_CONTROL, "no-store")
        .header(header::VARY, "Origin");
    // Let the page read the bytes cross-origin: only its own origin, never "*".
    if let Some(origin) = origin {
        builder = builder.header(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
    }
    builder
        .body(frame.image.as_raw().clone())
        .expect("static response parts are valid")
}

/// Decide whether `requester` (a webview label) may read the frame at
/// `path` of the capture in progress (`session`), asked from `origin`.
/// Returns the monitor index, or the status to refuse with.
fn frame_access(
    requester: &str,
    session: Option<u64>,
    path: &str,
    origin: Option<&str>,
    dev: bool,
) -> Result<usize, StatusCode> {
    let index = path
        .trim_start_matches('/')
        .strip_prefix("frame/")
        .and_then(|i| i.parse::<usize>().ok())
        .ok_or(StatusCode::NOT_FOUND)?;
    let session = session.ok_or(StatusCode::NOT_FOUND)?; // the capture has ended
    if overlay_index(requester) != Some((session, index)) {
        return Err(StatusCode::FORBIDDEN);
    }
    if let Some(origin) = origin {
        let expected = APP_ORIGINS.contains(&origin) || (dev && origin == DEV_ORIGIN);
        if !expected {
            return Err(StatusCode::FORBIDDEN);
        }
    }
    Ok(index)
}

/// Sent to the page, so field names are camelCase like the page reads them
/// (`topBar`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameInfo {
    /// Which monitor this overlay covers; the frame is at `/frame/{index}`.
    index: usize,
    width: u32,
    height: u32,
    /// Whether this overlay covers the screen the cursor was on.
    active: bool,
    /// The menu bar's height as a fraction of the screen: pointing at the
    /// top this far outlines the whole screen.
    top_bar: f64,
    /// The app windows on this screen, frontmost first, as fractions of the
    /// screen: `[left, top, right, bottom]`, clipped to it.
    windows: Vec<[f64; 4]>,
}

/// Which frame the calling overlay should paint, and its physical size.
#[tauri::command]
pub fn region_frame(window: WebviewWindow, state: State<'_, Pending>) -> Result<FrameInfo, String> {
    let guard = state.0.lock().unwrap();
    let session = guard.as_ref().ok_or("no region capture in progress")?;
    let index = session
        .index_of(window.label())
        .ok_or("not an overlay of this capture")?;
    let frame = session
        .frames
        .get(index)
        .ok_or("no region capture in progress")?;
    Ok(FrameInfo {
        index,
        width: frame.image.width(),
        height: frame.image.height(),
        active: index == session.cursor_index,
        top_bar: top_bar(frame, &session.menu_bars),
        windows: windows_on(frame, &session.windows),
    })
}

/// An overlay has painted its frozen frame: show it. The one under the
/// cursor takes keyboard focus; the others appear without taking it.
#[tauri::command]
pub fn region_ready(window: WebviewWindow, state: State<'_, Pending>) -> Result<(), String> {
    let is_cursor_screen = {
        let guard = state.0.lock().unwrap();
        guard
            .as_ref()
            .is_some_and(|s| s.index_of(window.label()) == Some(s.cursor_index))
    };
    if is_cursor_screen {
        window.show().map_err(|e| e.to_string())?;
        return window.set_focus().map_err(|e| e.to_string());
    }
    #[cfg(target_os = "macos")]
    return macos::show_without_focus(&window).map_err(|e| e.to_string());
    #[cfg(not(target_os = "macos"))]
    window.show().map_err(|e| e.to_string())
}

/// A selection has started on the calling overlay: clear the others, so
/// there is only ever one selection across all screens. Returns false, and
/// clears nothing, when another overlay holds annotations.
#[tauri::command]
pub fn region_claim(app: AppHandle, window: WebviewWindow, state: State<'_, Pending>) -> bool {
    let session = {
        let guard = state.0.lock().unwrap();
        let Some(session) = guard.as_ref() else {
            return false;
        };
        let Some(index) = session.index_of(window.label()) else {
            return false; // an overlay of an earlier capture
        };
        if session.locked_by.is_some_and(|locked| locked != index) {
            return false;
        }
        session.id
    };
    for other in overlays(&app, session).filter(|w| w.label() != window.label()) {
        // The payload names the overlay that started the selection, so
        // that one can ignore the event if it ever receives it.
        let _ = other.emit_to(other.label(), CLEAR_EVENT, window.label());
    }
    true
}

/// The calling overlay has started annotating: pin the selection to it.
#[tauri::command]
pub fn region_lock(window: WebviewWindow, state: State<'_, Pending>) {
    if let Some(session) = state.0.lock().unwrap().as_mut()
        && let Some(index) = session.index_of(window.label())
        && session.locked_by.is_none()
    {
        session.locked_by = Some(index);
    }
}

/// The overlay that locked the capture gave its selection up with nothing
/// drawn on it: any overlay may start a selection again.
#[tauri::command]
pub fn region_unlock(window: WebviewWindow, state: State<'_, Pending>) {
    if let Some(session) = state.0.lock().unwrap().as_mut() {
        unlock(session, window.label());
    }
}

/// Clear the lock if `label`'s overlay holds it; another overlay's lock
/// stays.
fn unlock(session: &mut Session, label: &str) {
    if session.locked_by.is_some() && session.locked_by == session.index_of(label) {
        session.locked_by = None;
        session.layer = None;
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct PixelRect {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

/// Where `selection` lands in the frame's physical pixels: the exact area
/// that will be cropped, so the page can draw its annotation layer to match.
#[tauri::command]
pub fn region_pixel_rect(
    window: WebviewWindow,
    state: State<'_, Pending>,
    selection: Selection,
) -> Result<PixelRect, String> {
    let guard = state.0.lock().unwrap();
    let session = guard.as_ref().ok_or("no region capture in progress")?;
    let frame = session
        .index_of(window.label())
        .and_then(|index| session.frames.get(index))
        .ok_or("not an overlay of this capture")?;
    let (x, y, width, height) = to_pixels(&selection, frame.image.width(), frame.image.height())
        .ok_or("empty selection")?;
    Ok(PixelRect {
        x,
        y,
        width,
        height,
    })
}

/// The calling overlay picked window `index` of its `windows` list, or
/// nothing (`None`). A picked window is drawn into the frozen frame as it
/// is, without the windows that covered part of it. Picking something else
/// puts the frame back first; picking nothing puts back this overlay's own
/// pick only. Returns whether this
/// overlay's frame now has a window drawn in, so the page knows to fetch it
/// again.
#[tauri::command]
pub fn region_window(
    window: WebviewWindow,
    state: State<'_, Pending>,
    index: Option<usize>,
) -> Result<bool, String> {
    let mut guard = state.0.lock().unwrap();
    let session = guard.as_mut().ok_or("no region capture in progress")?;
    let frame_index = session
        .index_of(window.label())
        .ok_or("not an overlay of this capture")?;
    let Some(index) = index else {
        // Only this overlay's own pick: another screen may just have
        // picked a window of its own.
        if session
            .patch
            .as_ref()
            .is_some_and(|p| p.frame == frame_index)
        {
            unpatch(session);
        }
        return Ok(false);
    };
    pick_window(session, frame_index, index, capture::window_and_below)
}

/// Draw window `index` of overlay `frame_index`'s window list into its
/// frame without the windows covering it, using `capture` to get the
/// window and what lies below it. `Ok(false)` leaves the frame as frozen
/// where that is not available; an error means the window was not shown
/// (the frame is left as frozen too), and the page must not export.
fn pick_window(
    session: &mut Session,
    frame_index: usize,
    index: usize,
    capture: impl FnOnce(u32, capture::WindowRect) -> Result<Option<RgbaImage>, String>,
) -> Result<bool, String> {
    unpatch(session);
    let frame = session
        .frames
        .get(frame_index)
        .ok_or("no such screen in this capture")?;
    let &(source, _) = windows_on_indexed(frame, &session.windows)
        .get(index)
        .ok_or("no such window on this screen")?;
    let (clipped, [x, y, width, height]) = window_in_frame(frame, &session.windows[source])
        .ok_or("the window is not on this screen")?;
    let Some(mut shown) = capture(clipped.id, clipped)? else {
        return Ok(false); // not available here: keep the frame as frozen
    };
    if shown.dimensions() != (width, height) {
        shown =
            image::imageops::resize(&shown, width, height, image::imageops::FilterType::Triangle);
    }
    let frame = &mut session.frames[frame_index];
    let original = image::imageops::crop_imm(&frame.image, x, y, width, height).to_image();
    image::imageops::replace(&mut frame.image, &shown, i64::from(x), i64::from(y));
    session.patch = Some(Patch {
        frame: frame_index,
        x,
        y,
        original,
    });
    Ok(true)
}

/// Receive the annotation layer as raw RGBA (the request body), sized by the
/// `x-width` and `x-height` headers. It is composited onto the crop when the
/// capture finishes.
#[tauri::command]
pub fn region_set_layer(
    window: WebviewWindow,
    state: State<'_, Pending>,
    request: tauri::ipc::Request<'_>,
) -> Result<(), String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("expected raw RGBA bytes".into());
    };
    let dimension = |name: &str| -> Result<u32, String> {
        request
            .headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| format!("missing {name} header"))
    };
    let layer = RgbaImage::from_raw(dimension("x-width")?, dimension("x-height")?, bytes.clone())
        .ok_or("layer size does not match its bytes")?;
    let mut guard = state.0.lock().unwrap();
    let session = guard.as_mut().ok_or("no region capture in progress")?;
    let index = session
        .index_of(window.label())
        .ok_or("not an overlay of this capture")?;
    session.layer = Some((index, layer));
    Ok(())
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
pub fn region_finish(
    app: AppHandle,
    window: WebviewWindow,
    selection: Selection,
    action: Action,
) -> Result<(), String> {
    // Validate before closing the overlays, so a bad selection leaves the
    // user where they were instead of silently dropping the capture.
    let (id, index, rect, layer) = {
        let state = app.state::<Pending>();
        let mut guard = state.0.lock().unwrap();
        let session = guard.as_mut().ok_or("no region capture in progress")?;
        let index = session
            .index_of(window.label())
            .ok_or("not an overlay of this capture")?;
        let frame = session
            .frames
            .get(index)
            .ok_or("no region capture in progress")?;
        let rect = to_pixels(&selection, frame.image.width(), frame.image.height())
            .ok_or("empty selection")?;
        let layer = session
            .layer
            .take()
            .filter(|(owner, _)| *owner == index)
            .map(|(_, layer)| layer);
        (session.id, index, rect, layer)
    };
    let (mut frames, previous_app) =
        close_session(&app, id).ok_or("no region capture in progress")?;
    if index >= frames.len() {
        return Err("no region capture in progress".into());
    }
    let frame = frames.swap_remove(index);
    let screen = (frame.x, frame.y, frame.width, frame.height);
    let (x, y, w, h) = rect;
    let mut cropped = image::imageops::crop_imm(&frame.image, x, y, w, h).to_image();
    if let Some(layer) = layer {
        composite(&mut cropped, &layer)?;
    }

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
                    Ok(Some(path)) => crate::report(&app, Ok(Notice::saved(path))),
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
pub fn region_cancel(app: AppHandle, window: WebviewWindow) {
    let Some((session, _)) = overlay_index(window.label()) else {
        return;
    };
    if let Some((_, previous_app)) = close_session(&app, session) {
        restore_focus(&app, previous_app);
    }
}

/// End capture `session`: close its overlays and hand back the frames that
/// were being selected from, plus the app to return focus to. `None` when
/// that capture is not the one in progress (already ended, or a newer one
/// has started), in which case the newer capture is left alone. Safe to
/// call twice.
fn close_session(app: &AppHandle, session: u64) -> Option<(Vec<Frame>, PreviousApp)> {
    let ended = {
        let state = app.state::<Pending>();
        let mut guard = state.0.lock().unwrap();
        if guard.as_ref().is_some_and(|s| s.id == session) {
            guard.take()
        } else {
            None
        }
    };
    for window in overlays(app, session) {
        let _ = window.destroy();
    }
    ended.map(|s| (s.frames, s.previous_app))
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

/// Draw the annotation layer over the cropped capture (alpha-blended).
fn composite(cropped: &mut RgbaImage, layer: &RgbaImage) -> Result<(), String> {
    if cropped.dimensions() != layer.dimensions() {
        return Err(format!(
            "annotation layer is {:?}, capture is {:?}",
            layer.dimensions(),
            cropped.dimensions()
        ));
    }
    image::imageops::overlay(cropped, layer, 0, 0);
    Ok(())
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
    fn composite_blends_layer_over_capture() {
        let mut capture = RgbaImage::from_pixel(2, 1, image::Rgba([0, 0, 255, 255]));
        let mut layer = RgbaImage::new(2, 1); // fully transparent
        layer.put_pixel(1, 0, image::Rgba([255, 0, 0, 255]));
        composite(&mut capture, &layer).unwrap();
        assert_eq!(capture.get_pixel(0, 0).0, [0, 0, 255, 255]); // untouched
        assert_eq!(capture.get_pixel(1, 0).0, [255, 0, 0, 255]); // annotated
        assert!(composite(&mut capture, &RgbaImage::new(3, 1)).is_err());
    }

    #[test]
    fn only_the_matching_overlay_reads_its_frame() {
        let app = Some("tauri://localhost");
        let now = Some(7); // the capture in progress
        let access = |requester, path| frame_access(requester, now, path, app, false);
        assert_eq!(access("overlay-7-1", "/frame/1"), Ok(1));
        // Another overlay, the toast, or no window at all.
        assert_eq!(
            access("overlay-7-0", "/frame/1"),
            Err(StatusCode::FORBIDDEN)
        );
        assert_eq!(access("toast", "/frame/0"), Err(StatusCode::FORBIDDEN));
        assert_eq!(access("", "/frame/0"), Err(StatusCode::FORBIDDEN));
        // An overlay left over from an earlier capture.
        assert_eq!(
            access("overlay-6-0", "/frame/0"),
            Err(StatusCode::FORBIDDEN)
        );
        // Unknown paths.
        assert_eq!(
            access("overlay-7-0", "/frame/x"),
            Err(StatusCode::NOT_FOUND)
        );
        assert_eq!(access("overlay-7-0", "/other"), Err(StatusCode::NOT_FOUND));
        // The capture has ended.
        assert_eq!(
            frame_access("overlay-7-0", None, "/frame/0", app, false),
            Err(StatusCode::NOT_FOUND)
        );
    }

    #[test]
    fn frames_are_refused_to_unexpected_origins() {
        let from = |origin, dev| frame_access("overlay-7-0", Some(7), "/frame/0", origin, dev);
        assert_eq!(from(Some("https://tauri.localhost"), false), Ok(0));
        assert_eq!(
            from(Some("https://example.com"), false),
            Err(StatusCode::FORBIDDEN)
        );
        assert_eq!(from(Some("null"), false), Err(StatusCode::FORBIDDEN));
        // The dev server only counts in development.
        assert_eq!(from(Some(DEV_ORIGIN), false), Err(StatusCode::FORBIDDEN));
        assert_eq!(from(Some(DEV_ORIGIN), true), Ok(0));
        // Same-origin requests may send no Origin header at all.
        assert_eq!(from(None, false), Ok(0));
    }

    #[test]
    fn only_one_capture_starts_at_a_time() {
        let first = begin_start().expect("free at first");
        assert!(begin_start().is_none(), "a second trigger is ignored");
        // Many triggers at once: exactly one wins while the first is held.
        let winners = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..8)
                .map(|_| scope.spawn(|| begin_start().is_some()))
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().unwrap())
                .filter(|&won| won)
                .count()
        });
        assert_eq!(winners, 0);
        drop(first);
        assert!(begin_start().is_some(), "free again once the start is over");
    }

    #[test]
    fn overlay_geometry_keeps_the_units_xcap_reports() {
        use tauri::{Position, Size};
        // Windows at 150 %: a 2560×1440 px monitor right of the main one.
        let (p, s) = window_geometry(1920, 0, 2560, 1440, true);
        assert!(matches!(p, Position::Physical(p) if (p.x, p.y) == (1920, 0)));
        assert!(matches!(s, Size::Physical(s) if (s.width, s.height) == (2560, 1440)));
        // macOS: points.
        let (p, s) = window_geometry(-1280, -200, 1280, 800, false);
        assert!(matches!(p, Position::Logical(p) if (p.x, p.y) == (-1280.0, -200.0)));
        assert!(matches!(s, Size::Logical(s) if (s.width, s.height) == (1280.0, 800.0)));
    }

    #[test]
    fn windows_become_clipped_fractions_of_their_screen() {
        use capture::WindowRect;
        let frame = Frame {
            image: RgbaImage::new(1, 1),
            x: 1000,
            y: 0,
            width: 1000,
            height: 500,
        };
        let windows = [
            // Inside: a quarter-width window, top-left at the centre.
            WindowRect {
                id: 0,
                x: 1500.0,
                y: 250.0,
                width: 250.0,
                height: 125.0,
            },
            // Hanging off the left edge into the previous screen: clipped.
            WindowRect {
                id: 0,
                x: 900.0,
                y: 0.0,
                width: 200.0,
                height: 500.0,
            },
            // Entirely on another screen: left out.
            WindowRect {
                id: 0,
                x: 0.0,
                y: 0.0,
                width: 400.0,
                height: 300.0,
            },
        ];
        assert_eq!(
            windows_on(&frame, &windows),
            vec![[0.5, 0.5, 0.75, 0.75], [0.0, 0.0, 0.1, 1.0]]
        );
        assert_eq!(pointer_fraction(&frame, 1250, 100), [0.25, 0.2]);
    }

    #[test]
    fn a_picked_window_maps_to_frame_pixels_and_back() {
        use capture::WindowRect;
        // A Retina screen at (1000, 0), 1000 x 500 points, 2000 x 1000 px.
        let frame = Frame {
            image: RgbaImage::new(2000, 1000),
            x: 1000,
            y: 0,
            width: 1000,
            height: 500,
        };
        // Hanging off the left edge: clipped to the screen, then doubled.
        let w = WindowRect {
            id: 7,
            x: 900.0,
            y: 100.0,
            width: 300.0,
            height: 200.0,
        };
        let (clipped, px) = window_in_frame(&frame, &w).unwrap();
        assert_eq!((clipped.id, clipped.x, clipped.width), (7, 1000.0, 200.0));
        assert_eq!(px, [0, 200, 400, 400]);
        // On another screen: nothing.
        let away = WindowRect { x: 0.0, ..w };
        assert!(window_in_frame(&frame, &away).is_none());

        // Patching and un-patching restores the frozen pixels.
        let mut session = Session {
            id: 1,
            frames: vec![frame],
            windows: vec![w],
            menu_bars: Vec::new(),
            cursor_index: 0,
            previous_app: None,
            locked_by: None,
            layer: None,
            patch: None,
        };
        let image = &mut session.frames[0].image;
        let original = image::imageops::crop_imm(image, 0, 200, 400, 400).to_image();
        let shown = RgbaImage::from_pixel(400, 400, image::Rgba([255, 0, 0, 255]));
        image::imageops::replace(image, &shown, 0, 200);
        session.patch = Some(Patch {
            frame: 0,
            x: 0,
            y: 200,
            original,
        });
        unpatch(&mut session);
        assert!(session.patch.is_none());
        assert_eq!(session.frames[0].image.get_pixel(10, 300).0, [0, 0, 0, 0]);
    }

    #[test]
    fn a_failed_window_capture_is_an_error_and_leaves_the_frame_frozen() {
        use capture::WindowRect;
        let frozen = image::Rgba([10, 20, 30, 255]);
        let mut session = Session {
            id: 5,
            frames: vec![Frame {
                image: RgbaImage::from_pixel(200, 100, frozen),
                x: 0,
                y: 0,
                width: 100,
                height: 50,
            }],
            windows: vec![WindowRect {
                id: 9,
                x: 10.0,
                y: 10.0,
                width: 40.0,
                height: 20.0,
            }],
            menu_bars: Vec::new(),
            cursor_index: 0,
            previous_app: None,
            locked_by: None,
            layer: None,
            patch: None,
        };
        let untouched =
            |s: &Session| s.patch.is_none() && s.frames[0].image.pixels().all(|p| *p == frozen);

        // The native capture returns nothing (macOS: CGWindowListCreateImage
        // gave no image): an error, not "nothing picked".
        let err = pick_window(&mut session, 0, 0, |_, _| {
            Err("cannot capture window 9".into())
        });
        assert!(err.is_err());
        assert!(untouched(&session));

        // A window index the screen does not have: an error too.
        assert!(pick_window(&mut session, 0, 3, |_, _| unreachable!()).is_err());
        assert!(untouched(&session));

        // Not available on this platform: the frozen frame stays, no error.
        assert_eq!(pick_window(&mut session, 0, 0, |_, _| Ok(None)), Ok(false));
        assert!(untouched(&session));

        // Captured: drawn at the window's pixels (2x), and the frame is back
        // to frozen once un-picked.
        let red = image::Rgba([255, 0, 0, 255]);
        let picked = pick_window(&mut session, 0, 0, |id, rect| {
            assert_eq!((id, rect.width), (9, 40.0));
            Ok(Some(RgbaImage::from_pixel(80, 40, red)))
        });
        assert_eq!(picked, Ok(true));
        assert_eq!(*session.frames[0].image.get_pixel(20, 20), red);
        assert_eq!(*session.frames[0].image.get_pixel(5, 5), frozen);
        unpatch(&mut session);
        assert!(untouched(&session));
    }

    #[test]
    fn only_the_locking_overlay_unlocks() {
        let mut session = Session {
            id: 3,
            frames: Vec::new(),
            windows: Vec::new(),
            menu_bars: Vec::new(),
            cursor_index: 0,
            previous_app: None,
            locked_by: Some(1),
            layer: None,
            patch: None,
        };
        unlock(&mut session, &overlay_label(3, 0));
        assert_eq!(session.locked_by, Some(1));
        unlock(&mut session, &overlay_label(4, 1)); // another capture
        assert_eq!(session.locked_by, Some(1));
        unlock(&mut session, &overlay_label(3, 1));
        assert_eq!(session.locked_by, None);
    }

    #[test]
    fn frame_info_uses_the_names_the_page_reads() {
        let info = FrameInfo {
            index: 0,
            width: 10,
            height: 10,
            active: true,
            top_bar: 0.03,
            windows: vec![[0.0, 0.0, 1.0, 1.0]],
        };
        let json = serde_json::to_value(info).unwrap();
        for key in ["index", "width", "height", "active", "topBar", "windows"] {
            assert!(json.get(key).is_some(), "missing {key} in {json}");
        }
    }

    #[test]
    fn top_bar_is_the_menu_bar_along_the_screen_top() {
        use capture::WindowRect;
        let side = Frame {
            image: RgbaImage::new(1, 1),
            x: 1512,
            y: -200,
            width: 1920,
            height: 1080,
        };
        let bars = [
            // The main screen's notched bar: not this screen.
            WindowRect {
                id: 0,
                x: 0.0,
                y: 0.0,
                width: 1512.0,
                height: 37.0,
            },
            // This screen's bar.
            WindowRect {
                id: 0,
                x: 1512.0,
                y: -200.0,
                width: 1920.0,
                height: 24.0,
            },
        ];
        assert_eq!(top_bar(&side, &bars), 24.0 / 1080.0);
        // No bar found (a full-screen app hides it): a fallback strip on
        // macOS, nothing elsewhere.
        let expected = if cfg!(target_os = "macos") {
            24.0 / 1080.0
        } else {
            0.0
        };
        assert_eq!(top_bar(&side, &[]), expected);
    }

    #[test]
    fn overlay_labels_round_trip() {
        assert_eq!(overlay_index(&overlay_label(7, 0)), Some((7, 0)));
        assert_eq!(overlay_index(&overlay_label(12, 3)), Some((12, 3)));
        assert_eq!(overlay_index("toast"), None);
        assert_eq!(overlay_index("overlay-x"), None);
        assert_eq!(overlay_index("overlay-1"), None); // the old, session-less form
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
    fn at_150_percent_a_fractional_start_widens_the_crop() {
        // x = 1, width 4 CSS px at 1.5x: pixels floor(1.5) = 1 to
        // ceil(7.5) = 8, so 7 wide, not round(4 * 1.5) = 6. The overlay's
        // size label (pixelSize in src/main.ts) rounds the same way.
        let sel = Selection {
            view_width: 1000.0,
            view_height: 1000.0,
            ..sel(1.0, 1.0, 4.0, 4.0)
        };
        assert_eq!(to_pixels(&sel, 1500, 1500), Some((1, 1, 7, 7)));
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
