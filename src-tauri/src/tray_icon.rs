//! The menu bar icon: the kingfisher silhouette with a separate square
//! "pixel" off its beak.
//!
//! The 36 x 36 px image (18 pt at 2x) is generated from the artwork in
//! `icons/source/` by `scripts/make-tray-icon.py` and embedded here. It is a
//! template image (black, shape in the alpha channel), so macOS tints it for
//! light and dark menu bars.

/// Side of the square icon in pixels (18 pt at 2x).
pub const SIZE: u32 = 36;

const PNG: &[u8] = include_bytes!("../icons/tray-template.png");

/// RGBA pixels of the icon.
pub fn pixels() -> Vec<u8> {
    let image = image::load_from_memory_with_format(PNG, image::ImageFormat::Png)
        .expect("the embedded tray icon is a valid PNG")
        .to_rgba8();
    debug_assert_eq!(image.dimensions(), (SIZE, SIZE));
    image.into_raw()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(rgba: &[u8], x: u32, y: u32) -> u8 {
        rgba[((y * SIZE + x) * 4 + 3) as usize]
    }

    #[test]
    fn is_a_36px_template_image() {
        let rgba = pixels();
        assert_eq!(rgba.len(), (SIZE * SIZE * 4) as usize);
        // Template image: macOS tints through alpha, so the colour stays black.
        assert!(
            rgba.chunks(4)
                .all(|p| p[3] == 0 || (p[0], p[1], p[2]) == (0, 0, 0))
        );
        // A clear border, and the bird's edges are anti-aliased.
        assert!((0..SIZE).all(|i| alpha(&rgba, i, 0) == 0 && alpha(&rgba, 0, i) == 0));
        assert!(rgba.chunks(4).any(|p| p[3] > 0 && p[3] < 255));
    }

    #[test]
    fn the_pixel_stands_apart_from_the_beak() {
        let rgba = pixels();
        // The square: its rows are where the right-most solid column is
        // solid; its columns run left while all of those rows stay solid.
        let right = (0..SIZE)
            .rev()
            .find(|&x| (0..SIZE).any(|y| alpha(&rgba, x, y) == 255))
            .expect("square");
        let rows: Vec<u32> = (0..SIZE)
            .filter(|&y| alpha(&rgba, right, y) == 255)
            .collect();
        let left = (0..=right)
            .rev()
            .take_while(|&x| rows.iter().all(|&y| alpha(&rgba, x, y) == 255))
            .last()
            .unwrap();
        assert!(
            right - left + 1 >= 3 && rows.len() >= 3,
            "square at least 3 px"
        );
        // A fully transparent column between it and the bird, over its rows.
        assert!(
            rows.iter().all(|&y| alpha(&rgba, left - 1, y) == 0),
            "gap before the square"
        );
        // And the bird is there, left of the gap.
        assert!(
            rows.iter()
                .any(|&y| (0..left - 1).any(|x| alpha(&rgba, x, y) > 128))
        );
    }
}
