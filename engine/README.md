# The video engine

This folder builds `libmpv-2.dll`, the part of NoBSVideo that plays and exports
video: [mpv](https://mpv.io) with FFmpeg and the few other libraries NoBSVideo
uses, for x64 and ARM64.

It is built by [the libmpv workflow](../.github/workflows/libmpv.yml) and nothing
else. The DLL as a whole is under the GNU General Public License, version 3 or
later.

## Why our own build

- **Licences.** The ready-made builds contain zvbi, a teletext library with files
  that allow only version 2 of the GPL. Those can't be combined with an FFmpeg
  built under version 3. [check-licences.py](check-licences.py) reads every source
  file here and fails the build if one like that gets in.
- **Source.** Whoever ships a GPL program has to offer the exact source. Here every
  input is pinned by commit or SHA-256 in [engine.json](engine.json), and the DLL
  is built *from* the source archive that goes with it.

We looked at pinning the scripts behind the ready-made builds
([mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake)) instead.
They compile a whole compiler first and then about 80 packages at their latest
version, most of which NoBSVideo never uses.

## What is in it

[LIBRARIES.md](LIBRARIES.md), written by `python3 engine/notices.py table`.

Left out: teletext, network streaming, DVD and Blu-ray menus, archives, Vulkan
drawing (Direct3D 11 and OpenGL are used), JavaScript, ICC colour profiles,
Media Control integration, and encoders NoBSVideo doesn't offer (HEVC and AV1
still play).

## What a run leaves behind

| Artifact | What it is |
|---|---|
| `libmpv-source` | Every source and script, ready to build |
| `libmpv-x64`, `libmpv-arm64` | The DLL, `libraries.json`, the library table, `NOTICES-libmpv.txt`, and the SHA-256 of the source archive it was built from |
| `verify-x64`, `verify-arm64` | Exports and pictures from the checks |

## How it is checked

[verify.py](verify.py) compares the DLL with the ready-made one that NoBSVideo 0.1.x
shipped: the same mpv
functions, no file needed that isn't part of Windows, every frame of about 40
clips identical, all exports, subtitles, start-up time, and drawing in a window on
a machine with no GPU. Then the app's own tests run against it.
Hardware decoding isn't covered, because GitHub's machines have no GPU: check it on
a real PC before a release.

## Building it by hand

On Ubuntu 24.04, from the source archive or a clone:

```sh
pip install --require-hashes --only-binary :all: -r engine/requirements.txt
sudo apt-get install autoconf automake libtool pkg-config
python3 engine/fetch.py work/src --toolchain
bash engine/build-deps.sh x64 work
bash engine/build-mpv.sh x64 work
```

## Moving to a newer version

Change the commit or hash in `engine.json`, run
`python3 engine/notices.py table > engine/LIBRARIES.md`, and push to a branch whose
name starts with `libmpv-`. Then publish the result as [RELEASING.md](../RELEASING.md)
says.
