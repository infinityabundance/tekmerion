#!/usr/bin/env bash
# repro_build.sh -- a byte-reproducible build of the emitters (T11.94.12).
#
# Same source produced different emitter binaries (`a81d2bd1…` vs `143b2799…`)
# because an ordinary incremental Cargo build is not byte-reproducible across
# rebuilds (see `research/receipts/xcii545-seed5334.md`).  This script removes
# the two sources of that drift and proves it:
#
#   * `CARGO_INCREMENTAL=0`      -- no incremental cache, so no reused codegen;
#   * `codegen-units = 1`        -- one codegen unit, via Cargo.toml profiles;
#   * `--remap-path-prefix=<repo>=/tekmerion`
#                                -- the absolute checkout path does not leak into
#                                   debug info / panic locations;
#   * `--locked`                 -- the exact `Cargo.lock` resolution.
#
# It builds the emitters twice into two separate `CARGO_TARGET_DIR`s and asserts
# the two binaries are byte-identical.  Both digests are printed.  If they are
# not identical the script prints the lengths and the first differing bytes and
# exits non-zero -- it never claims reproducibility it did not observe.
#
# Usage:
#   tools/repro_build.sh                # release emitters (default)
#   REPRO_PROFILE=debug tools/repro_build.sh
#
# Environment overrides (all optional):
#   REPRO_PROFILE   cargo profile        (default: release)
#   REPRO_WORKDIR   scratch root         (default: <repo>/.bench/repro-build)
#   REPRO_CAP       per-build memory cap (default: 8G)
#   REPRO_TIMEOUT   per-build wall clock (default: 1800 seconds)
#
# Each build runs through `tools/cap.sh` (AGENTS.md §7a), one at a time.  The
# scratch dir lives under `.bench/`, which is git-ignored.

set -u

here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/.." && pwd)"

profile="${REPRO_PROFILE:-release}"
work="${REPRO_WORKDIR:-$repo/.bench/repro-build}"
cap="${REPRO_CAP:-8G}"
timeout_secs="${REPRO_TIMEOUT:-1800}"
cap_sh="$repo/tools/cap.sh"

if [ ! -x "$cap_sh" ]; then
  echo "repro_build: missing executable $cap_sh" >&2
  exit 2
fi

bins=(emit emit_x86)
dirs=("$work/a" "$work/b")

echo "repro_build: repo=$repo"
echo "repro_build: profile=$profile"
echo "repro_build: CARGO_INCREMENTAL=0"
echo "repro_build: RUSTFLAGS=--remap-path-prefix=$repo=/tekmerion"
echo "repro_build: cap=$cap timeout=$timeout_secs per build"
echo "repro_build: target dirs: ${dirs[0]} ${dirs[1]}"

rm -rf "${dirs[0]}" "${dirs[1]}"
mkdir -p "${dirs[0]}" "${dirs[1]}" || { echo "repro_build: cannot create scratch dirs" >&2; exit 3; }

build_once() {
  local index="$1" target_dir="$2"
  echo "=== build $index -> $target_dir ==="
  CARGO_INCREMENTAL=0 \
  RUSTFLAGS="--remap-path-prefix=$repo=/tekmerion" \
  CARGO_TARGET_DIR="$target_dir" \
    "$cap_sh" --timeout "$timeout_secs" "$cap" -- \
      cargo build --locked --offline --profile "$profile" \
        --bin emit --bin emit_x86
}

build_once 0 "${dirs[0]}"
rc0=$?
if [ "$rc0" -ne 0 ]; then
  echo "repro_build: first build failed rc=$rc0" >&2
  exit "$rc0"
fi

build_once 1 "${dirs[1]}"
rc1=$?
if [ "$rc1" -ne 0 ]; then
  echo "repro_build: second build failed rc=$rc1" >&2
  exit "$rc1"
fi

fail=0
for bin in "${bins[@]}"; do
  a="${dirs[0]}/$profile/$bin"
  b="${dirs[1]}/$profile/$bin"
  if [ ! -f "$a" ] || [ ! -f "$b" ]; then
    echo "repro_build: missing built binary: $a or $b" >&2
    fail=1
    continue
  fi
  asha="$(sha256sum "$a" | awk '{print $1}')"
  bsha="$(sha256sum "$b" | awk '{print $1}')"
  asize="$(stat -c '%s' "$a")"
  bsize="$(stat -c '%s' "$b")"
  echo "--- $bin ---"
  echo "  build_a sha256=$asha bytes=$asize path=$a"
  echo "  build_b sha256=$bsha bytes=$bsize path=$b"
  if [ "$asha" = "$bsha" ]; then
    # A digest collision is not the claim; bytes are.  Confirm with cmp.
    if cmp -s "$a" "$b"; then
      echo "  REPRODUCIBLE sha256=$asha bytes=$asize"
    else
      echo "  NOT_REPRODUCIBLE: equal sha256 but cmp disagrees (impossible)" >&2
      fail=1
    fi
  else
    echo "  NOT_REPRODUCIBLE" >&2
    if [ "$asize" != "$bsize" ]; then
      echo "  length differs: build_a=$asize build_b=$bsize" >&2
    fi
    # `cmp` (without -l) reports the first differing byte and stops.
    echo "  first difference: $(cmp "$a" "$b" 2>&1)" >&2
    echo "  sample differing bytes (offset, once, twice):" >&2
    cmp -l "$a" "$b" 2>/dev/null | head -n 10 >&2 || true
    fail=1
  fi
done

if [ "$fail" -eq 0 ]; then
  echo "repro_build: RESULT REPRODUCIBLE (all emitters byte-identical)"
  exit 0
fi
echo "repro_build: RESULT NOT_REPRODUCIBLE" >&2
exit 1
