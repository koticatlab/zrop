use objc2_core_graphics::CGEvent;

/// Cursor position in global display coordinates (points, origin at the
/// top-left of the primary display). This is the same space xcap's
/// `Monitor::from_point` and `Monitor::x/y` use on macOS.
pub fn cursor_position() -> (i32, i32) {
    let event = CGEvent::new(None);
    let point = CGEvent::location(event.as_deref());
    (point.x.floor() as i32, point.y.floor() as i32)
}
