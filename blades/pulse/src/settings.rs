//! Settings (`%APPDATA%\Pulse\settings.ini`, or next to the exe in preview mode). Where they live
//! and the theme setting, which every blade in Pulse's look follows, are `pk_lcd::theme`'s.
use crate::bar::Item;
use crate::theme;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::ptr::null;
use pk::wide::to_wide;
use windows_sys::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW};
use windows_sys::Win32::Storage::FileSystem::CreateDirectoryW;

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE: &str = "Pulse";

/// The metrics in the order the bar shows them, with their setting keys and labels.
pub const METRICS: [(Item, &str, &str); 5] = [
    (Item::Cpu, "cpu", "Show CPU"),
    (Item::Mem, "memory", "Show memory"),
    (Item::Gpu, "gpu", "Show GPU"),
    (Item::Dsk, "disk", "Show disk"),
    (Item::Net, "network", "Show network"),
];

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Settings {
    pub theme: String,
    /// Per entry of [`METRICS`].
    pub show: [bool; 5],
}

impl Default for Settings {
    fn default() -> Self {
        Settings { theme: String::from(theme::DEFAULT), show: [true; 5] }
    }
}

impl Settings {
    pub fn load() -> Settings {
        let mut s = Settings::default();
        let Some(bytes) = pk::fs::read_file(&theme::pulse_settings_path()) else { return s };
        let Ok(text) = core::str::from_utf8(&bytes) else { return s };
        for line in text.lines() {
            if let Some((k, v)) = line.trim().split_once('=') {
                let _ = s.set(k.trim(), v.trim());
            }
        }
        s
    }

    pub fn save(&self) -> Result<(), String> {
        let dir = theme::pulse_dir();
        let wdir = to_wide(&dir);
        unsafe { CreateDirectoryW(wdir.as_ptr(), null()) };
        let mut text = format!("{}={}\r\n", theme::SETTING, self.theme);
        for (i, m) in METRICS.iter().enumerate() {
            text.push_str(&format!("{}={}\r\n", m.1, u8::from(self.show[i])));
        }
        pk::fs::write_file(&theme::pulse_settings_path(), text.as_bytes())
    }

    /// The metrics shown, in bar order.
    pub fn items(&self) -> Vec<Item> {
        METRICS.iter().zip(self.show).filter(|(_, on)| *on).map(|(m, _)| m.0).collect()
    }

    /// Lines for PocketKnives Settings (`docs/specs/blade-settings.md`).
    pub fn format_blade_settings(&self) -> String {
        let mut out = format!("{}\tchoice\t{}\tTheme", theme::SETTING, self.theme);
        for name in theme::names() {
            out.push_str(&format!("\t{name}={}", title(&name)));
        }
        out.push_str("\r\n");
        for (i, m) in METRICS.iter().enumerate() {
            out.push_str(&format!("{}\ttoggle\t{}\t{}\r\n", m.1, u8::from(self.show[i]), m.2));
        }
        out
    }

    /// Checks every `key=value` before changing anything.
    pub fn apply_pairs(&self, pairs: &[String]) -> Result<Settings, String> {
        let mut next = self.clone();
        for pair in pairs {
            let Some((k, v)) = pair.split_once('=') else { return Err(format!("Not a setting: {pair}")) };
            next.set(k, v)?;
        }
        Ok(next)
    }

    fn set(&mut self, k: &str, v: &str) -> Result<(), String> {
        if k == theme::SETTING {
            theme::load(v)?;
            self.theme = String::from(v);
            return Ok(());
        }
        let on = match v {
            "1" => true,
            "0" => false,
            _ => return Err(format!("{k} is 1 or 0, not {v}")),
        };
        if let Some(i) = METRICS.iter().position(|m| m.1 == k) {
            self.show[i] = on;
        } else {
            return Err(format!("Unknown setting: {k}"));
        }
        Ok(())
    }
}

/// A theme's file name as a label: the first letter upper case.
fn title(name: &str) -> String {
    let mut c = name.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// Whether the bar starts when the user signs in (`HKCU\...\Run\Pulse`).
pub fn autostart_enabled() -> bool {
    pk::reg::string(HKEY_CURRENT_USER, Some(RUN_KEY), RUN_VALUE).is_some_and(|v| !v.trim().is_empty())
}

pub fn set_autostart(on: bool) -> Result<(), String> {
    let (key, name) = (to_wide(RUN_KEY), to_wide(RUN_VALUE));
    if on {
        let val = to_wide(&format!("\"{}\"", pk::env::exe_path()));
        let err = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, val.as_ptr().cast(), (val.len() * 2) as u32) };
        if err != 0 {
            return Err(format!("Could not turn on starting at sign-in (error {err})."));
        }
    } else {
        let err = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) };
        if err != 0 && err != ERROR_FILE_NOT_FOUND {
            return Err(format!("Could not turn off starting at sign-in (error {err})."));
        }
    }
    Ok(())
}
