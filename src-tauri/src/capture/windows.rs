use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

/// Cursor position in virtual-screen coordinates. The app is per-monitor
/// DPI aware (Tauri sets this), so these are physical pixels, the same space
/// xcap's `Monitor::x/y/width/height` report on Windows.
pub fn cursor_position() -> (i32, i32) {
    let mut point = POINT::default();
    // SAFETY: GetCursorPos only writes the POINT we pass.
    match unsafe { GetCursorPos(&mut point) } {
        Ok(()) => (point.x, point.y),
        Err(_) => (0, 0), // e.g. on a secure desktop; falls back to the primary monitor
    }
}
