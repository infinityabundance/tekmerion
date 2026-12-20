#!/usr/bin/env bash
# T11.126.14: verify the attempt-scoped bounded bridge caches in a real HOL
# Light kernel session.
#
# Extracts the prefix of tools/bridge.ml through the shared algebraic close
# (`BRIDGE_FINISH_KEEP_ALG_TAC`), prepends the small word/csat environment and
# a shim for the one bignum lemma referenced in an unused conversion branch,
# and appends tests/bridge_cache_retention_selftest_driver.ml.  The run is
# capped (one process, 1G, timeout) through tools/cap.sh and never touches the
# bench proofs or the network.
#
# Skips cleanly when the stamped HOL Light image is absent.
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp3}"
cd "$ROOT" || exit 1

if [ ! -x "$HOL/hol.sh" ]; then
  echo "SKIP: bridge_cache_retention_selftest (no $HOL/hol.sh; .bench is not in CI)"
  exit 0
fi

tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

prefix="$tmp/bridge_prefix.ml"
awk '/^let BRIDGE_ZERO_LT_TAC p : tactic =/{exit} {print}' \
  tools/bridge.ml > "$prefix"

for wanted in bridge_cache_limit bridge_cache_bounded_cons \
              bridge_clear_attempt_caches bridge_attempt_tac \
              bridge_aggregates bridge_cert_carrier_kit \
              BRIDGE_FINISH_KEEP_ALG_TAC; do
  if ! grep -q "$wanted" "$prefix"; then
    echo "FAIL: $wanted not found in the extracted bridge prefix" >&2
    exit 1
  fi
done

{
  echo '#load "unix.cma";;'
  echo 'needs "Library/words.ml";;'
  echo 'needs "Cadical/make.ml";;'
  echo 'let BIGNUM_OF_WORDLIST_EQ_0 = TRUTH;;'
  echo 'loadt "tools/csat_lib.ml";;'
  cat "$prefix"
  cat tests/bridge_cache_retention_selftest_driver.ml
  echo 'exit 0;;'
} > "$tmp/selftest.ml"

if ! tools/cap.sh --timeout 300 1G -- \
    env LINE_EDITOR=env "$HOL/hol.sh" < "$tmp/selftest.ml" > "$tmp/out.txt" 2>&1; then
  echo "FAIL: bridge_cache_retention_selftest (HOL Light exited non-zero)" >&2
  tail -40 "$tmp/out.txt" >&2
  exit 1
fi

if ! grep -q 'BRIDGE_CACHE_RETENTION_OK checks=[0-9]* failures=0' "$tmp/out.txt"; then
  echo "FAIL: bridge_cache_retention_selftest (no successful BRIDGE_CACHE_RETENTION_OK)" >&2
  tail -40 "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt"; then
  echo "FAIL: bridge_cache_retention_selftest (failing cases)" >&2
  grep -E '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt" >&2
  exit 1
fi

summary=$(grep 'BRIDGE_CACHE_RETENTION_OK checks=[0-9]* failures=0' "$tmp/out.txt" | tail -1)
echo "OK: bridge_cache_retention_selftest ($summary)"
