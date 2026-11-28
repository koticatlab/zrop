mod capture;
mod output;
mod region;
mod settings;
mod shortcut;
mod toast;

use std::time::Duration;

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, RunEvent};

const MENU_FULLSCREEN: &str = "capture-fullscreen";
const MENU_REGION: &str = "capture-region";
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
            region::region_set_layer,
            region::region_finish,
            region::region_cancel,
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

            build_tray(app.handle())?;
            shortcut::install(app.handle())?;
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

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let fullscreen = MenuItem::with_id(app, MENU_FULLSCREEN, "截取全屏", true, None::<&str>)?;
    let region = MenuItem::with_id(
        app,
        MENU_REGION,
        "框选截屏",
        true,
        Some(shortcut::REGION_ACCELERATOR),
    )?;
    let quit = MenuItem::with_id(app, MENU_QUIT, "退出 zrop", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &fullscreen,
            &region,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;

    let (rgba, size) = tray_icon_pixels();
    TrayIconBuilder::with_id("zrop")
        .icon(Image::new_owned(rgba, size, size))
        .icon_as_template(true)
        .tooltip("zrop")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id().as_ref() {
            MENU_FULLSCREEN => start_capture(app.clone(), region::Mode::Screen, MENU_CLOSE_DELAY),
            MENU_REGION => start_capture(app.clone(), region::Mode::Region, MENU_CLOSE_DELAY),
            MENU_QUIT => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}

/// Open the capture overlays after `delay`: from the tray menu, long enough
/// for the menu to close so it is not in the shot; from a shortcut, none.
pub(crate) fn start_capture(app: AppHandle, mode: region::Mode, delay: Duration) {
    std::thread::spawn(move || {
        std::thread::sleep(delay);
        if let Err(err) = region::start(&app, mode) {
            report(&app, Err(err));
        }
    });
}

/// Tell the user how a capture went: a toast on screen, plus the tray
/// tooltip and the log.
pub(crate) fn report(app: &AppHandle, result: Result<toast::Notice, String>) {
    let notice = result.unwrap_or_else(|message| toast::Notice::Failed { message });
    let summary = match &notice {
        toast::Notice::Saved { path, .. } => format!("已保存 {path}"),
        toast::Notice::Copied => "已复制到剪贴板".to_string(),
        toast::Notice::NoPermission { dir } => format!("没有写入 {dir} 的权限"),
        toast::Notice::Failed { message } => format!("截屏失败：{message}"),
    };
    println!("zrop: {summary}");
    if let Some(tray) = app.tray_by_id("zrop") {
        let _ = tray.set_tooltip(Some(format!("zrop — {summary}")));
    }
    toast::show(app, notice);
}

/// A monochrome viewfinder glyph (four crop corners) drawn at 2x for the
/// 18pt menu bar slot. Used as a template image, so macOS tints it for
/// light and dark menu bars.
fn tray_icon_pixels() -> (Vec<u8>, u32) {
    const SIZE: u32 = 36;
    const INSET: u32 = 4;
    const ARM: u32 = 10;
    const STROKE: u32 = 3;
    let far = SIZE - INSET - 1;

    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    let on_corner = |x: u32, y: u32| {
        let near_x = x.abs_diff(INSET).min(x.abs_diff(far));
        let near_y = y.abs_diff(INSET).min(y.abs_diff(far));
        let in_frame = (INSET..=far).contains(&x) && (INSET..=far).contains(&y);
        let edge_x = near_x < STROKE && (x == INSET + near_x || x == far - near_x);
        let edge_y = near_y < STROKE && (y == INSET + near_y || y == far - near_y);
        in_frame && ((edge_x && near_y < ARM) || (edge_y && near_x < ARM))
    };
    // A dot in the middle, like a lens.
    let center = SIZE as f32 / 2.0 - 0.5;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dot = ((x as f32 - center).powi(2) + (y as f32 - center).powi(2)).sqrt() <= 4.0;
            if on_corner(x, y) || dot {
                let i = ((y * SIZE + x) * 4) as usize;
                rgba[i + 3] = 255;
            }
        }
    }
    (rgba, SIZE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_icon_is_square_and_drawn() {
        let (rgba, size) = tray_icon_pixels();
        assert_eq!(rgba.len(), (size * size * 4) as usize);
        let opaque = rgba.chunks(4).filter(|p| p[3] == 255).count();
        assert!(opaque > 50 && opaque < (size * size / 2) as usize);
    }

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
