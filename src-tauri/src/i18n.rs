//! Interface language: which one is in use, and the strings Rust shows
//! (tray menu, save panel, messages it builds). The pages have their own
//! dictionary in `src/i18n.ts`; both follow the language decided here.

use serde::Serialize;
use tauri::{AppHandle, Emitter};

/// Sent to every page when the language changes, so it re-renders.
pub const LANGUAGE_CHANGED: &str = "language-changed";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    ZhHans,
    ZhHant,
    En,
    Fi,
    Es,
}

impl Lang {
    pub const ALL: [Lang; 5] = [Lang::ZhHans, Lang::ZhHant, Lang::En, Lang::Fi, Lang::Es];

    pub fn code(self) -> &'static str {
        match self {
            Lang::ZhHans => "zh-Hans",
            Lang::ZhHant => "zh-Hant",
            Lang::En => "en",
            Lang::Fi => "fi",
            Lang::Es => "es",
        }
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        Lang::ALL.into_iter().find(|l| l.code() == code)
    }

    /// The closest supported language for a locale such as "zh-CN",
    /// "zh-Hant-TW", "fi_FI" or "es-419"; English when none fits.
    pub fn for_locale(locale: &str) -> Lang {
        let locale = locale.replace('_', "-").to_ascii_lowercase();
        let mut parts = locale.split('-');
        match parts.next().unwrap_or("") {
            "zh" => {
                let rest: Vec<&str> = parts.collect();
                let traditional = rest
                    .iter()
                    .any(|p| matches!(*p, "hant" | "tw" | "hk" | "mo"));
                if traditional {
                    Lang::ZhHant
                } else {
                    Lang::ZhHans
                }
            }
            "fi" => Lang::Fi,
            "es" => Lang::Es,
            _ => Lang::En,
        }
    }
}

/// The language chosen in Preferences, or the system's.
pub fn current(app: &AppHandle) -> Lang {
    resolve(crate::settings::load(app).language.as_deref())
}

fn resolve(setting: Option<&str>) -> Lang {
    setting
        .and_then(Lang::from_code)
        .unwrap_or_else(|| Lang::for_locale(&sys_locale::get_locale().unwrap_or_default()))
}

/// A string Rust shows to the user.
#[derive(Debug, Clone, Copy)]
pub enum Text {
    MenuFullScreen,
    MenuRegion,
    MenuAbout,
    AboutTitle,
    MenuPrefs,
    MenuQuit,
    PrefsTitle,
    SavePanel,
    /// The save dialog's file type (the dialog plugin; macOS uses its own
    /// panel, which names the type itself).
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    PngImage,
    /// "{}" is the error.
    CannotOpenOverlay,
    /// "{}" is the error.
    CannotOpenPrefs,
    /// "{}" is the error.
    CannotOpenAbout,
    /// "{}" the shortcut, then the error.
    ShortcutUnavailable,
    /// "{}" the path, then the error.
    CannotWrite,
    /// Tray tooltip: "{}" is the path.
    Saved,
    Copied,
    /// Tray tooltip: "{}" is the folder.
    NoPermission,
    /// Tray tooltip: "{}" is the error.
    Failed,
    /// The folder picker's message (Preferences › default save location).
    ChooseSaveFolder,
    /// The folder picker's confirm button.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    ChooseButton,
}

pub fn text(lang: Lang, key: Text) -> &'static str {
    use Lang::*;
    use Text::*;
    match (key, lang) {
        (MenuFullScreen, ZhHans) => "截取全屏",
        (MenuFullScreen, ZhHant) => "擷取全螢幕",
        (MenuFullScreen, En) => "Capture Full Screen",
        (MenuFullScreen, Fi) => "Kaappaa koko näyttö",
        (MenuFullScreen, Es) => "Capturar pantalla completa",

        (MenuRegion, ZhHans) => "框选截屏",
        (MenuRegion, ZhHant) => "框選截圖",
        (MenuRegion, En) => "Capture Area",
        (MenuRegion, Fi) => "Kaappaa alue",
        (MenuRegion, Es) => "Capturar área",

        (MenuAbout, ZhHans) | (AboutTitle, ZhHans) => "关于 zrop",
        (MenuAbout, ZhHant) | (AboutTitle, ZhHant) => "關於 zrop",
        (MenuAbout, En) | (AboutTitle, En) => "About zrop",
        (MenuAbout, Fi) | (AboutTitle, Fi) => "Tietoja: zrop",
        (MenuAbout, Es) | (AboutTitle, Es) => "Acerca de zrop",

        (MenuPrefs, ZhHans) => "首选项…",
        (MenuPrefs, ZhHant) => "偏好設定…",
        (MenuPrefs, En) => "Preferences…",
        (MenuPrefs, Fi) => "Asetukset…",
        (MenuPrefs, Es) => "Preferencias…",

        (MenuQuit, ZhHans) => "退出 zrop",
        (MenuQuit, ZhHant) => "結束 zrop",
        (MenuQuit, En) => "Quit zrop",
        (MenuQuit, Fi) => "Lopeta zrop",
        (MenuQuit, Es) => "Salir de zrop",

        (PrefsTitle, ZhHans) => "首选项",
        (PrefsTitle, ZhHant) => "偏好設定",
        (PrefsTitle, En) => "Preferences",
        (PrefsTitle, Fi) => "Asetukset",
        (PrefsTitle, Es) => "Preferencias",

        (SavePanel, ZhHans) => "保存截图",
        (SavePanel, ZhHant) => "儲存截圖",
        (SavePanel, En) => "Save Screenshot",
        (SavePanel, Fi) => "Tallenna kuvakaappaus",
        (SavePanel, Es) => "Guardar captura",

        (PngImage, ZhHans) => "PNG 图片",
        (PngImage, ZhHant) => "PNG 影像",
        (PngImage, En) => "PNG image",
        (PngImage, Fi) => "PNG-kuva",
        (PngImage, Es) => "Imagen PNG",

        (CannotOpenOverlay, ZhHans) => "无法打开选区窗口：{}",
        (CannotOpenOverlay, ZhHant) => "無法開啟選取視窗：{}",
        (CannotOpenOverlay, En) => "Can't open the selection window: {}",
        (CannotOpenOverlay, Fi) => "Valintaikkunaa ei voi avata: {}",
        (CannotOpenOverlay, Es) => "No se puede abrir la ventana de selección: {}",

        (CannotOpenPrefs, ZhHans) => "无法打开首选项：{}",
        (CannotOpenPrefs, ZhHant) => "無法開啟偏好設定：{}",
        (CannotOpenPrefs, En) => "Can't open Preferences: {}",
        (CannotOpenPrefs, Fi) => "Asetuksia ei voi avata: {}",
        (CannotOpenPrefs, Es) => "No se pueden abrir las Preferencias: {}",

        (CannotOpenAbout, ZhHans) => "无法打开「关于」窗口：{}",
        (CannotOpenAbout, ZhHant) => "無法開啟「關於」視窗：{}",
        (CannotOpenAbout, En) => "Can't open the About window: {}",
        (CannotOpenAbout, Fi) => "Tietoja-ikkunaa ei voi avata: {}",
        (CannotOpenAbout, Es) => "No se puede abrir la ventana Acerca de: {}",

        (ShortcutUnavailable, ZhHans) => "快捷键 {} 注册失败（可能已被其他应用占用）：{}",
        (ShortcutUnavailable, ZhHant) => "快速鍵 {} 註冊失敗（可能已被其他應用程式佔用）：{}",
        (ShortcutUnavailable, En) => {
            "Couldn't register the shortcut {} (another app may be using it): {}"
        }
        (ShortcutUnavailable, Fi) => {
            "Pikanäppäintä {} ei voitu ottaa käyttöön (jokin muu sovellus voi käyttää sitä): {}"
        }
        (ShortcutUnavailable, Es) => {
            "No se pudo registrar el atajo {} (puede que otra app lo use): {}"
        }

        (CannotWrite, ZhHans) => "无法写入 {}：{}",
        (CannotWrite, ZhHant) => "無法寫入 {}：{}",
        (CannotWrite, En) => "Can't write {}: {}",
        (CannotWrite, Fi) => "Tiedostoa {} ei voi kirjoittaa: {}",
        (CannotWrite, Es) => "No se puede escribir {}: {}",

        (Saved, ZhHans) => "已保存 {}",
        (Saved, ZhHant) => "已儲存 {}",
        (Saved, En) => "Saved {}",
        (Saved, Fi) => "Tallennettu {}",
        (Saved, Es) => "Guardado {}",

        (Copied, ZhHans) => "已复制到剪贴板",
        (Copied, ZhHant) => "已拷貝到剪貼簿",
        (Copied, En) => "Copied to clipboard",
        (Copied, Fi) => "Kopioitu leikepöydälle",
        (Copied, Es) => "Copiado al portapapeles",

        (NoPermission, ZhHans) => "没有写入 {} 的权限",
        (NoPermission, ZhHant) => "沒有寫入 {} 的權限",
        (NoPermission, En) => "No permission to write to {}",
        (NoPermission, Fi) => "Ei oikeutta kirjoittaa kohteeseen {}",
        (NoPermission, Es) => "Sin permiso para escribir en {}",

        (Failed, ZhHans) => "截屏失败：{}",
        (Failed, ZhHant) => "截圖失敗：{}",
        (Failed, En) => "Screenshot failed: {}",
        (Failed, Fi) => "Kuvakaappaus epäonnistui: {}",
        (Failed, Es) => "Error en la captura: {}",

        (ChooseSaveFolder, ZhHans) => "选择截图的默认保存位置",
        (ChooseSaveFolder, ZhHant) => "選擇截圖的預設儲存位置",
        (ChooseSaveFolder, En) => "Choose where screenshots are saved by default",
        (ChooseSaveFolder, Fi) => "Valitse kuvakaappausten oletustallennuspaikka",
        (ChooseSaveFolder, Es) => "Elige dónde se guardan las capturas por defecto",

        (ChooseButton, ZhHans) => "选择",
        (ChooseButton, ZhHant) => "選擇",
        (ChooseButton, En) => "Choose",
        (ChooseButton, Fi) => "Valitse",
        (ChooseButton, Es) => "Elegir",
    }
}

/// `text` with each "{}" replaced by the next argument.
pub fn format(lang: Lang, key: Text, args: &[&str]) -> String {
    let mut out = String::new();
    let mut args = args.iter();
    let mut parts = text(lang, key).split("{}").peekable();
    while let Some(part) = parts.next() {
        out.push_str(part);
        if parts.peek().is_some() {
            out.push_str(args.next().copied().unwrap_or(""));
        }
    }
    out
}

/// What the pages need: the language in use, and what Preferences has set
/// (`None` = follow the system).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Language {
    pub code: &'static str,
    pub setting: Option<String>,
}

#[tauri::command]
pub fn app_language(app: AppHandle) -> Language {
    let setting = crate::settings::load(&app).language;
    Language {
        code: resolve(setting.as_deref()).code(),
        setting,
    }
}

/// Choose the interface language (`None` follows the system). Applies at
/// once: the tray menu and every open page switch.
#[tauri::command]
pub fn prefs_set_language(app: AppHandle, language: Option<String>) -> Result<Language, String> {
    if let Some(code) = &language
        && Lang::from_code(code).is_none()
    {
        return Err(format!("unknown language {code}"));
    }
    let mut prefs = crate::settings::load(&app);
    prefs.language = language;
    crate::settings::store(&app, &prefs)?;
    crate::refresh_tray_menu(&app);
    crate::prefs::retitle(&app);
    crate::about::retitle(&app);
    let now = app_language(app.clone());
    let _ = app.emit(LANGUAGE_CHANGED, now.code);
    Ok(now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locales_map_to_the_closest_language() {
        assert_eq!(Lang::for_locale("zh-CN"), Lang::ZhHans);
        assert_eq!(Lang::for_locale("zh-Hans-CN"), Lang::ZhHans);
        assert_eq!(Lang::for_locale("zh"), Lang::ZhHans);
        assert_eq!(Lang::for_locale("zh-TW"), Lang::ZhHant);
        assert_eq!(Lang::for_locale("zh_HK"), Lang::ZhHant);
        assert_eq!(Lang::for_locale("zh-Hant-MO"), Lang::ZhHant);
        assert_eq!(Lang::for_locale("fi-FI"), Lang::Fi);
        assert_eq!(Lang::for_locale("es-419"), Lang::Es);
        assert_eq!(Lang::for_locale("en-GB"), Lang::En);
        assert_eq!(Lang::for_locale("de-DE"), Lang::En);
        assert_eq!(Lang::for_locale(""), Lang::En);
    }

    #[test]
    fn a_chosen_language_wins_over_the_system() {
        assert_eq!(resolve(Some("fi")), Lang::Fi);
        // An unknown saved value falls back to the system language.
        assert_eq!(resolve(Some("xx")), resolve(None));
    }

    #[test]
    fn codes_round_trip() {
        for lang in Lang::ALL {
            assert_eq!(Lang::from_code(lang.code()), Some(lang));
        }
    }

    #[test]
    fn every_language_fills_every_placeholder() {
        for lang in Lang::ALL {
            let s = format(lang, Text::ShortcutUnavailable, &["⌘1", "busy"]);
            assert!(
                s.contains("⌘1") && s.contains("busy") && !s.contains("{}"),
                "{s}"
            );
            assert!(!format(lang, Text::Failed, &["x"]).contains("{}"));
        }
    }
}
