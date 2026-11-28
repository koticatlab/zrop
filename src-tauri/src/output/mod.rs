//! Where a finished screenshot goes: a PNG file, the clipboard, or both.

#[cfg(target_os = "macos")]
mod macos;
pub mod save_dialog;

use std::io::Cursor;
use std::path::PathBuf;

use image::RgbaImage;

/// Save as a PNG under ~/Pictures/zrop/ and copy to the clipboard.
/// Returns the saved file's path.
pub fn save_and_copy(image: &RgbaImage) -> Result<PathBuf, String> {
    let path = save(image)?;
    copy(image)?;
    Ok(path)
}

/// Save as a PNG under ~/Pictures/zrop/. Returns the saved file's path.
pub fn save(image: &RgbaImage) -> Result<PathBuf, String> {
    let dir = dirs::picture_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Pictures")))
        .ok_or("cannot locate the Pictures folder")?
        .join("zrop");
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;

    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let mut path = dir.join(format!("zrop-{stamp}.png"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("zrop-{stamp}-{n}.png"));
        n += 1;
    }

    write_png(&path, image).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    Ok(path)
}

/// Encode `image` as PNG and write it to `path`.
pub fn write_png(path: &std::path::Path, image: &RgbaImage) -> std::io::Result<()> {
    let bytes = encode(image, image::ImageFormat::Png).map_err(std::io::Error::other)?;
    std::fs::write(path, bytes)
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
