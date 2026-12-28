#!/usr/bin/env bash
# Puts the finished Windows program and its licences in dist/The Interpreter.
# With a second argument, also zips it to that file.
set -euo pipefail
cd "$(dirname "$0")/.."
exe=$1
out="dist/The Interpreter"
rm -rf "$out"
mkdir -p "$out/licences"
cp "$exe" "$out/The Interpreter.exe"
cp ASSET_CREDITS.md "$out/licences/credits.txt"
cp assets/fonts/*-OFL.txt "$out/licences/"
tools/licences.py "$out/licences/libraries.txt"
if [ $# -gt 1 ]; then
  zip=$(realpath -m "$2")
  rm -f "$zip"
  (cd dist && python3 - "$zip" <<'PY'
import os, sys, zipfile
with zipfile.ZipFile(sys.argv[1], "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
    for d, _, files in sorted(os.walk("The Interpreter")):
        for f in sorted(files):
            z.write(os.path.join(d, f))
PY
  )
fi
find "$out" -type f | sort
