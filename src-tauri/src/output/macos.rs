use image::RgbaImage;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{
    NSPasteboard, NSPasteboardItem, NSPasteboardTypePNG, NSPasteboardTypeTIFF, NSPasteboardWriting,
};
use objc2_foundation::{NSArray, NSData};

use super::encode;

/// Put the image on the general pasteboard as both PNG and TIFF.
///
/// arboard only writes an NSImage, which most Cocoa apps read as TIFF but
/// browsers and many chat apps do not: they look for PNG. Offering both
/// lets the image paste everywhere.
pub fn copy(image: &RgbaImage) -> Result<(), String> {
    write(&NSPasteboard::generalPasteboard(), image)
}

fn write(pasteboard: &NSPasteboard, image: &RgbaImage) -> Result<(), String> {
    let png = encode(image, image::ImageFormat::Png)?;
    let tiff = encode(image, image::ImageFormat::Tiff)?;

    let item = NSPasteboardItem::new();
    // SAFETY: reading AppKit type-name constants.
    let (png_type, tiff_type) = unsafe { (NSPasteboardTypePNG, NSPasteboardTypeTIFF) };
    if !item.setData_forType(&NSData::with_bytes(&png), png_type)
        || !item.setData_forType(&NSData::with_bytes(&tiff), tiff_type)
    {
        return Err("clipboard: cannot attach image data".into());
    }

    pasteboard.clearContents();
    let objects =
        NSArray::from_retained_slice(&[ProtocolObject::<dyn NSPasteboardWriting>::from_retained(
            item,
        )]);
    if pasteboard.writeObjects(&objects) {
        Ok(())
    } else {
        Err("clipboard: the pasteboard refused the image".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2_foundation::NSString;

    /// Writes to a private, uniquely named pasteboard, so the user's
    /// clipboard is left alone.
    #[test]
    fn offers_png_and_tiff() {
        let name = NSString::from_str(&format!("zrop-test-{}", std::process::id()));
        let pasteboard = NSPasteboard::pasteboardWithName(&name);
        let image = RgbaImage::from_pixel(3, 2, image::Rgba([255, 0, 0, 255]));

        write(&pasteboard, &image).expect("write");

        let png_type = unsafe { NSPasteboardTypePNG };
        let tiff_type = unsafe { NSPasteboardTypeTIFF };
        let png = pasteboard.dataForType(png_type).expect("png on pasteboard");
        assert!(
            pasteboard.dataForType(tiff_type).is_some(),
            "tiff on pasteboard"
        );

        let decoded = image::load_from_memory(&png.to_vec()).expect("valid png");
        assert_eq!((decoded.width(), decoded.height()), (3, 2));
    }
}
