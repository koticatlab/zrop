//! Where a finished screenshot goes: a PNG file and the clipboard.

use std::path::PathBuf;

use image::RgbaImage;

/// Save `image` as a PNG under ~/Pictures/zrop/ and copy it to the
/// clipboard. Returns the saved file's path.
pub fn deliver(image: &RgbaImage) -> Result<PathBuf, String> {
    let path = save_png(image)?;
    copy_to_clipboard(image)?;
    Ok(path)
}

fn save_png(image: &RgbaImage) -> Result<PathBuf, String> {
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

    image
        .save_with_format(&path, image::ImageFormat::Png)
        .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    Ok(path)
}

fn copy_to_clipboard(image: &RgbaImage) -> Result<(), String> {
    let data = arboard::ImageData {
        width: image.width() as usize,
        height: image.height() as usize,
        bytes: std::borrow::Cow::Borrowed(image.as_raw()),
    };
    arboard::Clipboard::new()
        .and_then(|mut c| c.set_image(data))
        .map_err(|e| format!("clipboard: {e}"))
}
