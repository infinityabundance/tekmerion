#!/usr/bin/env bash
# run_generic_inst_check.sh -- build the committed real Mont_help module and
# run generic_inst_check.ml under tools/cap.sh (one HOL process at a time).
#
# Usage: research/dev-corpus/mont/run_generic_inst_check.sh [OUT_DIR]
# Default OUT_DIR is .bench/t111116_7/generic_inst (git-ignored).

set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
OUT="${1:-$ROOT/.bench/t111116_7/generic_inst}"
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"
LIB="$OUT/lib"
CAP="${MONT_CAP:-16G}"
H="${HOL_LIGHT_DIR:-$ROOT/.bench/hol-light-stamp3}"
B="$H/_opam/bin"
PP="camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I \"$H\" pa_j.cmo"

MONT_CAP="$CAP" "$HERE/build_mont_help.sh" "$LIB" > "$OUT/build_lib.log" 2>&1
grep -q 'dev_moduli.cmx\|mont_help.cmx' "$OUT/build_lib.log"

cp "$HERE/generic_inst_check.ml" "$OUT/generic_inst_check.ml"
export PATH="$B:/usr/bin:/bin"
export CAML_LD_LIBRARY_PATH="$H/_opam/lib/stublibs"
export LD_LIBRARY_PATH="$H/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu"
export OCAMLPATH="$H/_opam/lib"
export HOLLIGHT_DIR="$H"
cd "$OUT"
"$ROOT/tools/cap.sh" --timeout 300 "$CAP" -- \
  "$B/ocamlopt.byte" -pp "$PP" -I "$H" -I "$LIB" -I "$OUT" -I +unix \
  -c generic_inst_check.ml -w -a
"$ROOT/tools/cap.sh" --timeout 300 "$CAP" -- \
  "$B/ocamlfind" ocamlopt -package zarith,unix -linkpkg \
  "$H/hol_lib.cmxa" -I "$H" -I "$LIB" \
  "$LIB/x25_prelude_arm.cmx" "$LIB/x25_defs.cmx" \
  "$LIB/dev_moduli.cmx" "$LIB/mont_help.cmx" \
  "$OUT/generic_inst_check.cmx" -o "$OUT/generic_inst_check.exe"
"$ROOT/tools/cap.sh" --timeout 300 "$CAP" -- \
  "$OUT/generic_inst_check.exe" > "$OUT/check.log" 2>&1
cat "$OUT/check.log"
grep -q '^GENERIC_INST_CHECK_OK$' "$OUT/check.log"
