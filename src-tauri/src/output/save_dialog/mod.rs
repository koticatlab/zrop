//! "Save as" for region captures: the system save panel, opened in the
//! folder used last time (Downloads the first time) and centred on the
//! screen the capture came from.

#[cfg(target_os = "macos")]
mod macos;

use std::path::{Path, PathBuf};

use image::RgbaImage;
use tauri::AppHandle;

use crate::settings;

/// A screen's bounds in logical coordinates: `(x, y, width, height)`.
pub type Bounds = (i32, i32, u32, u32);

#[derive(Debug)]
pub enum SaveError {
    /// macOS refused the write; the user has to grant access in System
    /// Settings › Privacy & Security › Files and Folders.
    PermissionDenied(PathBuf),
    Failed(String),
}

/// Ask where to save, then write the PNG there. `Ok(None)` when the user
/// cancels. Blocks until the panel closes, so call it off the main thread.
pub fn save_as(
    app: &AppHandle,
    image: &RgbaImage,
    screen: Bounds,
) -> Result<Option<PathBuf>, SaveError> {
    let prefs = settings::load(app);
    let start_dir = starting_dir(prefs.save_dir.as_deref(), prefs.last_save_dir.as_deref());
    let file_name = format!("zrop-{}.png", chrono::Local::now().format("%Y%m%d-%H%M%S"));

    let Some(chosen) = ask(app, start_dir, file_name, screen) else {
        return Ok(None);
    };
    let path = with_png_extension(chosen);

    super::write_png(&path, image).map_err(|e| match e.kind() {
        std::io::ErrorKind::PermissionDenied => SaveError::PermissionDenied(path.clone()),
        _ => SaveError::Failed(crate::i18n::format(
            crate::i18n::current(app),
            crate::i18n::Text::CannotWrite,
            &[&path.display().to_string(), &e.to_string()],
        )),
    })?;

    if let Some(dir) = path.parent() {
        let dir = dir.to_path_buf();
        // Only this field: the settings may have changed while the panel
        // was open.
        if let Err(err) = settings::update(app, |s| s.last_save_dir = Some(dir)) {
            eprintln!("zrop: cannot remember the save folder: {err}");
        }
    }
    Ok(Some(path))
}

#[cfg(target_os = "macos")]
fn ask(
    app: &AppHandle,
    start_dir: Option<PathBuf>,
    file_name: String,
    screen: Bounds,
) -> Option<PathBuf> {
    macos::ask(app, start_dir, file_name, screen)
}

#[cfg(not(target_os = "macos"))]
fn ask(
    app: &AppHandle,
    start_dir: Option<PathBuf>,
    file_name: String,
    _screen: Bounds,
) -> Option<PathBuf> {
    use tauri_plugin_dialog::DialogExt;
    let mut dialog = app
        .dialog()
        .file()
        .set_title(crate::i18n::text(
            crate::i18n::current(app),
            crate::i18n::Text::SavePanel,
        ))
        .set_file_name(file_name)
        .add_filter(
            crate::i18n::text(crate::i18n::current(app), crate::i18n::Text::PngImage),
            &["png"],
        )
        .set_can_create_directories(true);
    if let Some(dir) = &start_dir {
        dialog = dialog.set_directory(dir);
    }
    dialog.blocking_save_file()?.into_path().ok()
}

/// Where the save panel opens: the folder chosen in Preferences, else the
/// one used last time, else Downloads (skipping any that no longer exist).
fn starting_dir(chosen: Option<&Path>, last: Option<&Path>) -> Option<PathBuf> {
    chosen
        .filter(|dir| dir.is_dir())
        .or(last.filter(|dir| dir.is_dir()))
        .map(Path::to_path_buf)
        .or_else(dirs::download_dir)
}

/// Let the user pick a folder (for Preferences). Blocks until the panel
/// closes, so call it off the main thread.
pub fn choose_folder(app: &AppHandle, start: Option<PathBuf>) -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        macos::choose_folder(app, start)
    }
    #[cfg(not(target_os = "macos"))]
    {
        use tauri_plugin_dialog::DialogExt;
        let lang = crate::i18n::current(app);
        let mut dialog = app
            .dialog()
            .file()
            .set_title(crate::i18n::text(lang, crate::i18n::Text::ChooseSaveFolder))
            .set_can_create_directories(true);
        if let Some(dir) = start {
            dialog = dialog.set_directory(dir);
        }
        dialog.blocking_pick_folder()?.into_path().ok()
    }
}

fn with_png_extension(path: PathBuf) -> PathBuf {
    let is_png = path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("png"));
    if is_png {
        path
    } else {
        path.with_extension("png")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_in_last_folder_while_it_exists() {
        let existing = std::env::temp_dir();
        assert_eq!(starting_dir(None, Some(&existing)), Some(existing));
    }

    #[test]
    fn a_chosen_folder_wins_over_the_last_one() {
        let chosen = std::env::temp_dir();
        let last = std::env::current_dir().unwrap();
        assert_eq!(starting_dir(Some(&chosen), Some(&last)), Some(chosen));
    }

    #[test]
    fn missing_folders_fall_back() {
        let gone = Path::new("/definitely/not/here/zrop");
        let last = std::env::temp_dir();
        // A chosen folder that was deleted: the last folder instead.
        assert_eq!(starting_dir(Some(gone), Some(&last)), Some(last));
        // Neither exists: Downloads.
        assert_eq!(starting_dir(Some(gone), Some(gone)), dirs::download_dir());
        assert_eq!(starting_dir(None, None), dirs::download_dir());
    }

    #[test]
    fn forces_png_extension() {
        assert_eq!(with_png_extension("a/b".into()), PathBuf::from("a/b.png"));
        assert_eq!(
            with_png_extension("a/b.PNG".into()),
            PathBuf::from("a/b.PNG")
        );
        assert_eq!(
            with_png_extension("a/b.jpg".into()),
            PathBuf::from("a/b.png")
        );
    }
}
