#!/usr/bin/env bash
# T11.152.1: verify bound-aware integral completion in the shared
# ws_rref_complete solver and its cached forward-Montgomery mirror
# fwd_wc_rref_complete_pair.
#
# The blocks between BEGIN/END FWD_CERT_STANDALONE and BEGIN/END
# FWD_WORD_STANDALONE in tools/bridge_fwd_mont.ml are extracted verbatim
# (the latter contains the shared WS_SAMPLER_STANDALONE block and the
# production hook assignment), together with the cached completion mirror
# fwd_wc_rref_build_entry / fwd_wc_rref_complete_pair, prepended with
# tests/bridge_fwd_cert_shim.ml, then followed by
# tests/t11_152_1_bound_aware_completion_driver.ml.  The shared block is
# verified byte-identical in tools/bridge_cmul.ml and the cmul hook
# assignment is verified at source level.
#
# Skips cleanly when the stamped HOL Light image is absent (.bench is not CI).
#
# Usage: tests/t11_152_1_bound_aware_completion_selftest.sh
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp3}"
CAP="${TEKMERION_SELFTEST_CAP:-4G}"
cd "$ROOT" || exit 1

if [ ! -x "$HOL/hol.sh" ]; then
  echo "SKIP: t11_152_1_bound_aware_completion_selftest (no $HOL/hol.sh; .bench is not in CI)"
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
check_absent_re() {
  local file="$1" pattern="$2" label="$3"
  src_checks=$((src_checks + 1))
  if grep -Eiq "$pattern" "$file"; then
    echo "FAIL source($file): $label matched: $(grep -Ein "$pattern" "$file" | head -3)" >&2
    src_fail=$((src_fail + 1))
  fi
}

# Shared bound-aware completion contract in both bridge files.
for f in "$fwd" "$cmul"; do
  check_has "$f" 'BEGIN WS_SAMPLER_STANDALONE'
  check_has "$f" 'END WS_SAMPLER_STANDALONE'
  check_has "$f" 'let ws_feasible_fallback matrix rhs ncols ='
  check_has "$f" 'let ws_feasible_hook = ref ws_feasible_fallback;;'
  check_has "$f" 'let ws_rref_lp_max_free = 24;;'
  check_has "$f" 'let ws_rref_lp_max_unresolved = 96;;'
  check_has "$f" 'let ws_rref_lp_max_rows = 192;;'
  check_has "$f" 'let ws_rref_lp_max_cols = 384;;'
  check_has "$f" 'let ws_rref_int_candidate_cap = 64;;'
  check_has "$f" 'let ws_rref_bnb_node_cap = 64;;'
  check_has "$f" 'let ws_row_reduce_columns a T ='
  check_has "$f" 'let ws_rref_validate eff_bounds vals ~rational ~natoms ='
  check_has "$f" 'let ws_lp_solve nvars constraints ='
  check_has "$f" 'let ws_affine_constraints nvars ncons eff_bounds us_arr base coeff ='
  check_has "$f" 'let ws_rref_int_candidates qrat ='
  check_has "$f" 'let ws_rref_bound_repair eff_bounds vals us_arr coeff rhs pivots piv'
  check_has "$f" 'let ws_rref_complete ?(zero_free = false) atoms row_contrib eff_bounds vals ~rational ~seed ='
  check_has "$f" 'ws_rref_bound_repair eff_bounds vals us_arr coeff rhs'
  check_has "$f" 'ws_feasible_hook := (fun matrix rhs ncols ->'
  check_has "$f" 'reject_lp_cap'
  check_has "$f" 'reject_lp_solver'
  check_has "$f" 'reject_int_cap'
  check_has "$f" 'reject_nonint'
  check_has "$f" 'reject_bounds'
done

# Bridge-specific hook wrappers use each bridge's existing exact simplex.
src_checks=$((src_checks + 1))
if ! awk '/let \(\) = ws_feasible_hook :=/{on=1} on{print; n++; if(n>=8) exit}' \
    "$fwd" | grep -Fq 'fwd_cert_lp_feasible_fast matrix rhs ncols'; then
  echo "FAIL source($fwd): fwd hook wrapper does not use fwd_cert_lp_feasible_fast" >&2
  src_fail=$((src_fail + 1))
fi
src_checks=$((src_checks + 1))
if ! awk '/let \(\) = ws_feasible_hook :=/{on=1} on{print; n++; if(n>=8) exit}' \
    "$cmul" | grep -Fq 'cmr_cert_lp_feasible matrix rhs ncols'; then
  echo "FAIL source($cmul): cmul hook wrapper does not use cmr_cert_lp_feasible" >&2
  src_fail=$((src_fail + 1))
fi

# Cached forward-Montgomery mirror reuses the shared bound-aware helper.
check_has "$fwd" 'let fwd_wc_rref_complete_pair cache atoms row_contrib eff_bounds vals'
check_has "$fwd" 'ws_rref_bound_repair eff_bounds vals entry_us entry_coeff rr'
check_has "$fwd" 'entry_pivots entry_piv ~rational ~natoms'
check_has "$fwd" 'Hashtbl.length cache < 16'

# Existing completion call sites and contracts are preserved.
check_has "$fwd" 'ws_rref_complete atom_arr row_contrib bnd vals'
check_has "$fwd" 'ws_rref_complete ~zero_free:true'
check_has "$fwd" 'fwd_wc_rref_complete_pair rref_cache atom_arr'
check_has "$cmul" 'ws_rref_complete atoms row_contrib eff_bounds vals'
check_has "$fwd" 'let fwd_split_limit = 4;;'
check_has "$fwd" 'let fwd_cert_int_row_limit = 1024;;'
check_has "$fwd" 'let fwd_cert_int_atom_limit = 1024;;'
check_has "$fwd" 'let fwd_cert_int_fact_limit = 4096;;'
check_has "$fwd" 'let fwd_cert_int_round_limit = 100;;'
check_has "$fwd" 'FWD_INT_PLAN_LIMIT'
check_has "$fwd" 'let fwd_cert_int_plan rows bounds target pin ='
src_checks=$((src_checks + 1))
if [ "$(grep -c '^let fwd_cert_int_plan ' "$fwd")" -ne 1 ]; then
  echo "FAIL source($fwd): fwd_cert_int_plan is not a single definition" >&2
  src_fail=$((src_fail + 1))
fi

# Generic new code: no target/modulus/atom literals or timing/randomness in
# the shared block or the wc region.
if [ "$src_fail" -ne 0 ]; then
  echo "FAIL: t11_152_1_bound_aware_completion_selftest (source assertions)" >&2
  exit 1
fi

tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

block="$tmp/fwd_cert.ml"
word_block="$tmp/fwd_word.ml"
wc_block="$tmp/fwd_wc_rref.ml"
awk '/BEGIN FWD_CERT_STANDALONE/{on=1; next} /END FWD_CERT_STANDALONE/{on=0} on' \
  "$fwd" > "$block"
awk '/BEGIN FWD_WORD_STANDALONE/{on=1; next} /END FWD_WORD_STANDALONE/{on=0} on' \
  "$fwd" > "$word_block"
awk '/^let fwd_wc_rref_build_entry /{on=1} /^let fwd_wc_classify_assignment_fast /{on=0} on' \
  "$fwd" > "$wc_block"

shared_fwd="$tmp/shared_fwd.ml"
shared_cmul="$tmp/shared_cmul.ml"
awk '/BEGIN WS_SAMPLER_STANDALONE/{on=1} on{print} /END WS_SAMPLER_STANDALONE/{on=0}' \
  "$fwd" > "$shared_fwd"
awk '/BEGIN WS_SAMPLER_STANDALONE/{on=1} on{print} /END WS_SAMPLER_STANDALONE/{on=0}' \
  "$cmul" > "$shared_cmul"
if ! cmp -s "$shared_fwd" "$shared_cmul"; then
  echo "FAIL: t11_152_1_bound_aware_completion_selftest (shared block differs between bridge files)" >&2
  diff -u "$shared_fwd" "$shared_cmul" | head -40 >&2
  exit 1
fi
if [ ! -s "$shared_fwd" ]; then
  echo "FAIL: t11_152_1_bound_aware_completion_selftest (empty shared block)" >&2
  exit 1
fi
src_checks=$((src_checks + 1))

check_absent_re "$shared_fwd" 'Sys\.time|Sys\.random|Random\.self_init' \
  'timing/unguarded randomness in shared block'
check_absent_re "$shared_fwd" 'INT_ARITH_TAC' \
  'INT_ARITH_TAC in shared block'
check_absent_re "$shared_fwd" 'p_384|p384|p_521|p521|tomont|carry_s|bignum_|25519|p256k1|sm2' \
  'target/modulus literal in shared block'
if [ "$src_fail" -ne 0 ]; then
  echo "FAIL: t11_152_1_bound_aware_completion_selftest (shared block source assertions)" >&2
  exit 1
fi

# The wc region mirror must remain timing-free and generic.
src_checks=$((src_checks + 1))
wc_region="$tmp/wc_region.txt"
awk '/^let fwd_wc_debug msg =/{on=1} /^let fwd_close_branch_tac_body : tactic/{on=0} on' \
  "$fwd" > "$wc_region"
if grep -Fq 'Sys.time ()' "$wc_region"; then
  echo "FAIL: t11_152_1_bound_aware_completion_selftest (Sys.time () in wc region)" >&2
  src_fail=$((src_fail + 1))
fi
check_absent_re "$wc_region" 'p_384|p_521|bignum_|tomont|carry_s' \
  'target/modulus literal in wc region'
if [ "$src_fail" -ne 0 ]; then
  echo "FAIL: t11_152_1_bound_aware_completion_selftest (wc region source assertions)" >&2
  exit 1
fi

for wanted in ws_rref_complete ws_rref_bound_repair ws_feasible_hook \
              ws_rref_lp_max_free ws_row_reduce_columns ws_rref_int_candidates \
              fwd_cert_lp_feasible_fast fwd_wc_rref_complete_pair \
              fwd_wc_rref_build_entry fwd_split_limit; do
  if ! grep -q "$wanted" "$word_block" "$block" "$wc_block"; then
    echo "FAIL: $wanted not found in the extracted standalone blocks" >&2
    exit 1
  fi
done

{
  echo 'needs "Library/words.ml";;'
  cat tests/bridge_fwd_cert_shim.ml
  cat "$block"
  cat "$word_block"
  cat "$wc_block"
  cat tests/t11_152_1_bound_aware_completion_driver.ml
  echo 'exit 0;;'
} > "$tmp/selftest.ml"

out="$tmp/out.txt"
if ! tools/cap.sh --timeout 500 "$CAP" -- \
    env LINE_EDITOR=env "$HOL/hol.sh" < "$tmp/selftest.ml" > "$out" 2>&1; then
  echo "FAIL: t11_152_1_bound_aware_completion_selftest (HOL Light exited non-zero)" >&2
  tail -80 "$out" >&2
  exit 1
fi
if grep -Eq '(^|[[:space:]])FAIL [a-z]' "$out"; then
  echo "FAIL: t11_152_1_bound_aware_completion_selftest (failing cases)" >&2
  grep -E '(^|[[:space:]])FAIL [a-z]' "$out" >&2
  tail -60 "$out" >&2
  exit 1
fi
if grep -Eq '(^|[[:space:]])(Error|Exception):' "$out"; then
  echo "FAIL: t11_152_1_bound_aware_completion_selftest (HOL error)" >&2
  grep -E '(^|[[:space:]])(Error|Exception):' "$out" >&2 | tail -20 >&2
  tail -60 "$out" >&2
  exit 1
fi
if grep -Eq 'Parse error|Unbound value' "$out"; then
  echo "FAIL: t11_152_1_bound_aware_completion_selftest (parse/unbound error)" >&2
  grep -E 'Parse error|Unbound value' "$out" >&2 | tail -20 >&2
  tail -60 "$out" >&2
  exit 1
fi
if ! grep -q 'T11_152_1_BOUND_KERNEL checks=[0-9]* failures=0' "$out"; then
  echo "FAIL: t11_152_1_bound_aware_completion_selftest (no summary)" >&2
  tail -80 "$out" >&2
  exit 1
fi

summary=$(grep 'T11_152_1_BOUND_KERNEL checks=[0-9]* failures=0' "$out" | tail -1)
checks=$(printf '%s\n' "$summary" | sed -n 's/.*checks=\([0-9]*\).*/\1/p')
total=$((src_checks + checks))
echo "OK: t11_152_1_bound_aware_completion_selftest ($summary source_checks=$src_checks total_checks=$total)"
