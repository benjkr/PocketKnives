//! Command-line options for `NowPlaying.exe`.
use crate::render::{Frame, Renderer};
use crate::settings::{self, Settings};
use crate::smtc::{self, MediaSnapshot};
use crate::ipc;
use alloc::string::String;
use core::fmt::Write;
use pk::out::{StdoutKind, Writer, attach_parent_console, console_output, stdout_handle, stdout_kind};
use pk_windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

macro_rules! wl {
    ($out:expr) => { $out.write_bytes(b"\r\n") };
    ($out:expr, $($t:tt)*) => {{ let _ = write!($out, $($t)*); $out.write_bytes(b"\r\n"); }};
}

const HELP: &str = "NowPlaying \u{2014} live media cover, seekable timeline and frequency meter in the taskbar.\r\n\
\r\n\
  NowPlaying.exe                        start the taskbar strip (single instance)\r\n\
  NowPlaying.exe --status               print the current SMTC media session (read-only)\r\n\
  NowPlaying.exe --autostart on|off|status\r\n\
  NowPlaying.exe --exit                 close the running strip\r\n\
  NowPlaying.exe --settings             print settings for PocketKnives Settings\r\n\
  NowPlaying.exe --set key=value ...    update settings\r\n\
  NowPlaying.exe --preview-render PATH [options]  render the strip on a taskbar to a PNG\r\n\
  NowPlaying.exe --version              print version\r\n\
\r\n\
Preview options: --theme NAME (default: Pulse's), --scale 1|2|3|4 (default 2),\r\n\
  --sample latin|jp|jp2|long|live, --paused, --scrub 0..1, --press prev|play|next, --hover-app,\r\n\
  --no-meter, --cover FILE";

pub fn run(args: &[String]) -> u32 {
    let mut out = open_console();
    let cmd = args[0].to_ascii_lowercase();
    match cmd.as_str() {
        "--version" => {
            wl!(out, "NowPlaying {}  (Rust, no_std)", env!("CARGO_PKG_VERSION"));
            0
        }
        "--help" | "-h" | "/?" => {
            wl!(out, "{HELP}");
            0
        }
        "--exit" => {
            let _ = ipc::request_exit();
            0
        }
        "--status" => status_cmd(&mut out),
        "--settings" => {
            let s = Settings::load();
            out.write_bytes(s.format_blade_settings().as_bytes());
            0
        }
        "--set" => set_cmd(&mut out, &args[1..]),
        "--autostart" => autostart_cmd(&mut out, args.get(1).map_or("status", String::as_str)),
        "--preview-render" => match args.get(1) {
            Some(path) => preview_render_cmd(&mut out, path, &args[2..]),
            None => {
                wl!(out, "Usage: NowPlaying.exe --preview-render <path.png> [options]");
                2
            }
        },
        _ => {
            wl!(out, "Unknown option: {}", args[0]);
            wl!(out, "{HELP}");
            2
        }
    }
}

fn open_console() -> Writer {
    if stdout_kind() == StdoutKind::FileOrPipe {
        return Writer::new(stdout_handle());
    }
    if attach_parent_console() {
        if let Some(mut con) = console_output() {
            wl!(con);
            return con;
        }
    }
    Writer::null()
}

fn status_cmd(out: &mut Writer) -> u32 {
    match smtc::read_status_once() {
        Ok(m) if m.active => {
            let pos = m.live_position_sec() as u64;
            let dur = m.duration_sec() as u64;
            wl!(out, "State:    {}", if m.playing { "Playing" } else { "Paused" });
            wl!(out, "App:      {}", m.aumid);
            wl!(out, "Title:    {}", m.title);
            wl!(out, "Artist:   {}", m.artist);
            wl!(out, "Timeline: {}:{:02} / {}:{:02} (seekable={})", pos / 60, pos % 60, dur / 60, dur % 60, m.can_seek);
            wl!(out, "Artwork:  {} bytes", m.thumbnail.len());
            0
        }
        Ok(_) => {
            wl!(out, "No active media session.");
            1
        }
        Err(e) => {
            wl!(out, "Error: {e}");
            2
        }
    }
}

fn set_cmd(out: &mut Writer, pairs: &[String]) -> u32 {
    let cur = Settings::load();
    match cur.apply_pairs(pairs) {
        Ok(next) => {
            if let Err(e) = next.save() {
                wl!(out, "{e}");
                return 2;
            }
            if !pk::env::settings_preview() {
                ipc::notify_reload();
            }
            0
        }
        Err(e) => {
            wl!(out, "{e}");
            2
        }
    }
}

fn autostart_cmd(out: &mut Writer, arg: &str) -> u32 {
    match arg.to_ascii_lowercase().as_str() {
        "on" => match settings::set_autostart(true) {
            Ok(()) => {
                wl!(out, "Autostart: on");
                0
            }
            Err(e) => {
                wl!(out, "Error: {e}");
                2
            }
        },
        "off" => match settings::set_autostart(false) {
            Ok(()) => {
                wl!(out, "Autostart: off");
                0
            }
            Err(e) => {
                wl!(out, "Error: {e}");
                2
            }
        },
        "status" => {
            wl!(out, "Autostart: {}", if settings::autostart_enabled() { "on" } else { "off" });
            0
        }
        _ => {
            wl!(out, "Usage: NowPlaying.exe --autostart on|off|status");
            2
        }
    }
}

/// Draws the strip with a sample track over a slice of dark taskbar and writes it as a PNG.
fn preview_render_cmd(out: &mut Writer, path: &str, opts: &[String]) -> u32 {
    let mut theme: Option<String> = None;
    let (mut k, mut sample, mut playing, mut scrub, mut pressed) = (2, "latin", true, None, None);
    let (mut app_hover, mut meter, mut cover) = (false, true, alloc::vec::Vec::new());
    let mut i = 0;
    while i < opts.len() {
        let val = opts.get(i + 1).map(String::as_str);
        let used = match (opts[i].to_ascii_lowercase().as_str(), val) {
            ("--theme", Some(v)) => {
                theme = Some(String::from(v));
                2
            }
            ("--scale", Some(v)) => match v.parse::<i32>() {
                Ok(n @ 1..=4) => {
                    k = n;
                    2
                }
                _ => 0,
            },
            ("--sample", Some(v @ ("latin" | "jp" | "jp2" | "long" | "live"))) => {
                sample = match v {
                    "jp" => "jp",
                    "jp2" => "jp2",
                    "long" => "long",
                    "live" => "live",
                    _ => "latin",
                };
                2
            }
            ("--scrub", Some(v)) => match v.parse::<f32>() {
                Ok(r) if (0.0..=1.0).contains(&r) => {
                    scrub = Some(r);
                    2
                }
                _ => 0,
            },
            ("--press", Some(v)) => match ["prev", "play", "next"].iter().position(|n| *n == v) {
                Some(n) => {
                    pressed = Some(n);
                    2
                }
                None => 0,
            },
            ("--cover", Some(v)) => match pk::fs::read_file(v) {
                Some(bytes) => {
                    cover = bytes;
                    2
                }
                None => 0,
            },
            ("--paused", _) => {
                playing = false;
                1
            }
            ("--hover-app", _) => {
                app_hover = true;
                1
            }
            ("--no-meter", _) => {
                meter = false;
                1
            }
            _ => 0,
        };
        if used == 0 {
            wl!(out, "Not an option, or a bad value: {}", opts[i]);
            return 2;
        }
        i += used;
    }
    let pal = match theme {
        Some(name) => match pk_lcd::theme::load(&name) {
            Ok(p) => p,
            Err(e) => {
                wl!(out, "Error: {e}");
                return 2;
            }
        },
        None => pk_lcd::theme::current(),
    };
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let Some(mut renderer) = Renderer::new(k) else {
        wl!(out, "Error: could not start WIC.");
        return 2;
    };
    renderer.set_palette(pal);
    let (title, artist, dur, pos) = match sample {
        "jp" => ("\u{591c}\u{306b}\u{99c6}\u{3051}\u{308b}", "YOASOBI", 261, 151),
        "jp2" => ("Lemon", "\u{7c73}\u{6d25}\u{7384}\u{5e2b}", 255, 70),
        "long" => ("Scenes from an Italian Restaurant (Live at Shea Stadium)", "Billy Joel", 245, 62),
        "live" => ("Lofi Hip Hop Radio", "Lofi Girl", 0, 0),
        _ => ("Midnight City", "M83", 243, 84),
    };
    let media = MediaSnapshot {
        active: true,
        playing,
        title: String::from(title),
        artist: String::from(artist),
        aumid: String::from("Spotify.exe"),
        can_seek: true,
        start_100ns: 0,
        end_100ns: dur * 10_000_000,
        position_100ns: pos * 10_000_000,
        last_updated_ft: 0,
        art_version: 1,
        thumbnail: cover,
    };
    let frame = Frame { media: &media, bands: meter.then_some([0.5, 0.86, 1.0, 0.62, 0.36]), app_hover, pressed, scrub };
    // a slice of dark taskbar, the strip where the window puts it
    let sw = renderer.size().0;
    let tb = windows_sys::Win32::Foundation::RECT { left: 0, top: 0, right: sw, bottom: 48 * k };
    let mut img = pk_lcd::raster::Canvas::new((sw + 8 * k) as usize, (48 * k) as usize);
    img.rect(0, 0, img.w as i32, img.h as i32, pk_lcd::theme::Rgba { r: 36.0 / 255.0, g: 32.0 / 255.0, b: 38.0 / 255.0, a: 1.0 });
    img.rect(0, 0, img.w as i32, k, pk_lcd::theme::Rgba { r: 68.0 / 255.0, g: 66.0 / 255.0, b: 69.0 / 255.0, a: 1.0 });
    pk_lcd::raster::compose(&mut img, renderer.frame(&frame), 0, pk_lcd::bar_top(&tb, k));
    let png = pk_lcd::raster::png(img.w, img.h, &img.rgba());
    match pk::fs::write_file(path, &png) {
        Ok(()) => {
            wl!(out, "Wrote {path}");
            0
        }
        Err(e) => {
            wl!(out, "Error: {e}");
            2
        }
    }
}
