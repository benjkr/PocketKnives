//! For a blade that sits in the taskbar: whether a full-screen window covers it.
use core::ffi::c_void;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetShellWindow, GetWindowRect, IsIconic, IsWindowVisible,
};

/// True when the foreground window is visible, uncloaked and covers the whole monitor `tray` is
/// on, as the taskbar hides for. The desktop's and the taskbars' own windows and `own` (the
/// blade's window) don't count. The shell's `ABN_FULLSCREENAPP` can't stand in for this: it
/// doesn't say which monitor the full-screen window is on.
pub fn is_fullscreen(tray: HWND, own: HWND) -> bool {
    let fg = unsafe { GetForegroundWindow() };
    if fg.is_null() || fg == tray || fg == own || fg == unsafe { GetShellWindow() } {
        return false;
    }
    if unsafe { IsWindowVisible(fg) == 0 || IsIconic(fg) != 0 } {
        return false;
    }
    let mut cloaked = 0u32;
    if unsafe { DwmGetWindowAttribute(fg, DWMWA_CLOAKED as u32, &mut cloaked as *mut u32 as *mut c_void, 4) } >= 0 && cloaked != 0 {
        return false;
    }
    if is_shell_desktop_or_tray(fg) {
        return false;
    }
    let mut fg_rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    if unsafe { GetWindowRect(fg, &mut fg_rc) } == 0 {
        return false;
    }
    let mon = unsafe { MonitorFromWindow(tray, MONITOR_DEFAULTTONEAREST) };
    if mon.is_null() {
        return false;
    }
    let mut mi = MONITORINFO { cbSize: core::mem::size_of::<MONITORINFO>() as u32, ..unsafe { core::mem::zeroed() } };
    if unsafe { GetMonitorInfoW(mon, &mut mi) } == 0 {
        return false;
    }
    fg_rc.left <= mi.rcMonitor.left
        && fg_rc.top <= mi.rcMonitor.top
        && fg_rc.right >= mi.rcMonitor.right
        && fg_rc.bottom >= mi.rcMonitor.bottom
}

fn is_shell_desktop_or_tray(hwnd: HWND) -> bool {
    let mut buf = [0u16; 32];
    let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if len <= 0 {
        return false;
    }
    let name = &buf[..len as usize];
    eq_ascii(name, b"Progman")
        || eq_ascii(name, b"WorkerW")
        || eq_ascii(name, b"Shell_TrayWnd")
        || eq_ascii(name, b"Shell_SecondaryTrayWnd")
}

fn eq_ascii(wide: &[u16], ascii: &[u8]) -> bool {
    wide.len() == ascii.len() && wide.iter().zip(ascii.iter()).all(|(&w, &a)| w == a as u16)
}
