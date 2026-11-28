// Annotations drawn on a selection before it is saved or copied.
//
// Shapes are kept in the overlay's CSS pixels. They are drawn twice: on
// screen while editing, and once more onto a layer at the capture's
// physical resolution, which Rust composites onto the cropped image.

export interface Point {
  x: number;
  y: number;
}

export type Tool = "line" | "arrow" | "rect" | "ellipse";

export interface Style {
  color: string;
  /** Stroke width in CSS pixels. */
  width: number;
}

export interface Shape {
  tool: Tool;
  style: Style;
  from: Point;
  to: Point;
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
 *  box a square and an ellipse a circle. */
export function constrain(tool: Tool, from: Point, to: Point): Point {
  const dx = to.x - from.x;
  const dy = to.y - from.y;
  if (tool === "rect" || tool === "ellipse") {
    const side = Math.max(Math.abs(dx), Math.abs(dy));
    return { x: from.x + Math.sign(dx || 1) * side, y: from.y + Math.sign(dy || 1) * side };
  }
  const step = Math.PI / 4;
  const angle = Math.round(Math.atan2(dy, dx) / step) * step;
  const length = Math.hypot(dx, dy);
  return { x: from.x + Math.cos(angle) * length, y: from.y + Math.sin(angle) * length };
}

/** Too small to be deliberate: a click rather than a drag. */
export function isTiny(shape: Shape): boolean {
  const dx = Math.abs(shape.to.x - shape.from.x);
  const dy = Math.abs(shape.to.y - shape.from.y);
  if (shape.tool === "rect" || shape.tool === "ellipse") return dx < 3 || dy < 3;
  return Math.hypot(dx, dy) < 3;
}

export function drawShape(ctx: CanvasRenderingContext2D, shape: Shape): void {
  ctx.save();
  ctx.strokeStyle = shape.style.color;
  ctx.fillStyle = shape.style.color;
  ctx.lineWidth = shape.style.width;
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  switch (shape.tool) {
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
