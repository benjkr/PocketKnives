# Pulse

What it does now. Keep it current in the same change, and lean.

## Window

- **In the main taskbar**: a layered window (`UpdateLayeredWindow`) that never takes focus,
  showing just the metric tiles with no faceplate or shadow so the glass and its surround sit in
  the taskbar itself, and a 19-dot-row graph so the bar fills the taskbar (4 pixels above and below
  on a 48-pixel taskbar). It goes in the main taskbar right after NowPlaying's strip (at its left
  end without NowPlaying), centred top to bottom, reserving nothing. Owned by `Shell_TrayWnd` so it
  stays above the taskbar, raised again when the taskbar rises over it, and it follows the taskbar
  and NowPlaying each second and a restarted Explorer (hiding while no taskbar exists). It
  registers with `SHAppBarMessage` (`ABM_NEW`, claiming no space) to hear taskbar moves. It hides
  while the foreground window covers the main taskbar's monitor (`pk::taskbar`, NowPlaying's
  rule), checked each second and whenever the shell reports a full-screen app (its report doesn't
  say on which monitor).
- **Scaling**: every design pixel is a whole number of device pixels, the nearest to the taskbar's
  scaling and at least 1 (100% and 125%: 1; 150% to 225%: 2; 250%: 3), so the dot matrix and the
  engraving stay sharp. The panels are half again the bar's size: they have their own design
  pixels, two thirds of the bar's, drawn at the bar's scale (at 100%, one device pixel each), a
  whole step less at a time where the tallest wouldn't fit beside the bar.
- **Once a second** it samples the system and redraws. Hovering a metric shows its panel above it
  (below it in a taskbar along the top); the panel stays while the pointer crosses to it and is on
  it, and goes when the pointer leaves both. The panel never takes focus; its keys take clicks.
  Right-click the bar: Theme (every theme, the current one checked) and Exit.

## Look

The approved design "M2" (`src/bar.rs` holds its geometry; one bar design pixel = one CSS pixel
of the mock; the panels are the mocks at half again their size, on whole panel design pixels):

- From the left, the metric tiles CPU, memory, GPU, disk and network (each can be hidden), with no
  faceplate or shadow so the glass and surround sit directly in the taskbar.
- **Metric tiles share one surround and one glass**: the surround is a band along the bottom with
  a tower for each tile's digit window; the glass under all the graphs is one piece, with a dotted
  divider between metrics. Each metric's icon sits in the gap left of its tower.
- **Digit windows**: seven-segment readouts leaning 9°, with unlit (ghost) segments; every digit
  has the same cell and a 1 sits in its middle, so nothing moves as values change. Meters show
  `0`–`100` and a `%` drawn on the glass; the network shows up and down rates as at most three
  digits and K, M or G (KB/s, MB/s, GB/s).
- **Graphs** (dot matrix, one design pixel a dot, 19 rows tall): CPU, a bar per core (pairs and so on merged to
  at most 14, each the busiest core in it); memory and GPU, a stepped line of the last ~45
  seconds; disk, bars; network, upload as a line in the ink above a centre axis and download filled
  below in its own, fainter colour, on a log scale to 10 MB/s. While the history fills up, graphs end at the right edge (now).
- **Hot**: a meter above 70%, or network traffic of 1 MB/s or more either way. Hot pixels take
  the `hot` colour, and the metric's icon takes `iconHot`.
- **The panel**: the metric's name and value, the last minute at three times the bar's dot size
  with axes
  (and a dotted 70% line; on disk with two or more physical disks, a two-column grid of per-disk
  bar graphs at twice the dot size, up to 8, each with its drive letters and current active
  percentage above ~43 seconds of history, growing the screen to fit beyond four disks; with one
  disk, its drive letter beside `DSK`), and a
  footer: per-core bars and the effective clock speed (CPU);
  used and total memory (memory); used and total dedicated video memory (GPU); read and write
  rates (disk); up and down rates (network). Rates in the panels carry `/S` (K/S, M/S, G/S:
  KB, MB and GB a second).
- **Open in Task Manager**: every panel's screen carries a key where its glass's top-left corner
  would be, in a pocket of the ring: the ring's width round it, the glass cut back to make room.
  It bears an external-program icon (a box open at its top right with an arrow out of it) and no
  text. Pressing it opens Windows Task Manager (`taskmgr.exe` via `ShellExecuteExW`) and dismisses
  the panel.
- **Top processes and services** (design "P4" with the colour screen of "S2"; CPU, memory, GPU
  and disk panels, not the network's): under the screen, behind a parting line, the panel's
  body holds two windows: the top 7 programs, and under them the top 3 services (programs whose
  processes run in session 0, where services and the system run; the same name in a user's
  session and in session 0 counts as two). A part with fewer programs has blank rows. What can
  change is on glass, what is fixed is engraved in the plastic, and a key only travels when
  pressed.
  - Engraved: each window's heading (`TOP PROCESSES`, `TOP SERVICES`), its row numbers (1–7,
    1–3) and a tick from each row to its key. Lettering on the plastic is in capitals like a
    calculator's printed labels: Arial Bold (every Windows has it), 7.5 panel design pixels to
    the capitals' top, unhinted so the letters space evenly. Text on glass stays in the 5 x 7
    pixel font.
  - The keys' legend is a multiplication sign `×`.
  - Each window is one cover glass over two displays, with black printed on its back
    round the LCD's opening and over a colour screen at its left. It reflects a window behind
    the viewer (design "G3"): the upper glass a shade lighter, fading out at a horizon, and a
    glint on its top edge. While the panel is open the horizon rises and falls with the pointer
    and the glint follows it across, easing there about 30 times a second; only the glare is
    redrawn, and nothing when it has settled.
  - The LCD: a row per program, 16 pixels apart: its name (9 characters, `~` for the rest), a
    bar of its share of the whole (the CPU, all memory, the GPU, all programs' I/O) and its
    value (disk rates with `/S`, their bars shorter by its width). A program over 70% of the
    whole is hot (not for I/O).
  - The colour screen: each row's program's own icon, read from its file, 12 x 12 pixels of one
    panel design pixel each, with no tile round it (the screen's black is the print's). A program
    whose file can't be read (system and protected processes) or that has no icon shows a cog;
    the program that couldn't be ended shows a padlock; the selected row's cell lights.
  - A key per row: the first press selects the program (its row in inverse, its icon's cell lit,
    for 5 s); a second press on it ends every process with that name. A second press as quick as
    a double-click is ignored. A program Pulse can't end shows `ACCESS DENIED` and a padlock.
  - The rows hold still while the pointer is over the process list or its kill keys, or while a
    row is selected, held or refused — lighting the round `HOLD` lamp on the `TOP PROCESSES`
    heading row above the `×` keys column (hovering the top screen or Task Manager key keeps
    sorting live, and the initial 0.3 s settle reading still updates the ranking once); a program
    that ends meanwhile leaves its row blank.

## Themes

A theme is one flat JSON object of colours (`"#rrggbb"` or `"#rrggbbaa"`), nothing else, with
every key below and no others; a broken theme file is refused with the reason. The drawing code
never names a theme. The built-in themes are `crates/pk-lcd/themes/*.json`, embedded at build
time (adding a file adds a theme); a file in `%APPDATA%\Pulse\themes` adds a theme or replaces a
built-in of the same name. Pulse's `theme` setting is the suite's: NowPlaying follows it, and
Pulse tells a running NowPlaying when its settings change.

| Key | Role |
|---|---|
| `plateTop`, `plateUpper`, `plateLower`, `plateBottom` | The panel faceplate's gradient at 0%, 22%, 55% and 100% of its height |
| `plateDotLight`, `plateDotDark` | The panel faceplate's stipple dots |
| `plateEdgeTop`, `plateEdgeBottom` | The panel faceplate's top and bottom edge lines (and parting line) |
| `hover` | The tint behind the tile under the pointer |
| `surroundTop`, `surroundBottom` | The surround's gradient |
| `surroundLipAbove`, `surroundLipBelow` | The lips half a pixel above and below the surround |
| `glassTop`, `glassBottom` | The glass's gradient |
| `glassShadow`, `glassEdge`, `glassGlow` | The shadow under the glass's top edges, its inner edge line, a glow below it |
| `gridLine`, `gridTint` | The lines between dot-matrix pixels, the tint of an unlit pixel |
| `ink`, `inkGhost`, `inkShadow` | Lit pixels and segments, unlit segments, the shadow lit ink casts |
| `fill` | The body of a bar or filled area under its lit top row |
| `hot`, `divider` | Hot pixels; the dotted dividers |
| `netDown`, `netDownFill` | The network graph's download: its outer row, the area between that and the axis |
| `icon`, `iconHot`, `iconShadow` | A metric's icon on the bar, its colour when hot, and its shadow one pixel above |
| `engrave`, `engraveLipAbove`, `engraveLipBelow` | Engraved labels and ticks on the panel's faceplate, and the lips one pixel above and below |
| `panelShadow`, `panelRing`, `panelRingLip` | The panel's shadow, the ring round its screens, the highlight under that ring |
| `keyTop`, `keyBottom` | A key cap's gradient |
| `keySide`, `keyEdge`, `keyShadow` | A key's side wall under the cap, the lit top row of the cap, its shadow on the plate |
| `keyLegend` | The legend on a key |
| `coverMask`, `coverGlare`, `coverEdge` | The list window's cover glass: the black printed on its back, the reflection across it, its lit top edge |
| `appSel`, `appNone`, `appDeny` | The colour screen: a selected row's lit cell, the icon of a program with none, the padlock of one that couldn't be ended |
| `live` | NowPlaying's `LIVE` for live media (Pulse doesn't use it) |

## Readings

`src/metrics.rs`, sampled once a second: per-core and total CPU load and the effective clock
speed; memory in use; GPU load (the busiest engine type, as Task Manager shows it) and dedicated
video memory; per-physical-disk active time (the busiest disk for the bar's summary, sorted by
drive letter) and total read and write rates; network bytes up and down on the
connected physical adapters. No administrator rights; temperatures aren't shown.

Per program (`src/procs.rs`), from when the pointer comes to the bar until it has been away
10 seconds, so a list opens with its rows: a list that opens before the second's sample read
them reads them at once, and again 0.3 seconds after the reading began when that was sooner
(their GPU shows from the next second). One `NtQuerySystemInformation` snapshot a second gives each process's CPU time, private working set
(Task Manager's memory column) and I/O bytes; GPU comes from the same GPU engine counter, per
process, the busiest engine type. Processes with one image name are summed. Ending a program
opens each of its processes for termination; one that can't be (elevated, protected, another
user's, System, Pulse itself) makes the result denied. Network traffic per process needs
administrator rights, so the network panel has no list.

## Settings and command line

Settings (`%APPDATA%\Pulse\settings.ini`; next to the exe in preview mode):
`theme` (a choice of every theme), and `cpu`, `memory`, `gpu`, `disk` and `network`
(toggles, all on). Printed and changed through the [blade settings](../../../../docs/specs/blade-settings.md)
contract; a running bar applies a change at once.

```text
Pulse.exe                          start the bar (single instance)
Pulse.exe --exit                   close the running bar
Pulse.exe --autostart on|off|status
Pulse.exe --status [seconds]       print live readings, one line a second (default 3)
Pulse.exe --top [seconds]          print the top 10 programs by CPU, memory, GPU and I/O (default 2)
Pulse.exe --settings               print settings for PocketKnives Settings
Pulse.exe --set key=value ...      change settings
Pulse.exe --preview-render PATH [--theme NAME|FILE.json] [--scale 1|2|3|4] [--panel cpu|mem|gpu|dsk|net] [--live SECONDS] [--select ROW] [--deny ROW] [--press ROW|tm] [--hold]
Pulse.exe --version
```

`--preview-render` draws the bar (and a panel, above its tile) to a PNG without opening a window:
with the design mock's sample values and programs, or with `--live`, that many
seconds of this machine's readings. The list's icons are those of this
machine's running programs with the rows' names. `--select`, `--deny` and `--press` show a
list row (1–10) selected, refused, or with its key held down (`--press tm` holds the Task Manager
key); `--hold` lights the list's `HOLD` lamp.
