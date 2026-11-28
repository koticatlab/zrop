// The preferences window: shortcuts and interface language.
import { invoke } from "@tauri-apps/api/core";

interface Prefs {
  /** Accelerators in effect, e.g. "super+Digit1"; "" for none. */
  regionShortcut: string;
  screenShortcut: string;
}

const MAC = navigator.userAgent.includes("Mac");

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
  return code;
}

async function init(): Promise<void> {
  const prefs = await invoke<Prefs>("prefs_get");
  document.querySelector("#region-shortcut")!.textContent = displayShortcut(prefs.regionShortcut);
  document.querySelector("#screen-shortcut")!.textContent = displayShortcut(prefs.screenShortcut);
}

void init();
