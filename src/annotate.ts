// Annotations drawn on a selection before it is saved or copied.
//
// Shapes are kept in the overlay's CSS pixels. They are drawn twice: on
// screen while editing, and once more onto a layer at the capture's
// physical resolution, which Rust composites onto the cropped image.

export interface Point {
  x: number;
  y: number;
}

export type Tool = "line";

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

/** With Shift held, snap a line to the nearest 45°. */
export function constrain(_tool: Tool, from: Point, to: Point): Point {
  const dx = to.x - from.x;
  const dy = to.y - from.y;
  const step = Math.PI / 4;
  const angle = Math.round(Math.atan2(dy, dx) / step) * step;
  const length = Math.hypot(dx, dy);
  return { x: from.x + Math.cos(angle) * length, y: from.y + Math.sin(angle) * length };
}

/** Too small to be deliberate: a click rather than a drag. */
export function isTiny(shape: Shape): boolean {
  return Math.hypot(shape.to.x - shape.from.x, shape.to.y - shape.from.y) < 3;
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
  }
  ctx.restore();
}
