// Capture overlay. Rust captures the monitors, opens this page in a hidden
// borderless window over each one, and serves its frozen frame as raw RGBA.
//
// Pick what to capture: point at a screen's menu bar and click for the
// whole screen, at a window and click for that window, or drag an area.
// The selection stays with a toolbar -> 保存 or 复制; pressing again replaces
// it. Esc cancels.
//
// With a selection, the toolbar also offers annotation tools. Starting to
// annotate pins the selection: it no longer moves or gets replaced.
//
// There is one overlay per monitor. Starting a selection on one tells Rust,
// which clears the selection on all the others.
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { initLanguage, t } from "./i18n";
import { Loupe } from "./loupe";
import {
  COLORS,
  FONT_IDS,
  FONTS,
  SIZES,
  WIDTHS,
  constrain,
  drawAll,
  drawShape,
  handlePoint,
  handlesOf,
  hitTest,
  oppositePoint,
  reshaped,
  isTiny,
  PEN_MIN_STEP,
  loadStyle,
  saveStyle,
  LINE_HEIGHT,
  textFont,
  translate,
  type Backdrop,
  type FontId,
  type Handle,
  type PenShape,
  type Point,
  type Shape,
  type StrokeShape,
  type Style,
  type TextShape,
  type Tool,
} from "./annotate";

interface FrameInfo {
  /** Which monitor this overlay covers. */
  index: number;
  width: number;
  height: number;
  /** Whether this is the screen the cursor was on. */
  active: boolean;
  /** The menu bar's height as a fraction of the screen: pointing there
   *  picks the whole screen. */
  topBar: number;
  /** App windows on this screen, frontmost first, as fractions of it:
   *  [left, top, right, bottom]. */
  windows: [number, number, number, number][];
}

interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

type Action = "save" | "copy";

/** Selections smaller than this (CSS px) are treated as a stray click. */
const MIN_SIZE = 3;
/** Gap between the selection and the toolbar, and from the screen edge. */
const GAP = 8;
/** Single-key shortcuts for the annotation tools. */
const TOOL_KEYS: Record<string, Tool> = {
  l: "line",
  a: "arrow",
  r: "rect",
  e: "ellipse",
  t: "text",
  p: "pen",
  m: "mask",
};

// Custom URI schemes are served as http://<scheme>.localhost on Windows.
const FRAME_BASE = navigator.userAgent.includes("Windows")
  ? "http://zrop.localhost/frame"
  : "zrop://localhost/frame";

const shot = document.querySelector<HTMLCanvasElement>("#shot")!;
const marks = document.querySelector<HTMLCanvasElement>("#marks")!;
const selectionEl = document.querySelector<HTMLDivElement>("#selection")!;
const sizeEl = document.querySelector<HTMLSpanElement>("#size")!;
const toolbar = document.querySelector<HTMLDivElement>("#toolbar")!;
const colorsEl = document.querySelector<HTMLDivElement>("#colors")!;
const widthsEl = document.querySelector<HTMLDivElement>("#widths")!;
const fontsEl = document.querySelector<HTMLDivElement>("#fonts")!;
const textSizesEl = document.querySelector<HTMLDivElement>("#text-sizes")!;
const undoButton = toolbar.querySelector<HTMLButtonElement>('[data-command="undo"]')!;
const redoButton = toolbar.querySelector<HTMLButtonElement>('[data-command="redo"]')!;

let frame: FrameInfo | null = null;
/** Where the current drag started; null when not dragging. */
let anchor: Point | null = null;
/** The finished selection waiting for an action; null when there is none. */
let selected: Rect | null = null;
let done = false;

// Annotation state.
let tool: Tool | null = null;
let style = loadStyle();
const shapes: Shape[] = [];
/** The shape being drawn right now. */
let draft: StrokeShape | PenShape | null = null;
/** The annotation clicked last; Backspace deletes it. */
let picked: number | null = null;
/** Earlier versions of `shapes`, newest last, for undo.
 *
 *  Versions are shallow copies of the array: they share the shape objects,
 *  which are frozen once committed (see `settle`) and never changed in
 *  place, since every edit builds a new shape. A version therefore costs
 *  one reference per shape, not a copy of every point, and the history is
 *  capped at MAX_HISTORY versions. */
const history: Shape[][] = [];
const MAX_HISTORY = 100;
/** Versions undone, newest last, for redo. Cleared by any new change. */
const future: Shape[][] = [];
/** An annotation being dragged to a new place. */
let moving: {
  index: number;
  start: Point;
  original: Shape;
  /** `shapes` before the move, recorded for undo once it really moves. */
  before: Shape[];
  moved: boolean;
} | null = null;
/** A control point of the picked annotation being dragged to resize it. */
let reshaping: {
  index: number;
  handle: Handle;
  /** From the pointer to the control point when pressed, kept while
   *  dragging so the point does not jump to the pointer. */
  offset: Point;
  original: StrokeShape;
  /** `shapes` before the change, recorded for undo once it really moves. */
  before: Shape[];
  moved: boolean;
} | null = null;
/** How far from a control point (CSS px) a press still grabs it. */
const HANDLE_REACH = 7;
/** Pointer travel (CSS px) before a press on an annotation becomes a drag. */
const DRAG_THRESHOLD = 3;
/** The text being typed; null when not typing. */
let editing: {
  at: Point;
  field: HTMLTextAreaElement;
  style: Style;
  /** Which existing text annotation is being changed; null for new text. */
  index: number | null;
} | null = null;
/** A selection edge or corner being dragged to resize it. */
let resizing: {
  edge: string;
  start: Point;
  original: Rect;
  moved: boolean;
} | null = null;
/** Whether Rust has pinned the selection to this overlay. */
let locked = false;
/** Whether the current press has moved far enough to be a drag. */
let dragging = false;
/** The window under the pointer when it was pressed (a click picks it). */
let pressedWindow: Rect | null = null;
/** App windows on this screen in CSS pixels, frontmost first. */
let windowRects: Rect[] = [];
/** The menu bar's height on this screen, in CSS pixels. */
let topBarHeight = 0;

/** The magnifier beside the cursor; created once the frame is painted. */
let loupe: Loupe | null = null;

/** Show the magnifier at `p` while choosing what to capture (nothing
 *  selected yet, dragging an area, or resizing the selection); hide it
 *  otherwise. */
function updateLoupe(p: Point | null): void {
  if (!loupe) return;
  if (!p || done || locked || (selected && !resizing)) loupe.hide();
  else loupe.show(p);
}

/** What a click at `p` would pick: the whole screen over its menu bar,
 *  else the frontmost window there, else nothing. */
function windowAt(p: Point): Rect | null {
  if (p.y < topBarHeight) return { x: 0, y: 0, width: window.innerWidth, height: window.innerHeight };
  return windowRects.find((r) => inside(r, p)) ?? null;
}

/** Before anything is selected: outline what a click would pick (a window,
 *  or the whole screen over its menu bar), or nothing. */
function hoverWindow(rect: Rect | null): void {
  if (done || selected || anchor || locked) return;
  draw(rect);
  // Over the menu bar the frame alone says "whole screen"; the size label
  // would sit right on the menu bar, so it is left out there.
  selectionEl.classList.toggle("bare", rect !== null && isWholeScreen(rect));
}

function isWholeScreen(rect: Rect): boolean {
  return rect.width >= window.innerWidth && rect.height >= window.innerHeight;
}

/** How many times the frame has been fetched, so a fetch is never cached. */
let frameVersion = 0;

/** Fetch this screen's frozen frame from Rust and draw it. */
async function loadShot(info: FrameInfo): Promise<void> {
  const response = await fetch(`${FRAME_BASE}/${info.index}?v=${frameVersion++}`);
  if (!response.ok) throw new Error(`frame: HTTP ${response.status}`);
  const pixels = new Uint8ClampedArray(await response.arrayBuffer());
  shot.width = info.width;
  shot.height = info.height;
  shot.getContext("2d")!.putImageData(new ImageData(pixels, info.width, info.height), 0, 0);
}

/** Whether the last window pick (or putting the frame back) failed. Until
 *  a pick succeeds, nothing can be exported: the frame Rust crops and the
 *  shot on this page may show different things. */
let pickFailed = false;
const noticeEl = document.querySelector<HTMLDivElement>("#notice")!;

/** Whether the frame shows a picked window drawn in by Rust. */
let windowShown = false;
/** Picks run one after another, so the frame shown is the last pick's. */
let windowPicks: Promise<void> = Promise.resolve();

/** Tell Rust which window is picked (`rect`, one of `windowRects`), or
 *  that none is. A picked window is drawn whole, without the windows that
 *  covered part of it, so the frame is fetched again whenever that
 *  changes. */
function showWindow(rect: Rect | null): void {
  const index = rect ? windowRects.indexOf(rect) : -1;
  windowPicks = windowPicks.then(async () => {
    try {
      const shown = await invoke<boolean>("region_window", { index: index >= 0 ? index : null });
      const changed = shown || windowShown;
      windowShown = shown;
      if (changed && frame) await loadShot(frame);
      pickFailed = false;
    } catch (err) {
      console.error("zrop overlay:", err);
      pickFailed = true;
      // Rust's frame and this page's shot may no longer agree: fetch the
      // frame again on the next pick, whatever it returns.
      windowShown = true;
      noticeEl.hidden = false;
      // Give the selection up (which also asks Rust to put the frame back),
      // unless annotations are on it; either way it cannot be exported.
      if (selected && shapes.length === 0) clearSelection();
    }
  });
}

async function paintFrame(): Promise<void> {
  frame = await invoke<FrameInfo>("region_frame");
  await loadShot(frame);
  windowRects = frame.windows.map(([l, t, r, b]) => ({
    x: l * window.innerWidth,
    y: t * window.innerHeight,
    width: (r - l) * window.innerWidth,
    height: (b - t) * window.innerHeight,
  }));
  topBarHeight = (Number(frame.topBar) || 0) * window.innerHeight;
  loupe = new Loupe(shot);
  sizeMarks();
  await invoke("region_ready");
}

/** Ask Rust to clear the other screens. False when another screen is
 *  already being annotated, in which case this one must not select. */
function claim(): Promise<boolean> {
  return invoke<boolean>("region_claim");
}

function rectBetween(a: Point, b: Point): Rect {
  const x = Math.max(0, Math.min(a.x, b.x));
  const y = Math.max(0, Math.min(a.y, b.y));
  const right = Math.min(window.innerWidth, Math.max(a.x, b.x));
  const bottom = Math.min(window.innerHeight, Math.max(a.y, b.y));
  return { x, y, width: right - x, height: bottom - y };
}

/** `original` with the edges named in `edge` ("n", "se", …) moved by
 *  (dx, dy), kept on screen. Dragging an edge past the opposite one flips
 *  the selection over. */
function resized(original: Rect, edge: string, dx: number, dy: number): Rect {
  let left = original.x;
  let top = original.y;
  let right = original.x + original.width;
  let bottom = original.y + original.height;
  if (edge.includes("w")) left += dx;
  if (edge.includes("e")) right += dx;
  if (edge.includes("n")) top += dy;
  if (edge.includes("s")) bottom += dy;
  return rectBetween({ x: left, y: top }, { x: right, y: bottom });
}

/** Whether the selection can still be resized: not once annotating. */
function adjustable(): boolean {
  return selected !== null && !done && !locked && shapes.length === 0 && !editing;
}

/** How near the selection's edge (CSS px) a press resizes it. */
const EDGE_REACH = 6;

/** Which edges of the selection `p` is near ("n", "se", …), or null. */
function edgeAt(p: Point): string | null {
  if (!selected || !adjustable()) return null;
  const { x, y, width, height } = selected;
  const right = x + width;
  const bottom = y + height;
  if (p.x < x - EDGE_REACH || p.x > right + EDGE_REACH) return null;
  if (p.y < y - EDGE_REACH || p.y > bottom + EDGE_REACH) return null;
  return nearer(p.y, y, bottom, "n", "s") + nearer(p.x, x, right, "w", "e") || null;
}

/** Of two opposite edges at `low` and `high`, the one `at` is within reach
 *  of, the nearer one when a narrow selection puts it within reach of both
 *  ("" for neither). */
function nearer(at: number, low: number, high: number, lowName: string, highName: string): string {
  const toLow = Math.abs(at - low);
  const toHigh = Math.abs(at - high);
  if (Math.min(toLow, toHigh) > EDGE_REACH) return "";
  return toHigh < toLow ? highName : lowName;
}

/** Show the resize cursor for edge `edge`, or none. */
function showEdge(edge: string | null): void {
  if (edge) document.body.dataset.edge = edge;
  else delete document.body.dataset.edge;
}

function inside(rect: Rect, p: Point): boolean {
  return p.x >= rect.x && p.y >= rect.y && p.x <= rect.x + rect.width && p.y <= rect.y + rect.height;
}

function draw(rect: Rect | null): void {
  selectionEl.classList.remove("bare"); // only hovering the menu bar hides the label
  document.body.classList.toggle("selecting", rect !== null);
  selectionEl.hidden = rect === null;
  renderMarks();
  if (!rect) return;

  Object.assign(selectionEl.style, {
    left: `${rect.x}px`,
    top: `${rect.y}px`,
    width: `${rect.width}px`,
    height: `${rect.height}px`,
  });
  selectionEl.classList.toggle("near-top", rect.y < 28);
  selectionEl.classList.toggle(
    "whole",
    rect.width >= window.innerWidth && rect.height >= window.innerHeight,
  );

  // Show the size the saved image will have, in physical pixels.
  const [width, height] = pixelSize(rect);
  sizeEl.textContent = `${width} × ${height}`;
}

/** The size in physical pixels of the image `rect` exports: each axis
 *  rounded as Rust crops it (`region::to_pixels`), start down and end up,
 *  kept within the frame. */
function pixelSize(rect: Rect): [number, number] {
  const axis = (start: number, length: number, pixels: number, view: number): number => {
    const scale = pixels / view;
    const clamp = (v: number) => Math.min(pixels, Math.max(0, v));
    return Math.max(0, clamp(Math.ceil((start + length) * scale)) - clamp(Math.floor(start * scale)));
  };
  const dpr = window.devicePixelRatio || 1;
  const fw = frame?.width ?? Math.round(window.innerWidth * dpr);
  const fh = frame?.height ?? Math.round(window.innerHeight * dpr);
  return [axis(rect.x, rect.width, fw, window.innerWidth), axis(rect.y, rect.height, fh, window.innerHeight)];
}

/** Put the toolbar under the selection's right edge, or wherever it fits. */
function showToolbar(rect: Rect): void {
  toolbar.hidden = false;
  // Measure it away from the screen edge, where it could be squeezed.
  toolbar.style.left = "0px";
  const { width, height } = toolbar.getBoundingClientRect();
  const maxLeft = window.innerWidth - width - GAP;
  const left = Math.min(Math.max(GAP, rect.x + rect.width - width), maxLeft);

  let top = rect.y + rect.height + GAP; // below
  if (top + height > window.innerHeight - GAP) top = rect.y - height - GAP; // above
  // Inside, near the bottom edge. A whole-screen selection gets it centred.
  const insideBottom = top < GAP;
  if (insideBottom) top = rect.y + rect.height - height - GAP * 4;
  const wholeWidth = rect.width >= window.innerWidth;

  toolbar.style.left = `${insideBottom && wholeWidth ? (window.innerWidth - width) / 2 : left}px`;
  toolbar.style.top = `${Math.max(GAP, top)}px`;
}

/** A selection given up with nothing drawn on it (a text started and
 *  dropped, say) no longer pins the capture to this screen: release the
 *  lock here and in Rust, and forget its undo history. */
function release(): void {
  if (shapes.length > 0 || editing) return;
  history.length = 0;
  future.length = 0;
  picked = null;
  if (!locked) return;
  locked = false;
  void invoke("region_unlock");
}

function clearSelection(): void {
  release();
  showWindow(null);
  showEdge(null);
  anchor = null;
  selected = null;
  toolbar.hidden = true;
  draw(null);
}

// ---------------------------------------------------------------------------
// Annotations

/** The frozen screen, for blur areas, with the CSS-to-frame scale. */
function backdrop(): Backdrop {
  return {
    image: shot,
    scaleX: shot.width / window.innerWidth,
    scaleY: shot.height / window.innerHeight,
  };
}

/** Match the annotation canvas to the window at device resolution. */
function sizeMarks(): void {
  const dpr = window.devicePixelRatio || 1;
  marks.width = Math.round(window.innerWidth * dpr);
  marks.height = Math.round(window.innerHeight * dpr);
  renderMarks();
}

function renderMarks(): void {
  const ctx = marks.getContext("2d")!;
  const dpr = window.devicePixelRatio || 1;
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, marks.width, marks.height);
  if (!selected) return;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.save();
  ctx.beginPath();
  ctx.rect(selected.x, selected.y, selected.width, selected.height);
  ctx.clip();
  // The text being edited is shown by its field instead.
  drawAll(ctx, shapes, backdrop(), (i) => i === editing?.index);
  if (draft) drawShape(ctx, draft, backdrop());
  if (picked !== null && picked !== editing?.index && shapes[picked]) drawPicked(ctx, shapes[picked]);
  ctx.restore();
  undoButton.disabled = history.length === 0;
  redoButton.disabled = future.length === 0;
}

function setTool(next: Tool | null): void {
  commitText();
  closeMenus();
  tool = next;
  for (const button of toolbar.querySelectorAll<HTMLButtonElement>("[data-tool]")) {
    button.setAttribute("aria-pressed", String(button.dataset.tool === tool));
  }
  document.body.classList.toggle("annotating", tool !== null);
  document.body.classList.toggle("text-tool", tool === "text");
  showTextControls();
}

/** Text has a font and a size instead of a width: while the text tool is
 *  on or a text is being typed, the toolbar shows those dropdowns in place
 *  of the width one. */
function showTextControls(): void {
  const text = tool === "text" || editing !== null;
  if (document.body.classList.contains("text-style") === text) return;
  document.body.classList.toggle("text-style", text);
  placeToolbar();
}

/** The toolbar's width changed (other dropdowns, a longer font name):
 *  place it again, so it stays under the selection and on screen. */
function placeToolbar(): void {
  if (selected && !toolbar.hidden) showToolbar(selected);
}

/** Change the colour, width, font or size. While an existing text is being edited the
 *  change applies to that text only; otherwise it is the style for new
 *  annotations, and is remembered. */
function setStyle(next: Partial<Style>): void {
  if (editing?.index != null) {
    editing.style = { ...editing.style, ...next };
    styleField(editing.field, editing.style);
    showStyle(editing.style);
    return;
  }
  style = { ...style, ...next };
  saveStyle(style);
  if (editing) {
    editing.style = { ...style };
    styleField(editing.field, editing.style);
  }
  showStyle(style);
}

/** Show `s` in the colour, width, font and size dropdowns. */
function showStyle(s: Style): void {
  for (const b of colorsEl.querySelectorAll<HTMLButtonElement>("[data-color]")) {
    b.setAttribute("aria-pressed", String(b.dataset.color === s.color));
  }
  for (const b of widthsEl.querySelectorAll<HTMLButtonElement>("[data-width]")) {
    b.setAttribute("aria-pressed", String(Number(b.dataset.width) === s.width));
  }
  for (const b of fontsEl.querySelectorAll<HTMLButtonElement>("[data-font]")) {
    b.setAttribute("aria-pressed", String(b.dataset.font === s.font));
  }
  for (const b of textSizesEl.querySelectorAll<HTMLButtonElement>("[data-size]")) {
    b.setAttribute("aria-pressed", String(Number(b.dataset.size) === s.size));
  }
  const currentFont = toolbar.querySelector<HTMLSpanElement>(".current-font")!;
  currentFont.dataset.i18n = `font.${s.font}`;
  currentFont.textContent = t(`font.${s.font}`);
  currentFont.style.fontFamily = FONTS[s.font];
  toolbar.querySelector<HTMLSpanElement>(".current-size")!.textContent = String(s.size);
  toolbar.querySelector<HTMLSpanElement>(".current-color")!.style.background = s.color;
  // The width sample stays white: it shows thickness, not colour.
  toolbar.querySelector<HTMLSpanElement>(".current-width span")!.style.height = `${s.width}px`;
  placeToolbar(); // a longer font name makes the toolbar wider
}

// ---- Dropdowns (colour, width, font, size)

function openMenus(): HTMLElement[] {
  return [...toolbar.querySelectorAll<HTMLElement>(".dd-menu:not([hidden])")];
}

function closeMenus(): void {
  for (const menu of openMenus()) menu.hidden = true;
  for (const t of toolbar.querySelectorAll("[data-dropdown]")) t.setAttribute("aria-expanded", "false");
}

function toggleMenu(toggle: HTMLButtonElement): void {
  const menu = document.getElementById(toggle.dataset.dropdown!)!;
  const wasOpen = !menu.hidden;
  closeMenus();
  if (wasOpen) return;
  menu.hidden = false;
  toggle.setAttribute("aria-expanded", "true");
  // Open upwards when there is no room below the toolbar.
  menu.classList.remove("up");
  const bottom = menu.getBoundingClientRect().bottom;
  if (bottom > window.innerHeight - GAP) menu.classList.add("up");
}

/** Pin the selection to this overlay once the user starts annotating. */
function lock(): void {
  if (locked) return;
  locked = true;
  showEdge(null);
  void invoke("region_lock");
}

/** Freeze a shape as it enters `shapes`: undo history shares shape objects
 *  between versions, so a committed shape must never change in place. */
function settle<S extends Shape>(shape: S): S {
  Object.freeze(shape.style);
  if (shape.tool === "pen") {
    shape.points.forEach((p) => Object.freeze(p));
    Object.freeze(shape.points);
  } else if (shape.tool === "text") {
    Object.freeze(shape.at);
  } else {
    Object.freeze(shape.from);
    Object.freeze(shape.to);
  }
  return Object.freeze(shape);
}

/** Remember the annotations as they are now, before changing them. */
function checkpoint(snapshot: Shape[] = shapes.slice()): void {
  history.push(snapshot);
  if (history.length > MAX_HISTORY) history.shift(); // drop the oldest step
  future.length = 0; // a new change ends the redo trail
}

/** Show the control points of the picked annotation, which resize it:
 *  white dots with a dark rim (on screen only; never part of the saved
 *  image). Freehand and text have none. */
function drawPicked(ctx: CanvasRenderingContext2D, shape: Shape): void {
  if (shape.tool === "pen" || shape.tool === "text") return;
  ctx.save();
  ctx.lineWidth = 1;
  ctx.fillStyle = "#fff";
  ctx.strokeStyle = "rgb(0 0 0 / 0.6)";
  for (const handle of handlesOf(shape)) {
    const at = handlePoint(shape, handle);
    ctx.beginPath();
    ctx.arc(at.x, at.y, 4, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();
  }
  ctx.restore();
}

/** The picked annotation's control point under `p`, if any: the nearest
 *  one, since on a small annotation their reaches overlap. */
function handleAt(p: Point): { index: number; handle: Handle } | null {
  if (picked === null || picked === editing?.index) return null;
  const shape = shapes[picked];
  if (!shape || shape.tool === "pen" || shape.tool === "text") return null;
  let nearest: Handle | null = null;
  let best = HANDLE_REACH;
  for (const handle of handlesOf(shape)) {
    const at = handlePoint(shape, handle);
    const distance = Math.hypot(p.x - at.x, p.y - at.y);
    if (distance <= best) {
      nearest = handle;
      best = distance;
    }
  }
  return nearest ? { index: picked, handle: nearest } : null;
}

/** The diagonal resize cursor for dragging control point `h` of `shape`
 *  (as a selection corner name for `showEdge`). */
function handleCursor(shape: StrokeShape, h: Handle): string {
  const at = handlePoint(shape, h);
  const fixed = oppositePoint(shape, h);
  return (at.x - fixed.x) * (at.y - fixed.y) >= 0 ? "nw" : "ne";
}

/** Delete the picked annotation (undoable). */
function deletePicked(): void {
  if (picked === null || !shapes[picked]) return;
  checkpoint();
  shapes.splice(picked, 1);
  picked = null;
  renderMarks();
}

/** Go back one step: an added, moved, resized, edited or deleted annotation. */
function undo(): void {
  commitText();
  picked = null;
  const previous = history.pop();
  if (!previous) return;
  future.push(shapes.slice());
  shapes.splice(0, shapes.length, ...previous);
  renderMarks();
}

/** Go forward one step again, after an undo. */
function redo(): void {
  commitText();
  picked = null;
  const next = future.pop();
  if (!next) return;
  history.push(shapes.slice());
  shapes.splice(0, shapes.length, ...next);
  renderMarks();
}

/** The topmost annotation under `p`, if any. */
function shapeAt(p: Point): number | null {
  const ctx = marks.getContext("2d")!;
  for (let i = shapes.length - 1; i >= 0; i--) {
    if (hitTest(ctx, shapes[i], p)) return i;
  }
  return null;
}

// ---- Text

/** Start typing new text at `at` in the current style, or, with `index`,
 *  edit that existing text annotation in place. */
function startText(at: Point, index: number | null = null): void {
  commitText();
  lock();
  const existing = index === null ? null : (shapes[index] as TextShape);
  const textStyle = existing ? { ...existing.style } : { ...style };
  const field = document.createElement("textarea");
  field.className = "text-editor";
  field.rows = 1;
  field.spellcheck = false;
  field.value = existing?.text ?? "";
  field.style.left = `${at.x}px`;
  field.style.top = `${at.y}px`;
  styleField(field, textStyle);
  field.addEventListener("input", () => fitText(field));
  // An input method (Chinese pinyin, Japanese, …) uses Enter to pick a
  // candidate and Esc to drop the composition. Those keys belong to it
  // while it is composing, and must not finish or discard the text.
  let composing = false;
  field.addEventListener("compositionstart", () => {
    composing = true;
  });
  field.addEventListener("compositionend", () => {
    // WebKit sends the Enter that confirms a candidate after this event,
    // so only stop treating keys as the input method's on the next turn.
    setTimeout(() => {
      composing = false;
    });
  });
  field.addEventListener("keydown", (e) => {
    e.stopPropagation(); // typing must not trigger the overlay's shortcuts
    if (isComposing(e, composing)) return;
    if (e.key === "Escape") {
      e.preventDefault();
      discardText();
    } else if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      commitText();
    }
  });
  document.body.append(field);
  editing = { at, field, style: textStyle, index };
  if (existing) showStyle(textStyle);
  showTextControls();
  fitText(field);
  renderMarks(); // hide the original while its field is shown
  field.focus();
  field.select();
}

function styleField(field: HTMLTextAreaElement, s: Style): void {
  Object.assign(field.style, {
    font: textFont(s),
    lineHeight: String(LINE_HEIGHT),
    color: s.color,
    minHeight: `${s.size * LINE_HEIGHT}px`,
  });
  fitText(field);
}

/** The topmost text annotation under `p`, if any. */
function textAt(p: Point): number | null {
  const ctx = marks.getContext("2d")!;
  for (let i = shapes.length - 1; i >= 0; i--) {
    if (shapes[i].tool === "text" && hitTest(ctx, shapes[i], p)) return i;
  }
  return null;
}

/** Whether a key press belongs to an input method that is composing text.
 *  WebKit reports the confirming Enter with isComposing false but keyCode
 *  229, so all three signals are checked. */
function isComposing(e: KeyboardEvent, composing: boolean): boolean {
  return composing || e.isComposing || e.keyCode === 229;
}

/** Grow the field with its text, so what you type is laid out like the
 *  final annotation. */
function fitText(field: HTMLTextAreaElement): void {
  const ctx = marks.getContext("2d")!;
  ctx.save();
  ctx.font = field.style.font;
  const widest = Math.max(...field.value.split("\n").map((l) => ctx.measureText(l || " ").width));
  ctx.restore();
  field.style.width = `${Math.ceil(widest) + 8}px`;
  field.style.height = "auto";
  field.style.height = `${field.scrollHeight}px`;
}

/** Turn the typed text into an annotation. New empty text is dropped; an
 *  edited text emptied out is deleted. */
function commitText(): void {
  if (!editing) return;
  const { at, field, index } = editing;
  const textStyle = editing.style;
  editing = null;
  const text = field.value.replace(/\s+$/, "");
  field.remove();
  const shape: TextShape = { tool: "text", style: textStyle, at, text };
  if (index === null) {
    if (text) {
      checkpoint();
      shapes.push(settle(shape));
    }
  } else {
    const old = shapes[index] as TextShape;
    const changed =
      text !== old.text ||
      textStyle.color !== old.style.color ||
      textStyle.font !== old.style.font ||
      textStyle.size !== old.style.size;
    if (changed) checkpoint();
    if (!text) {
      shapes.splice(index, 1);
      picked = null;
    }
    else if (changed) shapes[index] = settle(shape);
  }
  showStyle(style);
  showTextControls();
  renderMarks();
}

/** Stop typing without keeping the changes. */
function discardText(): void {
  if (!editing) return;
  editing.field.remove();
  editing = null;
  showStyle(style);
  showTextControls();
  renderMarks(); // an edited text reappears unchanged
}

function buildStylePickers(): void {
  for (const color of COLORS) {
    const b = document.createElement("button");
    b.type = "button";
    b.className = "swatch";
    b.dataset.color = color;
    b.title = color;
    b.innerHTML = `<span style="background:${color}"></span>`;
    colorsEl.append(b);
  }
  const custom = document.createElement("label");
  custom.className = "swatch custom-color";
  custom.dataset.i18nTitle = "color.custom";
  custom.innerHTML = '<span></span><input type="color" data-i18n-aria="color.custom" />';
  const input = custom.querySelector("input")!;
  input.value = style.color;
  input.addEventListener("input", () => setStyle({ color: input.value }));
  input.addEventListener("change", closeMenus);
  colorsEl.append(custom);

  const labels = ["width.thin", "width.medium", "width.thick"];
  WIDTHS.forEach((width, i) => {
    const b = document.createElement("button");
    b.type = "button";
    b.className = "width";
    b.dataset.width = String(width);
    b.innerHTML = `<span class="width-sample" style="height:${width}px"></span><span data-i18n="${labels[i]}"></span>`;
    widthsEl.append(b);
  });
  for (const font of FONT_IDS) {
    const b = document.createElement("button");
    b.type = "button";
    b.className = "font";
    b.dataset.font = font;
    b.dataset.i18n = `font.${font}`;
    b.style.fontFamily = FONTS[font];
    fontsEl.append(b);
  }
  for (const size of SIZES) {
    const b = document.createElement("button");
    b.type = "button";
    b.className = "text-size";
    b.dataset.size = String(size);
    b.textContent = String(size);
    textSizesEl.append(b);
  }
  showStyle(style);
}

/** Draw the annotations at the capture's physical resolution and hand the
 *  layer to Rust, which composites it onto the crop. */
async function uploadLayer(rect: Rect): Promise<void> {
  if (!frame || shapes.length === 0) return;
  const px = await invoke<{ x: number; y: number; width: number; height: number }>(
    "region_pixel_rect",
    { selection: selectionPayload(rect) },
  );
  const canvas = document.createElement("canvas");
  canvas.width = px.width;
  canvas.height = px.height;
  const ctx = canvas.getContext("2d")!;
  // CSS point (x, y) -> layer pixel (x * sx - px.x, y * sy - px.y).
  const sx = frame.width / window.innerWidth;
  const sy = frame.height / window.innerHeight;
  ctx.setTransform(sx, 0, 0, sy, -px.x, -px.y);
  drawAll(ctx, shapes, backdrop());
  const pixels = ctx.getImageData(0, 0, px.width, px.height).data;
  await invoke("region_set_layer", new Uint8Array(pixels.buffer), {
    headers: { "x-width": String(px.width), "x-height": String(px.height) },
  });
}

function selectionPayload(rect: Rect) {
  return { ...rect, viewWidth: window.innerWidth, viewHeight: window.innerHeight };
}

// ---------------------------------------------------------------------------
// Finishing

async function finish(action: Action): Promise<void> {
  if (!selected || done) return;
  commitText(); // keep text that is still being typed
  done = true;
  try {
    // A window picked just before must be in the frame, and drawn in the
    // shot the annotations read, before anything is exported.
    await windowPicks;
    if (pickFailed || !selected) {
      noticeEl.hidden = false;
      done = false;
      return;
    }
    await uploadLayer(selected);
    await invoke("region_finish", { selection: selectionPayload(selected), action });
  } catch (err) {
    console.error("zrop overlay:", err);
    done = false;
  }
}

async function cancel(): Promise<void> {
  if (done) return;
  done = true;
  await invoke("region_cancel");
}

// ---------------------------------------------------------------------------
// Input

function pointOf(e: PointerEvent): Point {
  return { x: e.clientX, y: e.clientY };
}

window.addEventListener("pointerdown", (e) => {
  if (done || e.button !== 0) return;
  noticeEl.hidden = true;
  if (toolbar.contains(e.target as Node)) return; // a toolbar click, not a new drag
  if (openMenus().length > 0) {
    closeMenus(); // a click outside an open dropdown just closes it
    return;
  }
  const p = pointOf(e);
  if (editing) {
    // A click inside the field is typing; anywhere else finishes the text.
    if (e.target !== editing.field) commitText();
    return;
  }

  // A press near the selection's edge resizes it.
  const edge = edgeAt(p);
  if (edge && selected) {
    e.preventDefault();
    showEdge(edge);
    resizing = { edge, start: p, original: selected, moved: false };
    updateLoupe(p);
    document.documentElement.setPointerCapture?.(e.pointerId);
    return;
  }

  // Pressing a control point of the picked annotation resizes it.
  const grabbed = selected ? handleAt(p) : null;
  if (grabbed) {
    e.preventDefault();
    const original = shapes[grabbed.index] as StrokeShape;
    const at = handlePoint(original, grabbed.handle);
    reshaping = {
      ...grabbed,
      offset: { x: at.x - p.x, y: at.y - p.y },
      original,
      before: shapes.slice(),
      moved: false,
    };
    document.documentElement.setPointerCapture?.(e.pointerId);
    return;
  }

  // Pressing on an existing annotation picks it up to move it (with any
  // tool, or none). A text tool click without dragging edits the text.
  if (selected && inside(selected, p)) {
    const hit = shapeAt(p);
    if (hit !== null) {
      e.preventDefault();
      moving = { index: hit, start: p, original: shapes[hit], before: shapes.slice(), moved: false };
      picked = hit;
      renderMarks();
      document.documentElement.setPointerCapture?.(e.pointerId);
      return;
    }
  }
  // Anything else (empty space, a new annotation) un-picks.
  if (picked !== null) {
    picked = null;
    renderMarks();
  }

  // Drawing an annotation inside the selection.
  if (selected && tool) {
    if (!inside(selected, p)) return; // with a tool active, outside clicks do nothing
    if (tool === "text") {
      e.preventDefault(); // keep focus for the text field
      startText(p);
      return;
    }
    lock();
    draft =
      tool === "pen"
        ? { tool, style: { ...style }, points: [p] }
        : { tool, style: { ...style }, from: p, to: p };
    document.documentElement.setPointerCapture?.(e.pointerId);
    return;
  }
  // Once annotated, the selection stays put.
  if (shapes.length > 0) return;

  // A press starts either a click (pick the window under the pointer) or a
  // drag (select an area); which one is known once the pointer moves.
  // Either way it replaces the current selection.
  release();
  selected = null;
  showEdge(null);
  toolbar.hidden = true;
  anchor = p;
  dragging = false;
  pressedWindow = windowAt(p);
  document.documentElement.setPointerCapture?.(e.pointerId);
  void claim().then((ok) => {
    if (!ok) clearSelection(); // another screen is being annotated
  });
});

// A selection started on another screen. Listen on this window only: the
// global `listen` also receives events sent to the other overlays, which
// would clear the drag that just started here. The payload names the
// overlay that started the selection, as a second guard.
const thisWindow = getCurrentWebviewWindow();
void thisWindow.listen<string>("region-clear", (event) => {
  if (!done && !locked && event.payload !== thisWindow.label) clearSelection();
});

// Rust reports where the cursor is on this screen (fractions),
// or null when it has left, so the window under it can be outlined even
// before this overlay has received any mouse event.
void thisWindow.listen<[number, number] | null>("region-pointer", (event) => {
  const at = event.payload;
  const p = at ? { x: at[0] * window.innerWidth, y: at[1] * window.innerHeight } : null;
  hoverWindow(p ? windowAt(p) : null);
  updateLoupe(p);
});

window.addEventListener("pointermove", (e) => {
  if (done) return;
  updateLoupe(pointOf(e));
  if (resizing) {
    const p = pointOf(e);
    const dx = p.x - resizing.start.x;
    const dy = p.y - resizing.start.y;
    if (!resizing.moved) {
      if (Math.hypot(dx, dy) < 1) return;
      resizing.moved = true;
      toolbar.hidden = true;
      closeMenus();
    }
    selected = resized(resizing.original, resizing.edge, dx, dy);
    draw(selected);
    return;
  }
  if (reshaping) {
    const p = pointOf(e);
    const to = { x: p.x + reshaping.offset.x, y: p.y + reshaping.offset.y };
    const at = handlePoint(reshaping.original, reshaping.handle);
    if (!reshaping.moved && Math.hypot(to.x - at.x, to.y - at.y) < 1) return;
    if (!reshaping.moved) lock();
    reshaping.moved = true;
    shapes[reshaping.index] = settle(reshaped(reshaping.original, reshaping.handle, to));
    showEdge(handleCursor(shapes[reshaping.index] as StrokeShape, reshaping.handle));
    renderMarks();
    return;
  }
  if (moving) {
    const p = pointOf(e);
    const dx = p.x - moving.start.x;
    const dy = p.y - moving.start.y;
    if (!moving.moved && Math.hypot(dx, dy) < DRAG_THRESHOLD) return;
    if (!moving.moved) lock();
    moving.moved = true;
    shapes[moving.index] = settle(translate(moving.original, dx, dy));
    renderMarks();
    return;
  }
  // Show that an annotation under the pointer can be moved, or that the
  // selection's edge can be dragged.
  if (selected && !anchor && !draft && !editing) {
    const handle = handleAt(pointOf(e));
    document.body.classList.toggle("over-shape", !handle && shapeAt(pointOf(e)) !== null);
    showEdge(
      handle ? handleCursor(shapes[handle.index] as StrokeShape, handle.handle) : edgeAt(pointOf(e)),
    );
  }
  if (draft) {
    const p = pointOf(e);
    if (draft.tool === "pen") {
      const last = draft.points[draft.points.length - 1];
      if (Math.hypot(p.x - last.x, p.y - last.y) < PEN_MIN_STEP) return;
      draft.points.push(p);
    } else {
      draft.to = e.shiftKey ? constrain(draft.tool, draft.from, p) : p;
    }
    renderMarks();
    return;
  }
  if (!anchor) {
    hoverWindow(windowAt(pointOf(e)));
    return;
  }
  // Below the threshold a press is still a click on a window.
  const p = pointOf(e);
  if (!dragging && Math.hypot(p.x - anchor.x, p.y - anchor.y) < DRAG_THRESHOLD) return;
  dragging = true;
  draw(rectBetween(anchor, p));
});

window.addEventListener("pointerup", (e) => {
  if (done || e.button !== 0) return;
  if (resizing) {
    const { moved, original } = resizing;
    resizing = null;
    loupe?.hide();
    if (!moved) return;
    if (!selected || selected.width < MIN_SIZE || selected.height < MIN_SIZE) {
      // Too small to keep: back to what it was, a picked window included.
      selected = original;
    } else {
      showWindow(null); // a resized window is just an area
    }
    draw(selected);
    showToolbar(selected);
    return;
  }
  if (reshaping) {
    const { index, moved, before, original } = reshaping;
    reshaping = null;
    showEdge(null);
    if (!moved) return;
    // Squeezed too small to be deliberate: back to what it was.
    if (isTiny(shapes[index] as StrokeShape)) shapes[index] = original;
    else checkpoint(before);
    renderMarks();
    return;
  }
  if (moving) {
    const { index, moved, before, original } = moving;
    moving = null;
    if (moved) checkpoint(before);
    // A text tool click on a text, without dragging, edits it.
    else if (tool === "text" && original.tool === "text") startText(original.at, index);
    return;
  }
  if (draft) {
    // A freehand click is a dot, so it is always kept.
    if (draft.tool === "pen" || !isTiny(draft)) {
      checkpoint();
      shapes.push(settle(draft));
    }
    draft = null;
    renderMarks();
    return;
  }
  if (!anchor) return;
  const rect = rectBetween(anchor, pointOf(e));
  anchor = null;
  if (!dragging) {
    // A click: pick the window under the pointer, if there is one.
    const picked = pressedWindow;
    pressedWindow = null;
    if (!picked) {
      clearSelection();
      return;
    }
    selected = picked;
    showWindow(picked);
    loupe?.hide();
    draw(picked);
    showToolbar(picked);
    return;
  }
  if (rect.width < MIN_SIZE || rect.height < MIN_SIZE) {
    clearSelection();
    return;
  }
  selected = rect;
  showWindow(null);
  loupe?.hide();
  draw(rect);
  showToolbar(rect);
});

toolbar.addEventListener("click", (e) => {
  const target = e.target as Element;
  const button = target.closest<HTMLButtonElement>("button");
  if (!button || button.disabled) return;
  if (button.dataset.dropdown) {
    toggleMenu(button);
    return;
  }
  // Any other toolbar button (a choice in a menu, another tool, undo, save,
  // copy) closes the open dropdowns.
  closeMenus();
  if (button.dataset.action) void finish(button.dataset.action as Action);
  else if (button.dataset.tool) {
    const next = button.dataset.tool as Tool;
    setTool(tool === next ? null : next);
  } else if (button.dataset.color) setStyle({ color: button.dataset.color });
  else if (button.dataset.width) setStyle({ width: Number(button.dataset.width) });
  else if (button.dataset.font) setStyle({ font: button.dataset.font as FontId });
  else if (button.dataset.size) setStyle({ size: Number(button.dataset.size) });
  else if (button.dataset.command === "undo") undo();
  else if (button.dataset.command === "redo") redo();
});

// Right click clears the selection, or cancels when there is none. Once
// annotated it does nothing, so a stray click cannot throw the work away.
window.addEventListener("contextmenu", (e) => {
  e.preventDefault();
  if (done || shapes.length > 0) return;
  if (anchor || selected) clearSelection();
  else void cancel();
});

window.addEventListener("keydown", (e) => {
  if (done) return;
  if (e.key === "Escape") {
    if (openMenus().length > 0) closeMenus();
    else void cancel();
    return;
  }
  if (!selected) return;
  // A drag of an annotation holds its place in `shapes`, so keys that
  // change the list do nothing until the drag ends.
  const dragging = reshaping !== null || moving !== null;
  if ((e.key === "Backspace" || e.key === "Delete") && picked !== null) {
    e.preventDefault();
    if (!dragging) deletePicked();
    return;
  }
  const command = e.metaKey || e.ctrlKey;
  const key = e.key.toLowerCase();
  if ((command && key === "z" && e.shiftKey) || (command && key === "y")) {
    e.preventDefault();
    if (!dragging) redo();
  } else if (command && key === "z") {
    e.preventDefault();
    if (!dragging) undo();
  } else if ((command && key === "c") || e.key === "Enter") {
    e.preventDefault();
    void finish("copy");
  } else if (command && key === "s") {
    e.preventDefault();
    void finish("save");
  } else if (!command && !e.altKey && TOOL_KEYS[key]) {
    const next = TOOL_KEYS[key];
    setTool(tool === next ? null : next);
  }
});

// Double-click an existing text, with any tool, to change it.
window.addEventListener("dblclick", (e) => {
  if (done || !selected || toolbar.contains(e.target as Node)) return;
  if (editing && e.target === editing.field) return;
  const hit = textAt({ x: e.clientX, y: e.clientY });
  if (hit === null) return;
  e.preventDefault();
  startText((shapes[hit] as TextShape).at, hit);
});

window.addEventListener("resize", sizeMarks);

buildStylePickers();
initLanguage()
  .then(paintFrame)
  .catch((err) => {
    console.error("zrop overlay:", err);
    void cancel();
  });
