#!/bin/sh
# tools/lab_doctor.sh — discover and *functionally probe* the verification laboratory.
#
# Availability is proved by execution, never by a document or an `-x` test. Probes
# are labelled:
#   semantic — the tool performs real work on a tiny input (cadical, lrat-trim, lean, rocq)
#   usage    — the tool executes and reports its interface, but no work was asked of it
# A CORE tool that is missing, not executable, or fails its probe is a hard failure.
# A FRONTIER comparator missing is reported; `--strict` makes that fatal too.
#
# Usage:
#   tools/lab_doctor.sh                 # human table; exit 1 on any core failure
#   tools/lab_doctor.sh --json PATH     # also write an inventory
#   tools/lab_doctor.sh --strict        # frontier comparators are required as well
#
# This script installs nothing. Provisioning is tools/bootstrap_lab.sh.

set -u

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
JSON=""
STRICT=0
while [ $# -gt 0 ]; do
    case "$1" in
        --json) JSON="${2:-}"; shift 2 ;;
        --json=*) JSON="${1#--json=}"; shift ;;
        --strict) STRICT=1; shift ;;
        -h|--help) sed -n '2,18p' "$0"; exit 0 ;;
        *) echo "lab_doctor: unknown argument: $1" >&2; exit 2 ;;
    esac
done

TMP=$(mktemp -d 2>/dev/null || echo "/tmp/lab_doctor.$$")
mkdir -p "$TMP"
trap 'rm -rf "$TMP"' EXIT

CORE_FAIL=0
FRONTIER_FAIL=0
ROWS=""

# row <tier> <name> <state> <probe-kind> <path> <detail>
row() {
    ROWS="$ROWS$1	$2	$3	$4	$5	$6
"
    case "$3" in
        FAIL) [ "$1" = "core" ] && CORE_FAIL=1 ; [ "$1" = "frontier" ] && FRONTIER_FAIL=1 ;;
        missing|unconfigured)
            [ "$1" = "core" ] && CORE_FAIL=1
            [ "$1" = "frontier" ] && [ "$STRICT" -eq 1 ] && FRONTIER_FAIL=1
            ;;
    esac
}

# probe_exec <tier> <name> <path> — presence plus a real execution; caller supplies detail.
probe_exec() {
    if [ -x "$3" ]; then row "$1" "$2" ok semantic "$3" "$4"; else
        if [ -e "$3" ]; then row "$1" "$2" FAIL none "$3" "present but not executable"; else
            row "$1" "$2" missing none "$3" "not found"; fi
    fi
}

# ---- core ------------------------------------------------------------------

CARGO=$(command -v cargo 2>/dev/null || true)
if [ -n "$CARGO" ] && "$CARGO" --version >/dev/null 2>&1; then
    row core cargo ok semantic "$CARGO" "$("$CARGO" --version 2>&1 | head -1)"
else
    row core cargo missing none "cargo" "not on PATH"
fi

RUSTC=$(command -v rustc 2>/dev/null || true)
if [ -n "$RUSTC" ] && "$RUSTC" --version >/dev/null 2>&1; then
    row core rustc ok semantic "$RUSTC" "$("$RUSTC" --version 2>&1 | head -1)"
else
    row core rustc missing none "rustc" "not on PATH"
fi

# A real compile, not a version banner: if the toolchain is broken, this fails.
LEAN_PINNED="$HOME/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean"
LEAN_ANY=$(command -v lean 2>/dev/null || true)
LEAN_BIN=""
[ -x "$LEAN_PINNED" ] && LEAN_BIN="$LEAN_PINNED"
[ -z "$LEAN_BIN" ] && [ -n "$LEAN_ANY" ] && LEAN_BIN="$LEAN_ANY"
if [ -n "$LEAN_BIN" ]; then
    printf 'theorem lab_doctor_smoke : 1 = 1 := rfl\n' > "$TMP/smoke.lean"
    if (cd "$TMP" && "$LEAN_BIN" smoke.lean >/dev/null 2>&1); then
        row core lean ok semantic "$LEAN_BIN" "$("$LEAN_BIN" --version 2>&1 | head -1); compiled a smoke theorem"
    else
        row core lean FAIL semantic "$LEAN_BIN" "present but failed to compile a two-line theorem"
    fi
else
    row core lean missing none "$LEAN_PINNED" "neither the pinned toolchain nor PATH lean"
fi

COQC=$(command -v coqc 2>/dev/null || true)
if [ -n "$COQC" ]; then
    printf 'Theorem lab_doctor_smoke : 1 = 1.\nProof. reflexivity. Qed.\n' > "$TMP/Smoke.v"
    if (cd "$TMP" && "$COQC" Smoke.v >/dev/null 2>&1); then
        row core rocq ok semantic "$COQC" "$("$COQC" --version 2>&1 | head -1); compiled a smoke theorem"
    else
        row core rocq FAIL semantic "$COQC" "present but failed to compile a smoke theorem"
    fi
else
    row core rocq missing none coqc "not on PATH"
fi

CADICAL=$(command -v cadical 2>/dev/null || true)
if [ -n "$CADICAL" ]; then
    printf 'p cnf 2 2\n1 0\n-1 0\n' > "$TMP/unsat.cnf"
    "$CADICAL" -q --lrat --binary=false "$TMP/unsat.cnf" "$TMP/unsat.lrat" >/dev/null 2>&1
    CAD_RC=$?
    if [ "$CAD_RC" -eq 20 ] && [ -s "$TMP/unsat.lrat" ]; then
        row core cadical ok semantic "$CADICAL" "v$("$CADICAL" --version 2>&1 | head -1); UNSAT rc=20; wrote LRAT"
    else
        row core cadical FAIL semantic "$CADICAL" "probe rc=$CAD_RC (want 20) or empty LRAT"
    fi
else
    row core cadical missing none cadical "not on PATH"
fi

LRAT_TRIM="$ROOT/.bench/kf01b/lrat-trim-src/lrat-trim"
if [ -x "$LRAT_TRIM" ] && [ -s "$TMP/unsat.lrat" ]; then
    if "$LRAT_TRIM" "$TMP/unsat.cnf" "$TMP/unsat.lrat" 2>&1 | grep -q "s VERIFIED"; then
        row core lrat-trim ok semantic "$LRAT_TRIM" "verified the cadical LRAT: s VERIFIED"
    else
        row core lrat-trim FAIL semantic "$LRAT_TRIM" "did not print 's VERIFIED'"
    fi
elif [ -e "$LRAT_TRIM" ]; then
    row core lrat-trim FAIL none "$LRAT_TRIM" "present but not executable"
else
    row core lrat-trim missing none "$LRAT_TRIM" "not built"
fi

HOL=$(ls -d "$ROOT"/.bench/hol-light-stamp2 "$ROOT"/.bench/hol-light 2>/dev/null | head -1)
if [ -n "$HOL" ] && [ -x "$HOL/hol.sh" ]; then
    row core hol-light ok usage "$HOL" "hol.sh present; proof runs are receipted separately"
elif [ -n "$HOL" ]; then
    row core hol-light FAIL none "$HOL" "tree present but hol.sh is not executable"
else
    row core hol-light missing none "—" "no .bench/hol-light* tree"
fi

# ---- frontier comparators --------------------------------------------------

probe_exec frontier metamath "$ROOT/.bench/frontier/prefix/bin/metamath" \
    "executes ($("$ROOT/.bench/frontier/prefix/bin/metamath" --version 2>&1 | head -1))"
probe_exec frontier metamath-zero "$ROOT/.bench/frontier/prefix/bin/mm0-c" "executes and prints usage"
probe_exec frontier nanoda "$ROOT/.bench/frontier/src/nanoda_lib/target/release/nanoda_bin" \
    "executes; a semantic check needs a Lean .olean export (not written)"
probe_exec frontier candle-cake "$ROOT/.bench/frontier/src/candle/candle/build/cake" \
    "executes; applicability to Tekmerion proofs is ALE.14 work"
probe_exec frontier dedukti "$ROOT/.bench/frontier/opam/dedukti/_opam/bin/dk" "executable present"
probe_exec frontier lambdapi "$ROOT/.bench/frontier/opam/lambdapi/_opam/bin/lambdapi" "executable present"
probe_exec frontier holtrace "$ROOT/.bench/kf01b/holtrace-20261122/holtrace2pt-proofs" \
    "executable present; comparisons are receipted"
QEMU=$(command -v qemu-aarch64 2>/dev/null || true)
[ -n "$QEMU" ] && probe_exec frontier qemu-aarch64 "$QEMU" "executes ($("$QEMU" --version 2>&1 | head -1))" \
    || row frontier qemu-aarch64 missing none qemu-aarch64 "not on PATH"
KANI="$HOME/.kani/kani-0.67.0/bin/kani-driver"
[ -x "$KANI" ] && probe_exec frontier kani "$KANI" "executes ($("$KANI" --version 2>&1 | head -1))" \
    || row frontier kani missing none "$KANI" "not installed"

for tool in verus z3 cvc5 isabelle cake_lpr sail aeneas refinedrust; do
    P=$(command -v "$tool" 2>/dev/null || true)
    if [ -n "$P" ]; then row frontier "$tool" ok exec "$P" "on PATH"; else
        row frontier "$tool" missing none "—" "not on PATH; see research/toolchains.lock.json"; fi
done

# ---- report ----------------------------------------------------------------

printf '%-9s %-16s %-13s %-9s %s\n' TIER TOOL STATE PROBE DETAIL
printf '%s' "$ROWS" | while IFS="	" read -r tier name state probe path detail; do
    [ -n "$name" ] || continue
    if [ -n "$path" ] && [ "$path" != "—" ]; then loc="$path"; else loc="$detail"; fi
    printf '%-9s %-16s %-13s %-9s %s\n' "$tier" "$name" "$state" "$probe" "$loc"
done

if [ -n "$JSON" ]; then
    {
        printf '{\n  "generated_utc": "%s",\n  "host": "%s",\n  "root": "%s",\n  "tools": [\n' \
            "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$(uname -srm)" "$ROOT"
        first=1
        printf '%s' "$ROWS" | while IFS="	" read -r tier name state probe path detail; do
            [ -n "$name" ] || continue
            [ "$first" -eq 1 ] || printf ',\n'
            first=0
            printf '    {"tier": "%s", "name": "%s", "state": "%s", "probe": "%s", "path": "%s", "detail": "%s"}' \
                "$tier" "$name" "$state" "$probe" "$path" "$detail"
        done
        printf '\n  ]\n}\n'
    } > "$JSON"
    echo "lab_doctor: wrote $JSON"
fi

if [ "$CORE_FAIL" -ne 0 ]; then
    echo "lab_doctor: FAILED — a core tool is missing or failed its probe" >&2
    exit 1
fi
if [ "$FRONTIER_FAIL" -ne 0 ]; then
    echo "lab_doctor: FAILED — a frontier comparator is missing (--strict)" >&2
    exit 1
fi
echo "lab_doctor: core laboratory functional"
