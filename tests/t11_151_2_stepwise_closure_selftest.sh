#!/usr/bin/env bash
# T11.151.2: verify the program-order step-wise closure mechanisms in the
# real HOL Light kernel, plus source assertions for production wiring:
#   (i)   multi-step closure with saved per-step facts,
#   (ii)  sign/borrow splits and carry-pair forcing,
#   (iii) quotient overflow (`csetm` all-ones) and `in >= p` reduction,
#   (iv)  the real-input case filter,
#   (v)   soundness (no extra hypotheses) and unchanged split limit.
#
# The blocks between BEGIN/END FWD_CERT_STANDALONE and BEGIN/END
# FWD_WORD_STANDALONE in tools/bridge_fwd_mont.ml are extracted verbatim
# (the latter contains the shared WS_SAMPLER_STANDALONE block), prepended
# with tests/bridge_fwd_cert_shim.ml, then followed by
# tests/t11_151_2_stepwise_closure_selftest_driver.ml.  The shared block is
# verified byte-identical in tools/bridge_cmul.ml.  The new step-wise
# production code lies outside the standalone blocks, so its wiring is
# asserted against the source text and no direct INT_ARITH_TAC is allowed
# in that region.
#
# Skips cleanly when the stamped HOL Light image is absent (.bench is not CI).
#
# Usage: tests/t11_151_2_stepwise_closure_selftest.sh
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp3}"
CAP="${TEKMERION_SELFTEST_CAP:-4G}"
cd "$ROOT" || exit 1

if [ ! -x "$HOL/hol.sh" ]; then
  echo "SKIP: t11_151_2_stepwise_closure_selftest (no $HOL/hol.sh; .bench is not in CI)"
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

# Program-order step-wise closure wiring.
check_has "$fwd" 'let fwd_stepwise_chain ~rows_forms ~m ='
check_has "$fwd" 'let fwd_stepwise_group_order ~rows_forms ~tbl ~infos ='
check_has "$fwd" 'let fwd_stepwise_out_term ~bits outs ='
check_has "$fwd" 'let fwd_stepwise_mask_rows ~pnum ~atoms ~rows_acc ~tbl ='
check_has "$fwd" 'let fwd_stepwise_ineqs : thm list ref = ref [];;'
check_has "$fwd" 'let fwd_stepwise_base_rows : (thm * ((term * Num.num) list * Num.num)) list ref = ref [];;'
check_has "$fwd" 'let fwd_stepwise_prove_binary_goal goal info1 info2 prem_ths fast_ths ='
check_has "$fwd" 'fwd_prove_imps "fwd_stepwise_fact" ths goal'
check_has "$fwd" 'fwd_stepwise_ineqs := !fwd_stepwise_ineqs @ [out_th]'
check_has "$fwd" 'BRIDGE_INT_LT out_tm (bridge_int_lit pnum)'
check_has "$fwd" 'fwd_stepwise_base_rows := rows_plus'
check_has "$fwd" 'fwd_stepwise_mask_rows ~pnum ~atoms ~rows_acc:!rows_acc ~tbl:!tbl_ref'
check_has "$fwd" 'fwd_stepwise_ineqs := [];'
check_has "$fwd" 'fwd_stepwise_base_rows := [];'
check_has "$fwd" 'stat "out_lt_proved"'
# Real-input case filter and unchanged split limit.
check_has "$fwd" 'let fwd_case_real_fit ~(samples:int) ~(seed:int)'
check_has "$fwd" 'FWD_CASE_REAL_FILTER: case equations match no real run'
check_has "$fwd" 'fwd_case_real_fit ~samples:32 ~seed:1 rr bnds'
check_has "$fwd" 'let fwd_split_limit = 4;;'
check_has "$fwd" 'fwd_split_plan fwd_split_limit bad_atoms'
check_has "$fwd" 'FWD_SPLIT_LIMIT: refusing to split'
# Mask/carry-pair machinery reused.
check_has "$fwd" 'let FWD_VAL_AND_MASK_D = prove'
check_has "$fwd" 'let FWD_VAL_AND_MASK_D_SYM = prove'

if [ "$src_fail" -ne 0 ]; then
  echo "FAIL: t11_151_2_stepwise_closure_selftest (source assertions)" >&2
  exit 1
fi

# No direct INT_ARITH_TAC in the new step-wise production region.
region="$(mktemp)"
awk '/^let fwd_stepwise_chain/{on=1} /^let fwd_close_branch_tac_body/{on=0} on' \
  "$fwd" > "$region"
src_checks=$((src_checks + 1))
if grep -Fq 'INT_ARITH_TAC' "$region"; then
  echo "FAIL source: direct INT_ARITH_TAC in step-wise production region" >&2
  rm -f "$region"
  exit 1
fi
src_checks=$((src_checks + 1))
if ! grep -Fq 'fwd_prove_imps' "$region"; then
  echo "FAIL source: guarded prover not used in step-wise production region" >&2
  rm -f "$region"
  exit 1
fi
rm -f "$region"

tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

block="$tmp/fwd_cert.ml"
word_block="$tmp/fwd_word.ml"
awk '/BEGIN FWD_CERT_STANDALONE/{on=1; next} /END FWD_CERT_STANDALONE/{on=0} on' \
  "$fwd" > "$block"
awk '/BEGIN FWD_WORD_STANDALONE/{on=1; next} /END FWD_WORD_STANDALONE/{on=0} on' \
  "$fwd" > "$word_block"

shared_fwd="$tmp/shared_fwd.ml"
shared_cmul="$tmp/shared_cmul.ml"
awk '/BEGIN WS_SAMPLER_STANDALONE/{on=1} on{print} /END WS_SAMPLER_STANDALONE/{on=0}' \
  "$fwd" > "$shared_fwd"
awk '/BEGIN WS_SAMPLER_STANDALONE/{on=1} on{print} /END WS_SAMPLER_STANDALONE/{on=0}' \
  "$cmul" > "$shared_cmul"
if ! cmp -s "$shared_fwd" "$shared_cmul"; then
  echo "FAIL: t11_151_2_stepwise_closure_selftest (shared block differs between bridge files)" >&2
  diff -u "$shared_fwd" "$shared_cmul" | head -40 >&2
  exit 1
fi
if [ ! -s "$shared_fwd" ]; then
  echo "FAIL: t11_151_2_stepwise_closure_selftest (empty shared block)" >&2
  exit 1
fi

for wanted in FWD_INT_BINARY_CASES FWD_VAL_AND_MASK_D \
              FWD_INT_VAL_WORD_SUB_BORROW FWD_VAL_WORD_SUB_ZERO_POS \
              FWD_CSETM_MASK FWD_CSETM_MASK2 FWD_WORD_OR_MASK \
              FWD_WORD_OR_MASK_SYM fwd_case_real_fit fwd_split_limit; do
  if ! grep -q "$wanted" "$word_block" "$block"; then
    echo "FAIL: $wanted not found in the extracted standalone blocks" >&2
    exit 1
  fi
done

{
  echo 'needs "Library/words.ml";;'
  cat tests/bridge_fwd_cert_shim.ml
  cat "$block"
  cat "$word_block"
  cat tests/t11_151_2_stepwise_closure_selftest_driver.ml
} > "$tmp/selftest.ml"

out="$tmp/out.txt"
if ! tools/cap.sh --timeout 500 "$CAP" -- \
    env LINE_EDITOR=env "$HOL/hol.sh" < "$tmp/selftest.ml" > "$out" 2>&1; then
  echo "FAIL: t11_151_2_stepwise_closure_selftest (HOL Light exited non-zero)" >&2
  tail -80 "$out" >&2
  exit 1
fi
if grep -Eq '(^|[[:space:]])FAIL [a-z]' "$out"; then
  echo "FAIL: t11_151_2_stepwise_closure_selftest (failing cases)" >&2
  grep -E '(^|[[:space:]])FAIL [a-z]' "$out" >&2
  tail -60 "$out" >&2
  exit 1
fi
if grep -Eq '(^|[[:space:]])(Error|Exception):' "$out"; then
  echo "FAIL: t11_151_2_stepwise_closure_selftest (HOL error)" >&2
  grep -E '(^|[[:space:]])(Error|Exception):' "$out" >&2 | tail -20 >&2
  tail -60 "$out" >&2
  exit 1
fi
if ! grep -q 'T11_151_2_STEPWISE_KERNEL checks=[0-9]* failures=0' "$out"; then
  echo "FAIL: t11_151_2_stepwise_closure_selftest (no summary)" >&2
  tail -80 "$out" >&2
  exit 1
fi
grep 'T11_151_2_STEPWISE_KERNEL checks=[0-9]* failures=0' "$out" | tail -1

checks=$(grep -o 'T11_151_2_STEPWISE_KERNEL checks=[0-9]*' "$out" | tail -1 | sed 's/.*checks=//')
total=$((src_checks + checks))
echo "OK: t11_151_2_stepwise_closure_selftest (source_checks=$src_checks kernel_checks=$checks total=$total failures=0)"
