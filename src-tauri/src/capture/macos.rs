use objc2_core_graphics::CGEvent;

/// Cursor position in global display coordinates (points, origin at the
/// top-left of the primary display). This is the same space xcap's
/// `Monitor::from_point` and `Monitor::x/y` use on macOS.
pub fn cursor_position() -> (i32, i32) {
    let event = CGEvent::new(None);
    let point = CGEvent::location(event.as_deref());
    (point.x.floor() as i32, point.y.floor() as i32)
}

/// Ordinary app windows on screen (layer 0), frontmost first, in global
/// display coordinates (points). The menu bar, Dock, Control Center and
/// other system layers are left out, and so are fully transparent windows
/// and zrop's own.
pub fn app_windows() -> Vec<super::WindowRect> {
    let own_pid = std::process::id() as i32;
    on_screen()
        .into_iter()
        .filter(|w| w.layer == 0 && w.pid != own_pid && w.alpha > 0.0)
        .map(|w| w.rect)
        .collect()
}

/// The menu bars (one per screen when screens have separate Spaces).
pub fn menu_bars() -> Vec<super::WindowRect> {
    /// kCGMainMenuWindowLevel.
    const MENU_BAR_LAYER: i32 = 24;
    on_screen()
        .into_iter()
        .filter(|w| w.layer == MENU_BAR_LAYER)
        .map(|w| w.rect)
        .collect()
}

struct OnScreen {
    layer: i32,
    pid: i32,
    alpha: f64,
    rect: super::WindowRect,
}

/// Every window on screen, frontmost first, from one CoreGraphics query.
fn on_screen() -> Vec<OnScreen> {
    use std::ffi::c_void;

    use objc2_core_foundation::{CFDictionary, CFNumber, CFNumberType, CFString, CGRect};
    use objc2_core_graphics::{
        CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption,
        kCGWindowAlpha, kCGWindowBounds, kCGWindowLayer, kCGWindowOwnerPID,
    };

    /// The value for `key`, or null.
    unsafe fn get(dict: &CFDictionary, key: &CFString) -> *const c_void {
        // SAFETY: a CFString is a valid CFDictionary key; the caller passes a
        // live dictionary.
        unsafe { dict.value((key as *const CFString).cast()) }
    }
    unsafe fn number<T: Default>(
        dict: &CFDictionary,
        key: &CFString,
        ty: CFNumberType,
    ) -> Option<T> {
        // SAFETY: the window-info values for these keys are CFNumbers.
        unsafe {
            let n = get(dict, key) as *const CFNumber;
            let mut out = T::default();
            (!n.is_null() && (*n).value(ty, (&mut out as *mut T).cast())).then_some(out)
        }
    }

    let options =
        CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
    let Some(list) = CGWindowListCopyWindowInfo(options, 0) else {
        return Vec::new();
    };
    let mut windows = Vec::new();
    for i in 0..list.count() {
        // SAFETY: the list holds CFDictionaries, alive while `list` is, and
        // the keys are the documented window-info keys.
        unsafe {
            let dict = list.value_at_index(i) as *const CFDictionary;
            let Some(dict) = dict.as_ref() else { continue };
            let layer: i32 = number(dict, kCGWindowLayer, CFNumberType::IntType).unwrap_or(-1);
            let pid: i32 = number(dict, kCGWindowOwnerPID, CFNumberType::IntType).unwrap_or(0);
            let alpha: f64 = number(dict, kCGWindowAlpha, CFNumberType::DoubleType).unwrap_or(1.0);
            let bounds = get(dict, kCGWindowBounds) as *const CFDictionary;
            let mut rect = CGRect::default();
            if bounds.is_null()
                || !CGRectMakeWithDictionaryRepresentation(Some(&*bounds), &mut rect)
            {
                continue;
            }
            windows.push(OnScreen {
                layer,
                pid,
                alpha,
                rect: super::WindowRect {
                    x: rect.origin.x,
                    y: rect.origin.y,
                    width: rect.size.width,
                    height: rect.size.height,
                },
            });
        }
    }
    windows
}
