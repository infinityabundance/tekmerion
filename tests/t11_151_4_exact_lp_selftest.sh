#!/usr/bin/env bash
# T11.151.4: differential and structural selftest for the exact
# fraction-free Phase-I simplex used by the forward-Montgomery linear
# certificate engine (tools/bridge_fwd_mont.ml).
#
# The block between BEGIN/END FWD_LP_STANDALONE is extracted verbatim from
# tools/bridge_fwd_mont.ml, prepended with tests/t11_151_4_exact_lp_shim.ml
# and followed by tests/t11_151_4_exact_lp_driver.ml.  The driver
# differentially compares fwd_cert_lp_feasible_int (new exact solver with
# deterministic fallback) against the verbatim rational reference
# fwd_cert_lp_feasible and the fast reference fwd_cert_lp_feasible_fast.
# Source checks assert the solver/fallback/memo/sorting/generic invariants.
#
# Runs in the pinned HOL Light OCaml toplevel with its Zarith-backed
# `Bignum' module (exact Num / Big_int).  No Python, no network.
# Skips cleanly when the pinned HOL Light build is absent (.bench is not CI).
#
# Usage: tests/t11_151_4_exact_lp_selftest.sh  (exit 0 iff every case passes)
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp3}"
HOL_OPAM="${TEKMERION_HOL_OPAM:-$BENCH/hol-light/_opam}"
OCAML="$HOL_OPAM/bin/ocaml"
ZARITH_DIR="$HOL_OPAM/lib/zarith"
STUB_DIR="$HOL_OPAM/lib/stublibs"
CAP="${TEKMERION_SELFTEST_CAP:-2G}"
cd "$ROOT" || exit 1

if [ ! -x "$OCAML" ] || [ ! -f "$HOL/bignum.cmo" ] || \
   [ ! -f "$ZARITH_DIR/zarith.cma" ]; then
  echo "SKIP: t11_151_4_exact_lp_selftest (no pinned HOL Light OCaml/Num; .bench is not in CI)"
  exit 0
fi

fwd=tools/bridge_fwd_mont.ml
cmul=tools/bridge_cmul.ml
src_checks=0
src_fail=0
check_has() {
  local file="$1" needle="$2"
  src_checks=$((src_checks + 1))
  if ! grep -Fq "$needle" "$file"; then
    echo "FAIL source($file): missing: $needle" >&2
    src_fail=$((src_fail + 1))
  fi
}
check_absent_re() {
  local file="$1" pattern="$2" label="$3"
  src_checks=$((src_checks + 1))
  if grep -Eiq "$pattern" "$file"; then
    echo "FAIL source($file): $label matched: $(grep -Ein "$pattern" "$file" | head -3)" >&2
    src_fail=$((src_fail + 1))
  fi
}

# Source-level invariants of the exact LP solver, its deterministic
# fallback, the canonical-column sorting and the bounded exact memo.
check_has "$fwd" 'let fwd_cert_lp_feasible matrix rhs ncols ='
check_has "$fwd" 'let fwd_cert_lp_feasible_fast matrix rhs ncols ='
check_has "$fwd" 'let fwd_cert_lp_feasible_free_core matrix rhs ncols ='
check_has "$fwd" 'let fwd_cert_lp_feasible_int matrix rhs ncols ='
check_has "$fwd" 'FWD_CERT_LP_FREE_UNSUPPORTED'
check_has "$fwd" 'FWD_CERT_LP_FREE_INEXACT'
check_has "$fwd" 'FWD_CERT_LP_FREE_PIVSIGN'
check_has "$fwd" 'FWD_CERT_LP_FREE_GROWTH'
check_has "$fwd" 'max_limbs = 8192'
check_has "$fwd" 'with Failure s when s <> "FWD_CERT: simplex matrix/rhs row mismatch" ->'
check_has "$fwd" 'fwd_stat_add "lp_free_fallback" 1;'
check_has "$fwd" 'fwd_cert_lp_feasible_fast matrix rhs ncols;;'
check_has "$fwd" 'FWD_CERT: simplex primal replay mismatch'
check_has "$fwd" 'FWD_CERT: simplex iteration budget exceeded'
check_has "$fwd" 'let fwd_cert_lp_memo_max = 4096;;'
check_has "$fwd" 'let fwd_cert_lp_memo :'
check_has "$fwd" 'fwd_stat_add "cert_lp_memo_hit" 1;'
check_has "$fwd" 'canon_cols'
check_has "$fwd" 'compare k1 k2'
check_has "$fwd" 'let fwd_split_limit = 4;;'

if [ "$src_fail" -ne 0 ]; then
  echo "FAIL: t11_151_4_exact_lp_selftest (source assertions)" >&2
  exit 1
fi

shared_fwd="$(mktemp)"
shared_cmul="$(mktemp)"
tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp" "$shared_fwd" "$shared_cmul"; }
trap cleanup EXIT

awk '/BEGIN WS_SAMPLER_STANDALONE/{on=1} on{print} /END WS_SAMPLER_STANDALONE/{on=0}' \
  "$fwd" > "$shared_fwd"
awk '/BEGIN WS_SAMPLER_STANDALONE/{on=1} on{print} /END WS_SAMPLER_STANDALONE/{on=0}' \
  "$cmul" > "$shared_cmul"
if ! cmp -s "$shared_fwd" "$shared_cmul"; then
  echo "FAIL: t11_151_4_exact_lp_selftest (shared WS_SAMPLER block differs)" >&2
  diff -u "$shared_fwd" "$shared_cmul" | head -40 >&2
  exit 1
fi
src_checks=$((src_checks + 1))

lp_block="$tmp/fwd_lp.ml"
awk '/BEGIN FWD_LP_STANDALONE/{on=1; next} /END FWD_LP_STANDALONE/{on=0} on' \
  "$fwd" > "$lp_block"
if ! grep -q 'let fwd_cert_lp_feasible_free_core matrix rhs ncols =' "$lp_block"; then
  echo "FAIL: free_core not found in the extracted LP block" >&2
  exit 1
fi
if ! grep -q 'let fwd_cert_lp_feasible_int matrix rhs ncols =' "$lp_block"; then
  echo "FAIL: int wrapper not found in the extracted LP block" >&2
  exit 1
fi
if ! grep -q 'fwd_cert_lp_feasible_fast matrix rhs ncols' "$lp_block"; then
  echo "FAIL: fallback call not found in the extracted LP block" >&2
  exit 1
fi
# The generic LP block must contain no routine/modulus/target literals.
check_absent_re "$lp_block" 'p_384|p384|p_521|p521|tomont|carry_s|bignum_|25519|p256k1|sm2' \
  'target/modulus literal in FWD_LP block'
if [ "$src_fail" -ne 0 ]; then
  echo "FAIL: t11_151_4_exact_lp_selftest (LP block source assertions)" >&2
  exit 1
fi

{
  cat tests/t11_151_4_exact_lp_shim.ml
  cat "$lp_block"
  cat tests/t11_151_4_exact_lp_driver.ml
} > "$tmp/selftest.ml"

if ! tools/cap.sh --timeout 300 "$CAP" -- \
    env CAML_LD_LIBRARY_PATH="$STUB_DIR" \
      "$OCAML" -I "$HOL" -I "$ZARITH_DIR" \
      "$ZARITH_DIR/zarith.cma" "$HOL/bignum.cmo" "$tmp/selftest.ml" \
      > "$tmp/out.txt" 2>&1; then
  echo "FAIL: t11_151_4_exact_lp_selftest (OCaml exited non-zero)" >&2
  tail -60 "$tmp/out.txt" >&2
  exit 1
fi

if ! grep -q 'T11_151_4_EXACT_LP_OK checks=[0-9]* failures=0' "$tmp/out.txt"; then
  echo "FAIL: t11_151_4_exact_lp_selftest (no successful T11_151_4_EXACT_LP_OK)" >&2
  tail -60 "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt"; then
  echo "FAIL: t11_151_4_exact_lp_selftest (failing cases)" >&2
  grep -E '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])Error:' "$tmp/out.txt"; then
  echo "FAIL: t11_151_4_exact_lp_selftest (OCaml reported an error)" >&2
  grep -E '(^|[[:space:]])Error:' "$tmp/out.txt" >&2
  exit 1
fi

summary=$(grep 'T11_151_4_EXACT_LP_OK checks=[0-9]* failures=0' "$tmp/out.txt" | tail -1)
# Source checks are counted in the shell; include them in the reported total
# by re-running the same assertions through the grep count above.
echo "OK: t11_151_4_exact_lp_selftest ($summary source_checks=$src_checks)"
