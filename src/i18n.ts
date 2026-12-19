// Interface strings for the pages, in every supported language. Which
// language is in use is decided in Rust (Preferences, or the system's) and
// fetched with `app_language`, so the pages and the tray menu always agree.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Lang = "zh-Hans" | "zh-Hant" | "en" | "fi" | "es";

/** Languages offered in Preferences, each named in itself. */
export const LANGUAGES: { code: Lang; name: string }[] = [
  { code: "zh-Hans", name: "简体中文" },
  { code: "zh-Hant", name: "繁體中文" },
  { code: "en", name: "English" },
  { code: "fi", name: "Suomi" },
  { code: "es", name: "Español" },
];

const MAC = navigator.userAgent.includes("Mac");

const zhHans = {
  // Capture overlay
  "hint.region": "单击菜单栏截整屏，单击窗口截窗口，或拖拽选择区域 · Esc 取消",
  "region.pickFailed": "无法取得这个窗口的画面，请重新选择",
  "toolbar": "截图操作",
  "tools": "标注工具",
  "tool.line": "线条（L，按住 Shift 锁定 45°）",
  "tool.arrow": "箭头（A，按住 Shift 锁定 45°）",
  "tool.rect": "矩形框（R，按住 Shift 画正方形）",
  "tool.ellipse": "椭圆圈（E，按住 Shift 画正圆）",
  "tool.text": "文字（T，回车完成，Shift+回车换行）",
  "tool.pen": "随笔（P，粗细和颜色跟随设置）",
  "tool.mask": "模糊（M，框中内容模糊化，粗细控制强度）",
  "width": "粗细",
  "width.thin": "细",
  "width.medium": "中",
  "width.thick": "粗",
  "font": "字体",
  "font.sans": "黑体",
  "font.serif": "宋体",
  "font.mono": "等宽",
  "size": "字号",
  "color": "颜色",
  "color.custom": "自定义颜色",
  "undo": "撤销（⌘Z）",
  "redo": "重做（⌘⇧Z）",
  "save": "保存",
  "save.title": "另存为…（⌘S）",
  "copy": "复制",
  "copy.title": "复制到剪贴板（⌘C / 回车）",
  // Toast
  "toast.saved": "已保存",
  "toast.reveal": MAC ? "在访达中显示" : "在文件夹中显示",
  "toast.copied": "已复制到剪贴板",
  "toast.copied.detail": "可以粘贴到其他应用",
  "toast.noPermission": "没有写入权限",
  "toast.noPermission.detail": "请在系统设置中允许 zrop 访问 {dir}",
  "toast.openSettings": "打开系统设置",
  "toast.failed": "截屏失败",
  "close": "关闭",
  // Preferences
  // About
  "about.version": "版本 {version}",
  "about.license": "以 MIT 许可证发布",
  "about.showLicense": "查看许可证",
  "about.hideLicense": "收起许可证",
  "prefs.title": "首选项",
  "prefs.shortcuts": "快捷键",
  "prefs.region": "截屏",
  "prefs.recorder": "点击后按下新的快捷键",
  "prefs.recording": "按下新的快捷键…",
  "prefs.clear": "清除",
  "prefs.invalid": "无法识别这个快捷键",
  "prefs.needsModifier": MAC ? "需要包含 ⌘、⌃ 或 ⌥（F1–F12 除外）" : "需要包含 Ctrl、Alt 或 Win（F1–F12 除外）",
  "prefs.unavailable": "已被系统或其他应用占用",
  "prefs.save": "保存",
  "prefs.saveLocation": "默认保存位置",
  "prefs.saveLast": "上次使用的文件夹",
  "prefs.choose": "选择…",
  "prefs.resetSave": "恢复为上次使用的文件夹",
  "prefs.language": "语言",
  "prefs.followSystem": "跟随系统",
  "prefs.about": "关于",
  "prefs.general": "通用",
  "prefs.launchAtLogin": "登录时打开",
  "prefs.launchFailed": "无法更改登录时打开：",
  "prefs.launchNeedsApproval": "需要在「系统设置 › 通用 › 登录项」里允许 zrop。",
};

export type Key = keyof typeof zhHans;
type Dict = Record<Key, string>;

const zhHant: Dict = {
  "hint.region": "按一下選單列擷取整個螢幕，按一下視窗擷取視窗，或拖曳選取區域 · Esc 取消",
  "region.pickFailed": "無法取得這個視窗的畫面，請重新選取",
  "toolbar": "截圖操作",
  "tools": "標註工具",
  "tool.line": "線條（L，按住 Shift 鎖定 45°）",
  "tool.arrow": "箭頭（A，按住 Shift 鎖定 45°）",
  "tool.rect": "矩形框（R，按住 Shift 畫正方形）",
  "tool.ellipse": "橢圓圈（E，按住 Shift 畫正圓）",
  "tool.text": "文字（T，Enter 完成，Shift+Enter 換行）",
  "tool.pen": "隨筆（P，粗細與顏色依照設定）",
  "tool.mask": "模糊（M，框內內容模糊化，粗細控制強度）",
  "width": "粗細",
  "width.thin": "細",
  "width.medium": "中",
  "width.thick": "粗",
  "font": "字體",
  "font.sans": "黑體",
  "font.serif": "宋體",
  "font.mono": "等寬",
  "size": "字號",
  "color": "顏色",
  "color.custom": "自訂顏色",
  "undo": "復原（⌘Z）",
  "redo": "重做（⌘⇧Z）",
  "save": "儲存",
  "save.title": "另存為…（⌘S）",
  "copy": "拷貝",
  "copy.title": "拷貝到剪貼簿（⌘C / Enter）",
  "toast.saved": "已儲存",
  "toast.reveal": MAC ? "在 Finder 中顯示" : "在資料夾中顯示",
  "toast.copied": "已拷貝到剪貼簿",
  "toast.copied.detail": "可以貼到其他應用程式",
  "toast.noPermission": "沒有寫入權限",
  "toast.noPermission.detail": "請在系統設定中允許 zrop 存取 {dir}",
  "toast.openSettings": "打開系統設定",
  "toast.failed": "截圖失敗",
  "close": "關閉",
  // About
  "about.version": "版本 {version}",
  "about.license": "以 MIT 授權條款發佈",
  "about.showLicense": "檢視授權條款",
  "about.hideLicense": "隱藏授權條款",
  "prefs.title": "偏好設定",
  "prefs.shortcuts": "快速鍵",
  "prefs.region": "截圖",
  "prefs.recorder": "點一下後按下新的快速鍵",
  "prefs.recording": "按下新的快速鍵…",
  "prefs.clear": "清除",
  "prefs.invalid": "無法辨識這個快速鍵",
  "prefs.needsModifier": MAC ? "需要包含 ⌘、⌃ 或 ⌥（F1–F12 除外）" : "需要包含 Ctrl、Alt 或 Win（F1–F12 除外）",
  "prefs.unavailable": "已被系統或其他應用程式佔用",
  "prefs.save": "儲存",
  "prefs.saveLocation": "預設儲存位置",
  "prefs.saveLast": "上次使用的資料夾",
  "prefs.choose": "選擇…",
  "prefs.resetSave": "恢復為上次使用的資料夾",
  "prefs.language": "語言",
  "prefs.followSystem": "跟隨系統",
  "prefs.about": "關於",
  "prefs.general": "一般",
  "prefs.launchAtLogin": "登入時開啟",
  "prefs.launchFailed": "無法更改登入時開啟：",
  "prefs.launchNeedsApproval": "需要在「系統設定 › 一般 › 登入項目」中允許 zrop。",
};

const en: Dict = {
  "hint.region": "Click the menu bar for the whole screen, a window for that window, or drag an area · Esc to cancel",
  "region.pickFailed": "Couldn't get this window's picture. Please select again.",
  "toolbar": "Screenshot actions",
  "tools": "Annotation tools",
  "tool.line": "Line (L, hold Shift to snap to 45°)",
  "tool.arrow": "Arrow (A, hold Shift to snap to 45°)",
  "tool.rect": "Rectangle (R, hold Shift for a square)",
  "tool.ellipse": "Ellipse (E, hold Shift for a circle)",
  "tool.text": "Text (T, Enter to finish, Shift+Enter for a new line)",
  "tool.pen": "Pen (P, uses the current width and color)",
  "tool.mask": "Blur (M, blurs what's inside; width sets the strength)",
  "width": "Width",
  "width.thin": "Thin",
  "width.medium": "Medium",
  "width.thick": "Thick",
  "font": "Font",
  "font.sans": "Sans serif",
  "font.serif": "Serif",
  "font.mono": "Monospace",
  "size": "Size",
  "color": "Color",
  "color.custom": "Custom color",
  "undo": "Undo (⌘Z)",
  "redo": "Redo (⌘⇧Z)",
  "save": "Save",
  "save.title": "Save As… (⌘S)",
  "copy": "Copy",
  "copy.title": "Copy to Clipboard (⌘C / Enter)",
  "toast.saved": "Saved",
  "toast.reveal": MAC ? "Show in Finder" : "Show in Folder",
  "toast.copied": "Copied to clipboard",
  "toast.copied.detail": "You can paste it into other apps",
  "toast.noPermission": "No permission to save",
  "toast.noPermission.detail": "Allow zrop to access {dir} in System Settings",
  "toast.openSettings": "Open System Settings",
  "toast.failed": "Screenshot failed",
  "close": "Close",
  // About
  "about.version": "Version {version}",
  "about.license": "Released under the MIT License",
  "about.showLicense": "View License",
  "about.hideLicense": "Hide License",
  "prefs.title": "Preferences",
  "prefs.shortcuts": "Shortcuts",
  "prefs.region": "Take Screenshot",
  "prefs.recorder": "Click, then press the new shortcut",
  "prefs.recording": "Press the new shortcut…",
  "prefs.clear": "Clear",
  "prefs.invalid": "This shortcut isn't recognized",
  "prefs.needsModifier": MAC ? "Must include ⌘, ⌃ or ⌥ (except F1–F12)" : "Must include Ctrl, Alt or Win (except F1–F12)",
  "prefs.unavailable": "Already in use by the system or another app",
  "prefs.save": "Saving",
  "prefs.saveLocation": "Default save location",
  "prefs.saveLast": "Last folder used",
  "prefs.choose": "Choose…",
  "prefs.resetSave": "Use the last folder used",
  "prefs.language": "Language",
  "prefs.followSystem": "Same as System",
  "prefs.about": "About",
  "prefs.general": "General",
  "prefs.launchAtLogin": "Open at login",
  "prefs.launchFailed": "Could not change Open at login: ",
  "prefs.launchNeedsApproval": "Allow zrop in System Settings › General › Login Items.",
};

const fi: Dict = {
  "hint.region": "Napsauta valikkoriviä koko näyttöä varten, ikkunaa sitä varten tai valitse alue vetämällä · Esc peruuttaa",
  "region.pickFailed": "Ikkunan kuvaa ei saatu. Valitse uudelleen.",
  "toolbar": "Kuvakaappauksen toiminnot",
  "tools": "Merkintätyökalut",
  "tool.line": "Viiva (L, Shift lukitsee 45°:n kulmiin)",
  "tool.arrow": "Nuoli (A, Shift lukitsee 45°:n kulmiin)",
  "tool.rect": "Suorakulmio (R, Shift piirtää neliön)",
  "tool.ellipse": "Ellipsi (E, Shift piirtää ympyrän)",
  "tool.text": "Teksti (T, Enter lopettaa, Shift+Enter aloittaa uuden rivin)",
  "tool.pen": "Kynä (P, käyttää valittua paksuutta ja väriä)",
  "tool.mask": "Sumennus (M, sumentaa alueen sisällön; paksuus määrää voimakkuuden)",
  "width": "Paksuus",
  "width.thin": "Ohut",
  "width.medium": "Keskikokoinen",
  "width.thick": "Paksu",
  "font": "Fontti",
  "font.sans": "Groteski",
  "font.serif": "Antiikva",
  "font.mono": "Tasalevyinen",
  "size": "Koko",
  "color": "Väri",
  "color.custom": "Oma väri",
  "undo": "Kumoa (⌘Z)",
  "redo": "Tee uudelleen (⌘⇧Z)",
  "save": "Tallenna",
  "save.title": "Tallenna nimellä… (⌘S)",
  "copy": "Kopioi",
  "copy.title": "Kopioi leikepöydälle (⌘C / Enter)",
  "toast.saved": "Tallennettu",
  "toast.reveal": MAC ? "Näytä Finderissa" : "Näytä kansiossa",
  "toast.copied": "Kopioitu leikepöydälle",
  "toast.copied.detail": "Voit liittää sen muihin sovelluksiin",
  "toast.noPermission": "Ei tallennusoikeutta",
  "toast.noPermission.detail": "Salli zropille pääsy kohteeseen {dir} Järjestelmäasetuksissa",
  "toast.openSettings": "Avaa Järjestelmäasetukset",
  "toast.failed": "Kuvakaappaus epäonnistui",
  "close": "Sulje",
  // About
  "about.version": "Versio {version}",
  "about.license": "Julkaistu MIT-lisenssillä",
  "about.showLicense": "Näytä lisenssi",
  "about.hideLicense": "Piilota lisenssi",
  "prefs.title": "Asetukset",
  "prefs.shortcuts": "Pikanäppäimet",
  "prefs.region": "Ota kuvakaappaus",
  "prefs.recorder": "Napsauta ja paina uutta pikanäppäintä",
  "prefs.recording": "Paina uutta pikanäppäintä…",
  "prefs.clear": "Tyhjennä",
  "prefs.invalid": "Pikanäppäintä ei tunnistettu",
  "prefs.needsModifier": MAC
    ? "Pikanäppäimessä on oltava ⌘, ⌃ tai ⌥ (paitsi F1–F12)"
    : "Pikanäppäimessä on oltava Ctrl, Alt tai Win (paitsi F1–F12)",
  "prefs.unavailable": "Järjestelmä tai jokin muu sovellus käyttää jo tätä pikanäppäintä",
  "prefs.save": "Tallennus",
  "prefs.saveLocation": "Oletustallennuspaikka",
  "prefs.saveLast": "Viimeksi käytetty kansio",
  "prefs.choose": "Valitse…",
  "prefs.resetSave": "Käytä viimeksi käytettyä kansiota",
  "prefs.language": "Kieli",
  "prefs.followSystem": "Järjestelmän mukaan",
  "prefs.about": "Tietoja",
  "prefs.general": "Yleiset",
  "prefs.launchAtLogin": "Avaa kirjauduttaessa",
  "prefs.launchFailed": "Kirjautumisasetusta ei voitu muuttaa: ",
  "prefs.launchNeedsApproval": "Salli zrop kohdassa Järjestelmäasetukset › Yleiset › Kirjautumiskohteet.",
};

const es: Dict = {
  "hint.region": "Haz clic en la barra de menús para la pantalla completa, en una ventana para esa ventana, o arrastra un área · Esc para cancelar",
  "region.pickFailed": "No se pudo obtener la imagen de esta ventana. Vuelve a seleccionar.",
  "toolbar": "Acciones de captura",
  "tools": "Herramientas de anotación",
  "tool.line": "Línea (L, mantén Mayús para ajustar a 45°)",
  "tool.arrow": "Flecha (A, mantén Mayús para ajustar a 45°)",
  "tool.rect": "Rectángulo (R, mantén Mayús para un cuadrado)",
  "tool.ellipse": "Elipse (E, mantén Mayús para un círculo)",
  "tool.text": "Texto (T, Intro para terminar, Mayús+Intro para una línea nueva)",
  "tool.pen": "Lápiz (P, usa el grosor y el color actuales)",
  "tool.mask": "Desenfoque (M, difumina el contenido; el grosor fija la intensidad)",
  "width": "Grosor",
  "width.thin": "Fino",
  "width.medium": "Medio",
  "width.thick": "Grueso",
  "font": "Fuente",
  "font.sans": "Sans serif",
  "font.serif": "Serif",
  "font.mono": "Monoespaciada",
  "size": "Tamaño",
  "color": "Color",
  "color.custom": "Color personalizado",
  "undo": "Deshacer (⌘Z)",
  "redo": "Rehacer (⌘⇧Z)",
  "save": "Guardar",
  "save.title": "Guardar como… (⌘S)",
  "copy": "Copiar",
  "copy.title": "Copiar al portapapeles (⌘C / Intro)",
  "toast.saved": "Guardado",
  "toast.reveal": MAC ? "Mostrar en el Finder" : "Mostrar en la carpeta",
  "toast.copied": "Copiado al portapapeles",
  "toast.copied.detail": "Puedes pegarlo en otras apps",
  "toast.noPermission": "Sin permiso para guardar",
  "toast.noPermission.detail": "Permite que zrop acceda a {dir} en Ajustes del Sistema",
  "toast.openSettings": "Abrir Ajustes del Sistema",
  "toast.failed": "Error en la captura",
  "close": "Cerrar",
  // About
  "about.version": "Versión {version}",
  "about.license": "Publicado bajo la licencia MIT",
  "about.showLicense": "Ver licencia",
  "about.hideLicense": "Ocultar licencia",
  "prefs.title": "Preferencias",
  "prefs.shortcuts": "Atajos de teclado",
  "prefs.region": "Hacer captura",
  "prefs.recorder": "Haz clic y pulsa el nuevo atajo",
  "prefs.recording": "Pulsa el nuevo atajo…",
  "prefs.clear": "Borrar",
  "prefs.invalid": "No se reconoce este atajo",
  "prefs.needsModifier": MAC ? "Debe incluir ⌘, ⌃ u ⌥ (salvo F1–F12)" : "Debe incluir Ctrl, Alt o Win (salvo F1–F12)",
  "prefs.unavailable": "Ya lo usa el sistema u otra app",
  "prefs.save": "Guardado",
  "prefs.saveLocation": "Ubicación predeterminada",
  "prefs.saveLast": "Última carpeta usada",
  "prefs.choose": "Elegir…",
  "prefs.resetSave": "Usar la última carpeta usada",
  "prefs.language": "Idioma",
  "prefs.followSystem": "Igual que el sistema",
  "prefs.about": "Acerca de",
  "prefs.general": "General",
  "prefs.launchAtLogin": "Abrir al iniciar sesión",
  "prefs.launchFailed": "No se pudo cambiar Abrir al iniciar sesión: ",
  "prefs.launchNeedsApproval": "Permite zrop en Ajustes del Sistema › General › Ítems de inicio.",
};

const DICTS: Record<Lang, Dict> = { "zh-Hans": zhHans, "zh-Hant": zhHant, en, fi, es };
const HTML_LANG: Record<Lang, string> = { "zh-Hans": "zh-CN", "zh-Hant": "zh-TW", en: "en", fi: "fi", es: "es" };

let lang: Lang = "en";

export function currentLang(): Lang {
  return lang;
}

/** The string for `key` in the current language, with {name} filled in. */
export function t(key: Key, vars: Record<string, string> = {}): string {
  return DICTS[lang][key].replace(/\{(\w+)\}/g, (_, name: string) => vars[name] ?? "");
}

/** Fill every [data-i18n] (text), [data-i18n-title] and [data-i18n-aria]
 *  element under `root`. */
export function applyDom(root: ParentNode = document): void {
  document.documentElement.lang = HTML_LANG[lang];
  for (const el of root.querySelectorAll<HTMLElement>("[data-i18n]")) el.textContent = t(el.dataset.i18n as Key);
  for (const el of root.querySelectorAll<HTMLElement>("[data-i18n-title]")) el.title = t(el.dataset.i18nTitle as Key);
  for (const el of root.querySelectorAll<HTMLElement>("[data-i18n-aria]")) {
    el.setAttribute("aria-label", t(el.dataset.i18nAria as Key));
  }
}

export interface Language {
  /** The language in use. */
  code: Lang;
  /** What Preferences has set; null follows the system. */
  setting: Lang | null;
}

/** Ask Rust which language is in use, apply it to the page, and re-apply
 *  (then call `onChange`) whenever it changes in Preferences. */
export async function initLanguage(onChange?: () => void): Promise<Language> {
  const language = await invoke<Language>("app_language");
  lang = language.code;
  applyDom();
  void listen<Lang>("language-changed", (event) => {
    lang = event.payload;
    applyDom();
    onChange?.();
  });
  return language;
}
