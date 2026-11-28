// The About window: name, version, copyright and license.
import { invoke } from "@tauri-apps/api/core";
import { initLanguage, t } from "./i18n";
import icon from "../src-tauri/icons/128x128@2x.png";
import licenseText from "../LICENSE?raw";

interface About {
  /** The version people see, e.g. "1.0". */
  version: string;
  copyright: string;
}

const versionEl = document.querySelector<HTMLParagraphElement>("#version")!;
const toggle = document.querySelector<HTMLButtonElement>("#toggle-license")!;
const license = document.querySelector<HTMLPreElement>("#license")!;
let about: About | null = null;

function render(): void {
  if (about) versionEl.textContent = t("about.version", { version: about.version });
  toggle.textContent = t(license.hidden ? "about.showLicense" : "about.hideLicense");
}

toggle.addEventListener("click", () => {
  license.hidden = !license.hidden;
  toggle.setAttribute("aria-expanded", String(!license.hidden));
  render();
});

async function init(): Promise<void> {
  document.querySelector<HTMLImageElement>("#icon")!.src = icon;
  license.textContent = licenseText;
  await initLanguage(render);
  about = await invoke<About>("app_about");
  document.querySelector("#copyright")!.textContent = about.copyright;
  render();
}

void init();
