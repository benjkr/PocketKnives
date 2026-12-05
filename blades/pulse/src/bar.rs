//! The bar and its hover panel, drawn from a [`Model`] in a theme's colours. All geometry is in
//! design pixels, `k` device pixels each, a whole number, so the dot matrix and the engraving stay
//! sharp. The bar's are the approved mock's CSS pixels; the panel has its own, two thirds of the
//! bar's, so the panel is half again the bar's size and still drawn at a whole scale.
use crate::lcd::{self, Bitmap, LARGE, Readout, SMALL};
use crate::icons::{self, Icon};
use crate::letters::Face;
use crate::model::{BURST_KBS, HOT, Model, Series};
use crate::procs::Proc;
use crate::raster::{self, Canvas, Path, Pt};
use crate::theme::{Palette, Rgba};
use pk_lcd::pen::{Pen, path_bounds};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

pub use pk_lcd::BAR_H;
/// Space at the bar's left and right ends.
const PAD: f32 = 3.0;
/// Each tile's box: from row 2, 39 rows tall.
const TILE_Y: f32 = 2.0;
const TILE_H: f32 = 39.0;
/// The graph row: 19 pixels tall, 2 rows under the digit windows.
const GRAPH_H: usize = 19;

/// The hover panel: its size and the room round it for its shadow, in the panel's design pixels,
/// and the gap beside it in the bar's.
pub const PANEL_W: i32 = 224;
pub const PANEL_H: i32 = 142 + KEY_HEAD as i32;
pub const PANEL_GAP: i32 = 4;
pub const PANEL_MARGIN: i32 = 36;
/// The panel's readouts: the bar's digits, half again as big.
const PANEL_DIGITS: f32 = 1.5;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Item {
    Cpu,
    Mem,
    Gpu,
    Dsk,
    Net,
}

impl Item {
    /// Width of the tile's digit window content.
    fn digits_w(self) -> f32 {
        match self {
            Item::Net => 68.0,
            _ => 28.0,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Item::Cpu => "CPU",
            Item::Mem => "MEM",
            Item::Gpu => "GPU",
            Item::Dsk => "DSK",
            Item::Net => "NET",
        }
    }
}

/// A tile: what it shows and its box along the bar.
#[derive(Clone, Copy)]
pub struct Tile {
    pub item: Item,
    pub x: f32,
    pub w: f32,
}

pub struct Layout {
    /// Device pixels per design pixel.
    pub k: i32,
    /// Device pixels per panel design pixel: the bar's `k`, so the panels are half again the bar's
    /// size and read at a glance.
    pub panel_k: i32,
    /// The bar's width in design pixels.
    pub width: f32,
    pub tiles: Vec<Tile>,
}

impl Layout {
    /// The metrics in `metrics` side by side on one glass.
    pub fn new(k: i32, metrics: &[Item]) -> Layout {
        let mut tiles = Vec::new();
        let mut x = PAD;
        for &item in metrics {
            let w = item.digits_w() + 22.0;
            tiles.push(Tile { item, x, w });
            x += w;
        }
        let width = x + PAD;
        Layout { k, panel_k: k, width, tiles }
    }

    /// The tile under a point (design pixels from the bar's top left).
    pub fn hit(&self, x: f32, y: f32) -> Option<usize> {
        if !(TILE_Y..TILE_Y + TILE_H).contains(&y) {
            return None;
        }
        self.tiles.iter().position(|t| x >= t.x && x < t.x + t.w)
    }

    /// The device size of the bar's window.
    pub fn size(&self) -> (usize, usize) {
        ((self.width * self.k as f32) as usize, (BAR_H * self.k) as usize)
    }

    /// Where tile `i`'s panel goes, its left edge in design pixels from the bar's left.
    pub fn panel_x(&self, i: usize) -> f32 {
        let w = (PANEL_W * self.panel_k) as f32 / self.k as f32;
        (self.tiles[i].x - 1.0).clamp(4.0, (self.width - w - 4.0).max(4.0))
    }
}

/// Pulse's own drawing beyond the shared pen: the faceplate, the bar's surround, its icons and
/// one-colour glyphs, and the engraving.
trait Plastic {
    fn glyph(&mut self, rows: &[u16; icons::SIZE], x: f32, y: f32, col: Rgba);
    fn plate(&mut self, shape: &Path, y0: f32, y1: f32);
    fn surround(&mut self, sur: &Path, gls: &Path);
    fn icon(&mut self, item: Item, x: f32, y: f32, hot: bool);
    fn engrave(&mut self, g: &Path);
    fn letter(&mut self, f: &Face, s: &str, x: f32, y: f32);
}

impl Plastic for Pen<'_> {
    /// A one-colour icon, a row a number (its top bit at the left), its top left at (x, y).
    fn glyph(&mut self, rows: &[u16; icons::SIZE], x: f32, y: f32, col: Rgba) {
        let k = self.k as i32;
        let (ox, oy) = ((x * self.k) as i32, (y * self.k) as i32);
        for (iy, &r) in rows.iter().enumerate() {
            for ix in 0..icons::SIZE {
                if r >> (icons::SIZE - 1 - ix) & 1 != 0 {
                    self.c.rect(ox + ix as i32 * k, oy + iy as i32 * k, k, k, col);
                }
            }
        }
    }

    /// The faceplate: gradient, stipple and edge lines, inside `shape` spanning rows `y0..y1`.
    fn plate(&mut self, shape: &Path, y0: f32, y1: f32) {
        let pal = *self.pal;
        let h = y1 - y0;
        self.fill_grad(shape, &[(y0, pal.plate_top), (y0 + h * 0.22, pal.plate_upper), (y0 + h * 0.55, pal.plate_lower), (y1, pal.plate_bottom)]);
        let m = self.mask(shape);
        let k = self.k as i32;
        // The stipple: a soft dot of radius 0.4..0.6 at the middle and at the corners of every 2x2.
        let (light, dark) = stipple(k);
        let (ky0, ky1) = ((y0 * self.k) as i32, (y1 * self.k) as i32);
        let p = 2 * k;
        for y in ky0..ky1 {
            for x in 0..self.c.w as i32 {
                let cov = m.at(x, y);
                if cov > 0.0 {
                    let i = (y.rem_euclid(p) * p + x.rem_euclid(p)) as usize;
                    self.c.dot(x, y, pal.plate_dot_light, cov * light[i]);
                    self.c.dot(x, y, pal.plate_dot_dark, cov * dark[i]);
                    // inset 0 1px 0 and inset 0 -1px 0: one row along the top and the bottom
                    if m.at(x, y - k) == 0.0 || y < ky0 + k {
                        self.c.dot(x, y, pal.plate_edge_top, cov);
                    } else if m.at(x, y + k) == 0.0 || y >= ky1 - k {
                        self.c.dot(x, y, pal.plate_edge_bottom, cov);
                    }
                }
            }
        }
    }

    /// A surround with its glass: the lips, the surround's gradient, the glow under the glass,
    /// the glass's gradient and its details.
    fn surround(&mut self, sur: &Path, gls: &Path) {
        let pal = *self.pal;
        let (_, sy0, _, sy1) = path_bounds(sur);
        let (_, gy0, _, gy1) = path_bounds(gls);
        self.fill(&sur.offset(0.0, -0.5), pal.surround_lip_above);
        self.fill(&sur.offset(0.0, 0.5), pal.surround_lip_below);
        self.fill_grad(sur, &[(sy0, pal.surround_top), (sy1, pal.surround_bottom)]);
        self.fill(&gls.offset(0.0, 0.5), pal.glass_glow);
        self.fill_grad(gls, &[(gy0, pal.glass_top), (gy1, pal.glass_bottom)]);
        self.glass_detail(gls);
    }

    /// A metric icon in its 12x12 box at (x, y): its shadow one pixel above, then the icon.
    fn icon(&mut self, item: Item, x: f32, y: f32, hot: bool) {
        let pal = *self.pal;
        let g = icon_path(item).offset(x, y);
        self.fill(&g.offset(0.0, -1.0), pal.icon_shadow);
        self.fill(&g, if hot { pal.icon_hot } else { pal.icon });
    }

    /// A shape engraved in the panel's faceplate: the lips one pixel above and below, then the groove.
    fn engrave(&mut self, g: &Path) {
        let pal = *self.pal;
        self.fill(&g.offset(0.0, -1.0), pal.engrave_lip_above);
        self.fill(&g.offset(0.0, 1.0), pal.engrave_lip_below);
        self.fill(g, pal.engrave);
    }

    /// Lettering engraved with its capitals' top left at (x, y), x on a whole device pixel.
    fn letter(&mut self, f: &Face, s: &str, x: f32, y: f32) {
        let x = libm::floorf(x * self.k + 0.5) / self.k;
        self.engrave(&f.text(s).0.offset(x, y));
    }
}

/// The engraved glyphs on a 12px grid with 1px strokes on pixel centres.
fn icon_path(item: Item) -> Path {
    let mut p = Path::new();
    let line = |p: &mut Path, pts: &[Pt]| raster::stroke_polyline(p, pts, 1.0);
    match item {
        Item::Cpu => {
            raster::stroke_round_rect(&mut p, 3.5, 3.5, 5.0, 5.0, 0.6, 1.0);
            for &(x0, y0, x1, y1) in &[(4.5, 1.0, 4.5, 3.0), (7.5, 1.0, 7.5, 3.0), (4.5, 9.0, 4.5, 11.0), (7.5, 9.0, 7.5, 11.0), (1.0, 4.5, 3.0, 4.5), (1.0, 7.5, 3.0, 7.5), (9.0, 4.5, 11.0, 4.5), (9.0, 7.5, 11.0, 7.5)] {
                line(&mut p, &[(x0, y0), (x1, y1)]);
            }
        }
        Item::Mem => {
            raster::stroke_round_rect(&mut p, 0.5, 2.5, 11.0, 5.0, 0.6, 1.0);
            for x in [2.5, 4.5, 7.5, 9.5] {
                line(&mut p, &[(x, 8.0), (x, 11.0)]);
            }
        }
        Item::Gpu => {
            line(&mut p, &[(0.5, 1.0), (0.5, 11.0)]);
            line(&mut p, &[(1.0, 2.5), (10.5, 2.5), (10.5, 8.5), (1.0, 8.5)]);
            line(&mut p, &[(3.5, 9.0), (3.5, 10.5), (7.0, 10.5)]);
            raster::stroke_circle(&mut p, 6.5, 5.5, 1.5, 1.0);
        }
        Item::Dsk => {
            raster::stroke_round_rect(&mut p, 2.5, 0.5, 7.0, 10.0, 1.0, 1.0);
            raster::stroke_circle(&mut p, 6.0, 4.5, 2.0, 1.0);
            line(&mut p, &[(4.0, 8.5), (6.0, 8.5)]);
        }
        Item::Net => {
            raster::stroke_round_rect(&mut p, 3.5, 0.5, 4.0, 3.0, 0.0, 1.0);
            line(&mut p, &[(5.5, 4.0), (5.5, 6.5)]);
            line(&mut p, &[(2.5, 8.0), (2.5, 6.5), (8.5, 6.5), (8.5, 8.0)]);
            raster::stroke_round_rect(&mut p, 0.5, 8.5, 4.0, 2.0, 0.0, 1.0);
            raster::stroke_round_rect(&mut p, 6.5, 8.5, 4.0, 2.0, 0.0, 1.0);
        }
    }
    p
}

/// The stipple's two dot patterns over one 2x2-design-pixel cell, `2k` device pixels square:
/// the coverage of a light dot at its middle and a dark dot at its corners.
fn stipple(k: i32) -> (Vec<f32>, Vec<f32>) {
    let p = (2 * k) as usize;
    let kf = k as f32;
    let mut light = vec![0.0; p * p];
    let mut dark = vec![0.0; p * p];
    const SS: usize = 6;
    let dot = |dx: f32, dy: f32| -> f32 {
        let r = libm::sqrtf(dx * dx + dy * dy) / kf;
        ((0.6 - r) / 0.2).clamp(0.0, 1.0)
    };
    for y in 0..p {
        for x in 0..p {
            let (mut l, mut d) = (0.0, 0.0);
            for sy in 0..SS {
                for sx in 0..SS {
                    let fx = x as f32 + (sx as f32 + 0.5) / SS as f32;
                    let fy = y as f32 + (sy as f32 + 0.5) / SS as f32;
                    l += dot(fx - kf, fy - kf);
                    let cx = if fx < kf { 0.0 } else { 2.0 * kf };
                    let cy = if fy < kf { 0.0 } else { 2.0 * kf };
                    d += dot(fx - cx, fy - cy);
                }
            }
            light[y * p + x] = l / (SS * SS) as f32;
            dark[y * p + x] = d / (SS * SS) as f32;
        }
    }
    (light, dark)
}

fn poly(pts: &[(f32, f32, f32)], ox: f32, oy: f32) -> Path {
    let mut p = Path::new();
    let moved: Vec<(f32, f32, f32)> = pts.iter().map(|&(x, y, r)| (x + ox, y + oy, r)).collect();
    p.poly(raster::round_poly(&moved));
    p
}

fn series(m: &Model, item: Item) -> &Series {
    match item {
        Item::Mem => &m.mem,
        Item::Gpu => &m.gpu,
        Item::Dsk => &m.dsk,
        _ => &m.cpu,
    }
}

fn value(m: &Model, item: Item) -> f32 {
    series(m, item).now()
}

fn hot(m: &Model, item: Item) -> bool {
    match item {
        Item::Net => m.up.now() >= BURST_KBS || m.dn.now() >= BURST_KBS,
        _ => value(m, item) > HOT,
    }
}

fn pct_text(v: f32) -> String {
    format!("{}", libm::floorf(v.clamp(0.0, 100.0) + 0.5) as u32)
}

/// A tile's graph in the shared graph row: data rows, the axis, a row of ticks.
fn tile_graph(m: &Model, item: Item, gw: usize, gh: usize) -> Bitmap {
    let mut b = Bitmap::new(gw, gh);
    let dh = gh as i32 - 2;
    match item {
        Item::Net => {
            lcd::net(&mut b, &m.up, &m.dn, gw / 2, 2, 0, gh as i32 / 2, gh as i32 / 2);
            return b;
        }
        Item::Cpu => {
            let vals = lcd::core_bars(&m.cores, 14);
            if !vals.is_empty() {
                let n = vals.len() as i32;
                let bw = ((gw as i32 + 1) / n - 1).clamp(1, 3);
                let w = n * (bw + 1) - 1;
                lcd::bars(&mut b, &vals, bw, bw + 1, (gw as i32 - w) / 2, dh, vals.len());
            }
        }
        Item::Dsk => lcd::bars(&mut b, m.dsk.last(gw / 3), 2, 3, 1, dh, gw / 3),
        _ => lcd::line(&mut b, series(m, item).last(gw - 2), 0, dh, 1, false, gw - 2),
    }
    for x in 0..gw as i32 {
        b.ps(x, dh, lcd::LIT);
        if x % 4 == 1 {
            b.ps(x, dh + 1, lcd::LIT);
        }
    }
    b
}

/// Draws the bar on `c`, which is [`Layout::size`]: [`background`] then [`foreground`].
pub fn bar(c: &mut Canvas, l: &Layout, pal: &Palette, m: &Model, hover: Option<usize>) {
    background(c, l, pal, hover);
    foreground(c, l, pal, m);
}

/// What doesn't change from second to second: the hover tint, the surround, the glass and the dot
/// matrix's unlit pixels.
pub fn background(c: &mut Canvas, l: &Layout, pal: &Palette, hover: Option<usize>) {
    c.clear();
    let mut pen = Pen { c, k: l.k as f32, pal };

    if let Some(i) = hover {
        let t = l.tiles[i];
        let mut p = Path::new();
        p.poly(raster::round_rect(t.x, TILE_Y, t.w, TILE_H, 4.0));
        pen.fill(&p, pal.hover);
    }

    if !l.tiles.is_empty() {
        let g = Strip::new(&l.tiles);
        let (ox, oy) = (g.x0 + 1.0, TILE_Y + 1.0);
        pen.surround(&poly(&g.sur, ox, oy), &poly(&g.gls, ox, oy));
        pen.grid(g.x0 + 4.0, GRAPH_Y, g.graph_w, GRAPH_H, 1);
    }
}

/// What the readings change, over a [`background`]: the graphs, the readouts and the icons.
pub fn foreground(c: &mut Canvas, l: &Layout, pal: &Palette, m: &Model) {
    let mut pen = Pen { c, k: l.k as f32, pal };
    if !l.tiles.is_empty() {
        strip(&mut pen, &l.tiles, m);
    }
}

/// The graph row's top.
const GRAPH_Y: f32 = TILE_Y + 15.0;

/// The metric tiles' shared shapes: one surround with a tower per digit window, one glass under
/// all the graphs (corner points relative to the surround's origin).
struct Strip {
    x0: f32,
    xs: Vec<f32>,
    sur: Vec<(f32, f32, f32)>,
    gls: Vec<(f32, f32, f32)>,
    graph_w: usize,
}

impl Strip {
    fn new(tiles: &[Tile]) -> Strip {
        let x0 = tiles[0].x;
        let xs: Vec<f32> = tiles.iter().map(|t| t.x - x0).collect();
        let n = tiles.len();
        let t_end = tiles[n - 1].x + tiles[n - 1].w - x0 - 2.0;
        let (mut sur, mut gls) = (Vec::new(), Vec::new());
        for i in 0..n {
            let x1 = xs[i] + tiles[i].item.digits_w() + 20.0;
            sur.push((xs[i] + 14.0, 0.0, 2.0));
            sur.push((x1, 0.0, if i + 1 < n { 2.0 } else { 3.5 }));
            gls.push((xs[i] + 16.0, 2.0, 1.5));
            gls.push((x1 - 2.0, 2.0, 1.5));
            if i + 1 < n {
                sur.push((x1, 11.0, 1.5));
                sur.push((xs[i + 1] + 14.0, 11.0, 1.5));
                gls.push((x1 - 2.0, 13.0, 1.5));
                gls.push((xs[i + 1] + 16.0, 13.0, 1.5));
            }
        }
        let (sb, gb) = (37.0, 35.0);
        sur.extend([(t_end, sb, 3.5), (0.0, sb, 3.5), (0.0, 11.0, 3.5), (14.0, 11.0, 1.5)]);
        gls.extend([(t_end - 2.0, gb, 1.5), (2.0, gb, 1.5), (2.0, 13.0, 1.5), (16.0, 13.0, 1.5)]);
        Strip { x0, xs, sur, gls, graph_w: (t_end - 6.0) as usize }
    }
}

/// The metric tiles' readings: the graph row, the icons and the readouts.
fn strip(pen: &mut Pen, tiles: &[Tile], m: &Model) {
    let g = Strip::new(tiles);
    let (xs, n) = (&g.xs, tiles.len());
    // each tile's graph in its own columns, a dotted divider between them
    let mut row = Bitmap::new(g.graph_w, GRAPH_H);
    for i in 0..n {
        let mut c0 = if i > 0 { xs[i] as usize - 2 } else { 0 };
        let c1 = if i + 1 < n { xs[i + 1] as usize - 5 } else { g.graph_w };
        if tiles[i].item == Item::Net {
            c0 += (c1 - c0) & 1; // two columns a sample
        }
        row.blit(&tile_graph(m, tiles[i].item, c1 - c0, GRAPH_H), c0);
        if i > 0 {
            for y in (0..GRAPH_H as i32).step_by(2) {
                row.ps(xs[i] as i32 - 4, y, lcd::DIVIDER);
            }
        }
    }
    pen.bitmap(&row, g.x0 + 4.0, GRAPH_Y, 1);

    for (i, t) in tiles.iter().enumerate() {
        // centred in the gap between towers (the first sits in the corner)
        let ix = if i == 0 { t.x + 2.0 } else { t.x + 1.0 };
        pen.icon(t.item, ix, TILE_Y, hot(m, t.item));
        let (dx, dy) = (t.x + 18.0, TILE_Y + 5.0);
        if t.item == Item::Net {
            let up = lcd::rate(true, m.up.now());
            pen.readout(&up, dx, dy);
            pen.readout(&lcd::rate(false, m.dn.now()), dx + up.w + 4.0, dy);
        } else {
            pen.readout(&lcd::readout(&pct_text(value(m, t.item)), "888%", &SMALL, false, 0), dx, dy);
        }
    }
}

// ---- the hover panel ----

/// One thing in the panel's footer row, laid out left to right with [`FOOT_GAP`]s.
enum Foot {
    Text(Bitmap),
    Bars(Bitmap),
    Seg(Readout),
    Gap(f32),
    Spacer,
}

const FOOT_GAP: f32 = 3.0;

impl Foot {
    /// Its width, whole, so what follows it starts on a whole pixel.
    fn w(&self) -> f32 {
        match self {
            Foot::Text(b) | Foot::Bars(b) => b.w as f32,
            Foot::Seg(r) => libm::ceilf(r.w),
            Foot::Gap(w) => *w,
            Foot::Spacer => 0.0,
        }
    }
}

const GB: f64 = 1024.0 * 1024.0 * 1024.0;

/// An amount in GB for a `88.8` readout: one decimal below 100, whole above.
fn gb(bytes: u64) -> String {
    let v = (bytes as f64 / GB) as f32;
    if v < 99.95 { lcd::fixed1(v) } else { format!("{}", libm::roundf(v) as u32) }
}

fn size_rate(kbs: f64) -> Readout {
    let (text, u) = lcd::fmt3(kbs as f32);
    lcd::readout(&text, "88.8U", &SMALL, false, lcd::KMG[u]).scaled(PANEL_DIGITS)
}

/// A small readout at the panel's size.
fn small(text: &str, tpl: &str) -> Readout {
    lcd::readout(text, tpl, &SMALL, false, 0).scaled(PANEL_DIGITS)
}

/// The panel's graph: its top below the screen's content top. The footer's per-core bars' height.
const GRAPH_DY: f32 = 26.0;
const FOOT_BARS_H: usize = 11;
/// Cap on how many per-disk graphs are shown in the expanded disk panel (up to 4 rows of 2).
const MAX_DISKS: usize = 8;
/// Per-disk mini-graph width in dots (at 2x = 94 px: tick, y-axis, gap, 43 bars, right margin)
/// and the gutter between the two columns (`94 + 10 + 94 = 198`, the screen content's width).
const DISK_GRID_COLS: usize = 47;
const DISK_GRID_BARS: usize = DISK_GRID_COLS - 4;
const DISK_COL_W: f32 = (DISK_GRID_COLS * 2) as f32;
const DISK_COL_GAP: f32 = 10.0;
/// Each mini-graph cell's header (`C:` + `100%`) plus gap before its dot grid.
const DISK_HDR_H: f32 = 9.0;

/// Geometry for the disk panel's 2-column grid of per-disk mini-graphs (when there are 2+ disks).
struct DiskLayout {
    count: usize,
    /// Dot rows per mini-graph (at 2x): `rows - 1` data rows + 1 axis row.
    rows: usize,
    /// Vertical gap between consecutive grid rows, in panel design pixels.
    gap: f32,
}

impl DiskLayout {
    fn for_item(item: Item, disks: usize) -> Option<DiskLayout> {
        if item != Item::Dsk {
            return None;
        }
        let count = disks.min(MAX_DISKS);
        if count < 2 {
            return None;
        }
        let (rows, gap) = match count {
            2 => (29, 0.0),     // 1 row of 2: 58 px graphs + 9 px header = 67 px, fits in PANEL_H
            3..=6 => (11, 6.0), // 22 px graphs + 9 px header = 31 px per row
            _ => (10, 5.0),     // 20 px graphs + 9 px header = 29 px per row (7..=8 disks)
        };
        Some(DiskLayout { count, rows, gap })
    }

    fn cell_h(&self) -> f32 {
        DISK_HDR_H + (self.rows * 2) as f32
    }

    /// Total height of the mini-graph grid in panel design pixels.
    fn total_h(&self) -> f32 {
        let grid_rows = self.count.div_ceil(2);
        grid_rows as f32 * self.cell_h() + (grid_rows - 1) as f32 * self.gap
    }

    /// Top-left of disk `i`'s cell, relative to `(cx, cy + GRAPH_DY)`.
    fn cell_pos(&self, i: usize) -> (f32, f32) {
        let col = i % 2;
        let row = i / 2;
        (col as f32 * (DISK_COL_W + DISK_COL_GAP), row as f32 * (self.cell_h() + self.gap))
    }
}

/// Extra height the disk panel's top screen needs beyond [`PANEL_H`] for the per-disk grid.
fn screen_extra(item: Item, disks: usize) -> i32 {
    // Footer normally starts at `cy + 102` (76 px below `cy + GRAPH_DY`). Leave 8 px above it.
    DiskLayout::for_item(item, disks).map(|d| (d.total_h() as i32 + 8 - 76).max(0)).unwrap_or(0)
}

/// The panel's height in its design pixels: the screen (grown when showing multiple disks), and
/// for a metric with a process list, the list's part of the body under it.
pub fn panel_h(item: Item, disks: usize) -> i32 {
    PANEL_H + screen_extra(item, disks) + if has_list(item) { LIST_H } else { 0 }
}

/// The panel canvas's size in device pixels: the panel and the room for its shadow.
pub fn panel_size(k: i32, item: Item, disks: usize) -> (usize, usize) {
    (((PANEL_W + 2 * PANEL_MARGIN) * k) as usize, ((panel_h(item, disks) + 2 * PANEL_MARGIN) * k) as usize)
}

/// Draws `item`'s panel on `c` ([`panel_size`]), with its process list as `list` says; the
/// panel's top left is at (`PANEL_MARGIN`, `PANEL_MARGIN`): [`panel_back`] then [`panel_front`].
pub fn panel(c: &mut Canvas, k: i32, pal: &Palette, m: &Model, item: Item, list: &ListView) {
    let disks = if item == Item::Dsk { m.disks.len() } else { 0 };
    panel_back(c, k, pal, item, disks);
    panel_front(c, k, pal, m, item, list);
}

/// The screen's glass from the panel's edges, and the ring round it.
const GLASS_IN: f32 = 7.0;
const RING: f32 = 3.0;
/// The Task Manager key's pocket: the key stands where the glass's top-left corner would be, the
/// ring carried round it at the ring's own width (under the key's wall too), so the glass is cut
/// back by the pocket; the pocket's corner on the glass is the key's own, a ring's width out. The
/// screen's content starts `KEY_HEAD` lower than it would without the pocket, clear of it.
const POCKET_W: f32 = KEY_W + RING;
const POCKET_H: f32 = KEY_H + KEY_WALL + RING;
const POCKET_R: f32 = KEY_R + RING;
const KEY_HEAD: f32 = 5.0;

/// The screen's glass and where its content goes: (x, y, width) of the content.
fn screen_box(extra: i32) -> (f32, f32, f32, f32, f32, f32, f32) {
    let (px, py) = (PANEL_MARGIN as f32, PANEL_MARGIN as f32);
    let (gx, gy, gw, gh) = (px + GLASS_IN, py + GLASS_IN, PANEL_W as f32 - 2.0 * GLASS_IN, (PANEL_H + extra) as f32 - 2.0 * GLASS_IN);
    (gx, gy, gw, gh, gx + 6.0, gy + 6.0 + KEY_HEAD, gw - 12.0)
}

/// What of `item`'s panel never changes, drawn over the whole of `c`: its shadow, the plastic and
/// what's engraved in it, the windows' rings and glass, the graph's grid and axis labels.
pub fn panel_back(c: &mut Canvas, k: i32, pal: &Palette, item: Item, disks: usize) {
    c.clear();
    let mut pen = Pen { c, k: k as f32, pal };
    let (px, py) = (PANEL_MARGIN as f32, PANEL_MARGIN as f32);
    let extra = screen_extra(item, disks);
    let (pw, ph) = (PANEL_W as f32, panel_h(item, disks) as f32);

    // 0 9px 27px shadow
    let mut sh = Path::new();
    sh.poly(raster::round_rect(px, py + 9.0, pw, ph, 7.5));
    let mut sm = pen.mask(&sh);
    sm.blur((9 * k / 2) as usize);
    for y in 0..pen.c.h as i32 {
        for x in 0..pen.c.w as i32 {
            let a = sm.at(x, y);
            if a > 0.003 {
                pen.c.dot(x, y, pal.panel_shadow, a);
            }
        }
    }
    let mut body = Path::new();
    body.poly(raster::round_rect(px, py, pw, ph, 7.5));
    pen.plate(&body, py, py + ph);

    if has_list(item) {
        list_back(&mut pen, px, py + extra as f32);
    }

    // the screen, in its ring; the glass's top-left corner is the Task Manager key's pocket
    let (gx, gy, gw, gh, cx, cy, cw) = screen_box(extra);
    let rr = |x: f32, y: f32, w: f32, h: f32, r: f32| {
        let mut p = Path::new();
        p.poly(raster::round_rect(x, y, w, h, r));
        p
    };
    pen.fill(&rr(gx, gy + 4.0, gw, gh, 3.0), pal.panel_ring_lip);
    pen.fill(&rr(gx - RING, gy - RING, gw + 2.0 * RING, gh + 2.0 * RING, 6.0), pal.panel_ring);
    let gls = poly(&[(POCKET_W, 0.0, 3.0), (gw, 0.0, 3.0), (gw, gh, 3.0), (0.0, gh, 3.0), (0.0, POCKET_H, 3.0), (POCKET_W, POCKET_H, POCKET_R)], gx, gy);
    pen.fill_grad(&gls, &[(gy, pal.glass_top), (gy + gh, pal.glass_bottom)]);
    pen.glass_detail(&gls);
    let net = item == Item::Net;
    if let Some(dl) = DiskLayout::for_item(item, disks) {
        for i in 0..dl.count {
            let (dx, dy) = dl.cell_pos(i);
            pen.grid(cx + dx, cy + GRAPH_DY + dy + DISK_HDR_H, DISK_GRID_COLS, dl.rows, 2);
        }
    } else {
        pen.grid(cx, cy + GRAPH_DY, 66, 20, 3);
        // the axis labels
        let (a0, a1, a2) = (lcd::text("60S", false, 0), lcd::text(if net { "1M/S" } else { "70%" }, false, 0), lcd::text("NOW", false, 0));
        let free = cw - (a0.w + a1.w + a2.w) as f32;
        let ay = cy + 89.0;
        pen.bitmap(&a0, cx, ay, 1);
        pen.bitmap(&a1, cx + a0.w as f32 + libm::floorf(free / 2.0), ay, 1);
        pen.bitmap(&a2, cx + cw - a2.w as f32, ay, 1);
    }
}

/// What of `item`'s panel changes, over its [`panel_back`]: the headline, the graph, the footer,
/// the process list and its keys.
pub fn panel_front(c: &mut Canvas, k: i32, pal: &Palette, m: &Model, item: Item, list: &ListView) {
    let mut pen = Pen { c, k: k as f32, pal };
    let (px, py) = (PANEL_MARGIN as f32, PANEL_MARGIN as f32);
    let disks = if item == Item::Dsk { m.disks.len() } else { 0 };
    let extra = screen_extra(item, disks);
    let (_, _, _, _, cx, cy, cw) = screen_box(extra);
    let net = item == Item::Net;
    let val = value(m, item);
    // headline: the name, scaled 2x, and the value, on the same baseline
    let name = lcd::text(item.name(), !net && val > HOT, 0);
    pen.bitmap(&name, cx, cy + 7.0, 2);
    if item == Item::Dsk && m.disks.len() == 1 {
        let lbl = lcd::text(&fit_name(&m.disks[0].label, 4), val > HOT, 0);
        pen.bitmap(&lbl, cx + name.w as f32 * 2.0 + 4.0, cy + 14.0, 1);
    }
    if net {
        let b = lcd::text("LOG", false, 0);
        pen.bitmap(&b, cx + cw - b.w as f32, cy + 14.0, 1);
    } else {
        let r = lcd::readout(&pct_text(val), "888%", &LARGE, false, 0).scaled(PANEL_DIGITS);
        pen.readout(&r, cx + cw - libm::ceilf(r.w), cy);
    }

    // per-disk 2-column grid of 2x bar graphs when 2+ disks, otherwise 3x with axes
    if let Some(dl) = DiskLayout::for_item(item, disks) {
        let dh = dl.rows as i32 - 1;
        for (i, d) in m.disks.iter().take(dl.count).enumerate() {
            let (dx, dy) = dl.cell_pos(i);
            let (x, y) = (cx + dx, cy + GRAPH_DY + dy);
            let now = d.series.now();
            let is_hot = now > HOT;
            let lbl = lcd::text(&fit_name(&d.label, 6), is_hot, 0);
            pen.bitmap(&lbl, x, y, 1);
            let pct = format!("{}%", pct_text(now));
            let pb = lcd::text(&pct, is_hot, 0);
            pen.bitmap(&pb, x + DISK_COL_W - lcd::text_w(&pct) as f32, y, 1);

            let mut b = Bitmap::new(DISK_GRID_COLS, dl.rows);
            let vals = d.series.last(DISK_GRID_BARS);
            let x0 = 3 + DISK_GRID_BARS as i32 - vals.len() as i32;
            for (j, &v) in vals.iter().enumerate() {
                if v < 0.5 {
                    continue;
                }
                let bh = (libm::floorf(v.clamp(0.0, 100.0) / 100.0 * dh as f32 + 0.5) as i32).max(1);
                let col_hot = v > HOT;
                let y0 = dh - bh;
                for yy in y0..dh {
                    b.ps(x0 + j as i32, yy, if col_hot { lcd::HOT_PX } else if yy == y0 { lcd::LIT } else { lcd::FILL });
                }
            }
            for yy in 0..=dh {
                b.ps(1, yy, lcd::LIT);
                if yy % 3 == 0 {
                    b.ps(0, yy, lcd::LIT);
                }
            }
            for xx in 1..DISK_GRID_COLS as i32 {
                b.ps(xx, dh, lcd::LIT);
            }
            pen.bitmap(&b, x, y + DISK_HDR_H, 2);
        }
    } else {
        let mut b = Bitmap::new(66, 20);
        match item {
            Item::Net => lcd::net(&mut b, &m.up, &m.dn, 60, 1, 3, 9, 9),
            Item::Dsk => {
                let s = m.disks.first().map(|d| &d.series).unwrap_or(&m.dsk);
                lcd::bars(&mut b, s.last(60), 1, 1, 3, 18, 60);
            }
            _ => lcd::line(&mut b, series(m, item).last(60), 3, 18, 2, true, 60),
        }
        for y in 0..19 {
            b.ps(1, y, lcd::LIT);
            if y % 3 == 0 {
                b.ps(0, y, lcd::LIT);
            }
        }
        if !net {
            for x in 1..66 {
                b.ps(x, 18, lcd::LIT);
                if x % 5 == 2 {
                    b.ps(x, 19, lcd::LIT);
                }
            }
        }
        pen.bitmap(&b, cx, cy + GRAPH_DY, 3);
    }

    // the footer
    let s = &m.last;
    let foot: Vec<Foot> = match item {
        Item::Cpu => {
            let vals = lcd::core_bars(&m.cores, 24);
            let pitch = if vals.len() <= 8 { 6 } else { 5 };
            let mut cb = Bitmap::new((vals.len() * pitch).saturating_sub(1).max(1), FOOT_BARS_H);
            lcd::bars(&mut cb, &vals, pitch as i32 - 1, pitch as i32, 0, FOOT_BARS_H as i32, vals.len());
            let ghz = if s.cpu_mhz > 0.0 { lcd::fixed1(s.cpu_mhz / 1000.0) } else { String::new() };
            vec![Foot::Bars(cb), Foot::Spacer, Foot::Seg(small(&ghz, "8.8")), Foot::Text(lcd::text("GHZ", false, 0))]
        }
        Item::Mem => vec![
            Foot::Text(lcd::text("USED", false, 0)),
            Foot::Spacer,
            Foot::Seg(small(&gb(s.mem_used), "88.8")),
            Foot::Text(lcd::text(&format!("/{}GB", libm::round(s.mem_total as f64 / GB) as u32), false, 0)),
        ],
        Item::Gpu => {
            let mut f = vec![Foot::Text(lcd::text("MEM", false, 0))];
            if s.gpu_mem_total > 0 {
                let tpl = if s.gpu_mem_total as f64 >= 9.95 * GB { "88.8" } else { "8.8" };
                f.push(Foot::Seg(small(&gb(s.gpu_mem_used), tpl)));
                f.push(Foot::Text(lcd::text(&format!("/{}GB", libm::round(s.gpu_mem_total as f64 / GB) as u32), false, 0)));
            } else {
                f.push(Foot::Seg(small("", "8.8")));
            }
            f.push(Foot::Spacer);
            f
        }
        Item::Dsk => vec![
            Foot::Text(lcd::text("RD", false, 0)),
            Foot::Seg(size_rate(s.disk_read / 1024.0)),
            Foot::Text(lcd::text("/S", false, 0)),
            Foot::Spacer,
            Foot::Text(lcd::text("WR", false, 0)),
            Foot::Seg(size_rate(s.disk_write / 1024.0)),
            Foot::Text(lcd::text("/S", false, 0)),
        ],
        _ => vec![
            Foot::Text(lcd::text("NOW", false, 0)),
            Foot::Spacer,
            Foot::Seg(lcd::rate(true, m.up.now()).scaled(PANEL_DIGITS)),
            Foot::Text(lcd::text("/S", false, 0)),
            Foot::Gap(6.0),
            Foot::Seg(lcd::rate(false, m.dn.now()).scaled(PANEL_DIGITS)),
            Foot::Text(lcd::text("/S", false, 0)),
        ],
    };
    let fixed: f32 = foot.iter().map(Foot::w).sum::<f32>() + FOOT_GAP * (foot.len() as f32 - 1.0);
    let spacers = foot.iter().filter(|f| matches!(f, Foot::Spacer)).count().max(1) as f32;
    let sp = libm::floorf(((cw - fixed) / spacers).max(0.0));
    // text and bars end a pixel above the readouts' foot
    let (mut x, fy) = (cx, cy + 102.0 + extra as f32);
    for f in &foot {
        match f {
            Foot::Text(b) => pen.bitmap(b, x, fy + 5.0, 1),
            Foot::Bars(b) => pen.bitmap(b, x, fy + 1.0, 1),
            Foot::Seg(r) => pen.readout(r, x, fy),
            _ => {}
        }
        x += if matches!(f, Foot::Spacer) { sp } else { f.w() } + FOOT_GAP;
    }
    pen.key(px + GLASS_IN, py + GLASS_IN, KEY_W, KEY_H, KEY_R, KEY_WALL, &external_icon(), list.down == Some(PanelKey::TaskMgr));
    if has_list(item) {
        list_front(&mut pen, px, py + extra as f32, m, item, list);
    }
}

// ---- the panel's process list ----
// What can change is on glass; what is fixed (the headings, the row numbers) is engraved in the
// plastic; a key only travels when pressed. Design "P4", X twice, with the colour screen of "S2":
// a cover glass over the LCD and a colour screen, a black mask printed on its back. Programs are
// in one window and services (session 0) in a second under it.

/// The rows in a process list: the programs', then the services'.
pub const LIST_ROWS: usize = 10;
const APP_ROWS: usize = 7;
/// The list's part of the body under the screen: the parting line, each window under its heading.
const LIST_H: i32 = 236;
/// A window of the list: its engraved heading, its glass's top (from the panel's top left), its
/// first row and how many.
struct Window {
    heading: &'static str,
    y: f32,
    first: usize,
    rows: usize,
}
const WINDOWS: [Window; 2] = [
    Window { heading: "TOP PROCESSES", y: LIST_Y, first: 0, rows: APP_ROWS },
    Window { heading: "TOP SERVICES", y: LIST_Y + glass_h(APP_ROWS) + WINDOW_GAP + HEADING_UP, first: APP_ROWS, rows: LIST_ROWS - APP_ROWS },
];
/// The first window's glass's top, under the screen.
const LIST_Y: f32 = PANEL_H as f32 + 29.0;
/// A heading's top above its window's glass, and the plastic between a window and the next heading.
const HEADING_UP: f32 = 17.0;
const WINDOW_GAP: f32 = 10.0;
/// The windows' glass: left edge and width.
const LW_X: f32 = 23.0;
const LW_W: f32 = 169.0;
/// The LCD's bitmap: its width and its inset on the glass.
const LB_W: usize = 163;
const LB_IN: f32 = 3.0;
const ROW_PITCH: i32 = 16;
/// The black printed on the glass's back: its width at the left, over the colour screen, and
/// round the rest of the edge.
const MASK_W: f32 = 24.0;
const MASK_EDGE: f32 = 3.0;
/// A row's icon from the glass's left edge and from its row's top.
const ICON_X: f32 = 6.0;
const ICON_DY: f32 = 2.0;
/// The engraved ticks before the keys: left edge and width.
const TICK_X: f32 = 195.0;
const TICK_W: f32 = 4.0;
/// The keys: left edge, top from its row's top, size, the cap's corner radius, and the side wall
/// under the cap (how far a press takes it).
const KEY_X: f32 = 200.0;
const KEY_DY: f32 = 2.0;
const KEY_W: f32 = 16.0;
const KEY_H: f32 = 10.0;
const KEY_R: f32 = 3.0;
const KEY_WALL: f32 = 2.0;
/// The hold lamp, on the `TOP PROCESSES` heading row: an engraved `HOLD` before the keys' column
/// and, in that column, a round lamp behind a lens of the cover glass's black. The lens's left
/// edge, its top below the heading's, its diameter, and how far its glow reaches over the plastic.
const HOLD: &str = "HOLD";
const LAMP_X: f32 = 205.0;
const LAMP_DY: f32 = 1.0;
const LAMP_D: i32 = 6;
const LAMP_GLOW: f32 = 9.0;
/// Bitmap columns: a name's and its characters, the bar's left and (for a one-letter unit) width,
/// the value's right edge.
const NAME_X: i32 = 24;
const NAME_CHARS: usize = 9;
const BAR_X: i32 = 86;
const BAR_W: i32 = 40;
const VAL_R: i32 = 160;
/// A row's text: its top from the row's top.
const TEXT_DY: i32 = 4;

/// A window's glass height for `rows` rows.
const fn glass_h(rows: usize) -> f32 {
    (rows as i32 * ROW_PITCH) as f32 + 2.0 * LB_IN
}

/// Row `i`'s window.
fn window_of(i: usize) -> &'static Window {
    WINDOWS.iter().find(|w| i < w.first + w.rows).unwrap_or(&WINDOWS[WINDOWS.len() - 1])
}

/// Row `i`'s top, from the panel's top left.
fn row_top(i: usize) -> f32 {
    let w = window_of(i);
    w.y + LB_IN + ((i - w.first) as i32 * ROW_PITCH) as f32
}

/// Whether `item`'s panel lists processes (the network's can't: Windows doesn't count traffic
/// per process without administrator rights).
pub fn has_list(item: Item) -> bool {
    matches!(item, Item::Cpu | Item::Mem | Item::Gpu | Item::Dsk)
}

/// A pressable key on a panel: one of the process list's kill keys, or the Task Manager key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PanelKey {
    Row(usize),
    TaskMgr,
}

/// What the list shows besides the readings.
#[derive(Clone, Default)]
pub struct ListView {
    /// The programs on the rows, top first: [`APP_ROWS`] programs, then services; a row with no
    /// program, or whose program has ended, is blank.
    pub rows: Vec<String>,
    /// The selected row.
    pub sel: Option<usize>,
    /// A row whose program couldn't be ended.
    pub denied: Option<usize>,
    /// The key held down.
    pub down: Option<PanelKey>,
    /// Whether the list's sort order is currently held still (lights the `HOLD` lamp).
    pub held: bool,
    /// The rows' programs' icons, none for a program without a readable one.
    pub icons: Vec<Option<Icon>>,
}

/// Whether a point in the panel (design pixels from the panel's top left) is over the process
/// list or its kill keys (where the row order holds still).
pub fn in_list(item: Item, disks: usize, x: f32, y: f32) -> bool {
    if !has_list(item) || !(0.0..PANEL_W as f32).contains(&x) {
        return false;
    }
    let y = y - screen_extra(item, disks) as f32;
    let last = &WINDOWS[WINDOWS.len() - 1];
    (WINDOWS[0].y - 2.0..last.y + glass_h(last.rows) + 2.0).contains(&y)
}

/// The key at a point in the panel (design pixels from the panel's top left): the Task Manager
/// key on every panel, anywhere in its pocket and the ring round it, or a list row's whole height
/// across its kill key and the tick before it.
pub fn key_at(item: Item, disks: usize, x: f32, y: f32) -> Option<PanelKey> {
    let pocket = GLASS_IN - RING;
    if (pocket..GLASS_IN + POCKET_W).contains(&x) && (pocket..GLASS_IN + POCKET_H).contains(&y) {
        return Some(PanelKey::TaskMgr);
    }
    if !has_list(item) || !(TICK_X..KEY_X + KEY_W + 2.0).contains(&x) {
        return None;
    }
    let y = y - screen_extra(item, disks) as f32;
    (0..LIST_ROWS).find(|&i| (row_top(i) + 1.0..row_top(i) + 1.0 + ROW_PITCH as f32).contains(&y)).map(PanelKey::Row)
}

/// The list's rows as the readings stand: the top programs by `item`, then the top services,
/// each part filled out with blank rows.
pub fn ranking(m: &Model, item: Item) -> Vec<String> {
    let top = |service: bool, n: usize| {
        let mut v: Vec<(f64, &str)> = m.last.procs.iter().filter(|p| p.service == service).map(|p| (proc_value(p, item), p.name.as_str())).collect();
        v.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(core::cmp::Ordering::Equal).then(a.1.cmp(b.1)));
        let mut names: Vec<String> = v.into_iter().take(n).map(|(_, n)| String::from(n)).collect();
        names.resize(n, String::new());
        names
    };
    let mut rows = top(false, APP_ROWS);
    rows.extend(top(true, LIST_ROWS - APP_ROWS));
    rows
}

/// Row `i`'s program in the latest readings: a program for the programs' rows, a service for the
/// services'.
pub fn row_proc<'a>(m: &'a Model, rows: &[String], i: usize) -> Option<&'a Proc> {
    let name = rows.get(i)?;
    m.last.procs.iter().find(|p| p.name == *name && p.service == (i >= APP_ROWS))
}

fn proc_value(p: &Proc, item: Item) -> f64 {
    match item {
        Item::Cpu => p.cpu as f64,
        Item::Mem => p.mem as f64,
        Item::Gpu => p.gpu as f64,
        _ => p.io,
    }
}

/// What a full bar is: the whole machine's CPU or GPU, all the memory, all programs' I/O.
fn whole(m: &Model, item: Item) -> f64 {
    match item {
        Item::Mem => m.last.mem_total as f64,
        Item::Dsk => m.last.procs.iter().map(|p| p.io).sum(),
        _ => 100.0,
    }
}

/// The bars' width for `item`: what its unit's width leaves (a rate's `/S` takes from it).
fn bar_w(item: Item) -> i32 {
    let unit = proc_text(0.0, item).1;
    BAR_W - (lcd::text_w(unit) as i32 - lcd::text_w("%") as i32)
}

/// A value as at most three digits and a point, and its unit.
fn proc_text(v: f64, item: Item) -> (String, &'static str) {
    match item {
        Item::Mem => {
            let (t, u) = lcd::fmt3((v / (1024.0 * 1024.0)) as f32);
            (t, ["M", "G", "T"][u])
        }
        Item::Dsk => {
            let (t, u) = lcd::fmt3((v / 1024.0) as f32);
            (t, ["K/S", "M/S", "G/S"][u])
        }
        _ => (if v < 99.95 { lcd::fixed1(v as f32) } else { String::from("100") }, "%"),
    }
}

/// A name in capitals cut to `n` characters (a `~` for the rest).
fn fit_name(name: &str, n: usize) -> String {
    let up: String = name.chars().map(|c| if c.is_ascii() { c.to_ascii_uppercase() } else { '?' }).collect();
    if up.len() > n {
        let mut t = String::from(&up[..n - 1]);
        t.push('~');
        t
    } else {
        up
    }
}

fn text_at(b: &mut Bitmap, s: &str, x: i32, y: i32, v: u8) {
    let t = lcd::text(s, false, 0);
    for ty in 0..t.h {
        for tx in 0..t.w {
            if t.a[ty * t.w + tx] != lcd::OFF {
                b.ps(x + tx as i32, y + ty as i32, v);
            }
        }
    }
}

fn text_right(b: &mut Bitmap, s: &str, xr: i32, y: i32, v: u8) {
    text_at(b, s, xr - lcd::text_w(s) as i32, y, v);
}

/// The Task Manager key's legend, another program: a box open at its top right and an arrow out of
/// it, 6 x 6 like the kill keys' so it sits on its cap as theirs does, the box and the arrow's head
/// in whole pixels and its shaft through pixel centres.
fn external_icon() -> Path {
    let mut p = Path::new();
    // the box (top stub, left, bottom, right stub), then the arrow's head
    for (x, y, w, h) in [(0.0, 1.0, 2.0, 1.0), (0.0, 1.0, 1.0, 5.0), (0.0, 5.0, 5.0, 1.0), (4.0, 4.0, 1.0, 2.0), (3.0, 0.0, 3.0, 1.0), (5.0, 0.0, 1.0, 3.0)] {
        p.poly(raster::rect_path(x, y, w, h));
    }
    raster::stroke_polyline(&mut p, &[(2.0, 4.0), (5.5, 0.5)], 1.1);
    p
}

/// Turns columns `x0..x1` of rows `y0..=y1` over: set pixels off, the rest lit.
fn invert(b: &mut Bitmap, x0: i32, x1: i32, y0: i32, y1: i32) {
    for y in y0.max(0)..=y1.min(b.h as i32 - 1) {
        for x in x0.max(0)..x1.min(b.w as i32) {
            let i = y as usize * b.w + x as usize;
            b.a[i] = if b.a[i] == lcd::OFF { lcd::LIT } else { lcd::OFF };
        }
    }
}

/// Window `w`'s LCD bitmap: a row per program.
fn list_bitmap(m: &Model, item: Item, v: &ListView, w: &Window) -> Bitmap {
    let mut b = Bitmap::new(LB_W, w.rows * ROW_PITCH as usize);
    let (whole, bar_w) = (whole(m, item), bar_w(item));
    for i in w.first..w.first + w.rows {
        let t = (i - w.first) as i32 * ROW_PITCH;
        let y = t + TEXT_DY;
        let Some(p) = row_proc(m, &v.rows, i) else { continue };
        let val = proc_value(p, item);
        let share = if whole > 0.0 { (val / whole).clamp(0.0, 1.0) } else { 0.0 };
        // all programs' I/O has no capacity to run hot against
        let hot = item != Item::Dsk && share * 100.0 > HOT as f64;
        text_at(&mut b, &fit_name(&p.name, NAME_CHARS), NAME_X, y, if hot { lcd::HOT_PX } else { lcd::LIT });
        if v.denied == Some(i) {
            text_right(&mut b, "ACCESS DENIED", VAL_R, y, lcd::LIT);
        } else {
            // the text's middle rows of bar over a dotted track on its last, the bar's length the
            // share on a square-root scale
            let track = lcd::GLYPH_H as i32 - 1;
            for x in (0..bar_w).step_by(2) {
                b.ps(BAR_X + x, y + track, lcd::DIVIDER);
            }
            let len = (libm::round(libm::sqrt(share) * bar_w as f64) as i32).clamp(1, bar_w);
            for x in BAR_X..BAR_X + len {
                for r in 1..track {
                    b.ps(x, y + r, if hot { lcd::HOT_PX } else if r == 1 { lcd::LIT } else { lcd::FILL });
                }
            }
            let (num, unit) = proc_text(val, item);
            let ux = VAL_R - 1 - lcd::text_w(unit) as i32;
            text_at(&mut b, unit, ux, y, lcd::LIT);
            text_right(&mut b, &num, ux - 1, y, lcd::LIT);
        }
        if v.sel == Some(i) {
            invert(&mut b, NAME_X - 2, VAL_R + 3, t + 1, t + ROW_PITCH - 2);
        }
    }
    b
}

/// The list's part of the body that never changes: a parting line under the screen; for each
/// window its engraved heading and row numbers, its ring and glass; the engraved tick before
/// each key. (px, py) is the panel's top left.
fn list_back(pen: &mut Pen, px: f32, py: f32) {
    let pal = *pen.pal;
    let line = |y: f32| {
        let mut p = Path::new();
        p.poly(raster::rect_path(px + 3.0, py + y, PANEL_W as f32 - 6.0, 1.0));
        p
    };
    pen.fill(&line(PANEL_H as f32 + 2.0), pal.plate_edge_bottom);
    pen.fill(&line(PANEL_H as f32 + 3.0), pal.plate_edge_top);
    let f = Face::new();
    // the hold lamp, dark, and its engraved legend on the first heading row
    let hold_y = py + WINDOWS[0].y - HEADING_UP;
    pen.letter(&f, HOLD, px + KEY_X - 5.0 - f.width(HOLD), hold_y);
    lamp(pen, px + LAMP_X, hold_y + LAMP_DY, false);
    let rr = |x: f32, y: f32, w: f32, h: f32, r: f32| {
        let mut p = Path::new();
        p.poly(raster::round_rect(x, y, w, h, r));
        p
    };
    for w in &WINDOWS {
        pen.letter(&f, w.heading, px + 8.0, py + w.y - HEADING_UP);
        // the row numbers' capitals beside the rows' text
        for i in w.first..w.first + w.rows {
            let n = format!("{}", i - w.first + 1);
            pen.letter(&f, &n, px + LW_X - 4.0 - f.width(&n), py + row_top(i) + TEXT_DY as f32);
        }
        // the window: the highlight under its ring, the ring, the glass
        let (wx, wy, h) = (px + LW_X, py + w.y, glass_h(w.rows));
        pen.fill(&rr(wx, wy + 2.0, LW_W, h, 2.0), pal.panel_ring_lip);
        pen.fill(&rr(wx - 2.0, wy - 2.0, LW_W + 4.0, h + 4.0, 4.0), pal.panel_ring);
        let gls = rr(wx, wy, LW_W, h, 2.0);
        pen.fill_grad(&gls, &[(wy, pal.glass_top), (wy + h, pal.glass_bottom)]);
        pen.glass_detail(&gls);
    }

    // the ticks tying each key to its row
    let mut ticks = Path::new();
    for i in 0..LIST_ROWS {
        ticks.poly(raster::rect_path(px + TICK_X, py + row_top(i) + KEY_DY + KEY_H / 2.0, TICK_W, 1.0));
    }
    pen.engrave(&ticks);
}

/// A disc of whole design pixels, `d` across, its box's top left at (x, y): sharp at any scale.
fn pixel_disc(x: f32, y: f32, d: i32) -> Path {
    let r = d as f32 / 2.0;
    let mut p = Path::new();
    for i in 0..d {
        let dy = i as f32 + 0.5 - r;
        let inset = libm::floorf(r - libm::sqrtf(r * r - dy * dy) + 0.5);
        p.poly(raster::rect_path(x + inset, y + i as f32, d as f32 - 2.0 * inset, 1.0));
    }
    p
}

/// The hold lamp, its lens's box's top left at (x, y): the highlight under its bezel, the bezel
/// and the lens with a glint along its top; lit, the lamp behind it, its bright middle and its
/// glow on the plastic.
fn lamp(pen: &mut Pen, x: f32, y: f32, lit: bool) {
    let pal = *pen.pal;
    if lit {
        let k = pen.k;
        let (cx, cy, reach) = ((x + LAMP_D as f32 / 2.0) * k, (y + LAMP_D as f32 / 2.0) * k, LAMP_GLOW * k);
        for gy in (cy - reach) as i32..(cy + reach) as i32 {
            for gx in (cx - reach) as i32..(cx + reach) as i32 {
                let (dx, dy) = (gx as f32 + 0.5 - cx, gy as f32 + 0.5 - cy);
                let d = libm::sqrtf(dx * dx + dy * dy) / reach;
                if d < 1.0 {
                    pen.c.dot(gx, gy, pal.app_deny, 0.55 * (1.0 - d) * (1.0 - d));
                }
            }
        }
    }
    pen.fill(&pixel_disc(x - 1.0, y, LAMP_D + 2), pal.panel_ring_lip);
    pen.fill(&pixel_disc(x - 1.0, y - 1.0, LAMP_D + 2), pal.panel_ring);
    pen.fill(&pixel_disc(x, y, LAMP_D), if lit { pal.app_deny } else { pal.cover_mask });
    let mut glint = Path::new();
    glint.poly(raster::rect_path(x + 1.0, y, LAMP_D as f32 - 2.0, 1.0));
    pen.fill(&glint, pal.cover_edge);
    if lit {
        let mut core = Path::new();
        core.poly(raster::rect_path(x + 2.0, y + 2.0, LAMP_D as f32 - 4.0, LAMP_D as f32 - 4.0));
        pen.fill(&core, pal.app_sel.with_alpha(0.6));
    }
}

/// The list's moving parts: the hold lamp, the windows' content and the keys (one may be held
/// down).
fn list_front(pen: &mut Pen, px: f32, py: f32, m: &Model, item: Item, v: &ListView) {
    if v.held {
        lamp(pen, px + LAMP_X, py + WINDOWS[0].y - HEADING_UP + LAMP_DY, true);
    }
    for w in &WINDOWS {
        let (gx, gy) = (px + LW_X, py + w.y);
        pen.bitmap(&list_bitmap(m, item, v, w), gx + LB_IN, gy + LB_IN, 1);
        cover(pen, gx, gy, v, w);
    }
    // the keys' legend, a multiplication sign like a calculator's
    let mut x = Path::new();
    raster::stroke_polyline(&mut x, &[(0.75, 0.75), (5.25, 5.25)], 1.5);
    raster::stroke_polyline(&mut x, &[(5.25, 0.75), (0.75, 5.25)], 1.5);
    for i in 0..LIST_ROWS {
        pen.key(px + KEY_X, py + row_top(i) + KEY_DY, KEY_W, KEY_H, KEY_R, KEY_WALL, &x, v.down == Some(PanelKey::Row(i)));
    }
}

/// Window `w`'s cover glass print and the colour screen under it, over the LCD: the black mask
/// (the colour screen's black is the same, so an icon has no tile round it), the icons, the lit
/// top edge ([`panel_glare`] adds the reflection). (gx, gy) is the glass's top left.
fn cover(pen: &mut Pen, gx: f32, gy: f32, v: &ListView, w: &Window) {
    let pal = *pen.pal;
    let h = glass_h(w.rows);
    let mut mask = Path::new();
    mask.poly(raster::round_rect(gx, gy, LW_W, h, 2.0));
    let mut hole = raster::rect_path(gx + MASK_W, gy + MASK_EDGE, LW_W - MASK_W - MASK_EDGE, h - 2.0 * MASK_EDGE);
    hole.reverse();
    mask.poly(hole);
    pen.fill(&mask, pal.cover_mask);
    for i in w.first..(w.first + w.rows).min(v.rows.len()) {
        if v.rows[i].is_empty() {
            continue;
        }
        let t = gy + LB_IN + ((i - w.first) as i32 * ROW_PITCH) as f32;
        if v.sel == Some(i) {
            let mut cell = Path::new();
            cell.poly(raster::rect_path(gx + MASK_EDGE, t + 1.0, MASK_W - 2.0 * MASK_EDGE, (ROW_PITCH - 2) as f32));
            pen.fill(&cell, pal.app_sel);
        }
        let (x, y) = (gx + ICON_X, t + ICON_DY);
        match v.icons.get(i).copied().flatten() {
            _ if v.denied == Some(i) => pen.glyph(&PADLOCK, x, y, pal.app_deny),
            Some(icon) => pen.icon_pixels(&icon, icons::SIZE, x, y),
            // on a lit cell, the screen's own black
            None => pen.glyph(&COG, x, y, if v.sel == Some(i) { pal.cover_mask } else { pal.app_none }),
        }
    }
    let mut edge = Path::new();
    edge.poly(raster::rect_path(gx + 1.0, gy, LW_W - 2.0, 1.0));
    pen.fill(&edge, pal.cover_edge);
}

/// The list's windows together on their panel (design pixels from the panel's top left): x, y,
/// width, height.
pub fn list_glass(item: Item, disks: usize) -> (f32, f32, f32, f32) {
    let last = &WINDOWS[WINDOWS.len() - 1];
    (LW_X, WINDOWS[0].y + screen_extra(item, disks) as f32, LW_W, last.y + glass_h(last.rows) - WINDOWS[0].y)
}

/// The reflection on the list windows' cover glass, over `item`'s panel as drawn on `c`: like a
/// window behind the viewer, the upper glass a shade lighter, fading out at a horizon, and a
/// glint on the top edge. `at` is where the pointer is from the windows' middle, -1..=1 each way
/// (0, 0 at rest): the horizons rise and fall with it, the glints follow it across.
pub fn panel_glare(c: &mut Canvas, k: i32, pal: &Palette, item: Item, disks: usize, at: (f32, f32)) {
    if !has_list(item) {
        return;
    }
    let extra = screen_extra(item, disks) as f32;
    let mut pen = Pen { c, k: k as f32, pal };
    for w in &WINDOWS {
        reflection(&mut pen, PANEL_MARGIN as f32 + LW_X, PANEL_MARGIN as f32 + w.y + extra, glass_h(w.rows), at);
    }
}

/// One window's reflection: its glass's top left and height.
fn reflection(pen: &mut Pen, gx: f32, gy: f32, h: f32, at: (f32, f32)) {
    let pal = *pen.pal;
    let hy = (gy + h * (0.395 + 0.32 * at.1)).clamp(gy + 6.0, gy + h - 6.0);
    let mut upper = Path::new();
    upper.poly(raster::round_rect(gx, gy, LW_W, hy - gy, 2.0));
    // fading as 1 - t^3 down to the horizon, in enough stops that no kink shows
    let stops: Vec<(f32, Rgba)> = (0..=GLARE_STOPS)
        .map(|i| {
            let t = i as f32 / GLARE_STOPS as f32;
            (gy + (hy - gy) * t, pal.cover_glare.with_alpha(1.0 - t * t * t))
        })
        .collect();
    pen.fill_grad(&upper, &stops);
    // the glint: the top edge lit most where the pointer is, falling off smoothly each side, a
    // device pixel at a time
    let k = pen.k;
    let (cx, reach) = ((gx + LW_W / 2.0 + at.0 * 99.0) * k, 35.0 * k);
    let edge = Rgba { a: (pal.cover_edge.a * GLINT).min(1.0), ..pal.cover_edge };
    let (x0, x1) = (((gx + 2.0) * k) as i32, ((gx + LW_W - 2.0) * k) as i32);
    for y in (gy * k) as i32..((gy + 1.0) * k) as i32 {
        for x in x0..x1 {
            let d = (x as f32 + 0.5 - cx) / reach;
            if d.abs() < 1.0 {
                pen.c.dot(x, y, edge, (1.0 - d * d) * (1.0 - d * d));
            }
        }
    }
}

/// The colour stops of the glare's fade, and how much brighter than the lit edge the glint is.
const GLARE_STOPS: usize = 10;
const GLINT: f32 = 2.4;

/// The colour screen's own icons, [`icons::SIZE`] square, a row a number (its top bit at the
/// left): a program without a readable icon, and one that couldn't be ended.
const COG: [u16; icons::SIZE] = [
    0b000011110000,
    0b010111111010,
    0b001111111100,
    0b011110011110,
    0b011100001110,
    0b111000000111,
    0b111000000111,
    0b011100001110,
    0b011110011110,
    0b001111111100,
    0b010111111010,
    0b000011110000,
];
const PADLOCK: [u16; icons::SIZE] = [
    0b000111111000,
    0b001110011100,
    0b001100001100,
    0b001100001100,
    0b001100001100,
    0b011111111110,
    0b011111111110,
    0b011110011110,
    0b011110011110,
    0b011111011110,
    0b011111111110,
    0b001111111100,
];
