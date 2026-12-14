mod about;
mod capture;
mod i18n;
mod output;
mod panel;
mod prefs;
mod region;
mod settings;
mod shortcut;
mod toast;
mod tray_icon;

use std::time::Duration;

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, RunEvent};

const MENU_REGION: &str = "capture-region";
const MENU_ABOUT: &str = "about";
const MENU_PREFS: &str = "preferences";
const MENU_QUIT: &str = "quit";

/// How long to wait after a menu click before capturing, so the closing
/// menu is not in the shot.
const MENU_CLOSE_DELAY: Duration = Duration::from_millis(250);

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    // macOS uses the native save panel directly (output/save_dialog/macos.rs).
    #[cfg(not(target_os = "macos"))]
    let builder = builder.plugin(tauri_plugin_dialog::init());
    // Open at login (Preferences). On macOS a LaunchAgent,
    // ~/Library/LaunchAgents/com.koticatlab.zrop.plist, which needs no
    // permission prompt.
    let builder = builder.plugin(
        tauri_plugin_autostart::Builder::new()
            .app_name("com.koticatlab.zrop")
            .build(),
    );
    let app = builder
        .manage(region::Pending::default())
        .manage(toast::Current::default())
        .register_uri_scheme_protocol(region::FRAME_SCHEME, |ctx, request| {
            region::serve_frame(ctx.app_handle(), ctx.webview_label(), &request)
        })
        .invoke_handler(tauri::generate_handler![
            region::region_frame,
            region::region_ready,
            region::region_claim,
            region::region_lock,
            region::region_pixel_rect,
            region::region_window,
            region::region_unlock,
            region::region_set_layer,
            region::region_finish,
            region::region_cancel,
            about::app_about,
            about::app_open_about,
            prefs::prefs_get,
            i18n::app_language,
            i18n::prefs_set_language,
            prefs::prefs_set_shortcut,
            prefs::prefs_pause_shortcuts,
            prefs::prefs_choose_save_dir,
            prefs::prefs_reset_save_dir,
            prefs::prefs_set_launch_at_login,
            toast::toast_content,
            toast::toast_ready,
            toast::toast_close,
            toast::toast_reveal,
            toast::toast_open_privacy,
        ])
        .setup(|app| {
            // A menu bar app: no Dock icon, no app menu.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            // Shortcuts first: the tray menu shows them.
            shortcut::install(app.handle())?;
            build_tray(app.handle())?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building zrop");

    app.run(|_app, event| {
        // The app lives in the menu bar; closing its last window must not quit it.
        if let RunEvent::ExitRequested {
            code: None, api, ..
        } = event
        {
            api.prevent_exit();
        }
    });
}

/// The tray menu, with each capture's current shortcut shown beside it.
fn tray_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let bindings = shortcut::current(app);
    let accel = |s: Option<tauri_plugin_global_shortcut::Shortcut>| s.map(|s| s.into_string());
    // The shortcut is only shown next to the item; if the menu cannot
    // display it, show the item without it rather than failing.
    let item = |id: &str, text: &str, accelerator: Option<String>| {
        MenuItem::with_id(app, id, text, true, accelerator.as_deref())
            .or_else(|_| MenuItem::with_id(app, id, text, true, None::<&str>))
    };
    let lang = i18n::current(app);
    let t = |key| i18n::text(lang, key);
    let region = item(
        MENU_REGION,
        t(i18n::Text::MenuRegion),
        accel(bindings.capture),
    )?;
    let prefs = MenuItem::with_id(
        app,
        MENU_PREFS,
        t(i18n::Text::MenuPrefs),
        true,
        Some("CmdOrCtrl+,"),
    )?;
    let quit = MenuItem::with_id(app, MENU_QUIT, t(i18n::Text::MenuQuit), true, None::<&str>)?;
    // "关于 zrop 1.0": the version people see, right in the menu.
    let about_text = format!("{} {}", t(i18n::Text::MenuAbout), about::version(app));
    let about = MenuItem::with_id(app, MENU_ABOUT, about_text, true, None::<&str>)?;
    Menu::with_items(
        app,
        &[
            &region,
            &PredefinedMenuItem::separator(app)?,
            &prefs,
            &PredefinedMenuItem::separator(app)?,
            &about,
            &quit,
        ],
    )
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    TrayIconBuilder::with_id("zrop")
        .icon(Image::new_owned(
            tray_icon::pixels(),
            tray_icon::SIZE,
            tray_icon::SIZE,
        ))
        .icon_as_template(true)
        .tooltip("zrop")
        .menu(&tray_menu(app)?)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id().as_ref() {
            MENU_REGION => start_capture(app.clone(), MENU_CLOSE_DELAY),
            MENU_ABOUT => about::open(app),
            MENU_PREFS => prefs::open(app),
            MENU_QUIT => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}

/// Rebuild the tray menu, after its shortcuts (or language) change.
pub(crate) fn refresh_tray_menu(app: &AppHandle) {
    let (Some(tray), Ok(menu)) = (app.tray_by_id("zrop"), tray_menu(app)) else {
        return;
    };
    let _ = tray.set_menu(Some(menu));
}

/// Open the capture overlays after `delay`: from the tray menu, long enough
/// for the menu to close so it is not in the shot; from a shortcut, none.
pub(crate) fn start_capture(app: AppHandle, delay: Duration) {
    std::thread::spawn(move || {
        std::thread::sleep(delay);
        if let Err(err) = region::start(&app) {
            report(&app, Err(err));
        }
    });
}

/// Tell the user how a capture went: a toast on screen, plus the tray
/// tooltip and the log.
pub(crate) fn report(app: &AppHandle, result: Result<toast::Notice, String>) {
    let lang = i18n::current(app);
    let notice = result.unwrap_or_else(|message| toast::Notice::Failed { message });
    let summary = match &notice {
        toast::Notice::Saved { path, .. } => i18n::format(lang, i18n::Text::Saved, &[path]),
        toast::Notice::Copied => i18n::text(lang, i18n::Text::Copied).to_string(),
        toast::Notice::NoPermission { dir } => i18n::format(lang, i18n::Text::NoPermission, &[dir]),
        toast::Notice::Failed { message } => i18n::format(lang, i18n::Text::Failed, &[message]),
    };
    println!("zrop: {summary}");
    if let Some(tray) = app.tray_by_id("zrop") {
        let _ = tray.set_tooltip(Some(format!("zrop — {summary}")));
    }
    toast::show(app, notice);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs a display and the Screen Recording permission:
    /// `cargo test -- --ignored capture_writes_png`
    #[test]
    #[ignore]
    fn capture_writes_png() {
        let (frames, cursor_index) = capture::capture_all_monitors().expect("capture");
        let frame = &frames[cursor_index];
        assert!(frame.image.width() >= frame.width);
        let out = std::env::temp_dir().join("zrop-selftest.png");
        frame.image.save(&out).expect("save");
        println!(
            "{}x{} px, monitor {}x{} pt at ({}, {}) -> {}",
            frame.image.width(),
            frame.image.height(),
            frame.width,
            frame.height,
            frame.x,
            frame.y,
            out.display()
        );
    }
}
