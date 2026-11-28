//! Screen capture behind one platform-neutral interface.
//!
//! Platform differences (finding the cursor, permissions) stay in the
//! per-OS submodules; everything above this module only sees [`Frame`].

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as platform;

use image::RgbaImage;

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

/// Capture the whole monitor the mouse cursor is on.
pub fn capture_monitor_at_cursor() -> Result<Frame, String> {
    let (cx, cy) = platform::cursor_position();
    let monitor = xcap::Monitor::from_point(cx, cy)
        .or_else(|_| primary_monitor())
        .map_err(|e| format!("no monitor found: {e}"))?;

    let image = monitor
        .capture_image()
        .map_err(|e| format!("capture failed: {e}"))?;
    let err = |e: xcap::XCapError| format!("monitor info unavailable: {e}");
    Ok(Frame {
        image,
        x: monitor.x().map_err(err)?,
        y: monitor.y().map_err(err)?,
        width: monitor.width().map_err(err)?,
        height: monitor.height().map_err(err)?,
    })
}

/// Bounds of the monitor under the cursor in logical coordinates
/// (points on macOS): `(x, y, width, height)`. Used to place small windows.
pub fn monitor_bounds_at_cursor() -> Option<(i32, i32, u32, u32)> {
    let (cx, cy) = platform::cursor_position();
    let monitor = xcap::Monitor::from_point(cx, cy)
        .or_else(|_| primary_monitor())
        .ok()?;
    Some((
        monitor.x().ok()?,
        monitor.y().ok()?,
        monitor.width().ok()?,
        monitor.height().ok()?,
    ))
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
