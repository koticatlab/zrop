//! Screen capture behind one platform-neutral interface.
//!
//! Platform differences (finding the cursor, permissions) stay in the
//! per-OS submodules; everything above this module only sees [`Frame`].

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as platform;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
use self::windows as platform;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as platform;

use image::RgbaImage;

/// Whether monitor bounds (`Frame::x/y/width/height`, the cursor position)
/// are physical pixels. xcap reports logical points on macOS and physical
/// pixels on Windows and X11; Tauri needs to be told which, or windows land
/// in the wrong place and at the wrong size on scaled displays (150 %:
/// 1920 physical pixels are 1280 logical ones).
pub const BOUNDS_ARE_PHYSICAL: bool = cfg!(not(target_os = "macos"));

/// One captured monitor.
pub struct Frame {
    /// Pixels at the monitor's physical resolution.
    pub image: RgbaImage,
    /// Monitor origin and size in the OS's logical coordinate space
    /// (points on macOS), used to place windows over it.
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// A window's bounds, in the same units as [`Frame`]'s monitor bounds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowRect {
    /// The system's id for the window, to capture it on its own.
    pub id: u32,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Smallest window (either side, in monitor units) offered for capture;
/// smaller ones are usually invisible helpers.
const MIN_WINDOW_SIDE: f64 = 40.0;

/// Ordinary app windows on screen, frontmost first, for picking a window to
/// capture. Taken together with the frames, so they match the frozen image.
pub fn app_windows() -> Vec<WindowRect> {
    #[cfg(target_os = "macos")]
    let windows = macos::app_windows();
    // Elsewhere xcap lists the windows (without a layer to filter on).
    #[cfg(not(target_os = "macos"))]
    let windows = xcap::Window::all()
        .unwrap_or_default()
        .into_iter()
        .filter(|w| !w.is_minimized().unwrap_or(true))
        .filter(|w| w.pid().ok() != Some(std::process::id()))
        .filter_map(|w| {
            Some(WindowRect {
                id: w.id().ok()?,
                x: f64::from(w.x().ok()?),
                y: f64::from(w.y().ok()?),
                width: f64::from(w.width().ok()?),
                height: f64::from(w.height().ok()?),
            })
        })
        .collect::<Vec<_>>();
    windows
        .into_iter()
        .filter(|w| w.width >= MIN_WINDOW_SIDE && w.height >= MIN_WINDOW_SIDE)
        .collect()
}

/// What the screen would show in `rect` (monitor units) with every window
/// above window `id` taken away: the window itself and what lies under it,
/// at the screen's physical resolution. Used to capture a window that other
/// windows partly cover.
///
/// `Ok(None)` where this is not available (only macOS does it for now):
/// the caller then keeps the frozen frame as it is. `Err` when it is
/// available but failed, so the window cannot be shown uncovered.
pub fn window_and_below(id: u32, rect: WindowRect) -> Result<Option<RgbaImage>, String> {
    #[cfg(target_os = "macos")]
    {
        macos::window_and_below(id, rect)
            .map(Some)
            .ok_or_else(|| format!("cannot capture window {id}"))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (id, rect);
        Ok(None)
    }
}

/// The menu bars along the top of the screens (macOS); none elsewhere.
pub fn menu_bars() -> Vec<WindowRect> {
    #[cfg(target_os = "macos")]
    {
        macos::menu_bars()
    }
    #[cfg(not(target_os = "macos"))]
    {
        Vec::new()
    }
}

/// Cursor position in the OS's logical coordinate space (points on macOS),
/// the same space as [`Frame`]'s `x`/`y`.
pub fn cursor_position() -> (i32, i32) {
    platform::cursor_position()
}

/// Capture every monitor at once, for selecting a region on any of them.
/// Returns the frames and the index of the one under the cursor.
pub fn capture_all_monitors() -> Result<(Vec<Frame>, usize), String> {
    let count = xcap::Monitor::all()
        .map_err(|e| format!("no monitor found: {e}"))?
        .len();
    if count == 0 {
        return Err("no monitor found".into());
    }

    // Capture in parallel: each 5K monitor takes a noticeable moment. Each
    // thread looks up its own monitor, because xcap's monitor handle cannot
    // be shared across threads on Windows (it wraps a raw HMONITOR).
    let frames: Vec<Result<Frame, String>> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..count)
            .map(|index| {
                scope.spawn(move || {
                    let monitor = xcap::Monitor::all()
                        .map_err(|e| format!("no monitor found: {e}"))?
                        .into_iter()
                        .nth(index)
                        .ok_or("the monitors changed during capture")?;
                    frame_of(&monitor)
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| {
                h.join()
                    .unwrap_or_else(|_| Err("capture thread panicked".into()))
            })
            .collect()
    });
    let frames = frames.into_iter().collect::<Result<Vec<_>, _>>()?;

    let (cx, cy) = platform::cursor_position();
    let cursor_index = frames.iter().position(|f| f.contains(cx, cy)).unwrap_or(0);
    Ok((frames, cursor_index))
}

fn frame_of(monitor: &xcap::Monitor) -> Result<Frame, String> {
    let err = |e: xcap::XCapError| format!("monitor info unavailable: {e}");
    let image = monitor
        .capture_image()
        .map_err(|e| format!("capture failed: {e}"))?;
    Ok(Frame {
        image,
        x: monitor.x().map_err(err)?,
        y: monitor.y().map_err(err)?,
        width: monitor.width().map_err(err)?,
        height: monitor.height().map_err(err)?,
    })
}

impl Frame {
    /// Whether the point (logical coordinates) lies on this monitor.
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x
            && y >= self.y
            && i64::from(x) < i64::from(self.x) + i64::from(self.width)
            && i64::from(y) < i64::from(self.y) + i64::from(self.height)
    }
}

/// The monitor under the cursor, for placing windows: its bounds in
/// [`BOUNDS_ARE_PHYSICAL`] units and its scale factor (physical
/// pixels per logical pixel).
pub struct MonitorAt {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
}

pub fn monitor_at_cursor() -> Option<MonitorAt> {
    let (cx, cy) = platform::cursor_position();
    let monitor = xcap::Monitor::from_point(cx, cy)
        .or_else(|_| primary_monitor())
        .ok()?;
    Some(MonitorAt {
        x: monitor.x().ok()?,
        y: monitor.y().ok()?,
        width: monitor.width().ok()?,
        height: monitor.height().ok()?,
        scale: f64::from(monitor.scale_factor().unwrap_or(1.0)).max(0.1),
    })
}

fn primary_monitor() -> xcap::XCapResult<xcap::Monitor> {
    let monitors = xcap::Monitor::all()?;
    let index = monitors
        .iter()
        .position(|m| m.is_primary().unwrap_or(false))
        .unwrap_or(0);
    monitors
        .into_iter()
        .nth(index)
        .ok_or_else(|| xcap::XCapError::new("no monitors"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(x: i32, y: i32, width: u32, height: u32) -> Frame {
        Frame {
            image: RgbaImage::new(1, 1),
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn contains_uses_half_open_bounds() {
        let main = frame(0, 0, 1440, 900);
        assert!(main.contains(0, 0));
        assert!(main.contains(1439, 899));
        assert!(!main.contains(1440, 0));

        // A second display to the left, above the main one's top edge.
        let left = frame(-1920, -180, 1920, 1080);
        assert!(left.contains(-1, -180));
        assert!(!left.contains(0, 10));
    }
}

#[cfg(test)]
mod window_tests {
    /// Lists the windows it would offer (needs a display):
    /// `cargo test -- --ignored lists_app_windows --nocapture`
    #[test]
    #[ignore]
    fn lists_app_windows() {
        let windows = super::app_windows();
        println!("{} app windows", windows.len());
        for w in windows.iter().take(5) {
            println!("  {:?}", w);
        }
        println!("menu bars: {:?}", super::menu_bars());
    }
}
