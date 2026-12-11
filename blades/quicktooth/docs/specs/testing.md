# Testing: what to run and what it proves

Part of QuickTooth's specs (index in [`AGENTS.md`](../../AGENTS.md)). Keep it current in the same change, and lean.

## Shared code (looks and behaviour)

- `cd sim; bun qt-sim.mjs test` (about a minute) runs:
  - `parity`: the browser build's icons against `QuickTooth.exe --render-icons`, within 1/255.
  - `menu-check`: standard menu layout and drawing against real Win32 captures. The
    `popup-header` and `header-anim` scenarios exercise the main menu's own rows.
  - Taskbar geometry against UI Automation measurements.
  - Physical-pixel integrity at 100–200% scaling.
  - Every scenario in `sim/scenarios` that asserts something.
- A new behaviour or bug gets a scenario with expectations (tooltip, icon state, log lines,
  timeline).
- A refactor that shouldn't change behaviour: run every scenario with seeds 1–3 before and after
  and diff each `quicktooth.log`, `timeline.json` and `final-state.json`. They must be identical.

## Windows side and devices (the simulator doesn't run these)

All read-only, from a build in a scratch folder (not installed), with `APPDATA`, `LOCALAPPDATA`
and `USERPROFILE` pointed at a scratch profile: `--battery`, `--watch-endpoints` and a
`--settings-roundtrip` of a broken file append to `quicktooth.log` in the settings folder.

- `--list --all` and `--probe <endpoint id>` diffed against the previous build's output: device
  discovery and grouping unchanged.
- `--render-icons <dir>`, compared byte for byte, for any change that shouldn't alter the look.
- `--stress-enumerate 300`: the handle count stays flat. COM objects are released.
- `--selftest-icons`: the real controller through hundreds of animation frames as HICONs, with GDI
  and USER object counts staying flat.
- `--watch-endpoints 15`: the notification callback works through its COM vtable, and the audio
  service delivers callbacks.
- `--battery`: adverts heard with 0 handler errors (the reading needs the AirPods out of the case).
- `--preview-menu <dir>`: opens the real menu with the picture header for each place the buds
  can be, bottom right for a moment each, and saves a PNG of each menu window as Windows drew it
  (theme, header, rows). With `--animate` it plays the header's motion through closed, lid open,
  left out, both out, back in, closed in one open menu and saves every tick's frame. It doesn't
  touch a running tray.
- `--watch-pods 20`: the advert watch hears the target and prints each change of where the buds
  are, with the advert's bytes (open the case, take a bud out, …).
- `dumpbin /dependents QuickTooth.exe`: only Windows DLLs and the universal CRT.
- `--settings-roundtrip` of a copy of the user's `settings.json`, against the previous build's
  output and against itself: byte-identical (also with `lowBatteryPercent` and `icon` in the file).
- `--settings` and `--set`, only with `POCKETKNIVES_SETTINGS_PREVIEW=1` (the scratch copy's own
  `settings.json`): a recognisable planted file shows up in `--settings`; a valid device, an
  unknown device, a bad battery value, `icon=airpods`, `icon=beats` and an unknown key, checking
  the exit code and the file after each; the real `settings.json` hash and `quicktooth.log`
  unchanged. The hand-off to a running tray can't be run before install; the `settings-set` and
  `icon-setting` scenarios cover the tray's side.
- The Tray icon pictures: `--write-setting-pictures` into a scratch suite stage, then
  `pk --preview settings` there in each look: the pictures show, a pick saves (Apply and OK in XP
  and Windows 10, at once in Windows 11), and with the pictures removed the setting is a
  drop-down.

## The installer

Silent install over a running copy; an update with autostart off (it stays off); uninstall (the
folder, Run value and Start menu entry go; settings stay); reinstall. Then the user's own state
is put back ([live testing](../working/live-testing.md)).

## Live, with the real AirPods

Only with the user's go, following [live testing](../working/live-testing.md). Check the log: a
send went only to the target's two IDs, and how long each connect and disconnect took.
