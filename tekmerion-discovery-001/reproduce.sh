#!/bin/sh
# reproduce.sh -- re-run the decisive Rust probes for tekmerion-discovery-001.
#
# Usage:
#   sh tekmerion-discovery-001/reproduce.sh             # --skip-hol (default)
#   sh tekmerion-discovery-001/reproduce.sh --skip-hol
#   sh tekmerion-discovery-001/reproduce.sh --hol       # also runs the sealed capture
#
# Default (--skip-hol) runs the Rust-only probes through tools/cap.sh 12G and
# tools/mem_guard.sh. It does NOT need HOL, does not build HOL Light, and does
# not touch .bench.
#
# --hol also builds the emit/capture binaries and runs the sealed capture with a
# 3 G cap and an 1800 s timeout, then prints the CAPTURE_OUTCOME line. A Residual
# outcome (capture exit 20) is the expected result, not a failure; a probe failure
# or a capture that cannot produce an outcome is a failure.
#
# Exits non-zero if any probe fails.

set -u

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd) || exit 1
root=$(CDPATH= cd -- "$here/.." && pwd) || exit 1
cd "$root" || exit 1

mode=skip-hol
for arg in "$@"; do
  case "$arg" in
    --skip-hol) mode=skip-hol ;;
    --hol) mode=hol ;;
    -h|--help)
      sed -n '2,18p' "$0"
      exit 0
      ;;
    *)
      echo "reproduce: unknown argument '$arg'" >&2
      exit 2
      ;;
  esac
done

echo "== reproduce tekmerion-discovery-001 (mode=$mode) =="
echo "== resources =="
free -g || true
cat /proc/pressure/memory || true

echo
echo "== pre-flight memory guard (class=test) =="
if ! tools/mem_guard.sh test; then
  echo "reproduce: mem_guard refused; stop and report instead of running" >&2
  exit 3
fi

tmpdir=$(mktemp -d "${TMPDIR:-/tmp}/tekmerion-discovery.XXXXXX") || exit 3
trap 'rm -rf "$tmpdir"' EXIT HUP INT TERM

fails=0

echo
echo "== Rust-only probes (tools/cap.sh 12G) =="
log="$tmpdir/probes.log"
if tools/cap.sh --timeout 2400 12G -- cargo test --offline \
    --test xcii183_solver_completeness \
    --test xcii184_representation \
    --test xcii187_ablation \
    --test xcii179_monomials_w \
    --test xcii181_exit_transport \
    -- --test-threads=1 >"$log" 2>&1
then
  cargo_rc=0
else
  cargo_rc=$?
fi
cat "$log"

ran=$(grep -c '^running ' "$log" 2>/dev/null || true)
ok=$(grep -c 'test result: ok' "$log" 2>/dev/null || true)
failed=$(grep -c 'test result: FAILED' "$log" 2>/dev/null || true)
[ -n "$ran" ] || ran=0
[ -n "$ok" ] || ok=0
[ -n "$failed" ] || failed=0

echo
echo "== summary =="
printf 'binaries_run=%s ok_blocks=%s failed_blocks=%s cargo_rc=%s\n' \
  "$ran" "$ok" "$failed" "$cargo_rc"

if [ "$cargo_rc" -ne 0 ]; then
  echo "FAIL: the Rust probe invocation exited non-zero (rc=$cargo_rc)"
  fails=$((fails + 1))
fi
if [ "$failed" -ne 0 ]; then
  echo "FAIL: at least one test binary reported FAILED"
  fails=$((fails + 1))
fi
if [ "$ok" -eq 0 ]; then
  echo "FAIL: no 'test result: ok' block was observed"
  fails=$((fails + 1))
fi

if [ "$mode" = "hol" ]; then
  echo
  echo "== --hol: build the emit/capture binaries (tools/cap.sh 12G) =="
  if ! tools/cap.sh --timeout 1800 12G -- cargo build --offline --bins; then
    echo "FAIL: cargo build --offline --bins failed"
    fails=$((fails + 1))
  else
    echo
    echo "== --hol: sealed capture (tools/cap.sh 3G, inner timeout 1800) =="
    cap_log="$tmpdir/capture.log"
    workdir=".bench/xcii189/reproduce"
    if tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
        --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
        --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
        --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
        --cap 3G --timeout 1800 --workdir "$workdir" >"$cap_log" 2>&1
    then
      cap_rc=0
    else
      cap_rc=$?
    fi
    cat "$cap_log"

    outcome_line=$(grep '^CAPTURE_OUTCOME=' "$cap_log" 2>/dev/null | tail -n 1 || true)
    if [ -n "$outcome_line" ]; then
      echo "reproduce: $outcome_line"
    else
      echo "FAIL: no CAPTURE_OUTCOME line (capture rc=$cap_rc)"
      fails=$((fails + 1))
    fi
    case "$cap_rc" in
      0|20)
        echo "reproduce: capture rc=$cap_rc (20 is Residual, the expected outcome)"
        ;;
      *)
        echo "FAIL: capture exited rc=$cap_rc (not 0/20)"
        fails=$((fails + 1))
        ;;
    esac
  fi
fi

echo
if [ "$fails" -ne 0 ]; then
  echo "reproduce: FAILED ($fails failure(s))"
  exit 1
fi
echo "reproduce: OK"
exit 0
