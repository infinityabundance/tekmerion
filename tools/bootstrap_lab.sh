#!/bin/sh
# tools/bootstrap_lab.sh — provision the verification laboratory, idempotently.
#
# Dry-run by default: prints the exact command for every missing dependency.
# `--apply` executes them. Nothing is downloaded unless an authoritative source is
# named here; nothing is trusted because a file exists — run tools/lab_doctor.sh after.
#
# Rules of this script:
#   * it never reinstalls something the doctor can already execute;
#   * it never silently substitutes a different tool for the one a claim names;
#   * a failed install is reported with its exit status, not retried silently.

set -u
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
APPLY=0
[ "${1:-}" = "--apply" ] && APPLY=1

run() {
    if [ "$APPLY" -eq 1 ]; then
        echo "+ $*"
        "$@" || echo "bootstrap_lab: FAILED ($?): $*"
    else
        echo "  would run: $*"
    fi
}

have() { command -v "$1" >/dev/null 2>&1; }

echo "== core (already present on this host; provisioned only if absent) =="
have cadical  || run sudo apt-get install -y cadical
have coqc    || run sudo apt-get install -y coq
have qemu-aarch64 || run sudo apt-get install -y qemu-user
# lrat-trim is built from the pinned source in .bench/kf01b/lrat-trim-src.
if [ ! -x "$ROOT/.bench/kf01b/lrat-trim-src/lrat-trim" ] && [ -d "$ROOT/.bench/kf01b/lrat-trim-src" ]; then
    run make -C "$ROOT/.bench/kf01b/lrat-trim-src"
fi

echo "== frontier comparators =="
# Metamath / Metamath Zero / Candle / Nanoda / Dedukti / Lambdapi / HOLTrace are
# recovered from .bench/frontier and .bench/kf01b (see research/receipts/lviii-frontier-installed.md);
# they are not on PATH by design, because each must be pinned to its own tree.
for tool in metamath metamath-zero nanoda candle-cake dedukti lambdapi holtrace; do
    state=$("$ROOT/tools/lab_doctor.sh" 2>/dev/null | awk -v t="$tool" '$2==t {print $3}')
    echo "  $tool: ${state:-unknown} (pinned tree; not provisioned here)"
done

echo "== genuinely missing on this host =="
have z3    || run sudo apt-get install -y z3
have cvc5  || run sudo apt-get install -y cvc5
# Verus, Isabelle, CakeLPR and Sail are release-tarball / opam artefacts. A URL and
# digest must be recorded in research/toolchains.lock.json before --apply may fetch them.
for tool in verus isabelle cake_lpr sail; do
    if have "$tool"; then echo "  $tool: ok"; else echo "  $tool: missing — record URL+sha256 in research/toolchains.lock.json, then provision"; fi
done

echo "== pinned Rust verifiers available without network =="
if [ -x "$HOME/.kani/kani-0.67.0/bin/kani-driver" ]; then echo "  kani 0.67.0: ok (usable for ALE.09 spikes)"; fi

echo
if [ "$APPLY" -eq 0 ]; then
    echo "dry run: re-run with --apply to execute the commands above"
else
    echo "apply finished: run tools/lab_doctor.sh --json=research/toolchains.json"
fi
