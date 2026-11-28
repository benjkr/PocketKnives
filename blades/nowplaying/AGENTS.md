# AGENTS.md: NowPlaying

NowPlaying: a Windows 11 taskbar strip in Pulse's look that shows the current media's album cover,
app logo, title and artist, live 5-band audio frequency meter, elapsed and length, transport keys
and a seekable timeline. Rust, `no_std` on `pk`, shipped as one small exe with no runtime.

**The suite's [`AGENTS.md`](../../AGENTS.md) comes first**: its rules hold here too. Paths and
commands here and in this blade's `docs/` are from `blades/nowplaying/`.

## Rules for NowPlaying

- **The exe**: `no_std` on `crates/pk`, drawn with Pulse's rasterizer and pen (`crates/pk-lcd`,
  no Direct2D); WinRT SMTC, WASAPI loopback and WIC (the cover) through the workspace's
  `crates/pk-windows` (generated `windows-bindgen` bindings, no hand-written vtables), plain Win32
  and GDI (glyphs for text the pixel font lacks) through `windows-sys`. No new crates without the
  user's say.
- **Pulse's look, Pulse's theme**: the geometry is the approved mock "Counter, three rows" (one
  design pixel = one CSS pixel); colours come only from the theme Pulse is set to, never from the
  album; what can change is on the glass, readouts have fixed cells, and a key only travels when
  pressed (its legend and colour never change; play or pause shows on the glass).
- **Zero-flicker taskbar docking**: the layered window is owned by `Shell_TrayWnd`
  (`GWLP_HWNDPARENT`), uses `WS_EX_NOACTIVATE` + `MA_NOACTIVATE` on left-clicks, and is the strip
  itself: at the taskbar's left end, whole device pixels a design pixel and its rows centred as
  Pulse's are (`pk_lcd::scale`, `pk_lcd::bar_top`), so Pulse's bar lines up after it.
- **Zero-jump scrubbing**: the timeline's 4 rows never move inside their 14 px hit band; hover
  and drag only add the ghost bar and the cursor, and the elapsed readout shows the pointer's time.
- **Budget**: one exe under 0.5 MB importing only Windows DLLs; idle CPU 0% when paused/hidden
  (loopback capture stops when paused or hidden).

## Running things

- Build in scratch (foreground after warm-up, ~5 s; ~25 s clean):
  `cargo build --release -p nowplaying --target-dir <dir>`
- Visual check without touching the live taskbar:
  `<dir>\release\NowPlaying.exe --preview-render <out.png> --theme navy --scale 2 [--sample jp] [--paused] [--scrub 0.6] [--press play] [--hover-app] [--cover <image>]`
- Read-only SMTC check against the active player:
  `<dir>\release\NowPlaying.exe --status`

## Verification

- `cargo build --release -p nowplaying --target-dir <dir>` succeeds with zero warnings.
- `--version`, `--help`, `--settings`, `--set` (with `POCKETKNIVES_SETTINGS_PREVIEW=1`),
  `--status`, and `--preview-render` all exit cleanly and produce expected output.
- On visual changes, look at `--preview-render` PNGs for every theme at `--scale 1` and `2`, with a
  cover, paused, scrubbing, a key held and the `jp`, `jp2`, `long` and `live` samples.

## Specs

| Area | Spec |
|---|---|
| Look, SMTC, WASAPI frequency meter, taskbar docking, settings and CLI | [nowplaying](docs/specs/nowplaying.md) |
