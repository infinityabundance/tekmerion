#!/usr/bin/env bash
# T11.151.3: verify the equality-elimination substitution and bounded
# equality-preprocessing memo used by the forward-Montgomery linear
# certificate engine, plus the source-level performance invariants.
#
# The blocks between BEGIN/END FWD_CERT_STANDALONE and BEGIN/END
# FWD_WORD_STANDALONE in tools/bridge_fwd_mont.ml are extracted verbatim,
# prepended with tests/bridge_fwd_cert_shim.ml and followed by
# tests/t11_151_3_eq_elimination_driver.ml.  The shared WS_SAMPLER_STANDALONE
# block must remain byte-identical to tools/bridge_cmul.ml.
#
# Usage: tests/t11_151_3_eq_elimination_selftest.sh
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp3}"
CAP="${TEKMERION_SELFTEST_CAP:-4G}"
cd "$ROOT" || exit 1

if [ ! -x "$HOL/hol.sh" ]; then
  echo "SKIP: t11_151_3_eq_elimination_selftest (no $HOL/hol.sh; .bench is not CI)"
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

check_has "$fwd" 'let fwd_cert_eq_cache_max = 1024;;'
check_has "$fwd" 'let fwd_cert_eq_cache :'
check_has "$fwd" 'let first_nz_atom xs ='
check_has "$fwd" 'let subst_form (xs, cc) ='
check_has "$fwd" 'let reduce_in_eq_span form ='
check_has "$fwd" 'FWD_CERT: equality reconstruction residual'
check_has "$fwd" 'fwd_cert_lp_feasible_fast matrix rhs ncols'
check_has "$fwd" 'let fwd_cert_lp_feasible_fast matrix rhs ncols ='
check_has "$fwd" 'FWD_CERT: equality reconstruction residual'
check_has "$fwd" 'let fwd_split_limit = 4;;'
check_has "$fwd" 'fwd_split_plan fwd_split_limit bad_atoms'
check_has "$fwd" 'FWD_SPLIT_LIMIT: refusing to split'

if [ "$src_fail" -ne 0 ]; then
  echo "FAIL: t11_151_3_eq_elimination_selftest (source assertions)" >&2
  exit 1
fi

shared_fwd="$(mktemp)"
shared_cmul="$(mktemp)"
tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp" "$shared_fwd" "$shared_cmul"; }
trap cleanup EXIT

awk '/BEGIN WS_SAMPLER_STANDALONE/{on=1} on{print} /END WS_SAMPLER_STANDALONE/{on=0}' \
  "$fwd" > "$shared_fwd"
awk '/BEGIN WS_SAMPLER_STANDALONE/{on=1} on{print} /END WS_SAMPLER_STANDALONE/{on=0}' \
  "$cmul" > "$shared_cmul"
if ! cmp -s "$shared_fwd" "$shared_cmul"; then
  echo "FAIL: t11_151_3_eq_elimination_selftest (shared block differs)" >&2
  diff -u "$shared_fwd" "$shared_cmul" | head -40 >&2
  exit 1
fi
src_checks=$((src_checks + 1))

block="$tmp/fwd_cert.ml"
word_block="$tmp/fwd_word.ml"
awk '/BEGIN FWD_CERT_STANDALONE/{on=1; next} /END FWD_CERT_STANDALONE/{on=0} on' \
  "$fwd" > "$block"
awk '/BEGIN FWD_WORD_STANDALONE/{on=1; next} /END FWD_WORD_STANDALONE/{on=0} on' \
  "$fwd" > "$word_block"

for wanted in fwd_cert_eq_cache fwd_cert_eq_cache_reset fwd_cert_nonneg \
              fwd_linear_cert_prove fwd_cert_lp_feasible_fast; do
  if ! grep -q "$wanted" "$block"; then
    echo "FAIL: $wanted not found in the extracted certificate block" >&2
    exit 1
  fi
done

{
  echo 'needs "Library/words.ml";;'
  cat tests/bridge_fwd_cert_shim.ml
  cat "$block"
  cat "$word_block"
  cat tests/t11_151_3_eq_elimination_driver.ml
  echo 'exit 0;;'
} > "$tmp/selftest.ml"

if ! tools/cap.sh --timeout 300 "$CAP" -- \
    env LINE_EDITOR=env "$HOL/hol.sh" < "$tmp/selftest.ml" > "$tmp/out.txt" 2>&1; then
  echo "FAIL: t11_151_3_eq_elimination_selftest (HOL Light exited non-zero)" >&2
  tail -40 "$tmp/out.txt" >&2
  exit 1
fi

if ! grep -q 'T11_151_3_EQ_ELIM_OK checks=[0-9]* failures=0' "$tmp/out.txt"; then
  echo "FAIL: t11_151_3_eq_elimination_selftest (no successful T11_151_3_EQ_ELIM_OK)" >&2
  tail -60 "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt"; then
  echo "FAIL: t11_151_3_eq_elimination_selftest (failing cases)" >&2
  grep -E '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])Error:' "$tmp/out.txt"; then
  echo "FAIL: t11_151_3_eq_elimination_selftest (HOL Light reported an error)" >&2
  grep -E '(^|[[:space:]])Error:' "$tmp/out.txt" >&2
  exit 1
fi

summary=$(grep 'T11_151_3_EQ_ELIM_OK checks=[0-9]* failures=0' "$tmp/out.txt" | tail -1)
echo "OK: t11_151_3_eq_elimination_selftest ($summary source_checks=$src_checks)"
