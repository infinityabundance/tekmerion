#!/usr/bin/env bash
# Verify the T11.145.2 compositional word normalisation in a real HOL Light
# kernel session.
#
# The block between BEGIN/END CMR_QUOT_STANDALONE in tools/bridge_cmul.ml is
# extracted verbatim, prepended with tests/bridge_cmul_cert_shim.ml and followed
# by tests/t11_145_2_compositional_word_normalisation_selftest_driver.ml.  The
# driver checks the proved complement/shift/reconstruction/XOR/SUB/NEG/JOIN
# identities, certified constant folding (degenerate, nested and integer
# cases), the generated linearisation rows at widths 16 and 64 and negative
# controls.  All terms are abstract variables, generic widths and small
# constants; no task, register, modulus or atom name appears.
#
# Skips cleanly when the stamped HOL Light image is absent (.bench is not CI).
#
# Usage: tests/t11_145_2_compositional_word_normalisation_selftest.sh
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp3}"
cd "$ROOT" || exit 1

if [ ! -x "$HOL/hol.sh" ]; then
  echo "SKIP: t11_145_2_compositional_word_normalisation_selftest (no $HOL/hol.sh; .bench is not in CI)"
  exit 0
fi

tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

block="$tmp/cmr_quot.ml"
awk '/BEGIN CMR_QUOT_STANDALONE/{on=1; next} /END CMR_QUOT_STANDALONE/{on=0} on' \
  tools/bridge_cmul.ml > "$block"

for wanted in CMQ_VAL_WORD_NOT_GEN CMQ_MOD_POW_SHIFT \
              CMQ_VAL_SHL_SUBWORD_GEN_NUM CMQ_VAL_SHL_SUBWORD_GEN \
              CMQ_VAL_SHL_USHR_RECON_NUM CMQ_VAL_SHL_USHR_RECON \
              CMQ_VAL_WORD_ADD_AND_XOR_INT CMQ_VAL_WORD_SUB_BORROW \
              CMQ_VAL_WORD_NEG_INT CMQ_VAL_WORD_JOIN_INT \
              cmr_q_val_word_const_conv cmr_q_word_const_fold_conv \
              cmr_q_linearise_word_ops; do
  if ! grep -q "$wanted" "$block"; then
    echo "FAIL: $wanted not found in the extracted quotient block" >&2
    exit 1
  fi
done

{
  echo 'needs "Library/words.ml";;'
  cat tests/bridge_cmul_cert_shim.ml
  cat "$block"
  cat tests/t11_145_2_compositional_word_normalisation_selftest_driver.ml
} > "$tmp/selftest.ml"

if ! tools/cap.sh --timeout 300 4G -- \
    env LINE_EDITOR=env "$HOL/hol.sh" < "$tmp/selftest.ml" > "$tmp/out.txt" 2>&1; then
  echo "FAIL: t11_145_2_compositional_word_normalisation_selftest (HOL Light exited non-zero)" >&2
  tail -40 "$tmp/out.txt" >&2
  exit 1
fi

if ! grep -q 'T11_145_2_WORD_NORM_OK checks=[0-9]* failures=0' "$tmp/out.txt"; then
  echo "FAIL: t11_145_2_compositional_word_normalisation_selftest (no successful T11_145_2_WORD_NORM_OK)" >&2
  tail -40 "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt"; then
  echo "FAIL: t11_145_2_compositional_word_normalisation_selftest (failing cases)" >&2
  grep -E '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])Error:' "$tmp/out.txt"; then
  echo "FAIL: t11_145_2_compositional_word_normalisation_selftest (HOL Light reported an error)" >&2
  grep -E '(^|[[:space:]])Error:' "$tmp/out.txt" >&2
  exit 1
fi

summary=$(grep 'T11_145_2_WORD_NORM_OK checks=[0-9]* failures=0' "$tmp/out.txt" | tail -1)
echo "OK: t11_145_2_compositional_word_normalisation_selftest ($summary)"
