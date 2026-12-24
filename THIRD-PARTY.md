# Third-party software

NoBSVideo's own code is MIT-licensed (see [LICENSE](LICENSE)).

The Windows download also ships **libmpv-2.dll**, which does the actual video
work. It is the [mpv](https://mpv.io) player library with FFmpeg and other
codec libraries built in, compiled by
[shinchiro/mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake)
(its x86_64 build for x64, and the aarch64 build from the same release for
ARM64).
That libmpv-2.dll is licensed under the
GNU General Public License, version 3 or later (the full text is in
LICENSE-GPL-3.0.txt, next to this file in the download and in
[packaging](packaging/LICENSE-GPL-3.0.txt) in the repository),
and the download as a whole is distributed under the same terms. The version
comes from how it is built:

- mpv is GPL version 2 or later by default
  ([Copyright](https://github.com/mpv-player/mpv/blob/97f1d50712d2f1256a6a99a5031a91ba9804e65b/Copyright)),
  and this build keeps that default.
- FFmpeg is built with `--enable-gpl --enable-version3`
  ([ffmpeg.cmake](https://github.com/shinchiro/mpv-winbuild-cmake/blob/75033c1e5b207aee88d0c44a5839331ba64dfb5d/packages/ffmpeg.cmake)),
  which its `configure` script calls "GPL version 3 or later".

The exact build is named in [fetch-mpv.ps1](fetch-mpv.ps1). Its source:

- mpv: https://github.com/mpv-player/mpv/tree/97f1d50712d2f1256a6a99a5031a91ba9804e65b
- FFmpeg: https://github.com/FFmpeg/FFmpeg/tree/2c28a8c9aae2e2fbcea959c7102922808a835b01
- The build scripts and patches:
  https://github.com/shinchiro/mpv-winbuild-cmake/tree/75033c1e5b207aee88d0c44a5839331ba64dfb5d
- Every other library in it: [the table below](#libraries-inside-libmpv-2dll)

It also ships **vulkan-1.dll**, the Khronos Vulkan loader, which libmpv-2.dll
needs. Windows normally gets it with the graphics driver; shipping it means
NoBSVideo also runs on a PC that has none. It is licensed under the
Apache License 2.0 (LICENSE-vulkan-loader.txt) and is built, unmodified and with the
C runtime linked statically, from the source tag named in
[fetch-vulkan.ps1](fetch-vulkan.ps1).

- Source: https://github.com/KhronosGroup/Vulkan-Loader

## Libraries inside libmpv-2.dll

This list comes from the build scripts linked above: everything they build for
mpv and FFmpeg. The licences are the ones each project states in its own source,
read on 2026-12-22.

**Versions.** Where it says "not recorded", the exact version is not known. The
build scripts take the newest source of most libraries on the day they run, and
neither they nor the published build log say which commit that was. This build
ran on 2026-12-04.

| Library | Licence | Version | Source |
|---|---|---|---|
| AMD AMF headers | MIT | not recorded | https://github.com/GPUOpen-LibrariesAndSDKs/AMF |
| ANGLE headers | BSD 3-Clause | not recorded | https://github.com/google/angle |
| AOM AV1 (libaom) | BSD 2-Clause | not recorded | https://aomedia.googlesource.com/aom |
| AviSynth+ headers | GPL 2 or later with a linking exception | commit 21fdc997f972 | https://github.com/AviSynth/AviSynthPlus |
| Brotli | MIT | not recorded | https://github.com/google/brotli |
| bzip2 | bzip2 (BSD-style) | not recorded | https://gitlab.com/bzip2/bzip2 |
| c-ares | MIT | not recorded | https://github.com/c-ares/c-ares |
| curl | curl (MIT-style) | not recorded | https://github.com/curl/curl |
| dav1d | BSD 2-Clause | not recorded | https://code.videolan.org/videolan/dav1d |
| davs2 (x64 only) | GPL 2 or later | not recorded | https://github.com/saindriches/davs2 |
| fast_float | Apache 2.0, MIT or Boost 1.0 | not recorded | https://github.com/fastfloat/fast_float |
| Fontconfig | MIT-style | not recorded | https://gitlab.freedesktop.org/fontconfig/fontconfig |
| FreeType | FreeType License or GPL 2 or later | not recorded | https://github.com/freetype/freetype |
| FriBidi | LGPL 2.1 or later | not recorded | https://github.com/fribidi/fribidi |
| glad | MIT; generated code also Apache 2.0 | not recorded | https://github.com/Dav1dde/glad |
| glslang | BSD 3-Clause and others | not recorded | https://github.com/KhronosGroup/glslang |
| GNU libiconv | LGPL 2.1 or later | 1.19.1 | https://ftp.gnu.org/pub/gnu/libiconv/libiconv-1.19.1.tar.gz |
| graphengine | WTFPL 2 | not recorded | https://github.com/sekrit-twc/graphengine |
| HarfBuzz | Old MIT | not recorded | https://github.com/harfbuzz/harfbuzz |
| Highway | Apache 2.0 or BSD 3-Clause | not recorded | https://github.com/google/highway |
| Intel VPL | MIT | not recorded | https://github.com/intel/libvpl |
| JPEG XL (libjxl) | BSD 3-Clause | not recorded | https://github.com/libjxl/libjxl |
| LAME | LGPL 2 or later | not recorded | https://gitlab.com/shinchiro/lame |
| libarchive | BSD 2-Clause and others | not recorded | https://github.com/libarchive/libarchive |
| libaribcaption | MIT | not recorded | https://github.com/xqq/libaribcaption |
| libass | ISC | not recorded | https://github.com/libass/libass |
| libbluray | LGPL 2.1 or later | not recorded | https://code.videolan.org/videolan/libbluray |
| libbs2b | MIT | not recorded | https://github.com/alexmarsev/libbs2b |
| libdvdcss | GPL 2 or later | not recorded | https://code.videolan.org/videolan/libdvdcss |
| libdvdnav | GPL 2 or later | not recorded | https://code.videolan.org/videolan/libdvdnav |
| libdvdread | GPL 2 or later | not recorded | https://code.videolan.org/videolan/libdvdread |
| libjpeg-turbo | IJG and BSD 3-Clause | not recorded | https://github.com/libjpeg-turbo/libjpeg-turbo |
| liblzma (XZ Utils) | 0BSD | not recorded | https://github.com/tukaani-project/xz |
| libmodplug | Public domain | not recorded | https://github.com/Konstanty/libmodplug |
| libmysofa | BSD 3-Clause | not recorded | https://github.com/hoene/libmysofa |
| libopenmpt | BSD 3-Clause | 0.8.10 | https://lib.openmpt.org/files/libopenmpt/src/libopenmpt-0.8.10+release.autotools.tar.gz |
| libplacebo | LGPL 2.1 or later | not recorded | https://github.com/haasn/libplacebo |
| libpng | PNG Reference Library License 2 | not recorded | https://github.com/glennrp/libpng |
| libpsl | MIT | not recorded | https://github.com/rockdaboot/libpsl |
| libsamplerate | BSD 2-Clause | not recorded | https://github.com/libsndfile/libsamplerate |
| libsixel | MIT | commit af12e5bc6f3f | https://github.com/saitoha/libsixel |
| libssh | LGPL 2.1 or later, parts BSD 2-Clause | not recorded | https://gitlab.com/libssh/libssh-mirror |
| libudfread | LGPL 2.1 or later | not recorded | https://code.videolan.org/videolan/libudfread |
| libunibreak | zlib | not recorded | https://github.com/adah1972/libunibreak |
| libva | MIT | not recorded | https://github.com/intel/libva |
| libvpx | BSD 3-Clause | not recorded | https://chromium.googlesource.com/webm/libvpx |
| libwebp | BSD 3-Clause | not recorded | https://chromium.googlesource.com/webm/libwebp |
| libxml2 | MIT | not recorded | https://github.com/GNOME/libxml2 |
| Little CMS | MIT | not recorded | https://github.com/mm2/Little-CMS |
| LuaJIT (OpenResty) | MIT | not recorded | https://github.com/openresty/luajit2 |
| LZO | GPL 2 or later | 2.10 | https://www.oberhumer.com/opensource/lzo/download/lzo-2.10.tar.gz |
| MuJS | ISC | not recorded | https://codeberg.org/ccxvii/mujs |
| nghttp2 | MIT | not recorded | https://github.com/nghttp2/nghttp2 |
| nghttp3 | MIT | not recorded | https://github.com/ngtcp2/nghttp3 |
| ngtcp2 | MIT | not recorded | https://github.com/ngtcp2/ngtcp2 |
| NVIDIA codec headers | MIT | not recorded | https://github.com/FFmpeg/nv-codec-headers |
| Ogg | BSD 3-Clause | not recorded | https://github.com/xiph/ogg |
| OpenAL Soft | LGPL 2 or later, parts BSD 3-Clause | not recorded | https://github.com/kcat/openal-soft |
| OpenSSL | Apache 2.0 | not recorded | https://github.com/openssl/openssl |
| Opus | BSD 3-Clause | not recorded | https://github.com/xiph/opus |
| Rubber Band | GPL 2 or later | not recorded | https://github.com/breakfastquay/rubberband |
| SDL 2 | zlib | not recorded | https://github.com/libsdl-org/SDL |
| Shaderc | Apache 2.0 | not recorded | https://github.com/google/shaderc |
| SoX Resampler (soxr) | LGPL 2.1 or later | not recorded | https://gitlab.com/shinchiro/soxr |
| Speex | BSD 3-Clause | not recorded | https://github.com/xiph/speex |
| SPIRV-Cross | Apache 2.0 | not recorded | https://github.com/KhronosGroup/SPIRV-Cross |
| SPIRV-Headers | MIT | not recorded | https://github.com/KhronosGroup/SPIRV-Headers |
| SPIRV-Tools | Apache 2.0 | not recorded | https://github.com/KhronosGroup/SPIRV-Tools |
| SRT | MPL 2.0 | not recorded | https://github.com/Haivision/srt |
| subrandr | MPL 2.0 | not recorded | https://github.com/afishhh/subrandr |
| SVT-AV1 | BSD 3-Clause Clear | not recorded | https://github.com/AOMediaCodec/SVT-AV1 |
| uavs3d (x64 only) | BSD 3-Clause | not recorded | https://github.com/uavs3/uavs3d |
| uchardet | MPL 1.1, GPL 2 or later or LGPL 2.1 or later | not recorded | https://gitlab.freedesktop.org/uchardet/uchardet |
| VapourSynth headers | LGPL 2.1 or later | commit e46204429041 | https://github.com/vapoursynth/vapoursynth |
| Vorbis | BSD 3-Clause | not recorded | https://github.com/xiph/vorbis |
| Vulkan headers | Apache 2.0 or MIT | not recorded | https://github.com/KhronosGroup/Vulkan-Headers |
| x264 | GPL 2 or later | not recorded | https://code.videolan.org/videolan/x264 |
| x265 | GPL 2 or later | not recorded | https://github.com/Multicorewareinc/x265 |
| xxHash | BSD 2-Clause | not recorded | https://github.com/Cyan4973/xxHash |
| zimg | WTFPL 2 | not recorded | https://github.com/sekrit-twc/zimg |
| zlib-ng | zlib | not recorded | https://github.com/zlib-ng/zlib-ng |
| Zstandard | BSD 3-Clause or GPL 2 | not recorded | https://github.com/meta/zstd |
| zvbi | LGPL 2 or later; some files GPL 2 or later or MIT, and `packet-830` and `pdc` GPL 2 only | not recorded | https://github.com/zapping-vbi/zvbi |

The headers in the table are used to compile the DLL; the programs they belong to
are not included. Opus is built with its published
[model data](https://media.xiph.org/opus/models/opus_data-8a07d57c4fce6fb30f23b3e0d264004e04f1d7b421f5392ef61543d021a439af.tar.gz).
subrandr is written in Rust and brings in the Rust libraries named in its own
source. The DLL also contains run-time code from the tools that build it:
[LLVM](https://github.com/llvm/llvm-project) (Apache 2.0 with LLVM exceptions),
[mingw-w64](https://github.com/mingw-w64/mingw-w64) (permissive licences) and
[Rust](https://github.com/rust-lang/rust) (Apache 2.0 or MIT).
