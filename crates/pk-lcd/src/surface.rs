//! A layered window's pixels: a DIB section a canvas is copied into, then shown with
//! `UpdateLayeredWindow` (premultiplied alpha, so clear pixels let clicks through).
use crate::raster::Canvas;
use core::ptr::null_mut;
use windows_sys::Win32::Foundation::{HWND, POINT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
    DeleteDC, DeleteObject, HBITMAP, HDC, HGDIOBJ, SelectObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};

/// A layered window's pixels.
pub struct Surface {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    w: usize,
    h: usize,
}

impl Surface {
    pub fn new(w: usize, h: usize) -> Surface {
        let bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: core::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..unsafe { core::mem::zeroed() }
            },
            ..unsafe { core::mem::zeroed() }
        };
        let dc = unsafe { CreateCompatibleDC(null_mut()) };
        let mut bits = null_mut();
        let bmp = unsafe { CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0) };
        let old = unsafe { SelectObject(dc, bmp as HGDIOBJ) };
        Surface { dc, bmp, old, bits: bits as *mut u8, w, h }
    }

    /// Shows `c` (the surface's size) in `hwnd` at (x, y) on the screen.
    pub fn show(&self, hwnd: HWND, c: &Canvas, x: i32, y: i32) {
        if self.bits.is_null() || c.w != self.w || c.h != self.h {
            return;
        }
        unsafe { core::ptr::copy_nonoverlapping(c.px.as_ptr() as *const u8, self.bits, c.px.len() * 4) };
        let pos = POINT { x, y };
        let size = SIZE { cx: self.w as i32, cy: self.h as i32 };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        unsafe { UpdateLayeredWindow(hwnd, null_mut(), &pos, &size, self.dc, &src, 0, &blend, ULW_ALPHA) };
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp as HGDIOBJ);
            DeleteDC(self.dc);
        }
    }
}

