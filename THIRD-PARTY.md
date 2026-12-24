# Third-party software

NoBSVideo's own code is MIT-licensed (see [LICENSE](LICENSE)).

The Windows download also ships **libmpv-2.dll**, which does the actual video
work. It is the [mpv](https://mpv.io) player library with FFmpeg and other
libraries built in. That DLL is licensed under the GNU General Public License,
version 3 or later (the full text is in LICENSE-GPL-3.0.txt, next to this file in
the download and in [packaging](packaging/LICENSE-GPL-3.0.txt) in the
repository), and the download as a whole is distributed under the same terms.
Version 3 comes from FFmpeg, which is built with
`--enable-gpl --enable-version3`.

## Source

NoBSVideo builds libmpv-2.dll itself, for x64 and ARM64, from one source archive:

- [**libmpv-20261224-source.tar.xz**](https://github.com/floatingsidewal/nobsvideo/releases/download/libmpv-20261224/libmpv-20261224-source.tar.xz):
  the complete source of mpv, FFmpeg and every other library in the DLL, with
  the scripts that build it. SHA-256
  `3d71dbcc33b9f74fcd473e263e6caf3ccea771e990771a14a705aa9a8eed6610`.
- [The DLLs built from it](https://github.com/floatingsidewal/nobsvideo/releases/tag/libmpv-20261224).
- [How it is built and checked](https://github.com/floatingsidewal/nobsvideo/blob/main/engine/README.md).

The source of `nbv.exe` is [this repository](https://github.com/floatingsidewal/nobsvideo).

## Licence texts

- NOTICES-libmpv.txt, in the download: the licence of every library in
  libmpv-2.dll.
- NOTICES-nbv.txt, in the download: the licence of every Rust library in nbv.exe.

## Libraries inside libmpv-2.dll

| Library | Version | Licence | What it is for | Exact source |
|---|---|---|---|---|
| dav1d | 1.5.5 | BSD-2-Clause | AV1 video | [6c7bee685677](https://code.videolan.org/videolan/dav1d/-/tree/6c7bee685677fd997a431302be4fea8ea4017606) |
| fast_float | libplacebo submodule | Apache-2.0 OR MIT OR BSL-1.0 | Part of libplacebo | [97b54ca9e75f](https://github.com/fastfloat/fast_float/tree/97b54ca9e75f5303507699d27c6b4f4efe4641a1) |
| ffmpeg | git-2c28a8c9aa | GPL-3.0-or-later | Reads, decodes and encodes | [2c28a8c9aae2](https://github.com/FFmpeg/FFmpeg/tree/2c28a8c9aae2e2fbcea959c7102922808a835b01) |
| freetype | 2.15.0 | FTL | Subtitles | [37515cf56ba3](https://gitlab.freedesktop.org/freetype/freetype/-/tree/37515cf56ba3349656049edbed89ffc6f6466f2d) |
| fribidi | v1.0.18 | LGPL-2.1-or-later | Subtitles | [15393e4937aa](https://github.com/fribidi/fribidi/tree/15393e4937aa95bcf865d92143735746aeb654fa) |
| glslang | shaderc v2026.5 dependency | BSD-3-Clause AND BSD-2-Clause AND MIT AND Apache-2.0 | Part of shaderc | [d1af4663be4a](https://github.com/KhronosGroup/glslang/tree/d1af4663be4afac702c852479b233a93272165b9) |
| harfbuzz | 15.2.0 | MIT-Modern-Variant | Subtitles | [ed51d202cfd0](https://github.com/harfbuzz/harfbuzz/tree/ed51d202cfd0c29372d3ee056eb0dc715688a410) |
| lame | 4.1 | LGPL-2.0-or-later | MP3 export | [archive](https://downloads.sourceforge.net/project/lame/lame/4.1/lame-4.1.tar.gz) |
| libass | 0.17.5 | ISC | Subtitles | [4a05d8127f52](https://github.com/libass/libass/tree/4a05d8127f525943ebf45fdc6497c9e665947f0d) |
| libiconv | 1.19.1 | LGPL-2.1-or-later | Subtitles that are not UTF-8 | [archive](https://ftp.gnu.org/pub/gnu/libiconv/libiconv-1.19.1.tar.gz) |
| libplacebo | v7.387.0 | LGPL-2.1-or-later | Draws the preview | [275f7dea2792](https://github.com/haasn/libplacebo/tree/275f7dea27924cdd34ab2e6c20e448b6bc4fab65) |
| libvpx | v1.17.0 | BSD-3-Clause | WEBM export | [6df3ec345578](https://chromium.googlesource.com/webm/libvpx/+/6df3ec34557879fff673706f4a1d9fbd0f3a6f0e) |
| lua | 5.2.4 | MIT | The controls in the preview | [archive](https://www.lua.org/ftp/lua-5.2.4.tar.gz) |
| mpv | v0.42.0-248-g97f1d50712 | GPL-2.0-or-later | The player | [97f1d50712d2](https://github.com/mpv-player/mpv/tree/97f1d50712d2f1256a6a99a5031a91ba9804e65b) |
| nv-codec-headers | n13.1.15.0 | MIT | Headers for NVIDIA decoding | [0a6fba9a2820](https://github.com/FFmpeg/nv-codec-headers/tree/0a6fba9a2820628b8103464f4c8753ee05838baa) |
| opus | 1.6.1 | BSD-3-Clause | WEBM export | [archive](https://downloads.xiph.org/releases/opus/opus-1.6.1.tar.gz) |
| shaderc | v2026.5 | Apache-2.0 | Draws the preview | [a990be083b48](https://github.com/google/shaderc/tree/a990be083b48bd2357fe0c2db553ca92ac125494) |
| spirv-cross | vulkan-sdk-1.4.370.0 | Apache-2.0 | Draws the preview | [9386697ee584](https://github.com/KhronosGroup/SPIRV-Cross/tree/9386697ee5848b5244ebd39009568822a9d915bb) |
| spirv-headers | shaderc v2026.5 dependency | MIT | Part of shaderc | [fb1379425b16](https://github.com/KhronosGroup/SPIRV-Headers/tree/fb1379425b16e58dcbdda7be0f8604a7f5cdce78) |
| spirv-tools | shaderc v2026.5 dependency | Apache-2.0 | Part of shaderc | [bae21b0eccf2](https://github.com/KhronosGroup/SPIRV-Tools/tree/bae21b0eccf2959ae63addd37723403a30eb1070) |
| uchardet | 0.0.8 | MPL-1.1 OR GPL-2.0-or-later OR LGPL-2.1-or-later | Subtitles that are not UTF-8 | [archive](https://www.freedesktop.org/software/uchardet/releases/uchardet-0.0.8.tar.xz) |
| vulkan-headers | libplacebo submodule | Apache-2.0 OR MIT | Headers libplacebo needs; Vulkan itself is off | [74d8a6cb930c](https://github.com/KhronosGroup/Vulkan-Headers/tree/74d8a6cb930c68ef617b202c3ff3c59d919e086b) |
| x264 | stable-b35605ac | GPL-2.0-or-later | MP4 export | [b35605ace3dd](https://code.videolan.org/videolan/x264/-/tree/b35605ace3ddf7c1a5d67a2eb553f034aef41d55) |
| zimg | release-3.0.6 | WTFPL | Colours and scaling when drawing without a GPU | [f819b14e8f39](https://github.com/sekrit-twc/zimg/tree/f819b14e8f39d1282400b0d9543e8ef73c1b2bbd) |
| zlib | 1.4 | Zlib | PNG, and compressed parts of video files | [99623ef70973](https://github.com/madler/zlib/tree/99623ef7097352da7993ba614161fd6a311e046e) |
| llvm-mingw run-time code | 20261215 | Apache-2.0 WITH LLVM-exception, and permissive mingw-w64 licences | Compiler; its run-time code is linked in | [archive](https://github.com/mstorsjo/llvm-mingw/releases/download/20261215/llvm-mingw-20261215-ucrt-ubuntu-22.04-x86_64.tar.xz) |

The headers in the table are used to compile the DLL; the programs they belong to
are not included.
