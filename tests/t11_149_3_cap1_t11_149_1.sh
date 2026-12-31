#!/usr/bin/env bash
# T11.149.1: verify typed certificate-search outcomes, reduced integer-cut
# certificate reconstruction, rational countermodel extraction/validation,
# gated elimination diagnostics and reduced premise-bundle amortisation in
# tools/bridge_cmul.ml.
#
# The block between BEGIN/END CMR_CERT_STANDALONE in tools/bridge_cmul.ml is
# extracted verbatim, prepended with tests/bridge_cmul_cert_shim.ml and followed
# by tests/t11_149_1_typed_outcomes_cut_reduction_selftest_driver.ml.  All
# terms are abstract variables and small constants; every reconstructed
# certificate is checked in the real HOL Light kernel.
#
# Skips cleanly when the stamped HOL Light image is absent (.bench is not CI).
#
# Usage: tests/t11_149_1_typed_outcomes_cut_reduction_selftest.sh
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp3}"
cd "$ROOT" || exit 1

if [ ! -x "$HOL/hol.sh" ]; then
  echo "SKIP: t11_149_1_typed_outcomes_cut_reduction_selftest (no $HOL/hol.sh; .bench is not in CI)"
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
check_has 'let cmr_cert_lp_typed matrix rhs ncols ='
check_has 'let cmr_lp_out_feasible z ='
check_has 'let cmr_cert_out_infeasible eta ='
check_has 'let cmr_cert_get_red_prem eq_terms ineq_terms eq_forms ineq_forms basis ='
check_has 'cmr_cert_red_prem_cache_max = 32'
check_has 'let cmr_cert_dual_assignment atoms_arr eta ='
check_has 'let cmr_cert_lift_assignment basis red_assign ='
check_has 'let cmr_cert_validate_assignment assign eq_forms ineq_forms n_form ='
check_has 'cmr_stat_elim_full_skipped'
check_has 'cmr_stat_elim_diag_work'
check_has 'let reduced_cut_opt ='
check_has 'red_cuts = Array.map'

if [ "$src_fail" -ne 0 ]; then
  echo "FAIL: t11_149_1_typed_outcomes_cut_reduction_selftest (source assertions)" >&2
  exit 1
fi

tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

block="$tmp/cmr_cert.ml"
awk '/BEGIN CMR_CERT_STANDALONE/{on=1; next} /END CMR_CERT_STANDALONE/{on=0} on' \
  "$src" > "$block"

for wanted in cmr_cert_lp_typed cmr_lp_out_feasible cmr_lp_out_infeasible \
              cmr_lp_out_inconclusive cmr_cert_out_found \
              cmr_cert_out_infeasible cmr_cert_out_inconclusive \
              cmr_cert_get_red_prem cmr_cert_dual_assignment \
              cmr_cert_lift_assignment cmr_cert_validate_assignment \
              cmr_cert_nonneg cmr_cert_lp_feasible cmr_linear_cert_prove; do
  if ! grep -q "$wanted" "$block"; then
    echo "FAIL: $wanted not found in the extracted certificate block" >&2
    exit 1
  fi
done

{
  echo 'needs "Library/words.ml";;'
  cat tests/bridge_cmul_cert_shim.ml
  cat "$block"
  cat tests/t11_149_1_typed_outcomes_cut_reduction_selftest_driver.ml
} > "$tmp/selftest.ml"

if ! tools/cap.sh --timeout 400 1G -- \
    env LINE_EDITOR=env TEKMERION_CMUL_STATS=1 \
      "$HOL/hol.sh" < "$tmp/selftest.ml" > "$tmp/out.txt" 2>&1; then
  echo "FAIL: t11_149_1_typed_outcomes_cut_reduction_selftest (HOL Light exited non-zero)" >&2
  tail -60 "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt"; then
  echo "FAIL: t11_149_1_typed_outcomes_cut_reduction_selftest (failing cases)" >&2
  grep -E '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt" >&2
  tail -30 "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])(Error|Exception):' "$tmp/out.txt"; then
  echo "FAIL: t11_149_1_typed_outcomes_cut_reduction_selftest (HOL error)" >&2
  tail -80 "$tmp/out.txt" >&2
  exit 1
fi

kline=$(grep -E 'T11_149_1_TYPED_KERNEL checks=[0-9]+ failures=0' "$tmp/out.txt" | tail -1)
if [ -z "$kline" ]; then
  echo "FAIL: t11_149_1_typed_outcomes_cut_reduction_selftest (no kernel summary)" >&2
  tail -80 "$tmp/out.txt" >&2
  exit 1
fi

grep -E 'T11_149_1_(CASE|MEASURE)' "$tmp/out.txt"
kchecks=$(printf '%s\n' "$kline" | sed -n 's/.*checks=\([0-9]*\).*/\1/p')
total=$((src_checks + kchecks))
echo "OK: t11_149_1_typed_outcomes_cut_reduction_selftest (#   T11_149_1_TYPED_OK checks=$total failures=0 #   source_checks=$src_checks kernel_checks=$kchecks)"
