#!/usr/bin/env bash
# T11.123.9 / T11.126.1: verify the generic guarded arithmetic close, the
# bounded explicit linear certificate, and the generic word-operation
# linearisation facts in a real HOL Light kernel session.
#
# The blocks between BEGIN/END FWD_CERT_STANDALONE and BEGIN/END
# FWD_WORD_STANDALONE in tools/bridge_fwd_mont.ml are extracted verbatim,
# prepended with tests/bridge_fwd_cert_shim.ml and followed by
# tests/bridge_fwd_cert_selftest_driver.ml.  Library/words.ml supplies the
# word library for the word block.  The run is capped (one process, 4G,
# timeout) through tools/cap.sh and never touches the bench or the network.
#
# Skips cleanly when the stamped HOL Light image is absent (.bench is not CI).
#
# Usage: tests/bridge_fwd_cert_selftest.sh   (exit 0 iff every case passes)
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp3}"
cd "$ROOT" || exit 1

if [ ! -x "$HOL/hol.sh" ]; then
  echo "SKIP: bridge_fwd_cert_selftest (no $HOL/hol.sh; .bench is not in CI)"
  exit 0
fi

tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

block="$tmp/fwd_cert.ml"
word_block="$tmp/fwd_word.ml"
awk '/BEGIN FWD_CERT_STANDALONE/{on=1; next} /END FWD_CERT_STANDALONE/{on=0} on' \
  tools/bridge_fwd_mont.ml > "$block"
awk '/BEGIN FWD_WORD_STANDALONE/{on=1; next} /END FWD_WORD_STANDALONE/{on=0} on' \
  tools/bridge_fwd_mont.ml > "$word_block"

for wanted in fwd_int_arith_guard_limit fwd_guarded_int_arith \
              fwd_cert_lp_feasible fwd_cert_nonneg fwd_linear_cert_prove \
              fwd_prove_imps FWD_ARITH_GUARD FWD_CERT_NOMATCH \
              fwd_cert_adjacent_base fwd_cert_offset_binary \
              fwd_cert_offset_binary_valid fwd_cert_offset_residual \
              fwd_cert_interval_adjacent fwd_cert_int_lit_value \
              fwd_cert_bound_lit; do
  if ! grep -q "$wanted" "$block"; then
    echo "FAIL: $wanted not found in the extracted certificate block" >&2
    exit 1
  fi
done

for wanted in FWD_VAL_WORD_NOT_ZERO \
              FWD_VAL_WORD_NOT_CONST FWD_VAL_WORD_AND_BINARY \
              FWD_BITVAL_TRUE FWD_BITVAL_FALSE \
              FWD_INT_QUOTIENT_NONNEG FWD_MASK_AND_EQ \
              FWD_VAL_DIVMOD_SUBWORD FWD_WORD_AND_MASK_SUBWORD \
              FWD_VAL_MASK_LOW_HALF FWD_VAL_MASK_LOW_HALF_SYM \
              FWD_VAL_SHL_LOW \
              FWD_VAL_SUBWORD_JOIN_SPLIT FWD_VAL_WORD_SUB_ZERO \
              FWD_VAL_USHR_HI_INT FWD_MASK_AND_WORD_SYM \
              FWD_INT_BINARY_CASES FWD_INT_ADJACENT_CASES \
              fwd_cert_adjacent_cases_thm fwd_cert_split_info \
              fwd_split_candidates fwd_split_limit \
              fwd_split_plan fwd_word_op_shape \
              fwd_eliminate_binary_rows fwd_elim_max_columns \
              fwd_elim_max_rows fwd_elim_max_added fwd_elim_max_rounds \
              FWD_ELIM_MUL_CANCEL fwd_elim_normalize_row \
              fwd_elim_pair_atoms fwd_elim_target_order \
              fwd_elim_mask_exponent fwd_dump_flat fwd_dump_num \
              fwd_elim_two_value_bounds fwd_elim_offset_base \
              fwd_elim_is_pow2_gt1 fwd_elim_qr_column_atoms \
              fwd_elim_binary_targets fwd_elim_qr_targets fwd_unit_elim \
              fwd_dump_default_path fwd_dump_resolve fwd_dump_select_path \
              fwd_dump_write_to fwd_root_dump_resolve fwd_root_dump_select_path \
              fwd_root_dump_only fwd_root_dump \
              fwd_timeout_dump_resolve fwd_timeout_dump_select_path \
              fwd_timeout_interval_resolve fwd_timeout_phases_resolve \
              fwd_timeout_due fwd_timeout_signal_code fwd_timeout_register \
              fwd_timeout_do_write fwd_timeout_tick fwd_timeout_clear \
              fwd_elim_forms_proportional cap_added \
              FWD_BITVAL_INT_EQ_ONE FWD_BITVAL_INT_EQ_ZERO FWD_WORD_NE_01 \
              FWD_SELECT_WORD_BOOL FWD_SELECT_WORD_GEN \
              FWD_SELECT_WORD_NEG_GEN FWD_SELECT_WORD_EQ \
              FWD_LIMB_SELECT_LEMMA FWD_BINARY_PRODUCT_LEMMA \
              fwd_mod_max_rows fwd_mod_max_columns fwd_modular_reduce \
              fwd_parity_max_atoms fwd_parity_reduce \
              fwd_chain_base fwd_chain_max_chains fwd_chain_max_length \
              fwd_chain_max_added fwd_build_carry_chains fwd_chain_combine \
              fwd_compress_carry_chains fwd_select_mask_parts \
              fwd_select_word_parts fwd_row_forced_value \
              fwd_select_resolve_rows fwd_split_limit \
              FWD_VAL_WORD_MASK FWD_INT_SMALL2_CASES \
              FWD_INT_PEEL_HI FWD_INT_PEEL_LO FWD_INT_CONG_EQ_DIFF \
              FWD_INT_MUL_NZ_ZERO FWD_INT_ZERO_NE_ONE FWD_INT_ABS_LT_B \
              FWD_VAL_WORD_NEG_NEG_BITVAL FWD_VAL_WORD_AND_NEG_BINARY \
              FWD_VAL_WORD_AND_NEG_BINARY_SYM \
              fwd_mask_max_split_atoms fwd_mask_infer_rows; do
  if ! grep -q "$wanted" "$word_block"; then
    echo "FAIL: $wanted not found in the extracted word block" >&2
    exit 1
  fi
done

{
  echo 'needs "Library/words.ml";;'
  cat tests/bridge_fwd_cert_shim.ml
  cat "$block"
  cat "$word_block"
  cat tests/bridge_fwd_cert_selftest_driver.ml
  echo 'exit 0;;'
} > "$tmp/selftest.ml"

if ! tools/cap.sh --timeout 300 4G -- \
    env LINE_EDITOR=env "$HOL/hol.sh" < "$tmp/selftest.ml" > "$tmp/out.txt" 2>&1; then
  echo "FAIL: bridge_fwd_cert_selftest (HOL Light exited non-zero)" >&2
  tail -40 "$tmp/out.txt" >&2
  exit 1
fi

if ! grep -q 'BRIDGE_FWD_CERT_OK checks=[0-9]* failures=0' "$tmp/out.txt"; then
  echo "FAIL: bridge_fwd_cert_selftest (no successful BRIDGE_FWD_CERT_OK)" >&2
  tail -40 "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt"; then
  echo "FAIL: bridge_fwd_cert_selftest (failing cases)" >&2
  grep -E '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])Error:' "$tmp/out.txt"; then
  echo "FAIL: bridge_fwd_cert_selftest (HOL Light reported an error)" >&2
  grep -E '(^|[[:space:]])Error:' "$tmp/out.txt" >&2
  exit 1
fi

summary=$(grep 'BRIDGE_FWD_CERT_OK checks=[0-9]* failures=0' "$tmp/out.txt" | tail -1)
echo "OK: bridge_fwd_cert_selftest ($summary)"
