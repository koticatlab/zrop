// The preferences window: open at login, shortcuts, save folder and
// interface language.
import { invoke } from "@tauri-apps/api/core";
import { LogicalSize, PhysicalPosition, getCurrentWindow } from "@tauri-apps/api/window";
import icon from "../src-tauri/icons/128x128@2x.png";
import { LANGUAGES, initLanguage, t, type Key, type Lang, type Language } from "./i18n";

interface Prefs {
  /** The capture shortcut in effect, e.g. "super+Digit1"; "" for none. */
  shortcut: string;
  /** The folder chosen for saving (with ~ for home); null uses the last. */
  saveDir: string | null;
  /** Whether zrop opens when the user logs in, as the system has it. */
  launchAtLogin: boolean;
  /** Whether the user has to allow zrop in System Settings first. */
  launchNeedsApproval: boolean;
}

/** The one shortcut row ("region": the capture shortcut). */
type Action = "region";
type Rejection = "invalid" | "needs-modifier" | "unavailable";

const MAC = navigator.userAgent.includes("Mac");

/** The message for each reason a shortcut can be refused. */
const REJECTIONS: Record<Rejection, Key> = {
  invalid: "prefs.invalid",
  "needs-modifier": "prefs.needsModifier",
  unavailable: "prefs.unavailable",
};

/** Show an accelerator the way the platform writes shortcuts: ⌘⇧1 on
 *  macOS, Ctrl+Shift+1 elsewhere. */
export function displayShortcut(accelerator: string): string {
  if (!accelerator) return "—";
  const parts = accelerator.split("+");
  const key = keyLabel(parts.pop() ?? "");
  const mods = parts.map((m) => m.toLowerCase());
  const order = ["control", "alt", "shift", "super"];
  const mac: Record<string, string> = { control: "⌃", alt: "⌥", shift: "⇧", super: "⌘" };
  const other: Record<string, string> = { control: "Ctrl", alt: "Alt", shift: "Shift", super: "Win" };
  const sorted = order.filter((m) => mods.includes(m));
  return MAC ? sorted.map((m) => mac[m]).join("") + key : [...sorted.map((m) => other[m]), key].join("+");
}

function keyLabel(code: string): string {
  if (code.startsWith("Digit")) return code.slice(5);
  if (code.startsWith("Key")) return code.slice(3);
  const named: Record<string, string> = {
    Space: MAC ? "Space" : "Space",
    Minus: "-",
    Equal: "=",
    BracketLeft: "[",
    BracketRight: "]",
    Backslash: "\\",
    Semicolon: ";",
    Quote: "'",
    Comma: ",",
    Period: ".",
    Slash: "/",
    Backquote: "`",
    ArrowUp: "↑",
    ArrowDown: "↓",
    ArrowLeft: "←",
    ArrowRight: "→",
  };
  return named[code] ?? code;
}

/** The accelerator for a key press, or null while only modifiers are held. */
function acceleratorOf(e: KeyboardEvent): string | null {
  if (["Meta", "Control", "Alt", "Shift", "CapsLock", "Fn"].includes(e.key)) return null;
  const mods = [
    e.shiftKey && "shift",
    e.ctrlKey && "control",
    e.altKey && "alt",
    e.metaKey && "super",
  ].filter(Boolean);
  return [...mods, e.code].join("+");
}

const message = document.querySelector<HTMLParagraphElement>("#shortcut-message")!;
let prefs: Prefs = { shortcut: "", saveDir: null, launchAtLogin: false, launchNeedsApproval: false };
/** The row being recorded into, if any. */
let recording: HTMLElement | null = null;
/** The message on show, kept so it can be re-translated. */
let lastRejection: Key | null = null;

function shortcutOf(_action: Action): string {
  return prefs.shortcut;
}

const saveDirEl = document.querySelector<HTMLSpanElement>("#save-dir")!;
const resetSaveDir = document.querySelector<HTMLButtonElement>("#reset-save-dir")!;

function renderSaveDir(): void {
  // The "\u200e" keeps a path's leading "~/" in place under direction: rtl.
  saveDirEl.textContent = prefs.saveDir ? `\u200e${prefs.saveDir}` : t("prefs.saveLast");
  saveDirEl.title = prefs.saveDir ?? "";
  resetSaveDir.disabled = !prefs.saveDir;
}

/** Fit the window's height to the content, whenever the content's height
 *  changes (first layout, another language), so it neither scrolls nor
 *  leaves space below. The page never shows a scroll bar: one would take
 *  width, wrap text, and change the very height being fitted. */
function fitHeight(): void {
  const fit = async () => {
    const height = Math.ceil(document.body.getBoundingClientRect().height);
    const missing = height - window.innerHeight;
    if (Math.abs(missing) <= 1) return;
    // Grow or shrink the window by what the page lacks or has spare.
    // (Measured from the page itself: the window's own size may count
    // its title bar.)
    // Move by half of it as well, so the window stays centred where it
    // was placed.
    const win = getCurrentWindow();
    const scale = await win.scaleFactor();
    const size = (await win.innerSize()).toLogical(scale);
    const at = await win.outerPosition();
    await win.setPosition(new PhysicalPosition(at.x, Math.round(at.y - (missing * scale) / 2)));
    await win.setSize(new LogicalSize(size.width, size.height + missing));
  };
  const refit = () => void fit().catch((err) => console.error("zrop preferences:", err));
  new ResizeObserver(refit).observe(document.body);
  window.addEventListener("load", refit);
  window.addEventListener("resize", refit);
}

const launchAtLogin = document.querySelector<HTMLInputElement>("#launch-at-login")!;
const launchMessage = document.querySelector<HTMLParagraphElement>("#launch-message")!;
/** Why the last change of "open at login" failed, kept so it can be
 *  re-translated; null when it worked. */
let launchError: string | null = null;

function renderLaunch(): void {
  launchAtLogin.checked = prefs.launchAtLogin;
  launchMessage.textContent =
    launchError !== null
      ? t("prefs.launchFailed") + launchError
      : prefs.launchNeedsApproval
        ? t("prefs.launchNeedsApproval")
        : "";
}

// Coming back from System Settings: show what the user changed there.
window.addEventListener("focus", () => {
  void invoke<Prefs>("prefs_get").then((next) => {
    prefs = next;
    render();
  });
});

launchAtLogin.addEventListener("change", async () => {
  try {
    prefs = await invoke<Prefs>("prefs_set_launch_at_login", { enabled: launchAtLogin.checked });
    launchError = null;
  } catch (err) {
    launchError = String(err);
    prefs = await invoke<Prefs>("prefs_get"); // show what the system has
  }
  render();
});

function render(): void {
  renderLaunch();
  renderSaveDir();
  for (const row of document.querySelectorAll<HTMLElement>(".row[data-action]")) {
    const action = row.dataset.action as Action;
    const recorder = row.querySelector<HTMLButtonElement>(".recorder")!;
    const isRecording = row === recording;
    recorder.classList.toggle("recording", isRecording);
    recorder.textContent = isRecording ? t("prefs.recording") : displayShortcut(shortcutOf(action));
    row.querySelector<HTMLButtonElement>(".clear")!.disabled = isRecording || !shortcutOf(action);
  }
}

async function startRecording(row: HTMLElement): Promise<void> {
  if (recording) await stopRecording();
  recording = row;
  lastRejection = null;
  message.textContent = "";
  render();
  // Stop the global shortcuts, so pressing the current one does not capture.
  await invoke("prefs_pause_shortcuts", { paused: true });
}

async function stopRecording(): Promise<void> {
  if (!recording) return;
  recording = null;
  render();
  await invoke("prefs_pause_shortcuts", { paused: false });
}

async function save(_action: Action, accelerator: string): Promise<void> {
  try {
    prefs = await invoke<Prefs>("prefs_set_shortcut", { accelerator });
    lastRejection = null;
    message.textContent = "";
  } catch (rejection) {
    const reason = REJECTIONS[rejection as Rejection];
    lastRejection = reason ?? null;
    message.textContent = reason ? t(reason) : String(rejection);
  }
  render();
}

window.addEventListener(
  "keydown",
  (e) => {
    if (!recording) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Escape" && !e.metaKey && !e.ctrlKey && !e.altKey && !e.shiftKey) {
      void stopRecording();
      return;
    }
    const accelerator = acceleratorOf(e);
    if (!accelerator) return; // still holding modifiers
    const action = recording.dataset.action as Action;
    void stopRecording().then(() => save(action, accelerator));
  },
  true,
);

document.addEventListener("click", (e) => {
  const target = e.target as Element;
  const row = target.closest<HTMLElement>(".row[data-action]");
  if (target.closest(".recorder") && row) {
    void startRecording(row);
  } else if (target.closest("#choose-save-dir")) {
    void stopRecording()
      .then(() => invoke<Prefs>("prefs_choose_save_dir"))
      .then((next) => {
        prefs = next;
        render();
      });
  } else if (target.closest("#reset-save-dir")) {
    void invoke<Prefs>("prefs_reset_save_dir").then((next) => {
      prefs = next;
      render();
    });
  } else if (target.closest(".clear") && row) {
    void stopRecording().then(() => save(row.dataset.action as Action, ""));
  } else {
    void stopRecording(); // a click anywhere else cancels recording
  }
});

window.addEventListener("blur", () => void stopRecording());

// ---- Language

const languageSelect = document.querySelector<HTMLSelectElement>("#language")!;

function fillLanguages(setting: Lang | null): void {
  languageSelect.replaceChildren(
    new Option(t("prefs.followSystem"), ""),
    ...LANGUAGES.map(({ code, name }) => new Option(name, code)),
  );
  languageSelect.value = setting ?? "";
}

languageSelect.addEventListener("change", async () => {
  const value = languageSelect.value || null;
  // Rust applies it everywhere and tells every page (this one included).
  await invoke<Language>("prefs_set_language", { language: value });
});

async function init(): Promise<void> {
  const language = await initLanguage(() => {
    // Re-render what is not plain [data-i18n] text.
    void invoke<Language>("app_language").then((now) => fillLanguages(now.setting));
    if (lastRejection) message.textContent = t(lastRejection);
    render();
  });
  fillLanguages(language.setting);
  // "zrop 1.0" under the icon and the copyright at the bottom, as in About.
  const about = await invoke<{ version: string; copyright: string }>("app_about");
  document.querySelector("#app-name")!.textContent = `zrop ${about.version}`;
  document.querySelector("#copyright")!.textContent = about.copyright;
  document.querySelector<HTMLImageElement>("#icon")!.src = icon;
  document.querySelector("#about")!.addEventListener("click", () => void invoke("app_open_about"));
  prefs = await invoke<Prefs>("prefs_get");
  render();
}

fitHeight();
void init();
