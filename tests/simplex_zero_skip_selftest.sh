#!/usr/bin/env bash
# T11.141.1: differential test for the mathematically equivalent zero-skipping
# optimisation in the three exact rational Phase-I simplex implementations:
#   cmr_cert_lp_feasible (tools/bridge_cmul.ml),
#   fwd_cert_lp_feasible (tools/bridge_fwd_mont.ml),
#   blc_cert_lp_feasible (tools/bridge.ml).
#
# The three production functions are extracted verbatim from their bridge
# files (the same extraction pattern as tests/bridge_*_selftest.sh), the small
# shim tests/simplex_zero_skip_shim.ml is prepended, and
# tests/simplex_zero_skip_selftest_driver.ml compares them against an embedded
# dense reference implementation of the original algorithm plus instrumented
# dense/zero-skip copies exposing trace, final tableau, reduced costs and
# work counters.  The run uses the pinned HOL Light OCaml toplevel and its
# Zarith-backed `Bignum.Num' exact rational module (the same Num arithmetic as
# the production bridges), under tools/cap.sh.  No Python, no network.
#
# Skips cleanly when the pinned HOL Light build is absent (.bench is not CI).
#
# Usage: tests/simplex_zero_skip_selftest.sh   (exit 0 iff every case passes)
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
  echo "SKIP: simplex_zero_skip_selftest (no pinned HOL Light OCaml/Num; .bench is not in CI)"
  exit 0
fi

tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

# Extract each production simplex function verbatim.  Each function starts at
# its `let <name> ... =' line and ends at the first `  end;;' line (the exact
# indentation of the function terminator in all three bridge files).
extract_lp() {
  local src="$1" name="$2" out="$3"
  awk -v name="$name" '
    index($0, "let " name " ") == 1 { on = 1 }
    on { print }
    on && $0 == "  end;;" { exit }
  ' "$src" > "$out"
}

cmr_block="$tmp/cmr_lp.ml"
fwd_block="$tmp/fwd_lp.ml"
blc_block="$tmp/blc_lp.ml"
extract_lp tools/bridge_cmul.ml cmr_cert_lp_feasible "$cmr_block"
extract_lp tools/bridge_fwd_mont.ml fwd_cert_lp_feasible "$fwd_block"
extract_lp tools/bridge.ml blc_cert_lp_feasible "$blc_block"

for spec in "$cmr_block:cmr_cert_lp_feasible:CMR_CERT" \
            "$fwd_block:fwd_cert_lp_feasible:FWD_CERT" \
            "$blc_block:blc_cert_lp_feasible:BLC_CERT"; do
  f="${spec%%:*}"
  rest="${spec#*:}"
  name="${rest%%:*}"
  prefix="${rest##*:}"
  if ! grep -q "let $name matrix rhs ncols =" "$f"; then
    echo "FAIL: $name not found in the extracted simplex block" >&2
    exit 1
  fi
  if ! grep -q "List.iter" "$f"; then
    echo "FAIL: $name extraction did not capture the zero-skip body" >&2
    exit 1
  fi
  for needle in \
      "max_iterations = 20000" \
      "if !iterations < 2000 then" \
      "$prefix: simplex matrix/rhs row mismatch" \
      "$prefix: simplex iteration budget exceeded" \
      "$prefix: simplex ratio-test failure" \
      "$prefix: negative solution entry" \
      "$prefix: simplex primal replay mismatch"; do
    if ! grep -Fq "$needle" "$f"; then
      echo "FAIL: $name missing preserved contract: $needle" >&2
      exit 1
    fi
  done
done

{
  cat tests/simplex_zero_skip_shim.ml
  cat "$cmr_block" "$fwd_block" "$blc_block"
  cat tests/simplex_zero_skip_support.ml
  cat tests/simplex_zero_skip_selftest_driver.ml
} > "$tmp/selftest.ml"

if ! tools/cap.sh --timeout 300 2G -- \
    env CAML_LD_LIBRARY_PATH="$STUB_DIR" \
      "$OCAML" -I "$HOL" -I "$ZARITH_DIR" \
      "$ZARITH_DIR/zarith.cma" "$HOL/bignum.cmo" "$tmp/selftest.ml" \
      > "$tmp/out.txt" 2>&1; then
  echo "FAIL: simplex_zero_skip_selftest (OCaml exited non-zero)" >&2
  tail -60 "$tmp/out.txt" >&2
  exit 1
fi

if ! grep -q 'SIMPLEX_ZERO_SKIP_OK checks=[0-9]* failures=0' "$tmp/out.txt"; then
  echo "FAIL: simplex_zero_skip_selftest (no successful SIMPLEX_ZERO_SKIP_OK)" >&2
  tail -60 "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt"; then
  echo "FAIL: simplex_zero_skip_selftest (failing cases)" >&2
  grep -E '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])Error:' "$tmp/out.txt"; then
  echo "FAIL: simplex_zero_skip_selftest (OCaml reported an error)" >&2
  grep -E '(^|[[:space:]])Error:' "$tmp/out.txt" >&2
  exit 1
fi

summary=$(grep 'SIMPLEX_ZERO_SKIP_OK checks=[0-9]* failures=0' "$tmp/out.txt" | tail -1)
echo "OK: simplex_zero_skip_selftest ($summary)"
