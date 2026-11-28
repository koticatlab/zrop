// The notice shown after a capture. Rust stores what to say and opens this
// page in a small transparent window that never takes focus.
import { invoke } from "@tauri-apps/api/core";
import { initLanguage, t } from "./i18n";

type Notice =
  | { kind: "saved"; path: string; dir: string }
  | { kind: "copied" }
  | { kind: "nopermission"; dir: string }
  | { kind: "failed"; message: string };

/** How long the toast stays, unless the pointer is over it. */
const SHOW_MS = 4000;
const ERROR_SHOW_MS = 8000;

const card = document.querySelector<HTMLDivElement>("#card")!;
const icon = document.querySelector<HTMLSpanElement>("#icon")!;
const title = document.querySelector<HTMLDivElement>("#title")!;
const detail = document.querySelector<HTMLDivElement>("#detail")!;
const action = document.querySelector<HTMLButtonElement>("#action")!;
const closeButton = document.querySelector<HTMLButtonElement>("#close")!;

let timer: number | undefined;

function close(): void {
  void invoke("toast_close");
}

function startTimer(ms: number): void {
  window.clearTimeout(timer);
  timer = window.setTimeout(close, ms);
}

function render(notice: Notice): number {
  card.className = notice.kind;
  switch (notice.kind) {
    case "saved":
      icon.textContent = "✓";
      title.textContent = t("toast.saved");
      detail.textContent = notice.path.split("/").pop() + " · " + notice.dir;
      detail.title = notice.path;
      action.textContent = t("toast.reveal");
      action.onclick = () => void invoke("toast_reveal");
      action.hidden = false;
      return SHOW_MS;
    case "copied":
      icon.textContent = "✓";
      title.textContent = t("toast.copied");
      detail.textContent = t("toast.copied.detail");
      return SHOW_MS;
    case "nopermission":
      icon.textContent = "!";
      title.textContent = t("toast.noPermission");
      detail.textContent = t("toast.noPermission.detail", { dir: notice.dir });
      action.textContent = t("toast.openSettings");
      action.onclick = () => void invoke("toast_open_privacy");
      action.hidden = false;
      return ERROR_SHOW_MS;
    case "failed":
      icon.textContent = "!";
      title.textContent = t("toast.failed");
      detail.textContent = notice.message;
      detail.title = notice.message;
      return ERROR_SHOW_MS;
  }
}

async function init(): Promise<void> {
  await initLanguage();
  const notice = await invoke<Notice | null>("toast_content");
  if (!notice) return close();
  const ms = render(notice);
  await invoke("toast_ready");
  requestAnimationFrame(() => card.classList.add("shown"));

  startTimer(ms);
  card.addEventListener("pointerenter", () => window.clearTimeout(timer));
  card.addEventListener("pointerleave", () => startTimer(ms));
}

closeButton.addEventListener("click", close);
init().catch((err) => {
  console.error("zrop toast:", err);
  close();
});
