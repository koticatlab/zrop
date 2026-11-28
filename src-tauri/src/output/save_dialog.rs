//! "Save as" for region captures: the system save panel, opened in the
//! folder used last time (Downloads the first time).

use std::path::{Path, PathBuf};

use image::RgbaImage;
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

use crate::settings;

#[derive(Debug)]
pub enum SaveError {
    /// macOS refused the write; the user has to grant access in System
    /// Settings › Privacy & Security › Files and Folders.
    PermissionDenied(PathBuf),
    Failed(String),
}

/// Ask where to save, then write the PNG there. `Ok(None)` when the user
/// cancels. Blocks until the panel closes, so call it off the main thread.
pub fn save_as(app: &AppHandle, image: &RgbaImage) -> Result<Option<PathBuf>, SaveError> {
    let mut prefs = settings::load(app);
    let start_dir = starting_dir(prefs.last_save_dir.as_deref());
    let file_name = format!("zrop-{}.png", chrono::Local::now().format("%Y%m%d-%H%M%S"));

    let mut dialog = app
        .dialog()
        .file()
        .set_title("保存截图")
        .set_file_name(file_name)
        .add_filter("PNG 图片", &["png"])
        .set_can_create_directories(true);
    if let Some(dir) = &start_dir {
        dialog = dialog.set_directory(dir);
    }
    let Some(chosen) = dialog.blocking_save_file() else {
        return Ok(None);
    };
    let path = with_png_extension(
        chosen
            .into_path()
            .map_err(|e| SaveError::Failed(e.to_string()))?,
    );

    super::write_png(&path, image).map_err(|e| match e.kind() {
        std::io::ErrorKind::PermissionDenied => SaveError::PermissionDenied(path.clone()),
        _ => SaveError::Failed(format!("无法写入 {}：{e}", path.display())),
    })?;

    if let Some(dir) = path.parent() {
        prefs.last_save_dir = Some(dir.to_path_buf());
        if let Err(err) = settings::store(app, &prefs) {
            eprintln!("zrop: cannot remember the save folder: {err}");
        }
    }
    Ok(Some(path))
}

/// The folder used last time if it still exists, else Downloads.
fn starting_dir(last: Option<&Path>) -> Option<PathBuf> {
    last.filter(|dir| dir.is_dir())
        .map(Path::to_path_buf)
        .or_else(dirs::download_dir)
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
        assert_eq!(starting_dir(Some(&existing)), Some(existing));
    }

    #[test]
    fn falls_back_to_downloads() {
        let gone = Path::new("/definitely/not/here/zrop");
        assert_eq!(starting_dir(Some(gone)), dirs::download_dir());
        assert_eq!(starting_dir(None), dirs::download_dir());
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
