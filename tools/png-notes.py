#!/usr/bin/env python3
"""Reads "name<TAB>blob" lines and fails if a picture carries anything but a picture:
notes, places, cameras and names live in extra parts of the file."""
import struct, subprocess, sys

PLAIN = {b"IHDR", b"PLTE", b"tRNS", b"IDAT", b"IEND", b"sRGB", b"gAMA", b"cHRM", b"pHYs", b"sBIT", b"bKGD"}
bad = 0
for line in sys.stdin:
    name, blob = line.rstrip("\n").split("\t")
    data = subprocess.run(["git", "cat-file", "blob", blob], check=True, capture_output=True).stdout
    at, end = 8, False
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        print(f"{name}: called a PNG but is not one", file=sys.stderr)
        bad = 1
        continue
    while at + 8 <= len(data) and not end:
        size, kind = struct.unpack(">I4s", data[at:at + 8])
        if kind not in PLAIN:
            print(f"{name}: carries a {kind.decode('ascii', 'replace')} part", file=sys.stderr)
            bad = 1
        at += size + 12
        end = kind == b"IEND"
    if at != len(data):
        print(f"{name}: something follows the picture", file=sys.stderr)
        bad = 1
sys.exit(bad)
