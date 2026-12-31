#!/usr/bin/env bash
# T11.147.4/T11.147.3: verify certified progress retention across unsuccessful
# construction strategies, conditional transfer of branch-local facts,
# dependency-driven bounded fixed-point feedback exchange and countermodel
# signature revalidation in the real HOL Light kernel.
#
# The block between BEGIN/END CMR_QUOT_STANDALONE in tools/bridge_cmul.ml is
# extracted and prepended with tests/bridge_cmul_cert_shim.ml, then followed by
# tests/t11_147_4_progress_retention_selftest_driver.ml.  The driver runs twice
# (default retention on and TEKMERION_CMR_RETAIN=off).
#
# Skips cleanly when the stamped HOL Light image is absent (.bench is not CI).
#
# Usage: tests/t11_147_4_progress_retention_selftest.sh
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp3}"
CAP="${TEKMERION_SELFTEST_CAP:-4G}"
cd "$ROOT" || exit 1

if [ ! -x "$HOL/hol.sh" ]; then
  echo "SKIP: t11_147_4_progress_retention_selftest (no $HOL/hol.sh; .bench is not in CI)"
  exit 0
fi

cmul=tools/bridge_cmul.ml
src_checks=0
src_fail=0
check_has() {
  local needle="$1"
  src_checks=$((src_checks + 1))
  if ! grep -Fq "$needle" "$cmul"; then
    echo "FAIL source: missing: $needle" >&2
    src_fail=$((src_fail + 1))
  fi
}
check_has 'let cmr_q_retention_enabled ='
check_has 'TEKMERION_CMR_RETAIN'
check_has 'let cmr_q_exchange_enabled ='
check_has 'TEKMERION_CMR_EXCHANGE'
check_has 'let cmr_q_prog_conditionize cond_terms prog ='
check_has 'let cmr_q_prog_diff ?(pnum = cmr_zero)'
check_has 'let cmr_q_prog_apply_to_context ?(pnum = cmr_zero)'
check_has 'let cmr_q_prog_revalidate_countermodels ?(pnum = cmr_zero)'
check_has 'let cmr_q_feedback_exchange'
check_has 'let cmr_q_feedback_pass ?(pnum = cmr_zero)'
check_has 'cmr_q_feedback_pass 3 12 atoms rows extra_facts'
check_has 'let (qerr_opt, qerr_prog) ='
check_has 'cmr_q_prog_apply_to_context ~pnum ~ctx_thms qerr_prog'
check_has 'run_exchange_stage "quiet_exact"'
check_has 'run_exchange_state "propagate"'
check_has 'run_exchange_state "exact_arithmetic_shift"'
check_has 'run_exchange_state "exact_arithmetic_forced"'
check_has '~stage:("branch_" ^ tag)'
check_has 'PROGRESS_RETAIN stage=fallback'
check_has 'PROGRESS_SUMMARY close=%s retain=%s exchange=%s'

if [ "$src_fail" -ne 0 ]; then
  echo "FAIL: t11_147_4_progress_retention_selftest (source assertions)" >&2
  exit 1
fi

tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

block="$tmp/cmr_quot.ml"
awk '/BEGIN CMR_QUOT_STANDALONE/{on=1; next} /END CMR_QUOT_STANDALONE/{on=0} on' \
  "$cmul" > "$block"

for wanted in cmr_q_prog_conditionize cmr_q_prog_diff \
              cmr_q_prog_apply_to_context \
              cmr_q_prog_revalidate_countermodels \
              cmr_q_feedback_exchange cmr_q_feedback_pass \
              cmr_q_retention_enabled cmr_q_exchange_enabled; do
  if ! grep -q "$wanted" "$block"; then
    echo "FAIL: $wanted not found in the extracted quotient block" >&2
    exit 1
  fi
done

{
  echo 'needs "Library/words.ml";;'
  cat tests/bridge_cmul_cert_shim.ml
  cat "$block"
  cat tests/t11_147_4_progress_retention_selftest_driver.ml
} > "$tmp/selftest.ml"

run_one() {
  local label="$1"; shift
  local out="$tmp/out_$label.txt"
  if ! tools/cap.sh --timeout 400 "$CAP" -- \
      env LINE_EDITOR=env "$@" "$HOL/hol.sh" < "$tmp/selftest.ml" > "$out" 2>&1; then
    echo "FAIL: t11_147_4_progress_retention_selftest ($label HOL Light exited non-zero)" >&2
    tail -80 "$out" >&2
    exit 1
  fi
  if grep -Eq '(^|[[:space:]])FAIL [a-z]' "$out"; then
    echo "FAIL: t11_147_4_progress_retention_selftest ($label failing cases)" >&2
    grep -E '(^|[[:space:]])FAIL [a-z]' "$out" >&2
    tail -50 "$out" >&2
    exit 1
  fi
  if grep -Eq '(^|[[:space:]])(Error|Exception):' "$out"; then
    echo "FAIL: t11_147_4_progress_retention_selftest ($label HOL error)" >&2
    tail -80 "$out" >&2
    exit 1
  fi
  if ! grep -q 'T11_147_4_PROGRESS_KERNEL checks=[0-9]* failures=0' "$out"; then
    echo "FAIL: t11_147_4_progress_retention_selftest ($label no summary)" >&2
    tail -80 "$out" >&2
    exit 1
  fi
  grep -E 'T11_147_4_(MEASURE|CASE)' "$out" >&2 || true
  grep 'T11_147_4_PROGRESS_KERNEL checks=[0-9]* failures=0' "$out" | tail -1
}

line_on=$(run_one on) || exit 1
line_off=$(run_one off TEKMERION_CMR_RETAIN=off) || exit 1
checks=$(printf '%s\n' "$line_on" "$line_off" | \
  sed -n 's/.*checks=\([0-9]*\).*/\1/p' | awk '{s+=$1} END{print s}')

total=$((src_checks + checks))
echo "OK: t11_147_4_progress_retention_selftest (#   T11_147_4_PROGRESS_OK checks=$total failures=0 #   source_checks=$src_checks kernel_checks=$checks)"
