# Shared by build-deps.sh and build-mpv.sh. Usage: <script> x64|arm64 [work dir]
# Expects <work>/src to hold the sources and compiler that fetch.py downloads.
set -euo pipefail
ARCH=${1:?x64 or arm64}
WORK=$(mkdir -p "${2:-work}" && cd "${2:-work}" && pwd)
ENGINE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
case $ARCH in
  x64) CPU=x86_64 VPX=x86_64-win64-gcc ;;
  arm64) CPU=aarch64 VPX=arm64-win64-gcc ;;
  *) echo "unknown architecture $ARCH" >&2; exit 2 ;;
esac
SRC=$WORK/src
HOST=$CPU-w64-mingw32
PREFIX=$WORK/deps-$ARCH
BUILD=$WORK/build-$ARCH
TOOLS=$WORK/tools
JOBS=$(nproc)
FAILED= KEEP_GOING=
mkdir -p "$PREFIX/lib/pkgconfig" "$PREFIX/include" "$BUILD" "$TOOLS"

export PATH="$TOOLS/bin:$SRC/llvm-mingw/bin:$PATH"
# Only our own libraries may be found, never something from the build machine.
export PKG_CONFIG_LIBDIR="$PREFIX/lib/pkgconfig" PKG_CONFIG_PATH=
export SOURCE_DATE_EPOCH=1735689600 LC_ALL=C TZ=UTC
# Keep the build machine's folder names out of the DLL.
COMMON="-O2 -ffile-prefix-map=$WORK=."

cat > "$BUILD/meson.ini" <<EOF
[binaries]
c = '$HOST-clang'
cpp = '$HOST-clang++'
ar = '$HOST-ar'
strip = '$HOST-strip'
windres = '$HOST-windres'
dlltool = '$HOST-dlltool'
nasm = 'nasm'
pkg-config = 'pkg-config'
[built-in options]
c_args = ['-O2', '-ffile-prefix-map=$WORK=.', '-I$PREFIX/include']
cpp_args = ['-O2', '-ffile-prefix-map=$WORK=.', '-I$PREFIX/include']
[host_machine]
system = 'windows'
cpu_family = '$CPU'
cpu = '$CPU'
endian = 'little'
EOF
cat > "$BUILD/toolchain.cmake" <<EOF
set(CMAKE_SYSTEM_NAME Windows)
set(CMAKE_SYSTEM_PROCESSOR $([ "$ARCH" = x64 ] && echo AMD64 || echo ARM64))
set(CMAKE_C_COMPILER $HOST-clang)
set(CMAKE_CXX_COMPILER $HOST-clang++)
set(CMAKE_RC_COMPILER $HOST-windres)
set(CMAKE_FIND_ROOT_PATH $PREFIX)
set(CMAKE_FIND_ROOT_PATH_MODE_PROGRAM NEVER)
set(CMAKE_FIND_ROOT_PATH_MODE_LIBRARY ONLY)
set(CMAKE_FIND_ROOT_PATH_MODE_INCLUDE ONLY)
set(CMAKE_FIND_ROOT_PATH_MODE_PACKAGE ONLY)
EOF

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
place

# Runs one build step in its own folder. Shows the end of its log if it fails.
step() {
  local name=$1; shift
  local log=$BUILD/$name.log t=$SECONDS
  echo "== $name"
  rm -rf "${BUILD:?}/$name"; mkdir -p "$BUILD/$name"
  # Not inside an "if": bash ignores set -e there and would carry on after errors.
  set +e
  (set -ex; cd "$BUILD/$name"; "$@") > "$log" 2>&1
  local rc=$?
  set -e
  if [ $rc -ne 0 ]; then
    tail -n 120 "$log"; echo "FAILED: $name"
    for f in "$BUILD/$name"/{ffbuild/config.log,config.log,meson-logs/meson-log.txt}; do
      if [ -f "$f" ]; then echo "--- $f"; tail -n 60 "$f"; fi
    done
    FAILED+=" $name"
    if [ -n "$KEEP_GOING" ]; then return 0; fi
    exit 1
  fi
  echo "   $((SECONDS - t)) s"
}
