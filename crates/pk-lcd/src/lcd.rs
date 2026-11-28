//! What the glass shows: seven-segment readouts and dot-matrix bitmaps. Geometry is in design
//! pixels (1 = one pixel at 100% scaling); the caller scales it.
use crate::raster::{self, Path, Pt};
use alloc::vec;
use alloc::vec::Vec;
// ---- seven-segment readouts ----

/// A readout's digit geometry: cell width and height, stroke thickness, gap between cells, the %
/// sign's width and ring size, the unit letter's cell width.
pub struct Digits {
    pub w: f32,
    pub h: f32,
    pub t: f32,
    pub gap: f32,
    pub pw: f32,
    pub pr: f32,
    pub uw: f32,
}

/// The small readouts (metric values, panel figures).
pub const SMALL: Digits = Digits { w: 4.8, h: 9.0, t: 1.25, gap: 1.8, pw: 6.4, pr: 3.0, uw: 6.5 };
/// The large readouts (a panel's headline value).
pub const LARGE: Digits = Digits { w: 7.4, h: 14.0, t: 2.0, gap: 2.4, pw: 9.6, pr: 4.6, uw: 6.5 };

/// The digits lean like a calculator's: skewed 9 degrees.
const TAN: f32 = 0.158_384_44;
/// How far a corner tip leans outwards, and the mitre gap between segments, in thicknesses.
const KO: f32 = 0.55;
const MITRE: f32 = 0.16;
/// The gaps either side of a colon, in digit gaps.
const COLON_GAP: f32 = 0.72;
/// The % sign: ring stroke and bar width, in digit heights.
const PCT_STROKE: f32 = 0.083;
const PCT_BAR: f32 = 0.1;

const SEGS: [&str; 10] = ["abcdef", "bc", "abged", "abgcd", "fgbc", "afgcd", "afgecd", "abc", "abcdefg", "abcdfg"];

/// A readout drawn: its lit and unlit (ghost) shapes, in its own box at the origin.
pub struct Readout {
    pub lit: Path,
    pub ghost: Path,
    pub w: f32,
}

impl Readout {
    /// The readout `s` times as big.
    pub fn scaled(self, s: f32) -> Readout {
        Readout { lit: self.lit.map(|(x, y)| (x * s, y * s)), ghost: self.ghost.map(|(x, y)| (x * s, y * s)), w: self.w * s }
    }
}

/// A horizontal segment between nodes `xl` and `xr` on centre line `yc`; `k` is which way its tips lean.
fn hseg(xl: f32, xr: f32, yc: f32, k: f32, h: f32, d: f32) -> Vec<Pt> {
    let a = k.abs();
    let tl = xl - a * h + d;
    let tr = xr + a * h - d;
    let ty = yc + k * h;
    vec![(tl, ty), (tl + h * (1.0 + k), yc - h), (tr - h * (1.0 + k), yc - h), (tr, ty), (tr - h * (1.0 - k), yc + h), (tl + h * (1.0 - k), yc + h)]
}

/// A side segment: `o` is the digit's outside (-1 left, 1 right); `mid` 1 = its top end, 2 = its
/// bottom end meets the middle bar, where the outer half is cut square so a 1 reads as one stroke.
fn vseg(xc: f32, yt: f32, yb: f32, o: f32, mid: u8, h: f32, d: f32) -> Vec<Pt> {
    let tt = yt - KO * h + d;
    let tb = yb + KO * h - d;
    let (top, it) = if mid == 1 { ([(0.0, yt + d), (h, yt + d)], yt + d + h) } else { ([(KO * h, tt), (h, tt + h * (1.0 - KO))], tt + h * (1.0 + KO)) };
    let (bot, ib) = if mid == 2 { ([(h, yb - d), (0.0, yb - d)], yb - d - h) } else { ([(h, tb - h * (1.0 - KO)), (KO * h, tb)], tb - h * (1.0 + KO)) };
    let mut p: Vec<Pt> = top.iter().chain(bot.iter()).copied().collect();
    p.push((-h, ib));
    p.push((-h, it));
    p.into_iter().map(|(q, y)| (xc + o * q, y)).collect()
}

/// Makes a simple polygon clockwise, so shapes that touch unite instead of cancelling.
fn cw(mut p: Vec<Pt>) -> Vec<Pt> {
    let mut a = 0.0;
    for i in 0..p.len() {
        let (x0, y0) = p[i];
        let (x1, y1) = p[(i + 1) % p.len()];
        a += x0 * y1 - x1 * y0;
    }
    if a < 0.0 {
        p.reverse();
    }
    p
}

fn digit(lit: &mut Path, ghost: &mut Path, ch: Option<u8>, x: f32, g: &Digits) {
    let h = g.t / 2.0;
    let d = g.t * MITRE;
    let (l, r, t, m, b) = (x + h, x + g.w - h, h, g.h / 2.0, g.h - h);
    if ch == Some(1) {
        // Every digit has the same cell; a 1 is its two right-hand segments moved to the middle.
        let c = x + g.w / 2.0;
        lit.poly(cw(vseg(c, t, m, 1.0, 2, h, d)));
        lit.poly(cw(vseg(c, m, b, 1.0, 1, h, d)));
        return;
    }
    let on = ch.map_or("", |c| SEGS[c as usize]);
    let segs = [
        ('a', hseg(l, r, t, -KO, h, d)),
        ('g', hseg(l, r, m, 0.0, h, d)),
        ('d', hseg(l, r, b, KO, h, d)),
        ('f', vseg(l, t, m, -1.0, 2, h, d)),
        ('e', vseg(l, m, b, -1.0, 1, h, d)),
        ('b', vseg(r, t, m, 1.0, 2, h, d)),
        ('c', vseg(r, m, b, 1.0, 1, h, d)),
    ];
    for (name, p) in segs {
        if on.contains(name) { lit.poly(cw(p)) } else { ghost.poly(cw(p)) };
    }
}

/// The % sign on the glass: two small square rings and a bar.
fn percent(lit: &mut Path, x: f32, g: &Digits) {
    let (hh, w, r) = (g.h, g.pw, g.pr);
    let s = hh * PCT_STROKE;
    let bw = hh * PCT_BAR;
    let q = s / 2.0;
    raster::stroke_round_rect(lit, x + q, q, r - s, r - s, r * 0.22, s);
    raster::stroke_round_rect(lit, x + w - r + q, hh - r + q, r - s, r - s, r * 0.22, s);
    lit.poly(cw(vec![(x + w - bw, 0.0), (x + w, 0.0), (x + bw, hh), (x, hh)]));
}

/// The unit letters K, M and G, drawn as strokes in a cell `uw` wide on the readout's baseline.
fn unit(lit: &mut Path, x: f32, letter: u8, hh: f32) {
    let sw = 0.95;
    let base = hh - 0.25;
    let top = base - 5.25;
    let (t, b) = (top + sw / 2.0, base - sw / 2.0);
    let p = |pts: &[(f32, f32)]| -> Vec<Pt> { pts.iter().map(|&(px, py)| (x + px, py)).collect() };
    match letter {
        b'K' => {
            raster::stroke_polyline(lit, &p(&[(0.7, top), (0.7, base)]), sw);
            raster::stroke_polyline(lit, &p(&[(4.6, top), (1.1, 6.0 + (top - 3.5))]), sw);
            raster::stroke_polyline(lit, &p(&[(1.9, 5.3 + (top - 3.5)), (4.8, base)]), sw);
        }
        b'M' => raster::stroke_polyline(lit, &p(&[(0.6, base), (0.6, t), (3.0, b - 1.2), (5.4, t), (5.4, base)]), sw),
        _ => raster::stroke_polyline(lit, &p(&[(4.6, t + 0.6), (3.8, t), (1.6, t), (0.6, t + 1.0), (0.6, b - 0.9), (1.6, b), (3.8, b), (4.7, b - 0.8), (4.7, t + 2.9), (2.9, t + 2.9)]), sw),
    }
}

/// Where each template cell starts, and the template's width before the lean.
/// `8` digit, `.` decimal point (in the gap, takes no room), `:` a clock's colon (a stroke wide,
/// in narrower gaps), `%`, `^` the up or down triangle, `U` the unit letter.
fn layout(tpl: &str, g: &Digits) -> (Vec<f32>, f32) {
    let mut x = 0.0;
    let mut xs = Vec::new();
    let mut prev = 0u8;
    for c in tpl.bytes() {
        if c != b'.' {
            if prev != 0 {
                x += if prev == b'^' || c == b'U' {
                    1.0
                } else if prev == b':' || c == b':' {
                    g.gap * COLON_GAP
                } else {
                    g.gap
                };
            }
            prev = c;
        }
        xs.push(x);
        x += match c {
            b'8' => g.w,
            b'%' => g.pw,
            b'U' => g.uw,
            b'^' => 4.0,
            b':' => g.t,
            _ => 0.0,
        };
    }
    (xs, x)
}

/// `text`'s digits right-aligned in the template's digit cells (an empty cell is an unlit 8), its
/// `.` lit if it has one. `up` picks the triangle, `unit` the unit letter.
pub fn readout(text: &str, tpl: &str, g: &Digits, up: bool, unit_letter: u8) -> Readout {
    let (xs, raw) = layout(tpl, g);
    let lean = g.h * TAN;
    let w = libm::ceilf(raw + lean - 0.01);
    let digits: Vec<u8> = text.bytes().filter(u8::is_ascii_digit).map(|c| c - b'0').collect();
    let cells = tpl.bytes().filter(|&c| c == b'8').count();
    let mut k = digits.len() as isize - cells as isize;
    let has_dot = text.contains('.');
    let (mut lit, mut ghost) = (Path::new(), Path::new());
    let m = g.h / 2.0;
    let dp = g.t.min(g.gap - 0.6);
    let dot = |p: &mut Path, x: f32, yc: f32, s: f32| {
        p.poly(raster::round_rect(x, yc - s / 2.0, s, s, s * 0.22));
    };
    for (i, c) in tpl.bytes().enumerate() {
        let x = xs[i];
        match c {
            b'8' => {
                digit(&mut lit, &mut ghost, if k < 0 { None } else { Some(digits[k as usize]) }, x, g);
                k += 1;
            }
            b'.' => dot(if has_dot { &mut lit } else { &mut ghost }, x + (g.gap - dp) / 2.0, g.h - dp / 2.0, dp),
            b'%' => percent(&mut lit, x, g),
            // lit once a digit before it is (a time under an hour leaves `8:` unlit)
            b':' => {
                for yc in [g.h * 0.3, g.h * 0.72] {
                    dot(if k > 0 { &mut lit } else { &mut ghost }, x, yc, g.t);
                }
            }
            b'^' => {
                let tri = if up { vec![(x, m + 1.5), (x + 2.0, m - 1.5), (x + 4.0, m + 1.5)] } else { vec![(x, m - 1.5), (x + 2.0, m + 1.5), (x + 4.0, m - 1.5)] };
                lit.poly(cw(tri));
            }
            _ => unit(&mut lit, x + 0.2, unit_letter, g.h),
        }
    }
    // translate((W - raw - lean) / 2 + lean, 0) skewX(-9deg)
    let tx = (w - raw - lean) / 2.0 + lean;
    let skew = |(x, y): Pt| (x - TAN * y + tx, y);
    Readout { lit: lit.map(skew), ghost: ghost.map(skew), w }
}

// ---- dot matrix ----

/// What a dot-matrix pixel shows.
pub const OFF: u8 = 0;
pub const LIT: u8 = 1;
pub const HOT_PX: u8 = 2;
pub const DIVIDER: u8 = 3;
/// The body of a bar or filled area (its top row is [`LIT`]).
pub const FILL: u8 = 4;
/// An unlit annunciator or cursor: there, in the ghost colour, so nothing shifts when it lights.
pub const GHOST: u8 = 5;
/// The network graph's download: its outer row, and the area between it and the axis.
pub const DOWN: u8 = 6;
pub const DOWN_FILL: u8 = 7;
/// NowPlaying's `LIVE`, in the theme's `live` colour.
pub const LIVE: u8 = 8;

pub struct Bitmap {
    pub w: usize,
    pub h: usize,
    pub a: Vec<u8>,
}

impl Bitmap {
    pub fn new(w: usize, h: usize) -> Bitmap {
        Bitmap { w, h, a: vec![OFF; w * h] }
    }
    /// Sets a pixel; `soft` leaves one that's already set.
    pub fn set(&mut self, x: i32, y: i32, v: u8, soft: bool) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let i = y as usize * self.w + x as usize;
            if !(soft && self.a[i] != OFF) {
                self.a[i] = v;
            }
        }
    }
    pub fn ps(&mut self, x: i32, y: i32, v: u8) {
        self.set(x, y, v, false)
    }
    /// Copies `o` in at column `x0`.
    pub fn blit(&mut self, o: &Bitmap, x0: usize) {
        for y in 0..o.h.min(self.h) {
            for x in 0..o.w {
                if x0 + x < self.w {
                    self.a[y * self.w + x0 + x] = o.a[y * o.w + x];
                }
            }
        }
    }
}
