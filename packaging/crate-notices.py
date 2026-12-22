#!/usr/bin/env python3
"""Writes the licence texts of the Rust libraries compiled into nbv.exe.

    python packaging/crate-notices.py <target triple> <output file>

Follows normal dependencies only: build scripts, tests and macros are not in the
program. A library that ships no licence file is listed under a licence it
offers whose text is included from another library.
"""
import json, pathlib, re, subprocess, sys

target, out = sys.argv[1], pathlib.Path(sys.argv[2])
meta = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target],
                                 check=True, capture_output=True, encoding="utf-8").stdout)
pkgs = {p["id"]: p for p in meta["packages"]}
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
todo, seen = [meta["resolve"]["root"]], set()
while todo:
    i = todo.pop()
    if i in seen:
        continue
    seen.add(i)
    for d in nodes[i]["deps"]:
        macro = any("proc-macro" in t["kind"] for t in pkgs[d["pkg"]]["targets"])
        if not macro and any(k["kind"] is None for k in d["dep_kinds"]):
            todo.append(d["pkg"])
seen.discard(meta["resolve"]["root"])

NAME = re.compile(r"(LICEN[CS]E|COPYING|NOTICE|UNLICENSE|COPYRIGHT|OFL|UFL)", re.I)
texts, used_by, bare, apache, boost = {}, {}, [], None, None
crates = sorted((pkgs[i] for i in seen), key=lambda p: (p["name"], p["version"]))
for p in crates:
    root = pathlib.Path(p["manifest_path"]).parent
    files = [f for f in sorted(root.iterdir()) + sorted((root / "fonts").glob("*")) if f.is_file() and NAME.match(f.name)
             and f.suffix.lower() in ("", ".txt", ".md") or f.is_file() and NAME.match(f.name) and "-" in f.name]
    if not files or p["name"] == "epaint_default_fonts":
        bare.append(p)
    for f in files:
        body = f.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip()
        key = re.sub(r"\s+", " ", body)
        texts.setdefault(key, body)
        used_by.setdefault(key, []).append(f"{p['name']} {p['version']}")
        if "Apache License" in key[:200] and "END OF TERMS AND CONDITIONS" in key:
            apache = key
        if key.startswith("Boost Software License"):
            boost = key
for p in bare:
    want = p["license"] or ""
    key = apache if "Apache-2.0" in want else boost if want == "BSL-1.0" else None
    if not key:
        sys.exit(f"{p['name']} {p['version']} ({want}) ships no licence text; add one")
    used_by[key].append(f"{p['name']} {p['version']}")

lines = ["nbv.exe is written in Rust and contains these libraries.", ""]
lines += [f"{p['name']} {p['version']}  ({p['license']})  {p['repository'] or ''}".rstrip() for p in crates] + [""]
for key, body in sorted(texts.items(), key=lambda kv: used_by[kv[0]][0]):
    lines += ["=" * 78, "For " + ", ".join(sorted(set(used_by[key]))) + ":", "=" * 78, "", body, ""]
out.write_text("\n".join(lines), encoding="utf-8", newline="\n")
print(f"{len(crates)} libraries, {len(texts)} different texts, {len(bare)} without a file of their own, {out.stat().st_size} bytes")
