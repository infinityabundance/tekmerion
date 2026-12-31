#!/usr/bin/env bash
# T11.148.1: verify the envelope-ordered quotient-strategy search.
#
# The block between BEGIN/END CMR_QUOT_STANDALONE in tools/bridge_cmul.ml is
# extracted verbatim, prepended with tests/bridge_cmul_cert_shim.ml and followed
# by tests/t11_148_1_ordering_selftest_driver.ml.  The driver checks the
# deterministic envelope/legacy plans, hoisted per-candidate bound caches that
# persist across passes, and the TEKMERION_CMR_ORDER env toggle (run once with
# the default envelope order and once with TEKMERION_CMR_ORDER=legacy).
#
# Skips cleanly when the stamped HOL Light image is absent (.bench is not CI).
#
# Usage: tests/t11_148_1_ordering_selftest.sh
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp3}"
cd "$ROOT" || exit 1

if [ ! -x "$HOL/hol.sh" ]; then
  echo "SKIP: t11_148_1_ordering_selftest (no $HOL/hol.sh; .bench is not in CI)"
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
check_has 'TEKMERION_CMR_ORDER'
check_has 'let cmr_q_order_legacy ='
check_has 'let cmr_q_order_name () ='
check_has 'let cmr_q_envelope_pass_order = ["none"; "add"; "sub"; "either"]'
check_has 'let cmr_q_legacy_strategy_order = ["add"; "none"; "sub"; "either"]'
check_has 'let cmr_q_make_cand_caches n'
check_has 'let cmr_q_cand_cache caches idx'
check_has 'let cand_caches = cmr_q_make_cand_caches candidates_len in'
check_has 'let bound_cache = cmr_q_cand_cache cand_caches idx in'
check_has 'passes cmr_q_envelope_pass_order'
check_has 'attempt "add" (fun () -> try_add ())'
check_has 'attempt "none" (fun () -> try_none ())'
check_has 'attempt "sub" (fun () -> try_sub ())'
check_has 'attempt "either" (fun () -> try_either ())'

if [ "$src_fail" -ne 0 ]; then
  echo "FAIL: t11_148_1_ordering_selftest (source assertions)" >&2
  exit 1
fi

tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

block="$tmp/cmr_quot.ml"
awk '/BEGIN CMR_QUOT_STANDALONE/{on=1; next} /END CMR_QUOT_STANDALONE/{on=0} on' \
  "$src" > "$block"

for wanted in cmr_q_envelope_pass_order cmr_q_legacy_strategy_order \
              cmr_q_envelope_plan cmr_q_legacy_plan \
              cmr_q_make_cand_caches cmr_q_cand_cache \
              cmr_q_order_legacy cmr_q_bound_memo_prove; do
  if ! grep -q "$wanted" "$block"; then
    echo "FAIL: $wanted not found in the extracted quotient block" >&2
    exit 1
  fi
done

{
  echo 'needs "Library/words.ml";;'
  cat tests/bridge_cmul_cert_shim.ml
  cat "$block"
  cat tests/t11_148_1_ordering_selftest_driver.ml
} > "$tmp/selftest.ml"

run_one() {
  local label="$1"; shift
  local out="$tmp/out_$label.txt"
  if ! tools/cap.sh --timeout 300 1G -- \
      env LINE_EDITOR=env "$@" "$HOL/hol.sh" < "$tmp/selftest.ml" > "$out" 2>&1; then
    echo "FAIL: t11_148_1_ordering_selftest ($label HOL Light exited non-zero)" >&2
    tail -40 "$out" >&2
    exit 1
  fi
  if grep -Eq '(^|[[:space:]])FAIL [a-z]' "$out"; then
    echo "FAIL: t11_148_1_ordering_selftest ($label failing cases)" >&2
    grep -E '(^|[[:space:]])FAIL [a-z]' "$out" >&2
    exit 1
  fi
  if grep -Eq '(^|[[:space:]])(Error|Exception):' "$out"; then
    echo "FAIL: t11_148_1_ordering_selftest ($label HOL error)" >&2
    tail -60 "$out" >&2
    exit 1
  fi
  if ! grep -q 'T11_148_1_ORDER_KERNEL checks=[0-9]* failures=0' "$out"; then
    echo "FAIL: t11_148_1_ordering_selftest ($label no summary)" >&2
    tail -40 "$out" >&2
    exit 1
  fi
  grep 'T11_148_1_ORDER_KERNEL checks=[0-9]* failures=0' "$out" | tail -1
}

line_envelope=$(run_one envelope) || exit 1
line_legacy=$(run_one legacy TEKMERION_CMR_ORDER=legacy T11_148_EXPECT_LEGACY=1) || exit 1
checks=$(printf '%s\n' "$line_envelope" "$line_legacy" | \
  sed -n 's/.*checks=\([0-9]*\).*/\1/p' | awk '{s+=$1} END{print s}')

total=$((src_checks + checks))
echo "OK: t11_148_1_ordering_selftest (#   T11_148_1_ORDER_OK checks=$total failures=0 #   source_checks=$src_checks kernel_checks=$checks)"
