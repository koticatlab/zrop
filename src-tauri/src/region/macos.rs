use objc2_app_kit::{NSScreenSaverWindowLevel, NSWindow, NSWindowCollectionBehavior};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGDisplayBounds, CGMainDisplayID};
use tauri::WebviewWindow;

/// Make the overlay cover the whole monitor, menu bar included, and show
/// over full-screen apps on the current Space.
///
/// `x, y, width, height` are the monitor's bounds in global display
/// coordinates (points, origin top-left of the primary display).
pub fn cover_monitor(
    window: &WebviewWindow,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
) -> tauri::Result<()> {
    let ptr = window.ns_window()?;
    // SAFETY: Tauri hands back the live NSWindow backing `window`; we are on
    // the main thread (called from run_on_main_thread) and only borrow it.
    let ns_window: &NSWindow = unsafe { &*(ptr as *const NSWindow) };

    ns_window.setLevel(NSScreenSaverWindowLevel);
    ns_window.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::IgnoresCycle,
    );

    // AppKit frames have their origin at the bottom-left of the primary
    // display; flip from the top-left display coordinates. Setting the frame
    // directly also stops AppKit from pushing the window below the menu bar.
    let primary_height = CGDisplayBounds(CGMainDisplayID()).size.height;
    let frame = CGRect::new(
        CGPoint::new(x as f64, primary_height - (y as f64 + height as f64)),
        CGSize::new(width as f64, height as f64),
    );
    ns_window.setFrame_display(frame, true);
    Ok(())
}

/// Process id of the app currently in front, if any.
pub fn frontmost_app() -> Option<i32> {
    use objc2_app_kit::NSWorkspace;
    let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    let pid = app.processIdentifier();
    // Never hand focus "back" to ourselves.
    (pid != std::process::id() as i32).then_some(pid)
}

/// Bring the app with process id `pid` to the front. Returns false when it
/// is gone or refuses.
pub fn activate_app(pid: i32) -> bool {
    use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication};
    NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
        .is_some_and(|app| app.activateWithOptions(NSApplicationActivationOptions::empty()))
}

/// Show an overlay without making it the key window, so keyboard focus
/// stays on the overlay under the cursor.
pub fn show_without_focus(window: &WebviewWindow) -> tauri::Result<()> {
    let ptr = window.ns_window()?;
    // SAFETY: as in `cover_monitor`; called from a command on the main thread.
    let ns_window: &NSWindow = unsafe { &*(ptr as *const NSWindow) };
    ns_window.orderFrontRegardless();
    Ok(())
}
