//! Where a finished screenshot goes: a PNG file or the clipboard.

#[cfg(target_os = "macos")]
mod macos;
pub mod save_dialog;

use std::io::{Cursor, Write};
use std::path::Path;

use image::RgbaImage;

/// Show `~` for the home folder, like Finder and the shell do.
pub fn display_path(path: &std::path::Path) -> String {
    match dirs::home_dir().and_then(|home| path.strip_prefix(home).ok().map(|p| p.to_owned())) {
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

/// Encode `image` as PNG and write it to `path`.
///
/// The file is replaced atomically: the PNG goes to a temporary file in the
/// same folder, which is then renamed over `path`. If anything fails on the
/// way, an existing file at `path` is left exactly as it was and the
/// temporary file is removed.
pub fn write_png(path: &Path, image: &RgbaImage) -> std::io::Result<()> {
    let bytes = encode(image, image::ImageFormat::Png).map_err(std::io::Error::other)?;
    write_atomically(path, |file| file.write_all(&bytes))
}

/// Write `path` through a temporary sibling file and a rename, so readers
/// (and an existing file) never see a half-written result.
fn write_atomically(
    path: &Path,
    write: impl FnOnce(&mut std::fs::File) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let dir = path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let name = path
        .file_name()
        .ok_or_else(|| std::io::Error::other("no file name"))?
        .to_string_lossy();
    let temp = dir.join(format!(".{name}.zrop-{}.tmp", std::process::id()));

    let result = (|| {
        let mut file = std::fs::File::create(&temp)?;
        write(&mut file)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

/// Copy to the system clipboard so it can be pasted into other apps.
pub fn copy(image: &RgbaImage) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        macos::copy(image)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let data = arboard::ImageData {
            width: image.width() as usize,
            height: image.height() as usize,
            bytes: std::borrow::Cow::Borrowed(image.as_raw()),
        };
        arboard::Clipboard::new()
            .and_then(|mut c| c.set_image(data))
            .map_err(|e| format!("clipboard: {e}"))
    }
}

fn encode(image: &RgbaImage, format: image::ImageFormat) -> Result<Vec<u8>, String> {
    let mut bytes = Cursor::new(Vec::new());
    image
        .write_to(&mut bytes, format)
        .map_err(|e| format!("cannot encode {format:?}: {e}"))?;
    Ok(bytes.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("zrop-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn leftovers(dir: &Path) -> Vec<String> {
        std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".tmp"))
            .collect()
    }

    #[test]
    fn failed_write_keeps_the_old_file_byte_for_byte() {
        let dir = scratch_dir("atomic-fail");
        let path = dir.join("shot.png");
        let original = b"the previous screenshot".to_vec();
        std::fs::write(&path, &original).unwrap();

        let err = write_atomically(&path, |file| {
            file.write_all(b"half a new fi")?; // part of the new file, then...
            Err(std::io::Error::other("disk full"))
        })
        .unwrap_err();

        assert_eq!(err.to_string(), "disk full");
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert!(leftovers(&dir).is_empty(), "temporary file cleaned up");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn successful_write_replaces_with_a_valid_png() {
        let dir = scratch_dir("atomic-ok");
        let path = dir.join("shot.png");
        std::fs::write(&path, b"old").unwrap();
        let image = RgbaImage::from_pixel(4, 3, image::Rgba([10, 20, 30, 255]));

        write_png(&path, &image).unwrap();

        let decoded = image::open(&path).unwrap().to_rgba8();
        assert_eq!(decoded, image);
        assert!(leftovers(&dir).is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
