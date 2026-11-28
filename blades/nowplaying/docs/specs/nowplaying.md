# NowPlaying

What it does now. Keep it current in the same change, and lean.

## Look and layout

The approved design "Counter, three rows" in Pulse's look (`src/render.rs` holds its geometry; one
design pixel = one CSS pixel of the mock), drawn by `pk_lcd`'s rasterizer into a premultiplied
BGRA layered window (`UpdateLayeredWindow`):

- **Size and place**: `322 x 43` design pixels, `k` whole device pixels each (Pulse's scale: 100%
  and 125% 1, 150% to 225% 2, 250% 3), at the main taskbar's left end with its rows centred as
  Pulse's bar's are, so Pulse's bar lines up right after it. The strip's clear pixels have an
  alpha of 1/255, so all of it takes clicks.
- **Colours**: the theme Pulse is set to (`pk_lcd::theme`: Pulse's `theme` setting, a user theme
  file or a built-in), read at start and again on the reload message, which Pulse sends when its
  settings change. Without Pulse, the default theme.
- **One cover glass in a ring** over two displays, with black printed on its back round the LCD's
  opening and the colour screen, the reflection of Pulse's lists at rest and a lit top edge. Its
  top right corner is cut away for the keys.
- **The colour screen**: the album cover, `31 x 31` picture pixels (WIC, Fant) one design pixel
  each; the playing app's own icon (`src/app.rs`: the session's AppUserModelID in
  `shell:AppsFolder`, else the running exe of that name, as for Spotify's `Spotify.exe`) cut down
  to `8 x 8` as a badge in its bottom right corner on the screen's black. No cover: the screen
  stays black.
- **The LCD**, top to bottom:
  - the title: in the 3x5 pixel font's capitals at twice the dot size, cut with `~`; a title with
    a character the font lacks is drawn in MS Gothic's 11 px bitmap glyphs instead (GDI, with
    Windows' font linking), cut with two dots;
  - the artist on its own row, the same way at the font's own size (10 px glyphs);
  - the bottom row: the 5-band meter (bars over a filled body, a dot each when paused, none with
    the meter off), the elapsed time and the length in seven segments (`888:88`, minutes up to 999,
    unused cells unlit; for live media, which has none, the elapsed cells unlit and `LIVE` in the pixel
    font at twice the dot size, in the theme's `live` red, in the length's place), and between them the timeline as Pulse's
    list share bar: three rows of bar to the position over a dotted fourth row.
  - Play and pause annunciators under the keys, one lit.
- **The keys**: previous, play-pause and next as Pulse's keys (`13 x 8`, the theme's key colours,
  fixed legends) in the notch; a pressed key's cap drops a pixel over its wall. Each takes clicks
  in a `16 x 16` area.
- **Hover**: on the timeline, a ghost bar from the position to the pointer and a two-dot cursor,
  the elapsed readout showing the pointer's time; on the cover or the title, a dotted underline
  under the title, and a click opens the playing app (see below).
- Only the meter animates: a frame is the cached glass and cover, the LCD, then the cached
  reflection and keys.

## Media and audio

- **SMTC** (`src/smtc.rs`): MTA worker using `GlobalSystemMediaTransportControlsSessionManager`.
  Subscribes to session, property, playback and timeline changes, interpolates live position while
  playing (`Position + (now_utc - LastUpdatedTime)`), decodes thumbnails via WIC, and executes
  play/pause, skip and seek commands asynchronously.
- **Audio spectrum** (`src/audio.rs`, `src/fft.rs`): WASAPI shared-mode loopback on the default
  render endpoint, 512-point Hann-windowed radix-2 FFT into 5 log-spaced perceptual frequency
  buckets (`40–150`, `150–420`, `420–1200`, `1200–3600`, `3600–14000 Hz`) with smooth AGC and
  fast-attack/slow-decay smoothing. Capture stops automatically when paused, hidden, or disabled,
  and re-opens automatically after default audio device switches.

## Z-order and window behavior

- Owned by `Shell_TrayWnd` (`GWLP_HWNDPARENT`) so Windows moves it atomically with the taskbar on
  every frame without flicker, plus an `EVENT_SYSTEM_FOREGROUND` hook, `TaskbarCreated` handler,
  and Z-order checks that re-raise the strip above `Shell_TrayWnd` whenever the taskbar rises over
  it (such as after a fullscreen window or SnipSnap overlay closes).
- `WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE` and `WM_MOUSEACTIVATE -> MA_NOACTIVATE` on left-clicks so
  clicking controls or scrubbing never steals focus.
- **Open the app**: clicking the cover or the title (press and release on it) brings the playing
  app's window to the front, restoring it if minimized (`src/app.rs`). The app's exe is the
  Apps-folder entry's link target (Chrome, Edge) or the running exe of that name (Spotify); its
  window is the visible, unowned, titled top-level window of a process running that exe whose
  title contains the track title (a browser window showing the playing tab), else the topmost
  one. Cloaked windows count, so one on another virtual desktop is switched to. With no window
  (closed to the tray, Store apps) it launches the Apps-folder entry or the exe, which a running
  app answers by showing itself. A browser comes forward on its current tab, not the playing one
  unless that tab is showing.
- Right-click opens a context menu (play/pause, previous, next, frequency meter, exit). The strip
  is made foreground while it's open so a click anywhere outside closes it, and focus goes back to
  the previous window unless that click moved it.
- Hidden when no media session is active, and behind visible, uncloaked fullscreen windows
  (ignoring desktop shell windows like `Progman` and `WorkerW`).

## Settings, single instance and CLI

- Single instance via `Local\PocketKnives.NowPlaying.v1` mutex and `PocketKnives.NowPlaying.Strip`
  window class. Reload message: `PocketKnives.NowPlaying.Reload.v1`; exit message:
  `PocketKnives.NowPlaying.Exit.v1`.
- Settings live in `%APPDATA%\NowPlaying\settings.ini` (or `nowplaying-preview.ini` beside the exe
  when `POCKETKNIVES_SETTINGS_PREVIEW=1`): `visualizer` (`1` | `0`). The theme is Pulse's setting.
- `--preview-render PATH` draws the strip over a slice of dark taskbar with a sample track:
  `--theme NAME` (default Pulse's), `--scale 1-4` (default 2), `--sample latin|jp|jp2|long|live`,
  `--paused`, `--scrub 0..1`, `--press prev|play|next`, `--hover-app`, `--no-meter`,
  `--cover FILE` (an image for the cover).
- Sign-in autostart uses `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\NowPlaying` via
  `--autostart on|off|status`.
- Exit codes: `0` ok, `1` no active media (`--status`), `2` invalid arguments or error.
