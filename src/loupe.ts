// A magnifier beside the cursor while choosing what to capture: the frozen
// screen's physical pixels around the pointer, enlarged without smoothing,
// on a pixel grid with the centre pixel marked, and its colour below.

export interface Point {
  x: number;
  y: number;
}

/** Pixels shown across (odd, so one sits in the middle). */
const PIXELS = 11;
/** The magnified view's size in CSS pixels: 12 per screen pixel. */
const SIZE = 132;
/** Distance from the cursor, in CSS pixels. */
const OFFSET = 22;

export class Loupe {
  private readonly box: HTMLDivElement;
  private readonly view: HTMLCanvasElement;
  private readonly info: HTMLDivElement;

  /** `source` is the frozen screen at physical resolution. */
  constructor(private readonly source: HTMLCanvasElement) {
    this.box = document.createElement("div");
    this.box.id = "loupe";
    this.box.hidden = true;
    this.view = document.createElement("canvas");
    this.info = document.createElement("div");
    this.info.className = "loupe-info";
    this.box.append(this.view, this.info);
    document.body.append(this.box);
    const dpr = window.devicePixelRatio || 1;
    this.view.width = Math.round(SIZE * dpr);
    this.view.height = Math.round(SIZE * dpr);
    // The box is exactly as wide as the view, so the text below can never
    // widen it (and push the crosshair off centre).
    this.box.style.width = `${SIZE}px`;
    this.view.style.width = `${SIZE}px`;
    this.view.style.height = `${SIZE}px`;
  }

  hide(): void {
    this.box.hidden = true;
  }

  /** Show the pixels around `p` (CSS pixels on this screen). */
  show(p: Point): void {
    const sx = this.source.width / window.innerWidth;
    const sy = this.source.height / window.innerHeight;
    // The physical pixel under the pointer.
    const px = Math.min(this.source.width - 1, Math.max(0, Math.floor(p.x * sx)));
    const py = Math.min(this.source.height - 1, Math.max(0, Math.floor(p.y * sy)));

    this.draw(px, py);
    this.info.textContent = this.colourAt(px, py);
    this.box.hidden = false;
    this.place(p);
  }

  private draw(px: number, py: number): void {
    const ctx = this.view.getContext("2d")!;
    const w = this.view.width;
    const cell = w / PIXELS;
    const half = (PIXELS - 1) / 2;
    ctx.imageSmoothingEnabled = false;
    ctx.fillStyle = "#1e1e1e"; // shows beyond the screen edge
    ctx.fillRect(0, 0, w, w);
    ctx.drawImage(this.source, px - half, py - half, PIXELS, PIXELS, 0, 0, w, w);

    // The pixel grid: one thin line between screen pixels, mid-grey and
    // half transparent so it shows on light and dark alike.
    const dpr = window.devicePixelRatio || 1;
    ctx.fillStyle = "rgb(128 128 128 / 0.45)";
    for (let i = 1; i < PIXELS; i++) {
      const at = Math.round(i * cell);
      ctx.fillRect(at, 0, dpr, w);
      ctx.fillRect(0, at, w, dpr);
    }

    // A faint crosshair through the centre row and column, and a box
    // around the centre pixel, dark under light so it shows on any colour.
    const centre = half * cell;
    ctx.fillStyle = "rgb(59 130 246 / 0.18)";
    ctx.fillRect(0, centre, w, cell);
    ctx.fillRect(centre, 0, cell, w);
    ctx.lineWidth = Math.max(1, cell / 8);
    ctx.strokeStyle = "rgb(0 0 0 / 0.7)";
    ctx.strokeRect(centre, centre, cell, cell);
    ctx.strokeStyle = "#fff";
    ctx.strokeRect(centre + ctx.lineWidth, centre + ctx.lineWidth, cell - 2 * ctx.lineWidth, cell - 2 * ctx.lineWidth);
  }

  private colourAt(px: number, py: number): string {
    const [r, g, b] = this.source.getContext("2d")!.getImageData(px, py, 1, 1).data;
    return "#" + [r, g, b].map((v) => v.toString(16).padStart(2, "0")).join("").toUpperCase();
  }

  /** Below-right of the cursor, flipping to the other side near an edge. */
  private place(p: Point): void {
    const { width, height } = this.box.getBoundingClientRect();
    let left = p.x + OFFSET;
    let top = p.y + OFFSET;
    if (left + width > window.innerWidth) left = p.x - OFFSET - width;
    if (top + height > window.innerHeight) top = p.y - OFFSET - height;
    this.box.style.left = `${Math.max(0, left)}px`;
    this.box.style.top = `${Math.max(0, top)}px`;
  }
}
