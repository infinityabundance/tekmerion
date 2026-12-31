#!/usr/bin/env bash
# Verify the T11.147.1 quotient success-path instrumentation and the
# strategy bound-obligation memoisation in a real HOL Light kernel session,
# plus source-level assertions for the explicit closure/success logging.
#
# The block between BEGIN/END CMR_QUOT_STANDALONE in tools/bridge_cmul.ml is
# extracted verbatim, prepended with tests/bridge_cmul_cert_shim.ml and followed
# by tests/t11_147_1_quotient_instrumentation_selftest_driver.ml.  All terms are
# abstract variables, generic widths and small constants; no task, register,
# modulus or atom name appears.  The run uses TEKMERION_CMR_DEBUG=1 so the
# explicit success/closure log lines are exercised; no proof or capture is run.
#
# Skips cleanly when the stamped HOL Light image is absent (.bench is not CI).
#
# Usage: tests/t11_147_1_quotient_instrumentation_selftest.sh
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp3}"
cd "$ROOT" || exit 1

if [ ! -x "$HOL/hol.sh" ]; then
  echo "SKIP: t11_147_1_quotient_instrumentation_selftest (no $HOL/hol.sh; .bench is not in CI)"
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

# Explicit success/closure instrumentation tokens and strategy envelopes.
check_has 'let cmr_q_strategy_names = ["none"; "add"; "sub"; "either"]'
check_has 'cmr_q_strategy_envelope pnum'
check_has 'cmr_q_bound_memo_prove cache goal prove_fn'
check_has 'let cmr_q_bound_memo_find cache goal'
check_has 'let cmr_q_bound_memo_store cache goal entry'
check_has 'cmr_q_dbg_quot_success idx cand_name name last_branch'
check_has '"QUOT_SUCCESS idx=%d atom=%s candidate=%s strategy=%s branch=%s branches=%s reason=%s elapsed_s=%.3f"'
check_has '"QUOT_QUIET_DONE elapsed_s=%.3f rows=%d candidates=%d"'
check_has '"OBLIGATION_FAIL atom=%s strategy=%s elapsed_s=%.3f reason=%s"'
check_has '"QUOT_CLOSE candidate=EXACT strategy=exact branch=exact reason=EXACT_MULTIPLE_CLOSE quiet_residual=yes residual=%s"'
check_has '"BRANCH_CLOSE atom=%s strategy=%s branch=%s reason=%s"'
check_has '"QUOT_SUMMARY close=%s elapsed_s=%.3f candidates=%d candidate_attempts=%d failed_obligations=%d failed_obligation_cpu_s=%.3f bound_reuse=%d bound_fail_reuse=%d%s"'
check_has '"QUOT_BOUND_REUSE atom=%s strategy=%s side=%s result=proved"'
check_has '"QUOT_BOUND_REUSE atom=%s strategy=%s side=%s result=failed reason=%s"'
check_has '"CLOSE_PATH reason=QUOTIENT_ERROR_SEARCH"'
check_has '"CLOSE_PATH reason=OUTER_RESIDUAL_FALLBACK"'
check_has '"OUTER_CLOSE reason=OUTER_EXACT_RESIDUAL"'
check_has '"QUIET_RESIDUAL " ^ cmr_dbg_form_string res'
# sequential strategy search order is preserved
check_has 'attempt "add" (fun () -> try_add ())'
check_has 'attempt "none" (fun () -> try_none ())'
check_has 'attempt "sub" (fun () -> try_sub ())'
check_has 'attempt "either" (fun () -> try_either ())'

if [ "$src_fail" -ne 0 ]; then
  echo "FAIL: t11_147_1_quotient_instrumentation_selftest (source assertions)" >&2
  exit 1
fi

tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

block="$tmp/cmr_quot.ml"
awk '/BEGIN CMR_QUOT_STANDALONE/{on=1; next} /END CMR_QUOT_STANDALONE/{on=0} on' \
  "$src" > "$block"

for wanted in cmr_q_strategy_envelope cmr_q_strategy_name \
              cmr_q_bound_memo_find cmr_q_bound_memo_store \
              cmr_q_bound_memo_prove cmr_q_dbg_quot_success \
              cmr_q_dbg_exact_close; do
  if ! grep -q "$wanted" "$block"; then
    echo "FAIL: $wanted not found in the extracted quotient block" >&2
    exit 1
  fi
done

{
  echo 'needs "Library/words.ml";;'
  cat tests/bridge_cmul_cert_shim.ml
  cat "$block"
  cat tests/t11_147_1_quotient_instrumentation_selftest_driver.ml
} > "$tmp/selftest.ml"

if ! tools/cap.sh --timeout 300 4G -- \
    env TEKMERION_CMR_DEBUG=1 LINE_EDITOR=env "$HOL/hol.sh" < "$tmp/selftest.ml" > "$tmp/out.txt" 2>&1; then
  echo "FAIL: t11_147_1_quotient_instrumentation_selftest (HOL Light exited non-zero)" >&2
  tail -40 "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt"; then
  echo "FAIL: t11_147_1_quotient_instrumentation_selftest (failing cases)" >&2
  grep -E '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt" >&2
  tail -20 "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])Error:' "$tmp/out.txt"; then
  echo "FAIL: t11_147_1_quotient_instrumentation_selftest (HOL Light reported an error)" >&2
  tail -60 "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])Exception:' "$tmp/out.txt"; then
  echo "FAIL: t11_147_1_quotient_instrumentation_selftest (HOL Light raised an exception)" >&2
  tail -60 "$tmp/out.txt" >&2
  exit 1
fi

kline=$(grep -E 'T11_147_1_INSTRUMENT_KERNEL checks=[0-9]+ failures=0' \
  "$tmp/out.txt" | tail -1)
if [ -z "$kline" ]; then
  echo "FAIL: t11_147_1_quotient_instrumentation_selftest (no successful kernel summary)" >&2
  tail -40 "$tmp/out.txt" >&2
  exit 1
fi
kchecks=$(printf '%s\n' "$kline" | sed -n 's/.*checks=\([0-9]*\).*/\1/p')

log_checks=0
log_fail=0
check_log() {
  log_checks=$((log_checks + 1))
  if ! grep -Eq "$1" "$tmp/out.txt"; then
    echo "FAIL log: missing pattern: $1" >&2
    log_fail=$((log_fail + 1))
  fi
}
check_log 'CMR_DBG QUOT_SUCCESS idx=12 atom=atom_x candidate=atom_x strategy=either branch=either_pos_ge branches=either_neg,either_pos_lt,either_pos_ge reason=FINISH_BRANCH elapsed_s=0.125'
check_log 'CMR_DBG QUOT_CLOSE candidate=EXACT strategy=exact branch=exact reason=EXACT_MULTIPLE_CLOSE quiet_residual=yes residual=p \* atom_y'

if [ "$log_fail" -ne 0 ]; then
  echo "FAIL: t11_147_1_quotient_instrumentation_selftest (success-path log assertions)" >&2
  exit 1
fi

total=$((src_checks + kchecks + log_checks))
echo "OK: t11_147_1_quotient_instrumentation_selftest (#   T11_147_1_INSTRUMENT_BOUNDS_OK checks=$total failures=0 #   source_checks=$src_checks kernel_checks=$kchecks log_checks=$log_checks)"
