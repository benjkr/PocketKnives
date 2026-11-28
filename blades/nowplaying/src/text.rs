//! Text the 3x5 pixel font can't draw (Japanese, accents, punctuation it lacks) on the dot
//! matrix: GDI draws it in MS Gothic, whose own bitmap glyphs have one-pixel strokes, with
//! Windows' font linking for scripts MS Gothic lacks, unsmoothed; each glyph pixel is a dot.
use alloc::vec::Vec;
use core::ptr::null_mut;
use pk::wide::to_wide;
use pk_lcd::lcd::{Bitmap, LIT};
use windows_sys::Win32::Foundation::SIZE;
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLIP_DEFAULT_PRECIS, CreateCompatibleDC, CreateDIBSection, CreateFontW, DEFAULT_CHARSET,
    DEFAULT_PITCH, DIB_RGB_COLORS, DeleteDC, DeleteObject, FW_NORMAL, GetTextExtentPoint32W, HDC, HGDIOBJ, NONANTIALIASED_QUALITY,
    OUT_DEFAULT_PRECIS, SelectObject, SetBkMode, SetTextAlign, SetTextColor, TA_BASELINE, TRANSPARENT, TextOutW,
};

/// The cut mark's room: two dots on the baseline after the last glyph that fits.
const CUT: usize = 4;

/// `s` at `px` pixels a line, its baseline on row `px - 1` of a bitmap `px + 3` rows tall, at most
/// `max_w` dots wide; text too long is cut with two dots.
pub fn glyphs(s: &str, px: i32, max_w: usize) -> Bitmap {
    let (h, base) = ((px + 3) as usize, px - 1);
    let face = to_wide("MS Gothic");
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        let font = CreateFontW(
            -px,
            0,
            0,
            0,
            FW_NORMAL as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            NONANTIALIASED_QUALITY as u32,
            DEFAULT_PITCH as u32,
            face.as_ptr(),
        );
        let old_font = SelectObject(dc, font as HGDIOBJ);
        let chars: Vec<char> = s.chars().collect();
        let mut n = chars.len();
        let mut w = width(dc, &chars[..n]);
        let cut = w > max_w;
        while n > 1 && w > max_w.saturating_sub(CUT) && cut {
            n -= 1;
            while n > 1 && chars[n - 1] == ' ' {
                n -= 1;
            }
            w = width(dc, &chars[..n]);
        }
        let out_w = w.max(1) + if cut { CUT } else { 0 };
        let mut b = Bitmap::new(out_w, h);
        let bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: core::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w.max(1) as i32,
                biHeight: -(h as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..core::mem::zeroed()
            },
            ..core::mem::zeroed()
        };
        let mut bits = null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if !bmp.is_null() {
            let old_bmp = SelectObject(dc, bmp as HGDIOBJ);
            SetTextColor(dc, 0x00ff_ffff);
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextAlign(dc, TA_BASELINE);
            let text: Vec<u16> = chars[..n].iter().collect::<alloc::string::String>().encode_utf16().collect();
            TextOutW(dc, 0, base, text.as_ptr(), text.len() as i32);
            let px32 = core::slice::from_raw_parts(bits as *const u32, w.max(1) * h);
            for y in 0..h {
                for x in 0..w {
                    if px32[y * w.max(1) + x] & 0x80 != 0 {
                        b.ps(x as i32, y as i32, LIT);
                    }
                }
            }
            SelectObject(dc, old_bmp);
            DeleteObject(bmp as HGDIOBJ);
        }
        if cut {
            b.ps(w as i32 + 1, base, LIT);
            b.ps(w as i32 + 3, base, LIT);
        }
        SelectObject(dc, old_font);
        DeleteObject(font as HGDIOBJ);
        DeleteDC(dc);
        b
    }
}

/// The drawn width of `chars` in the font selected into `dc`.
fn width(dc: HDC, chars: &[char]) -> usize {
    let text: Vec<u16> = chars.iter().collect::<alloc::string::String>().encode_utf16().collect();
    let mut size = SIZE { cx: 0, cy: 0 };
    unsafe { GetTextExtentPoint32W(dc, text.as_ptr(), text.len() as i32, &mut size) };
    size.cx.max(0) as usize
}
