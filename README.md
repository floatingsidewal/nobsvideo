![NoBSVideo: Double-click a video. It plays. That's it.](assets/brand/nobs-video-banner.png)

# NoBSVideo

**Double-click a video. It plays. That's it.**

No codec packs. No "choose a profile". No library to build first. NoBSVideo is a free,
open source video player for Windows that opens straight into the video, and turns it
into an MP4, a GIF or an MP3 when you click the button that says so.

**[Download NoBSVideo for Windows](https://github.com/floatingsidewal/nobsvideo/releases/latest)**

It's a zip. Take the `x64` one for Intel and AMD PCs, or `arm64` for ARM PCs such as
Snapdragon laptops, unzip it anywhere and run `nbv.exe`. It isn't code-signed yet, so
the first time, SmartScreen asks: click **More info > Run anyway**.
[More about installing](#install).

Like it? [Buy me a coffee](https://buymeacoffee.com/floatingsidewalk). The app
will never ask you to.

## See it

![Playing a video, with the seek bar, volume, speed, repeat and the export buttons](docs/screenshots/playback.png)
*The video, and one row of controls.*

| | |
|---|---|
| ![Exporting a WebM copy, with progress and a cancel button](docs/screenshots/exporting.png) | ![The saved copy, with a Show in folder link](docs/screenshots/saved.png) |
| *Exporting while it plays* | *Saved, and one click from the folder* |
| ![The keyboard shortcuts](docs/screenshots/shortcuts.png) | ![Nothing open yet: drop a video or click Open](docs/screenshots/start.png) |
| *Every key, on F1* | *Nothing open yet* |

## What it does

### Play

- **Plays almost anything**: MP4, MKV, WebM, MOV, AVI, WMV, FLV, MPEG, TS and M2TS, OGV,
  3GP and more. The decoders come with it.
- **Uses your graphics card** to decode where it can, and works without one: in a virtual
  machine, in Windows Sandbox or over Remote Desktop it draws with the CPU instead.
  Slower, but it plays.
- **Find the exact moment.** Drag along the seek bar, jump 1, 5 or 10 seconds, or step
  one frame at a time, forward and back.
- **Slower or faster**, from a quarter of the speed to double.
- **Repeat**, for the clip you want to see again. And again.
- **Louder than loud**: the ↑ key goes to 150% for that one quiet recording.
- **The whole folder** is a Page Down away.
- **Full screen** that hides the controls and the pointer when you stop moving.

### Save a copy as something else

One click, and a copy lands next to the original. An export never replaces a file: if the
name is taken, it gets a number, `(1)`, `(2)`...

| Button | You get | Good for |
|---|---|---|
| MP4 | H.264 video, AAC sound | Sending to anyone |
| WEBM | VP9 video, Opus sound | Web pages |
| GIF | 480 pixels wide, 12 frames a second, no sound | Chats and bug reports |
| MP3 | Just the sound, 192 kbps | Talks and music |
| Camera | The frame you're looking at, as PNG | Stills |

You can keep watching while it works, and cancel if you change your mind.

### Fit into Windows

These arrive when you [register](#install) the app:

- **A "Convert with NoBSVideo" menu** in Explorer, for video files.
- **More previews in PowerToys Peek.** Peek plays the common formats by itself. NoBSVideo
  steps in for the ones it doesn't, such as FLV, MPEG, TS and OGV, and Explorer's
  preview pane gets the same.

That's the whole list.

### What it doesn't do

No accounts. No ads. No upsells. No telemetry. No media library. No recommendations. No
updater running in the background. No tray icon. No startup entry. No settings page,
because there's nothing to set. It doesn't change your PC until you ask it to.

## Why I built it

I hate video players that want an account, show ads, push a "library", run a background
service, phone home, ask me to rate them, or open a settings wizard before showing me the
video. Windows is full of them, and so is every other platform.

I double-clicked a video. I told the computer everything it needs to know. The next
thing I see should be the video.

And if I want it as a GIF, that shouldn't be a premium feature, or a website with a
watermark. The tools to do it have been free for years. They only needed
a button.

So this is my player: the video, one row of controls and those buttons. It's built for
me. If it suits you as well, it's yours.

## Make it yours

Please take it apart. The code in this repository is mine and it's
[MIT licensed](LICENSE), so use it however you like: fork it, rename it, rebuild it
around the way you watch things, and keep the licence notice with it. Whatever you want to
change, a new key, a new export button, the [build](#build) is one command.

**The download is a different matter, so let me be plain.** It includes `libmpv-2.dll`,
the engine that plays the video, and that build of it is **GPL**. So the download as a
whole is distributed under the GPL, even though my own code is MIT. In practice:

- **Using it** costs nothing and asks nothing of you.
- **Taking my source code** for something else: MIT, go ahead.
- **Passing on a build with that DLL in it**: the GPL's terms apply, including making the
  source available to the people you give it to.

[THIRD-PARTY.md](THIRD-PARTY.md) says what's in there and where its source is.

## Thanks

To be honest about who does the work here: I made a window and some buttons.
[mpv](https://mpv.io) plays the video, on top of [FFmpeg](https://ffmpeg.org), which can
read nearly everything anyone has ever recorded. Those two projects are decades of
patient work by a lot of people, given away. Thank you.

Thank you to [shinchiro](https://github.com/shinchiro/mpv-winbuild-cmake), whose builds
of mpv for Windows this app ships, to the Khronos Group for the
[Vulkan loader](https://github.com/KhronosGroup/Vulkan-Loader), and to
[egui](https://github.com/emilk/egui) for the window.

And thank you to [PowerToys](https://github.com/microsoft/PowerToys). Pressing a key to
peek at a file, without opening anything, is such a good idea that I'd rather add to it
than compete with it. That's why this app plugs into Peek.

PowerToys is great, and it's also a large toolbox that has been growing for years, for
millions of different people. The rest of us used to take the whole box, because building
your own tool was out of reach. That's what changed. These days one person can have an
idea, sit down with the code and shape it until it fits. The people who built the big
toolboxes showed us what was worth making. I'm grateful, and I think the best way to say
so is to keep making things.

## The No BS family

Same idea, same mark: each one does its job and nothing else.

- **[NoBSPhotos](https://github.com/floatingsidewal/nobsphotos)**: view, edit and
  convert photos.
- **NoBSVideo**: you're here.
- **[NoBSSounds](https://github.com/floatingsidewal/nobssounds)**: play a sound,
  or convert it in one click.
- **[NoBSPdf](https://github.com/floatingsidewal/nobspdf)**: read a PDF, fill it in,
  sign it, save a copy.

---

# The details

## Install

1. Get `NoBSVideo-<version>-windows-x64.zip` (Intel and AMD PCs) or
   `NoBSVideo-<version>-windows-arm64.zip` (ARM PCs) from
   [Releases](https://github.com/floatingsidewal/nobsvideo/releases/latest).
   `SHA256SUMS.txt` is there too, if you like to check.
2. Unzip it anywhere and run `nbv.exe`. Keep the files together: the DLLs next to it are
   the video engine. The first time, SmartScreen asks, because the exe isn't code-signed
   yet: click **More info > Run anyway**.

It isn't on winget yet.

**To make it your video player**, open **••• > Register locally** in the app (or run
`nbv --register`), then click **Set default** in the Settings page that opens. Windows
doesn't let apps make themselves the default, which is fine by me. Registering, for your
user only:

- copies `nbv.exe` and `libmpv-2.dll` to `%LOCALAPPDATA%\Programs\NoBSVideo` (previous
  copies are kept as `.old`);
- adds NoBSVideo to **Open with** and to Windows' list of default apps;
- adds the **Convert with NoBSVideo** menu in Explorer. On Windows 11 it's under *Show
  more options*;
- adds the previews for Peek and the preview pane.

**Unregister** takes all of that out again, except the copied files. They stay in that
folder until you delete them.

## Keys

| Key | Does |
|---|---|
| Space, K, click | Play / pause |
| ← / → | Back / forward 5 s (Shift: 1 s) |
| J / L | Back / forward 10 s |
| , / . | Previous / next frame |
| Home | Back to the start |
| ↑ / ↓, mouse wheel | Volume, up to 150% |
| M | Mute |
| [ / ] | Slower / faster |
| Backspace | Normal speed |
| R | Repeat |
| Page Up / Page Down, P / N | Previous / next video in the folder |
| S | Save the current frame as PNG |
| F, F11, Enter, double-click | Full screen |
| Esc | Leave full screen |
| I | File info |
| Delete | Move to the Recycle Bin, without asking |
| Ctrl+O | Open |
| F1 | Show these keys |

## Command line

```
nbv video.mkv                                        play
nbv --convert mp4|webm|gif|mp3 <files or folders>    save copies next to the originals
nbv --register | --unregister
nbv --version
```

A folder means the videos directly in it. Like the buttons, `--convert` never replaces a
file.

## About the size

The app itself is about 12 MB. The download is about 52 MB (about 45 MB for ARM64) because
it brings libmpv, with FFmpeg built in. That's the part that plays every format without
sending you off to find codecs.

## Known gaps

- Windows only for now (x64 and ARM64). The code is meant to be cross-platform, but only
  Windows is built and tested.
- It exports the whole video. There's no trimming yet.
- No buttons to choose a subtitle or audio track. You get the ones the player picks.
- One export at a time.
- MP4 export fails if the video's width or height is an odd number of pixels, which some
  screen recordings have. WEBM and GIF work.
- It doesn't remember the volume, or where you stopped watching.
- On a PC with no graphics driver at all, such as a virtual machine, run it from the folder
  you unzipped. The copy that **Register locally** makes leaves out `vulkan-1.dll`, so
  there it can't start the video engine. Copying that file over by hand fixes it.
- The exe isn't code-signed yet.

## Build

Needs Rust (MSVC toolchain) and the VS 2022 C++ Build Tools.

```
pwsh ./build.ps1              # dist\NoBSVideo-<version>-windows-<arch>.zip for this PC
pwsh ./build.ps1 -Test        # also runs the tests, including real encodes
pwsh ./build.ps1 -Arch arm64  # Windows on ARM (from x64, needs the VS ARM64 build tools)
```

The build downloads a pinned libmpv and checks its SHA-256 (see
[fetch-mpv.ps1](fetch-mpv.ps1)). `vulkan-1.dll` is built from source in GitHub Actions, so
a build on your own PC goes without it unless you add it. Releases are built by GitHub
Actions; see [RELEASING.md](RELEASING.md).

## Licence

My code is [MIT](LICENSE). The bundled libmpv is GPL, so the download as a whole is
distributed under the GPL. The Vulkan loader is Apache-2.0. Details are in
[THIRD-PARTY.md](THIRD-PARTY.md).
