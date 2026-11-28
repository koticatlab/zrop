//! Where a finished screenshot goes: a PNG file, the clipboard, or both.

#[cfg(target_os = "macos")]
mod macos;

use std::io::Cursor;
use std::path::PathBuf;

use image::RgbaImage;

/// Save as a PNG under ~/Pictures/zrop/ and copy to the clipboard.
/// Returns a short message for the user.
pub fn save_and_copy(image: &RgbaImage) -> Result<String, String> {
    let path = save(image)?;
    copy(image)?;
    Ok(format!("已保存 {} 并复制到剪贴板", file_name(&path)))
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

    std::fs::write(&path, encode(image, image::ImageFormat::Png)?)
        .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    Ok(path)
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

pub fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn encode(image: &RgbaImage, format: image::ImageFormat) -> Result<Vec<u8>, String> {
    let mut bytes = Cursor::new(Vec::new());
    image
        .write_to(&mut bytes, format)
        .map_err(|e| format!("cannot encode {format:?}: {e}"))?;
    Ok(bytes.into_inner())
}
