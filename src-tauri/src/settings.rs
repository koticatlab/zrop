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

/// Change the settings with `change`, and save them. Every change goes
/// through here, one at a time: it reads the file afresh, so a field set
/// elsewhere since (a language picked while the save panel was open, say)
/// is kept rather than overwritten by an older copy, and `change` only
/// touches its own fields.
pub fn update(app: &AppHandle, change: impl FnOnce(&mut Settings)) -> Result<(), String> {
    let path = file(app).ok_or("cannot locate the config folder")?;
    update_at(&path, change)
}

/// Serialises read-change-write between threads of this process.
static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn update_at(path: &Path, change: impl FnOnce(&mut Settings)) -> Result<(), String> {
    let _writing = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    // And between processes (two copies of zrop, or an older one still
    // running): an exclusive lock on a file beside the settings, held until
    // the new settings are in place. The system drops it if zrop dies.
    let _locked = lock_file(path)?;
    let mut settings = read(path);
    change(&mut settings);
    write(path, &settings)
}

/// Open and exclusively lock `<settings>.lock`, waiting for any other
/// holder. The lock lasts as long as the returned file is open.
fn lock_file(path: &Path) -> Result<std::fs::File, String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    let lock_path = path.with_extension("json.lock");
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&lock_path)
        .map_err(|e| format!("cannot open {}: {e}", lock_path.display()))?;
    file.lock()
        .map_err(|e| format!("cannot lock {}: {e}", lock_path.display()))?;
    Ok(file)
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
    // Write a temporary file and rename it over the old one, so the file is
    // always either the old settings or the new, never half written.
    let temp = path.with_extension(format!("json.{}.tmp", std::process::id()));
    std::fs::write(&temp, json)
        .and_then(|()| std::fs::rename(&temp, path))
        .map_err(|e| {
            let _ = std::fs::remove_file(&temp);
            format!("cannot write {}: {e}", path.display())
        })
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

    #[test]
    fn an_update_keeps_fields_changed_since_another_began() {
        let dir = std::env::temp_dir().join(format!("zrop-update-{}", std::process::id()));
        let path = dir.join(FILE_NAME);
        // The save panel opens, reading the folders...
        update_at(&path, |s| s.save_dir = Some(PathBuf::from("/tmp/fixed"))).unwrap();
        let before_panel = read(&path);
        // ...the language is changed in Preferences meanwhile...
        update_at(&path, |s| s.language = Some("fi".into())).unwrap();
        // ...and the panel then records its folder.
        update_at(&path, |s| {
            s.last_save_dir = Some(PathBuf::from("/tmp/shots"))
        })
        .unwrap();
        let after = read(&path);
        assert_eq!(after.language.as_deref(), Some("fi"));
        assert_eq!(after.save_dir, before_panel.save_dir);
        assert_eq!(after.last_save_dir, Some(PathBuf::from("/tmp/shots")));

        // Writers on several threads: every change lands, the file stays
        // whole JSON, and no temporary file is left.
        let threads: Vec<_> = (0..8)
            .map(|i| {
                let path = path.clone();
                std::thread::spawn(move || {
                    update_at(&path, |s| {
                        let mut seen = s.language.clone().unwrap_or_default();
                        seen.push_str(&i.to_string());
                        s.language = Some(seen);
                    })
                    .unwrap();
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        let language = read(&path).language.unwrap();
        for i in 0..8 {
            assert!(language.contains(&i.to_string()), "{language}");
        }
        let left: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|name| name.ends_with(".tmp"))
            .collect();
        assert!(left.is_empty(), "temporary files left: {left:?}");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Run by `updates_from_two_processes_both_land` in a child process:
    /// change one field of the settings at `ZROP_SETTINGS_CHILD`, pausing
    /// between reading and writing so the two children overlap.
    #[test]
    #[ignore = "run as a child process by updates_from_two_processes_both_land"]
    fn settings_child_writer() {
        let Some(path) = std::env::var_os("ZROP_SETTINGS_CHILD") else {
            return;
        };
        let field = std::env::var("ZROP_SETTINGS_FIELD").unwrap();
        update_at(Path::new(&path), |s| {
            std::thread::sleep(std::time::Duration::from_millis(400));
            match field.as_str() {
                "language" => s.language = Some("fi".into()),
                _ => s.save_dir = Some(PathBuf::from("/tmp/example")),
            }
        })
        .unwrap();
    }

    #[test]
    fn updates_from_two_processes_both_land() {
        let dir = std::env::temp_dir().join(format!("zrop-two-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join(FILE_NAME);
        let exe = std::env::current_exe().unwrap();
        let children: Vec<_> = ["language", "save_dir"]
            .into_iter()
            .map(|field| {
                std::process::Command::new(&exe)
                    .args([
                        "--exact",
                        "settings::tests::settings_child_writer",
                        "--ignored",
                        "--test-threads=1",
                    ])
                    .env("ZROP_SETTINGS_CHILD", &path)
                    .env("ZROP_SETTINGS_FIELD", field)
                    .stdout(std::process::Stdio::null())
                    .spawn()
                    .unwrap()
            })
            .collect();
        for mut child in children {
            assert!(child.wait().unwrap().success());
        }
        let settings = read(&path);
        assert_eq!(settings.language.as_deref(), Some("fi"));
        assert_eq!(settings.save_dir, Some(PathBuf::from("/tmp/example")));
        let _ = std::fs::remove_dir_all(dir);
    }
}
