//! The strip in Pulse's look (the approved design "Counter, three rows"; one design pixel = one
//! CSS pixel of the mock): one cover glass in its ring over a colour screen (the album cover, the
//! app's icon a badge on its corner) and an LCD (title, artist, then meter, elapsed, timeline and
//! length), with three Pulse keys in a notch cut from the glass's top right. Drawn by `pk_lcd`'s
//! rasterizer in the theme Pulse is set to, `k` device pixels a design pixel, into a layered
//! window or a PNG (`--preview-render`).
use crate::app;
use crate::fft::BANDS;
use crate::pixfont;
use crate::smtc::MediaSnapshot;
use crate::text;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::ptr::null;
use pk_lcd::icon;
use pk_lcd::lcd::{self, Bitmap, DIVIDER, DOWN, DOWN_FILL, FILL, GHOST, LIT, Readout, SMALL};
use pk_lcd::pen::Pen;
use pk_lcd::raster::{self, Canvas, Mask, Path};
use pk_lcd::surface::Surface;
use pk_lcd::theme::{Palette, Rgba};
use pk_windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICBitmapSource, IWICImagingFactory, WICBitmapDitherTypeNone,
    WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use pk_windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows_core::Interface;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::{DeleteObject, HGDIOBJ};

/// The strip's width in design pixels; its height is a Pulse bar's, `pk_lcd::BAR_H`.
pub const W: i32 = 322;

/// The notch: the glass's wall and floor where the keys stand.
const NX: f32 = 270.0;
const NY: f32 = 17.0;
/// The glass, the ring round it (a pixel out), and the LCD's opening in the black printed on the
/// glass's back.
const GLASS: [(f32, f32, f32); 6] = [(5.0, 4.0, 1.5), (NX, 4.0, 1.5), (NX, NY, 1.5), (317.0, NY, 1.5), (317.0, 39.0, 1.5), (5.0, 39.0, 1.5)];
const RING: [(f32, f32, f32); 6] =
    [(4.0, 3.0, 2.5), (NX + 1.0, 3.0, 2.5), (NX + 1.0, NY - 1.0, 0.5), (318.0, NY - 1.0, 2.5), (318.0, 40.0, 2.5), (4.0, 40.0, 2.5)];
const OPEN: [(f32, f32); 6] = [(40.0, 6.0), (NX - 2.0, 6.0), (NX - 2.0, NY + 2.0), (315.0, NY + 2.0), (315.0, 37.0), (40.0, 37.0)];
/// The app's icon on the colour screen: its pixels a side, and the size it's read at first.
const BADGE: usize = 8;
const BADGE_READ: u32 = 32;
/// The colour screen: the cover's top left and size, one picture pixel a design pixel.
const CX: f32 = 7.0;
const CY: f32 = 6.0;
const CN: usize = 31;
/// The LCD's dots start here; columns and rows below are counted from it.
const OX: f32 = 40.0;
const OY: f32 = 6.0;
const COLS: i32 = 275;
/// The title (the pixel font at twice the dot size, else 11 px glyphs) and the artist's row.
const TITLE_W: usize = (NX - 2.0 - OX - 4.0) as usize;
const ARTIST_W: usize = 258;
const ARTIST_ROW: f32 = 13.0;
/// The hover underline under the title.
const UNDERLINE_ROW: i32 = 11;
/// The bottom row: the meter's bars, the readouts' top, the timeline's top.
const METER_X: i32 = 2;
const METER_BW: i32 = 2;
const METER_PITCH: i32 = 3;
const METER_ROWS: i32 = 9;
const SEG_ROW: f32 = 20.0;
const TRACK_ROW: i32 = 23;
/// The play and pause annunciators, under the keys.
const ANN: (f32, f32) = (265.0, 13.0);
/// The reflection: its horizon (in the glass's height), its fade's stops, the glint's reach each
/// way and how much brighter than the lit edge it is.
const GLARE_HORIZON: f32 = 0.395;
const GLARE_STOPS: usize = 10;
const GLINT_REACH: f32 = 23.0;
const GLINT: f32 = 2.4;
/// What stands in the length's place for live media.
const LIVE: &str = "LIVE";
/// Every time has these cells: minutes up to 999.
const CLOCK: &str = "888:88";
/// The keys: left edges, top, size, and the areas that take their clicks.
const KEY_X: [f32; 3] = [273.0, 289.0, 305.0];
const KEY_Y: f32 = 4.0;
const KEY_W: f32 = 13.0;
const KEY_H: f32 = 8.0;
const KEY_R: f32 = 2.0;
const KEY_WALL: f32 = 1.0;
pub const KEY_HIT: [(f32, f32, f32, f32); 3] = [(272.0, 0.0, 288.0, 16.0), (288.0, 0.0, 304.0, 16.0), (304.0, 0.0, 320.0, 16.0)];

const PLAY: [&str; 5] = ["100", "110", "111", "110", "100"];
const PAUSE: [&str; 5] = ["101", "101", "101", "101", "101"];
const LEGENDS: [[&str; 5]; 3] = [
    ["10001", "10011", "10111", "10011", "10001"],
    ["1000101", "1100101", "1110101", "1100101", "1000101"],
    ["10001", "11001", "11101", "11001", "10001"],
];

/// What changes from frame to frame.
pub struct Frame<'a> {
    pub media: &'a MediaSnapshot,
    /// The meter's five bands, or none with the meter switched off.
    pub bands: Option<[f32; BANDS]>,
    /// The pointer is on the cover or the title: the title is underlined like a link.
    pub app_hover: bool,
    /// The key held down: 0 previous, 1 play-pause, 2 next.
    pub pressed: Option<usize>,
    /// Where the pointer is along the timeline, 0..=1, while it's on it or dragging.
    pub scrub: Option<f32>,
}

/// The timeline's columns: where it starts in the LCD and how wide it is, after the meter and the
/// elapsed readout and before the length.
fn track() -> (i32, i32, i32, i32) {
    let tw = lcd::readout("", CLOCK, &SMALL, false, 0).w as i32;
    let ex = METER_X + METER_PITCH * 5 - 1 + 4;
    let tx = ex + tw + 4;
    let tot = COLS - 1 - tw;
    (ex, tx, tot - 4 - tx, tot)
}

/// The timeline's hit area in design pixels: 14 rows, the track's 4 rows in it never moving.
pub fn scrub_rect() -> (f32, f32, f32, f32) {
    let (_, tx, tw, _) = track();
    (OX + tx as f32, OY + (TRACK_ROW - 5) as f32, OX + (tx + tw) as f32, OY + (TRACK_ROW + 9) as f32)
}

/// A time in the clock's cells: minutes, then two digits of seconds.
fn clock(sec: f64) -> String {
    let s = if sec.is_finite() && sec > 0.0 { sec as u64 } else { 0 };
    alloc::format!("{}{:02}", (s / 60).min(999), s % 60)
}

fn rows_bitmap(rows: &[&str], v: u8) -> Bitmap {
    let mut b = Bitmap::new(rows[0].len(), rows.len());
    for (y, r) in rows.iter().enumerate() {
        for (x, c) in r.bytes().enumerate() {
            if c == b'1' {
                b.ps(x as i32, y as i32, v);
            }
        }
    }
    b
}

/// A key's legend: its pixels as a path.
fn legend(rows: &[&str; 5]) -> Path {
    let mut p = Path::new();
    for (y, r) in rows.iter().enumerate() {
        for (x, c) in r.bytes().enumerate() {
            if c == b'1' {
                p.poly(raster::rect_path(x as f32, y as f32, 1.0, 1.0));
            }
        }
    }
    p
}

fn glass_path(pts: &[(f32, f32, f32)]) -> Path {
    let mut p = Path::new();
    p.poly(raster::round_poly(pts));
    p
}

/// `s` in the pixel font's capitals, cut with its `~` to fit `max_w` dots; none when the font
/// lacks a character of it.
fn pixel_text(s: &str, max_w: usize) -> Option<Bitmap> {
    let up = s.trim().to_ascii_uppercase();
    if !pixfont::has_glyphs(&up) {
        return None;
    }
    if pixfont::text_w(&up) <= max_w {
        return Some(pixfont::text(&up));
    }
    let mut cut = String::from(up.as_str());
    while cut.len() > 1 && pixfont::text_w(&alloc::format!("{}~", cut.trim_end())) > max_w {
        cut.pop();
    }
    Some(pixfont::text(&alloc::format!("{}~", cut.trim_end())))
}

/// The title and artist as drawn, kept until they change.
struct Names {
    key: (String, String),
    /// The title's dots and their scale (2 in the pixel font, 1 in glyphs), and top row.
    title: (Bitmap, i32, f32),
    artist: (Bitmap, f32),
}

impl Names {
    fn new(title: &str, artist: &str) -> Names {
        let t = match pixel_text(title, TITLE_W / 2) {
            Some(b) => (b, 2, 1.0),
            None => (text::glyphs(title, 11, TITLE_W), 1, 0.0),
        };
        let a = match pixel_text(artist, ARTIST_W) {
            Some(b) => (b, ARTIST_ROW),
            None => (text::glyphs(artist, 10, ARTIST_W), ARTIST_ROW - 2.0),
        };
        Names { key: (String::from(title), String::from(artist)), title: t, artist: a }
    }
    /// The title's width in design pixels.
    fn title_w(&self) -> f32 {
        (self.title.0.w as i32 * self.title.1) as f32
    }
}

pub struct Renderer {
    wic: IWICImagingFactory,
    pal: Palette,
    k: i32,
    /// What doesn't change while a track plays: the ring, the glass, the print, the cover, the badge.
    back: Canvas,
    back_valid: bool,
    /// What lies over the LCD: the lit edges, the reflection and the keys, for the key held down.
    front: Canvas,
    front_key: Option<Option<usize>>,
    canvas: Canvas,
    glass: Mask,
    surface: Surface,
    art_version: u64,
    cover: Option<Vec<Rgba>>,
    icon_key: String,
    icon: Option<Vec<u32>>,
    names: Names,
}

impl Renderer {
    /// A renderer at `k` device pixels a design pixel, in the theme Pulse is set to. Needs COM.
    pub fn new(k: i32) -> Option<Renderer> {
        let wic: IWICImagingFactory = unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }.ok()?;
        let mut r = Renderer {
            wic,
            pal: pk_lcd::theme::current(),
            k: 0,
            back: Canvas::new(1, 1),
            back_valid: false,
            front: Canvas::new(1, 1),
            front_key: None,
            canvas: Canvas::new(1, 1),
            glass: Canvas::new(1, 1).mask(&Path::new()),
            surface: Surface::new(1, 1),
            art_version: u64::MAX,
            cover: None,
            icon_key: String::from("\u{0}"),
            icon: None,
            names: Names::new("", ""),
        };
        r.set_scale(k);
        Some(r)
    }

    pub fn scale(&self) -> i32 {
        self.k
    }

    /// The window's size in device pixels.
    pub fn size(&self) -> (i32, i32) {
        (W * self.k, pk_lcd::BAR_H * self.k)
    }

    pub fn set_scale(&mut self, k: i32) {
        if k == self.k {
            return;
        }
        self.k = k;
        let (w, h) = self.size();
        self.back = Canvas::new(w as usize, h as usize);
        self.front = Canvas::new(w as usize, h as usize);
        self.canvas = Canvas::new(w as usize, h as usize);
        self.surface = Surface::new(w as usize, h as usize);
        let d = glass_path(&GLASS).map(|(x, y)| (x * k as f32, y * k as f32));
        self.glass = self.canvas.mask(&d);
        self.back_valid = false;
        self.front_key = None;
    }

    /// Draws in `pal` (a preview's chosen theme).
    pub fn set_palette(&mut self, pal: Palette) {
        self.pal = pal;
        self.back_valid = false;
        self.front_key = None;
    }

    /// Reads the theme Pulse is set to again.
    pub fn reload_theme(&mut self) {
        self.pal = pk_lcd::theme::current();
        self.back_valid = false;
        self.front_key = None;
    }

    /// Whether (x, y) in design pixels is on the cover or the title: a click there opens the app.
    pub fn on_app(&self, x: f32, y: f32) -> bool {
        let cover = x >= CX && x < CX + CN as f32 && y >= CY && y < CY + CN as f32;
        let title = x >= OX + 1.0 && x < OX + 3.0 + self.names.title_w() && y >= OY && y < OY + ARTIST_ROW;
        cover || title
    }

    /// Takes in the track's cover, the app's icon and the names when they change.
    fn sync(&mut self, media: &MediaSnapshot) {
        if media.art_version != self.art_version {
            self.art_version = media.art_version;
            self.cover = cover_pixels(&self.wic, &media.thumbnail);
            self.back_valid = false;
        }
        if media.aumid != self.icon_key {
            self.icon_key = media.aumid.clone();
            self.icon = app::bitmap(&media.aumid, BADGE_READ).and_then(|h| {
                let i = icon::from_hbitmap(h.0 as _, BADGE);
                unsafe { DeleteObject(h.0 as HGDIOBJ) };
                i
            });
            self.back_valid = false;
        }
        if self.names.key.0 != media.title || self.names.key.1 != media.artist {
            self.names = Names::new(&media.title, &media.artist);
        }
    }

    /// Draws a frame and shows it in `hwnd` at (x, y) on the screen.
    pub fn show(&mut self, hwnd: HWND, x: i32, y: i32, f: &Frame) {
        self.draw(f);
        self.surface.show(hwnd, &self.canvas, x, y);
    }

    /// Draws a frame and returns it.
    pub fn frame(&mut self, f: &Frame) -> &Canvas {
        self.draw(f);
        &self.canvas
    }

    fn draw(&mut self, f: &Frame) {
        self.sync(f.media);
        if !self.back_valid {
            self.draw_back();
            self.back_valid = true;
        }
        if self.front_key != Some(f.pressed) {
            self.draw_front(f.pressed);
            self.front_key = Some(f.pressed);
        }
        self.canvas.px.copy_from_slice(&self.back.px);
        let (k, pal) = (self.k as f32, self.pal);
        let mut pen = Pen { c: &mut self.canvas, k, pal: &pal };
        lcd_content(&mut pen, f, &self.names);
        raster::compose(&mut self.canvas, &self.front, 0, 0);
    }

    /// The lit top edges, the reflection over the glass, then the keys.
    fn draw_front(&mut self, pressed: Option<usize>) {
        let (k, pal) = (self.k as f32, self.pal);
        self.front.clear();
        let mut pen = Pen { c: &mut self.front, k, pal: &pal };
        let mut edge = Path::new();
        edge.poly(raster::rect_path(GLASS[0].0 + 1.0, GLASS[0].1, NX - GLASS[0].0 - 1.0, 1.0));
        edge.poly(raster::rect_path(NX + 1.0, NY, GLASS[3].0 - NX - 2.0, 1.0));
        pen.fill(&edge, pal.cover_edge);
        glare(&mut pen, &self.glass);
        for (i, x) in KEY_X.iter().enumerate() {
            pen.key(*x, KEY_Y, KEY_W, KEY_H, KEY_R, KEY_WALL, &legend(&LEGENDS[i]), pressed == Some(i));
        }
    }

    fn draw_back(&mut self) {
        let (k, pal) = (self.k as f32, self.pal);
        let c = &mut self.back;
        c.clear();
        // a clear pixel lets clicks through to the taskbar: the whole strip is a breath above it
        c.rect(0, 0, c.w as i32, c.h as i32, Rgba { r: 0.0, g: 0.0, b: 0.0, a: 1.0 / 255.0 });
        let mut pen = Pen { c, k, pal: &pal };
        let gls = glass_path(&GLASS);
        pen.fill(&gls.offset(0.0, 1.5), pal.panel_ring_lip);
        pen.fill(&glass_path(&RING), pal.panel_ring);
        pen.fill_grad(&gls, &[(GLASS[0].1, pal.glass_top), (GLASS[4].1, pal.glass_bottom)]);
        pen.glass_detail(&gls);
        // the black printed on the glass's back, round the LCD's opening
        let mut print = gls.clone();
        let mut hole: Vec<(f32, f32)> = OPEN.to_vec();
        hole.reverse();
        print.poly(hole);
        pen.fill(&print, pal.cover_mask);
        if let Some(px) = &self.cover {
            let ki = k as i32;
            let (ox, oy) = ((CX * k) as i32, (CY * k) as i32);
            for (i, col) in px.iter().enumerate() {
                pen.c.rect(ox + (i % CN) as i32 * ki, oy + (i / CN) as i32 * ki, ki, ki, *col);
            }
        }
        if let Some(icon) = &self.icon {
            // the badge: the screen's black round the icon in the cover's bottom right corner
            let (x1, y1) = (CX + CN as f32, CY + CN as f32);
            let mut cell = Path::new();
            cell.poly(raster::round_poly(&[(x1 - 10.0, y1 - 10.0, 2.0), (x1, y1 - 10.0, 0.0), (x1, y1, 0.0), (x1 - 10.0, y1, 0.0)]));
            pen.fill(&cell, pal.cover_mask);
            pen.icon_pixels(icon, BADGE, x1 - 9.0, y1 - 9.0);
        }
    }
}

/// The cover glass's reflection, as on Pulse's lists, at rest: the upper glass a shade lighter,
/// fading out at a horizon, and a glint in the middle of its top edge.
fn glare(pen: &mut Pen, glass: &Mask) {
    let pal = *pen.pal;
    let (gx, gy) = (GLASS[0].0, GLASS[0].1);
    let (w, h) = (GLASS[3].0 - gx, GLASS[4].1 - gy);
    let hy = gy + (h * GLARE_HORIZON).max(4.0);
    let mut upper = Path::new();
    upper.poly(raster::rect_path(gx, gy, w, hy - gy));
    // fading as 1 - t^3 down to the horizon, in enough stops that no kink shows
    let stops: Vec<(f32, Rgba)> = (0..=GLARE_STOPS)
        .map(|i| {
            let t = i as f32 / GLARE_STOPS as f32;
            (gy + (hy - gy) * t, pal.cover_glare.with_alpha(1.0 - t * t * t))
        })
        .collect();
    pen.fill_grad_in(&upper, &stops, Some(glass));
    // the glint: brightest mid-way along the top edge, falling off smoothly each side
    let k = pen.k;
    let (cx, reach) = ((gx + w / 2.0) * k, GLINT_REACH * k);
    let edge = Rgba { a: (pal.cover_edge.a * GLINT).min(1.0), ..pal.cover_edge };
    for y in (gy * k) as i32..((gy + 1.0) * k) as i32 {
        for x in (cx - reach) as i32..(cx + reach) as i32 {
            let d = (x as f32 + 0.5 - cx) / reach;
            if d.abs() < 1.0 {
                pen.c.dot(x, y, edge, (1.0 - d * d) * (1.0 - d * d));
            }
        }
    }
}

/// What the LCD shows.
fn lcd_content(pen: &mut Pen, f: &Frame, names: &Names) {
    let m = f.media;
    let (ex, tx, tw, tot) = track();
    let (title, sc, top) = &names.title;
    pen.bitmap(title, OX + 2.0, OY + top, *sc);
    pen.bitmap(&names.artist.0, OX + 2.0, OY + names.artist.1, 1);
    if f.app_hover && !m.aumid.is_empty() {
        let w = names.title_w() as i32;
        let mut u = Bitmap::new(w.max(1) as usize, 1);
        for x in (0..w).step_by(2) {
            u.ps(x, 0, DIVIDER);
        }
        pen.bitmap(&u, OX + 2.0, OY + UNDERLINE_ROW as f32, 1);
    }
    if let Some(bands) = f.bands {
        let mut b = Bitmap::new((METER_PITCH * 5) as usize, METER_ROWS as usize);
        for (i, v) in bands.iter().enumerate() {
            let bh = if m.playing { libm::roundf(v.clamp(0.0, 1.0) * METER_ROWS as f32).max(1.0) as i32 } else { 1 };
            for r in 0..bh {
                for j in 0..METER_BW {
                    b.ps(i as i32 * METER_PITCH + j, METER_ROWS - 1 - r, if r == bh - 1 { LIT } else { FILL });
                }
            }
        }
        pen.bitmap(&b, OX + METER_X as f32, OY + SEG_ROW, 1);
    }
    let (on, off) = if m.playing { (LIT, GHOST) } else { (GHOST, LIT) };
    pen.bitmap(&rows_bitmap(&PLAY, on), OX + ANN.0, OY + ANN.1, 1);
    pen.bitmap(&rows_bitmap(&PAUSE, off), OX + ANN.0 + 5.0, OY + ANN.1, 1);
    // the timeline, as Pulse's list share bar: three rows of bar over a dotted fourth
    let dur = m.duration_sec();
    let mut t = Bitmap::new(tw as usize, 10);
    for x in (0..tw).step_by(2) {
        t.ps(x, 6, DIVIDER);
    }
    let bar = |t: &mut Bitmap, a: i32, b: i32, top: u8, body: u8| {
        for x in a..b {
            for r in 0..3 {
                t.ps(x, 3 + r, if r == 0 { top } else { body });
            }
        }
    };
    let pos = m.live_position_sec();
    if dur > 0.0 {
        let p = (libm::round(pos / dur * tw as f64) as i32).clamp(1, tw);
        bar(&mut t, 0, p, LIT, FILL);
        if let Some(r) = f.scrub {
            let hx = (libm::roundf(r * tw as f32) as i32).clamp(1, tw - 1);
            bar(&mut t, p.min(hx), p.max(hx), DOWN, DOWN_FILL);
            for y in 0..10 {
                t.ps(hx - 1, y, LIT);
                t.ps(hx, y, LIT);
            }
        }
    }
    pen.bitmap(&t, OX + tx as f32, OY + (TRACK_ROW - 3) as f32, 1);
    let shown = match f.scrub {
        Some(r) if dur > 0.0 => r as f64 * dur,
        _ => pos,
    };
    let readout = |text: &str| -> Readout { lcd::readout(text, CLOCK, &SMALL, false, 0) };
    // live media has no position to show either: the elapsed cells stay unlit
    let elapsed = if dur > 0.0 { clock(shown) } else { String::new() };
    pen.readout(&readout(&elapsed), OX + ex as f32, OY + SEG_ROW);
    if dur > 0.0 {
        pen.readout(&readout(&clock(dur)), OX + tot as f32, OY + SEG_ROW);
    } else {
        // live media has no length: LIVE in its place, right-aligned, as tall as the digits, in
        // the theme's red
        let mut live = pixfont::text(LIVE);
        for v in live.a.iter_mut().filter(|v| **v != 0) {
            *v = lcd::LIVE;
        }
        let right = tot + readout("").w as i32;
        pen.bitmap(&live, OX + (right - 2 * live.w as i32) as f32, OY + SEG_ROW - 1.0, 2);
    }
}

/// The cover's picture cut down to the colour screen's pixels, straight colour.
fn cover_pixels(wic: &IWICImagingFactory, bytes: &[u8]) -> Option<Vec<Rgba>> {
    if bytes.is_empty() {
        return None;
    }
    let stream = unsafe { wic.CreateStream() }.ok()?;
    unsafe { stream.InitializeFromMemory(bytes) }.ok()?;
    let decoder = unsafe { wic.CreateDecoderFromStream(&stream, null(), WICDecodeMetadataCacheOnDemand) }.ok()?;
    let frame: IWICBitmapSource = unsafe { decoder.GetFrame(0) }.ok()?.cast().ok()?;
    let scaler = unsafe { wic.CreateBitmapScaler() }.ok()?;
    unsafe { scaler.Initialize(&frame, CN as u32, CN as u32, WICBitmapInterpolationModeFant) }.ok()?;
    let conv = unsafe { wic.CreateFormatConverter() }.ok()?;
    unsafe { conv.Initialize(&scaler, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom) }
        .ok()?;
    let mut buf = vec![0u8; CN * CN * 4];
    unsafe { conv.CopyPixels(null(), (CN * 4) as u32, &mut buf) }.ok()?;
    Some(
        buf.chunks_exact(4)
            .map(|p| {
                let a = p[3] as f32 / 255.0;
                let un = |v: u8| if a > 0.0 { (v as f32 / 255.0 / a).min(1.0) } else { 0.0 };
                Rgba { r: un(p[2]), g: un(p[1]), b: un(p[0]), a }
            })
            .collect(),
    )
}
