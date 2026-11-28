//! `pk-lcd`: Pulse's look, for every taskbar blade drawn in it (Pulse, NowPlaying).
//!
//! - [`raster`]: the software rasterizer that draws into a layered window's pixels, and PNG output.
//! - [`theme`]: colour themes (a theme is only colours), the built-ins in `themes/`, the user's
//!   themes folder, and the theme Pulse is set to, which every blade drawn in this look follows.
//! - [`lcd`]: seven-segment readouts and dot-matrix bitmaps.
//! - [`pen`]: drawing in design pixels: glass, the dot matrix, readouts, keys and icons.
//! - [`icon`]: a program's icon cut down to a colour screen's pixels.
//! - [`surface`]: a layered window's pixels. [`scale`] and [`bar_top`]: where a bar sits in the
//!   taskbar, at whole device pixels a design pixel, so the blades' bars line up.
#![no_std]

extern crate alloc;

pub mod icon;
pub mod lcd;
pub mod pen;
pub mod raster;
pub mod surface;
pub mod theme;

/// A bar's height in design pixels.
pub const BAR_H: i32 = 43;
/// The rows anything is drawn on, from the icons' top lip to the surround's bottom lip: the first
/// and how many. They're centred in the taskbar.
pub const INK: (i32, i32) = (1, BAR_H - 3);

/// Device pixels per design pixel at `dpi`: the nearest whole number, at least 1, so the dot
/// matrix and the engraving stay sharp.
pub fn scale(dpi: u32) -> i32 {
    ((dpi as i32 * 2 + 96) / 192).max(1)
}

/// The top of a bar in taskbar `tb` (screen pixels) at scale `k`: its ink rows centred.
pub fn bar_top(tb: &windows_sys::Win32::Foundation::RECT, k: i32) -> i32 {
    let (ink, rows) = INK;
    tb.top + (tb.bottom - tb.top - rows * k).max(0) / 2 - ink * k
}
