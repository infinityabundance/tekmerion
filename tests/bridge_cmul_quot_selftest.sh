#!/usr/bin/env bash
# Verify the generic CMUL quotient-error certificate helpers in a real HOL
# Light kernel session (T11.139.28).
#
# The block between BEGIN/END CMR_QUOT_STANDALONE in tools/bridge_cmul.ml is
# extracted verbatim, prepended with tests/bridge_cmul_cert_shim.ml (plus the
# word-library support) and followed by
# tests/bridge_cmul_quot_selftest_driver.ml.  The driver constructs generic
# word-operation rows, tight bounds, product-bound facts and quotient-error
# lemmas over abstract widths and constants; it names no task, register,
# modulus or atom.  The run is capped (one process, 2G, timeout) through
# tools/cap.sh and never touches the bench or the network.
#
# Skips cleanly when the stamped HOL Light image is absent (.bench is not CI).
#
# Usage: tests/bridge_cmul_quot_selftest.sh   (exit 0 iff every case passes)
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp3}"
cd "$ROOT" || exit 1

if [ ! -x "$HOL/hol.sh" ]; then
  echo "SKIP: bridge_cmul_quot_selftest (no $HOL/hol.sh; .bench is not in CI)"
  exit 0
fi

tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

block="$tmp/cmr_quot.ml"
awk '/BEGIN CMR_QUOT_STANDALONE/{on=1; next} /END CMR_QUOT_STANDALONE/{on=0} on' \
  tools/bridge_cmul.ml > "$block"

for wanted in CMQ_VAL_DIVMOD_SUBWORD CMQ_VAL_MASK_LOW_HALF \
              CMQ_VAL_MASK_LOW_HALF_SYM CMQ_VAL_SUBWORD_JOIN_SPLIT \
              CMQ_VAL_SUBWORD_JOIN_SPLIT_GEN CMQ_WORD_HIGH_MASK \
              CMQ_VAL_WORD_HIGH_MASK CMQ_VAL_WORD_OR_HIGH_MASK \
              CMQ_VAL_WORD_OR_HIGH_MASK_SYM \
              CMQ_VAL_WORD_OR_HIGH_MASK_NOT \
              CMQ_VAL_WORD_OR_HIGH_MASK_NOT_SYM \
              CMQ_VAL_SHL_LOW CMQ_VAL_USHR_HI_INT CMQ_VAL_SUBWORD_HI \
              CMQ_INT_BINARY_CASES CMQ_INT_LT_LE_CASES \
              CMQ_INT_LE_PRED_LT CMQ_INT_QUOTIENT_NONNEG CMQ_PROD_BOUND \
              CMQ_COND_WRAP_BOUND CMQ_COND_WRAP_EQ CMQ_COND_WRAP_GE \
              CMQ_HIGH_WORD_LT_BASE CMQ_HIGH_WORD_LT_DIVIDEND \
              CMQ_QUOTIENT_RESIDUAL_DECOMP CMQ_REM_ADD_ENVELOPE \
              CMQ_REM_SUB_ENVELOPE CMQ_REM_EITHER_ENVELOPE \
              CMQ_INT_LT_OR_LE CMQ_VAL_WORD_AND_LE \
              CMQ_VAL_WORD_ADD_AND_OR cmr_q_word_and_linearise \
              CMQ_BITVAL_NOT CMQ_VAL_WORD_NEG_BITVAL \
              CMQ_VAL_WORD_NOT_NEG_BITVAL CMQ_VAL_WORD_NOT_BITVAL \
              CMQ_VAL_WORD_NEG_NEG_BITVAL CMQ_WORD_NOT_NEG_BITVAL \
              CMQ_VAL_WORD_NOT_NEG_BITVAL_ALT \
              CMQ_WORD_NOT_AS_SUB_UINT_MAX \
              CMQ_WORD_NOT_NEG_BITVAL_AS_SUB \
              CMQ_WORD_NEG_1_UINT_MAX CMQ_EXP_MASK_LT \
              CMQ_VAL_WORD_BITVAL_SCALE CMQ_WORD_SUBWORD_NEG_1 \
              CMQ_WORD_USHR_NEG_1 CMQ_VAL_WORD_SUBWORD_MASK_BITVAL \
              CMQ_VAL_WORD_USHR_MASK_BITVAL \
              CMQ_VAL_WORD_SUBWORD_NOT_NEG_BITVAL \
              CMQ_VAL_WORD_USHR_NOT_NEG_BITVAL \
              cmr_q_unary_bitval_thm cmr_q_unary_split_info \
              cmr_q_unary_split_thms \
              cmr_q_elim_mask_exponent cmr_q_elim_high_mask_exponent \
              cmr_q_elim_not_mask_exponent cmr_q_word_not_const \
              cmr_q_linearise_word_ops \
              cmr_q_derive_product_bounds cmr_q_val_nonneg \
              cmr_q_val_le_width; do
  if ! grep -q "$wanted" "$block"; then
    echo "FAIL: $wanted not found in the extracted quotient block" >&2
    exit 1
  fi
done

{
  echo 'needs "Library/words.ml";;'
  cat tests/bridge_cmul_cert_shim.ml
  cat "$block"
  cat tests/bridge_cmul_quot_selftest_driver.ml
} > "$tmp/selftest.ml"

if ! tools/cap.sh --timeout 300 2G -- \
    env LINE_EDITOR=env "$HOL/hol.sh" < "$tmp/selftest.ml" > "$tmp/out.txt" 2>&1; then
  echo "FAIL: bridge_cmul_quot_selftest (HOL Light exited non-zero)" >&2
  tail -40 "$tmp/out.txt" >&2
  exit 1
fi

if ! grep -q 'BRIDGE_CMUL_QUOT_OK checks=[0-9]* failures=0' "$tmp/out.txt"; then
  echo "FAIL: bridge_cmul_quot_selftest (no successful BRIDGE_CMUL_QUOT_OK)" >&2
  tail -40 "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt"; then
  echo "FAIL: bridge_cmul_quot_selftest (failing cases)" >&2
  grep -E '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])Error:' "$tmp/out.txt"; then
  echo "FAIL: bridge_cmul_quot_selftest (HOL Light reported an error)" >&2
  grep -E '(^|[[:space:]])Error:' "$tmp/out.txt" >&2
  exit 1
fi

summary=$(grep 'BRIDGE_CMUL_QUOT_OK checks=[0-9]* failures=0' "$tmp/out.txt" | tail -1)
echo "OK: bridge_cmul_quot_selftest ($summary)"
