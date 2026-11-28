//! A program's icon for a colour screen: cut down to `n` x `n` opaque or clear pixels, one design
//! pixel each, for a slightly pixelated look. Pixels are `0xAARRGGBB` with alpha 0 or 255, row by
//! row.
use alloc::vec;
use alloc::vec::Vec;
use core::mem::{size_of, zeroed};
use core::ptr::null_mut;
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, GetObjectW, HBITMAP,
    ReleaseDC,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetIconInfo, HICON, ICONINFO};

/// A pixel is opaque when at least this much of its area is covered.
const OPAQUE: u32 = 102;

/// `icon` cut down to `n` x `n`.
pub fn from_hicon(icon: HICON, n: usize) -> Option<Vec<u32>> {
    pixels(icon).map(|(w, h, px)| shrink(w, h, &px, n))
}

/// A 32-bit bitmap with alpha (a shell image) cut down to `n` x `n`.
pub fn from_hbitmap(bm: HBITMAP, n: usize) -> Option<Vec<u32>> {
    let (w, h) = size(bm)?;
    bits(bm, w, h).map(|px| shrink(w, h, &px, n))
}

/// An icon's colour pixels, `0xAARRGGBB` straight, top row first, with its width and height.
/// An icon without alpha takes it from its mask.
fn pixels(icon: HICON) -> Option<(usize, usize, Vec<u32>)> {
    let mut ii: ICONINFO = unsafe { zeroed() };
    if unsafe { GetIconInfo(icon, &mut ii) } == 0 {
        return None;
    }
    let out = (|| {
        if ii.hbmColor.is_null() {
            return None;
        }
        let (w, h) = size(ii.hbmColor)?;
        let mut px = bits(ii.hbmColor, w, h)?;
        if px.iter().all(|p| p >> 24 == 0) {
            // the mask is white where the icon is clear
            let mask = bits(ii.hbmMask, w, h)?;
            for (p, m) in px.iter_mut().zip(mask) {
                *p = (*p & 0xff_ffff) | if m & 0xff_ffff == 0 { 0xff00_0000 } else { 0 };
            }
        }
        Some((w, h, px))
    })();
    unsafe {
        DeleteObject(ii.hbmColor);
        DeleteObject(ii.hbmMask);
    }
    out
}

fn size(bm: HBITMAP) -> Option<(usize, usize)> {
    let mut b: BITMAP = unsafe { zeroed() };
    let n = unsafe { GetObjectW(bm, size_of::<BITMAP>() as i32, (&mut b as *mut BITMAP).cast()) };
    (n != 0 && b.bmWidth > 0 && b.bmHeight > 0).then_some((b.bmWidth as usize, b.bmHeight as usize))
}

/// The first `h` rows of `bm` as 32-bit pixels, top row first.
fn bits(bm: HBITMAP, w: usize, h: usize) -> Option<Vec<u32>> {
    if bm.is_null() {
        return None;
    }
    let mut bi: BITMAPINFO = unsafe { zeroed() };
    bi.bmiHeader = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: w as i32,
        biHeight: -(h as i32),
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB,
        ..unsafe { zeroed() }
    };
    let mut px = vec![0u32; w * h];
    let dc = unsafe { GetDC(null_mut()) };
    let n = unsafe { GetDIBits(dc, bm, 0, h as u32, px.as_mut_ptr().cast(), &mut bi, DIB_RGB_COLORS) };
    unsafe { ReleaseDC(null_mut(), dc) };
    (n == h as i32).then_some(px)
}

/// `w` x `h` pixels down to `n` x `n`: each the average colour of its area, weighted by alpha,
/// and opaque when enough of the area is covered.
fn shrink(w: usize, h: usize, px: &[u32], n: usize) -> Vec<u32> {
    let mut sum = vec![[0u32; 5]; n * n];
    for y in 0..h {
        for x in 0..w {
            let p = px[y * w + x];
            let a = p >> 24;
            let s = &mut sum[(y * n / h) * n + x * n / w];
            s[0] += a;
            s[1] += ((p >> 16) & 255) * a;
            s[2] += ((p >> 8) & 255) * a;
            s[3] += (p & 255) * a;
            s[4] += 1;
        }
    }
    let mut out = vec![0u32; n * n];
    for (o, s) in out.iter_mut().zip(sum) {
        if s[4] > 0 && s[0] >= OPAQUE * s[4] {
            *o = 0xff00_0000 | (s[1] / s[0]) << 16 | (s[2] / s[0]) << 8 | s[3] / s[0];
        }
    }
    out
}
