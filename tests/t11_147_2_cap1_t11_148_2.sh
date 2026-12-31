#!/usr/bin/env bash
# T11.148.1: verify provenance-carrying equality elimination in the rational
# certificate search (cmr_cert_nonneg, tools/bridge_cmul.ml).
#
# The block between BEGIN/END CMR_CERT_STANDALONE in tools/bridge_cmul.ml is
# extracted verbatim, prepended with tests/bridge_cmul_cert_shim.ml and followed
# by tests/t11_148_2_equality_elimination_selftest_driver.ml.  The driver runs
# every system with elimination enabled and disabled in the real HOL Light
# kernel, compares the outcome/theorem, and checks the reconstructed
# certificates; detailed elimination metrics are logged with
# TEKMERION_CMR_ELIM_STATS=1 TEKMERION_CMUL_STATS=1.
#
# Skips cleanly when the stamped HOL Light image is absent (.bench is not CI).
#
# Usage: tests/t11_148_2_equality_elimination_selftest.sh
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp3}"
cd "$ROOT" || exit 1

if [ ! -x "$HOL/hol.sh" ]; then
  echo "SKIP: t11_148_2_equality_elimination_selftest (no $HOL/hol.sh; .bench is not in CI)"
  exit 0
fi

src=tools/bridge_cmul.ml
src_checks=0
src_fail=0
check_has() {
  src_checks=$((src_checks + 1))
  if ! grep -Fq "$1" "$src"; then
    echo "FAIL source: missing: $1" >&2
    src_fail=$((src_fail + 1))
  fi
}
check_has 'let cmr_cert_reduce_with_prov f prov basis ='
check_has 'let cmr_cert_build_eq_basis eq_forms ='
check_has 'let cmr_cert_get_eq_basis eq_terms eq_forms ='
check_has 'let solve_reduced forms_arr goal_form ='
check_has 'let elim_attempt () ='
check_has 'cmr_cert_eq_elim_enabled'
check_has 'CMR_ELIM eqs=%d status=%s rank=%d'
check_has 'CMR_EQ_ELIM_SUMMARY attempts=%d'
check_has 'let z_and_col ='
check_has 'try Some (solve_lp base_forms)'

if [ "$src_fail" -ne 0 ]; then
  echo "FAIL: t11_148_2_equality_elimination_selftest (source assertions)" >&2
  exit 1
fi

tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

block="$tmp/cmr_cert.ml"
awk '/BEGIN CMR_CERT_STANDALONE/{on=1; next} /END CMR_CERT_STANDALONE/{on=0} on' \
  "$src" > "$block"

for wanted in cmr_cert_nonneg cmr_cert_reduce_with_prov \
              cmr_cert_build_eq_basis cmr_cert_get_eq_basis \
              cmr_cert_eq_basis_cache_clear solve_reduced elim_attempt \
              cmr_cert_lp_feasible cmr_linear_cert_prove; do
  if ! grep -q "$wanted" "$block"; then
    echo "FAIL: $wanted not found in the extracted certificate block" >&2
    exit 1
  fi
done

{
  echo 'needs "Library/words.ml";;'
  cat tests/bridge_cmul_cert_shim.ml
  cat "$block"
  cat tests/t11_148_2_equality_elimination_selftest_driver.ml
} > "$tmp/selftest.ml"

if ! tools/cap.sh --timeout 400 1G -- \
    env LINE_EDITOR=env TEKMERION_CMR_ELIM_STATS=1 TEKMERION_CMUL_STATS=1 \
      "$HOL/hol.sh" < "$tmp/selftest.ml" > "$tmp/out.txt" 2>&1; then
  echo "FAIL: t11_148_2_equality_elimination_selftest (HOL Light exited non-zero)" >&2
  tail -60 "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt"; then
  echo "FAIL: t11_148_2_equality_elimination_selftest (failing cases)" >&2
  grep -E '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt" >&2
  tail -30 "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])(Error|Exception):' "$tmp/out.txt"; then
  echo "FAIL: t11_148_2_equality_elimination_selftest (HOL error)" >&2
  tail -80 "$tmp/out.txt" >&2
  exit 1
fi

kline=$(grep -E 'T11_148_2_EQ_ELIM_KERNEL checks=[0-9]+ failures=0' "$tmp/out.txt" | tail -1)
if [ -z "$kline" ]; then
  echo "FAIL: t11_148_2_equality_elimination_selftest (no kernel summary)" >&2
  tail -80 "$tmp/out.txt" >&2
  exit 1
fi
if ! grep -q 'CMR_ELIM eqs=' "$tmp/out.txt"; then
  echo "FAIL: t11_148_2_equality_elimination_selftest (no CMR_ELIM metric line)" >&2
  tail -40 "$tmp/out.txt" >&2
  exit 1
fi
if ! grep -q 'status=success' "$tmp/out.txt"; then
  echo "FAIL: t11_148_2_equality_elimination_selftest (no successful elimination metric)" >&2
  tail -40 "$tmp/out.txt" >&2
  exit 1
fi

# Emit the measurement lines in the test output for the receipt.
grep -E 'T11_148_2_(CASE|MEASURE)' "$tmp/out.txt"
grep -E 'CMR_ELIM ' "$tmp/out.txt" | head -6
kchecks=$(printf '%s\n' "$kline" | sed -n 's/.*checks=\([0-9]*\).*/\1/p')
total=$((src_checks + kchecks))
echo "OK: t11_148_2_equality_elimination_selftest (#   T11_148_2_EQ_ELIM_OK checks=$total failures=0 #   source_checks=$src_checks kernel_checks=$kchecks)"
