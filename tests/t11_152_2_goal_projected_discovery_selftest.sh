#!/usr/bin/env bash
# T11.152.2: verify generic goal-projected affine analysis and projected
# relation recovery in the shared WS_SAMPLER_STANDALONE block and its
# forward-Montgomery production wiring/measurement.
#
# The blocks between BEGIN/END FWD_CERT_STANDALONE and BEGIN/END
# FWD_WORD_STANDALONE in tools/bridge_fwd_mont.ml are extracted verbatim
# (the latter contains the shared WS_SAMPLER_STANDALONE block), prepended
# with tests/bridge_fwd_cert_shim.ml, then followed by
# tests/t11_152_2_goal_projected_discovery_driver.ml.  The shared block is
# verified byte-identical in tools/bridge_cmul.ml and the new source tokens
# and contracts are verified at source level.
#
# Skips cleanly when the stamped HOL Light image is absent (.bench is not CI).
#
# Usage: tests/t11_152_2_goal_projected_discovery_selftest.sh
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp3}"
CAP="${TEKMERION_SELFTEST_CAP:-4G}"
cd "$ROOT" || exit 1

if [ ! -x "$HOL/hol.sh" ]; then
  echo "SKIP: t11_152_2_goal_projected_discovery_selftest (no $HOL/hol.sh; .bench is not in CI)"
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

# Shared projected analysis contract in both bridge files.
for f in "$fwd" "$cmul"; do
  check_has "$f" 'BEGIN WS_SAMPLER_STANDALONE'
  check_has "$f" 'END WS_SAMPLER_STANDALONE'
  check_has "$f" 'let ws_proj_max_relevant = 256;;'
  check_has "$f" 'let ws_proj_max_free = 256;;'
  check_has "$f" 'let ws_proj_max_rows = 512;;'
  check_has "$f" 'let ws_proj_max_cols = 512;;'
  check_has "$f" 'let ws_proj_max_pairs = 4096;;'
  check_has "$f" 'let ws_proj_max_relations = 256;;'
  check_has "$f" 'let ws_proj_max_modular = 128;;'
  check_has "$f" 'let ws_proj_witness_cap = 8;;'
  check_has "$f" 'let ws_proj_dense_rref rows ncols ='
  check_has "$f" 'let ws_proj_dense_rank rows ncols ='
  check_has "$f" 'let ws_proj_dense_nullspace rows ncols ='
  check_has "$f" 'let ws_affine_membership pivots crows rrows prows v0 ='
  check_has "$f" 'let ws_affine_proj_data row_contrib vals relevant_atom_indices ='
  check_has "$f" 'let ws_affine_projection atoms row_contrib eff_bounds vals'
  check_has "$f" '~relevant ~max_pairs ~max_relations ='
done

# Existing shared completion/relation contracts preserved.
for f in "$fwd" "$cmul"; do
  check_has "$f" 'let ws_affine_rref_core row_contrib vals ='
  check_has "$f" 'let ws_affine_relations atoms row_contrib eff_bounds vals'
  check_has "$f" 'let ws_affine_measure atoms row_contrib eff_bounds vals'
  check_has "$f" 'let ws_primitive_relation coeffs rhs ='
  check_has "$f" 'let ws_rref_complete ?(zero_free = false) atoms row_contrib eff_bounds vals ~rational ~seed ='
  check_has "$f" 'let ws_rref_bound_repair eff_bounds vals us_arr coeff rhs pivots piv'
  check_has "$f" 'let ws_feasible_hook = ref ws_feasible_fallback;;'
done

# Forward-Montgomery production wiring and measurement companion.
check_has "$fwd" 'let fwd_wc_projection_analyze rows tbl atom_list'
check_has "$fwd" 'let fwd_wc_projection_print label proj ='
check_has "$fwd" 'let fwd_wc_affine_projection_rows rows tbl atom_list'
check_has "$fwd" 'FWD_WC_PROJECT label=%s ok=%b inconsistent=%b cap=%s'
check_has "$fwd" 'ws_affine_projection atom_arr row_contrib eff_bounds vals'
check_has "$fwd" 'fwd_wc_affine_projection_rows !work_rows !local_tbl rel_atoms'
check_has "$fwd" 'let fwd_wc_certify_relation rows_arr tbl atom_arr find_idx vals fixed_info rel ='
check_has "$fwd" 'let fwd_wc_affine_relation_rows rows tbl atom_list'
check_has "$fwd" 'add_sim_row th "wc_relation"'
check_has "$fwd" 'let fwd_wc_measure_print label stats ='
check_has "$fwd" 'FWD_WC_MEASURE label=%s ok=%b inconsistent=%b unresolved=%d rows=%d rank=%d nullity=%d components=%d sizes=[%s] relevant_components=%d relevant_sizes=[%s] rational_only=%d relations=%d'
check_has "$fwd" 'let fwd_split_limit = 4;;'

if [ "$src_fail" -ne 0 ]; then
  echo "FAIL: t11_152_2_goal_projected_discovery_selftest (source assertions)" >&2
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
  echo "FAIL: t11_152_2_goal_projected_discovery_selftest (shared block differs between bridge files)" >&2
  diff -u "$shared_fwd" "$shared_cmul" | head -40 >&2
  exit 1
fi
if [ ! -s "$shared_fwd" ]; then
  echo "FAIL: t11_152_2_goal_projected_discovery_selftest (empty shared block)" >&2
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
  echo "FAIL: t11_152_2_goal_projected_discovery_selftest (shared block source assertions)" >&2
  exit 1
fi

# The wc region mirror must remain timing-free and generic.
src_checks=$((src_checks + 1))
wc_region="$tmp/wc_region.txt"
awk '/^let fwd_wc_debug msg =/{on=1} /^let fwd_close_branch_tac_body : tactic/{on=0} on' \
  "$fwd" > "$wc_region"
if grep -Fq 'Sys.time ()' "$wc_region"; then
  echo "FAIL: t11_152_2_goal_projected_discovery_selftest (Sys.time () in wc region)" >&2
  src_fail=$((src_fail + 1))
fi
check_absent_re "$wc_region" 'p_384|p_521|bignum_|tomont|carry_s' \
  'target/modulus literal in wc region'

# No lowercase int_arith_tac after END FWD_CERT_STANDALONE.
src_checks=$((src_checks + 1))
after_cert="$tmp/after_cert.txt"
awk '/END FWD_CERT_STANDALONE/{on=1; next} on{print}' "$fwd" > "$after_cert"
if grep -Fq 'int_arith_tac' "$after_cert"; then
  echo "FAIL: t11_152_2_goal_projected_discovery_selftest (lowercase int_arith_tac after END FWD_CERT_STANDALONE)" >&2
  src_fail=$((src_fail + 1))
fi
if [ "$src_fail" -ne 0 ]; then
  echo "FAIL: t11_152_2_goal_projected_discovery_selftest (wc region source assertions)" >&2
  exit 1
fi

for wanted in ws_proj_dense_rank ws_proj_dense_nullspace ws_affine_membership \
              ws_affine_proj_data ws_affine_projection ws_proj_max_relevant \
              fwd_wc_projection_analyze fwd_wc_projection_print \
              fwd_wc_affine_projection_rows fwd_wc_affine_relation_rows \
              fwd_wc_certify_relation fwd_split_limit; do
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
  cat tests/t11_152_2_goal_projected_discovery_driver.ml
  echo 'exit 0;;'
} > "$tmp/selftest.ml"

out="$tmp/out.txt"
if ! tools/cap.sh --timeout 500 "$CAP" -- \
    env LINE_EDITOR=env TEKMERION_FWD_WC_MEASURE=1 "$HOL/hol.sh" \
    < "$tmp/selftest.ml" > "$out" 2>&1; then
  echo "FAIL: t11_152_2_goal_projected_discovery_selftest (HOL Light exited non-zero)" >&2
  tail -80 "$out" >&2
  exit 1
fi
if grep -Eq '(^|[[:space:]])FAIL [a-z]' "$out"; then
  echo "FAIL: t11_152_2_goal_projected_discovery_selftest (failing cases)" >&2
  grep -E '(^|[[:space:]])FAIL [a-z]' "$out" >&2
  tail -60 "$out" >&2
  exit 1
fi
if grep -Eq '(^|[[:space:]])(Error|Exception):' "$out"; then
  echo "FAIL: t11_152_2_goal_projected_discovery_selftest (HOL error)" >&2
  grep -E '(^|[[:space:]])(Error|Exception):' "$out" >&2 | tail -20 >&2
  tail -60 "$out" >&2
  exit 1
fi
if grep -Eq 'Parse error|Unbound value' "$out"; then
  echo "FAIL: t11_152_2_goal_projected_discovery_selftest (parse/unbound error)" >&2
  grep -E 'Parse error|Unbound value' "$out" >&2 | tail -20 >&2
  tail -60 "$out" >&2
  exit 1
fi
if ! grep -q 'T11_152_2_GOAL_PROJECTED_KERNEL checks=[0-9]* failures=0' "$out"; then
  echo "FAIL: t11_152_2_goal_projected_discovery_selftest (no summary)" >&2
  tail -80 "$out" >&2
  exit 1
fi
if ! grep -q 'FWD_WC_PROJECT label=selftest ' "$out"; then
  echo "FAIL: t11_152_2_goal_projected_discovery_selftest (no FWD_WC_PROJECT selftest line)" >&2
  tail -80 "$out" >&2
  exit 1
fi
if ! grep -q 'FWD_WC_MEASURE label=selftest ' "$out"; then
  echo "FAIL: t11_152_2_goal_projected_discovery_selftest (no FWD_WC_MEASURE selftest line)" >&2
  tail -80 "$out" >&2
  exit 1
fi

summary=$(grep 'T11_152_2_GOAL_PROJECTED_KERNEL checks=[0-9]* failures=0' "$out" | tail -1)
checks=$(printf '%s\n' "$summary" | sed -n 's/.*checks=\([0-9]*\).*/\1/p')
total=$((src_checks + checks))
echo "OK: t11_152_2_goal_projected_discovery_selftest ($summary source_checks=$src_checks total_checks=$total)"
