//! The window's own corners follow the corner style picked in Settings → Corners.
//!
//! With CalculatorCraft's own title bar the window is transparent and the app paints
//! its outline itself (any shape and radius: round, squircle, cut…), so Windows is
//! told not to round or outline it. With the Windows title bar, Windows draws the
//! frame as usual.

use crate::settings::Settings;
use crate::shapes::{CornerShape, CornerStyle};
use std::sync::atomic::{AtomicBool, Ordering};

/// Set when OpenGL could not start: the app runs on DirectX, which can't make the
/// window transparent, so Windows rounds the corners instead (round, small or square).
pub const FALLBACK_ENV: &str = "CALCULATORCRAFT_DIRECTX";

static TRANSPARENT: AtomicBool = AtomicBool::new(true);
/// The app draws the whole window, edge included (no system frame line).
static OWN_FRAME: AtomicBool = AtomicBool::new(false);
static SUBCLASSED: AtomicBool = AtomicBool::new(false);

pub fn set_transparent(on: bool) {
    TRANSPARENT.store(on, Ordering::Relaxed);
}

/// Can the app paint the window's corners itself?
pub fn transparent() -> bool {
    TRANSPARENT.load(Ordering::Relaxed)
}

/// The largest corner a window gets (bigger looks broken on a window).
const MAX_RADIUS: f32 = 24.0;

/// The outline of the whole window.
pub fn shape(s: &Settings, maximized: bool) -> CornerStyle {
    if !s.custom_title_bar || maximized || !transparent() {
        return CornerStyle::new(CornerShape::Square, 0.0);
    }
    let c = s.corners;
    let style = match c.shape {
        // A pill-shaped window would be a circle: use big round corners instead.
        CornerShape::Pill => CornerStyle::new(CornerShape::Round, MAX_RADIUS),
        shape => CornerStyle::new(shape, c.radius.clamp(0.0, MAX_RADIUS)),
    };
    CornerStyle { corners: [true; 4], ..style }
}

/// What Windows should do with the corners: nothing (the app paints them), or round
/// them as close to the chosen style as it can.
pub fn system_corners(s: &Settings) -> u8 {
    if s.custom_title_bar && transparent() {
        return 0; // the app's own outline
    }
    if !s.custom_title_bar {
        return 4; // Windows' default
    }
    match s.corners.shape {
        CornerShape::Square => 1,
        _ if s.corners.radius <= 0.5 => 1,
        _ if s.corners.radius < 6.0 => 3,
        _ => 2,
    }
}

/// Tells Windows 11 how to round and outline the window (see `system_corners`):
/// 0 = not at all (the app draws it), 1 = square, 2 = round, 3 = small round, 4 = default.
/// Returns false while the window can't be reached yet (try again next frame).
#[cfg(windows)]
pub fn set_system_corners(frame: &eframe::Frame, mode: u8) -> bool {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DEFAULT, DWMWCP_DONOTROUND, DwmSetWindowAttribute};
    let Ok(handle) = frame.window_handle() else { return false };
    let RawWindowHandle::Win32(h) = handle.as_raw() else { return true };
    let hwnd = HWND(h.hwnd.get() as *mut core::ffi::c_void);
    use windows::Win32::Graphics::Dwm::{DWMWCP_ROUND, DWMWCP_ROUNDSMALL};
    let pref = match mode {
        0 | 1 => DWMWCP_DONOTROUND,
        2 => DWMWCP_ROUND,
        3 => DWMWCP_ROUNDSMALL,
        _ => DWMWCP_DEFAULT,
    };
    // 0xFFFFFFFE = no border (the app draws its own edge), 0xFFFFFFFF = the system's.
    let border: u32 = if mode == 0 { 0xFFFF_FFFE } else { 0xFFFF_FFFF };
    // winit leaves a 1-px frame strip at the top of borderless windows (for the system
    // shadow), which Windows paints as a dark line across the shaped corners. When the app
    // draws the edge itself, the client area takes the whole window instead.
    OWN_FRAME.store(mode == 0, Ordering::Relaxed);
    unsafe {
        use windows::Win32::UI::Shell::SetWindowSubclass;
        use windows::Win32::UI::WindowsAndMessaging::{SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos};
        if !SUBCLASSED.swap(true, Ordering::Relaxed) {
            let _ = SetWindowSubclass(hwnd, Some(frame_proc), 0xCC, 0);
        }
        // Make Windows ask for the frame size again.
        let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
    unsafe {
        // Windows 10 doesn't know these attributes: errors there are fine.
        let a = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &pref as *const _ as *const _, std::mem::size_of_val(&pref) as u32);
        let b = DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &border as *const _ as *const _, 4);
        if cfg!(debug_assertions) {
            eprintln!("window corners: mode {mode}, corner preference {a:?}, border {b:?}");
        }
    }
    true
}

/// Sees the window's messages before winit: the frame size (WM_NCCALCSIZE) is zero when the
/// app draws the edge itself and the window isn't maximized (winit fits a maximized
/// window to the screen's work area, so that stays with winit).
#[cfg(windows)]
unsafe extern "system" fn frame_proc(
    hwnd: windows::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
    _id: usize,
    _data: usize,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::Shell::DefSubclassProc;
    use windows::Win32::UI::WindowsAndMessaging::{IsZoomed, WM_NCCALCSIZE};
    if msg == WM_NCCALCSIZE && wparam.0 != 0 && OWN_FRAME.load(Ordering::Relaxed) && !unsafe { IsZoomed(hwnd) }.as_bool() {
        return windows::Win32::Foundation::LRESULT(0);
    }
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

#[cfg(not(windows))]
pub fn set_system_corners(_frame: &eframe::Frame, _mode: u8) -> bool {
    true
}
