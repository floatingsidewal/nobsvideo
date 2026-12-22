#!/usr/bin/env python3
"""Writes the lists that go with libmpv-2.dll, all from engine.json.

    python3 engine/notices.py table                  the table for THIRD-PARTY.md, to stdout
    python3 engine/notices.py all <sources> <out>    libraries.json, LIBRARIES.md and
                                                     NOTICES-libmpv.txt (every licence text)
"""
import json, pathlib, sys

HERE = pathlib.Path(__file__).resolve().parent
SPEC = json.loads((HERE / "engine.json").read_text(encoding="utf-8"))


def link(i):
    if "url" in i:
        return i["url"]
    base = i["git"].removesuffix(".git")
    if "googlesource" in base:
        return f"{base}/+/{i['commit']}"
    return f"{base}/-/tree/{i['commit']}" if "github.com" not in base else f"{base}/tree/{i['commit']}"


def table():
    rows = ["| Library | Version | Licence | What it is for | Exact source |", "|---|---|---|---|---|"]
    for i in sorted(SPEC["libraries"], key=lambda i: i["name"].lower()):
        pin = i["commit"][:12] if "commit" in i else "archive"
        rows.append(f"| {i['name']} | {i['version']} | {i['licence']} | {i['use']} | [{pin}]({link(i)}) |")
    t = SPEC["toolchain"]
    rows.append(f"| {t['name']} run-time code | {t['version']} | {t['licence']} | {t['use']} | [archive]({t['url']}) |")
    return "\n".join(rows) + "\n"


def write_all(src, out):
    out.mkdir(parents=True, exist_ok=True)
    keep = ("name", "version", "licence", "use", "git", "commit", "url", "sha256")
    items = SPEC["libraries"] + [SPEC["toolchain"]]
    data = {"licence_of_the_whole_dll": "GPL-3.0-or-later",
            "libraries": [{**{k: i[k] for k in keep if k in i}, "source": link(i)} for i in items]}
    (out / "libraries.json").write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8", newline="\n")
    (out / "LIBRARIES.md").write_text(table(), encoding="utf-8", newline="\n")
    text = ["libmpv-2.dll is mpv with the libraries below built in. As a whole it is under the GNU",
            "General Public License, version 3 or later. Each library's own notice follows.", ""]
    for i in items:
        text += ["=" * 78, f"{i['name']} {i['version']}", f"Licence: {i['licence']}", f"Source:  {link(i)}", "=" * 78, ""]
        for f in i["licence_files"]:
            body = (src / i["name"] / f).read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n")
            if f.endswith(".h"):  # the notice is the comment at one end of a header
                body = body[body.rindex("/***"):] if i["name"] == "lua" else body[:body.index("*/") + 2]
            text += [f"--- {f}", "", body.strip("\n\f"), ""]
    (out / "NOTICES-libmpv.txt").write_text("\n".join(text), encoding="utf-8", newline="\n")
    print(f"{len(items)} entries, {sum(map(len, text))} characters of notices")


if sys.argv[1] == "table":
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    sys.stdout.write(table())
else:
    write_all(pathlib.Path(sys.argv[2]), pathlib.Path(sys.argv[3]))
