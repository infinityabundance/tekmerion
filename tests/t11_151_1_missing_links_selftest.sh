#!/usr/bin/env bash
# T11.151.1: verify the three missing links (word_or x (word 0) collapse,
# plain-number inequality lift / borrow equation, word_ushr high/low split
# and tight subword bounds), the mask link lemma, the step-wise composition
# identity, the real-input case filter and the overflow / in>=p facts in
# the real HOL Light kernel, with source assertions for the production
# wiring and unchanged split limit.
#
# The blocks between BEGIN/END FWD_CERT_STANDALONE and BEGIN/END
# FWD_WORD_STANDALONE in tools/bridge_fwd_mont.ml are extracted verbatim
# (the latter contains the shared WS_SAMPLER_STANDALONE block), prepended
# with tests/bridge_fwd_cert_shim.ml, then followed by
# tests/t11_151_1_missing_links_selftest_driver.ml.  The shared block is
# verified byte-identical in tools/bridge_cmul.ml.
#
# Skips cleanly when the stamped HOL Light image is absent (.bench is not CI).
#
# Usage: tests/t11_151_1_missing_links_selftest.sh
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp3}"
CAP="${TEKMERION_SELFTEST_CAP:-4G}"
cd "$ROOT" || exit 1

if [ ! -x "$HOL/hol.sh" ]; then
  echo "SKIP: t11_151_1_missing_links_selftest (no $HOL/hol.sh; .bench is not in CI)"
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

# Link 1: word_or x (word 0) collapses before unknown collection.
check_has "$fwd" 'let FWD_WORD_OR_ZERO_L = CONJUNCT1 WORD_OR_0;;'
check_has "$fwd" 'let FWD_MISSING_LINKS_CONV : conv ='
check_has "$fwd" 'let fwd_missing_links_th th = CONV_RULE FWD_MISSING_LINKS_CONV th;;'
check_has "$fwd" 'RULE_ASSUM_TAC fwd_missing_links_th'
check_has "$fwd" 'CONV_TAC FWD_MISSING_LINKS_CONV'
# Link 2: plain-number inequalities lifted; borrow equation and next borrow.
check_has "$fwd" 'let fwd_lift_num_ineq_th (th:thm) : thm option ='
check_has "$fwd" 'List.filter_map (fun (_,th) -> fwd_lift_num_ineq_th th) asl'
check_has "$fwd" 'let FWD_INT_VAL_WORD_SUB_ZERO_BORROW = prove'
check_has "$fwd" 'let FWD_REAL_VAL_WORD_SUB_ZERO_BORROW = prove'
check_has "$fwd" 'let FWD_INT_VAL_WORD_SUB_BORROW = prove'
check_has "$fwd" 'let FWD_VAL_WORD_SUB_ZERO_POS = prove'
check_has "$fwd" 'let fwd_word_sub_borrow_row x y ='
check_has "$fwd" 'let fwd_word_sub_rows atoms ='
check_has "$fwd" 'FWD_ALG_NORM_ASSUM_PROTECT'
check_has "$fwd" 'RULE_ASSUM_TAC FWD_ALG_NORM_ASSUM_PROTECT'
# Link 3: word_ushr high/low split and tight subword bounds.
check_has "$fwd" 'let fwd_word_ushr_closure seen0 atoms rows ='
check_has "$fwd" 'fwd_imp_inst bits FWD_VAL_DIVMOD_SUBWORD [x; k]'
check_has "$fwd" 'fwd_word_ushr_closure atoms_before_wo atoms rows'
check_has "$fwd" 'let fwd_tighten_subword_bounds atoms tbl ='
check_has "$fwd" 'fwd_tighten_subword_bounds atoms tbl_tight'
# Mask link lemma and real-input case filter.
check_has "$fwd" 'let FWD_VAL_AND_MASK_D = prove'
check_has "$fwd" 'let FWD_VAL_AND_MASK_D_SYM = prove'
check_has "$fwd" 'let fwd_case_real_fit ~(samples:int) ~(seed:int)'
check_has "$fwd" 'FWD_CASE_REAL_FILTER: case equations match no real run'
check_has "$fwd" 'fwd_case_real_fit ~samples:32 ~seed:1 rr bnds'
# Unchanged split limit and sampling bounds.
check_has "$fwd" 'let fwd_split_limit = 4;;'
check_has "$fwd" 'let fwd_wc_sim_min_valid = 16;;'
check_has "$fwd" 'let fwd_wc_sim_samples = 64;;'
check_has "$fwd" 'fwd_split_plan fwd_split_limit bad_atoms'
check_has "$fwd" 'FWD_SPLIT_LIMIT: refusing to split'

if [ "$src_fail" -ne 0 ]; then
  echo "FAIL: t11_151_1_missing_links_selftest (source assertions)" >&2
  exit 1
fi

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
  echo "FAIL: t11_151_1_missing_links_selftest (shared block differs between bridge files)" >&2
  diff -u "$shared_fwd" "$shared_cmul" | head -40 >&2
  exit 1
fi
if [ ! -s "$shared_fwd" ]; then
  echo "FAIL: t11_151_1_missing_links_selftest (empty shared block)" >&2
  exit 1
fi

for wanted in FWD_WORD_OR_ZERO_L FWD_MISSING_LINKS_CONV fwd_missing_links_th \
              fwd_lift_num_ineq_th FWD_INT_VAL_WORD_SUB_ZERO_BORROW \
              FWD_REAL_VAL_WORD_SUB_ZERO_BORROW FWD_INT_VAL_WORD_SUB_BORROW \
              FWD_VAL_WORD_SUB_ZERO_POS FWD_VAL_DIVMOD_SUBWORD \
              FWD_VAL_SUBWORD_HI FWD_VAL_AND_MASK_D FWD_VAL_AND_MASK_D_SYM \
              fwd_case_real_fit FWD_CSETM_MASK FWD_WORD_OR_MASK \
              FWD_BITVAL_INT_EQ_ONE fwd_split_limit; do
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
  cat tests/t11_151_1_missing_links_selftest_driver.ml
} > "$tmp/selftest.ml"

out="$tmp/out.txt"
if ! tools/cap.sh --timeout 500 "$CAP" -- \
    env LINE_EDITOR=env "$HOL/hol.sh" < "$tmp/selftest.ml" > "$out" 2>&1; then
  echo "FAIL: t11_151_1_missing_links_selftest (HOL Light exited non-zero)" >&2
  tail -80 "$out" >&2
  exit 1
fi
if grep -Eq '(^|[[:space:]])FAIL [a-z]' "$out"; then
  echo "FAIL: t11_151_1_missing_links_selftest (failing cases)" >&2
  grep -E '(^|[[:space:]])FAIL [a-z]' "$out" >&2
  tail -60 "$out" >&2
  exit 1
fi
if grep -Eq '(^|[[:space:]])(Error|Exception):' "$out"; then
  echo "FAIL: t11_151_1_missing_links_selftest (HOL error)" >&2
  grep -E '(^|[[:space:]])(Error|Exception):' "$out" >&2 | tail -20 >&2
  tail -60 "$out" >&2
  exit 1
fi
if ! grep -q 'T11_151_1_MISSING_LINKS_KERNEL checks=[0-9]* failures=0' "$out"; then
  echo "FAIL: t11_151_1_missing_links_selftest (no summary)" >&2
  tail -80 "$out" >&2
  exit 1
fi
grep 'T11_151_1_MISSING_LINKS_KERNEL checks=[0-9]* failures=0' "$out" | tail -1

checks=$(grep -o 'T11_151_1_MISSING_LINKS_KERNEL checks=[0-9]*' "$out" | tail -1 | sed 's/.*checks=//')
total=$((src_checks + checks))
echo "OK: t11_151_1_missing_links_selftest (source_checks=$src_checks kernel_checks=$checks total=$total failures=0)"
