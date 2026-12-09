#!/bin/bash
# tools/run_bigdigit_correspondence.sh -- prove tools/bigdigit_correspondence.ml
# against the genuine x86 word/memory prelude, capped, one process at a time.
#
# Usage: tools/run_bigdigit_correspondence.sh [work-dir]
#
# The work directory defaults to .bench/bigdigit-correspondence-run (git-ignored).
# Nothing is emitted, sealed or committed.
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
H="${HOL_LIGHT_DIR:-$ROOT/.bench/hol-light-stamp3}"
B="$H/_opam/bin"
PRELUDE="${X25_PRELUDE_DIR:-$ROOT/.bench/xcii34/gen}"
LEMMAS="$ROOT/tools/bigdigit_correspondence.ml"
WORK="${1:-$ROOT/.bench/bigdigit-correspondence-run}"
CAPMEM="${CAPMEM:-12G}"
RUNTO="${RUNTO:-1800}"
mkdir -p "$WORK"
WORK="$(realpath -m "$WORK")"

THEOREMS='("X86_BIGDIGIT_MEMORY",X86_BIGDIGIT_MEMORY); ("READ_EQ_WORD_BIGDIGIT",READ_EQ_WORD_BIGDIGIT); ("X86_MADD_INNER_SOURCE_READS",X86_MADD_INNER_SOURCE_READS); ("X86_MADD_INNER_DEST_READ",X86_MADD_INNER_DEST_READ); ("X_SRC_INDEX_BOUND",X_SRC_INDEX_BOUND); ("Y_SRC_INDEX_BOUND",Y_SRC_INDEX_BOUND); ("X_SRC_READ",X_SRC_READ); ("Y_SRC_READ",Y_SRC_READ); ("CARRY_ZERO_FROM_BELOW_WINDOW",CARRY_ZERO_FROM_BELOW_WINDOW); ("X86_MADD_C4_ZERO_FROM_RANGE",X86_MADD_C4_ZERO_FROM_RANGE); ("INNER_TRIP_POSITIVE",INNER_TRIP_POSITIVE); ("INNER_TRIP_FLAGS",INNER_TRIP_FLAGS)'

{
  echo 'open Hol_lib;;'
  echo 'open Hol_loader;;'
  echo 'open X25_prelude_x86;;'
  echo 'open X25_defs;;'
  cat "$LEMMAS"
  echo "List.iter (fun (n,th) -> Printf.printf \"%s hyps=%d mask=[%s]\\n\" n (List.length (hyp th)) (String.concat \",\" (List.map string_of_int (stamp_of th)))) [$THEOREMS];;"
  echo 'print_string "===REPLAY_OK===\n";;'
} > "$WORK/replay.ml"
: > "$WORK/replay.mli"

PP="camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I \"$H\" pa_j.cmo"
export PATH="$B:/usr/bin:/bin"
export CAML_LD_LIBRARY_PATH="$H/_opam/lib/stublibs"
export LD_LIBRARY_PATH="$H/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu"
export OCAMLPATH="$H/_opam/lib"
export HOLLIGHT_DIR="$H"

echo "=== free -g ==="; free -g | head -2
echo "=== compile ==="
( cd "$WORK" \
  && "$B/ocamlc" -pp "$PP" -I "$H" -I "$PRELUDE" -I +unix -c replay.mli \
  && OCAMLRUNPARAM=l=2000000000 "$ROOT/tools/cap.sh" "$CAPMEM" -- "$B/ocamlopt.byte" -pp "$PP" \
       -I "$H" -I "$PRELUDE" -I +unix -c "$H/hol_lib.cmxa" replay.ml -w -a ) \
  > "$WORK/compile.log" 2>&1 || { echo "COMPILE FAILED"; tail -40 "$WORK/compile.log"; exit 1; }
echo "=== link ==="
( cd "$WORK" \
  && "$ROOT/tools/cap.sh" "$CAPMEM" -- "$B/ocamlfind" ocamlopt -package zarith,unix -linkpkg \
       "$H/hol_lib.cmxa" -I "$H" -I "$PRELUDE" \
       "$PRELUDE/x25_prelude_x86.cmx" "$PRELUDE/x25_defs.cmx" replay.cmx -o replay.exe \
       >/dev/null 2>&1 ) || { echo "LINK FAILED"; exit 1; }
echo "=== run (capped $CAPMEM, timeout ${RUNTO}s) ==="
( cd "$WORK" && "$ROOT/tools/cap.sh" --timeout "$RUNTO" "$CAPMEM" -- "$WORK/replay.exe" ) \
  > "$WORK/console.log" 2>&1
rc=$?
echo "=== replay exit rc=$rc ==="
grep -E "hyps=|TSIZE_|BIGDIGIT_CORRESPONDENCE_OK|REPLAY_OK|Exception|Error|Unbound|Fatal" "$WORK/console.log" | tail -40
exit $rc
