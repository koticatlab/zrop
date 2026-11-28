//! Where a finished screenshot goes: a PNG file or the clipboard.

#[cfg(target_os = "macos")]
mod macos;
pub mod save_dialog;

use std::io::Cursor;

use image::RgbaImage;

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
