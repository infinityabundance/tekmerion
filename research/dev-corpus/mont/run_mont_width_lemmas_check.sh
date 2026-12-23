#!/usr/bin/env bash
# run_mont_width_lemmas_check.sh -- compile/link/run the ten width-parametric
# Montgomery helper lemmas (T11.118.13) under tools/cap.sh, one HOL process at
# a time.
#
# Inputs (all committed):
#   research/dev-corpus/shared/mont_width_lemmas.ml   (module Mont_width_lemmas)
#   research/dev-corpus/mont/mont_width_lemmas_check.ml
# Environment modules (approved, not rebuilt):
#   $HOL_LIGHT_DIR/hol_lib.cmxa
#   $APPROVED_LIB_DIR/x25_prelude_arm.cmx, x25_defs.cmx
#
# Usage:
#   research/dev-corpus/mont/run_mont_width_lemmas_check.sh [OUT_DIR]
# Default OUT_DIR is .bench/t11_118_13/mont_width_lemmas (git-ignored).
#
# Memory cap default is 16G (AGENTS.md rule 7a); every compile/link/run step
# runs through tools/cap.sh.  The check prints the ten theorem reports and the
# marker ===MONT_WIDTH_LEMMAS_OK (count=10)===.

set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
OUT="${1:-$ROOT/.bench/t11_118_13/mont_width_lemmas}"
CAP="${MONT_CAP:-16G}"
TIMEOUT="${MONT_WIDTH_TIMEOUT:-900}"
H="${HOL_LIGHT_DIR:-$ROOT/.bench/hol-light-stamp3}"
APPROVED="${APPROVED_LIB_DIR:-$ROOT/.bench/xcii34/gen}"
B="$H/_opam/bin"
PP="camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I \"$H\" pa_j.cmo"

if [ ! -x "$ROOT/tools/cap.sh" ]; then
  echo "run_mont_width_lemmas_check: missing executable $ROOT/tools/cap.sh" >&2
  exit 2
fi
if [ ! -f "$H/hol_lib.cmxa" ] || [ ! -x "$H/hol.sh" ]; then
  echo "run_mont_width_lemmas_check: stamped HOL image missing under $H" >&2
  exit 2
fi
for base in x25_prelude_arm x25_defs; do
  for ext in cmi cmx ml o; do
    if [ ! -f "$APPROVED/$base.$ext" ]; then
      echo "run_mont_width_lemmas_check: missing approved file $APPROVED/$base.$ext" >&2
      exit 2
    fi
  done
done
SRC="$ROOT/research/dev-corpus/shared/mont_width_lemmas.ml"
CHECK="$ROOT/research/dev-corpus/mont/mont_width_lemmas_check.ml"
[ -f "$SRC" ] || { echo "run_mont_width_lemmas_check: missing $SRC" >&2; exit 2; }
[ -f "$CHECK" ] || { echo "run_mont_width_lemmas_check: missing $CHECK" >&2; exit 2; }

mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"
cp "$SRC" "$OUT/mont_width_lemmas.ml"
cp "$CHECK" "$OUT/mont_width_lemmas_check.ml"

export PATH="$B:/usr/bin:/bin"
export CAML_LD_LIBRARY_PATH="$H/_opam/lib/stublibs"
export LD_LIBRARY_PATH="$H/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu"
export OCAMLPATH="$H/_opam/lib"
export HOLLIGHT_DIR="$H"

cd "$OUT"
"$ROOT/tools/cap.sh" --timeout "$TIMEOUT" "$CAP" -- \
  "$B/ocamlopt.byte" -pp "$PP" -I "$H" -I "$APPROVED" -I "$OUT" -I +unix \
  -c mont_width_lemmas.ml -w -a
"$ROOT/tools/cap.sh" --timeout "$TIMEOUT" "$CAP" -- \
  "$B/ocamlopt.byte" -pp "$PP" -I "$H" -I "$APPROVED" -I "$OUT" -I +unix \
  -c mont_width_lemmas_check.ml -w -a
"$ROOT/tools/cap.sh" --timeout "$TIMEOUT" "$CAP" -- \
  "$B/ocamlfind" ocamlopt -package zarith,unix -linkpkg \
  "$H/hol_lib.cmxa" -I "$H" -I "$APPROVED" -I "$OUT" \
  "$APPROVED/x25_prelude_arm.cmx" "$APPROVED/x25_defs.cmx" \
  "$OUT/mont_width_lemmas.cmx" "$OUT/mont_width_lemmas_check.cmx" \
  -o "$OUT/mont_width_lemmas_check.exe"
"$ROOT/tools/cap.sh" --timeout "$TIMEOUT" "$CAP" -- \
  "$OUT/mont_width_lemmas_check.exe" > "$OUT/check.log" 2>&1
cat "$OUT/check.log"
grep -q '^===MONT_WIDTH_LEMMAS_OK (count=10)===$' "$OUT/check.log" &&
grep -q '^===MONT_WIDTH_TIDY_OK (count=5)===$' "$OUT/check.log"
