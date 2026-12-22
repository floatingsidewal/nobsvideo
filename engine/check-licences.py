#!/usr/bin/env python3
"""Fails if anything in the engine can't be combined under GPL version 3.

    python3 engine/check-licences.py <dir with the sources>

1. Every library's licence must be one that GPLv3 accepts.
2. Every source file of every library is searched for a notice that allows only
   version 2 of the GPL, or that forbids commercial use. zvbi, which is why
   this check exists, says "or later" as a package but not in every file.
"""
import json, os, pathlib, re, sys

HERE = pathlib.Path(__file__).resolve().parent
SPEC = json.loads((HERE / "engine.json").read_text(encoding="utf-8"))
OK = {"GPL-2.0-or-later", "GPL-3.0-or-later", "LGPL-2.0-or-later", "LGPL-2.1-or-later", "ISC", "MIT", "FTL", "Zlib",
      "MIT-Modern-Variant", "BSD-2-Clause", "BSD-3-Clause", "Apache-2.0", "WTFPL"}
# Read by a person. Texts of licences and build macros, or no version stated
# (then any version may be used, GPL section 14).
SEEN = json.loads((HERE / "licence-exceptions.json").read_text(encoding="utf-8"))

GPL = re.compile(r"GNU (?:Library |Lesser |Affero )?General Public Licen[sc]e", re.I)
GRANT = re.compile(r"free software|redistribute it|licen[sc]ed under|under the terms", re.I)
LATER = re.compile(r"any later|or later|or \(at your option\)|later version|version 2\+", re.I)
SPDX = re.compile(r"SPDX-License-Identifier:\s*([^\n]*)")
ONLY = re.compile(r"\bL?GPL-[\d.]+(?:-only)?(?![\d.]*(?:\+|-or-later))\b")
NONFREE = re.compile(r"non-?commercial (?:use|purposes?) only|not (?:be used )?for commercial|no commercial use", re.I)


def problem(path):
    raw = path.read_bytes()[:12000].decode("latin1")
    spdx = SPDX.search(raw)
    if spdx and ONLY.search(spdx[1]) and " OR " not in spdx[1]:
        return "SPDX " + spdx[1].strip()
    text = re.sub(r'[\s*#;/%!"\\|]+', " ", raw)
    if NONFREE.search(text):
        return "non-commercial: " + NONFREE.search(text)[0]
    m = GPL.search(text)
    if m and GRANT.search(text) and not LATER.search(text[max(0, m.start() - 300):m.end() + 500]):
        return text[max(0, m.start() - 60):m.end() + 100]


def main():
    root, bad, files, used = pathlib.Path(sys.argv[1]), 0, 0, set()
    for lib in SPEC["libraries"]:
        parts = [p.strip(" ()") for p in re.split(r" AND ", lib["licence"])]
        if not all(any(o.strip() in OK for o in p.split(" OR ")) for p in parts):
            print(f"{lib['name']}: licence {lib['licence']} is not known to be compatible"); bad += 1
        for f in lib["licence_files"]:
            if not (root / lib["name"] / f).is_file():
                print(f"{lib['name']}: no licence file {f}"); bad += 1
        for d, dirs, names in os.walk(root / lib["name"]):
            dirs[:] = [x for x in dirs if not os.path.islink(os.path.join(d, x))]
            for n in names:
                p = pathlib.Path(d, n)
                if p.is_symlink() or p.stat().st_size > 3_000_000:
                    continue
                files += 1
                why = problem(p)
                key = p.relative_to(root).as_posix()
                if why and key in SEEN:
                    used.add(key)
                elif why:
                    print(f"{key}: {why}"); bad += 1
    print(f"{len(SPEC['libraries'])} libraries, {files} files, {len(used)} exceptions read by hand, {bad} problems")
    sys.exit(1 if bad else 0)


main()
