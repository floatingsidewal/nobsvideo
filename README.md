![NoBSVideo: Double-click a video. It plays. That's it.](assets/brand/nobs-video-banner.png)

# NoBSVideo

**Double-click a video. It plays. That's it.**

I hate bloatware. I hate video players that want an account, show ads, push a
"library", run a background service, phone home, ask me to rate them, or open a
settings wizard before showing me the video. Windows is full of them, and so is
every other platform.

So I made my own. NoBSVideo is built for me, for my own use, and it does only
what I need. If you want the same thing, you're welcome to it.

## What it does

- **Plays almost anything**: MP4, MKV, WebM, MOV, AVI, WMV, FLV, MPEG, TS/M2TS,
  OGV, 3GP and more, with hardware decoding where your GPU supports it.
- **Opens straight into playback.** No home screen, no library, no splash.
- **Works without a graphics card**, in VMs, Windows Sandbox and Remote Desktop:
  it falls back to drawing with the CPU. Slower, but it plays.
- **One-click export**: MP4, WEBM, GIF or MP3, or save the current frame as PNG.
  The copy goes next to the original. Nothing is ever overwritten, and there is
  no "are you sure?".
- **PowerToys Peek**: press Ctrl+Space in Explorer. Peek plays common formats
  itself, and NoBSVideo fills in a preview for the ones Peek can't play (FLV,
  MPEG, TS, OGV and others). The Explorer preview pane gets the same preview.
- **Step through a folder** with Page Up / Page Down, and press Delete to send a
  video to the Recycle Bin.

That's the whole list. Clip editing comes later, and it will stay simple.

## Screenshots

![Playing a video, with the seek bar, volume, speed, repeat and the one-click export buttons](docs/screenshots/playback.png)

| | |
|---|---|
| ![Nothing open yet: drop a video or click Open](docs/screenshots/start.png) | ![Exporting a WebM copy, with progress and a cancel button](docs/screenshots/exporting.png) |
| Nothing open yet | One click exports a copy |
| ![The saved copy, with Show in folder](docs/screenshots/saved.png) | ![File info: container, codecs, resolution, frame rate, audio](docs/screenshots/info.png) |
| Saved next to the original | File info (I) |

## What it doesn't do

No accounts. No ads. No telemetry. No updater running in the background. No
media library. No tray icon. No startup entry. It doesn't change your settings
until you ask it to.

## Install

**Windows** (once the first release is published):

```
winget install floatingsidewal.NoBSVideo
```

That puts `nbv` on your PATH. To make it your video player, open **••• >
Register locally** in the app (or run `nbv --register`), then click **Set
default** in the Settings page that opens. Windows doesn't let apps make
themselves the default, which is fine by me. **Unregister** undoes all of it.

winget picks the right build for your PC: x64 (Intel and AMD) or ARM64
(Snapdragon and other Windows on ARM machines).

Or download the zip for your PC from
[Releases](https://github.com/floatingsidewal/nobsvideo/releases), unzip it
anywhere and run `nbv.exe`:

- `NoBSVideo-<version>-windows-x64.zip` for Intel and AMD PCs
- `NoBSVideo-<version>-windows-arm64.zip` for Windows on ARM

macOS and Linux will come later. The code is cross-platform, but only Windows
is built and tested today.

## Keys

| Key | Does |
|---|---|
| Space, K, click | Play / pause |
| ← / → | Back / forward 5 s (Shift: 1 s) |
| J / L | Back / forward 10 s |
| , / . | Previous / next frame |
| ↑ / ↓, mouse wheel | Volume |
| M | Mute |
| [ / ], Backspace | Slower / faster, normal speed |
| R | Repeat |
| Page Up / Page Down | Previous / next video in the folder |
| S | Save the current frame as PNG |
| F, F11, double-click | Full screen |
| I | File info |
| Delete | Move to the Recycle Bin |

## Command line

```
nbv video.mkv                              play
nbv --convert mp4|webm|gif|mp3 <files or folders>
nbv --register | --unregister
```

## About the size

The app itself is about 12 MB. The download is about 52 MB (a little less on
ARM64) because it includes
libmpv, the open source mpv engine with FFmpeg built in. That's the part that
plays every format without asking you to install codec packs. It sits next to
`nbv.exe` and does nothing until you open a video.

## Build

Needs Rust (MSVC toolchain) and the VS 2022 C++ Build Tools.

```
pwsh ./build.ps1              # dist\NoBSVideo-<version>-windows-<arch>.zip for this PC
pwsh ./build.ps1 -Test        # also runs the tests, including real encodes
pwsh ./build.ps1 -Arch arm64  # Windows on ARM (from x64, needs the VS ARM64 build tools)
```

The build downloads a pinned libmpv (see [fetch-mpv.ps1](fetch-mpv.ps1)).
Releases are built by GitHub Actions; see [RELEASING.md](RELEASING.md).

## Licence

My code is MIT. The bundled libmpv is GPL, so the download as a whole is
distributed under the GPL. Details are in [THIRD-PARTY.md](THIRD-PARTY.md).

Part of the No BS family, with
[NoBSPhotos](https://github.com/floatingsidewal/nobsphotos) and
[NoBSSounds](https://github.com/floatingsidewal/nobssounds).
Same idea, same mark: each one does its job and nothing else.
