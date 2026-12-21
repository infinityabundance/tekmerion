#!/bin/sh
# run_native.sh -- execute a native Rust tool from the Tekmerion crate.
#
# The Python prototypes have native Rust replacements under `src/bin/`. This
# helper resolves a built binary (release preferred, then debug) and execs it,
# preserving arguments, stdout/stderr and exit status. When no binary has been
# built yet it falls back to `cargo run --offline --quiet`, so a fresh checkout
# still works without a Python runtime.
#
# usage: tools/run_native.sh <repo-root> <binary-name> [args...]
set -eu

if [ "$#" -lt 2 ]; then
  echo "run_native.sh: usage: tools/run_native.sh <repo-root> <binary-name> [args...]" >&2
  exit 2
fi

root=$1
name=$2
shift 2

for candidate in "$root/target/release/$name" "$root/target/debug/$name"; do
  if [ -x "$candidate" ]; then
    exec "$candidate" "$@"
  fi
done

if command -v cargo >/dev/null 2>&1; then
  exec cargo run --offline --quiet --manifest-path "$root/Cargo.toml" --bin "$name" -- "$@"
fi

echo "run_native.sh: missing native binary '$name' (build with: cargo build --offline --bin $name)" >&2
exit 127
