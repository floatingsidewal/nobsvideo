#!/usr/bin/env python3
"""Compares a new libmpv-2.dll with the one it replaces. Windows only.

    python engine/verify.py <old dll> <new dll> <empty work dir> [--window]

The old DLL makes the test clips, as it has encoders the new one leaves out.
Both then decode every clip, and each decoded frame must be identical.
--window also draws in a real window, as the Explorer preview does.
Prints a report, and exits with 1 if anything the app needs got worse.
"""
import concurrent.futures as cf, ctypes as C, hashlib, json, os, pathlib, statistics, struct, subprocess, sys, time, urllib.request

ME = str(pathlib.Path(__file__).resolve())
SRC = "av://lavfi:testsrc2=duration=1:size=640x360:rate=25"
TONE = "av://lavfi:sine=frequency=440:duration=1"
# file, video encoder, audio encoder, pixel format
CLIPS = [
    ("h264.mp4", "libx264", "aac", "yuv420p"), ("h264-10bit.mkv", "libx264", "flac", "yuv420p10le"),
    ("h264.mov", "libx264", "alac", "yuv420p"), ("h264.m2ts", "libx264", "ac3", "yuv420p"),
    ("h264.flv", "libx264", "aac", "yuv420p"), ("h264.3gp", "libx264", "aac", "yuv420p"),
    ("hevc.mkv", "libx265", "eac3", "yuv420p"), ("hevc-10bit.mp4", "libx265", "aac", "yuv420p10le"),
    ("av1.mp4", "libsvtav1", "libopus", "yuv420p"), ("av1-10bit.webm", "libsvtav1", "libopus", "yuv420p10le"),
    ("vp9.webm", "libvpx-vp9", "libopus", "yuv420p"), ("vp8.webm", "libvpx", "libvorbis", "yuv420p"),
    ("prores.mov", "prores_ks", "pcm_s16le", "yuv422p10le"),
    ("mpeg1.mpg", "mpeg1video", "mp2", "yuv420p"), ("mpeg2.ts", "mpeg2video", "mp2", "yuv420p"),
    ("mpeg2.vob", "mpeg2video", "ac3", "yuv420p"),
    ("mpeg4.avi", "mpeg4", "libmp3lame", "yuv420p"), ("wmv2.wmv", "wmv2", "wmav2", "yuv420p"),
    ("wmv1.asf", "wmv1", "wmav1", "yuv420p"), ("flv1.flv", "flv", "libmp3lame", "yuv420p"),
    ("rv20.rm", "rv20", "ac3", "yuv420p"), ("mjpeg.avi", "mjpeg", "pcm_s16le", "yuv420p"),
    ("ffv1.nut", "ffv1", "flac", "yuv444p"), ("dnxhd.mov", "dnxhd", "pcm_s16le", "yuv422p"),
    ("raw.y4m", "wrapped_avframe", None, "yuv420p"), ("h264.h264", "libx264", None, "yuv420p"),
    ("hevc.hevc", "libx265", None, "yuv420p"), ("vp9.ivf", "libvpx-vp9", None, "yuv420p"),
    ("mpeg2.m2v", "mpeg2video", None, "yuv420p"), ("dv.dv", "dvvideo", "pcm_s16le", "yuv411p"),
]
# Real files in formats that the old DLL can't write: FFmpeg's own test files.
SAMPLES_AT = "https://fate-suite.ffmpeg.org/"
SAMPLES = {
    "vp3/offset_test.ogv": "83ba8d258cc3a1715be473925faf757469f67d2e29a553cf6d5a521488393f3e",
    "vp3/coeff_level64.mkv": "759ddbf18c0078c032e578ea8baac59f4b286296f31f118fb42682d5f7843348",
    "real/spygames-2MB.rmvb": "e9904307a07c84be11b7e4f35693f9ae8f62867078160f89798599439433d3b7",
    "real/G2_with_SVT_320_240.rm": "74fec239cbaef85e7ea252ac747684c31e74dfd0fb5b44c9479642155904afe1",
    "mxf/C0023S01.mxf": "1640597fafca06615c2f2bc5393d6c4ab4a34f01d5c3d49732eddc32d1861f93",
    "vc1/SA00040.vc1": "898035e63cfe0ddb1cc2c8749d7dafdfcc1b12fe5dac7e5b65941e6c4e41c860",
    "wmv8/wmv_drm.wmv": "a2eaeef08e74029eeaf071e7e669330fbc5d2cab8bfcb18445df58e915480b45",
    "flash-vp6/clip1024.flv": "f61d4a1696000cbb6d1e6a8bd7e4682656da3ad017c49fd6d7c47a7f28d8aefe",
    "svq3/Vertical400kbit.sorenson3.mov": "2231f6e48999d9734aa74d9d70515a16a248013008e4921a66367e8a2467de78",
    "msmpeg4v1/mpg4.avi": "b410cdbb97c64f2ecf75ace0dc6a7fd941411283bc0972f7cc0cd745d4d3939a",
}
ENC_OPTS = {"dnxhd": "profile=dnxhr_sq", "mjpeg": "strict=-1"}
SIZE = {"dnxhd": "1280x720", "dvvideo": "720x480:rate=30000/1001", "rv20": "352x288", "libsvtav1": "640x360:rate=25"}
# The options in src/formats.rs.
EXPORTS = {
    "mp4": {"ovc": "libx264", "ovcopts": "preset=medium,crf=20", "oac": "aac", "oacopts": "b=160k", "ofopts": "movflags=+faststart", "vf": "format=yuv420p,lavfi=[crop=trunc(iw/2)*2:trunc(ih/2)*2:0:0]"},
    "webm": {"ovc": "libvpx-vp9", "ovcopts": "crf=32,b=0,deadline=good,cpu-used=4,row-mt=1", "oac": "libopus", "oacopts": "b=128k"},
    "gif": {"ovc": "gif", "aid": "no", "sid": "no", "vf": "lavfi=[fps=12,scale=480:-2:flags=lanczos,split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4]"},
    "mp3": {"vid": "no", "sid": "no", "oac": "libmp3lame", "oacopts": "b=192k"},
}
ASS = """[Script Info]
PlayResX: 640
PlayResY: 360
[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, Bold, Alignment
Style: Default,Arial,48,&H00FFFFFF,1,5
[Events]
Format: Layer, Start, End, Style, Text
Dialogue: 0,0:00:00.00,0:00:09.00,Default,Hello \u0645\u0631\u062d\u0628\u0627
"""


# ---- one libmpv, in its own process -------------------------------------------------
class Mpv:
    class Event(C.Structure):
        _fields_ = [("id", C.c_int), ("err", C.c_int), ("ud", C.c_uint64), ("data", C.c_void_p)]

    def __init__(self, dll, opts):
        l = self.l = C.CDLL(dll)
        l.mpv_create.restype = C.c_void_p
        l.mpv_wait_event.restype, l.mpv_wait_event.argtypes = C.POINTER(self.Event), [C.c_void_p, C.c_double]
        l.mpv_get_property_string.restype = C.c_void_p
        self.h = C.c_void_p(l.mpv_create())
        for k, v in {"config": "no", "terminal": "no", "ytdl": "no", "load-scripts": "no", **opts}.items():
            r = l.mpv_set_option_string(self.h, k.encode(), str(v).encode())
            if r < 0:
                raise SystemExit(f"option {k}={v}: error {r}")
        if l.mpv_initialize(self.h) < 0:
            raise SystemExit("mpv_initialize failed")

    def cmd(self, *a):
        return self.l.mpv_command(self.h, (C.c_char_p * (len(a) + 1))(*[x.encode() for x in a], None))

    def get(self, p):
        s = self.l.mpv_get_property_string(self.h, p.encode())
        return C.string_at(s).decode("utf-8", "replace") if s else None

    def wait(self, ids, timeout=100):
        end = time.time() + timeout
        while time.time() < end:
            e = self.l.mpv_wait_event(self.h, 0.1).contents
            if e.id == 7:  # end of file: reason, error
                reason, err = C.cast(e.data, C.POINTER(C.c_int * 2)).contents
                if err:
                    raise SystemExit(f"playback error {err}")
            if e.id in ids:
                return e.id
        raise SystemExit("timed out")

    def close(self):
        self.l.mpv_terminate_destroy(self.h)


def encode(dll, src, out, opts):
    m = Mpv(dll, {"o": out, **opts})
    m.cmd("loadfile", src)
    m.wait((7, 1))
    m.close()


def worker(job):
    kind, dll = job["kind"], job["dll"]
    if kind == "encode":
        encode(dll, job["src"], job["out"], job["opts"])
    elif kind == "lists":
        m = Mpv(dll, {"vo": "null"})
        r = {k: m.get(k) for k in ("mpv-version", "ffmpeg-version", "libass-version")}
        for k in ("decoder-list", "encoder-list"):
            r[k] = sorted({x["codec"] if k[0] == "d" else x["driver"] for x in json.loads(m.get(k))})
        r["demuxer-lavf-list"] = sorted(m.get("demuxer-lavf-list").split(","))
        r["protocol-list"] = sorted(m.get("protocol-list").split(","))
        print(json.dumps(r))
    elif kind == "info":
        m = Mpv(dll, {"vo": "null", "ao": "null", "pause": "yes", "sid": "1", **job.get("opts", {})})
        m.cmd("loadfile", job["src"])
        m.wait((21,))  # first frame shown
        print(json.dumps({k: m.get(k) for k in ("video-format", "audio-codec-name", "duration", "width", "height", "file-format", "sub-text")}))
    elif kind == "start":
        t = time.perf_counter()
        m = Mpv(dll, {"vo": "null", "ao": "null", "pause": "yes"})
        a = time.perf_counter()
        m.cmd("loadfile", job["src"])
        m.wait((21,))
        print(json.dumps([a - t, time.perf_counter() - a]))
        m.close()
    elif kind == "window":
        u = C.windll.user32
        u.CreateWindowExW.restype = C.c_void_p
        w = u.CreateWindowExW(0, "Static", "engine check", 0x10CF0000, 50, 50, 640, 400, None, None, None, None)
        m = Mpv(dll, {"wid": w, "hwdec": "auto-safe", "osc": "yes", "keep-open": "yes", "force-window": "yes", "ao": "null",
                      "load-scripts": "yes", **job.get("opts", {})})
        m.cmd("loadfile", job["src"])
        msg, end, ready = (C.c_byte * 64)(), time.time() + 30, None
        while time.time() < end:
            while u.PeekMessageW(msg, None, 0, 0, 1):
                u.TranslateMessage(msg); u.DispatchMessageW(msg)
            m.l.mpv_wait_event(m.h, 0.02)
            if m.get("vo-configured") == "yes" and float(m.get("time-pos") or 0) > 0.5:
                ready = True
                break
        shot = m.cmd("screenshot-to-file", job["out"], "window")
        print(json.dumps({"drew": bool(ready), "screenshot": shot, **{k: m.get(k) for k in ("current-vo", "current-gpu-context", "hwdec-current")}}))


def run(job, timeout=110):
    p = subprocess.run([sys.executable, ME, "--worker"], input=json.dumps(job), capture_output=True, text=True, encoding="utf-8", timeout=timeout)
    if p.returncode:
        raise RuntimeError((p.stderr.strip() or f"exit code {p.returncode:#x}").splitlines()[-1])
    return json.loads(p.stdout) if p.stdout.strip() else None


# ---- reading the DLL itself ---------------------------------------------------------
def pe(path):
    b = pathlib.Path(path).read_bytes()
    at = struct.unpack_from("<I", b, 0x3C)[0]
    machine, nsec = struct.unpack_from("<HH", b, at + 4)
    opt = at + 24
    secs = opt + struct.unpack_from("<H", b, at + 20)[0]
    table = [struct.unpack_from("<IIII", b, secs + 40 * i + 8) for i in range(nsec)]

    def off(rva):
        for vs, va, rs, ro in table:
            if va <= rva < va + max(vs, rs):
                return rva - va + ro

    def text(rva):
        o = off(rva)
        return b[o:b.index(b"\0", o)].decode()

    dirs = lambda i: struct.unpack_from("<I", b, opt + 112 + 8 * i)[0]
    e = off(dirs(0))
    n, names = struct.unpack_from("<I", b, e + 24)[0], off(struct.unpack_from("<I", b, e + 32)[0])
    exports = {text(struct.unpack_from("<I", b, names + 4 * i)[0]) for i in range(n)}
    imports = set()
    for d, size, name_at in ((1, 20, 12), (13, 32, 4)):  # normal and delayed
        if dirs(d):
            o = off(dirs(d))
            while (r := struct.unpack_from("<I", b, o + name_at)[0]):
                imports.add(text(r).lower()); o += size
    return {"machine": {0x8664: "x64", 0xAA64: "arm64"}[machine], "size": len(b), "exports": exports, "imports": imports}


def main():
    old, new, work = (str(pathlib.Path(a).resolve()) for a in sys.argv[1:4])
    os.makedirs(work, exist_ok=True)
    f = lambda n: os.path.join(work, n)
    bad = []

    def check(ok, text):
        print(("ok    " if ok else "FAIL  ") + text, flush=True)
        if not ok:
            bad.append(text)

    pool = cf.ThreadPoolExecutor(max(2, (os.cpu_count() or 4) // 2))

    def many(jobs):  # name -> job; gives name -> (result, error)
        futures = {k: pool.submit(run, j) for k, j in jobs.items()}
        out = {}
        for k, x in futures.items():
            try:
                out[k] = (x.result(), None)
            except Exception as e:
                out[k] = (None, str(e))
        return out

    a, b = pe(old), pe(new)
    print(f"size: {a['size']:,} -> {b['size']:,} bytes ({b['machine']})")
    check(a["machine"] == b["machine"], "same processor type")
    api = lambda x: {e for e in x["exports"] if e.startswith("mpv_")}
    check(api(a) == api(b), f"same {len(api(a))} mpv functions; missing {sorted(api(a) - api(b))}, extra {sorted(api(b) - api(a))}")
    print(f"other exported names: {len(a['exports'] - api(a))} -> {len(b['exports'] - api(b))}")
    system = pathlib.Path(os.environ["SystemRoot"], "System32")
    odd = [i for i in b["imports"] if "vulkan" in i or "vcruntime" in i or "msvcp" in i or not (i.startswith(("api-ms-", "ext-ms-")) or (system / i).exists())]
    check(not odd, f"needs only files that are part of Windows; others: {odd}")
    print(f"no longer needed: {sorted(a['imports'] - b['imports'])}\nnewly needed: {sorted(b['imports'] - a['imports'])}")

    lists = many({"old": {"kind": "lists", "dll": old}, "new": {"kind": "lists", "dll": new}})
    la, lb = lists["old"][0], lists["new"][0]
    check(bool(lb), f"new DLL starts ({lists['new'][1] or lb['mpv-version'] + ', FFmpeg ' + lb['ffmpeg-version']})")
    if not lb:
        sys.exit(1)
    for k in ("decoder-list", "encoder-list", "demuxer-lavf-list", "protocol-list"):
        print(f"{k}: {len(la[k])} -> {len(lb[k])}; gone: {' '.join(sorted(set(la[k]) - set(lb[k]))) or 'none'}")

    # Clips, made by the old DLL.
    jobs = {}
    for name, v, au, pix in CLIPS:
        if v not in la["encoder-list"]:
            print(f"{name}: the old DLL has no {v}")
            continue
        src = f"av://lavfi:testsrc2=duration=1:size={SIZE.get(v, '640x360:rate=25')}"
        o = {"ovc": v, "vf": f"format={pix}"}
        if v in ENC_OPTS:
            o["ovcopts"] = ENC_OPTS[v]
        if au:
            o.update({"audio-files": TONE, "oac": au, "audio-samplerate": 48000 if v != "flv" else 44100, "audio-channels": "stereo"})
        jobs[name] = {"kind": "encode", "dll": old, "src": src, "out": f(name), "opts": o}
    made = [n for n, (_, e) in many(jobs).items() if not e and os.path.exists(f(n)) and os.path.getsize(f(n))]
    print(f"clips made: {len(made)} of {len(CLIPS)}; not made: {sorted(set(jobs) - set(made))}")
    check(len(made) >= 26, "enough clips to compare")

    def sample(path):
        q = urllib.request.Request(SAMPLES_AT + path, headers={"User-Agent": "curl/8"})
        data = urllib.request.urlopen(q, timeout=60).read()
        if hashlib.sha256(data).hexdigest() != SAMPLES[path]:
            raise RuntimeError("wrong SHA-256")
        name = path.split("/")[-1]
        pathlib.Path(f(name)).write_bytes(data)
        return name

    for path, x in {p: pool.submit(sample, p) for p in SAMPLES}.items():
        try:
            made.append(x.result())
        except Exception as e:
            check(False, f"sample {path}: {e}")

    # Decode every frame with both.
    raw = {"of": "framemd5", "ovc": "rawvideo", "aid": "no", "sid": "no", "hwdec": "no"}
    snd = {"of": "framemd5", "oac": "pcm_s16le", "vid": "no", "sid": "no"}
    jobs = {}
    for n in made:
        for w, d in (("old", old), ("new", new)):
            jobs[n, w, "v"] = {"kind": "encode", "dll": d, "src": f(n), "out": f(f"{n}.{w}.v"), "opts": raw}
            jobs[n, w, "a"] = {"kind": "encode", "dll": d, "src": f(n), "out": f(f"{n}.{w}.a"), "opts": snd}
        jobs[n, "new", "i"] = {"kind": "info", "dll": new, "src": f(n)}
    done = many(jobs)
    lines = lambda p: [l for l in open(p) if not l.startswith("#")] if os.path.exists(p) else []
    for n in made:
        va, vb = lines(f(n + ".old.v")), lines(f(n + ".new.v"))
        info, err = done[n, "new", "i"]
        err = err or done[n, "new", "v"][1]
        check(bool(va) and va == vb and not err, f"{n}: {len(vb)} of {len(va)} frames, {'identical' if va == vb else 'DIFFERENT'}"
              + (f", {info['video-format']}/{info['audio-codec-name']}, {info['file-format']}" if info else "") + (f" [{err}]" if err else ""))
        if next((c[2] for c in CLIPS if c[0] == n), info and info["audio-codec-name"]):
            total = lambda l: sum(int(x.split(",")[3]) for x in l)
            sa, sb = total(lines(f(n + ".old.a"))), total(lines(f(n + ".new.a")))
            if not (sa and abs(sa - sb) < sa * 0.02):
                check(False, f"{n}: sound: {sa} samples -> {sb} [{done[n, 'new', 'a'][1]}]")

    # The exports, with the app's own options, then read back by the old DLL.
    clip, long = f("h264.mp4"), "av://lavfi:testsrc2=duration=4:size=1280x720:rate=30"
    jobs = {(e, w): {"kind": "encode", "dll": d, "src": long, "out": f(f"export-{w}.{e}"), "opts": {**o, **({} if e == "gif" else {"audio-files": TONE})}}
            for e, o in EXPORTS.items() for w, d in (("old", old), ("new", new))}
    done = many(jobs)
    for e in EXPORTS:
        x, y = (f(f"export-{w}.{e}") for w in ("old", "new"))
        sx, sy = (os.path.getsize(p) if os.path.exists(p) else 0 for p in (x, y))
        fa, fb = (f(f"export-{w}.{e}.md5") for w in ("old", "new"))
        if e != "mp3" and sy:
            many({w: {"kind": "encode", "dll": old, "src": p, "out": q, "opts": raw} for w, p, q in (("o", x, fa), ("n", y, fb))})
            same = f", {len(lines(fb))} of {len(lines(fa))} frames, {'identical picture' if lines(fa) == lines(fb) else 'picture not byte-identical'}"
            right = len(lines(fa)) == len(lines(fb)) > 0
        else:
            same, right = "", True
        check(sy > 0 and right and abs(sx - sy) < max(sx * 0.1, 2000), f"export {e}: {sx:,} -> {sy:,} bytes{same} {done[e, 'new'][1] or ''}")

    # Subtitles: drawn over the picture, and in an old encoding.
    pathlib.Path(f("s.ass")).write_text(ASS, encoding="utf-8")
    pathlib.Path(f("s.srt")).write_bytes("1\n00:00:00,000 --> 00:00:09,000\nПривет, как дела? Это обычные русские субтитры\n".encode("cp1251"))
    burn = {**raw, "sid": "1", "sub-files": f("s.ass")}
    many({"new": {"kind": "encode", "dll": new, "src": clip, "out": f("sub.new"), "opts": burn}, "old": {"kind": "encode", "dll": old, "src": clip, "out": f("sub.old"), "opts": burn}})
    s = lines(f("sub.new"))
    check(bool(s) and s != lines(f("h264.mp4.new.v")), f"styled subtitles are drawn ({'identical to' if s == lines(f('sub.old')) else 'slightly different from'} the old DLL)")
    r = many({"srt": {"kind": "info", "dll": new, "src": clip, "opts": {"sub-files": f("s.srt")}}})["srt"]
    check(bool(r[0]) and "Привет" in (r[0]["sub-text"] or ""), f"old Cyrillic subtitles are recognised {r[1] or ''}")

    # Time to start, each in a new process, one at a time, turn about.
    t = {old: [], new: []}
    for _ in range(7):
        for d in t:
            t[d].append(run({"kind": "start", "dll": d, "src": clip}))
    med = lambda d, i: statistics.median(x[i] for x in t[d]) * 1000
    print(f"start libmpv: {med(old, 0):.0f} -> {med(new, 0):.0f} ms; open a clip to first frame: {med(old, 1):.0f} -> {med(new, 1):.0f} ms")
    check(med(new, 0) + med(new, 1) < (med(old, 0) + med(old, 1)) * 1.5 + 50, "starting is not noticeably slower")

    if "--window" in sys.argv:
        for w, d in (("old", old), ("new", new)):
            r = many({w: {"kind": "window", "dll": d, "src": clip, "out": f(f"window-{w}.png")}})[w]
            text = f"{w}: draws in a preview window: {r[0] or r[1]}"
            check(bool(r[0]) and r[0]["drew"] and r[0]["screenshot"] == 0, text) if w == "new" else print(text)
    print(f"{len(bad)} failed" if bad else "all passed")
    sys.exit(1 if bad else 0)


if sys.argv[1] == "--worker":
    sys.stdout.reconfigure(encoding="utf-8")
    worker(json.loads(sys.stdin.read()))
    sys.stdout.flush()
    os._exit(0)
sys.stdout.reconfigure(encoding="utf-8")
main()
