//! The main menu's fixed-width rows. Device choices keep Windows' own measurement and drawing.
use super::{Align, DARK, LIGHT, Palette, WIDTH, rgb, round};
use crate::controller::{CMD_AUTOSTART, CMD_DISCONNECT, CMD_EXIT, CMD_STATUS, STATUS_SEPARATOR};
use crate::host::MenuItem;
use crate::icon::case::{ring, rounded};
use crate::icon::glyph::Pt;
use crate::icon::raster::{Canvas, Xf, over};
use alloc::borrow::Cow;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Font {
    Body,
    Semibold,
    Fluent,
}

/// Physical pixels. Centre the line vertically on y and ellipsize it to fit.
#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    pub left: i32,
    pub right: i32,
    pub y: i32,
    pub size: i32,
    pub text: String,
    pub font: Font,
    pub align: Align,
    pub color: u32,
}

/// One opaque menu row, top-down BGRA, plus the text to draw over it.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub scale: f64,
    pub width: i32,
    pub height: i32,
    pub background: u32,
    pub border: u32,
    pub bgra: Vec<u8>,
    pub texts: Vec<Text>,
}

impl Frame {
    pub(super) fn new(height: f64, scale: f64, c: &Palette) -> Self {
        let (width, height) = (round(WIDTH * scale), round(height * scale));
        let bgra = (0xFF000000 | c.bg).to_le_bytes().repeat((width * height) as usize);
        Self { scale, width, height, background: c.bg, border: c.border, bgra, texts: Vec::new() }
    }

    pub(super) fn title(&mut self, name: &str, c: &Palette) {
        self.text(name, (16.0, WIDTH - 16.0), 19.0, 15.0, Font::Semibold, c.text, Align::Center);
    }

    pub(super) fn text(&mut self, text: &str, bounds: (f64, f64), y: f64, size: f64, font: Font, color: u32, align: Align) {
        let px = |v| round(v * self.scale);
        self.texts.push(Text { left: px(bounds.0), right: px(bounds.1), y: px(y), size: px(size), text: text.into(), font, align, color });
    }

    pub(super) fn fill(&mut self, paths: &[Vec<Pt>], color: u32) {
        let mut canvas = Canvas::rect(self.width, self.height);
        canvas.fill(paths, 1.0, Xf::new(self.scale, 0.0, 0.0));
        self.bgra = over(core::mem::take(&mut self.bgra), &canvas.to_bgra(rgb(color)));
    }
}

/// The header is passive and already rendered by the controller. Only actionable rows highlight.
pub struct Row<'a> {
    pub face: Cow<'a, Frame>,
    pub hover: Option<Frame>,
}

pub fn row(item: &MenuItem, scale: f64, light: bool) -> Row<'_> {
    if let Some(header) = &item.header {
        return Row { face: Cow::Borrowed(header), hover: None };
    }
    let c = if light { &LIGHT } else { &DARK };
    let face = Cow::Owned(draw(item, scale, c, false));
    let hover = (!item.grayed && !item.separator).then(|| draw(item, scale, c, true));
    Row { face, hover }
}

fn draw(item: &MenuItem, scale: f64, c: &Palette, hot: bool) -> Frame {
    let text = item.text.as_deref().unwrap_or_default();
    if item.separator {
        let mut f = Frame::new(9.0, scale, c);
        f.fill(&[rounded(13.0, 4.0, WIDTH - 13.0, 5.0, 0.0)], c.rule);
        return f;
    }
    if item.id == CMD_STATUS {
        let mut f = Frame::new(55.0, scale, c);
        let (name, detail) = text.rsplit_once(STATUS_SEPARATOR).unwrap_or((text, ""));
        f.title(name, c);
        f.text(detail, (12.0, WIDTH - 12.0), 39.0, 13.0, Font::Body, c.secondary, Align::Center);
        return f;
    }

    const H: f64 = 34.0;
    const Y: f64 = H / 2.0;
    let mut f = Frame::new(H, scale, c);
    if hot {
        f.fill(&[rounded(3.0, 1.0, WIDTH - 3.0, H - 1.0, 5.0)], c.hot);
    }
    let ink = if item.grayed { c.disabled } else { c.secondary };
    if item.id == CMD_AUTOSTART {
        let mut panes = Vec::new();
        for x in [16.0, 24.0] {
            for y in [Y - 7.0, Y + 1.0] {
                panes.push(rounded(x, y, x + 6.0, y + 6.0, 0.5));
            }
        }
        f.fill(&panes, ink);
    } else {
        let icon = match item.id {
            CMD_DISCONNECT => "\u{E7E8}",              // Power
            CMD_EXIT => "\u{E711}",                    // Close
            _ if item.submenu.is_some() => "\u{E702}", // Bluetooth
            _ => "\u{E71B}",                           // Link
        };
        f.text(icon, (10.0, 36.0), Y, 15.0, Font::Fluent, ink, Align::Center);
    }
    f.text(text, (45.0, WIDTH - 56.0), Y, 14.0, Font::Body, if item.grayed { c.disabled } else { c.text }, Align::Left);
    if item.submenu.is_some() {
        f.text("\u{E76C}", (WIDTH - 35.0, WIDTH - 11.0), Y, 12.0, Font::Fluent, ink, Align::Center);
    } else if item.id == CMD_AUTOSTART {
        let x = WIDTH - 30.0;
        if item.checked {
            f.fill(&[rounded(x - 16.0, Y - 8.0, x + 16.0, Y + 8.0, 8.0)], c.accent);
        } else {
            f.fill(&ring(x - 15.5, Y - 7.5, x + 15.5, Y + 7.5, 7.5, 1.0), c.secondary);
        }
        let knob = if item.checked { x + 8.0 } else { x - 8.0 };
        f.fill(&[rounded(knob - 5.0, Y - 5.0, knob + 5.0, Y + 5.0, 5.0)], if item.checked { c.bg } else { c.secondary });
    }
    f
}
