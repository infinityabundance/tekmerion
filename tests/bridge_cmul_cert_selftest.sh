#!/usr/bin/env bash
# Verify the generic CMUL guarded arithmetic close and the bounded explicit
# linear certificate in a real HOL Light kernel session.
#
# The block between BEGIN/END CMR_CERT_STANDALONE in tools/bridge_cmul.ml is
# extracted verbatim, prepended with tests/bridge_cmul_cert_shim.ml and
# followed by tests/bridge_cmul_cert_selftest_driver.ml.  The run is capped
# (one process, 4G, timeout) through tools/cap.sh and never touches the bench
# or the network.
#
# Skips cleanly when the stamped HOL Light image is absent (.bench is not CI).
#
# Usage: tests/bridge_cmul_cert_selftest.sh   (exit 0 iff every case passes)
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp3}"
cd "$ROOT" || exit 1

if [ ! -x "$HOL/hol.sh" ]; then
  echo "SKIP: bridge_cmul_cert_selftest (no $HOL/hol.sh; .bench is not in CI)"
  exit 0
fi

tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

block="$tmp/cmr_cert.ml"
awk '/BEGIN CMR_CERT_STANDALONE/{on=1; next} /END CMR_CERT_STANDALONE/{on=0} on' \
  tools/bridge_cmul.ml > "$block"

for wanted in cmr_int_arith_guard_limit cmr_guarded_int_arith \
              cmr_cert_lp_feasible cmr_cert_nonneg cmr_linear_cert_prove \
              cmr_prove_imps CMR_ARITH_GUARD CMR_CERT_NOMATCH \
              cmr_eq_scale cmr_eq_add cmr_cert_lcm cmr_cg_node_form; do
  if ! grep -q "$wanted" "$block"; then
    echo "FAIL: $wanted not found in the extracted certificate block" >&2
    exit 1
  fi
done

{
  echo 'needs "Library/words.ml";;'
  cat tests/bridge_cmul_cert_shim.ml
  cat "$block"
  cat tests/bridge_cmul_cert_selftest_driver.ml
} > "$tmp/selftest.ml"

if ! tools/cap.sh --timeout 300 4G -- \
    env LINE_EDITOR=env "$HOL/hol.sh" < "$tmp/selftest.ml" > "$tmp/out.txt" 2>&1; then
  echo "FAIL: bridge_cmul_cert_selftest (HOL Light exited non-zero)" >&2
  tail -40 "$tmp/out.txt" >&2
  exit 1
fi

if ! grep -q 'BRIDGE_CMUL_CERT_OK checks=[0-9]* failures=0' "$tmp/out.txt"; then
  echo "FAIL: bridge_cmul_cert_selftest (no successful BRIDGE_CMUL_CERT_OK)" >&2
  tail -40 "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt"; then
  echo "FAIL: bridge_cmul_cert_selftest (failing cases)" >&2
  grep -E '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])Error:' "$tmp/out.txt"; then
  echo "FAIL: bridge_cmul_cert_selftest (HOL Light reported an error)" >&2
  grep -E '(^|[[:space:]])Error:' "$tmp/out.txt" >&2
  exit 1
fi

summary=$(grep 'BRIDGE_CMUL_CERT_OK checks=[0-9]* failures=0' "$tmp/out.txt" | tail -1)
echo "OK: bridge_cmul_cert_selftest ($summary)"
