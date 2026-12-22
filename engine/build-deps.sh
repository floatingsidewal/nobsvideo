#!/usr/bin/env bash
# Builds the libraries that FFmpeg and mpv use, as static libraries, into
# <work>/deps-<arch>. Slow and rarely changed, so the workflow caches it.
source "$(dirname "$0")/env.sh"

# libplacebo and shaderc expect some of the other sources inside their own tree.
place() {
  python3 - "$ENGINE/engine.json" "$SRC" <<'EOF'
import json, os, shutil, sys
spec, src = json.load(open(sys.argv[1])), sys.argv[2]
for i in spec["libraries"] + spec["build_tools"]:
    if "submodule" in i:
        at = os.path.join(src, i["submodule"])
        if os.path.isdir(at) and not os.path.islink(at):
            os.rmdir(at)  # git leaves an empty folder; anything else is a mistake
        if not os.path.islink(at):
            os.symlink(os.path.join(src, i["name"]), at)
EOF
}

meson_lib() { # name, options
  local name=$1; shift
  meson setup . "$SRC/$name" --cross-file "$BUILD/meson.ini" --prefix "$PREFIX" --libdir lib \
    --buildtype release --default-library static --auto-features disabled --wrap-mode nodownload "$@"
  ninja -j "$JOBS" install
}
cmake_lib() { # name, options
  local name=$1; shift
  cmake "$SRC/$name" -G Ninja -DCMAKE_TOOLCHAIN_FILE="$BUILD/toolchain.cmake" -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_C_FLAGS="$COMMON" -DCMAKE_CXX_FLAGS="$COMMON" -DCMAKE_INSTALL_PREFIX="$PREFIX" \
    -DCMAKE_INSTALL_LIBDIR=lib -DBUILD_SHARED_LIBS=OFF -DCMAKE_POLICY_VERSION_MINIMUM=3.5 "$@"
  ninja -j "$JOBS" install
}
configure_lib() { # name, options (autoconf)
  local name=$1; shift
  "$SRC/$name/configure" --host="$HOST" --prefix="$PREFIX" --disable-shared --enable-static \
    CC="$HOST-clang" CXX="$HOST-clang++" CFLAGS="$COMMON" CXXFLAGS="$COMMON" "$@"
  make -j "$JOBS"
  make install
}
pc() { # name, version, libs, extra cflags
  cat > "$PREFIX/lib/pkgconfig/$1.pc" <<EOF
prefix=$PREFIX
Name: $1
Description: $1
Version: $2
Libs: -L$PREFIX/lib $3
Cflags: -I$PREFIX/include ${4:-}
EOF
}
version() { python3 -c 'import json,re,sys; print(re.search(r"[0-9]+(\.[0-9]+)+", next(i["version"] for i in json.load(open(sys.argv[1]))["libraries"] if i["name"]==sys.argv[2]))[0])' "$ENGINE/engine.json" "$1"; }

nasm_tool() { cp -r "$SRC/nasm/." .; ./configure --prefix="$TOOLS"; make -j "$JOBS" nasm; mkdir -p "$TOOLS/bin"; cp nasm "$TOOLS/bin/"; }
zlib() {
  cp -r "$SRC/zlib/." .
  make -f win32/Makefile.gcc PREFIX="$HOST-" CC="$HOST-clang" LOC="$COMMON" libz.a
  cp libz.a "$PREFIX/lib/"; cp zlib.h zconf.h "$PREFIX/include/"
  pc zlib "$(version zlib)" -lz
}
iconv() { configure_lib libiconv --disable-nls; }
lua() {
  local f
  for f in "$SRC"/lua/src/*.c; do
    case $f in */lua.c|*/luac.c) continue ;; esac
    "$HOST-clang" $COMMON -DLUA_COMPAT_ALL -c "$f"
  done
  "$HOST-ar" rcs "$PREFIX/lib/liblua.a" ./*.o
  cp "$SRC"/lua/src/{lua.h,luaconf.h,lualib.h,lauxlib.h} "$PREFIX/include/"
  pc lua "$(version lua)" -llua
}
uchardet() { cmake_lib uchardet -DBUILD_BINARY=OFF -DBUILD_STATIC=ON; }
freetype() { meson_lib freetype -Dzlib=system -Dharfbuzz=disabled; }
fribidi() { meson_lib fribidi -Ddocs=false -Dbin=false -Dtests=false; }
harfbuzz() {
  meson_lib harfbuzz -Dsubset=disabled -Draster=disabled -Dvector=disabled -Dgpu=disabled \
    -Dtests=disabled -Ddocs=disabled -Dutilities=disabled
}
libass() { meson_lib libass -Ddirectwrite=enabled -Dasm=enabled; }
x264() {
  local as=nasm; [ "$ARCH" = arm64 ] && as=$HOST-clang
  AS=$as "$SRC/x264/configure" --host="$HOST" --cross-prefix="$HOST-" --prefix="$PREFIX" --enable-static \
    --disable-cli --disable-swscale --disable-lavf --disable-ffms --disable-gpac --disable-lsmash \
    --disable-opencl --extra-cflags="$COMMON"
  make -j "$JOBS"; make install
}
libvpx() {
  local as=(); [ "$ARCH" = x64 ] && as=(--as=nasm)
  CROSS="$HOST-" CC="$HOST-clang" CXX="$HOST-clang++" "$SRC/libvpx/configure" --target="$VPX" --prefix="$PREFIX" \
    --disable-examples --disable-docs --disable-tools --disable-unit-tests --disable-decode-perf-tests \
    --disable-encode-perf-tests --enable-vp9-highbitdepth --enable-runtime-cpu-detect "${as[@]}" \
    --extra-cflags="$COMMON" --extra-cxxflags="$COMMON"
  make -j "$JOBS"; make install
}
opus() {
  # Opus asks git for its version; an archive has to state it in a file.
  echo "PACKAGE_VERSION=\"$(version opus)\"" > "$SRC/opus/package_version"
  # It can't ask an ARM PC what it supports with this compiler, so there it uses
  # what they all have (NEON).
  meson_lib opus -Drtcd=$([ "$ARCH" = x64 ] && echo enabled || echo disabled) -Dintrinsics=enabled -Dextra-programs=disabled -Dtests=disabled -Ddocs=disabled
}
lame() { configure_lib lame --disable-decoder --disable-frontend --disable-gtktest; }
dav1d() { meson_lib dav1d -Denable_tools=false -Denable_tests=false; }
nvheaders() { cp -r "$SRC/nv-codec-headers/." .; make install PREFIX="$PREFIX"; }
zimg() { # "-include exception": it uses std::exception_ptr without including its header
  cp -r "$SRC/zimg/." .
  mkdir case; echo '#include <windows.h>' > case/Windows.h  # Linux is particular about capitals
  ./autogen.sh
  ./configure --host="$HOST" --prefix="$PREFIX" --disable-shared --enable-static --enable-simd \
    CC="$HOST-clang" CXX="$HOST-clang++" CFLAGS="$COMMON" CXXFLAGS="$COMMON -include exception -I$PWD/case"
  make -j "$JOBS"; make install
}
spirv_cross() {
  cmake_lib spirv-cross -DSPIRV_CROSS_SHARED=OFF -DSPIRV_CROSS_STATIC=ON -DSPIRV_CROSS_CLI=OFF -DSPIRV_CROSS_ENABLE_TESTS=OFF
  # mpv and libplacebo look for the shared library's name; give them the static one.
  pc spirv-cross-c-shared "$(sed -n 's/^Version: *//p' "$PREFIX/lib/pkgconfig/spirv-cross-c.pc")" \
    "-lspirv-cross-c -lspirv-cross-cpp -lspirv-cross-reflect -lspirv-cross-msl -lspirv-cross-hlsl -lspirv-cross-glsl -lspirv-cross-core -lc++" \
    "-I$PREFIX/include/spirv_cross"
}
shaderc() {
  cmake "$SRC/shaderc" -G Ninja -DCMAKE_TOOLCHAIN_FILE="$BUILD/toolchain.cmake" -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_C_FLAGS="$COMMON" -DCMAKE_CXX_FLAGS="$COMMON" -DSHADERC_SKIP_TESTS=ON -DSHADERC_SKIP_EXAMPLES=ON \
    -DSHADERC_SKIP_EXECUTABLES=ON -DSHADERC_SKIP_INSTALL=ON -DSHADERC_SKIP_COPYRIGHT_CHECK=ON \
    -DSHADERC_ENABLE_WERROR_COMPILE=OFF -DSPIRV_SKIP_EXECUTABLES=ON -DSPIRV_SKIP_TESTS=ON -DSPIRV_WERROR=OFF \
    -DENABLE_GLSLANG_BINARIES=OFF -DENABLE_SPIRV_TOOLS_INSTALL=ON
  ninja -j "$JOBS" shaderc_combined
  cp libshaderc/libshaderc_combined.a "$PREFIX/lib/"
  cp -r "$SRC/shaderc/libshaderc/include/shaderc" "$PREFIX/include/"
  pc shaderc "$(version shaderc)" "-lshaderc_combined -lc++"
}

rm -rf "$PREFIX"; mkdir -p "$PREFIX/lib/pkgconfig" "$PREFIX/include"
place
step nasm nasm_tool
KEEP_GOING=1
for s in zlib iconv lua uchardet freetype fribidi harfbuzz libass x264 libvpx opus lame dav1d nvheaders zimg spirv_cross shaderc; do
  # Try them all, so that one run shows everything that is wrong.
  step "$s" "$s"
done
if [ -n "$FAILED" ]; then echo "Failed:$FAILED"; exit 1; fi
# This compiler's C++ library is libc++, linked in statically.
sed -i -E 's/-lstdc\+\+/-lc++/g; s/ -lgcc(_s|_eh)?\b//g' "$PREFIX"/lib/pkgconfig/*.pc
ls -l "$PREFIX/lib"
