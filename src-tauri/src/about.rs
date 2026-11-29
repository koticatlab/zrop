//! The About window: name, version, copyright and license.

use serde::Serialize;
use tauri::AppHandle;

use crate::i18n::{self, Text};
use crate::panel::Panel;

const PANEL: Panel = Panel {
    label: "about",
    page: "about.html",
    width: 360.0,
    height: 420.0,
};

pub const COPYRIGHT: &str = "© 2026 Zhou Yang";

/// Open About on the screen the user clicked from, or bring it there.
pub fn open(app: &AppHandle) {
    let lang = i18n::current(app);
    if let Err(err) = PANEL.open(app, i18n::text(lang, Text::AboutTitle), |_| {}) {
        let message = i18n::format(lang, Text::CannotOpenAbout, &[&err.to_string()]);
        crate::report(app, Err(message));
    }
}

/// Re-title the window after the language changes.
pub fn retitle(app: &AppHandle) {
    use tauri::Manager;
    if let Some(window) = app.get_webview_window(PANEL.label) {
        let _ = window.set_title(i18n::text(i18n::current(app), Text::AboutTitle));
    }
}

/// The version people see: the semver without a zero patch (1.0.0 is
/// "1.0", 1.0.1 stays "1.0.1"), the same rule the release script and
/// Info.plist follow.
pub fn version_label(major: u64, minor: u64, patch: u64) -> String {
    if patch == 0 {
        format!("{major}.{minor}")
    } else {
        format!("{major}.{minor}.{patch}")
    }
}

#[derive(Debug, Serialize)]
pub struct About {
    version: String,
    copyright: &'static str,
}

/// This build's version as people see it, e.g. "1.0".
pub fn version(app: &AppHandle) -> String {
    let v = &app.package_info().version;
    version_label(v.major, v.minor, v.patch)
}

#[tauri::command]
pub fn app_about(app: AppHandle) -> About {
    About {
        version: version(&app),
        copyright: COPYRIGHT,
    }
}

/// Open About from a page (the button in Preferences).
#[tauri::command]
pub fn app_open_about(app: AppHandle) {
    open(&app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_patch_is_left_out() {
        assert_eq!(version_label(1, 0, 0), "1.0");
        assert_eq!(version_label(1, 0, 1), "1.0.1");
        assert_eq!(version_label(2, 3, 0), "2.3");
    }
}
