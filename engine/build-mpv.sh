#!/usr/bin/env bash
# Builds FFmpeg, libplacebo and mpv on top of build-deps.sh, and leaves
# libmpv-2.dll in <work>/out-<arch>.
source "$(dirname "$0")/env.sh"
OUT=$WORK/out-$ARCH
STAGE=$PREFIX   # everything is found in one place

ffmpeg() {
  # --disable-autodetect: nothing gets in unless it is named here.
  "$SRC/ffmpeg/configure" --prefix="$STAGE" --arch="$CPU" --target-os=mingw32 --enable-cross-compile \
    --cross-prefix="$HOST-" --cc="$HOST-clang" --cxx="$HOST-clang++" --pkg-config=pkg-config --pkg-config-flags=--static \
    --enable-gpl --enable-version3 --enable-static --disable-shared \
    --disable-autodetect --disable-programs --disable-doc --disable-debug --disable-network \
    --disable-devices --enable-indev=lavfi \
    --enable-zlib --enable-iconv --enable-libx264 --enable-libvpx --enable-libopus --enable-libmp3lame --enable-libdav1d \
    --enable-d3d11va --enable-dxva2 --enable-ffnvcodec --enable-nvdec --enable-cuvid \
    --extra-cflags="$COMMON -I$PREFIX/include" --extra-ldflags="-L$PREFIX/lib -static" --extra-libs=-lc++
  make -j "$JOBS"; make install
}
libplacebo() {
  meson setup . "$SRC/libplacebo" --cross-file "$BUILD/meson.ini" --prefix "$STAGE" --libdir lib \
    --buildtype release --default-library static --auto-features disabled --wrap-mode nodownload \
    -Dd3d11=enabled -Dshaderc=enabled -Ddovi=enabled -Ddemos=false -Dtests=false
  ninja -j "$JOBS" install
}
mpv() {
  meson setup . "$SRC/mpv" --cross-file "$BUILD/meson.ini" --prefix "$STAGE" --libdir lib \
    --buildtype release --default-library shared --prefer-static --auto-features disabled --wrap-mode nodownload \
    -Dc_link_args="['-static', '-L$PREFIX/lib', '-lc++', '-liconv']" -Dcpp_link_args="['-static', '-L$PREFIX/lib', '-lc++', '-liconv']" \
    -Dgpl=true -Dlibmpv=true -Dcplayer=false -Dbuild-date=false \
    -Dlua=enabled -Diconv=enabled -Duchardet=enabled -Dzlib=enabled -Dzimg=enabled -Dlibavdevice=enabled -Dvector=enabled \
    -Dwin32-threads=enabled -Dwasapi=enabled \
    -Dgl=enabled -Dplain-gl=enabled -Dgl-win32=enabled -Dgl-dxinterop=enabled -Dgl-dxinterop-d3d9=enabled \
    -Dd3d11=enabled -Ddirect3d=enabled -Dshaderc=enabled -Dspirv-cross=enabled \
    -Dd3d-hwaccel=enabled -Dd3d9-hwaccel=enabled -Dcuda-hwaccel=enabled -Dcuda-interop=enabled
  ninja -j "$JOBS"
}

# Without git, both would call themselves "unknown". Say exactly what they are.
pinned() { python3 -c 'import json,sys; print(next(i["version"] for i in json.load(open(sys.argv[1]))["libraries"] if i["name"]==sys.argv[2]))' "$ENGINE/engine.json" "$1"; }
pinned ffmpeg > "$SRC/ffmpeg/FF_VERSION"
pinned mpv | sed 's/^v//' > "$SRC/mpv/MPV_VERSION"

step ffmpeg ffmpeg
sed -i -E 's/-lstdc\+\+/-lc++/g' "$PREFIX"/lib/pkgconfig/*.pc
step libplacebo libplacebo
step mpv mpv
rm -rf "$OUT"; mkdir -p "$OUT"
"$HOST-strip" -s -o "$OUT/libmpv-2.dll" "$BUILD/mpv/libmpv-2.dll"
"$HOST-objdump" -p "$OUT/libmpv-2.dll" | sed -n 's/^.*DLL Name: *//p' | sort -fu > "$OUT/imports.txt"
cat "$OUT/imports.txt"
# Everything is linked in: only Windows' own DLLs may be left.
if grep -iE 'vulkan|vcruntime|msvcp|libc\+\+|unwind|pthread|stdc|libgcc' "$OUT/imports.txt"; then
  echo "The DLL needs a file that Windows does not have"; exit 1
fi
ls -l "$OUT"
