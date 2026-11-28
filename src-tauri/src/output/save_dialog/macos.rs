//! The native save panel, centred on the screen the capture came from.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use dispatch2::{DispatchQueue, DispatchTime, MainThreadBound};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSModalResponseOK, NSSavePanel, NSWindow};
use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{CGDisplayBounds, CGMainDisplayID};
use objc2_foundation::{NSArray, NSString, NSURL};
use objc2_uniform_type_identifiers::UTTypePNG;
use tauri::AppHandle;

use super::Bounds;

/// Show the save panel and wait for the user. Call off the main thread.
pub fn ask(
    app: &AppHandle,
    start_dir: Option<PathBuf>,
    file_name: String,
    screen: Bounds,
) -> Option<PathBuf> {
    let (tx, rx) = mpsc::channel();
    let message = crate::i18n::text(crate::i18n::current(app), crate::i18n::Text::SavePanel);
    app.run_on_main_thread(move || {
        let _ = tx.send(run(start_dir.as_deref(), &file_name, screen, message));
    })
    .ok()?;
    rx.recv().ok().flatten()
}

fn run(
    start_dir: Option<&Path>,
    file_name: &str,
    screen: Bounds,
    message: &str,
) -> Option<PathBuf> {
    let mtm = MainThreadMarker::new()?;
    let panel = NSSavePanel::savePanel(mtm);
    panel.setNameFieldStringValue(&NSString::from_str(file_name));
    panel.setMessage(Some(&NSString::from_str(message)));
    panel.setCanCreateDirectories(true);
    // SAFETY: reading a UniformTypeIdentifiers constant.
    panel.setAllowedContentTypes(&NSArray::from_slice(&[unsafe { UTTypePNG }]));
    if let Some(dir) = start_dir {
        let url =
            NSURL::fileURLWithPath_isDirectory(&NSString::from_str(&dir.to_string_lossy()), true);
        panel.setDirectoryURL(Some(&url));
    }

    center(&panel, screen);
    // The panel may restore a remembered position as it opens; centre it
    // again once it is on screen. The main queue is served inside runModal.
    let bound = MainThreadBound::new(panel.clone(), mtm);
    if let Ok(when) = DispatchTime::try_from(Duration::from_millis(30)) {
        let _ = DispatchQueue::main().after(when, move || {
            if let Some(mtm) = MainThreadMarker::new() {
                center(bound.get(mtm), screen);
            }
        });
    }

    NSApplication::sharedApplication(mtm).activate();
    if panel.runModal() != NSModalResponseOK {
        return None;
    }
    let path = panel.URL()?.path()?;
    Some(PathBuf::from(path.to_string()))
}

/// Centre `window` on the screen with the given bounds (points, origin at
/// the top-left of the primary display).
fn center(window: &NSWindow, (x, y, width, height): Bounds) {
    let size = window.frame().size;
    let left = x as f64 + (width as f64 - size.width) / 2.0;
    let top = y as f64 + (height as f64 - size.height) / 2.0;
    // AppKit's origin is the bottom-left of the primary display.
    let primary_height = CGDisplayBounds(CGMainDisplayID()).size.height;
    window.setFrameOrigin(CGPoint::new(left, primary_height - (top + size.height)));
}

/// Let the user pick a folder, starting in `start`. Call off the main
/// thread; the panel runs on it.
pub fn choose_folder(app: &AppHandle, start: Option<PathBuf>) -> Option<PathBuf> {
    let lang = crate::i18n::current(app);
    let message = crate::i18n::text(lang, crate::i18n::Text::ChooseSaveFolder);
    let prompt = crate::i18n::text(lang, crate::i18n::Text::ChooseButton);
    let (tx, rx) = mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = tx.send(run_folder_panel(start.as_deref(), message, prompt));
    })
    .ok()?;
    rx.recv().ok().flatten()
}

fn run_folder_panel(start: Option<&Path>, message: &str, prompt: &str) -> Option<PathBuf> {
    use objc2_app_kit::NSOpenPanel;
    let mtm = MainThreadMarker::new()?;
    let panel = NSOpenPanel::openPanel(mtm);
    panel.setCanChooseDirectories(true);
    panel.setCanChooseFiles(false);
    panel.setAllowsMultipleSelection(false);
    panel.setCanCreateDirectories(true);
    panel.setMessage(Some(&NSString::from_str(message)));
    panel.setPrompt(Some(&NSString::from_str(prompt)));
    if let Some(dir) = start {
        let url =
            NSURL::fileURLWithPath_isDirectory(&NSString::from_str(&dir.to_string_lossy()), true);
        panel.setDirectoryURL(Some(&url));
    }
    NSApplication::sharedApplication(mtm).activate();
    if panel.runModal() != NSModalResponseOK {
        return None;
    }
    let path = panel.URL()?.path()?;
    Some(PathBuf::from(path.to_string()))
}
