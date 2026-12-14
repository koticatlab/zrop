//! Opening zrop when the user logs in (Preferences › General).
//!
//! On macOS 13 and later zrop registers itself as a login item
//! (SMAppService), listed in System Settings › General › Login Items › Open
//! at Login; macOS 12 has no such API and gets a LaunchAgent instead. Windows
//! uses a Run registry value, Linux an autostart .desktop file.
//!
//! Whether it is on is always asked of the system, never kept in the
//! settings, so it stays right when the user changes it in System Settings.

#[cfg(target_os = "macos")]
mod macos;

use auto_launch::AutoLaunch;

/// The name zrop is registered under, where the system asks for one.
const NAME: &str = "com.koticatlab.zrop";

/// The running zrop's executable.
fn exe() -> Result<String, String> {
    let exe = std::env::current_exe().and_then(|p| p.canonicalize());
    exe.map(|p| p.display().to_string())
        .map_err(|e| e.to_string())
}

#[cfg(target_os = "macos")]
fn launcher() -> Result<AutoLaunch, String> {
    macos::launcher(&exe()?)
}

#[cfg(not(target_os = "macos"))]
fn launcher() -> Result<AutoLaunch, String> {
    auto_launch::AutoLaunchBuilder::new()
        .set_app_name(NAME)
        .set_app_path(&exe()?)
        .build()
        .map_err(|e| e.to_string())
}

/// Whether zrop opens at login; false when the system cannot say.
pub fn is_enabled() -> bool {
    launcher()
        .and_then(|l| l.is_enabled().map_err(|e| e.to_string()))
        .unwrap_or(false)
}

/// Whether the user must allow zrop in the system's settings before it can
/// open at login (macOS: turned off under Allow in the Background).
pub fn needs_approval() -> bool {
    #[cfg(target_os = "macos")]
    return macos::needs_approval();
    #[cfg(not(target_os = "macos"))]
    false
}

/// Turn opening at login on or off. On failure returns why. When the user
/// has to allow zrop first (`needs_approval`), turning it on opens the
/// system's settings for them to do so.
pub fn set(enabled: bool) -> Result<(), String> {
    let launcher = launcher()?;
    let changed = if enabled {
        launcher.enable()
    } else {
        launcher.disable()
    };
    #[cfg(target_os = "macos")]
    if enabled && macos::needs_approval() {
        macos::open_login_items();
        return Ok(());
    }
    match changed {
        // Turning off what is already off: Windows reports the missing
        // registry value; that is not a failure.
        Err(auto_launch::Error::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        other => other.map_err(|e| e.to_string()),
    }
}

/// At startup: bring an older registration up to date (see `macos::migrate`).
pub fn tidy() {
    #[cfg(target_os = "macos")]
    if let Ok(exe) = exe() {
        macos::migrate(&exe);
    }
}
