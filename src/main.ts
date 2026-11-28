// Capture overlay. Rust captures the monitors, opens this page in a hidden
// borderless window over each one, and serves its frozen frame as raw RGBA.
//
// Two modes:
// - region: drag to select -> the selection stays with a toolbar -> 保存 or
//   复制. Dragging again replaces the selection.
// - screen: the screen under the cursor is selected whole, and the selection
//   follows the cursor to whichever screen it moves onto.
// Esc cancels in both.
//
// There is one overlay per monitor. Starting a selection on one tells Rust,
// which clears the selection on all the others.
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

interface FrameInfo {
  /** Which monitor this overlay covers. */
  index: number;
  width: number;
  height: number;
  mode: "region" | "screen";
  /** Whether this is the screen the cursor was on. */
  active: boolean;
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

// Custom URI schemes are served as http://<scheme>.localhost on Windows.
const FRAME_BASE = navigator.userAgent.includes("Windows")
  ? "http://zrop.localhost/frame"
  : "zrop://localhost/frame";

const shot = document.querySelector<HTMLCanvasElement>("#shot")!;
const selectionEl = document.querySelector<HTMLDivElement>("#selection")!;
const sizeEl = document.querySelector<HTMLSpanElement>("#size")!;
const toolbar = document.querySelector<HTMLDivElement>("#toolbar")!;
const hint = document.querySelector<HTMLDivElement>("#hint")!;

let frame: FrameInfo | null = null;
/** Where the current drag started; null when not dragging. */
let anchor: { x: number; y: number } | null = null;
/** The finished selection waiting for an action; null when there is none. */
let selected: Rect | null = null;
let done = false;

async function paintFrame(): Promise<void> {
  frame = await invoke<FrameInfo>("region_frame");
  const response = await fetch(`${FRAME_BASE}/${frame.index}`);
  if (!response.ok) throw new Error(`frame: HTTP ${response.status}`);
  const pixels = new Uint8ClampedArray(await response.arrayBuffer());

  shot.width = frame.width;
  shot.height = frame.height;
  shot.getContext("2d")!.putImageData(new ImageData(pixels, frame.width, frame.height), 0, 0);

  if (frame.mode === "screen") {
    hint.textContent = "把鼠标移到这块屏幕即可选择 · Esc 取消";
    if (frame.active) selectWholeScreen();
  }
  await invoke("region_ready");
}

function screenMode(): boolean {
  return frame?.mode === "screen";
}

/** Screen mode: select this whole screen and clear the others. */
function selectWholeScreen(): void {
  selected = { x: 0, y: 0, width: window.innerWidth, height: window.innerHeight };
  draw(selected);
  showToolbar(selected);
  void invoke("region_claim");
}

function rectBetween(a: { x: number; y: number }, b: { x: number; y: number }): Rect {
  const x = Math.max(0, Math.min(a.x, b.x));
  const y = Math.max(0, Math.min(a.y, b.y));
  const right = Math.min(window.innerWidth, Math.max(a.x, b.x));
  const bottom = Math.min(window.innerHeight, Math.max(a.y, b.y));
  return { x, y, width: right - x, height: bottom - y };
}

function draw(rect: Rect | null): void {
  document.body.classList.toggle("selecting", rect !== null);
  selectionEl.hidden = rect === null;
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
  const scale = frame ? frame.width / window.innerWidth : window.devicePixelRatio;
  sizeEl.textContent = `${Math.round(rect.width * scale)} × ${Math.round(rect.height * scale)}`;
}

/** Put the toolbar under the selection's right edge, or wherever it fits. */
function showToolbar(rect: Rect): void {
  toolbar.hidden = false;
  const { width, height } = toolbar.getBoundingClientRect();
  const maxLeft = window.innerWidth - width - GAP;
  const left = Math.min(Math.max(GAP, rect.x + rect.width - width), maxLeft);

  let top = rect.y + rect.height + GAP; // below
  if (top + height > window.innerHeight - GAP) top = rect.y - height - GAP; // above
  // Inside, near the bottom edge. A whole-screen selection gets it centred.
  const inside = top < GAP;
  if (inside) top = rect.y + rect.height - height - GAP * 4;
  const wholeWidth = rect.width >= window.innerWidth;

  toolbar.style.left = `${inside && wholeWidth ? (window.innerWidth - width) / 2 : left}px`;
  toolbar.style.top = `${Math.max(GAP, top)}px`;
}

function clearSelection(): void {
  anchor = null;
  selected = null;
  toolbar.hidden = true;
  draw(null);
}

async function finish(action: Action): Promise<void> {
  if (!selected || done) return;
  done = true;
  try {
    await invoke("region_finish", {
      selection: { ...selected, viewWidth: window.innerWidth, viewHeight: window.innerHeight },
      action,
    });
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

window.addEventListener("pointerdown", (e) => {
  if (done || e.button !== 0) return;
  if (toolbar.contains(e.target as Node)) return; // a toolbar click, not a new drag
  if (screenMode()) {
    if (!selected) selectWholeScreen();
    return;
  }
  // Dragging again replaces the current selection.
  selected = null;
  toolbar.hidden = true;
  anchor = { x: e.clientX, y: e.clientY };
  document.documentElement.setPointerCapture?.(e.pointerId);
  void invoke("region_claim"); // clear the other screens
});

// A selection started on another screen. Listen on this window only: the
// global `listen` also receives events sent to the other overlays, which
// would clear the drag that just started here. The payload names the
// overlay that started the selection, as a second guard.
const thisWindow = getCurrentWebviewWindow();
void thisWindow.listen<string>("region-clear", (event) => {
  if (!done && event.payload !== thisWindow.label) clearSelection();
});

// Screen mode: Rust watches the cursor and tells the overlay it moved onto.
void thisWindow.listen("region-select-screen", () => {
  if (!done && screenMode() && !selected) selectWholeScreen();
});

window.addEventListener("pointermove", (e) => {
  // Screen mode: moving over this screen selects it (Rust also tracks the
  // cursor, since mouse moves are not always delivered to inactive windows).
  if (screenMode()) {
    if (!done && !selected) selectWholeScreen();
    return;
  }
  if (!anchor || done) return;
  draw(rectBetween(anchor, { x: e.clientX, y: e.clientY }));
});

window.addEventListener("pointerup", (e) => {
  if (!anchor || done || e.button !== 0) return;
  const rect = rectBetween(anchor, { x: e.clientX, y: e.clientY });
  anchor = null;
  if (rect.width < MIN_SIZE || rect.height < MIN_SIZE) {
    clearSelection();
    return;
  }
  selected = rect;
  draw(rect);
  showToolbar(rect);
});

toolbar.addEventListener("click", (e) => {
  const button = (e.target as Element).closest<HTMLButtonElement>("button[data-action]");
  if (button) void finish(button.dataset.action as Action);
});

// Right click clears the selection, or cancels when there is none.
window.addEventListener("contextmenu", (e) => {
  e.preventDefault();
  if (done) return;
  if (!screenMode() && (anchor || selected)) clearSelection();
  else void cancel();
});

window.addEventListener("keydown", (e) => {
  if (done) return;
  if (e.key === "Escape") {
    void cancel();
    return;
  }
  if (!selected) return;
  const command = e.metaKey || e.ctrlKey;
  if ((command && e.key.toLowerCase() === "c") || e.key === "Enter") {
    e.preventDefault();
    void finish("copy");
  } else if (command && e.key.toLowerCase() === "s") {
    e.preventDefault();
    void finish("save");
  }
});

paintFrame().catch((err) => {
  console.error("zrop overlay:", err);
  void cancel();
});
