// Annotations drawn on a selection before it is saved or copied.
//
// Shapes are kept in the overlay's CSS pixels. They are drawn twice: on
// screen while editing, and once more onto a layer at the capture's
// physical resolution, which Rust composites onto the cropped image.

export interface Point {
  x: number;
  y: number;
}

/** Tools drawn by dragging from one point to another. */
export type StrokeTool = "line" | "arrow" | "rect" | "ellipse" | "mask";
export type Tool = StrokeTool | "pen" | "text";

export interface Style {
  color: string;
  /** Stroke width in CSS pixels. */
  width: number;
}

export interface StrokeShape {
  tool: StrokeTool;
  style: Style;
  from: Point;
  to: Point;
}

export interface TextShape {
  tool: "text";
  style: Style;
  /** Top-left corner of the first line. */
  at: Point;
  /** May span several lines. */
  text: string;
}

/** A freehand stroke through the points the pointer passed. */
export interface PenShape {
  tool: "pen";
  style: Style;
  points: Point[];
}

export type Shape = StrokeShape | PenShape | TextShape;

/** Text size follows the stroke width: 20, 28 and 36 px for thin, medium
 *  and thick. */
export function fontSize(width: number): number {
  return 12 + width * 4;
}

export const LINE_HEIGHT = 1.25;
export const FONT_FAMILY = '-apple-system, BlinkMacSystemFont, "PingFang SC", "Segoe UI", system-ui, sans-serif';

/** The CSS/canvas font for text drawn with `style`. */
export function textFont(style: Style): string {
  return `600 ${fontSize(style.width)}px ${FONT_FAMILY}`;
}

export const COLORS = ["#ff3b30", "#ff9500", "#ffcc00", "#34c759", "#007aff", "#000000", "#ffffff"];
/** Thin, medium and thick, in CSS pixels. */
export const WIDTHS = [2, 4, 6];

const STYLE_KEY = "zrop.annotate.style";
const DEFAULT_STYLE: Style = { color: COLORS[0], width: WIDTHS[1] };

/** The colour and width used last time, so they carry over between captures. */
export function loadStyle(): Style {
  try {
    const saved = JSON.parse(localStorage.getItem(STYLE_KEY) ?? "null") as Partial<Style> | null;
    if (saved && typeof saved.color === "string" && typeof saved.width === "number") {
      return { color: saved.color, width: saved.width };
    }
  } catch {
    // Unreadable storage: fall back to the default.
  }
  return { ...DEFAULT_STYLE };
}

export function saveStyle(style: Style): void {
  try {
    localStorage.setItem(STYLE_KEY, JSON.stringify(style));
  } catch {
    // Not fatal: the style just won't be remembered.
  }
}

/** With Shift held: snap a line or arrow to the nearest 45°, and make a
 *  box or blur area a square and an ellipse a circle. */
export function constrain(tool: StrokeTool, from: Point, to: Point): Point {
  const dx = to.x - from.x;
  const dy = to.y - from.y;
  if (tool === "rect" || tool === "ellipse" || tool === "mask") {
    const side = Math.max(Math.abs(dx), Math.abs(dy));
    return { x: from.x + Math.sign(dx || 1) * side, y: from.y + Math.sign(dy || 1) * side };
  }
  const step = Math.PI / 4;
  const angle = Math.round(Math.atan2(dy, dx) / step) * step;
  const length = Math.hypot(dx, dy);
  return { x: from.x + Math.cos(angle) * length, y: from.y + Math.sin(angle) * length };
}

/** Too small to be deliberate: a click rather than a drag. */
export function isTiny(shape: StrokeShape): boolean {
  const dx = Math.abs(shape.to.x - shape.from.x);
  const dy = Math.abs(shape.to.y - shape.from.y);
  if (shape.tool === "rect" || shape.tool === "ellipse" || shape.tool === "mask") return dx < 3 || dy < 3;
  return Math.hypot(dx, dy) < 3;
}

/** The frozen screen a blur area is taken from, and the scale from the
 *  overlay's CSS pixels to its pixels. */
export interface Backdrop {
  image: CanvasImageSource;
  scaleX: number;
  scaleY: number;
}

/** Draw `shapes`, blur areas first so other annotations stay on top of
 *  them. `skip` leaves out a shape (the text being edited). */
export function drawAll(
  ctx: CanvasRenderingContext2D,
  shapes: Shape[],
  backdrop: Backdrop,
  skip: (index: number) => boolean = () => false,
): void {
  shapes.forEach((s, i) => {
    if (s.tool === "mask" && !skip(i)) drawShape(ctx, s, backdrop);
  });
  shapes.forEach((s, i) => {
    if (s.tool !== "mask" && !skip(i)) drawShape(ctx, s, backdrop);
  });
}

export function drawShape(ctx: CanvasRenderingContext2D, shape: Shape, backdrop?: Backdrop): void {
  ctx.save();
  ctx.strokeStyle = shape.style.color;
  ctx.fillStyle = shape.style.color;
  ctx.lineWidth = shape.style.width;
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  switch (shape.tool) {
    case "mask":
      if (backdrop) drawBlur(ctx, shape, backdrop);
      break;
    case "pen":
      drawPen(ctx, shape.points, shape.style.width);
      break;
    case "text": {
      ctx.font = textFont(shape.style);
      ctx.textBaseline = "top";
      const size = fontSize(shape.style.width);
      const step = size * LINE_HEIGHT;
      // A text field centres each line in its line box; match that, so the
      // text lands where it was typed.
      const halfLeading = (step - size) / 2;
      shape.text.split("\n").forEach((line, i) => {
        ctx.fillText(line, shape.at.x, shape.at.y + halfLeading + i * step);
      });
      break;
    }
    case "line":
      ctx.beginPath();
      ctx.moveTo(shape.from.x, shape.from.y);
      ctx.lineTo(shape.to.x, shape.to.y);
      ctx.stroke();
      break;
    case "arrow":
      drawArrow(ctx, shape.from, shape.to, shape.style.width);
      break;
    case "rect": {
      const x = Math.min(shape.from.x, shape.to.x);
      const y = Math.min(shape.from.y, shape.to.y);
      ctx.beginPath();
      ctx.rect(x, y, Math.abs(shape.to.x - shape.from.x), Math.abs(shape.to.y - shape.from.y));
      ctx.stroke();
      break;
    }
    case "ellipse": {
      const rx = Math.abs(shape.to.x - shape.from.x) / 2;
      const ry = Math.abs(shape.to.y - shape.from.y) / 2;
      const cx = Math.min(shape.from.x, shape.to.x) + rx;
      const cy = Math.min(shape.from.y, shape.to.y) + ry;
      ctx.beginPath();
      ctx.ellipse(cx, cy, rx, ry, 0, 0, Math.PI * 2);
      ctx.stroke();
      break;
    }
  }
  ctx.restore();
}

/** A line with a filled head at `to`. The head grows with the stroke width
 *  but stays in proportion on short arrows. */
function drawArrow(ctx: CanvasRenderingContext2D, from: Point, to: Point, width: number): void {
  const length = Math.hypot(to.x - from.x, to.y - from.y);
  if (length === 0) return;
  const head = Math.min(Math.max(10, width * 4), length * 0.6);
  const angle = Math.atan2(to.y - from.y, to.x - from.x);
  const spread = Math.PI / 7;
  // Stop the shaft inside the head so its round cap does not poke out.
  const shaftEnd = {
    x: to.x - Math.cos(angle) * head * 0.6,
    y: to.y - Math.sin(angle) * head * 0.6,
  };

  ctx.beginPath();
  ctx.moveTo(from.x, from.y);
  ctx.lineTo(shaftEnd.x, shaftEnd.y);
  ctx.stroke();

  ctx.beginPath();
  ctx.moveTo(to.x, to.y);
  ctx.lineTo(to.x - head * Math.cos(angle - spread), to.y - head * Math.sin(angle - spread));
  ctx.lineTo(to.x - head * Math.cos(angle + spread), to.y - head * Math.sin(angle + spread));
  ctx.closePath();
  ctx.fill();
}

/** The area a text annotation covers, for clicking on it. */
export function textBounds(
  ctx: CanvasRenderingContext2D,
  shape: TextShape,
): { x: number; y: number; width: number; height: number } {
  ctx.save();
  ctx.font = textFont(shape.style);
  const lines = shape.text.split("\n");
  const width = Math.max(...lines.map((line) => ctx.measureText(line).width));
  ctx.restore();
  const height = lines.length * fontSize(shape.style.width) * LINE_HEIGHT;
  return { x: shape.at.x, y: shape.at.y, width, height };
}

/** How far from a stroke (CSS px, beyond half its width) still counts as
 *  grabbing it. */
const GRAB_TOLERANCE = 5;

/** Whether `p` grabs `shape`: on a line, arrow, box or ellipse outline
 *  (not inside a box, so you can still draw there), or within a text. */
export function hitTest(ctx: CanvasRenderingContext2D, shape: Shape, p: Point): boolean {
  if (shape.tool === "pen") {
    const tolerance = shape.style.width / 2 + GRAB_TOLERANCE;
    const pts = shape.points;
    if (pts.length === 1) return Math.hypot(p.x - pts[0].x, p.y - pts[0].y) <= tolerance;
    return pts.some((a, i) => i > 0 && distanceToSegment(p, pts[i - 1], a) <= tolerance);
  }
  if (shape.tool === "text") {
    const b = textBounds(ctx, shape);
    const pad = 4;
    return p.x >= b.x - pad && p.x <= b.x + b.width + pad && p.y >= b.y - pad && p.y <= b.y + b.height + pad;
  }
  const tolerance = shape.style.width / 2 + GRAB_TOLERANCE;
  const { from, to } = shape;
  switch (shape.tool) {
    case "mask": // filled: grab it anywhere inside
      return (
        p.x >= Math.min(from.x, to.x) &&
        p.x <= Math.max(from.x, to.x) &&
        p.y >= Math.min(from.y, to.y) &&
        p.y <= Math.max(from.y, to.y)
      );
    case "line":
    case "arrow":
      return distanceToSegment(p, from, to) <= tolerance;
    case "rect": {
      const corners = [
        { x: from.x, y: from.y },
        { x: to.x, y: from.y },
        { x: to.x, y: to.y },
        { x: from.x, y: to.y },
      ];
      return corners.some((a, i) => distanceToSegment(p, a, corners[(i + 1) % 4]) <= tolerance);
    }
    case "ellipse": {
      const rx = Math.abs(to.x - from.x) / 2;
      const ry = Math.abs(to.y - from.y) / 2;
      if (rx === 0 || ry === 0) return false;
      const cx = Math.min(from.x, to.x) + rx;
      const cy = Math.min(from.y, to.y) + ry;
      // Distance from the outline, measured along the ray from the centre.
      const r = Math.hypot((p.x - cx) / rx, (p.y - cy) / ry);
      if (r === 0) return false;
      const onOutline = { x: cx + (p.x - cx) / r, y: cy + (p.y - cy) / r };
      return Math.hypot(p.x - onOutline.x, p.y - onOutline.y) <= tolerance;
    }
  }
}

function distanceToSegment(p: Point, a: Point, b: Point): number {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const lengthSq = dx * dx + dy * dy;
  const t = lengthSq === 0 ? 0 : Math.max(0, Math.min(1, ((p.x - a.x) * dx + (p.y - a.y) * dy) / lengthSq));
  return Math.hypot(p.x - (a.x + t * dx), p.y - (a.y + t * dy));
}

/** `shape` moved by (dx, dy). */
export function translate<S extends Shape>(shape: S, dx: number, dy: number): S {
  const move = (q: Point): Point => ({ x: q.x + dx, y: q.y + dy });
  if (shape.tool === "text") return { ...shape, at: move(shape.at) };
  if (shape.tool === "pen") return { ...shape, points: shape.points.map(move) };
  return { ...shape, from: move(shape.from), to: move(shape.to) };
}

/** A control point of a picked shape, by which of `from` and `to` gives
 *  its x and which its y: a line's two ends, or a box's four corners. */
export interface Handle {
  x: "from" | "to";
  y: "from" | "to";
}

/** The control points that resize `shape`; none for freehand and text. */
export function handlesOf(shape: Shape): Handle[] {
  if (shape.tool === "pen" || shape.tool === "text") return [];
  if (shape.tool === "line" || shape.tool === "arrow") {
    return [
      { x: "from", y: "from" },
      { x: "to", y: "to" },
    ];
  }
  return [
    { x: "from", y: "from" },
    { x: "to", y: "from" },
    { x: "from", y: "to" },
    { x: "to", y: "to" },
  ];
}

/** Where control point `h` of `shape` is. */
export function handlePoint(shape: StrokeShape, h: Handle): Point {
  return { x: shape[h.x].x, y: shape[h.y].y };
}

/** The point that stays put while `h` is dragged: the line's other end, or
 *  the box's opposite corner. */
export function oppositePoint(shape: StrokeShape, h: Handle): Point {
  const other = (k: "from" | "to") => (k === "from" ? "to" : "from");
  return handlePoint(shape, { x: other(h.x), y: other(h.y) });
}

/** `shape` with control point `h` moved to `p`. */
export function reshaped<S extends StrokeShape>(shape: S, h: Handle, p: Point): S {
  const from = { ...shape.from };
  const to = { ...shape.to };
  (h.x === "from" ? from : to).x = p.x;
  (h.y === "from" ? from : to).y = p.y;
  return { ...shape, from, to };
}

/** Pointer travel (CSS px) before a freehand stroke records another point. */
export const PEN_MIN_STEP = 1.5;

/** A smooth freehand line: quadratic curves through the midpoints between
 *  the recorded points, so it has no corners. A single point is a dot. */
function drawPen(ctx: CanvasRenderingContext2D, points: Point[], width: number): void {
  if (points.length === 0) return;
  if (points.length === 1) {
    ctx.beginPath();
    ctx.arc(points[0].x, points[0].y, width / 2, 0, Math.PI * 2);
    ctx.fill();
    return;
  }
  ctx.beginPath();
  ctx.moveTo(points[0].x, points[0].y);
  for (let i = 1; i < points.length - 1; i++) {
    const mid = { x: (points[i].x + points[i + 1].x) / 2, y: (points[i].y + points[i + 1].y) / 2 };
    ctx.quadraticCurveTo(points[i].x, points[i].y, mid.x, mid.y);
  }
  const last = points[points.length - 1];
  ctx.lineTo(last.x, last.y);
  ctx.stroke();
}

/** Smallest blur cell (CSS px) for each width setting: light, medium,
 *  heavy. Only matters for small areas; see `blurCell`. */
function minBlurCell(width: number): number {
  return Math.round(width * 2.5 + 1); // 6, 11, 16 for the three widths
}

/** At most this many cells across the shorter side of a blur area, for
 *  each width setting: 3 for light (already too coarse for any glyph or
 *  shape inside to survive), 2 for medium, 1 for heavy. */
function maxCellsAcross(width: number): number {
  return Math.max(1, Math.min(3, Math.round(4 - width / 2))); // 3, 2, 1
}

/** Blur cell size (CSS px) for a w × h area. A fixed size is not enough:
 *  a big glyph spans many fixed cells and stays readable. Tying the cell to
 *  the area means its shorter side is never more than three cells, even at
 *  the lightest setting, which nothing inside survives at any size. The
 *  stronger settings use fewer, larger cells, so all three differ on an
 *  area of any size. */
export function blurCell(width: number, w: number, h: number): number {
  return Math.max(minBlurCell(width), Math.min(w, h) / maxCellsAcross(width));
}

let scratchA: HTMLCanvasElement | null = null;
let scratchB: HTMLCanvasElement | null = null;

/** Blur the frozen screen inside the shape so nothing in it can be read:
 *  average the area down to a few cells, then stretch those back with
 *  smoothing. The detail is discarded, so it cannot be recovered.
 *
 *  The shrinking halves the image step by step. A single large drawImage
 *  shrink samples a few source pixels instead of averaging them, which
 *  keeps far more of the original shape. Works in every WebKit, unlike
 *  the canvas `filter` property. */
function drawBlur(ctx: CanvasRenderingContext2D, shape: StrokeShape, backdrop: Backdrop): void {
  const x = Math.min(shape.from.x, shape.to.x);
  const y = Math.min(shape.from.y, shape.to.y);
  const w = Math.abs(shape.to.x - shape.from.x);
  const h = Math.abs(shape.to.y - shape.from.y);
  if (w < 1 || h < 1) return;
  const cell = blurCell(shape.style.width, w, h);
  const tw = Math.max(1, Math.round(w / cell));
  const th = Math.max(1, Math.round(h / cell));

  const { image, scaleX, scaleY } = backdrop;
  scratchA ??= document.createElement("canvas");
  scratchB ??= document.createElement("canvas");
  let from = scratchA;
  let to = scratchB;
  // Start from the area at full (frame) resolution.
  let cw = Math.max(1, Math.round(w * scaleX));
  let ch = Math.max(1, Math.round(h * scaleY));
  from.width = cw;
  from.height = ch;
  from.getContext("2d")!.drawImage(image, x * scaleX, y * scaleY, w * scaleX, h * scaleY, 0, 0, cw, ch);
  // Halve until one more halving would pass the target, then finish.
  while (cw > tw || ch > th) {
    const nw = Math.max(tw, Math.floor(cw / 2));
    const nh = Math.max(th, Math.floor(ch / 2));
    to.width = nw;
    to.height = nh;
    const c = to.getContext("2d")!;
    c.imageSmoothingEnabled = true;
    c.imageSmoothingQuality = "high";
    c.drawImage(from, 0, 0, cw, ch, 0, 0, nw, nh);
    [from, to] = [to, from];
    cw = nw;
    ch = nh;
  }

  ctx.imageSmoothingEnabled = true;
  ctx.imageSmoothingQuality = "high";
  ctx.drawImage(from, 0, 0, cw, ch, x, y, w, h);
}

/** The box around a shape (CSS px), including its stroke. */
export function shapeBounds(
  ctx: CanvasRenderingContext2D,
  shape: Shape,
): { x: number; y: number; width: number; height: number } {
  if (shape.tool === "text") return textBounds(ctx, shape);
  const points = shape.tool === "pen" ? shape.points : [shape.from, shape.to];
  const pad = shape.tool === "mask" ? 0 : shape.style.width / 2;
  // An arrowhead reaches past the line's own width.
  const extra = shape.tool === "arrow" ? Math.max(10, shape.style.width * 4) / 2 : 0;
  const xs = points.map((p) => p.x);
  const ys = points.map((p) => p.y);
  const x = Math.min(...xs) - pad - extra;
  const y = Math.min(...ys) - pad - extra;
  return {
    x,
    y,
    width: Math.max(...xs) + pad + extra - x,
    height: Math.max(...ys) + pad + extra - y,
  };
}
