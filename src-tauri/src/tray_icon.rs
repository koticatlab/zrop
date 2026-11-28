//! The menu bar icon: a "Z" whose top-left and bottom-right turns are
//! crop corners. It reads as zrop's initial and as a screenshot tool,
//! without looking like the generic viewfinder or camera symbols other
//! screenshot apps use.
//!
//! Drawn in code (no asset file) as a single anti-aliased stroke, at 2x for
//! the 18 pt menu bar slot, and used as a template image so macOS tints it
//! for light and dark menu bars.

/// Side of the square icon in pixels (18 pt at 2x).
pub const SIZE: u32 = 36;
/// Stroke width in pixels.
const STROKE: f32 = 3.4;

/// The glyph as one continuous stroke: the top-left crop corner, across
/// the top, the diagonal, across the bottom, and up into the bottom-right
/// crop corner.
const PATH: [(f32, f32); 6] = [
    (8.0, 15.5),  // top-left corner, short leg down
    (8.0, 9.0),   // top-left corner
    (28.0, 9.0),  // top-right
    (8.0, 27.0),  // bottom-left
    (28.0, 27.0), // bottom-right corner
    (28.0, 20.5), // bottom-right corner, short leg up
];

/// RGBA pixels of the icon: black, with coverage in the alpha channel.
pub fn pixels() -> Vec<u8> {
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            // Sample at the pixel centre.
            let p = (x as f32 + 0.5, y as f32 + 0.5);
            let distance = PATH
                .windows(2)
                .map(|seg| distance_to_segment(p, seg[0], seg[1]))
                .fold(f32::INFINITY, f32::min);
            // One pixel of soft edge for anti-aliasing.
            let coverage = (STROKE / 2.0 + 0.5 - distance).clamp(0.0, 1.0);
            rgba[((y * SIZE + x) * 4 + 3) as usize] = (coverage * 255.0).round() as u8;
        }
    }
    rgba
}

fn distance_to_segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length_sq = dx * dx + dy * dy;
    let t = if length_sq == 0.0 {
        0.0
    } else {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length_sq).clamp(0.0, 1.0)
    };
    ((p.0 - (a.0 + t * dx)).powi(2) + (p.1 - (a.1 + t * dy)).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(rgba: &[u8], x: u32, y: u32) -> u8 {
        rgba[((y * SIZE + x) * 4 + 3) as usize]
    }

    #[test]
    fn draws_the_glyph_with_soft_edges() {
        let rgba = pixels();
        assert_eq!(rgba.len(), (SIZE * SIZE * 4) as usize);
        // Solid on the stroke, clear in the empty corners, partial at edges.
        assert_eq!(alpha(&rgba, 18, 8), 255); // top bar
        assert_eq!(alpha(&rgba, 18, 26), 255); // bottom bar
        assert_eq!(alpha(&rgba, 7, 12), 255); // top-left crop leg
        assert_eq!(alpha(&rgba, 1, 34), 0);
        assert_eq!(alpha(&rgba, 34, 1), 0);
        assert!(
            rgba.chunks(4).any(|p| p[3] > 0 && p[3] < 255),
            "anti-aliased"
        );
        // RGB stays black: macOS tints template images through alpha only.
        assert!(rgba.chunks(4).all(|p| p[0] == 0 && p[1] == 0 && p[2] == 0));
    }

    /// Writes the icon to `$ZROP_ICON_PREVIEW` for a look at it.
    #[test]
    fn preview() {
        let Ok(path) = std::env::var("ZROP_ICON_PREVIEW") else {
            return;
        };
        image::RgbaImage::from_raw(SIZE, SIZE, pixels())
            .unwrap()
            .save(path)
            .unwrap();
    }
}
