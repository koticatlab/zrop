use objc2_app_kit::{NSStatusWindowLevel, NSWindow, NSWindowCollectionBehavior};
use tauri::WebviewWindow;

fn ns_window(window: &WebviewWindow) -> tauri::Result<&NSWindow> {
    let ptr = window.ns_window()?;
    // SAFETY: Tauri hands back the live NSWindow backing `window`; callers
    // run on the main thread and only borrow it for the call.
    Ok(unsafe { &*(ptr as *const NSWindow) })
}

/// Keep the toast above normal windows, on every Space and over
/// full-screen apps, and out of the window cycle.
pub fn float(window: &WebviewWindow) -> tauri::Result<()> {
    let ns_window = ns_window(window)?;
    ns_window.setLevel(NSStatusWindowLevel);
    ns_window.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::IgnoresCycle,
    );
    Ok(())
}

/// Show the toast without making zrop the active app, so the app the user
/// is working in keeps keyboard focus.
pub fn show_without_focus(window: &WebviewWindow) -> tauri::Result<()> {
    ns_window(window)?.orderFrontRegardless();
    Ok(())
}
