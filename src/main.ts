// Region selection overlay. Rust captures the monitor, opens this page in a
// hidden borderless window over it, and serves the frozen frame as raw RGBA.
import { invoke } from "@tauri-apps/api/core";

interface FrameSize {
  width: number;
  height: number;
}

interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Selections smaller than this (CSS px) are treated as a stray click. */
const MIN_SIZE = 3;

// Custom URI schemes are served as http://<scheme>.localhost on Windows.
const FRAME_URL = navigator.userAgent.includes("Windows")
  ? "http://zrop.localhost/frame"
  : "zrop://localhost/frame";

const shot = document.querySelector<HTMLCanvasElement>("#shot")!;
const selectionEl = document.querySelector<HTMLDivElement>("#selection")!;
const sizeEl = document.querySelector<HTMLSpanElement>("#size")!;

let frame: FrameSize | null = null;
let anchor: { x: number; y: number } | null = null;
let current: Rect | null = null;
let done = false;

async function paintFrame(): Promise<void> {
  frame = await invoke<FrameSize>("region_frame");
  const response = await fetch(FRAME_URL);
  if (!response.ok) throw new Error(`frame: HTTP ${response.status}`);
  const pixels = new Uint8ClampedArray(await response.arrayBuffer());

  shot.width = frame.width;
  shot.height = frame.height;
  shot.getContext("2d")!.putImageData(new ImageData(pixels, frame.width, frame.height), 0, 0);
  await invoke("region_ready");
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

  // Show the size the saved image will have, in physical pixels.
  const scale = frame ? frame.width / window.innerWidth : window.devicePixelRatio;
  sizeEl.textContent = `${Math.round(rect.width * scale)} × ${Math.round(rect.height * scale)}`;
}

async function finish(rect: Rect): Promise<void> {
  done = true;
  await invoke("region_finish", {
    selection: { ...rect, viewWidth: window.innerWidth, viewHeight: window.innerHeight },
  });
}

async function cancel(): Promise<void> {
  done = true;
  await invoke("region_cancel");
}

window.addEventListener("pointerdown", (e) => {
  if (done || e.button !== 0) return;
  anchor = { x: e.clientX, y: e.clientY };
  current = null;
  (e.target as Element).setPointerCapture?.(e.pointerId);
});

window.addEventListener("pointermove", (e) => {
  if (!anchor || done) return;
  current = rectBetween(anchor, { x: e.clientX, y: e.clientY });
  draw(current);
});

window.addEventListener("pointerup", (e) => {
  if (!anchor || done || e.button !== 0) return;
  const rect = rectBetween(anchor, { x: e.clientX, y: e.clientY });
  anchor = null;
  if (rect.width < MIN_SIZE || rect.height < MIN_SIZE) {
    current = null;
    draw(null);
    return;
  }
  void finish(rect);
});

// Right click clears a selection in progress, or cancels when there is none.
window.addEventListener("contextmenu", (e) => {
  e.preventDefault();
  if (done) return;
  if (anchor || current) {
    anchor = null;
    current = null;
    draw(null);
  } else {
    void cancel();
  }
});

window.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && !done) void cancel();
});

paintFrame().catch((err) => {
  console.error("zrop overlay:", err);
  void cancel();
});
