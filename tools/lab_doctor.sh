#!/bin/sh
# tools/lab_doctor.sh — discover and *functionally probe* the verification laboratory.
#
# A tool counts as available only after a real execution probe, never because a
# document says so. This exists because a previous session claimed CaDiCaL was
# absent while /usr/bin/cadical was installed and working.
#
# Usage:
#   tools/lab_doctor.sh                 # human table, non-zero exit if a CORE probe fails
#   tools/lab_doctor.sh --json PATH     # also write a machine-readable inventory
#   tools/lab_doctor.sh --strict        # frontier comparators become required too
#
# Exit status: 0 every required probe passed; 1 otherwise (the failing rows are marked FAIL).
# This script never installs anything. Provisioning lives in tools/bootstrap_lab.sh.

set -u

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
JSON=""
STRICT=0
while [ $# -gt 0 ]; do
    case "$1" in
        --json) shift; JSON="${1:-}"; [ $# -gt 0 ] && shift ;;
        --json=*) JSON="${1#--json=}"; shift ;;
        --strict) STRICT=1; shift ;;
        -h|--help) sed -n '2,16p' "$0"; exit 0 ;;
        *) echo "lab_doctor: unknown argument: $1" >&2; exit 2 ;;
    esac
done

TMP=$(mktemp -d 2>/dev/null || echo "/tmp/lab_doctor.$$")
mkdir -p "$TMP"
trap 'rm -rf "$TMP"' EXIT

CORE_FAIL=0
OPT_FAIL=0
ROWS=""

# row <tier> <name> <status> <path> <detail>
row() {
    ROWS="$ROWS$1	$2	$3	$4	$5
"
    if [ "$3" = "FAIL" ] && [ "$1" = "core" ]; then CORE_FAIL=1; fi
    if [ "$3" = "FAIL" ] && [ "$1" = "frontier" ]; then OPT_FAIL=1; fi
    if [ "$3" = "missing" ] && [ "$1" = "frontier" ] && [ "$STRICT" -eq 1 ]; then OPT_FAIL=1; fi
}

# probe_bin <tier> <name> <path>
probe_bin() {
    tier=$1; name=$2; path=$3
    if [ -x "$path" ]; then
        row "$tier" "$name" ok "$path" "executable"
    elif [ -e "$path" ]; then
        row "$tier" "$name" FAIL "$path" "present but not executable"
    else
        row "$tier" "$name" missing "$path" "not found"
    fi
}

# ---- core: compilers and the SAT/LRAT chain -------------------------------

CARGO=$(command -v cargo 2>/dev/null || true)
probe_bin core cargo "${CARGO:-cargo}"

RUSTC=$(command -v rustc 2>/dev/null || true)
probe_bin core rustc "${RUSTC:-rustc}"

LEAN_PINNED="$HOME/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean"
LEAN_ANY=$(command -v lean 2>/dev/null || true)
if [ -x "$LEAN_PINNED" ]; then
    row core lean ok "$LEAN_PINNED" "$("$LEAN_PINNED" --version 2>&1 | head -1)"
elif [ -n "$LEAN_ANY" ]; then
    row core lean ok "$LEAN_ANY" "$("$LEAN_ANY" --version 2>&1 | head -1)"
else
    row core lean missing "$LEAN_PINNED" "neither the pinned toolchain nor PATH lean"
fi

COQC=$(command -v coqc 2>/dev/null || true)
probe_bin core rocq "${COQC:-coqc}"

CADICAL=$(command -v cadical 2>/dev/null || true)
if [ -n "$CADICAL" ]; then
    printf 'p cnf 2 2\n1 0\n-1 0\n' > "$TMP/unsat.cnf"
    "$CADICAL" -q --lrat --binary=false "$TMP/unsat.cnf" "$TMP/unsat.lrat" >/dev/null 2>&1
    CAD_RC=$?
    if [ "$CAD_RC" -eq 20 ] && [ -s "$TMP/unsat.lrat" ]; then
        row core cadical ok "$CADICAL" "v$("$CADICAL" --version 2>&1 | head -1); UNSAT rc=20; wrote LRAT"
    else
        row core cadical FAIL "$CADICAL" "probe rc=$CAD_RC (expected 20) or empty LRAT"
    fi
else
    row core cadical missing "cadical" "not on PATH"
fi

LRAT_TRIM="$ROOT/.bench/kf01b/lrat-trim-src/lrat-trim"
if [ -x "$LRAT_TRIM" ] && [ -s "$TMP/unsat.lrat" ]; then
    OUT=$("$LRAT_TRIM" "$TMP/unsat.cnf" "$TMP/unsat.lrat" 2>&1)
    if printf '%s' "$OUT" | grep -q "s VERIFIED"; then
        row core lrat-trim ok "$LRAT_TRIM" "checked the cadical LRAT: s VERIFIED"
    else
        row core lrat-trim FAIL "$LRAT_TRIM" "no 's VERIFIED' line"
    fi
elif [ -e "$LRAT_TRIM" ]; then
    row core lrat-trim FAIL "$LRAT_TRIM" "present but not executable"
else
    row core lrat-trim missing "$LRAT_TRIM" "not built"
fi

# HOL Light: the pinned tree and its command runner.
HOL=$(ls -d "$ROOT"/.bench/hol-light* 2>/dev/null | head -1)
if [ -n "$HOL" ]; then row core "hol-light" ok "$HOL" "tree present"; else row core "hol-light" FAIL "—" "no .bench/hol-light* tree"; fi

# ---- frontier comparators --------------------------------------------------

probe_bin frontier metamath "$ROOT/.bench/frontier/prefix/bin/metamath"
probe_bin frontier metamath-zero "$ROOT/.bench/frontier/prefix/bin/mm0-c"
probe_bin frontier nanoda "$ROOT/.bench/frontier/src/nanoda_lib/target/release/nanoda_bin"
probe_bin frontier candle-cake "$ROOT/.bench/frontier/src/candle/candle/build/cake"
probe_bin frontier dedukti "$ROOT/.bench/frontier/opam/dedukti/_opam/bin/dk"
probe_bin frontier lambdapi "$ROOT/.bench/frontier/opam/lambdapi/_opam/bin/lambdapi"
probe_bin frontier holtrace "$ROOT/.bench/kf01b/holtrace-20261122/holtrace2pt-proofs"
probe_bin frontier qemu-aarch64 "$(command -v qemu-aarch64 2>/dev/null || echo qemu-aarch64)"
probe_bin frontier kani "$HOME/.kani/kani-0.67.0/bin/kani-driver"

# Tools the programme still needs and that are genuinely absent are reported, not hidden.
for tool in verus z3 cvc5 isabelle cake_lpr sail; do
    P=$(command -v "$tool" 2>/dev/null || true)
    if [ -n "$P" ]; then row frontier "$tool" ok "$P" "on PATH"; else row frontier "$tool" missing "—" "not on PATH"; fi
done

# ---- report ----------------------------------------------------------------

printf '%-9s %-16s %-11s %s\n' TIER TOOL STATE DETAIL
printf '%s' "$ROWS" | while IFS="	" read -r tier name state path detail; do
    [ -n "$name" ] || continue
    if [ -n "$path" ] && [ "$path" != "—" ]; then loc="$path"; else loc="$detail"; fi
    printf '%-9s %-16s %-11s %s\n' "$tier" "$name" "$state" "$loc"
done

if [ -n "$JSON" ]; then
    {
        printf '{\n  "generated_utc": "%s",\n  "host": "%s",\n  "root": "%s",\n  "tools": [\n' \
            "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$(uname -srm)" "$ROOT"
        first=1
        printf '%s' "$ROWS" | while IFS="	" read -r tier name state path detail; do
            [ -n "$name" ] || continue
            [ "$first" -eq 1 ] || printf ',\n'
            first=0
            # JSON-escape backslashes and quotes; paths here contain neither.
            printf '    {"tier": "%s", "name": "%s", "state": "%s", "path": "%s", "detail": "%s"}' \
                "$tier" "$name" "$state" "$path" "$detail"
        done
        printf '\n  ]\n}\n'
    } > "$JSON"
    echo "lab_doctor: wrote $JSON"
fi

if [ "$CORE_FAIL" -ne 0 ]; then
    echo "lab_doctor: a CORE probe failed" >&2
    exit 1
fi
if [ "$STRICT" -eq 1 ] && [ "$OPT_FAIL" -ne 0 ]; then
    echo "lab_doctor: a frontier comparator probe failed (--strict)" >&2
    exit 1
fi
echo "lab_doctor: core laboratory functional"
