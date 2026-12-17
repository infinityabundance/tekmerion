#!/bin/sh
# Generate and kernel-check an event-trace safety + two-run instance from a
# JSON instance description using gen_event_trace.py and the approved prelude.
# Usage: research/experiments/xcii710/run_event_trace.sh <instance.json> [workdir]
set -eu
REPO=/mnt/1tb_kingston/Tekmerion
INSTANCE=${1:?instance json required}
WORK=${2:-$REPO/.bench/xcii710/gen}
BASE=$(basename "$INSTANCE" .json)
mkdir -p "$WORK"
ML="$WORK/$BASE.ml"
python3 "$REPO/research/experiments/xcii710/gen_event_trace.py" \
  --instance "$INSTANCE" --out "$ML"
H="$REPO/.bench/hol-light-stamp3"
GEN="$REPO/.bench/xcii34/gen"
export PATH="$H/_opam/bin:/usr/bin:/bin"
export CAML_LD_LIBRARY_PATH="$H/_opam/lib/stublibs"
export LD_LIBRARY_PATH="$H/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu"
export OCAMLPATH="$H/_opam/lib"
export HOLLIGHT_DIR="$H"
export TEKMERION_CAP_LEDGER="${TEKMERION_CAP_LEDGER:-$REPO/.bench/xcii710/sessions.jsonl}"
cd "$WORK"
PP="camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I \"$H\" pa_j.cmo"
"$REPO/tools/cap.sh" --timeout 900 6G -- \
  "$H/_opam/bin/ocamlopt.byte" -pp "$PP" -I "$H" -I "$GEN" -I +unix -c "$BASE.ml" -w -a
"$REPO/tools/cap.sh" --timeout 900 6G -- \
  "$H/_opam/bin/ocamlfind" ocamlopt -package zarith,unix -linkpkg \
  "$H/hol_lib.cmxa" -I "$H" -I "$GEN" \
  "$GEN/x25_prelude_arm.cmx" "$GEN/x25_defs.cmx" "$BASE.cmx" -o "$BASE.exe"
"$REPO/tools/cap.sh" --timeout 900 6G -- "./$BASE.exe"
