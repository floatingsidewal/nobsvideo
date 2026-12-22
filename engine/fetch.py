#!/usr/bin/env python3
"""Downloads every source in engine.json and checks it against its pin.

    python3 engine/fetch.py <dir>            sources, each in <dir>/<name>
    python3 engine/fetch.py <dir> --toolchain  also the compiler

Git sources are checked out by commit, so git itself verifies the content.
Archives are checked by SHA-256. Nothing here is taken from a branch or "latest".
"""
import concurrent.futures as cf
import hashlib, json, os, pathlib, shutil, subprocess, sys, tarfile, time, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
SPEC = json.loads((HERE / "engine.json").read_text(encoding="utf-8"))


def retry(f, tries=4):
    for i in range(tries):
        try:
            return f()
        except Exception as e:
            if i == tries - 1:
                raise
            print(f"  retry after: {e}", flush=True)
            time.sleep(5 * (i + 1))


def fetch(item, root):
    dest = root / item["name"]
    stamp = root / f".{item['name']}.pin"
    pin = item.get("commit") or item["sha256"]
    if stamp.exists() and stamp.read_text() == pin:
        return f"{item['name']}: already here"
    shutil.rmtree(dest, ignore_errors=True)
    dest.mkdir(parents=True)
    if "commit" in item:
        git = lambda *a: subprocess.run(["git", "-C", str(dest), *a], check=True, capture_output=True, text=True).stdout
        git("init", "-q")
        git("config", "core.autocrlf", "false")
        retry(lambda: git("fetch", "-q", "--depth", "1", item["git"], item["commit"]))
        git("checkout", "-q", "FETCH_HEAD")
        got = git("rev-parse", "HEAD").strip()
        if got != item["commit"]:
            raise SystemExit(f"{item['name']}: got {got}, wanted {item['commit']}")
        shutil.rmtree(dest / ".git", onerror=lambda f, p, e: (os.chmod(p, 0o700), f(p)))
    else:
        file = root / f".{item['name']}.archive"
        req = urllib.request.Request(item["url"], headers={"User-Agent": "curl/8"})
        data = retry(lambda: urllib.request.urlopen(req, timeout=120).read())
        got = hashlib.sha256(data).hexdigest()
        if got != item["sha256"]:
            raise SystemExit(f"{item['name']}: SHA-256 is {got}, wanted {item['sha256']}")
        file.write_bytes(data)
        with tarfile.open(file) as t:
            t.extractall(root / f".{item['name']}.x", filter="data")
        inner = next((root / f".{item['name']}.x").iterdir())
        shutil.rmtree(dest)
        inner.rename(dest)
        shutil.rmtree(root / f".{item['name']}.x")
        file.unlink()
    stamp.write_text(pin)
    return f"{item['name']}: {pin}"


def main():
    root = pathlib.Path(sys.argv[1]).resolve()
    root.mkdir(parents=True, exist_ok=True)
    items = SPEC["libraries"] + SPEC["build_tools"]
    if "--toolchain" in sys.argv:
        items = items + [SPEC["toolchain"]]
    with cf.ThreadPoolExecutor(8) as ex:
        for line in ex.map(lambda i: fetch(i, root), items):
            print(line, flush=True)


main()
