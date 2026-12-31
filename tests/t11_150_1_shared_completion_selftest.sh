#!/usr/bin/env bash
# T11.150.1: verify shared exact completion of previously partial forward
# sampler assignments, independent validation/classification, invariant
# affine relationship recovery with exact rational provenance and kernel
# certification, rational-vs-integral distinction, free-variable
# non-assignment, deterministic fallback, measurement toggle and unchanged
# split limit.
#
# The blocks between BEGIN/END FWD_CERT_STANDALONE and BEGIN/END
# FWD_WORD_STANDALONE in tools/bridge_fwd_mont.ml are extracted verbatim
# (the latter contains the shared WS_SAMPLER_STANDALONE block), prepended
# with tests/bridge_fwd_cert_shim.ml, then followed by
# tests/t11_150_1_shared_completion_selftest_driver.ml.  The shared block is
# verified byte-identical in tools/bridge_cmul.ml.
#
# Skips cleanly when the stamped HOL Light image is absent (.bench is not CI).
#
# Usage: tests/t11_150_1_shared_completion_selftest.sh
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp3}"
CAP="${TEKMERION_SELFTEST_CAP:-4G}"
cd "$ROOT" || exit 1

if [ ! -x "$HOL/hol.sh" ]; then
  echo "SKIP: t11_150_1_shared_completion_selftest (no $HOL/hol.sh; .bench is not in CI)"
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

# Shared invariant relationship / measurement core in both bridge files.
for f in "$fwd" "$cmul"; do
  check_has "$f" 'BEGIN WS_SAMPLER_STANDALONE'
  check_has "$f" 'END WS_SAMPLER_STANDALONE'
  check_has "$f" 'let ws_affine_rref_core row_contrib vals ='
  check_has "$f" 'let ws_affine_relations atoms row_contrib eff_bounds vals'
  check_has "$f" 'let ws_affine_measure atoms row_contrib eff_bounds vals'
  check_has "$f" 'let ws_rref_partial_complete atoms row_contrib vals ='
  check_has "$f" 'let ws_primitive_relation coeffs rhs ='
done

# Production integration in the forward-Montgomery bridge.
check_has "$fwd" 'ws_rref_complete atom_arr row_contrib bnd vals'
check_has "$fwd" 'ws_rref_complete ~zero_free:true'
check_has "$fwd" '~rational:false ~seed with'
check_has "$fwd" 'match ws_classify_assignment atom_arr vf'
check_has "$fwd" 'sim completion rref=%d/%d concrete=%d integer=%d rational=%d'
check_has "$fwd" 'let fwd_wc_rel_max_pairs = 2048;;'
check_has "$fwd" 'let fwd_wc_rel_max_relations = 128;;'
check_has "$fwd" 'let fwd_wc_measure_enabled () ='
check_has "$fwd" 'TEKMERION_FWD_WC_MEASURE'
check_has "$fwd" 'let fwd_wc_certify_relation rows_arr tbl atom_arr find_idx vals fixed_info rel ='
check_has "$fwd" 'let fwd_wc_affine_relation_rows rows tbl atom_list'
check_has "$fwd" 'let fwd_wc_affine_measure_rows rows tbl atom_list'
check_has "$fwd" 'fwd_wc_affine_relation_rows !work_rows !local_tbl rel_atoms'
check_has "$fwd" 'add_sim_row th "wc_relation"'
check_has "$fwd" 'FWD_WC_MEASURE label=%s ok=%b inconsistent=%b unresolved=%d rows=%d rank=%d nullity=%d components=%d sizes=[%s] relevant_components=%d relevant_sizes=[%s] rational_only=%d relations=%d'
check_has "$fwd" 'FWD_WC_RELATION_PROVENANCE'
# Strict-mode / split limit / sampling bounds unchanged.
check_has "$fwd" 'let fwd_split_limit = 4;;'
check_has "$fwd" 'let fwd_wc_sim_min_valid = 16;;'
check_has "$fwd" 'let fwd_wc_sim_samples = 64;;'
check_has "$fwd" 'fwd_split_plan fwd_split_limit bad_atoms'
check_has "$fwd" 'FWD_SPLIT_LIMIT: refusing to split'

if [ "$src_fail" -ne 0 ]; then
  echo "FAIL: t11_150_1_shared_completion_selftest (source assertions)" >&2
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
  echo "FAIL: t11_150_1_shared_completion_selftest (shared block differs between bridge files)" >&2
  diff -u "$shared_fwd" "$shared_cmul" | head -40 >&2
  exit 1
fi
if [ ! -s "$shared_fwd" ]; then
  echo "FAIL: t11_150_1_shared_completion_selftest (empty shared block)" >&2
  exit 1
fi

for wanted in ws_rref_complete ws_rref_partial_complete ws_classify_assignment \
              ws_affine_relations ws_affine_measure ws_primitive_relation \
              fwd_wc_affine_relation_rows fwd_wc_certify_relation \
              fwd_wc_measure_print fwd_split_limit; do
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
  cat tests/t11_150_1_shared_completion_selftest_driver.ml
} > "$tmp/selftest.ml"

run_one() {
  local label="$1"; shift
  local out="$tmp/out_$label.txt"
  if ! tools/cap.sh --timeout 500 "$CAP" -- \
      env LINE_EDITOR=env "$@" "$HOL/hol.sh" < "$tmp/selftest.ml" > "$out" 2>&1; then
    echo "FAIL: t11_150_1_shared_completion_selftest ($label HOL Light exited non-zero)" >&2
    tail -80 "$out" >&2
    exit 1
  fi
  if grep -Eq '(^|[[:space:]])FAIL [a-z]' "$out"; then
    echo "FAIL: t11_150_1_shared_completion_selftest ($label failing cases)" >&2
    grep -E '(^|[[:space:]])FAIL [a-z]' "$out" >&2
    tail -60 "$out" >&2
    exit 1
  fi
  if grep -Eq '(^|[[:space:]])(Error|Exception):' "$out"; then
    echo "FAIL: t11_150_1_shared_completion_selftest ($label HOL error)" >&2
    grep -E '(^|[[:space:]])(Error|Exception):' "$out" >&2 | tail -20 >&2
    tail -60 "$out" >&2
    exit 1
  fi
  if ! grep -q 'T11_150_1_COMPLETION_KERNEL checks=[0-9]* failures=0' "$out"; then
    echo "FAIL: t11_150_1_shared_completion_selftest ($label no summary)" >&2
    tail -80 "$out" >&2
    exit 1
  fi
  grep -o 'T11_150_1_MEASURE .*' "$out" > "$tmp/measure_$label.txt" || true
  grep 'T11_150_1_COMPLETION_KERNEL checks=[0-9]* failures=0' "$out" | tail -1
}

line_on=$(run_one on TEKMERION_FWD_WC_MEASURE=1 TEKMERION_FWD_STATS=1) || exit 1
line_off=$(run_one off) || exit 1

if ! grep -q 'FWD_WC_MEASURE label=selftest ' "$tmp/out_on.txt"; then
  echo "FAIL: t11_150_1_shared_completion_selftest (measure toggle on did not print)" >&2
  exit 1
fi
if grep -q 'FWD_WC_MEASURE label=selftest ' "$tmp/out_off.txt"; then
  echo "FAIL: t11_150_1_shared_completion_selftest (measure toggle off printed)" >&2
  exit 1
fi
if ! cmp -s "$tmp/measure_on.txt" "$tmp/measure_off.txt"; then
  echo "FAIL: t11_150_1_shared_completion_selftest (measurement lines not deterministic across toggles)" >&2
  diff -u "$tmp/measure_on.txt" "$tmp/measure_off.txt" | head -20 >&2
  exit 1
fi
if [ ! -s "$tmp/measure_on.txt" ]; then
  echo "FAIL: t11_150_1_shared_completion_selftest (no deterministic measure line)" >&2
  exit 1
fi

checks=$(printf '%s\n' "$line_on" "$line_off" | \
  sed -n 's/.*checks=\([0-9]*\).*/\1/p' | awk '{s+=$1} END{print s}')

total=$((src_checks + checks))
echo "OK: t11_150_1_shared_completion_selftest (#   T11_150_1_COMPLETION_OK checks=$total failures=0 #   source_checks=$src_checks kernel_checks=$checks)"
