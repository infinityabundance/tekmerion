#!/usr/bin/env bash
# T11.147.2: verify the shared deterministic semantic sampler, exact
# mixed-width / word_join evaluation, assignment classification and
# witness-directed quotient candidate-strategy filtering in the real HOL Light
# kernel.
#
# The block between BEGIN/END CMR_QUOT_STANDALONE in tools/bridge_cmul.ml
# (including the verbatim shared WS_SAMPLER_STANDALONE block) is extracted
# and prepended with tests/bridge_cmul_cert_shim.ml, then followed by
# tests/t11_147_2_witness_filtering_selftest_driver.ml.  The shell also
# verifies that the shared block is byte-identical in
# tools/bridge_fwd_mont.ml and checks the production wiring tokens.  The
# driver runs twice (default witness filter on, and TEKMERION_CMR_WITNESS=off).
#
# Skips cleanly when the stamped HOL Light image is absent (.bench is not CI).
#
# Usage: tests/t11_147_2_witness_filtering_selftest.sh
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp3}"
CAP="${TEKMERION_SELFTEST_CAP:-4G}"
cd "$ROOT" || exit 1

if [ ! -x "$HOL/hol.sh" ]; then
  echo "SKIP: t11_147_2_witness_filtering_selftest (no $HOL/hol.sh; .bench is not in CI)"
  exit 0
fi

cmul=tools/bridge_cmul.ml
fwd=tools/bridge_fwd_mont.ml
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
check_absent() {
  local file="$1" needle="$2"
  src_checks=$((src_checks + 1))
  if grep -Fq "$needle" "$file"; then
    echo "FAIL source($file): unexpected: $needle" >&2
    src_fail=$((src_fail + 1))
  fi
}

# Shared block in both files.
for f in "$cmul" "$fwd"; do
  check_has "$f" 'BEGIN WS_SAMPLER_STANDALONE'
  check_has "$f" 'END WS_SAMPLER_STANDALONE'
  check_has "$f" 'let ws_eval_env lookup ='
  check_has "$f" 'Comb(Comb(Const("word_join",_),h),l)'
  check_has "$f" 'let ws_classify_assignment atoms vals'
  check_has "$f" 'let ws_sample_batch'
done
# cmul witness-directed filtering wiring and toggle.
check_has "$cmul" 'TEKMERION_CMR_WITNESS'
check_has "$cmul" 'let cmr_q_witness_enabled ='
check_has "$cmul" 'let cmr_q_witness_filter pnum d_form candidates'
check_has "$cmul" 'let cmr_q_witness_build pnum d_form candidates rows extra_facts tbl'
check_has "$cmul" 'let witness_batch, witness_refuted ='
check_has "$cmul" 'let refuted_pairs = List.filter'
check_has "$cmul" '| None -> scan_plan refuted_pairs'
check_has "$cmul" '"WITNESS enabled=%s samples_valid=%d'
check_has "$cmul" '"WITNESS_RESULT close=%s deferred_total=%d deferred_attempted=%d"'
# fwd_mont exact evaluation and word_join wiring.
check_has "$fwd" 'nm = "word_join"'
check_has "$fwd" 'ws_eval_num_lookup lookup (ws_val_term_of_word w)'
check_has "$fwd" 'ws_gen_word_value ~seed ~j ~bits ~st'
check_absent "$fwd" 'bits > 0 && bits <= 64'

if [ "$src_fail" -ne 0 ]; then
  echo "FAIL: t11_147_2_witness_filtering_selftest (source assertions)" >&2
  exit 1
fi

tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

block="$tmp/cmr_quot.ml"
awk '/BEGIN CMR_QUOT_STANDALONE/{on=1; next} /END CMR_QUOT_STANDALONE/{on=0} on' \
  "$cmul" > "$block"
shared_cmul="$tmp/shared_cmul.ml"
shared_fwd="$tmp/shared_fwd.ml"
awk '/BEGIN WS_SAMPLER_STANDALONE/{on=1} on{print} /END WS_SAMPLER_STANDALONE/{on=0}' \
  "$cmul" > "$shared_cmul"
awk '/BEGIN WS_SAMPLER_STANDALONE/{on=1} on{print} /END WS_SAMPLER_STANDALONE/{on=0}' \
  "$fwd" > "$shared_fwd"
if ! cmp -s "$shared_cmul" "$shared_fwd"; then
  echo "FAIL: t11_147_2_witness_filtering_selftest (shared block differs between bridge files)" >&2
  diff -u "$shared_cmul" "$shared_fwd" | head -40 >&2
  exit 1
fi
if [ ! -s "$shared_cmul" ]; then
  echo "FAIL: t11_147_2_witness_filtering_selftest (empty shared block)" >&2
  exit 1
fi

for wanted in ws_sample_batch ws_classify_assignment ws_eval_env \
              cmr_q_witness_filter \
              cmr_q_witness_enabled cmr_q_strategy_envelope; do
  if ! grep -q "$wanted" "$block"; then
    echo "FAIL: $wanted not found in the extracted quotient block" >&2
    exit 1
  fi
done

{
  echo 'needs "Library/words.ml";;'
  cat tests/bridge_cmul_cert_shim.ml
  cat "$block"
  cat tests/t11_147_2_witness_filtering_selftest_driver.ml
} > "$tmp/selftest.ml"

run_one() {
  local label="$1"; shift
  local out="$tmp/out_$label.txt"
  if ! tools/cap.sh --timeout 400 "$CAP" -- \
      env LINE_EDITOR=env "$@" "$HOL/hol.sh" < "$tmp/selftest.ml" > "$out" 2>&1; then
    echo "FAIL: t11_147_2_witness_filtering_selftest ($label HOL Light exited non-zero)" >&2
    tail -60 "$out" >&2
    exit 1
  fi
  if grep -Eq '(^|[[:space:]])FAIL [a-z]' "$out"; then
    echo "FAIL: t11_147_2_witness_filtering_selftest ($label failing cases)" >&2
    grep -E '(^|[[:space:]])FAIL [a-z]' "$out" >&2
    tail -40 "$out" >&2
    exit 1
  fi
  if grep -Eq '(^|[[:space:]])(Error|Exception):' "$out"; then
    echo "FAIL: t11_147_2_witness_filtering_selftest ($label HOL error)" >&2
    tail -80 "$out" >&2
    exit 1
  fi
  if ! grep -q 'T11_147_2_WITNESS_KERNEL checks=[0-9]* failures=0' "$out"; then
    echo "FAIL: t11_147_2_witness_filtering_selftest ($label no summary)" >&2
    tail -60 "$out" >&2
    exit 1
  fi
  grep -E 'T11_147_2_(MEASURE|CASE)' "$out" || true
  grep 'T11_147_2_WITNESS_KERNEL checks=[0-9]* failures=0' "$out" | tail -1
}

line_on=$(run_one on) || exit 1
line_off=$(run_one off TEKMERION_CMR_WITNESS=off T11_147_2_EXPECT_WITNESS_OFF=1) || exit 1
checks=$(printf '%s\n' "$line_on" "$line_off" | \
  sed -n 's/.*checks=\([0-9]*\).*/\1/p' | awk '{s+=$1} END{print s}')

total=$((src_checks + checks))
echo "OK: t11_147_2_witness_filtering_selftest (#   T11_147_2_WITNESS_OK checks=$total failures=0 #   source_checks=$src_checks kernel_checks=$checks)"
