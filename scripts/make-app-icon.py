"""Build the full-bleed app icon from the artwork.

    python3 scripts/make-app-icon.py
    npx tauri icon src-tauri/icons/source/app-icon.png   # then every size

Reads  src-tauri/icons/source/app-icon-art.png (the artwork from ZROP-37:
       a rounded blue square with the camera, on transparency)
Writes src-tauri/icons/source/app-icon.png (1024 x 1024, fully opaque)

Recent macOS masks every app icon to its own rounded square. Artwork that
brings its own rounded corners, at another size and radius, leaves the
system's light backing showing at the corners. So the icon is made
full-bleed: the artwork's square body fills the canvas, its own edge is
left out, the corners are filled with the body's own gradient, and the
system does the rounding.
Needs Pillow.
"""

import pathlib

from PIL import Image, ImageDraw, ImageFilter

ROOT = pathlib.Path(__file__).resolve().parent.parent
ART = ROOT / "src-tauri/icons/source/app-icon-art.png"
OUT = ROOT / "src-tauri/icons/source/app-icon.png"
SIZE = 1024
SOLID = 200  # alpha above this is the icon's body
CORNER = 297  # the artwork's corner radius, in its own pixels
INSET = 44  # how far inside the artwork's edge to keep (output pixels)
FEATHER = 20  # soft transition into the extended gradient (output pixels)


def main() -> None:
    art = Image.open(ART).convert("RGBA")
    alpha = art.getchannel("A")
    left, top, right, bottom = alpha.point(lambda v: 255 if v > SOLID else 0).getbbox()
    # A square around the body, so it fills the canvas.
    side = max(right - left, bottom - top)
    cx, cy = (left + right) / 2, (top + bottom) / 2
    box = tuple(round(v) for v in (cx - side / 2, cy - side / 2, cx + side / 2, cy + side / 2))
    body = art.crop(box).resize((SIZE, SIZE), Image.LANCZOS)

    # The body's gradient, extended into the corners: average the body down
    # to a few pixels (premultiplied, so transparency does not darken it),
    # then stretch it back smoothly.
    small = body.convert("RGBa").resize((6, 6), Image.BOX).convert("RGBA")
    background = small.convert("RGB").resize((SIZE, SIZE), Image.BICUBIC).convert("RGBA")
    # Leave out the artwork's own edge: its rounded corners are rounder than
    # the system's, and its glass highlight runs along them, so both would
    # show as a second outline inside the system's shape. Keep the body
    # inside that edge, with a soft transition into the extended gradient.
    radius = CORNER * SIZE / side
    mask = Image.new("L", (SIZE, SIZE), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        (INSET, INSET, SIZE - 1 - INSET, SIZE - 1 - INSET),
        radius=max(0, radius - INSET),
        fill=255,
    )
    mask = mask.filter(ImageFilter.GaussianBlur(FEATHER))
    body.putalpha(Image.composite(body.getchannel("A"), Image.new("L", (SIZE, SIZE), 0), mask))
    background.alpha_composite(body)
    background.convert("RGB").save(OUT)
    print(f"wrote {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
