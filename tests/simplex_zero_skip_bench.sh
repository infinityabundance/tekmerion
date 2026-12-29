#!/usr/bin/env bash
# T11.141.1 OCaml benchmark for the zero-skipping exact simplex patch.
#
# Extracts the shipped cmr_cert_lp_feasible (tools/bridge_cmul.ml) verbatim,
# prepends tests/simplex_zero_skip_shim.ml and
# tests/simplex_zero_skip_support.ml (embedded dense reference + instrumented
# work counters), and runs tests/simplex_zero_skip_bench_driver.ml in the
# pinned HOL Light OCaml toplevel using its Bignum.Num exact rationals.
# Uses tools/cap.sh; no Python, no network.
#
# Skips cleanly when the pinned HOL Light build is absent (.bench is not CI).
#
# Usage: tests/simplex_zero_skip_bench.sh
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp3}"
HOL_OPAM="${TEKMERION_HOL_OPAM:-$BENCH/hol-light/_opam}"
OCAML="$HOL_OPAM/bin/ocaml"
ZARITH_DIR="$HOL_OPAM/lib/zarith"
STUB_DIR="$HOL_OPAM/lib/stublibs"
cd "$ROOT" || exit 1

if [ ! -x "$OCAML" ] || [ ! -f "$HOL/bignum.cmo" ] || \
   [ ! -f "$ZARITH_DIR/zarith.cma" ]; then
  echo "SKIP: simplex_zero_skip_bench (no pinned HOL Light OCaml/Num; .bench is not in CI)"
  exit 0
fi

tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

cmr_block="$tmp/cmr_lp.ml"
awk '
  index($0, "let cmr_cert_lp_feasible ") == 1 { on = 1 }
  on { print }
  on && $0 == "  end;;" { exit }
' tools/bridge_cmul.ml > "$cmr_block"

if ! grep -q "let cmr_cert_lp_feasible matrix rhs ncols =" "$cmr_block"; then
  echo "FAIL: cmr_cert_lp_feasible not found in the extracted simplex block" >&2
  exit 1
fi

{
  cat tests/simplex_zero_skip_shim.ml
  cat "$cmr_block"
  cat tests/simplex_zero_skip_support.ml
  cat tests/simplex_zero_skip_bench_driver.ml
} > "$tmp/bench.ml"

if ! tools/cap.sh --timeout 600 2G -- \
    env CAML_LD_LIBRARY_PATH="$STUB_DIR" \
      "$OCAML" -I "$HOL" -I "$ZARITH_DIR" \
      "$ZARITH_DIR/zarith.cma" "$HOL/bignum.cmo" "$tmp/bench.ml" \
      > "$tmp/out.txt" 2>&1; then
  echo "FAIL: simplex_zero_skip_bench (OCaml exited non-zero)" >&2
  tail -80 "$tmp/out.txt" >&2
  exit 1
fi

if ! grep -q 'SIMPLEX_ZERO_SKIP_BENCH_OK cases=[0-9]* checks=[0-9]* failures=0' "$tmp/out.txt"; then
  echo "FAIL: simplex_zero_skip_bench (no successful SIMPLEX_ZERO_SKIP_BENCH_OK)" >&2
  tail -80 "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt"; then
  echo "FAIL: simplex_zero_skip_bench (failing checks)" >&2
  grep -E '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt" >&2
  exit 1
fi

cat "$tmp/out.txt"
summary=$(grep 'SIMPLEX_ZERO_SKIP_BENCH_OK cases=[0-9]* checks=[0-9]* failures=0' "$tmp/out.txt" | tail -1)
echo "OK: simplex_zero_skip_bench ($summary)"
