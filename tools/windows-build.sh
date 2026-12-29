#!/usr/bin/env bash
# Builds the Windows program on Ubuntu 24.04 from the last commit, always in the
# same place and with the same tools, so that two machines make the same file.
# GitHub's Windows machine then runs that very file: see .github/workflows.
# Leaves "dist/The Interpreter" and, with an argument, a zip.
set -euo pipefail
cd "$(dirname "$0")/.."
repo=$PWD
rust=1.100.1
place=${INTERPRETER_BUILD:-/tmp/interpreter-build}
if [ "$(rustc --version | cut -d' ' -f2)" != "$rust" ]; then export RUSTUP_TOOLCHAIN=$rust; fi
rustup target add x86_64-pc-windows-gnu >/dev/null 2>&1 || true

mkdir -p "$place/cargo"
rm -rf "$place/src"
mkdir "$place/src"
git archive HEAD | tar -x -C "$place/src"
cd "$place/src"
# The files carry the time of the commit. A build kept from a later moment would pass for newer than them.
find . -type f -exec touch {} +
export CARGO_HOME=$place/cargo CARGO_TARGET_DIR=$place/target CARGO_INCREMENTAL=0
export RUSTFLAGS="-C link-arg=-Wl,--no-insert-timestamp"
cargo build --locked --release --target x86_64-pc-windows-gnu -p the-interpreter
exe=$place/target/x86_64-pc-windows-gnu/release/the-interpreter.exe
if x86_64-w64-mingw32-objdump -p "$exe" | grep -iE 'DLL Name: (lib|vcruntime)'; then
  echo "the program needs a file Windows does not have" >&2
  exit 1
fi
cd "$repo"
tools/pack.sh "$exe" "$@"
sha256sum "$exe" | cut -d' ' -f1 | sed 's/^/the program is sha256 /'
