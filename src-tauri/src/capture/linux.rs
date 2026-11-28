/// Cursor position on the X11 root window, the same space xcap uses for
/// monitors under X11. Wayland does not let apps read the global cursor,
/// so there (or when X is unreachable) this returns the origin and capture
/// falls back to the primary monitor.
pub fn cursor_position() -> (i32, i32) {
    query_pointer().unwrap_or((0, 0))
}

fn query_pointer() -> Option<(i32, i32)> {
    let (conn, screen_num) = xcb::Connection::connect(None).ok()?;
    let root = conn
        .get_setup()
        .roots()
        .nth(usize::try_from(screen_num).ok()?)?
        .root();
    let cookie = conn.send_request(&xcb::x::QueryPointer { window: root });
    let reply = conn.wait_for_reply(cookie).ok()?;
    Some((i32::from(reply.root_x()), i32::from(reply.root_y())))
}
