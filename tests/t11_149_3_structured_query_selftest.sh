#!/usr/bin/env bash
# T11.149.3: verify the gated lossless structured certificate-search query
# records in tools/bridge_cmul.ml: exact full coefficient strings, canonical
# stable atom identifiers, premise identities, context SHA-256 determinism,
# disabled-mode inertness, outcome classes (certificate found / rational
# infeasible / inconclusive) and the countermodel toggle.
#
# The block between BEGIN/END CMR_CERT_STANDALONE in tools/bridge_cmul.ml is
# extracted verbatim, prepended with tests/bridge_cmul_cert_shim.ml and followed
# by tests/t11_149_3_structured_query_selftest_driver.ml.  All terms are
# abstract variables and small constants; every certificate is checked in the
# real HOL Light kernel.
#
# Skips cleanly when the stamped HOL Light image is absent (.bench is not CI).
#
# Usage: tests/t11_149_3_structured_query_selftest.sh
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp3}"
CAP="${TEKMERION_SELFTEST_CAP:-4G}"
cd "$ROOT" || exit 1

if [ ! -x "$HOL/hol.sh" ]; then
  echo "SKIP: t11_149_3_structured_query_selftest (no $HOL/hol.sh; .bench is not in CI)"
  exit 0
fi

src=tools/bridge_cmul.ml
src_checks=0
src_fail=0
check_has() {
  src_checks=$((src_checks + 1))
  if ! grep -Fq "$1" "$src"; then
    echo "FAIL source: missing: $1" >&2
    src_fail=$((src_fail + 1))
  fi
}
check_has 'TEKMERION_CMR_QUERYLOG'
check_has 'TEKMERION_CMR_COUNTERMODEL'
check_has 'TEKMERION_CMR_PREM_REL'
check_has 'let cmr_qlog_env_value name ='
check_has 'let cmr_qlog_resolve_value v ='
check_has 'let cmr_qlog_context_digest hyps_terms g_tm g_form n_form eqs ineqs atoms_arr ='
check_has 'let cmr_sha256_hex msg ='
check_has 'let cmr_qlog_emit_cert'
check_has '"context_sha256"'
check_has 'let cmr_qlog_emit_line line ='
check_has 'let cmr_prem_rel_run label goal ths rows extra_facts tbl'
check_has 'let cmr_qlog_set_path p ='
check_has 'cmr_cert_countermodel_enabled'
check_has 'cmr_lp_last_pivots'
check_has 'qlog_lp_calls'
check_has 'qlog_elim_status'

if [ "$src_fail" -ne 0 ]; then
  echo "FAIL: t11_149_3_structured_query_selftest (source assertions)" >&2
  exit 1
fi

tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

block="$tmp/cmr_cert.ml"
awk '/BEGIN CMR_CERT_STANDALONE/{on=1; next} /END CMR_CERT_STANDALONE/{on=0} on' \
  "$src" > "$block"

for wanted in cmr_sha256_hex cmr_qlog_context_digest \
              cmr_qlog_emit_cert cmr_qlog_set_path cmr_qlog_close \
              cmr_cert_countermodel_enabled cmr_cert_nonneg; do
  if ! grep -q "$wanted" "$block"; then
    echo "FAIL: $wanted not found in the extracted certificate block" >&2
    exit 1
  fi
done

qlog="$tmp/t11_149_3_querylog.jsonl"
{
  echo 'needs "Library/words.ml";;'
  cat tests/bridge_cmul_cert_shim.ml
  cat "$block"
  cat tests/t11_149_3_structured_query_selftest_driver.ml
} > "$tmp/selftest.ml"

if ! tools/cap.sh --timeout 400 "$CAP" -- \
    env LINE_EDITOR=env TEKMERION_CMUL_STATS=1 T11_149_3_QLOG="$qlog" \
      "$HOL/hol.sh" < "$tmp/selftest.ml" > "$tmp/out.txt" 2>&1; then
  echo "FAIL: t11_149_3_structured_query_selftest (HOL Light exited non-zero)" >&2
  tail -80 "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt"; then
  echo "FAIL: t11_149_3_structured_query_selftest (failing cases)" >&2
  grep -E '(^|[[:space:]])FAIL [a-z]' "$tmp/out.txt" >&2
  tail -40 "$tmp/out.txt" >&2
  exit 1
fi

if grep -Eq '(^|[[:space:]])(Error|Exception):' "$tmp/out.txt"; then
  echo "FAIL: t11_149_3_structured_query_selftest (HOL error)" >&2
  tail -80 "$tmp/out.txt" >&2
  exit 1
fi

kline=$(grep -E 'T11_149_3_QUERY_KERNEL checks=[0-9]+ failures=0' "$tmp/out.txt" | tail -1)
if [ -z "$kline" ]; then
  echo "FAIL: t11_149_3_structured_query_selftest (no kernel summary)" >&2
  tail -80 "$tmp/out.txt" >&2
  exit 1
fi

if [ ! -s "$qlog" ]; then
  echo "FAIL: t11_149_3_structured_query_selftest (no structured query records written)" >&2
  tail -40 "$tmp/out.txt" >&2
  exit 1
fi
if ! grep -q '"context_sha256":"[0-9a-f]\{64\}"' "$qlog"; then
  echo "FAIL: t11_149_3_structured_query_selftest (no 64-hex context digest in record)" >&2
  exit 1
fi

if [ -n "${T11_149_3_QLOG_SAVE:-}" ]; then
  cp "$qlog" "$T11_149_3_QLOG_SAVE"
fi

grep -E 'T11_149_3_(CASE|MEASURE)' "$tmp/out.txt"
kchecks=$(printf '%s\n' "$kline" | sed -n 's/.*checks=\([0-9]*\).*/\1/p')
total=$((src_checks + kchecks))
echo "OK: t11_149_3_structured_query_selftest (#   T11_149_3_QUERY_OK checks=$total failures=0 #   source_checks=$src_checks kernel_checks=$kchecks)"
