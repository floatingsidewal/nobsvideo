# Third-party software

NoBSVideo's own code is MIT-licensed (see [LICENSE](LICENSE)).

The Windows download also ships **libmpv-2.dll**, which does the actual video
work. It is the [mpv](https://mpv.io) player library with FFmpeg and other
codec libraries built in, compiled by
[shinchiro/mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake)
(its x86_64 build for x64, and the aarch64 build from the same release for
ARM64).
That build includes GPL components, so libmpv-2.dll is licensed under the GPL,
and the download as a whole is distributed under the GPL's terms.

- mpv source: https://github.com/mpv-player/mpv
- Build scripts and sources for every bundled library: https://github.com/shinchiro/mpv-winbuild-cmake
- The exact build used is named in [fetch-mpv.ps1](fetch-mpv.ps1).

It also ships **vulkan-1.dll**, the Khronos Vulkan loader, which libmpv-2.dll
needs. Windows normally gets it with the graphics driver; shipping it means
NoBSVideo also runs on a PC that has none. It is licensed under the
Apache License 2.0 (LICENSE-vulkan-loader.txt) and is built, unmodified and with the
C runtime linked statically, from the source tag named in
[fetch-vulkan.ps1](fetch-vulkan.ps1).

- Source: https://github.com/KhronosGroup/Vulkan-Loader
