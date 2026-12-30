#!/usr/bin/env bash
# T11.142.1: soundness and taxonomy test for explanation-producing goal-directed
# premise selection in `cmr_q_prove_all` (tools/bridge_cmul.ml).
#
# The script extracts the shipped certificate block (CMR_CERT_STANDALONE), the
# minimal existing bounds helpers referenced by the new block, and the new
# goal-directed block (CMR_GOALDIR_STANDALONE) verbatim, prepends the small
# shim tests/bridge_cmul_cert_shim.ml, and runs
# tests/t11_142_1_goal_directed_selftest_driver.ml in the pinned HOL Light
# kernel.  No task, register, modulus or atom literal is used.
#
# Usage: tests/t11_142_1_goal_directed_selftest.sh   (exit 0 iff all pass)
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp3}"
cd "$ROOT" || exit 1

if [ ! -x "$HOL/hol.sh" ]; then
  echo "SKIP: t11_142_1_goal_directed_selftest (no $HOL/hol.sh; .bench is not in CI)"
  exit 0
fi

tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

cert_block="$tmp/cmr_cert.ml"
goal_block="$tmp/cmr_goaldir.ml"
helpers="$tmp/cmr_helpers.ml"
bridge_helpers="$tmp/bridge_helpers.ml"

awk '/BEGIN CMR_CERT_STANDALONE/{on=1; next} /END CMR_CERT_STANDALONE/{on=0} on' \
  tools/bridge_cmul.ml > "$cert_block"
awk '/BEGIN CMR_GOALDIR_STANDALONE/{on=1; next} /END CMR_GOALDIR_STANDALONE/{on=0} on' \
  tools/bridge_cmul.ml > "$goal_block"

if [ ! -s "$cert_block" ] || [ ! -s "$goal_block" ]; then
  echo "FAIL: t11_142_1_goal_directed_selftest (missing standalone block)" >&2
  exit 1
fi

extract_def() {
  local src="$1" name="$2" out="$3"
  awk -v pat="let $name " '
    index($0, pat) == 1 { on = 1 }
    on { print }
    on && /;;[[:space:]]*$/ { exit }
  ' "$src" >> "$out"
}

: > "$bridge_helpers"
extract_def tools/bridge.ml bridge_lf_row_of_thm "$bridge_helpers"
if [ ! -s "$bridge_helpers" ]; then
  echo "FAIL: t11_142_1_goal_directed_selftest (missing bridge_lf_row_of_thm)" >&2
  exit 1
fi

: > "$helpers"
for name in cmr_tbl_find cmr_tbl_set cmr_contra_ref cmr_bound_tgt \
            cmr_prove_bound cmr_contradiction cmr_rest_bounds cmr_try_row \
            cmr_propagate; do
  before="$(wc -c < "$helpers")"
  extract_def tools/bridge_cmul.ml "$name" "$helpers"
  after="$(wc -c < "$helpers")"
  if [ "$before" -eq "$after" ]; then
    echo "FAIL: t11_142_1_goal_directed_selftest (missing $name)" >&2
    exit 1
  fi
done

for wanted in CMR_GD_LE_REFUTE CMR_GD_LT_REFUTE cmr_gd_refute_form \
              cmr_gd_num_propagate cmr_gd_certified_replay \
              cmr_gd_elim_support cmr_gd_support_select cmr_q_prove_all \
              cmr_q_dedup_ths; do
  if ! grep -q "$wanted" "$goal_block"; then
    echo "FAIL: t11_142_1_goal_directed_selftest (missing $wanted)" >&2
    exit 1
  fi
done

{
  echo 'needs "Library/words.ml";;'
  cat tests/bridge_cmul_cert_shim.ml
  cat "$cert_block"
  cat "$bridge_helpers"
  cat "$helpers"
  cat "$goal_block"
  cat tests/t11_142_1_goal_directed_selftest_driver.ml
  echo 'exit 0;;'
} > "$tmp/selftest.ml"

if ! tools/cap.sh --timeout 300 2G -- \
    env LINE_EDITOR=env "$HOL/hol.sh" < "$tmp/selftest.ml" > "$tmp/out.txt" 2>&1; then
  echo "FAIL: t11_142_1_goal_directed_selftest (HOL Light exited non-zero)" >&2
  tail -60 "$tmp/out.txt" >&2
  exit 1
fi

if ! grep -q 'T11_142_1_GOALDIR_OK checks=[0-9]* failures=0' "$tmp/out.txt"; then
  echo "FAIL: t11_142_1_goal_directed_selftest (no successful summary)" >&2
  tail -60 "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt"; then
  echo "FAIL: t11_142_1_goal_directed_selftest (failing cases)" >&2
  grep -E '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])Error:' "$tmp/out.txt"; then
  echo "FAIL: t11_142_1_goal_directed_selftest (HOL Light reported an error)" >&2
  grep -E '(^|[[:space:]])Error:' "$tmp/out.txt" >&2
  exit 1
fi

summary=$(grep 'T11_142_1_GOALDIR_OK checks=[0-9]* failures=0' "$tmp/out.txt" | tail -1)
echo "OK: t11_142_1_goal_directed_selftest ($summary)"
