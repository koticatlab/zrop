//! Small preferences kept between runs, as JSON in the app's config folder
//! (~/Library/Application Support/com.koticatlab.zrop/ on macOS).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

const FILE_NAME: &str = "settings.json";

#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// The folder the user last saved a screenshot to.
    pub last_save_dir: Option<PathBuf>,
    /// The folder chosen in Preferences for the save panel to open in.
    /// `None` uses the last folder (Downloads the first time).
    pub save_dir: Option<PathBuf>,
    /// Interface language ("zh-Hans", "zh-Hant", "en", "fi", "es"); `None`
    /// follows the system.
    pub language: Option<String>,
    /// Global shortcuts. `None` until the user changes one, so the built-in
    /// defaults apply.
    pub shortcuts: Option<ShortcutSettings>,
}

/// Global shortcuts as accelerator strings (e.g. "super+Digit1"); an empty
/// string means no shortcut for that action.
#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct ShortcutSettings {
    pub region: String,
    pub screen: String,
}

fn file(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join(FILE_NAME))
}

/// Read the settings; a missing or unreadable file gives the defaults.
pub fn load(app: &AppHandle) -> Settings {
    file(app).map(|path| read(&path)).unwrap_or_default()
}

pub fn store(app: &AppHandle, settings: &Settings) -> Result<(), String> {
    let path = file(app).ok_or("cannot locate the config folder")?;
    write(&path, settings)
}

fn read(path: &Path) -> Settings {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn write(path: &Path, settings: &Settings) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    let json = serde_json::to_vec_pretty(settings).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_tolerates_missing_or_bad_files() {
        let dir = std::env::temp_dir().join(format!("zrop-settings-{}", std::process::id()));
        let path = dir.join(FILE_NAME);
        assert_eq!(read(&path), Settings::default());

        let settings = Settings {
            last_save_dir: Some(PathBuf::from("/tmp/shots")),
            save_dir: Some(PathBuf::from("/tmp/fixed")),
            language: Some("fi".into()),
            shortcuts: Some(ShortcutSettings {
                region: "super+Digit1".into(),
                screen: String::new(),
            }),
        };
        write(&path, &settings).unwrap();
        assert_eq!(read(&path), settings);

        // Files written before a field existed still load, with that
        // field at its default.
        std::fs::write(&path, br#"{"lastSaveDir":"/tmp/old"}"#).unwrap();
        assert_eq!(
            read(&path),
            Settings {
                last_save_dir: Some(PathBuf::from("/tmp/old")),
                ..Settings::default()
            }
        );

        std::fs::write(&path, b"not json").unwrap();
        assert_eq!(read(&path), Settings::default());
        let _ = std::fs::remove_dir_all(dir);
    }
}
