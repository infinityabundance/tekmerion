#!/bin/bash
# XCII.62 — residual capture driver (T6.5.1).
#
# Given a task, its architecture and a candidate answer (the tactic body that
# would be handed to `prove`), load the benchmark preamble, apply the candidate
# to the goal on HOL Light's goal stack, and print the residual goal stack: the
# exact goals, hypotheses and types that are left unresolved.
#
# This is the reproducible read-out the residual-directed discovery rests on.
# It uses the same HOL switch, the same `retrieve-problem.py` preamble and the
# same `cap.sh` memory cap as the official evaluator.
#
# Usage:
#   tools/residual_capture.sh <task-id> <arm|x86> <answer-file>
#
# The candidate is expected to be an OCaml tactic expression.  A candidate that
# raises leaves the goal stack at the point of the exception; a candidate that
# deliberately ends in `ALL_TAC` (or carries `PRINT_GOAL_TAC`) exposes the
# subgoal it has reached.
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
H="$ROOT/.bench/hol-light"
B="$H/_opam/bin"
BENCH="$ROOT/.bench/s2n-bignum-bench"
task="$1"
arch="$2"
answer="$3"
# The proof run is capped.  The default is the historical 12G; a caller under a
# tighter cycle cap (AGENTS.md §7a) exports TEKMERION_CAPTURE_CAP so the child
# does not try to raise the inherited limit.
CAP="${TEKMERION_CAPTURE_CAP:-12G}"
CAP_TIMEOUT="${TEKMERION_CAPTURE_TIMEOUT:-1800}"
# The theorem identity carried by the strict verdict line (T7.24).  It is the
# last dot-separated component of the task id.
theorem="${task##*.}"

if [ ! -f "$answer" ]; then
  echo "answer file not found: $answer" >&2
  exit 2
fi

wd="$ROOT/.bench/residual_capture/$task"
mkdir -p "$wd"
if [ ! -f "$wd/$task/query.txt" ]; then
  ( cd "$BENCH" && python3 retrieve-problem.py retrieve --outputdir "$wd" --name "$task" >/dev/null ) \
    || { echo "RETRIEVE FAILED"; exit 1; }
fi

query="$wd/$task/query.txt"
setup="$wd/$task/setup.ml"
[ -f "$setup" ] || { echo "no setup.ml for $task"; exit 1; }

export PATH="$B:/usr/bin:/bin"
export CAML_LD_LIBRARY_PATH="$H/_opam/lib/stublibs"
export LD_LIBRARY_PATH="$H/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu"
export OCAMLPATH="$H/_opam/lib"
export HOLLIGHT_DIR="$H"

# Build one OCaml unit: preamble + the goal + the candidate + the residual dump.
#
# The structured `===VERDICT===` line has exactly one producer: the block in
# `tools/w1_hol_capture.ml` that defines `canon`, `sha256_hex`, `axiom_mask` and
# `report_structured`.  We extract that block verbatim into the generated unit
# (below) so this driver and the W1 driver cannot drift: there is no second
# implementation of the line here.  `out` is bound to stdout because
# `report_structured` writes to a channel, and `axioms` is adapted to the plain
# kernel's session form (see below).
{
  cat "$setup"
  echo
  echo 'let out = stdout;;'
  # `tools/w1_hol_capture.ml` runs against the axiom-stamped kernel, whose
  # `axioms` is per theorem (`thm -> thm list`).  The plain kernel compiled here
  # exposes only the session registry (`unit -> thm list`).  Shadow it with the
  # session form so the extracted producer compiles unchanged; the mask is then
  # the session axiom set (the documented IX.57 caveat), not a per-theorem
  # dependency.
  echo 'let hol_session_axioms = axioms;;'
  echo 'let axioms (_:thm) = hol_session_axioms ();;'
  awk '/^let report_closed/{exit} /^let canon s =/{f=1} f{print}' \
    "$ROOT/tools/w1_hol_capture.ml"
  echo
  echo 'let capture_goal : term ='
  cat "$query"
  echo ';;'
  echo 'g capture_goal;;'
  echo '(try e ('
  cat "$answer"
  echo ') with exn -> (print_string "===TACTIC EXCEPTION===\n"; print_string (Printexc.to_string exn); print_string "\n"; p()));;'
  echo 'print_string "===RESIDUAL===\n";;'
  echo '(try let (_,gl,_) = hd (p()) in if gl = [] then (print_string "===CLOSED===\n"; report_structured "'"$theorem"'" capture_goal (top_thm())) else print_goalstack (p()) with _ -> ());;'
  echo 'print_string "===END===\n";;'
} > "$wd/capture.ml"
: > "$wd/capture.mli"

PP="camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I \"$H\" pa_j.cmo"
# The compile and link steps must be fatal on failure: a stale `capture.exe`
# from an earlier run must never be executed in place of a failed build.
( cd "$wd" \
  && "$B/ocamlc" -pp "$PP" -I "$H" -I +unix -c capture.mli 2>/dev/null \
  && OCAMLRUNPARAM=l=2000000000 "$B/ocamlopt.byte" -pp "$PP" -I "$H" -I +unix \
       -c "$H/hol_lib.cmxa" capture.ml -w -a > capture.compile.log 2>&1 ) \
  || { echo "COMPILE FAILED"; tail -20 "$wd/capture.compile.log"; exit 1; }
( cd "$wd" \
  && "$B/ocamlfind" ocamlopt -package zarith,unix -linkpkg "$H/hol_lib.cmxa" \
       -I "$H" capture.cmx -o capture.exe >/dev/null 2>&1 ) \
  || { echo "LINK FAILED"; exit 1; }

# The object files the preamble loads are relative to `objfiles`.
( cd "$BENCH/objfiles" \
  && "$ROOT/tools/cap.sh" --timeout "$CAP_TIMEOUT" "$CAP" -- "$wd/capture.exe" )
