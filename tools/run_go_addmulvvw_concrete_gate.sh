#!/bin/bash
# tools/run_go_addmulvvw_concrete_gate.sh -- T11.63.4.1 / T11.64.3
#
# Compile, link and run tools/go_addmulvvw_concrete_gate.ml under
# `tools/cap.sh 12G`, one process at a time.  Nothing is emitted or sealed.
#
# Usage:
#   tools/run_go_addmulvvw_concrete_gate.sh                # selftest: old rejected, r2 accepted
#   tools/run_go_addmulvvw_concrete_gate.sh --selftest OLD NEW
#   tools/run_go_addmulvvw_concrete_gate.sh --selftest-reconstruct OLD NEW
#   tools/run_go_addmulvvw_concrete_gate.sh --freeze-check FILE
#   tools/run_go_addmulvvw_concrete_gate.sh --structure-check FILE
#   tools/run_go_addmulvvw_concrete_gate.sh --whole-check FILE
#   tools/run_go_addmulvvw_concrete_gate.sh --dump FILE
#   tools/run_go_addmulvvw_concrete_gate.sh --mutate [R2PATH [MUTDIR]]
#   tools/run_go_addmulvvw_concrete_gate.sh --selfcheck R2PATH R3PATH
#   tools/run_go_addmulvvw_concrete_gate.sh --selftest-escapes FILE
#   tools/run_go_addmulvvw_concrete_gate.sh --selftest-m5-variant [R2PATH]
#   tools/run_go_addmulvvw_concrete_gate.sh --selftest-interpretation [R2PATH]
#
# T11.70: `--dispatch-fact FILE` (default research/specs/
# go-addmulvvw-dispatch.tsv, override with DISPATCH_FACT) is passed to every
# run and supplies obligation (ii), the decoded compare byte.
#
# --whole-check exits with the statement's verdict (T11.68.1b), not with the
# run's completion: REFUTED=1, WITNESSED=0, VACUOUS=1, UNSUPPORTED=2,
# UNRESOLVED=2.
#
# Environment:
#   HOL_LIGHT_DIR  stamped HOL Light directory (default .bench/hol-light-stamp3)
#   WORKDIR        build directory (default .bench/go-addmulvvw-concrete-gate)
#   CAPMEM         address-space cap (default 12G)
#   RUNTO          run timeout in seconds (default 600)
#
# Exit status: the gate's own exit status.  --selftest/--freeze-check exit 0
# iff their expectation holds; --whole-check exits with the verdict's code.
set -u

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
H="${HOL_LIGHT_DIR:-$ROOT/.bench/hol-light-stamp3}"
B="$H/_opam/bin"
GATE="$ROOT/tools/go_addmulvvw_concrete_gate.ml"
OLD="$ROOT/research/specs/go-addmulvvw-statement.txt"
NEW="$ROOT/research/specs/go-addmulvvw-statement-r3.txt"
MUTDIR_DEFAULT="$ROOT/research/specs/mutants"
FACT="${DISPATCH_FACT:-$ROOT/research/specs/go-addmulvvw-dispatch.tsv}"
WORK="${WORKDIR:-$ROOT/.bench/go-addmulvvw-concrete-gate}"
CAPMEM="${CAPMEM:-12G}"
RUNTO="${RUNTO:-600}"

# Mode: choose the gate arguments and the files whose digests are printed.
if [ "$#" -eq 0 ]; then
  MODE_ARGS=(--selftest "$OLD" "$NEW")
  STAMPS=("$OLD" "$NEW")
else
  case "$1" in
    --selftest|--selftest-reconstruct)
      if [ "$#" -eq 1 ]; then
        MODE_ARGS=("$1" "$OLD" "$NEW")
        STAMPS=("$OLD" "$NEW")
      elif [ "$#" -eq 3 ]; then
        MODE_ARGS=("$1" "$(realpath -m "$2")" "$(realpath -m "$3")")
        STAMPS=("$(realpath -m "$2")" "$(realpath -m "$3")")
      else
        echo "usage: $0 $1 [OLD NEW]" >&2; exit 2
      fi
      ;;
    --freeze-check|--structure-check|--whole-check|--dump)
      [ "$#" -eq 2 ] || { echo "usage: $0 $1 FILE" >&2; exit 2; }
      FC="$(realpath -m "$2")"
      MODE_ARGS=("$1" "$FC")
      STAMPS=("$FC")
      ;;
    --mutate)
      R2="$(realpath -m "${2:-$NEW}")"
      MUTDIR="$(realpath -m "${3:-$MUTDIR_DEFAULT}")"
      mkdir -p "$MUTDIR"
      MODE_ARGS=(--mutate "$R2" "$MUTDIR")
      STAMPS=("$R2")
      ;;
    --selftest-m5-variant)
      R2="$(realpath -m "${2:-$NEW}")"
      MODE_ARGS=(--selftest-m5-variant "$R2")
      STAMPS=("$R2")
      ;;
    --selfcheck)
      [ "$#" -eq 3 ] || { echo "usage: $0 --selfcheck R2PATH R3PATH" >&2; exit 2; }
      R2="$(realpath -m "$2")"
      R3="$(realpath -m "$3")"
      MODE_ARGS=(--selfcheck "$R2" "$R3")
      STAMPS=("$R2" "$R3")
      ;;
    --selftest-partition-old)
      [ "$#" -eq 2 ] || { echo "usage: $0 --selftest-partition-old FILE" >&2; exit 2; }
      FC="$(realpath -m "$2")"
      MODE_ARGS=(--selftest-partition-old "$FC")
      STAMPS=("$FC")
      ;;
    --selftest-escapes)
      [ "$#" -eq 2 ] || { echo "usage: $0 --selftest-escapes FILE" >&2; exit 2; }
      FC="$(realpath -m "$2")"
      MODE_ARGS=(--selftest-escapes "$FC")
      STAMPS=("$FC" "$FACT")
      ;;
    --selftest-interpretation)
      R2="$(realpath -m "${2:-$NEW}")"
      MODE_ARGS=(--selftest-interpretation "$R2")
      STAMPS=("$R2")
      ;;
    *)
      echo "usage: $0 [--selftest OLD NEW | --selftest-reconstruct OLD NEW | --freeze-check FILE | --structure-check FILE | --whole-check FILE | --dump FILE | --mutate [R2PATH [MUTDIR]] | --selfcheck R2PATH R3PATH | --selftest-partition-old FILE | --selftest-escapes FILE | --selftest-m5-variant [R2PATH] | --selftest-interpretation [R2PATH]]" >&2
      exit 2
      ;;
  esac
fi

mkdir -p "$WORK"
WORK="$(realpath -m "$WORK")"

# T11.70.4: inject the decoded dispatch fact (obligation ii) before the mode.
MODE_ARGS=(--dispatch-fact "$FACT" "${MODE_ARGS[@]}")

# The gate file is self-contained (only hol_lib); use it as the replay source.
cp "$GATE" "$WORK/replay.ml"
: > "$WORK/replay.mli"

PP="camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I \"$H\" pa_j.cmo"
export PATH="$B:/usr/bin:/bin"
export CAML_LD_LIBRARY_PATH="$H/_opam/lib/stublibs"
export LD_LIBRARY_PATH="$H/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu"
export OCAMLPATH="$H/_opam/lib"
export HOLLIGHT_DIR="$H"

echo "=== free -g (before) ==="
free -g | head -2
echo "=== sha256 of the statement(s) under test ==="
sha256sum "${STAMPS[@]}"
echo "=== compile ==="
( cd "$WORK" \
  && "$B/ocamlc" -pp "$PP" -I "$H" -I +unix -c replay.mli \
  && OCAMLRUNPARAM=l=2000000000 "$ROOT/tools/cap.sh" "$CAPMEM" -- "$B/ocamlopt.byte" -pp "$PP" \
       -I "$H" -I +unix -c "$H/hol_lib.cmxa" replay.ml -w -a ) \
  > "$WORK/compile.log" 2>&1 || { echo "COMPILE FAILED"; tail -40 "$WORK/compile.log"; exit 1; }
echo "=== link ==="
( cd "$WORK" \
  && "$ROOT/tools/cap.sh" "$CAPMEM" -- "$B/ocamlfind" ocamlopt -package zarith,unix -linkpkg \
       "$H/hol_lib.cmxa" -I "$H" replay.cmx -o replay.exe \
       >/dev/null 2>&1 ) || { echo "LINK FAILED"; exit 1; }

echo "=== run: tools/cap.sh --timeout $RUNTO $CAPMEM -- replay.exe ${MODE_ARGS[*]} ==="
( cd "$WORK" && "$ROOT/tools/cap.sh" --timeout "$RUNTO" "$CAPMEM" -- "$WORK/replay.exe" "${MODE_ARGS[@]}" ) \
  > "$WORK/console.log" 2>&1
rc=$?
echo "=== gate output (GATE/VEC/VERDICT/MUT*/=== lines) ==="
grep -E '^(GATE |FORM |VEC |VERDICT |WHOLE |WHOLE_ALIAS |WHOLE_TABLE |WHOLE_VERDICT |WHOLE_FORM |WHOLE_REFUSAL |POSTBLOCK |PARSED_POST |PARSE_REFUSAL |PRE_CENSUS |KPRE |DUMPVEC |MUTANT |MUTROW |M6_DEMO |TAXONOMY |VACUOUS_CONTRACT |M7_|M8 |M9_|STATE_KEYING|EXISTENTIAL_TAXONOMY|READ_STRUCTURE|PARSE_POST|PARSEPOST|EQUIVALENT|SURVIVOR|UNPARSEABLE|MUTATE_RESULT|DECISION_CONTROL|DECISION_DEFECT|M4_DECISION|M5_VARIANT|SELFCHECK|PARTITION|INTERPRETATION_GATE|STRUCTURE|PATH_PARTITION|ESCAPE |=== |  RESIDUE |  WITNESS |  REASON |  FORCED )' "$WORK/console.log" || true
echo "=== cap.sh resource line (run step) ==="
grep '^cap.sh:' "$WORK/console.log" || true
echo "=== replay exit rc=$rc ==="
echo "(full raw log: $WORK/console.log)"
exit $rc
