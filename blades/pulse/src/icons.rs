//! Programs' own icons for the list's colour screen: the icon in the program's file, cut down to
//! [`SIZE`] x [`SIZE`] opaque or clear pixels, one panel design pixel each, for a slightly pixelated look
//! (`pk_lcd::icon` cuts them down).
use crate::procs::Proc;
use alloc::vec;
use alloc::vec::Vec;
use core::ptr::null_mut;
use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows_sys::Win32::UI::Shell::SHDefExtractIconW;
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};

/// An icon's pixels a side.
pub const SIZE: usize = 12;
/// Row by row, `0xAARRGGBB` with alpha 0 or 255.
pub type Icon = [u32; SIZE * SIZE];

/// The size the icon is read at before it's cut down: four pixels to each of its own.
const READ: u32 = 48;

/// The icons of `rows`' programs, found among `procs` by name; none for a program that isn't
/// there, whose file can't be read (protected and system processes) or that has no icon.
pub fn for_rows(rows: &[alloc::string::String], procs: &[Proc]) -> Vec<Option<Icon>> {
    rows.iter().map(|n| procs.iter().find(|p| p.name.eq_ignore_ascii_case(n)).and_then(|p| of_pid(p.pid))).collect()
}

/// The icon of process `pid`'s program file.
pub fn of_pid(pid: u32) -> Option<Icon> {
    if pid == 0 {
        return None;
    }
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if h.is_null() {
        return None;
    }
    let mut path = vec![0u16; 1024];
    let mut n = path.len() as u32 - 1;
    let ok = unsafe { QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, path.as_mut_ptr(), &mut n) };
    unsafe { CloseHandle(h) };
    if ok == 0 {
        return None;
    }
    path.truncate(n as usize);
    path.push(0);
    let mut icon: HICON = null_mut();
    let hr = unsafe { SHDefExtractIconW(path.as_ptr(), 0, 0, &mut icon, null_mut(), READ) };
    if hr != 0 || icon.is_null() {
        return None;
    }
    let out = pk_lcd::icon::from_hicon(icon, SIZE).and_then(|px| px.try_into().ok());
    unsafe { DestroyIcon(icon) };
    out
}
