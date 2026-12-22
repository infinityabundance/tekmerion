#!/bin/bash
# XCII.323 -- observed strict-certification dry run on the exposed x86 analogue.
#
# This is the driver for T11.53.3.2 / T11.53.9.3.  It exercises the decoded
# `muladd_const` route, not one of the 12 sealed targets:
#
#   1. emit the strict-off goldens (byte-identity check);
#   2. emit the strict-on and noop-control artifacts plus their certificate
#      ledgers with `--certificates-out`;
#   3. adjudicate each artifact with the real sealed capture
#      (`tools/sealed_capture.sh`, which runs `target/debug/adjudicate`);
#   4. feed the capture transcript and the adjudicator log to
#      `capture_outcome classify --ledger-in ... --observed-out ...`;
#   5. count the observed ledgers with the native `strict_endpoint` binary.
#
# The target is the development-exposed analogue only.  No sealed target is
# constructed, read or probed.
#
# Usage:
#   tools/xcii323_strict_dryrun.sh [--query <file>]
#
# Everything large runs through tools/cap.sh internally (sealed_capture.sh does
# its own capping).  The driver only compiles/uses the already-built debug bins.
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TASK="x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT"
BASE="bignum_muladd10"
THEOREM="BIGNUM_MULADD10_CORRECT"
QUERY="/tmp/muladd10.query"
OBJECT="$ROOT/.bench/s2n-bignum/x86/generic/bignum_muladd10.o"
LIBDIR="$ROOT/.bench/xcii34/gen"
WORK="$ROOT/.bench/x323"
LEDGERS="$ROOT/research/sealed/dryrun"

while [ "$#" -gt 0 ]; do
  case "$1" in
    --query) QUERY="$2"; shift 2;;
    -h|--help) sed -n '2,30p' "$0"; exit 0;;
    *) echo "xcii323: unknown argument $1" >&2; exit 2;;
  esac
done

for bin in emit emit_x86 capture_outcome adjudicate; do
  [ -x "$ROOT/target/debug/$bin" ] || { echo "xcii323: missing target/debug/$bin; run cargo build --offline" >&2; exit 2; }
done
[ -f "$QUERY" ] || { echo "xcii323: query not found: $QUERY" >&2; exit 2; }
[ -f "$OBJECT" ] || { echo "xcii323: object not found: $OBJECT" >&2; exit 2; }
magic="$(head -c 4 "$OBJECT" | od -An -tx1 | tr -d ' \n')"
[ "$magic" = "7f454c46" ] || { echo "xcii323: $OBJECT is not an ELF object" >&2; exit 2; }

mkdir -p "$WORK" "$LEDGERS"
echo "=== free -g ==="
free -g

sha() { sha256sum "$1" | cut -d' ' -f1; }
bytes() { wc -c < "$1" | tr -d ' '; }

echo "=== 1. strict-off goldens ==="
"$ROOT/target/debug/emit" --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer \
  --out "$WORK/arm_add.answer" >"$WORK/arm_add.log" 2>&1
"$ROOT/target/debug/emit" --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
  --out "$WORK/arm_madd.answer" >"$WORK/arm_madd.log" 2>&1
"$ROOT/target/debug/emit_x86" --task x86.bignum_add.BIGNUM_ADD_CORRECT --mode answer \
  --out "$WORK/x86_add.answer" >"$WORK/x86_add.log" 2>&1
"$ROOT/target/debug/emit_x86" --object "$OBJECT" --query "$QUERY" --theorem "$THEOREM" \
  --op muladd10 --mode answer --out "$WORK/x86_muladd10.answer" >"$WORK/x86_muladd10.log" 2>&1
for f in arm_add arm_madd x86_add x86_muladd10; do
  printf 'GOLDEN %-14s bytes=%s sha256=%s\n' "$f" "$(bytes "$WORK/$f.answer")" "$(sha "$WORK/$f.answer")"
done

echo "=== 2. strict-on and noop-control emits ==="
TEKMERION_STRICT_CERT=1 "$ROOT/target/debug/emit_x86" --object "$OBJECT" --query "$QUERY" \
  --theorem "$THEOREM" --op muladd10 --mode answer \
  --out "$WORK/x86_muladd10.strict.answer" \
  --certificates-out "$WORK/x86_muladd10.strict.certs.json" >"$WORK/x86_muladd10.strict.log" 2>&1
TEKMERION_STRICT_CERT=1 TEKMERION_BREAK_CERT=noop "$ROOT/target/debug/emit_x86" \
  --object "$OBJECT" --query "$QUERY" --theorem "$THEOREM" --op muladd10 --mode answer \
  --out "$WORK/x86_muladd10.noop.answer" \
  --certificates-out "$WORK/x86_muladd10.noop.certs.json" >"$WORK/x86_muladd10.noop.log" 2>&1
for f in strict noop; do
  printf 'EMIT %-6s bytes=%s sha256=%s THEN_NO_TAC=%s\n' "$f" \
    "$(bytes "$WORK/x86_muladd10.$f.answer")" "$(sha "$WORK/x86_muladd10.$f.answer")" \
    "$(grep -c 'THEN NO_TAC' "$WORK/x86_muladd10.$f.answer")"
done

echo "=== 3. derive the expected statement digest ==="
"$ROOT/tools/sealed_capture.sh" --task "$TASK" --arch x86 --statement "$QUERY" \
  --library-dir "$LIBDIR" --object "$OBJECT" --derive-expected \
  --cap 16G --timeout 1800 --workdir "$WORK/derive" >"$WORK/derive.log" 2>&1 || {
    echo "xcii323: derive-expected failed" >&2; tail -20 "$WORK/derive.log"; exit 1; }
EXPECTED="$(sed -n 's/^===EXPECTED=== //p' "$WORK/derive.log" | head -1)"
[ -n "$EXPECTED" ] || { echo "xcii323: no expected digest" >&2; exit 1; }
echo "EXPECTED_STATEMENT_SHA256 $EXPECTED"
CSV="$WORK/expected-muladd10.csv"
{
  echo "task,statement_source,expected_statement_sha256,derivation"
  echo "$TASK,$QUERY#specification,$EXPECTED,\"temporary one-row CSV for XCII.323; derived from the specification statement by --derive-expected, not from the candidate\""
} > "$CSV"

# Run one sealed capture, then reproduce the adjudicator log explicitly so
# capture_outcome can be given the same (exit, log) pair sealed_capture used.
run_capture() {
  local name="$1" answer="$2"
  local wd="$WORK/$name"
  "$ROOT/tools/sealed_capture.sh" --task "$TASK" --arch x86 --statement "$QUERY" \
    --library-dir "$LIBDIR" --object "$OBJECT" --expected-statements "$CSV" \
    --answer "$answer" --cap 16G --timeout 1800 --workdir "$wd" \
    >"$WORK/$name.capture.log" 2>&1
  local caprc=$?
  local digest; digest="$(sha "$wd/answer.fed")"
  "$ROOT/target/debug/adjudicate" --theorem "$THEOREM" --conclusion-sha256 "$EXPECTED" \
    --object-sha256 "$(sha "$OBJECT")" --answer "$wd/answer.fed" --answer-digest "$digest" \
    --transcript "$wd/verdict.transcript" --exit-code 0 --source "$TASK" \
    >"$WORK/$name.adj.log" 2>&1
  echo "$caprc"
}

echo "=== 4. sealed capture and observed ledgers ==="
P="$(printf 'a%.0s' $(seq 1 64))"; A="$(printf 'b%.0s' $(seq 1 64))"
STRICT_RC="$(run_capture strict "$WORK/x86_muladd10.strict.answer")"
echo "STRICT_CAPTURE_RC $STRICT_RC"
ADJ_RC=0
"$ROOT/target/debug/capture_outcome" classify --transcript "$WORK/strict/verdict.transcript" \
  --exit-code 0 --problem "$P" --attempt "$A" --adjudicate-exit "$ADJ_RC" \
  --adjudicator-log "$WORK/strict.adj.log" \
  --ledger-in "$WORK/x86_muladd10.strict.certs.json" \
  --observed-out "$LEDGERS/x86.bignum_muladd10.strict.observed.json"

NOOP_RC="$(run_capture noop "$WORK/x86_muladd10.noop.answer")"
echo "NOOP_CAPTURE_RC $NOOP_RC"
# The noop adjudicator rejects (rc 1); capture_outcome is told so explicitly.
"$ROOT/target/debug/capture_outcome" classify --transcript "$WORK/noop/verdict.transcript" \
  --exit-code 0 --problem "$P" --attempt "$A" --adjudicate-exit 1 \
  --adjudicator-log "$WORK/noop.adj.log" \
  --ledger-in "$WORK/x86_muladd10.noop.certs.json" \
  --observed-out "$LEDGERS/x86.bignum_muladd10.noop.observed.json"

echo "=== 5. endpoint ==="
"$ROOT/tools/run_native.sh" "$ROOT" strict_endpoint --self-test
"$ROOT/tools/run_native.sh" "$ROOT" strict_endpoint --target "$TASK" \
  --ledger "$LEDGERS/x86.bignum_muladd10.strict.observed.json" \
  --control-ledger "$LEDGERS/x86.bignum_muladd10.noop.observed.json"
echo "STRICT_ENDPOINT_RC $?"
