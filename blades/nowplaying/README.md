# NowPlaying

Live media cover, seekable timeline and 5-band audio frequency meter docked in the Windows 11 taskbar.

## What it does

- **Pulse's look**: one LCD under cover glass, like a calculator's, in the theme Pulse is set to.
  Pulse's bar lines up right after it in the taskbar.
- **Live SMTC control**: the album cover and the source app's icon on a colour screen, the title
  and artist on the LCD (any script), elapsed and length in seven segments, three keys for
  previous, play/pause and next, and a seekable timeline that shows the time under the pointer.
  Clicking the cover or the title brings the playing app to the front.
- **Live audio frequency meter**: reads PC audio via WASAPI loopback through a 512-point FFT into
  5 bars on the LCD (pauses capture automatically when nothing is playing).
- **Zero-flicker docking**: owned by `Shell_TrayWnd` so clicking between apps and the taskbar never
  blinks, never steals focus, and hides behind fullscreen windows.

## Command line

```text
NowPlaying.exe                        start the taskbar strip (single instance)
NowPlaying.exe --status               print the current SMTC media session (read-only)
NowPlaying.exe --autostart on|off|status
NowPlaying.exe --exit                 close the running strip
NowPlaying.exe --settings             print settings for PocketKnives Settings
NowPlaying.exe --set key=value ...    update settings
NowPlaying.exe --preview-render PATH  render the strip to a PNG (--theme, --scale, --sample, ...)
NowPlaying.exe --version              print version
```

## Build

```powershell
cargo build --release -p nowplaying
```
