//! Drawing in design pixels on a canvas of device pixels, `k` to a design pixel, in a theme's
//! colours: glass, the dot matrix, readouts, keys and icons.
use crate::lcd::{self, Bitmap, Readout};
use crate::raster::{self, Canvas, Mask, Paint, Path};
use crate::theme::{Palette, Rgba};
use alloc::vec::Vec;

/// Draws with design-pixel geometry on a canvas of device pixels.
pub struct Pen<'a> {
    pub c: &'a mut Canvas,
    pub k: f32,
    pub pal: &'a Palette,
}

impl Pen<'_> {
    pub fn dev(&self, p: &Path) -> Path {
        let k = self.k;
        p.map(|(x, y)| (x * k, y * k))
    }

    pub fn fill(&mut self, p: &Path, col: Rgba) {
        if col.a > 0.0 {
            let d = self.dev(p);
            self.c.fill(&d, Paint::Solid(col), None);
        }
    }

    /// A vertical gradient from `y0` to `y1` (design pixels) through evenly placed or given stops.
    pub fn fill_grad(&mut self, p: &Path, stops: &[(f32, Rgba)]) {
        self.fill_grad_in(p, stops, None);
    }
    /// [`Pen::fill_grad`] inside `clip` when given.
    pub fn fill_grad_in(&mut self, p: &Path, stops: &[(f32, Rgba)], clip: Option<&Mask>) {
        let k = self.k;
        let dev: Vec<(f32, Rgba)> = stops.iter().map(|&(y, c)| (y * k, c)).collect();
        let d = self.dev(p);
        self.c.fill(&d, Paint::Vertical(&dev), clip);
    }

    /// A program's icon, `n` x `n` (`crate::icon`), an icon pixel a design pixel, its top left at
    /// (x, y).
    pub fn icon_pixels(&mut self, icon: &[u32], n: usize, x: f32, y: f32) {
        let k = self.k as i32;
        let (ox, oy) = ((x * self.k) as i32, (y * self.k) as i32);
        for (i, &p) in icon.iter().enumerate() {
            if p >> 24 != 0 {
                let ch = |sh: u32| ((p >> sh) & 255) as f32 / 255.0;
                let (ix, iy) = ((i % n) as i32, (i / n) as i32);
                self.c.rect(ox + ix * k, oy + iy * k, k, k, Rgba { r: ch(16), g: ch(8), b: ch(0), a: 1.0 });
            }
        }
    }

    pub fn mask(&mut self, p: &Path) -> Mask {
        let d = self.dev(p);
        self.c.mask(&d)
    }

    /// The glass's own details inside `gls`: the dark line round its inner edge and the shadow
    /// under its top edges.
    pub fn glass_detail(&mut self, gls: &Path) {
        let pal = *self.pal;
        let m = self.mask(gls);
        let k = self.k as i32;
        let d = self.dev(gls);
        let Some((x0, y0, x1, y1)) = bounds(&d) else { return };
        let edge_alpha = (0.5 * self.k).min(1.0);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let c = m.at(x, y);
                if c <= 0.0 {
                    continue;
                }
                let inner = c.min(m.at(x - 1, y)).min(m.at(x + 1, y)).min(m.at(x, y - 1)).min(m.at(x, y + 1));
                self.c.dot(x, y, pal.glass_edge, (c - inner) * edge_alpha);
                self.c.dot(x, y, pal.glass_shadow, c * (1.0 - m.at(x, y - k)));
            }
        }
    }

    /// A readout at (x, y): its shadow, ghost and lit segments.
    pub fn readout(&mut self, r: &Readout, x: f32, y: f32) {
        let pal = *self.pal;
        self.fill(&r.lit.offset(x + 0.5, y + 0.5), pal.ink_shadow);
        self.fill(&r.ghost.offset(x, y), pal.ink_ghost);
        self.fill(&r.lit.offset(x, y), pal.ink);
    }

    /// A dot matrix's unlit pixels: `w` x `h` of them at (x, y), `sc` design pixels each, tinted,
    /// with a hairline along each one's top and left.
    pub fn grid(&mut self, x: f32, y: f32, w: usize, h: usize, sc: i32) {
        let pal = *self.pal;
        let k = self.k as i32;
        let (ox, oy, s) = ((x * self.k) as i32, (y * self.k) as i32, sc * k);
        self.c.rect(ox, oy, w as i32 * s, h as i32 * s, pal.grid_tint);
        let a = (0.2 * k as f32).min(1.0);
        for by in 0..h as i32 {
            for bx in 0..w as i32 {
                let (px, py) = (ox + bx * s, oy + by * s);
                for i in 0..s {
                    self.c.dot(px + i, py, pal.grid_line, a);
                    if i > 0 {
                        self.c.dot(px, py + i, pal.grid_line, a);
                    }
                }
            }
        }
    }

    /// A dot-matrix bitmap's lit pixels at (x, y) on the nearest device pixel, `sc` design pixels
    /// per bitmap pixel.
    pub fn bitmap(&mut self, b: &Bitmap, x: f32, y: f32, sc: i32) {
        let pal = *self.pal;
        let (x, y) = (libm::roundf(x * self.k) / self.k, libm::roundf(y * self.k) / self.k);
        let k = self.k as i32;
        let (ox, oy, s) = ((x * self.k) as i32, (y * self.k) as i32, sc * k);
        // drop-shadow(.5px .5px): every lit run, half a pixel down and right
        let mut sh = Path::new();
        for by in 0..b.h {
            let mut bx = 0;
            while bx < b.w {
                if b.a[by * b.w + bx] == lcd::OFF {
                    bx += 1;
                    continue;
                }
                let start = bx;
                while bx < b.w && b.a[by * b.w + bx] != lcd::OFF {
                    bx += 1;
                }
                let (fx, fy) = (x + (start as i32 * sc) as f32 + 0.5, y + (by as i32 * sc) as f32 + 0.5);
                sh.poly(raster::rect_path(fx, fy, ((bx - start) as i32 * sc) as f32, sc as f32));
            }
        }
        self.fill(&sh, pal.ink_shadow);
        for by in 0..b.h {
            for bx in 0..b.w {
                let col = match b.a[by * b.w + bx] {
                    lcd::LIT => pal.ink,
                    lcd::HOT_PX => pal.hot,
                    lcd::DIVIDER => pal.divider,
                    lcd::FILL => pal.fill,
                    lcd::GHOST => pal.ink_ghost,
                    lcd::DOWN => pal.net_down,
                    lcd::DOWN_FILL => pal.net_down_fill,
                    lcd::LIVE => pal.live,
                    _ => continue,
                };
                self.c.rect(ox + bx as i32 * s, oy + by as i32 * s, s, s, col);
            }
        }
    }

    /// A key with `legend` centred on its cap, at (x, y), `w` x `h`: its shadow on the plate, its
    /// side wall `wall` below the cap, the cap's gradient and its
    /// lit top row. Pressed, the cap drops over its wall; its colours stay.
    /// `r` is the cap's corner radius, `wall` how far it travels.
    #[allow(clippy::too_many_arguments)]
    pub fn key(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, wall: f32, legend: &Path, down: bool) {
        let pal = *self.pal;
        let y = if down { y + wall } else { y };
        let mut cap = Path::new();
        cap.poly(raster::round_rect(x, y, w, h, r));
        if down {
            self.fill(&cap.offset(0.0, 1.0), pal.key_shadow);
        } else {
            self.fill(&cap.offset(0.0, wall + 1.0), pal.key_shadow);
            self.fill(&cap.offset(0.0, wall), pal.key_side);
        }
        self.fill_grad(&cap, &[(y, pal.key_top), (y + h, pal.key_bottom)]);
        // inset 0 1px 0: the cap's top row lit, under the rest of the cap
        self.fill(&cap, pal.key_edge);
        let mut body = Path::new();
        body.poly(raster::round_rect(x, y + 1.0, w, h - 1.0, r));
        self.fill_grad(&body, &[(y, pal.key_top), (y + h, pal.key_bottom)]);
        let (x0, y0, x1, y1) = path_bounds(legend);
        let (lx, ly) = (x + libm::floorf((w - (x1 - x0)) / 2.0) - x0, y + libm::floorf((h - (y1 - y0)) / 2.0) - y0);
        self.fill(&legend.offset(lx, ly), pal.key_legend);
    }
}

pub fn path_bounds(p: &Path) -> (f32, f32, f32, f32) {
    let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for &(x, y) in p.contours.iter().flatten() {
        b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
    }
    b
}

pub fn bounds(p: &Path) -> Option<(i32, i32, i32, i32)> {
    if p.contours.is_empty() {
        return None;
    }
    let b = path_bounds(p);
    Some((libm::floorf(b.0) as i32 - 1, libm::floorf(b.1) as i32 - 1, libm::ceilf(b.2) as i32 + 1, libm::ceilf(b.3) as i32 + 1))
}
