#!/bin/bash
# XCII.62 — residual capture driver (T6.5.1); XCII.105 stamp3 wiring (T11.2.1/T11.3.3).
#
# Given a task, its architecture and a candidate answer (the tactic body that
# would be handed to `prove`), load the benchmark preamble, apply the candidate
# to the goal on HOL Light's goal stack, and print the residual goal stack: the
# exact goals, hypotheses and types that are left unresolved.
#
# This is the reproducible read-out the residual-directed discovery rests on.
# It uses the same HOL switch and `cap.sh` memory cap as the official evaluator.
#
# RETROSPECTIVE MODE ONLY (T11.18.1).  This driver reads the upstream proof file
# and retains every theorem preceding the target.  That is correct for replay
# and forbidden for independent synthesis: those earlier theorems can supply
# exactly the structure the experiment must withhold.  Independent synthesis
# uses `tools/sealed_capture.sh`, which does not read the upstream proof: the
# machine code comes from the ELF, the goal from the specification text, and
# the expected conclusion digest from
# `research/axis-a/expected-statements.csv`.
#
# The kernel is the **stamp3** build under `.bench/hol-light-stamp3`, and the
# preamble is the genuine XCII.34 replay harness under `.bench/xcii34/gen`:
# `x25_prelude_<arch>` (the real HOL Light library proofs, no `CHEAT_TAC`
# placeholders) plus `x25_defs` (the six modulus constants), then the task's own
# upstream proof prefix.  The benchmark's `retrieve-problem.py` setup is NOT
# used: it replaces library proofs with `CHEAT_TAC`, and in stamp3 `mk_thm`
# registers an axiom id, so the per-theorem stamp would be polluted with
# non-foundational ids.  The XCII.34 prelude keeps the registry at three.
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
# The stamp3 kernel: per-theorem `stamp_of th`, not the session registry.
H="$ROOT/.bench/hol-light-stamp3"
B="$H/_opam/bin"
BENCH="$ROOT/.bench/s2n-bignum-bench"
# The pristine pinned tree the upstream proofs name their ELF objects relative
# to.  The object digests in research/axis-a/artifact-bindings.csv are for these
# files, and the XCII.34 harness runs from here.
S2N="$ROOT/.bench/s2n-bignum"
# The genuine replay prelude modules (compiled against the stamp3 kernel).
PRELUDE="$ROOT/.bench/xcii34/gen"
task="$1"
arch="$2"
answer="$3"
CAP="${TEKMERION_CAPTURE_CAP:-16G}"
CAP_TIMEOUT="${TEKMERION_CAPTURE_TIMEOUT:-1800}"
# The theorem identity carried by the strict verdict line (T7.24).  It is the
# last dot-separated component of the task id.
theorem="${task##*.}"
# The defining upstream proof file (task id is <arch>.<base>.<THEOREM>).
base="$(printf '%s' "$task" | cut -d. -f2)"
proof="$S2N/$arch/proofs/$base.ml"

if [ ! -f "$answer" ]; then
  echo "answer file not found: $answer" >&2
  exit 2
fi
if [ ! -f "$proof" ]; then
  echo "upstream proof file not found: $proof" >&2
  exit 2
fi
if [ ! -f "$PRELUDE/x25_prelude_$arch.cmx" ] || [ ! -f "$PRELUDE/x25_defs.cmx" ]; then
  echo "XCII.34 prelude modules missing under $PRELUDE" >&2
  exit 2
fi

wd="$ROOT/.bench/residual_capture/$task"
mkdir -p "$wd"
if [ ! -f "$wd/$task/query.txt" ]; then
  ( cd "$BENCH" && python3 retrieve-problem.py retrieve --outputdir "$wd" --name "$task" >/dev/null ) \
    || { echo "RETRIEVE FAILED"; exit 1; }
fi
query="$wd/$task/query.txt"
[ -f "$query" ] || { echo "no query.txt for $task"; exit 1; }

# The task prefix: the upstream proof text before the target theorem, with the
# `needs` lines (already satisfied by x25_prelude) and the modulus definitions
# (already in x25_defs) removed.  This mirrors XCII.34 `gen_x34.py`
# `strip_prefix`.  The prefix defines the machine-code constant through
# `define_assert_from_elf`, so the producer can hash the actual ELF.
python3 - "$proof" "$theorem" "$wd/prefix.ml" <<'PY' || { echo "PREFIX FAILED"; exit 1; }
import re
import sys

proof, th, out = sys.argv[1], sys.argv[2], sys.argv[3]
MODULI = ["p_25519", "p_256", "p_256k1", "p_384", "p_521", "p_sm2"]
STRIP_NEEDS = {
    "arm/proofs/base.ml", "arm/proofs/consttime.ml",
    "arm/proofs/subroutine_signatures.ml",
    "x86/proofs/base.ml", "x86/proofs/consttime.ml",
    "x86/proofs/subroutine_signatures.ml",
}
lines = open(proof, errors="replace").readlines()
pat = re.compile(r"^let\s+" + re.escape(th) + r"\s*=\s*(?:time\s+)?prove\b")
hits = [i for i, line in enumerate(lines) if pat.match(line)]
if len(hits) != 1:
    sys.stderr.write("prefix: %s: %d target lines\n" % (th, len(hits)))
    sys.exit(3)
kept = []
for line in lines[: hits[0]]:
    m = re.match(r'\s*needs\s+"([^"]+)"\s*;;\s*$', line)
    if m:
        if m.group(1) not in STRIP_NEEDS:
            sys.stderr.write("prefix: unexpected needs %r\n" % m.group(1))
            sys.exit(4)
        continue
    m = re.match(r"\s*let\s+(" + "|".join(MODULI) + r")\s*=\s*new_definition\b", line)
    if m:
        if not line.rstrip().endswith(";;"):
            sys.stderr.write("prefix: multi-line modulus definition\n")
            sys.exit(5)
        continue
    kept.append(line)
open(out, "w").writelines(kept)
PY

export PATH="$B:/usr/bin:/bin"
export CAML_LD_LIBRARY_PATH="$H/_opam/lib/stublibs"
export LD_LIBRARY_PATH="$H/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu"
export OCAMLPATH="$H/_opam/lib"
export HOLLIGHT_DIR="$H"

# Build one OCaml unit: the genuine prelude module + the task prefix + the goal
# + the candidate + the residual dump.
#
# The structured `===VERDICT===` line has exactly one producer: the block in
# `tools/w1_hol_capture.ml` that defines `canon`, `sha256_hex`, `axiom_mask` and
# `report_structured`.  We extract that block verbatim into the generated unit
# (below) so this driver and the W1 driver cannot drift: there is no second
# implementation of the line here.  The block reads the axiom mask from
# `stamp_of th` (the stamp3 per-theorem stamp) and the object digest from the
# ELF file that `define_assert_from_elf "<mc>" "<path>"` consumed, hashed in
# this process.  TEKMERION_CAPTURE_SETUP points the producer at the upstream
# proof text it must scan for that path.
{
  echo 'open Hol_lib;;'
  echo 'open Hol_loader;;'
  echo "open X25_prelude_$arch;;"
  echo 'open X25_defs;;'
  echo
  cat "$wd/prefix.ml"
  echo
  echo 'let out = stdout;;'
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
  echo '(try let (_,gl,_) = hd (p()) in if gl = [] then (print_string "===CLOSED===\n"; report_structured "'"$theorem"'" capture_goal (top_thm())) else print_goalstack (p()) with _ -> ());;'  # allow-fail-open: the handler only suppresses the goal printer when the stack is unreadable; capture_outcome classifies a missing residual block as Unobservable, never as a zero residual
  echo 'print_string "===END===\n";;'
} > "$wd/capture.ml"
: > "$wd/capture.mli"

PP="camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I \"$H\" pa_j.cmo"
# The compile and link steps must be fatal on failure: a stale `capture.exe`
# from an earlier run must never be executed in place of a failed build.
( cd "$wd" \
  && "$B/ocamlc" -pp "$PP" -I "$H" -I "$PRELUDE" -I +unix -c capture.mli 2>/dev/null \
  && OCAMLRUNPARAM=l=2000000000 "$ROOT/tools/cap.sh" "$CAP" -- "$B/ocamlopt.byte" -pp "$PP" \
       -I "$H" -I "$PRELUDE" -I +unix \
       -c "$H/hol_lib.cmxa" capture.ml -w -a > capture.compile.log 2>&1 ) \
  || { echo "COMPILE FAILED"; tail -30 "$wd/capture.compile.log"; exit 1; }
( cd "$wd" \
  && "$ROOT/tools/cap.sh" "$CAP" -- "$B/ocamlfind" ocamlopt -package zarith,unix -linkpkg \
       "$H/hol_lib.cmxa" -I "$H" -I "$PRELUDE" \
       "$PRELUDE/x25_prelude_$arch.cmx" "$PRELUDE/x25_defs.cmx" capture.cmx -o capture.exe \
       >/dev/null 2>&1 ) \
  || { echo "LINK FAILED"; exit 1; }

# The object files the prefix loads are relative to the pinned tree.  The
# producer hashes the ELF from this working directory, so the digest is of the
# same bytes the artifact-bindings table records.
( cd "$S2N" \
  && TEKMERION_CAPTURE_SETUP="$proof" \
     "$ROOT/tools/cap.sh" --timeout "$CAP_TIMEOUT" "$CAP" -- "$wd/capture.exe" )
