//! Pulse's own glass content: the 5x7 pixel font, rate readouts and the dot-matrix graphs. The
//! seven-segment readouts and the bitmaps are `pk_lcd::lcd`'s.
pub use pk_lcd::lcd::*;
use crate::model::{BURST_KBS, HOT, Series};
use alloc::string::String;
use alloc::vec::Vec;

/// At most three characters of number and a unit index: 0..999, then 1.0..9.9 and 10..999 of the
/// next unit (K, M, G for a rate in KB/s).
pub fn fmt3(x: f32) -> (String, usize) {
    let mut x = x.max(0.0);
    let mut u = 0;
    while x >= 999.5 && u < 2 {
        x /= 1024.0;
        u += 1;
    }
    if u > 0 && x < 9.95 { (fixed1(x), u) } else { (alloc::format!("{}", libm::roundf(x).min(999.0) as u32), u) }
}

pub fn fixed1(x: f32) -> String {
    let t = libm::roundf(x.max(0.0) * 10.0) as u32;
    alloc::format!("{}.{}", t / 10, t % 10)
}

pub const KMG: [u8; 3] = [b'K', b'M', b'G'];

/// One direction of a rate readout: triangle, three digit cells, unit letter.
pub fn rate(up: bool, kbs: f32) -> Readout {
    let (text, u) = fmt3(kbs);
    readout(&text, "^88.8U", &SMALL, up, KMG[u])
}

/// The pixel font's glyphs: 5 x 7, a glyph and a column of space a character.
const GLYPH_W: usize = 5;
pub const GLYPH_H: usize = 7;
const ADVANCE: usize = GLYPH_W + 1;

/// The pixel font: seven rows of five bits per glyph, each a digit in base 32 (0-9, A-V).
fn glyph(c: u8) -> Option<&'static [u8; GLYPH_H]> {
    Some(match c {
        b'A' => b"EHHVHHH", b'B' => b"UHHUHHU", b'C' => b"EHGGGHE", b'D' => b"UHHHHHU", b'E' => b"VGGUGGV", b'F' => b"VGGUGGG",
        b'G' => b"EHGNHHF", b'H' => b"HHHVHHH", b'I' => b"E44444E", b'J' => b"72222IC", b'K' => b"HIKOKIH", b'L' => b"GGGGGGV",
        b'M' => b"HRLLHHH", b'N' => b"HHPLJHH", b'O' => b"EHHHHHE", b'P' => b"UHHUGGG", b'Q' => b"EHHHLID", b'R' => b"UHHUKIH",
        b'S' => b"FGGE11U", b'T' => b"V444444", b'U' => b"HHHHHHE", b'V' => b"HHHHHA4", b'W' => b"HHHLLLA", b'X' => b"HHA4AHH",
        b'Y' => b"HHA4444", b'Z' => b"V1248GV", b'0' => b"EHJLPHE", b'1' => b"4C4444E", b'2' => b"EH1248V", b'3' => b"V2421HE",
        b'4' => b"26AIV22", b'5' => b"VGU11HE", b'6' => b"68GUHHE", b'7' => b"V124888", b'8' => b"EHHEHHE", b'9' => b"EHHF12C",
        b'.' => b"00000CC", b'/' => b"01248G0", b':' => b"0CC0CC0", b'-' => b"000V000", b'%' => b"OP248J3", b'*' => b"04LEL40",
        // `~` stands for the rest of a name cut short.
        b'~' => b"000000L", b'_' => b"000000V", b'?' => b"EH12404", b'(' => b"2488842", b')' => b"8422248",
        _ => return None,
    })
}

/// The width of `s` in the pixel font, without the gap after its last glyph.
pub fn text_w(s: &str) -> usize {
    (s.len() * ADVANCE).saturating_sub(1)
}

/// `s` in the pixel font; `fixed`, when not 0, is the bitmap's width (for text that changes).
pub fn text(s: &str, hot: bool, fixed: usize) -> Bitmap {
    let mut b = Bitmap::new(if fixed > 0 { fixed } else { s.len() * ADVANCE }, GLYPH_H);
    for (i, c) in s.bytes().enumerate() {
        let Some(g) = glyph(c) else { continue };
        for (r, &d) in g.iter().enumerate() {
            let bits = (d as char).to_digit(32).unwrap_or(0);
            for col in 0..GLYPH_W {
                if bits >> (GLYPH_W - 1 - col) & 1 != 0 {
                    b.ps((i * ADVANCE + col) as i32, r as i32, if hot { HOT_PX } else { LIT });
                }
            }
        }
    }
    b
}

/// Fills a column from row `y0` down to `y1`: a lit top row over the fill, or all hot.
fn col_fill(b: &mut Bitmap, x: i32, y0: i32, y1: i32, hot: bool) {
    for y in y0..=y1 {
        b.ps(x, y, if hot { HOT_PX } else if y == y0 { LIT } else { FILL });
    }
}

fn round(v: f32) -> i32 {
    libm::floorf(v + 0.5) as i32
}

/// Bars `bw` wide every `pitch` columns from `x0`, scaled to `dh` rows; a bar over [`HOT`] is hot.
/// With fewer than `cap` values they sit at the right, the newest last.
pub fn bars(b: &mut Bitmap, vals: &[f32], bw: i32, pitch: i32, x0: i32, dh: i32, cap: usize) {
    let x0 = x0 + pitch * cap.saturating_sub(vals.len()) as i32;
    for (i, &v) in vals.iter().enumerate() {
        let bh = round(v.clamp(0.0, 100.0) / 100.0 * dh as f32).max(1);
        for j in 0..bw {
            col_fill(b, x0 + i as i32 * pitch + j, dh - bh, dh - 1, v > HOT);
        }
    }
}

/// A stepped line with its risers, as a calculator plots it; above the hot level the column is
/// filled down to that level. `cursor` 1 = a small arm at the newest point, 2 = a cross; `dots` =
/// a dotted line at the hot level. With fewer than `cap` values the line ends at the right.
pub fn line(b: &mut Bitmap, vals: &[f32], x0: i32, dh: i32, cursor: u8, dots: bool, cap: usize) {
    let ty = dh - 1 - round(HOT / 100.0 * (dh - 1) as f32);
    if dots {
        let mut x = x0;
        while x < x0 + cap as i32 {
            b.ps(x, ty, LIT);
            x += 3;
        }
    }
    let x0 = x0 + cap.saturating_sub(vals.len()) as i32;
    let mut prev: Option<i32> = None;
    for (i, &v) in vals.iter().enumerate() {
        let x = x0 + i as i32;
        let y = dh - 1 - round(v.clamp(0.0, 100.0) / 100.0 * (dh - 1) as f32);
        if y < ty {
            for yy in y..ty {
                b.ps(x, yy, HOT_PX);
            }
        } else {
            b.ps(x, y, LIT);
        }
        if let Some(p) = prev {
            for yy in p.min(y) + 1..p.max(y) {
                b.set(x, yy, if yy < ty { HOT_PX } else { LIT }, true);
            }
        }
        prev = Some(y);
    }
    let (Some(p), true) = (prev, !vals.is_empty()) else { return };
    let x = x0 + vals.len() as i32 - 1;
    if cursor == 1 {
        b.ps(x + 1, p, LIT);
        b.set(x, p - 1, LIT, true);
        b.set(x, p + 1, LIT, true);
    } else if cursor == 2 {
        for (dx, dy) in [(1, 0), (2, 0), (-1, 0), (-2, 0), (0, 1), (0, 2), (0, -1), (0, -2)] {
            b.ps(x + dx, p + dy, LIT);
        }
    }
}

/// 0..10 MB/s on a log scale, 0..=1.
fn lg(kbs: f32) -> f32 {
    (libm::logf(1.0 + kbs) / libm::logf(1.0 + 10240.0)).clamp(0.0, 1.0)
}

/// The network mirror: upload a line above the axis at row `mid`, download filled below it, on a
/// fixed log scale; past a burst the pixels are hot. Each sample is `step` columns wide, the
/// newest at the right.
pub fn net(b: &mut Bitmap, up: &Series, dn: &Series, n: usize, step: i32, x0: i32, mid: i32, amp: i32) {
    let (us, ds) = (up.last(n), dn.last(n));
    let t = libm::floorf(lg(BURST_KBS) * amp as f32) as i32;
    let axis = if x0 > 2 { x0 - 1 } else { 0 };
    let x0 = x0 + step * n.saturating_sub(us.len().min(ds.len())) as i32;
    let mut prev: Option<i32> = None;
    for i in 0..us.len().min(ds.len()) {
        let u = round(lg(us[i]) * amp as f32);
        let d = round(lg(ds[i]) * amp as f32);
        for s in 0..step {
            let x = x0 + i as i32 * step + s;
            for y in mid - u..mid - t {
                b.ps(x, y, HOT_PX);
            }
            if u > 0 && u <= t {
                b.ps(x, mid - u, LIT);
            }
            for y in mid + 1..=mid + d.min(t) {
                b.ps(x, y, DOWN_FILL);
            }
            if d > 0 && d <= t {
                b.ps(x, mid + d, DOWN);
            }
            for y in t + 1..=d {
                b.ps(x, mid + y, HOT_PX);
            }
        }
        if let Some(p) = prev {
            for y in p.min(u) + 1..p.max(u) {
                b.set(x0 + i as i32 * step, mid - y, if y > t { HOT_PX } else { LIT }, true);
            }
        }
        prev = Some(u);
    }
    for x in axis..b.w as i32 {
        b.ps(x, mid, LIT);
    }
}

/// Bars for `cores`, merged so no more than `max` show (each merged bar is its busiest core).
pub fn core_bars(cores: &[Series], max: usize) -> Vec<f32> {
    let mut size = 1;
    while cores.len().div_ceil(size) > max {
        size *= 2;
    }
    cores.chunks(size).map(|g| g.iter().map(Series::now).fold(0.0, f32::max)).collect()
}
