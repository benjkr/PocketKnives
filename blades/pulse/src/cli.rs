//! Command-line options for `Pulse.exe`.
use crate::bar::{self, Item, Layout, PanelKey};
use crate::model::Model;
use crate::raster::{self, Canvas};
use crate::settings::{self, Settings};
use crate::theme;
use alloc::format;
use alloc::string::String;
use core::fmt::Write;
use pk::out::{StdoutKind, Writer, attach_parent_console, console_output, stdout_handle, stdout_kind};

macro_rules! wl {
    ($out:expr, $($t:tt)*) => {{ let _ = write!($out, $($t)*); $out.write_bytes(b"\r\n"); }};
}

const HELP: &str = "Pulse \u{2014} a calculator-style system monitor strip in the taskbar.\r\n\
\r\n\
  Pulse.exe                          start the bar (single instance)\r\n\
  Pulse.exe --exit                   close the running bar\r\n\
  Pulse.exe --autostart on|off|status\r\n\
  Pulse.exe --status [seconds]       print live readings, one line a second (default 3)\r\n\
  Pulse.exe --settings               print settings for PocketKnives Settings\r\n\
  Pulse.exe --top [seconds]          print the top 10 programs by CPU, memory, GPU and I/O (default 2)\r\n\
  Pulse.exe --set key=value ...      change settings\r\n\
  Pulse.exe --preview-render PATH [--theme NAME|FILE.json] [--scale 1|2|3|4] [--panel cpu|mem|gpu|dsk|net]\r\n                       \
[--live SECONDS] [--select ROW] [--deny ROW] [--press ROW|tm] [--hold]\r\n                                     \
draw the bar with the design's sample values to a PNG\r\n\
  Pulse.exe --version                print the version";

pub fn run(args: &[String]) -> u32 {
    let mut out = open_console();
    match args[0].to_ascii_lowercase().as_str() {
        "--version" => {
            wl!(out, "Pulse {}", env!("CARGO_PKG_VERSION"));
            0
        }
        "--help" | "-h" | "/?" => {
            wl!(out, "{HELP}");
            0
        }
        "--settings" => {
            out.write_bytes(Settings::load().format_blade_settings().as_bytes());
            0
        }
        "--set" => match Settings::load().apply_pairs(&args[1..]).and_then(|s| s.save()) {
            Ok(()) => {
                crate::window::notify_settings_changed();
                0
            }
            Err(e) => {
                wl!(out, "{e}");
                2
            }
        },
        "--status" => crate::status::run(&mut out, args.get(1).and_then(|s| s.parse().ok()).unwrap_or(3)),
        "--top" => crate::status::top(&mut out, args.get(1).and_then(|s| s.parse().ok()).unwrap_or(2)),
        "--exit" => {
            crate::window::request_exit();
            0
        }
        "--autostart" => match args.get(1).map(|a| a.to_ascii_lowercase()).as_deref().unwrap_or("status") {
            "status" => {
                wl!(out, "Autostart: {}", if settings::autostart_enabled() { "on" } else { "off" });
                0
            }
            v @ ("on" | "off") => match settings::set_autostart(v == "on") {
                Ok(()) => {
                    wl!(out, "Autostart: {v}");
                    0
                }
                Err(e) => {
                    wl!(out, "Error: {e}");
                    2
                }
            },
            _ => {
                wl!(out, "Usage: Pulse.exe --autostart on|off|status");
                2
            }
        },
        "--preview-render" => preview(&mut out, &args[1..]),
        other => {
            wl!(out, "Unknown option {other}. Try --help.");
            2
        }
    }
}

fn open_console() -> Writer {
    if stdout_kind() != StdoutKind::None {
        return Writer::new(stdout_handle());
    }
    if attach_parent_console()
        && let Some(w) = console_output()
    {
        return w;
    }
    Writer::null()
}

fn preview(out: &mut Writer, args: &[String]) -> u32 {
    let Some(path) = args.first() else {
        wl!(out, "Usage: Pulse.exe --preview-render <path.png> [options]");
        return 2;
    };
    let (mut theme_arg, mut k, mut panel, mut live) = (String::from("ivory"), 1i32, None, 0u32);
    // The list's states, by row from 1: selected, refused, a key held down (row or `tm`), and hold.
    let (mut select, mut deny, mut press, mut hold) = (0usize, 0usize, None::<PanelKey>, false);
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--hold" {
            hold = true;
            i += 1;
            continue;
        }
        let v = args.get(i + 1).map(String::as_str).unwrap_or("");
        match args[i].as_str() {
            "--theme" => theme_arg = String::from(v),
            "--scale" => k = v.parse().unwrap_or(0),
            "--live" => live = v.parse().unwrap_or(0).min(64),
            "--select" => select = v.parse().unwrap_or(0),
            "--deny" => deny = v.parse().unwrap_or(0),
            "--press" => {
                press = if v == "tm" {
                    Some(PanelKey::TaskMgr)
                } else {
                    match v.parse::<usize>().ok().filter(|&r| (1..=bar::LIST_ROWS).contains(&r)) {
                        Some(r) => Some(PanelKey::Row(r - 1)),
                        None => {
                            wl!(out, "--press is a row from 1 to {} or tm", bar::LIST_ROWS);
                            return 2;
                        }
                    }
                };
            }
            "--panel" => {
                panel = match v {
                    "cpu" => Some(Item::Cpu),
                    "mem" => Some(Item::Mem),
                    "gpu" => Some(Item::Gpu),
                    "dsk" => Some(Item::Dsk),
                    "net" => Some(Item::Net),
                    _ => {
                        wl!(out, "--panel is cpu, mem, gpu, dsk or net");
                        return 2;
                    }
                }
            }
            o => {
                wl!(out, "Unknown option {o}");
                return 2;
            }
        }
        i += 2;
    }
    if !(1..=4).contains(&k) || [select, deny].iter().any(|&r| r > bar::LIST_ROWS) {
        wl!(out, "--scale is 1 to 4, and --select and --deny a row from 1 to {}", bar::LIST_ROWS);
        return 2;
    }
    let pal = if theme_arg.ends_with(".json") {
        match pk::fs::read_file(&theme_arg) {
            Some(b) => theme::parse(core::str::from_utf8(&b).unwrap_or("")).map_err(|e| format!("{theme_arg}: {e}")),
            None => Err(format!("Can't read {theme_arg}")),
        }
    } else {
        theme::load(&theme_arg)
    };
    let pal = match pal {
        Ok(p) => p,
        Err(e) => {
            wl!(out, "{e}");
            return 2;
        }
    };
    let m = if live > 0 {
        // this machine's readings, a second apart
        let mut m = Model::new();
        let mut c = crate::metrics::Collector::new();
        c.set_procs(true);
        for _ in 0..live {
            unsafe { windows_sys::Win32::System::Threading::Sleep(1000) };
            m.push(c.sample());
        }
        m
    } else {
        Model::mock()
    };
    let items = Settings::default().items();
    let l = Layout::new(k, &items);
    let (bw, bh) = l.size();
    let mut c = Canvas::new(bw, bh);
    let hover = panel.and_then(|p| l.tiles.iter().position(|t| t.item == p));
    bar::bar(&mut c, &l, &pal, &m, hover);
    // A panel is drawn above the bar where the window would put it.
    let img = if let (Some(item), Some(i)) = (panel, hover) {
        let pk = l.panel_k;
        let disks = if item == Item::Dsk { m.disks.len() } else { 0 };
        let (pw, ph) = bar::panel_size(pk, item, disks);
        let mut pc = Canvas::new(pw, ph);
        let row = |r: usize| r.checked_sub(1);
        let rows = bar::ranking(&m, item);
        // the icons of this machine's programs with those names (the sample's have no processes)
        let icons = if live > 0 { crate::icons::for_rows(&rows, &m.last.procs) } else { crate::icons::for_rows(&rows, &crate::procs::Sampler::new().sample()) };
        let held = bar::has_list(item) && (hold || select > 0 || deny > 0 || matches!(press, Some(PanelKey::Row(_))));
        let view = bar::ListView { rows, sel: row(select), denied: row(deny), down: press, held, icons };
        bar::panel(&mut pc, pk, &pal, &m, item, &view);
        bar::panel_glare(&mut pc, pk, &pal, item, disks, (0.0, 0.0));
        let margin = bar::PANEL_MARGIN * pk;
        let px = (l.panel_x(i) * k as f32) as i32 - margin;
        let body = bar::panel_h(item, disks) * pk;
        let py = -bar::PANEL_GAP * k - body - margin;
        let (ox, oy) = ((-px).max(0), -py);
        let w = (px + ox + pc.w as i32).max(bw as i32 + ox) as usize;
        let h = (py + oy + pc.h as i32).max(bh as i32 + oy) as usize;
        let mut all = Canvas::new(w, h);
        raster::compose(&mut all, &c, ox, oy);
        raster::compose(&mut all, &pc, px + ox, py + oy);
        all
    } else {
        c
    };
    let png = raster::png(img.w, img.h, &img.rgba());
    match pk::fs::write_file(path, &png) {
        Ok(()) => {
            wl!(out, "Wrote {path} ({}x{})", img.w, img.h);
            0
        }
        Err(e) => {
            wl!(out, "{e}");
            1
        }
    }
}

