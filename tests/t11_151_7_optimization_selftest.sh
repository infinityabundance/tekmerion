#!/usr/bin/env bash
# T11.151.7: structural and differential selftest for the generic
# construction-time optimisations added in T11.151.7:
#   - single-pass scaled linear-form sum (fwd_lf_sum_scaled);
#   - hypothesis-conclusion parse memo (fwd_cert_parse_concl);
#   - equality/interval meta caches, normalized-row cache, integer fast path
#     for pinned interval propagation, word-evaluator power-of-two cache and
#     lazy leaf compilation, probe-closure per-rows hash cache, hash-indexed
#     unit elimination and modular-reduction atom/bound lookup.
#
# Runs source-contract checks on the bridge file and a kernel session that
# loads the extracted FWD_CERT and FWD_WORD blocks and tests the helpers
# differentially.  No Python, no network; skips cleanly when the stamped
# HOL Light image is absent (.bench is not CI).
#
# Usage: tests/t11_151_7_optimization_selftest.sh  (exit 0 iff all pass)
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp3}"
CAP="${TEKMERION_SELFTEST_CAP:-2G}"
cd "$ROOT" || exit 1

if [ ! -x "$HOL/hol.sh" ]; then
  echo "SKIP: t11_151_7_optimization_selftest (no $HOL/hol.sh; .bench is not in CI)"
  exit 0
fi

fwd=tools/bridge_fwd_mont.ml
cmul=tools/bridge_cmul.ml
src_checks=0
src_fail=0
check_has() {
  local file="$1" needle="$2"
  src_checks=$((src_checks + 1))
  if ! grep -Fq -- "$needle" "$file"; then
    echo "FAIL source($file): missing: $needle" >&2
    src_fail=$((src_fail + 1))
  fi
}
check_absent_re() {
  local file="$1" pattern="$2" label="$3"
  src_checks=$((src_checks + 1))
  if grep -Eiq -- "$pattern" "$file"; then
    echo "FAIL source($file): $label matched" >&2
    grep -Ein -- "$pattern" "$file" | head -3 >&2
    src_fail=$((src_fail + 1))
  fi
}

check_has "$fwd" 'let fwd_lf_sum_scaled entries ='
check_has "$fwd" 'comb_orig := fwd_lf_sum_scaled (List.rev !orig_entries);'
check_has "$fwd" 'let fwd_cert_parse_cache_max = 4096;;'
check_has "$fwd" 'let fwd_cert_parse_concl tm ='
check_has "$fwd" 'let fwd_norm_cache_max = 1024;;'
check_has "$fwd" 'let fwd_wc_classify_assignment_fast find_idx atoms vals ~row_contrib'
check_has "$fwd" 'let fwd_wc_pow2 k ='
check_has "$fwd" 'if not (ws_is_word_leaf w) then'
check_has "$fwd" 'let fwd_narrow_propagate row_arr adj lo_arr hi_arr seed ='
check_has "$fwd" 'let fwd_narrow_propagate_int row_arr adj lo_arr hi_arr seed ='
check_has "$fwd" 'let fwd_narrow_int_cache_max = 8;;'
check_has "$fwd" 'let fwd_narrow_feasible_pins_generic forms bounds0 assignment ='
check_has "$fwd" 'let fwd_narrow_feasible_pins forms bounds0 assignment ='
check_has "$fwd" 'fwd_narrow_propagate_int row_int adj lo_arr hi_arr seed_rows'
check_has "$fwd" 'let fwd_probe_rows_cache_max = 8;;'
check_has "$fwd" 'let fwd_unit_elim_raw target rows free ='
check_has "$fwd" 'single_rows : (int, (term * Num.num * Num.num) list) Hashtbl.t'
check_has "$fwd" "let na' = Big_int.minus_big_int a' in"
check_has "$fwd" 'if not (fwd_cert_int_den_one values.(i)) then all_int := false done;'
check_has "$fwd" 'let lazy_words = 24 in'

# Shared WS block must remain byte-identical to bridge_cmul.ml.
shared_fwd="$(mktemp)"
shared_cmul="$(mktemp)"
tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp" "$shared_fwd" "$shared_cmul"; }
trap cleanup EXIT
awk '/BEGIN WS_SAMPLER_STANDALONE/{on=1} on{print} /END WS_SAMPLER_STANDALONE/{on=0}' \
  "$fwd" > "$shared_fwd"
awk '/BEGIN WS_SAMPLER_STANDALONE/{on=1} on{print} /END WS_SAMPLER_STANDALONE/{on=0}' \
  "$cmul" > "$shared_cmul"
src_checks=$((src_checks + 1))
if ! cmp -s "$shared_fwd" "$shared_cmul"; then
  echo "FAIL source: shared WS_SAMPLER block differs from tools/bridge_cmul.ml" >&2
  diff -u "$shared_fwd" "$shared_cmul" | head -30 >&2
  src_fail=$((src_fail + 1))
fi

# No Sys.time literal and no target/modulus/routine literal in the wc region.
awk '/^let fwd_wc_debug msg =/{on=1} /^let fwd_close_branch_tac_body : tactic/{on=0} on' \
  "$fwd" > "$tmp/wc_region.txt"
check_absent_re "$tmp/wc_region.txt" 'Sys\.time \(\)' 'Sys.time () in wc region'
check_absent_re "$tmp/wc_region.txt" \
  'p_384|p384|p_521|p521|tomont|carry_s|bignum_|25519|p256k1|sm2' \
  'target/modulus/routine literal in wc region'

# Generic extracted LP block must contain no target/modulus literal.
awk '/BEGIN FWD_LP_STANDALONE/{on=1; next} /END FWD_LP_STANDALONE/{on=0} on' \
  "$fwd" > "$tmp/fwd_lp.ml"
check_absent_re "$tmp/fwd_lp.ml" \
  'p_384|p384|p_521|p521|tomont|carry_s|bignum_|25519|p256k1|sm2' \
  'target/modulus literal in FWD_LP block'

# fwd_cert_int_plan contract slice tokens.
awk '/^let fwd_cert_int_plan /{on=1} /^let fwd_cert_interval_contradiction /{on=0} on' \
  "$fwd" > "$tmp/plan_slice.txt"
for tok in fwd_cert_int_row_limit fwd_cert_int_atom_limit \
           fwd_cert_int_fact_limit fwd_cert_int_round_limit \
           FWD_INT_PLAN_LIMIT Num.ceiling_num Num.floor_num; do
  src_checks=$((src_checks + 1))
  if ! grep -Fq -- "$tok" "$tmp/plan_slice.txt"; then
    echo "FAIL source: fwd_cert_int_plan contract slice missing $tok" >&2
    src_fail=$((src_fail + 1))
  fi
done

# No INT_ARITH_TAC in a lowercase top-level let binding after END FWD_CERT.
awk '
/^\(\* END FWD_CERT_STANDALONE \*\)/ {after=1; next}
after && /^let / { n=$2; sub(/[^A-Za-z0-9_].*/,"",n); active=(n ~ /^[a-z]/) }
after && active && /INT_ARITH_TAC/ { print NR": "$0 }
after && active && /;;[[:space:]]*$/ { active=0 }
' "$fwd" > "$tmp/bad_arith.txt"
src_checks=$((src_checks + 1))
if [ -s "$tmp/bad_arith.txt" ]; then
  echo "FAIL source: direct INT_ARITH_TAC in lowercase binding after END FWD_CERT_STANDALONE" >&2
  head -10 "$tmp/bad_arith.txt" >&2
  src_fail=$((src_fail + 1))
fi

if [ "$src_fail" -ne 0 ]; then
  echo "FAIL: t11_151_7_optimization_selftest (source assertions)" >&2
  exit 1
fi

awk '/BEGIN FWD_CERT_STANDALONE/{on=1; next} /END FWD_CERT_STANDALONE/{on=0} on' \
  "$fwd" > "$tmp/fwd_cert.ml"
awk '/BEGIN FWD_WORD_STANDALONE/{on=1; next} /END FWD_WORD_STANDALONE/{on=0} on' \
  "$fwd" > "$tmp/fwd_word.ml"
{
  echo 'needs "Library/words.ml";;'
  cat tests/bridge_fwd_cert_shim.ml
  cat "$tmp/fwd_cert.ml"
  cat "$tmp/fwd_word.ml"
  cat tests/t11_151_7_optimization_driver.ml
} > "$tmp/selftest.ml"

if ! tools/cap.sh --timeout 600 "$CAP" -- \
    env LINE_EDITOR=env "$HOL/hol.sh" < "$tmp/selftest.ml" > "$tmp/out.txt" 2>&1; then
  echo "FAIL: t11_151_7_optimization_selftest (HOL Light exited non-zero)" >&2
  tail -50 "$tmp/out.txt" >&2
  exit 1
fi
if ! grep -q 'T11_151_7_OPT_OK checks=[0-9]* failures=0' "$tmp/out.txt"; then
  echo "FAIL: t11_151_7_optimization_selftest (no successful T11_151_7_OPT_OK)" >&2
  tail -50 "$tmp/out.txt" >&2
  exit 1
fi
if grep -Eq '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt"; then
  echo "FAIL: t11_151_7_optimization_selftest (failing cases)" >&2
  grep -E '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt" >&2
  exit 1
fi
if grep -Eq '(^|[[:space:]])Error:' "$tmp/out.txt"; then
  echo "FAIL: t11_151_7_optimization_selftest (HOL Light reported an error)" >&2
  grep -E '(^|[[:space:]])Error:' "$tmp/out.txt" >&2
  exit 1
fi
summary=$(grep 'T11_151_7_OPT_OK checks=[0-9]* failures=0' "$tmp/out.txt" | tail -1)
echo "OK: t11_151_7_optimization_selftest ($summary source_checks=$src_checks)"
