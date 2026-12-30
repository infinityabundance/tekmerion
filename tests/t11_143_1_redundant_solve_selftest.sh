#!/usr/bin/env bash
# T11.143.1: verify that the redundant second exact LP solve after an
# unsuccessful rational certificate search is removed when no CG cuts were
# generated, and that LP timing counts failed/exception paths, in all three
# certificate bridges:
#   cmr_cert_nonneg (tools/bridge_cmul.ml),
#   fwd_cert_nonneg (tools/bridge_fwd_mont.ml),
#   blc_cert_nonneg (tools/bridge.ml).
#
# The three production standalone blocks are extracted verbatim (the same
# extraction pattern as tests/bridge_*_selftest.sh), prepended with the small
# shims, and the driver runs in the pinned HOL Light kernel.  It checks
# feasible, equality/degenerate and integer-cut certificates, a no-cut
# infeasible refusal with exactly one LP call (counters), a cut-generating
# system with two LP calls, and accumulated failed-LP CPU time.
#
# Skips cleanly when the stamped HOL Light image is absent (.bench is not CI).
#
# Usage: tests/t11_143_1_redundant_solve_selftest.sh   (exit 0 iff all pass)
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp3}"
cd "$ROOT" || exit 1

if [ ! -x "$HOL/hol.sh" ]; then
  echo "SKIP: t11_143_1_redundant_solve_selftest (no $HOL/hol.sh; .bench is not in CI)"
  exit 0
fi

tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

cmr_block="$tmp/cmr_cert.ml"
fwd_block="$tmp/fwd_cert.ml"
blc_block="$tmp/blc_cert.ml"
awk '/BEGIN CMR_CERT_STANDALONE/{on=1; next} /END CMR_CERT_STANDALONE/{on=0} on' \
  tools/bridge_cmul.ml > "$cmr_block"
awk '/BEGIN FWD_CERT_STANDALONE/{on=1; next} /END FWD_CERT_STANDALONE/{on=0} on' \
  tools/bridge_fwd_mont.ml > "$fwd_block"
awk '/BEGIN BRIDGE_LC_STANDALONE/{on=1; next} /END BRIDGE_LC_STANDALONE/{on=0} on' \
  tools/bridge.ml > "$blc_block"

for wanted in cmr_cert_nonneg cmr_linear_cert_prove cmr_stat_lp_calls; do
  if ! grep -q "$wanted" "$cmr_block"; then
    echo "FAIL: $wanted not found in the extracted CMR certificate block" >&2
    exit 1
  fi
done
for wanted in fwd_cert_nonneg fwd_linear_cert_prove fwd_stat_entry; do
  if ! grep -q "$wanted" "$fwd_block"; then
    echo "FAIL: $wanted not found in the extracted FWD certificate block" >&2
    exit 1
  fi
done
for wanted in blc_cert_nonneg blc_linear_cert_prove blc_stat_lp_calls; do
  if ! grep -q "$wanted" "$blc_block"; then
    echo "FAIL: $wanted not found in the extracted BLC certificate block" >&2
    exit 1
  fi
done

{
  echo 'needs "Library/words.ml";;'
  cat tests/bridge_cmul_cert_shim.ml
  cat tests/t11_143_1_redundant_solve_shim.ml
  cat "$cmr_block"
  cat "$fwd_block"
  cat "$blc_block"
  cat tests/t11_143_1_redundant_solve_selftest_driver.ml
  echo 'exit 0;;'
} > "$tmp/selftest.ml"

if ! tools/cap.sh --timeout 300 2G -- \
    env LINE_EDITOR=env TEKMERION_FWD_STATS=1 TEKMERION_CMUL_STATS=1 \
      TEKMERION_BLC_STATS=1 "$HOL/hol.sh" < "$tmp/selftest.ml" \
    > "$tmp/out.txt" 2>&1; then
  echo "FAIL: t11_143_1_redundant_solve_selftest (HOL Light exited non-zero)" >&2
  tail -60 "$tmp/out.txt" >&2
  exit 1
fi

if ! grep -q 'T11_143_1_REDUNDANT_SOLVE_OK checks=[0-9]* failures=0' "$tmp/out.txt"; then
  echo "FAIL: t11_143_1_redundant_solve_selftest (no successful summary)" >&2
  tail -200 "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt"; then
  echo "FAIL: t11_143_1_redundant_solve_selftest (failing cases)" >&2
  grep -E '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])Error:' "$tmp/out.txt"; then
  echo "FAIL: t11_143_1_redundant_solve_selftest (HOL Light reported an error)" >&2
  grep -E '(^|[[:space:]])Error:' "$tmp/out.txt" >&2
  exit 1
fi

summary=$(grep 'T11_143_1_REDUNDANT_SOLVE_OK checks=[0-9]* failures=0' "$tmp/out.txt" | tail -1)
echo "OK: t11_143_1_redundant_solve_selftest ($summary)"
