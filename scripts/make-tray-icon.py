"""Build the menu bar template icon from the kingfisher artwork.

    python3 scripts/make-tray-icon.py [--preview DIR]

Reads  src-tauri/icons/source/tray-kingfisher-pixel.png (transparent PNG,
       the kingfisher silhouette plus a separate square "pixel" off the beak)
Writes src-tauri/icons/tray-template.png (36 x 36: 18 pt at 2x)

The output is a macOS template image: black, with the shape in the alpha
channel, so the menu bar tints it for light and dark appearance.

At 36 px the square would be under 3 px and its gap from the beak under
1 px, so a plain downscale smears them into the beak. The bird is
area-averaged down; the square is placed separately on whole pixels, solid,
with at least one fully transparent pixel between it and the beak tip.

Needs Pillow. With --preview, also writes enlarged light/dark previews.
"""

import argparse
import pathlib

from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parent.parent
SOURCE = ROOT / "src-tauri/icons/source/tray-kingfisher-pixel.png"
OUTPUT = ROOT / "src-tauri/icons/tray-template.png"

SIZE = 36  # 18 pt at 2x
MARGIN = 2  # transparent border, in output pixels
SQUARE = 4  # the pixel's side, in output pixels
GAP = 1  # fully transparent pixels between beak tip and square
VISIBLE = 32  # alpha above this counts as part of the bird


def split(alpha: Image.Image):
    """Separate the square (the right-most blob) from the bird."""
    w, h = alpha.size
    px = alpha.load()
    # Scan columns from the right for the square's extent, stopping at the
    # first fully transparent column after it: that column is the gap.
    col_has = [any(px[x, y] > VISIBLE for y in range(h)) for x in range(w)]
    right = max(x for x in range(w) if col_has[x])
    left = right
    while left > 0 and col_has[left - 1]:
        left -= 1
    rows = [y for y in range(h) if any(px[x, y] > VISIBLE for x in range(left, right + 1))]
    square = (left, min(rows), right + 1, max(rows) + 1)
    bird = alpha.copy()
    bird.paste(0, square)
    return bird, square


def build() -> Image.Image:
    src = Image.open(SOURCE).convert("RGBA")
    alpha = src.getchannel("A")
    bird, square = split(alpha)

    # Fit the whole drawing (bird and square) into SIZE - 2 * MARGIN.
    bbox = alpha.getbbox()
    box_w, box_h = bbox[2] - bbox[0], bbox[3] - bbox[1]
    scale = (SIZE - 2 * MARGIN) / max(box_w, box_h)
    off_x = MARGIN + ((SIZE - 2 * MARGIN) - box_w * scale) / 2
    off_y = MARGIN + ((SIZE - 2 * MARGIN) - box_h * scale) / 2

    def to_out(x, y):
        return off_x + (x - bbox[0]) * scale, off_y + (y - bbox[1]) * scale

    # Bird: area-average down (BOX) at 8x, then again, for smooth edges.
    big = SIZE * 8
    crop = bird.crop(bbox)
    placed = Image.new("L", (big, big), 0)
    cw, ch = round(box_w * scale * 8), round(box_h * scale * 8)
    placed.paste(crop.resize((cw, ch), Image.BOX), (round(off_x * 8), round(off_y * 8)))
    out_alpha = placed.resize((SIZE, SIZE), Image.BOX)

    # Square: centred where the artwork has it, snapped to whole pixels.
    cx, cy = to_out((square[0] + square[2]) / 2, (square[1] + square[3]) / 2)
    sx = round(cx - SQUARE / 2)
    sy = round(cy - SQUARE / 2)
    o = out_alpha.load()

    # Keep a clear gap: every pixel in the GAP columns left of the square
    # (over the square's rows) must be fully transparent. Move the square
    # right, or erase the faint anti-aliasing there, as needed.
    def gap_clear(x0):
        return all(o[x, y] == 0 for x in range(x0 - GAP, x0) for y in range(sy, sy + SQUARE))

    while not gap_clear(sx) and sx + SQUARE < SIZE - MARGIN // 2:
        sx += 1
    for x in range(sx - GAP, sx):
        for y in range(sy, sy + SQUARE):
            o[x, y] = 0
    for x in range(sx, sx + SQUARE):
        for y in range(sy, sy + SQUARE):
            o[x, y] = 255

    icon = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    icon.putalpha(out_alpha)
    return icon


def preview(icon: Image.Image, out_dir: pathlib.Path) -> None:
    """Light and dark menu bar previews: actual size (1x and 2x) and 8x."""
    out_dir.mkdir(parents=True, exist_ok=True)
    for name, bg, fg in [("light", (236, 236, 236), (28, 28, 30)), ("dark", (40, 40, 42), (236, 236, 236))]:
        tile = Image.new("RGB", (SIZE * 8 + 120, SIZE * 8 + 20), bg)
        tinted = Image.new("RGB", (SIZE, SIZE), fg)
        mask = icon.getchannel("A")
        # 8x zoom, nearest-neighbour, so each pixel is visible.
        tile.paste(tinted.resize((SIZE * 8, SIZE * 8), Image.NEAREST), (10, 10), mask.resize((SIZE * 8, SIZE * 8), Image.NEAREST))
        # Actual size at 2x (36 px) and at 1x (18 px).
        tile.paste(tinted, (SIZE * 8 + 30, 10), mask)
        small = mask.resize((SIZE // 2, SIZE // 2), Image.BOX)
        tile.paste(tinted.resize((SIZE // 2, SIZE // 2)), (SIZE * 8 + 30, 60), small)
        tile.save(out_dir / f"tray-{name}.png")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--preview", type=pathlib.Path, help="also write light/dark previews here")
    args = parser.parse_args()
    icon = build()
    icon.save(OUTPUT)
    print(f"wrote {OUTPUT.relative_to(ROOT)}")
    if args.preview:
        preview(icon, args.preview)
        print(f"wrote previews to {args.preview}")


if __name__ == "__main__":
    main()
