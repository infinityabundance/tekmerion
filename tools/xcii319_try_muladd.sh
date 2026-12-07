#!/bin/bash
# xcii319_try_muladd.sh -- apply an arbitrary tactic file to the exposed
# x86.bignum_muladd10 goal in the same prelude/lemmas/object environment the
# capture uses.
#
# This is the committed form of the throw-away `.bench/try_muladd.sh` harness
# that produced the XCII.319 5 -> 4 -> 2 -> 1 residual sequence. The query is
# read from the committed problem set (`.bench/problems.json`), not from
# `/tmp`, so the sequence is reproducible from the tree.
#
# It is a development harness. It does not judge, bind, or emit evidence.
#
# Usage:
#   tools/xcii319_try_muladd.sh <tactic-file> [workdir]
#
# Environment overrides:
#   TASK        default x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT
#   QUERY       explicit query file (overrides the problem-set extraction)
#   OBJECT      default .bench/s2n-bignum/x86/generic/bignum_muladd10.o
#   LEMMAS      default tools/muladd_check.ml
#   PRELUDE     default .bench/xcii34/gen
#   CAP         default 12G (passes through tools/cap.sh)
#   CAP_TIMEOUT default 2400 seconds
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
H="$ROOT/.bench/hol-light-stamp3"
B="$H/_opam/bin"
PP="camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I \"$H\" pa_j.cmo"
export PATH="$B:/usr/bin:/bin"
export CAML_LD_LIBRARY_PATH="$H/_opam/lib/stublibs"
export LD_LIBRARY_PATH="$H/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu"
export OCAMLPATH="$H/_opam/lib"
export HOLLIGHT_DIR="$H"

TASK="${TASK:-x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT}"
PRELUDE="${PRELUDE:-$ROOT/.bench/xcii34/gen}"
OBJECT="${OBJECT:-$ROOT/.bench/s2n-bignum/x86/generic/bignum_muladd10.o}"
LEMMAS="${LEMMAS:-$ROOT/tools/muladd_check.ml}"
CAP="${CAP:-12G}"
CAP_TIMEOUT="${CAP_TIMEOUT:-2400}"

tactic="${1:?usage: tools/xcii319_try_muladd.sh <tactic-file> [workdir]}"
workdir="${2:-$ROOT/.bench/xcii319_try_muladd}"
workdir="$(realpath -m "$workdir")"
mkdir -p "$workdir"

query="$workdir/query.txt"
if [ -n "${QUERY:-}" ]; then
  query="$QUERY"
else
  if ! python3 - "$ROOT/.bench/problems.json" "$TASK" "$query" <<'PY'
import json, sys
problems, task, out = sys.argv[1], sys.argv[2], sys.argv[3]
data = json.load(open(problems, "r", encoding="utf-8"))
entry = data.get(task)
if not isinstance(entry, dict) or "query" not in entry:
    sys.exit("xcii319_try_muladd: no query field for %s in %s" % (task, problems))
open(out, "w", encoding="utf-8").write(entry["query"])
PY
  then
    echo "xcii319_try_muladd: cannot extract the query" >&2
    exit 2
  fi
fi
[ -f "$query" ] || { echo "xcii319_try_muladd: query not found: $query" >&2; exit 2; }
[ -f "$OBJECT" ] || { echo "xcii319_try_muladd: object not found: $OBJECT" >&2; exit 2; }
[ -f "$LEMMAS" ] || { echo "xcii319_try_muladd: lemmas not found: $LEMMAS" >&2; exit 2; }

{
  echo 'open Hol_lib;;'
  echo 'open Hol_loader;;'
  echo 'open X25_prelude_x86;;'
  echo 'open X25_defs;;'
  cat "$LEMMAS"
  echo 'let bignum_muladd10_mc = define_from_elf "bignum_muladd10_mc" "'"$OBJECT"'";;'
  echo 'let bignum_muladd10_tmc = define_trimmed "bignum_muladd10_tmc" bignum_muladd10_mc;;'
  echo 'let BIGNUM_MULADD10_EXEC = X86_MK_EXEC_RULE bignum_muladd10_tmc;;'
  echo 'let capture_goal : term ='
  cat "$query"
  echo ';;'
  echo 'g capture_goal;;'
  echo '(try e ('
  cat "$tactic"
  echo ') with exn -> (print_string "===TACTIC EXCEPTION===\n"; print_string (Printexc.to_string exn); print_string "\n"; p()));;'
  echo 'print_string "===RESIDUAL===\n";;'
  echo '(try let (_,gl,_) = hd (p()) in if gl = [] then print_string "===CLOSED===\n" else print_goalstack (p()) with exn -> (print_string "===EXTRACTION FAILURE===\n"; print_string (Printexc.to_string exn); print_string "\n"));;'
  echo 'print_string "===END===\n";;'
} > "$workdir/capture.ml"
: > "$workdir/capture.mli"

( cd "$workdir" \
  && { "$B/ocamlc" -pp "$PP" -I "$H" -I "$PRELUDE" -I +unix -c capture.mli \
       && OCAMLRUNPARAM=l=2000000000 "$ROOT/tools/cap.sh" "$CAP" -- "$B/ocamlopt.byte" -pp "$PP" \
            -I "$H" -I "$PRELUDE" -I +unix \
            -c "$H/hol_lib.cmxa" capture.ml -w -a ; } > capture.compile.log 2>&1 ) \
  || { echo "COMPILE FAILED"; tail -40 "$workdir/capture.compile.log"; exit 1; }
( cd "$workdir" \
  && "$ROOT/tools/cap.sh" "$CAP" -- "$B/ocamlfind" ocamlopt -package zarith,unix -linkpkg \
       "$H/hol_lib.cmxa" -I "$H" -I "$PRELUDE" \
       "$PRELUDE/x25_prelude_x86.cmx" "$PRELUDE/x25_defs.cmx" capture.cmx -o capture.exe \
       >/dev/null 2>&1 ) \
  || { echo "LINK FAILED"; exit 1; }

( cd "$workdir" && "$ROOT/tools/cap.sh" --timeout "$CAP_TIMEOUT" "$CAP" -- "$workdir/capture.exe" ) \
  > "$workdir/console" 2>&1
rc=$?
echo "=== capture exit rc=$rc ==="
if grep -q '===TACTIC EXCEPTION===' "$workdir/console"; then
  sed -n '/===TACTIC EXCEPTION===/,/===RESIDUAL===/p' "$workdir/console"
fi
sed -n '/===RESIDUAL===/,/===END===/p' "$workdir/console"
exit 0
