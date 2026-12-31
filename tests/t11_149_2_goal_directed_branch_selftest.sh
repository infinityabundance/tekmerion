#!/usr/bin/env bash
# T11.149.2: verify bounded goal-directed branch construction in the real
# HOL Light kernel: closure-first without forcing, targeted residual-bad
# forcing with kernel-checked derived facts and closure, deterministic
# fallback to the legacy route, deterministic forcing/closure caps, and the
# TEKMERION_CMR_GOAL toggle.
#
# The block between BEGIN/END CMR_QUOT_STANDALONE in tools/bridge_cmul.ml is
# extracted and prepended with tests/bridge_cmul_cert_shim.ml, then followed by
# tests/t11_149_2_goal_directed_branch_selftest_driver.ml.  The driver runs
# twice (default goal-directed mode and TEKMERION_CMR_GOAL=legacy).
#
# Skips cleanly when the stamped HOL Light image is absent (.bench is not CI).
#
# Usage: tests/t11_149_2_goal_directed_branch_selftest.sh
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp3}"
CAP="${TEKMERION_SELFTEST_CAP:-4G}"
cd "$ROOT" || exit 1

if [ ! -x "$HOL/hol.sh" ]; then
  echo "SKIP: t11_149_2_goal_directed_branch_selftest (no $HOL/hol.sh; .bench is not in CI)"
  exit 0
fi

cmul=tools/bridge_cmul.ml
src_checks=0
src_fail=0
check_has() {
  src_checks=$((src_checks + 1))
  if ! grep -Fq "$1" "$cmul"; then
    echo "FAIL source: missing: $1" >&2
    src_fail=$((src_fail + 1))
  fi
}

# Toggle, caps and driver presence.
check_has 'TEKMERION_CMR_GOALDIRECT'
check_has 'TEKMERION_CMR_GOAL'
check_has 'let cmr_q_goal_enabled_of_string s ='
check_has 'let cmr_q_goal_env_string () ='
check_has 'let cmr_q_goal_enabled ='
check_has 'let cmr_q_goal_name () ='
check_has 'let cmr_q_goal_force_cap = 8'
check_has 'let cmr_q_goal_closure_cap = 4'
check_has 'let cmr_q_goal_branch_drive'
check_has 'let cmr_q_goal_order_bad atoms_all tbl bad ='
check_has 'let cmr_q_goal_endpoint_values tbl a ='
check_has 'let cmr_q_goal_add_forced rows _ _ eqth ='
check_has 'let cmr_q_goal_tbl_set_eq tbl a v eqth ='
# Production wiring: closure-first driver and exact legacy fallback.
check_has '~target_atoms ~order_bad ~endpoint_values ~prove_eq'
check_has '~add_forced ~try_close'
check_has 'let prog_snapshot = !prog_ref in'
check_has 'prog_ref := prog_snapshot;'
check_has 'cmr_q_branch_force ("cmr_q_" ^ tag) target_form free_atoms pnum'
check_has 'if extra_assumes = [] && assumes = [] && extra_extra = []'
# Gated attribution instrumentation.
check_has 'let cmr_q_timed_acc r f ='
check_has 'QUOT_ATTRIB strategy=%s elapsed_s=%.3f goal_mode=%s branch_force_s=%.3f goal_drive_s=%.3f closure_s=%.3f endpoint_query_s=%.3f branch_contexts=%d repeated_contexts=%d endpoint_queries=%d goal_calls=%d goal_initial=%d goal_derived=%d goal_fallbacks=%d'
check_has 'cmr_q_dbg_attrib name elapsed_s'
check_has 'GOAL_BRANCH tag=%s mode=%s status=%s closures=%d queries=%d elapsed_s=%.3f'

if [ "$src_fail" -ne 0 ]; then
  echo "FAIL: t11_149_2_goal_directed_branch_selftest (source assertions)" >&2
  exit 1
fi

tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

block="$tmp/cmr_quot.ml"
awk '/BEGIN CMR_QUOT_STANDALONE/{on=1; next} /END CMR_QUOT_STANDALONE/{on=0} on' \
  "$cmul" > "$block"

for wanted in cmr_q_goal_enabled_of_string cmr_q_goal_enabled \
              cmr_q_goal_name cmr_q_goal_force_cap \
              cmr_q_goal_closure_cap cmr_q_goal_branch_drive \
              cmr_q_goal_order_bad cmr_q_goal_endpoint_values \
              cmr_q_goal_add_forced cmr_q_goal_tbl_set_eq \
              cmr_q_dbg_attrib cmr_q_timed_acc cmr_q_attr_reset; do
  if ! grep -q "$wanted" "$block"; then
    echo "FAIL: $wanted not found in the extracted quotient block" >&2
    exit 1
  fi
done

{
  echo 'needs "Library/words.ml";;'
  cat tests/bridge_cmul_cert_shim.ml
  cat "$block"
  cat tests/t11_149_2_goal_directed_branch_selftest_driver.ml
} > "$tmp/selftest.ml"

run_one() {
  local label="$1"; shift
  local out="$tmp/out_$label.txt"
  if ! tools/cap.sh --timeout 400 "$CAP" -- \
      env LINE_EDITOR=env "$@" "$HOL/hol.sh" < "$tmp/selftest.ml" > "$out" 2>&1; then
    echo "FAIL: t11_149_2_goal_directed_branch_selftest ($label HOL Light exited non-zero)" >&2
    tail -80 "$out" >&2
    exit 1
  fi
  if grep -Eq '(^|[[:space:]])FAIL [a-z]' "$out"; then
    echo "FAIL: t11_149_2_goal_directed_branch_selftest ($label failing cases)" >&2
    grep -E '(^|[[:space:]])FAIL [a-z]' "$out" >&2
    tail -50 "$out" >&2
    exit 1
  fi
  if grep -Eq '(^|[[:space:]])(Error|Exception):' "$out"; then
    echo "FAIL: t11_149_2_goal_directed_branch_selftest ($label HOL error)" >&2
    tail -80 "$out" >&2
    exit 1
  fi
  if ! grep -q 'T11_149_2_GOAL_KERNEL checks=[0-9]* failures=0' "$out"; then
    echo "FAIL: t11_149_2_goal_directed_branch_selftest ($label no summary)" >&2
    tail -80 "$out" >&2
    exit 1
  fi
  grep 'T11_149_2_GOAL_KERNEL checks=[0-9]* failures=0' "$out" | tail -1
}

line_on=$(run_one ondemand) || exit 1
line_off=$(run_one legacy TEKMERION_CMR_GOALDIRECT=off) || exit 1
checks=$(printf '%s\n' "$line_on" "$line_off" | \
  sed -n 's/.*checks=\([0-9]*\).*/\1/p' | awk '{s+=$1} END{print s}')

total=$((src_checks + checks))
echo "OK: t11_149_2_goal_directed_branch_selftest (#   T11_149_2_GOAL_OK checks=$total failures=0 #   source_checks=$src_checks kernel_checks=$checks)"
