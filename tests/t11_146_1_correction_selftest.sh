#!/usr/bin/env bash
# Verify the T11.146.1 corrections in a real HOL Light kernel session plus
# source-level assertions for the quotient-error branch/bounds fixes.
#
# The block between BEGIN/END CMR_QUOT_STANDALONE in tools/bridge_cmul.ml is
# extracted verbatim, prepended with tests/bridge_cmul_cert_shim.ml and followed
# by tests/t11_146_1_correction_selftest_driver.ml.  The driver checks the
# general constant-mask run decomposition lemmas and rows, the certified
# valuation <-> word-equality propagation and its bounded feedback loop.  The
# source assertions check Defect A (initial sign assumptions trigger certified
# branch propagation) and Defect B (try_add supplies the proved quotient-error
# bounds to its branch contexts).  All terms are abstract variables, generic
# widths and small constants; no task, register, modulus or atom name appears.
#
# Skips cleanly when the stamped HOL Light image is absent (.bench is not CI).
#
# Usage: tests/t11_146_1_correction_selftest.sh
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp3}"
cd "$ROOT" || exit 1

if [ ! -x "$HOL/hol.sh" ]; then
  echo "SKIP: t11_146_1_correction_selftest (no $HOL/hol.sh; .bench is not in CI)"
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
check_absent() {
  src_checks=$((src_checks + 1))
  if grep -Fq "$1" "$src"; then
    echo "FAIL source: unexpected: $1" >&2
    src_fail=$((src_fail + 1))
  fi
}

check_has 'if extra_assumes = [] && assumes = [] && extra_extra = []'
check_has 'branch_for "neg" [r_ge; r_lt] [neg_tm] q_neg_form'
check_has 'branch_for "pos" [r_ge; r_lt] [pos_tm] q_form'
check_absent 'ignore (r_ge, r_lt)'
check_has 'cmr_q_branch_force ("cmr_q_" ^ tag)'
check_has 'cmr_q_feedback_pass 3 12 atoms rows extra_facts'
check_has 'cmr_q_mask_runs_row atom x m const_left'

if [ "$src_fail" -ne 0 ]; then
  echo "FAIL: t11_146_1_correction_selftest (source assertions)" >&2
  exit 1
fi

tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

block="$tmp/cmr_quot.ml"
awk '/BEGIN CMR_QUOT_STANDALONE/{on=1; next} /END CMR_QUOT_STANDALONE/{on=0} on' \
  "$src" > "$block"

for wanted in CMQ_VAL_WORD_AND_MASK_RUNS CMQ_VAL_WORD_AND_MASK_RUNS_SYM \
              CMQ_VAL_RUN_SUBWORD CMQ_VAL_RUN_USHR CMQ_WORD_EQ_OF_VAL \
              cmr_q_mask_runs cmr_q_mask_runs_row \
              cmr_q_val_eq_to_word_eq cmr_q_word_eq_to_int_val_eq \
              cmr_q_feedback_pass; do
  if ! grep -q "$wanted" "$block"; then
    echo "FAIL: $wanted not found in the extracted quotient block" >&2
    exit 1
  fi
done

{
  echo 'needs "Library/words.ml";;'
  cat tests/bridge_cmul_cert_shim.ml
  cat "$block"
  cat tests/t11_146_1_correction_selftest_driver.ml
} > "$tmp/selftest.ml"

if ! tools/cap.sh --timeout 300 4G -- \
    env LINE_EDITOR=env "$HOL/hol.sh" < "$tmp/selftest.ml" > "$tmp/out.txt" 2>&1; then
  echo "FAIL: t11_146_1_correction_selftest (HOL Light exited non-zero)" >&2
  tail -40 "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt"; then
  echo "FAIL: t11_146_1_correction_selftest (failing cases)" >&2
  grep -E '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt" >&2
  tail -20 "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])Error:' "$tmp/out.txt"; then
  echo "FAIL: t11_146_1_correction_selftest (HOL Light reported an error)" >&2
  tail -60 "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])Exception:' "$tmp/out.txt"; then
  echo "FAIL: t11_146_1_correction_selftest (HOL Light raised an exception)" >&2
  tail -60 "$tmp/out.txt" >&2
  exit 1
fi

kline=$(grep -E 'T11_146_1_CORRECTION_KERNEL checks=[0-9]+ failures=0' \
  "$tmp/out.txt" | tail -1)
if [ -z "$kline" ]; then
  echo "FAIL: t11_146_1_correction_selftest (no successful kernel summary)" >&2
  tail -40 "$tmp/out.txt" >&2
  exit 1
fi
kchecks=$(printf '%s\n' "$kline" | sed -n 's/.*checks=\([0-9]*\).*/\1/p')
total=$((src_checks + kchecks))
echo "OK: t11_146_1_correction_selftest (#   T11_146_1_CORRECTION_OK checks=$total failures=0 #   source_checks=$src_checks kernel_checks=$kchecks)"
