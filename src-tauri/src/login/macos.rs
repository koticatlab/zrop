//! Login items on macOS: SMAppService on 13 and later, a LaunchAgent on 12.

use auto_launch::{AutoLaunch, AutoLaunchBuilder, MacOSLaunchMode};
use objc2_foundation::{NSOperatingSystemVersion, NSProcessInfo};
use smappservice_rs::{AppService, ServiceStatus, ServiceType};

use super::NAME;

/// SMAppService arrived in macOS 13. Asking for its class on 12 would
/// abort, so check first.
fn has_sm_app_service() -> bool {
    NSProcessInfo::processInfo().isOperatingSystemAtLeastVersion(NSOperatingSystemVersion {
        majorVersion: 13,
        minorVersion: 0,
        patchVersion: 0,
    })
}

fn build(exe: &str, mode: MacOSLaunchMode) -> Result<AutoLaunch, String> {
    AutoLaunchBuilder::new()
        .set_app_name(NAME)
        .set_app_path(exe)
        .set_bundle_identifiers(&[NAME])
        .set_macos_launch_mode(mode)
        .build()
        .map_err(|e| e.to_string())
}

pub fn launcher(exe: &str) -> Result<AutoLaunch, String> {
    let mode = if has_sm_app_service() {
        MacOSLaunchMode::SMAppService
    } else {
        MacOSLaunchMode::LaunchAgent
    };
    build(exe, mode)
}

/// Whether zrop is registered but turned off by the user (in System
/// Settings › General › Login Items, under Allow in the Background). It
/// then still shows under Open at Login, but does not open, and only the
/// user can turn it back on there: registering again does not.
pub fn needs_approval() -> bool {
    has_sm_app_service()
        && AppService::new(ServiceType::MainApp).status() == ServiceStatus::RequiresApproval
}

/// Open System Settings at General › Login Items.
pub fn open_login_items() {
    if has_sm_app_service() {
        AppService::open_system_settings_login_items();
    }
}

/// zrop 1.0.1 used a LaunchAgent (~/Library/LaunchAgents/com.koticatlab.zrop.plist)
/// on every macOS, which System Settings does not list under Open at Login.
/// Where SMAppService exists, register zrop there instead and remove the
/// LaunchAgent; if registering fails, the LaunchAgent stays so zrop still
/// opens at login.
pub fn migrate(exe: &str) {
    if !has_sm_app_service() {
        return;
    }
    let Ok(agent) = build(exe, MacOSLaunchMode::LaunchAgent) else {
        return;
    };
    if !matches!(agent.is_enabled(), Ok(true)) {
        return;
    }
    let moved = build(exe, MacOSLaunchMode::SMAppService)
        .and_then(|login_item| login_item.enable().map_err(|e| e.to_string()));
    match moved {
        Ok(()) => {
            if let Err(err) = agent.disable() {
                eprintln!("zrop: cannot remove the old launch agent: {err}");
            }
        }
        Err(err) => eprintln!("zrop: cannot register as a login item: {err}"),
    }
}
