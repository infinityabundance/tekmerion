#!/usr/bin/env bash
# T11.152.3: verify the evidence-gated witness classification contract in the
# shared WS_SAMPLER_STANDALONE block and its cached forward-Montgomery mirror.
#
# The blocks between BEGIN/END FWD_CERT_STANDALONE and BEGIN/END
# FWD_WORD_STANDALONE in tools/bridge_fwd_mont.ml are extracted verbatim
# (the latter contains the shared WS_SAMPLER_STANDALONE block), together with
# the cached completion/classifier mirror up to fwd_wc_sim_samples_of,
# prepended with tests/bridge_fwd_cert_shim.ml, then followed by
# tests/t11_152_3_witness_classification_driver.ml.  The shared block is
# verified byte-identical in tools/bridge_cmul.ml and the strengthened
# contract/source tokens are checked in both bridges.
#
# Skips cleanly when the stamped HOL Light image is absent (.bench is not CI).
#
# Usage: tests/t11_152_3_witness_classification_selftest.sh
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp3}"
CAP="${TEKMERION_SELFTEST_CAP:-4G}"
cd "$ROOT" || exit 1

if [ ! -x "$HOL/hol.sh" ]; then
  echo "SKIP: t11_152_3_witness_classification_selftest (no $HOL/hol.sh; .bench is not in CI)"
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

# Both bridges carry the strengthened classification contract.
for f in "$fwd" "$cmul"; do
  check_has "$f" 'BEGIN WS_SAMPLER_STANDALONE'
  check_has "$f" 'END WS_SAMPLER_STANDALONE'
  check_has "$f" 'T11.152.3 witness-classification contract'
  check_has "$f" 'let evidence_ok = premise_terms <> [] && semantic_terms <> [] in'
  check_has "$f" 'if !sem_ok && evidence_ok then Some ws_class_concrete'
  check_has "$f" 'let ws_classify_assignment atoms vals ~row_contrib ~eff_bounds ~premise_terms'
done
check_has "$fwd" 'let fwd_split_limit = 4;;'
# The forward cached mirror carries the identical evidence gate.
check_has "$fwd" 'let fwd_wc_classify_assignment_fast find_idx atoms vals ~row_contrib'
check_has "$fwd" 'including the T11.152.3 evidence-gated contract'
check_has "$fwd" 'match ws_classify_assignment atom_arr vf'
if [ "$(grep -Fc 'let evidence_ok = premise_terms <> [] && semantic_terms <> [] in' "$fwd")" -ne 2 ]; then
  echo "FAIL source($fwd): expected evidence gate in shared classifier and cached mirror" >&2
  src_fail=$((src_fail + 1))
fi
src_checks=$((src_checks + 1))

if [ "$src_fail" -ne 0 ]; then
  echo "FAIL: t11_152_3_witness_classification_selftest (source assertions)" >&2
  exit 1
fi

tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

block="$tmp/fwd_cert.ml"
word_block="$tmp/fwd_word.ml"
wc_block="$tmp/fwd_wc_classify.ml"
awk '/BEGIN FWD_CERT_STANDALONE/{on=1; next} /END FWD_CERT_STANDALONE/{on=0} on' \
  "$fwd" > "$block"
awk '/BEGIN FWD_WORD_STANDALONE/{on=1; next} /END FWD_WORD_STANDALONE/{on=0} on' \
  "$fwd" > "$word_block"
awk '/^let fwd_wc_rref_build_entry /{on=1} /^let fwd_wc_sim_samples_of /{on=0} on' \
  "$fwd" > "$wc_block"

shared_fwd="$tmp/shared_fwd.ml"
shared_cmul="$tmp/shared_cmul.ml"
awk '/BEGIN WS_SAMPLER_STANDALONE/{on=1} on{print} /END WS_SAMPLER_STANDALONE/{on=0}' \
  "$fwd" > "$shared_fwd"
awk '/BEGIN WS_SAMPLER_STANDALONE/{on=1} on{print} /END WS_SAMPLER_STANDALONE/{on=0}' \
  "$cmul" > "$shared_cmul"
if ! cmp -s "$shared_fwd" "$shared_cmul"; then
  echo "FAIL: t11_152_3_witness_classification_selftest (shared block differs between bridge files)" >&2
  diff -u "$shared_fwd" "$shared_cmul" | head -40 >&2
  exit 1
fi
if [ ! -s "$shared_fwd" ]; then
  echo "FAIL: t11_152_3_witness_classification_selftest (empty shared block)" >&2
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
  echo "FAIL: t11_152_3_witness_classification_selftest (shared block source assertions)" >&2
  exit 1
fi

# The wc region mirror must remain timing-free and generic.
src_checks=$((src_checks + 1))
wc_region="$tmp/wc_region.txt"
awk '/^let fwd_wc_debug msg =/{on=1} /^let fwd_close_branch_tac_body : tactic/{on=0} on' \
  "$fwd" > "$wc_region"
if grep -Fq 'Sys.time ()' "$wc_region"; then
  echo "FAIL: t11_152_3_witness_classification_selftest (Sys.time () in wc region)" >&2
  src_fail=$((src_fail + 1))
fi
check_absent_re "$wc_region" 'p_384|p_521|bignum_|tomont|carry_s' \
  'target/modulus literal in wc region'

# No lowercase int_arith_tac after END FWD_CERT_STANDALONE.
src_checks=$((src_checks + 1))
after_cert="$tmp/after_cert.txt"
awk '/END FWD_CERT_STANDALONE/{on=1; next} on{print}' "$fwd" > "$after_cert"
if grep -Fq 'int_arith_tac' "$after_cert"; then
  echo "FAIL: t11_152_3_witness_classification_selftest (lowercase int_arith_tac after END FWD_CERT_STANDALONE)" >&2
  src_fail=$((src_fail + 1))
fi
if [ "$src_fail" -ne 0 ]; then
  echo "FAIL: t11_152_3_witness_classification_selftest (wc region source assertions)" >&2
  exit 1
fi

{
  echo 'needs "Library/words.ml";;'
  cat tests/bridge_fwd_cert_shim.ml
  cat "$block"
  cat "$word_block"
  cat "$wc_block"
  cat tests/t11_152_3_witness_classification_driver.ml
  echo 'exit 0;;'
} > "$tmp/selftest.ml"

out="$tmp/out.txt"
if ! tools/cap.sh --timeout 500 "$CAP" -- \
    env LINE_EDITOR=env "$HOL/hol.sh" < "$tmp/selftest.ml" > "$out" 2>&1; then
  echo "FAIL: t11_152_3_witness_classification_selftest (HOL Light exited non-zero)" >&2
  tail -80 "$out" >&2
  exit 1
fi
if grep -Eq '(^|[[:space:]])FAIL [a-z]' "$out"; then
  echo "FAIL: t11_152_3_witness_classification_selftest (failing cases)" >&2
  grep -E '(^|[[:space:]])FAIL [a-z]' "$out" >&2
  tail -60 "$out" >&2
  exit 1
fi
if grep -Eq '(^|[[:space:]])(Error|Exception):' "$out"; then
  echo "FAIL: t11_152_3_witness_classification_selftest (HOL error)" >&2
  grep -E '(^|[[:space:]])(Error|Exception):' "$out" >&2 | tail -20 >&2
  tail -60 "$out" >&2
  exit 1
fi
if grep -Eq 'Parse error|Unbound value' "$out"; then
  echo "FAIL: t11_152_3_witness_classification_selftest (parse/unbound error)" >&2
  grep -E 'Parse error|Unbound value' "$out" >&2 | tail -20 >&2
  tail -60 "$out" >&2
  exit 1
fi
if ! grep -q 'T11_152_3_WITNESS_CLASS_KERNEL checks=[0-9]* failures=0' "$out"; then
  echo "FAIL: t11_152_3_witness_classification_selftest (no summary)" >&2
  tail -80 "$out" >&2
  exit 1
fi

summary=$(grep 'T11_152_3_WITNESS_CLASS_KERNEL checks=[0-9]* failures=0' "$out" | tail -1)
checks=$(printf '%s\n' "$summary" | sed -n 's/.*checks=\([0-9]*\).*/\1/p')
total=$((src_checks + checks))
echo "OK: t11_152_3_witness_classification_selftest ($summary source_checks=$src_checks total_checks=$total)"
