//! The menu bar icon: a rangefinder camera with its lens off-centre.
//!
//! `icons/tray-template.png` is the approved 36 x 36 px template (18 pt at
//! 2x), embedded as is; the full-size artwork it came from is in
//! `icons/source/tray-camera-master.png`. It is a template image (black,
//! shape in the alpha channel), so macOS tints it for light and dark menu
//! bars.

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

    #[test]
    fn is_a_36px_template_image() {
        let rgba = pixels();
        assert_eq!(rgba.len(), (SIZE * SIZE * 4) as usize);
        // Template image: macOS tints through alpha, so the colour stays black.
        assert!(
            rgba.chunks(4)
                .all(|p| p[3] == 0 || (p[0], p[1], p[2]) == (0, 0, 0))
        );
        // A real alpha mask: an export with alpha all zero (as one earlier
        // draft had) would show nothing in the menu bar.
        assert!(
            rgba.chunks(4).filter(|p| p[3] == 255).count() > 100,
            "solid body"
        );
    }

    /// Transparent regions enclosed by the body, i.e. not reachable from the
    /// edge of the image: the viewfinder window and the lens ring.
    fn enclosed_holes(rgba: &[u8]) -> usize {
        let n = SIZE as usize;
        let clear = |i: usize| rgba[i * 4 + 3] < 128;
        let mut seen = vec![false; n * n];
        let mut holes = 0;
        for start in 0..n * n {
            if seen[start] || !clear(start) {
                continue;
            }
            // Flood the transparent region from here; note if it reaches
            // the edge (then it is background, not a hole).
            let mut stack = vec![start];
            seen[start] = true;
            let mut touches_edge = false;
            while let Some(i) = stack.pop() {
                let (x, y) = (i % n, i / n);
                touches_edge |= x == 0 || y == 0 || x == n - 1 || y == n - 1;
                let mut neighbours = Vec::with_capacity(4);
                if x > 0 {
                    neighbours.push(i - 1);
                }
                if x + 1 < n {
                    neighbours.push(i + 1);
                }
                if y > 0 {
                    neighbours.push(i - n);
                }
                if y + 1 < n {
                    neighbours.push(i + n);
                }
                for j in neighbours {
                    if !seen[j] && clear(j) {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
            if !touches_edge {
                holes += 1;
            }
        }
        holes
    }

    #[test]
    fn viewfinder_and_lens_ring_are_see_through() {
        assert!(
            enclosed_holes(&pixels()) >= 2,
            "the viewfinder window and the lens ring must be transparent holes in the body"
        );
    }
}
