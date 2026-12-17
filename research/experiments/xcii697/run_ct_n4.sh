#!/bin/sh
# Reproduce the XCII.697 relational/constant-time HOL Light check for the
# straight-line ARM development-corpus component bignum_demont_dev_n4.
# Usage: research/experiments/xcii697/run_ct_n4.sh [workdir]
set -eu
REPO=/mnt/1tb_kingston/Tekmerion
WORK=${1:-$REPO/.bench/xcii697/gen}
mkdir -p "$WORK"
cp "$REPO/research/experiments/xcii697/ct_n4.ml" "$WORK/ct_n4.ml"
H="$REPO/.bench/hol-light-stamp3"
GEN="$REPO/.bench/xcii34/gen"
export PATH="$H/_opam/bin:/usr/bin:/bin"
export CAML_LD_LIBRARY_PATH="$H/_opam/lib/stublibs"
export LD_LIBRARY_PATH="$H/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu"
export OCAMLPATH="$H/_opam/lib"
export HOLLIGHT_DIR="$H"
cd "$WORK"
PP="camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I \"$H\" pa_j.cmo"
"$REPO/tools/cap.sh" --timeout 900 3G -- \
  "$H/_opam/bin/ocamlopt.byte" -pp "$PP" -I "$H" -I "$GEN" -I +unix -c ct_n4.ml -w -a
"$REPO/tools/cap.sh" --timeout 900 3G -- \
  "$H/_opam/bin/ocamlfind" ocamlopt -package zarith,unix -linkpkg \
  "$H/hol_lib.cmxa" -I "$H" -I "$GEN" \
  "$GEN/x25_prelude_arm.cmx" "$GEN/x25_defs.cmx" ct_n4.cmx -o ct_n4.exe
"$REPO/tools/cap.sh" --timeout 900 3G -- ./ct_n4.exe
