#!/usr/bin/env python3
"""Writes the licences of every library inside the Windows program to one file.
Each different text appears once, under the names of the libraries that use it."""
import json, os, subprocess, sys

TARGET = "x86_64-pc-windows-gnu"
meta = json.loads(subprocess.run(
    ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", TARGET],
    check=True, capture_output=True, text=True).stdout)
packages = {p["id"]: p for p in meta["packages"]}
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}

# Follow what is linked into the game: not what only builds or tests it.
todo = [p["id"] for p in meta["packages"] if p["name"] == "the-interpreter"]
seen = set()
while todo:
    i = todo.pop()
    if i in seen:
        continue
    seen.add(i)
    todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]

texts, bare = {}, []
for i in sorted(seen, key=lambda i: packages[i]["name"]):
    p = packages[i]
    if not p["source"]:
        continue
    folder = os.path.dirname(p["manifest_path"])
    name = f'{p["name"]} {p["version"]} ({p["license"]})'
    files = sorted(f for f in os.listdir(folder)
                   if f.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE"))
                   and os.path.isfile(os.path.join(folder, f)))
    # Where there is a choice, MIT is the short one and enough.
    if " OR " in p["license"] or "/" in p["license"]:
        files = [f for f in files if "MIT" in f.upper()] or files
    if not files:
        bare.append(name)
    for f in files:
        t = open(os.path.join(folder, f), encoding="utf-8", errors="replace").read().strip()
        texts.setdefault(t, []).append(name)

with open(sys.argv[1], "w", encoding="utf-8", newline="\n") as out:
    out.write("The Interpreter is built from these open source libraries.\n")
    for t, names in sorted(texts.items(), key=lambda x: x[1]):
        out.write("\n" + "=" * 78 + "\n" + "\n".join(names) + "\n" + "-" * 78 + "\n" + t + "\n")
    if bare:
        out.write("\n" + "=" * 78 + "\nUnder the licence named, without a text of their own:\n" + "\n".join(bare) + "\n")
print(f"{len(seen)} libraries, {len(texts)} texts, {len(bare)} without one", file=sys.stderr)
