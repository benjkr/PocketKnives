//! QuickTooth's popup. The core draws each row in 96-DPI coordinates at the taskbar scale.
//! The hosts supply the fonts and the native menu loop (docs/specs/tray.md).
use crate::battery::Pods;
use crate::icon::case::{ring, rounded};
use crate::icon::glyph::Pt;
use crate::icon::raster::{Canvas, Clip, Rgb, Xf, over};
use crate::math::max;
pub use motion::{Led, Motion, Pose};
pub use rows::{Font, Frame, Row, Text, row};

mod motion;
mod rows;
use alloc::string::String;
use alloc::vec::Vec;

/// What the header shows.
#[derive(Clone, Debug, PartialEq)]
pub struct HeaderInfo {
    pub name: String,
    pub pods: Pods,
    pub connected: bool,
    /// Levels in % (None = not known) and whether each charges.
    pub left: Option<(i32, bool)>,
    pub right: Option<(i32, bool)>,
    pub case: Option<(i32, bool)>,
    /// At or below this a level is orange.
    pub low_warning: i32,
    /// The menu's theme (it follows the taskbar's).
    pub light: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

struct Palette {
    bg: u32,
    border: u32,
    light: u32,
    hot: u32,
    rule: u32,
    text: u32,
    secondary: u32,
    disabled: u32,
    ink: u32,
    accent: u32,
    ok: u32,
    warn: u32,
}

const DARK: Palette = Palette {
    bg: 0x202226, light: 0x38414F, hot: 0x33363C, rule: 0x393C41, text: 0xF6F7FA, secondary: 0xC0C5CE,
    disabled: 0x9298A3, border: 0x44464B, ink: 0xF2F2F2, accent: 0x81C9FF, ok: 0x6CCB5F, warn: 0xFFA348,
};
const LIGHT: Palette = Palette {
    bg: 0xFAFBFC, light: 0xDBE3EF, hot: 0xE9EDF1, rule: 0xE0E3E7, text: 0x191B20, secondary: 0x505863,
    disabled: 0x747A83, border: 0xD6D9DE, ink: 0x282828, accent: 0x006AB5, ok: 0x0F7B0F, warn: 0xC2500A,
};

const WIDTH: f64 = 274.0;
const HEIGHT: f64 = 126.0;
const MID: f64 = WIDTH / 2.0;
const GAUGE_Y: f64 = 102.0;
const GAUGE_W: f64 = 16.0;
const GAUGE_H: f64 = 10.0;
const TEXT_SIZE: f64 = 12.0;

/// Only the battery strip needs these four layers.
struct Layers {
    ink: Canvas,
    ok: Canvas,
    warn: Canvas,
    top: Canvas,
}

pub fn scale(icon_size: i32) -> f64 {
    icon_size.max(16) as f64 / 16.0
}

pub(crate) fn gap(icon_size: i32) -> i32 {
    round(8.0 * scale(icon_size))
}

/// The header at `scale` (1 = 96 DPI), at rest.
pub fn header(info: &HeaderInfo, scale: f64) -> Frame {
    header_posed(info, scale, &Motion::rest(info.pods).pose())
}

/// The header at `scale`, one frame of its motion.
pub fn header_posed(info: &HeaderInfo, scale: f64, pose: &Pose) -> Frame {
    let c = if info.light { &LIGHT } else { &DARK };
    let mut frame = Frame::new(HEIGHT, scale, c);
    frame.title(&info.name, c);
    studio_light(&mut frame, c);

    // The picture: the case, centred (open while a bud is in it, closed and faint once both are
    // out); a bud that's out stands beside it.
    let canvas = Canvas::rect(frame.width, frame.height);
    let mut paint = Painter { bgra: &mut frame.bgra, canvas, connected: info.connected, light: info.light, led: pose.led };
    // How far each bud is out (0 seated, 1 standing beside the case), eased: what the layout follows.
    let (gl, gr) = (smoothstep(0.35, 1.0, pose.left.0), smoothstep(0.35, 1.0, pose.right.0));
    // The case is centred while both buds are in; as a bud comes out it slides to the right and the
    // buds stand on the left.
    let travel = gl.max(gr);
    // One out: the case sits over the two readings for the seated bud and the case itself.
    // With both out the case slides the rest of the way to its own reading.
    let both = gl.min(gr);
    let case_x = lerp(MID, (BUD_OUT_X.1 + CASE_SIDE_X) / 2.0, travel) + both * (CASE_SIDE_X - BUD_OUT_X.1) / 2.0;
    let case = Place::art(CASE_BOUNDS, CASE_W, case_x - CASE_W / 2.0, PIC_Y + 4.0 + pose.drop, scale);
    // The lid drawing nearest the lid's angle, and where it cuts off seated buds (case units).
    let (back, front, lid_edge) = match pose.lid {
        a if a < 14.0 => (None, CASE_CLOSED, None),
        a if a < 42.0 => (Some(CASE_LID_30_BACK), CASE_OPEN_FRONT, Some(LID_30_EDGE)),
        a if a < 66.0 => (Some(CASE_LID_54_BACK), CASE_OPEN_FRONT, None),
        a if a < 90.0 => (Some(CASE_LID_78_BACK), CASE_OPEN_FRONT, None),
        _ => (Some(CASE_OPEN_BACK), CASE_OPEN_FRONT, None),
    };
    // Each bud on its way from its seat (small, in the case) to its place beside the case: it
    // lifts first, then travels and grows, on a small arc; out, it bobs a whole pixel.
    let buds = [(true, pose.left), (false, pose.right)].map(|(left, (u, bob))| {
        let (art, b) = bud(left);
        let aspect = (b.2 - b.0) / (b.3 - b.1);
        let lift = 15.0 * smoothstep(0.0, 0.45, u);
        let travel = smoothstep(0.35, 1.0, u);
        let seated_h = case.k * SEAT_SCALE * (b.3 - b.1);
        let (sx, sy) = (case.at_x(if left { SEAT_X.0 } else { SEAT_X.1 }), case.at_y(SEAT_Y));
        let out_x = if left { BUD_OUT_X.0 } else { lerp(BUD_OUT_X.0, BUD_OUT_X.1, gl) };
        let h = lerp(seated_h, OUT_H, travel);
        let bw = h * aspect;
        let cx = lerp(sx + seated_h * aspect / 2.0, out_x, travel);
        let y = lerp(sy - lift, PIC_Y + 4.0, travel) - ARC * 4.0 * travel * (1.0 - travel) + crate::math::round(bob * scale) / scale;
        (art, Place::art(b, bw, cx - bw / 2.0, y, scale), u >= 0.45)
    });
    if let Some(back) = back {
        paint.art(back, case, None, pose.case);
        // Buds still down in the case go between its back and front, cut off at the wells' front
        // edge (and above the lid's front edge while it's low).
        let (top, bottom) = (lid_edge.map_or(f64::NEG_INFINITY, |v| case.at_y(v)), case.at_y(SEAT_CUT));
        for &(art, place, up) in &buds {
            if !up {
                paint.art(art, place, Some((top, bottom)), 1.0);
            }
        }
    }
    if back.is_none() && pose.case < 1.0 {
        faded_case(&mut paint, front, case, pose.case);
    } else {
        paint.art(front, case, None, pose.case);
    }
    for &(art, place, up) in &buds {
        if up {
            paint.art(art, place, None, 1.0);
        }
    }

    // Keep the original Fluent battery icons and labels, with room for 100% in each column.
    let y0 = crate::math::floor(GAUGE_Y * scale) as i32;
    let strip_width = frame.width;
    let strip = || Canvas::rect(strip_width, round(GAUGE_H * scale) + 2);
    let mut l = Layers { ink: strip(), ok: strip(), warn: strip(), top: strip() };
    let xf = Xf::new(scale, 0.0, -(y0 as f64));
    let mut level = |x: f64, value: Option<(i32, bool)>, label: Option<&str>| {
        gauge(&mut l, xf, x, GAUGE_Y, value, info.low_warning);
        let color = match value {
            None => c.disabled,
            Some((p, _)) if p <= info.low_warning => c.warn,
            _ => c.text,
        };
        let pct = value.map_or_else(|| String::from("—"), |(p, _)| alloc::format!("{p}%"));
        let y = GAUGE_Y + GAUGE_H / 2.0;
        frame.text(&pct, (x + GAUGE_W + 7.0, x + 58.0), y, TEXT_SIZE, Font::Body, color, Align::Left);
        if let Some(label) = label {
            frame.text(label, ((x - 40.0).max(0.0), x - 5.0), y, TEXT_SIZE, Font::Body, c.secondary, Align::Right);
        }
    };
    let paired = travel < 0.5;
    level(lerp(MID + 50.0, CASE_SIDE_X, travel) - 8.0, info.case, Some("Case"));
    if paired {
        let buds = match (info.left, info.right) {
            (Some(a), Some(b)) => Some((a.0.min(b.0), a.1 || b.1)),
            (a, b) => a.or(b),
        };
        level(MID - 58.0, buds, Some("Buds"));
    } else {
        let (first, second, seated) = if gl < 0.5 {
            (info.right, info.left, Some("L"))
        } else {
            (info.left, info.right, (gr < 0.5).then_some("R"))
        };
        level(BUD_OUT_X.0 - 24.0, first, None);
        level(BUD_OUT_X.1 - 24.0, second, seated);
    }
    let offset = (y0 * strip_width * 4) as usize;
    let band = &mut frame.bgra[offset..offset + l.ink.alpha.len() * 4];
    let mut pixels = band.to_vec();
    for (layer, color) in [(&l.ink, c.ink), (&l.ok, c.ok), (&l.warn, c.warn), (&l.top, c.ink)] {
        pixels = over(pixels, &layer.to_bgra(rgb(color)));
    }
    band.copy_from_slice(&pixels);
    frame
}

/// Diffuse light behind the pearl shells. It falls away to the menu surface on every edge.
fn studio_light(frame: &mut Frame, c: &Palette) {
    let (base, light) = (c.bg.to_le_bytes(), c.light.to_le_bytes());
    let falloff = |p: usize, length: i32| {
        let d = (2 * p + 1) as f64 / length as f64 - 1.0;
        let a = 1.0 - d * d;
        a * a
    };
    for (y, row) in frame.bgra.chunks_exact_mut(frame.width as usize * 4).enumerate() {
        let intensity = falloff(y, frame.height);
        for (x, pixel) in row.chunks_exact_mut(4).enumerate() {
            let t = intensity * falloff(x, frame.width);
            for k in 0..3 {
                pixel[k] = (lerp(base[k] as f64, light[k] as f64, t) + 0.5) as u8;
            }
        }
    }
}

fn rgb(c: u32) -> Rgb {
    Rgb { r: (c >> 16) as u8, g: ((c >> 8) & 0xFF) as u8, b: (c & 0xFF) as u8 }
}

fn round(v: f64) -> i32 {
    crate::math::round(v) as i32
}

// ---------------------------------------------------------------- the pictures

/// The pictures, generated by `tools/header_art.py`: layered SVGs, one flat tone per path, in
/// painting order. The buds are "Airpods Pro" by Alex Martynov (SVG Repo #324521, CC Attribution);
/// the case was drawn for QuickTooth (`tools/airpods_case.py`). All in the drawing's 128-unit box.
type Contours = &'static [&'static [(i16, i16)]];
type Picture = &'static [(&'static str, Contours)];
include!(concat!(env!("OUT_DIR"), "/pictures.rs"));

fn points(paths: Contours) -> Vec<Vec<Pt>> {
    paths.iter().map(|path| path.iter().map(|&(x, y)| Pt { x: x as f64 / 100.0, y: y as f64 / 100.0 }).collect()).collect()
}

/// Ink bounds (left, top, right, bottom), drawing units: each bud, and the case (closed and open
/// share its place, so they swap without moving).
const BUD_LEFT_BOUNDS: (f64, f64, f64, f64) = (7.5, 16.5, 61.03, 91.84);
const BUD_RIGHT_BOUNDS: (f64, f64, f64, f64) = (66.97, 36.32, 120.5, 111.66);
const CASE_BOUNDS: (f64, f64, f64, f64) = (9.45, 22.31, 118.55, 117.55);
/// The open case's back half with the lid part of the way open (`tools/header_lid_frames.py`), and
/// the lowest of them's front edge, above which seated buds are cut off (case units).
const LID_30_EDGE: f64 = 56.8;
/// Where the case's middle goes once a bud is out, and where each bud stands then (header px).
const CASE_SIDE_X: f64 = 207.0;
const BUD_OUT_X: (f64, f64) = (47.0, 120.0);
/// The faded case: how far it sinks, how tall its fading bottom is (header px), in how many steps.
const FADE_SINK: f64 = 8.0;
const FADE_HEIGHT: f64 = 14.0;
const FADE_STEPS: usize = 10;
/// How high a bud hops on its way out, header px.
const ARC: f64 = 4.0;
/// A seated bud: the bud drawing at this scale, its top-left at (x, y) in the case's units, cut
/// off below the wells' front edge.
const SEAT_SCALE: f64 = 0.72;
const SEAT_X: (f64, f64) = (19.73, 69.73);
const SEAT_Y: f64 = 45.92;
const SEAT_CUT: f64 = 72.92;
/// The picture's top, the case's width and a standing bud's height, header px.
const PIC_Y: f64 = 36.0;
const CASE_W: f64 = 60.0;
const OUT_H: f64 = 45.0;

fn bud(left: bool) -> (Picture, (f64, f64, f64, f64)) {
    if left { (BUD_LEFT, BUD_LEFT_BOUNDS) } else { (BUD_RIGHT, BUD_RIGHT_BOUNDS) }
}

/// Drawing units to pixels: header px = o + k·(u − u0), pixels = scale · header px.
#[derive(Clone, Copy)]
struct Place {
    k: f64,
    ox: f64,
    oy: f64,
    u0: f64,
    v0: f64,
    scale: f64,
}

impl Place {
    /// `b` drawn `width` px wide with its top-left at (x, y).
    fn art(b: (f64, f64, f64, f64), width: f64, x: f64, y: f64, scale: f64) -> Place {
        Place { k: width / (b.2 - b.0), ox: x, oy: y, u0: b.0, v0: b.1, scale }
    }

    fn at_x(&self, u: f64) -> f64 {
        self.ox + self.k * (u - self.u0)
    }

    fn at_y(&self, v: f64) -> f64 {
        self.oy + self.k * (v - self.v0)
    }

    fn xf(&self) -> Xf {
        Xf::new(self.scale * self.k, self.scale * (self.ox - self.k * self.u0), self.scale * (self.oy - self.k * self.v0))
    }
}

/// Paints flat tones onto the header one after another, so later ones cover earlier ones.
struct Painter<'a> {
    bgra: &'a mut Vec<u8>,
    canvas: Canvas,
    connected: bool,
    light: bool,
    led: Led,
}

impl Painter<'_> {
    /// One layered picture at `place`, at `opacity`, optionally only between two heights (header px).
    fn art(&mut self, tones: Picture, place: Place, band: Option<(f64, f64)>, opacity: f64) {
        if opacity <= 0.004 {
            return;
        }
        // The band in the picture's own units (the placement only scales and moves).
        let clip = match band {
            Some((top, bottom)) => Clip::NONE.intersect(f64::NEG_INFINITY, place.v0 + (top - place.oy) / place.k, f64::INFINITY, place.v0 + (bottom - place.oy) / place.k),
            None => Clip::NONE,
        };
        // The status light is painted again over its ring, so it reads at this size.
        let light = tones.iter().filter(|t| t.0 == "led");
        for &(name, contours) in tones.iter().chain(light) {
            let (color, alpha) = match name {
                "led" => (self.led_color(), 1.0),
                _ => tone(name, self.connected, self.light),
            };
            self.canvas.clear();
            self.canvas.fill_clipped(&points(contours), alpha * opacity, place.xf(), clip);
            let layer = self.canvas.to_bgra(rgb(color));
            *self.bgra = over(core::mem::take(self.bgra), &layer);
        }
    }

    fn led_color(&self) -> u32 {
        let c = match self.led {
            Led::Green => 0x00C853,
            Led::Amber => 0xFF9900,
            Led::Off => 0xC3CAD6,
        };
        if self.connected { c } else { grey(c) }
    }
}

/// The closed case once both buds are out: faint, a little lower, its bottom fading out in steps as
/// if behind a low wall, all by how far it has faded (`opacity` from 1 to [`motion::FADED`]).
fn faded_case(paint: &mut Painter<'_>, art: Picture, case: Place, opacity: f64) {
    let k = crate::math::clamp((1.0 - opacity) / (1.0 - motion::FADED), 0.0, 1.0);
    let case = Place { oy: case.oy + FADE_SINK * k, ..case };
    // The wall's top, header px; above the fade the case is whole, below the wall it's hidden.
    let wall = PIC_Y + 56.0 + (1.0 - k) * 30.0;
    let fade_top = wall - FADE_HEIGHT;
    paint.art(art, case, Some((f64::NEG_INFINITY, fade_top)), opacity);
    for i in 1..FADE_STEPS {
        let (top, bottom) = (fade_top + FADE_HEIGHT * (i - 1) as f64 / (FADE_STEPS - 1) as f64, fade_top + FADE_HEIGHT * i as f64 / (FADE_STEPS - 1) as f64);
        paint.art(art, case, Some((top, bottom)), opacity * (1.0 - k * i as f64 / FADE_STEPS as f64));
    }
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = crate::math::clamp((x - a) / (b - a), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A tone's colour and opacity: the approved pixel-art design's materials, lit from the top left;
/// all grey when not connected (as that design greyed them).
fn tone(name: &str, connected: bool, light: bool) -> (u32, f64) {
    let color = match name {
        "shell" => 0xF2F4F8,
        "shell-hi" => 0xFFFFFF,
        "shell-lo" => 0xCDD5E0,
        "shell-lo2" => 0xB6C0CF,
        "tip" => 0xD5DEEA,
        "tip-hi" => 0xEEF3F9,
        "tip-lo" => 0xA7B4C7,
        "tip-lo2" => 0x8793A7,
        "mesh" | "vent-in" => 0x39414F,
        "vent" | "well" => 0x1B1F27,
        "cap" => 0xE2DACA,
        "cap-lo" => 0xB5AA93,
        "lid" => 0xE2E7EF,
        "lid-hi" => 0xF2F4F8,
        "lid-lo" => 0xCDD5E0,
        "hinge" => 0x9AA4B2,
        "mouth" => 0x343B48,
        "line" => 0x586378,
        "line-under" => 0x1C2028,
        "shadow" => return (0x000000, if light { 0.12 } else { 0.35 }),
        _ => 0xFF00FF,
    };
    (if connected { color } else { grey(color) }, 1.0)
}

/// The pixel-art design's grey for a colour when not connected.
fn grey(c: u32) -> u32 {
    let y = 0.299 * (c >> 16) as f64 + 0.587 * ((c >> 8) & 0xFF) as f64 + 0.114 * (c & 0xFF) as f64;
    let g = crate::math::round(94.0 + (y - 32.0) * 0.641).clamp(0.0, 255.0) as u32;
    (g << 16) | (g << 8) | g
}

// ---------------------------------------------------------------- the gauge

/// A Fluent battery glyph: an outline, a nub, a bar to the level (green while charging, orange at
/// or below the warning), a bolt while charging.
fn gauge(l: &mut Layers, xf: Xf, x: f64, y: f64, level: Option<(i32, bool)>, low: i32) {
    let a = if level.is_some() { 0.9 } else { 0.35 };
    l.ink.fill_clipped(&ring(x + 0.5, y + 0.5, x + GAUGE_W - 0.5, y + GAUGE_H - 0.5, 2.5, 1.0), a, xf, Clip::NONE);
    l.ink.fill_clipped(&[rounded(x + GAUGE_W + 0.5, y + 3.0, x + GAUGE_W + 2.0, y + GAUGE_H - 3.0, 0.75)], a, xf, Clip::NONE);
    let Some((p, charging)) = level else { return };
    let bar = [rounded(x + 2.0, y + 2.0, x + 2.0 + max(1.5, (GAUGE_W - 4.0) * p as f64 / 100.0), y + GAUGE_H - 2.0, 1.0)];
    let layer = if p <= low {
        &mut l.warn
    } else if charging {
        &mut l.ok
    } else {
        &mut l.ink
    };
    layer.fill_clipped(&bar, 1.0, xf, Clip::NONE);
    if charging {
        let (bx, by, bh) = (x + GAUGE_W / 2.0 - 2.7, y + 0.5, GAUGE_H - 1.0);
        let bolt: Vec<Pt> = BOLT.iter().map(|&(px, py)| Pt { x: bx + px * bh / 10.0, y: by + py * bh / 10.0 }).collect();
        // A halo of background around the bolt: the bolt grown about its middle, knocked out below.
        let (cx, cy) = (bx + 3.0 * bh / 10.0, by + bh / 2.0);
        let halo: Vec<Pt> = bolt.iter().map(|p| Pt { x: cx + (p.x - cx) * 1.6, y: cy + (p.y - cy) * 1.3 }).collect();
        for layer in [&mut l.ink, &mut l.ok, &mut l.warn] {
            layer.erase(&halo, xf);
        }
        l.top.fill_clipped(&[bolt], 1.0, xf, Clip::NONE);
    }
}

const BOLT: [(f64, f64); 6] = [(3.6, 0.0), (0.4, 5.7), (2.8, 5.7), (2.2, 10.0), (5.6, 4.2), (3.2, 4.2)];

#[cfg(test)]
mod tests {
    use super::*;

    fn info(pods: Pods, connected: bool, light: bool) -> HeaderInfo {
        HeaderInfo {
            name: "AirPods Pro".into(),
            pods,
            connected,
            left: Some((80, false)),
            right: Some((20, true)),
            case: None,
            low_warning: 20,
            light,
        }
    }

    #[test]
    fn sizes_text_and_background() {
        for (scale, w, h) in [(1.0, 274, 126), (1.25, 342, 158), (1.5, 411, 189), (1.75, 480, 220), (2.0, 548, 252)] {
            let hd = header(&info(Pods::OneOut { left: true }, true, false), scale);
            assert_eq!((hd.width, hd.height, hd.bgra.len() as i32), (w, h, w * h * 4), "{scale}");
        }
        let hd = header(&info(Pods::Open, true, false), 1.0);
        let t: Vec<&str> = hd.texts.iter().map(|t| t.text.as_str()).collect();
        // Both in: the case's level and one for the buds (the emptier, so it warns).
        assert_eq!(t, ["AirPods Pro", "\u{2014}", "Case", "20%", "Buds"]);
        assert_eq!((hd.texts[1].color, hd.texts[3].color, hd.texts[4].color), (DARK.disabled, DARK.warn, DARK.secondary));
        // The left out: its level alone under it; the right, still in, labelled beside the case's.
        let hd = header(&info(Pods::OneOut { left: true }, true, false), 1.0);
        let t: Vec<&str> = hd.texts.iter().map(|t| t.text.as_str()).collect();
        assert_eq!(t, ["AirPods Pro", "\u{2014}", "Case", "80%", "20%", "R"]);
        let hd = header(&info(Pods::OneOut { left: false }, true, false), 1.0);
        let t: Vec<&str> = hd.texts.iter().map(|t| t.text.as_str()).collect();
        assert_eq!(t, ["AirPods Pro", "—", "Case", "20%", "80%", "L"]);
        // Both out: the buds' levels under them, unlabelled; the case's still says so.
        let hd = header(&info(Pods::Out, true, false), 1.0);
        let t: Vec<&str> = hd.texts.iter().map(|t| t.text.as_str()).collect();
        assert_eq!(t, ["AirPods Pro", "\u{2014}", "Case", "80%", "20%"]);
        assert_eq!(&hd.bgra[..4], &(DARK.bg | 0xFF000000).to_le_bytes());
        assert_eq!(header(&info(Pods::Open, true, true), 1.0).background, LIGHT.bg);
    }

    #[test]
    fn only_selectable_commands_highlight_and_header_text_keeps_the_status() {
        use crate::controller::{CMD_AUTOSTART, CMD_STATUS};
        use crate::host::MenuItem;
        let status = MenuItem::command(CMD_STATUS, "Desk — Headset — Connected · 70%").grayed(true);
        let start = MenuItem::command(CMD_AUTOSTART, "Start with Windows");
        let checked = start.clone().checked(true);
        let disabled = start.clone().grayed(true);
        let picture = status.clone().with_header(alloc::rc::Rc::new(header(&info(Pods::Out, true, false), 1.0)));
        assert!(row(&picture, 1.0, false).hover.is_none());
        for light in [true, false] {
            for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
                let title = row(&status, scale, light);
                assert!(title.hover.is_none());
                assert_eq!(title.face.texts[0].text, "Desk — Headset");
                assert_eq!(title.face.texts[1].text, "Connected · 70%");
                assert!(row(&disabled, scale, light).hover.is_none());
                let off = row(&start, scale, light);
                assert_eq!(title.face.width, off.face.width);
                assert_ne!(off.face.bgra, off.hover.unwrap().bgra);
                assert_ne!(off.face.bgra, row(&checked, scale, light).face.bgra);
            }
        }
    }

    #[test]
    fn the_pictures_are_read_and_every_tone_is_known() {
        for &(picture, svg) in ORIGINALS {
            let tones = crate::icon::glyph::parse_tones(svg).unwrap();
            assert_eq!(picture.len(), tones.len());
            assert!(tones.len() > 5);
            for (&(compiled, paths), (name, contours)) in picture.iter().zip(tones) {
                assert_eq!(compiled, name);
                assert_eq!(points(paths), contours);
                assert!(name == "led" || tone(name, true, false).0 != 0xFF00FF, "{name}");
                assert!(!contours.is_empty());
            }
        }
    }

    #[test]
    fn every_pose_draws_differently() {
        let all = [Pods::Closed, Pods::Open, Pods::OneOut { left: true }, Pods::OneOut { left: false }, Pods::Out];
        let pics: Vec<Vec<u8>> = all.iter().map(|&p| header(&info(p, true, false), 1.0).bgra).collect();
        for i in 0..pics.len() {
            for j in i + 1..pics.len() {
                assert_ne!(pics[i], pics[j], "{:?} {:?}", all[i], all[j]);
            }
        }
        assert_ne!(header(&info(Pods::Open, true, false), 1.0).bgra, header(&info(Pods::Open, false, false), 1.0).bgra);
    }
}
