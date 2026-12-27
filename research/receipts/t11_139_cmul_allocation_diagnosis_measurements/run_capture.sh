#!/bin/bash
# Measurement-only capture driver for an already-instrumented tactic.
#
# Derived from the saved `capture_emitted_core.sh` (T11.138 measurements); it
# does not re-emit, does not read protected proofs, and does not adjudicate a
# verdict.  It compiles `tools/tomont_memory_probe.ml` as `tek_mem_probe` and
# the supplied instrumented tactic into a throw-away capture unit, then runs it
# under tools/cap.sh.  The tactic/answer bytes fed here are the diagnostic copy
# named by `--tactic`.
set -u

ROOT="/mnt/1tb_kingston/Tekmerion"
H="$ROOT/.bench/hol-light-stamp3"
B="$H/_opam/bin"
PRELUDE="$ROOT/.bench/xcii34/gen"

task="" arch="x86" object="" query="" tactic="" workdir=""
CAP="${TEKMERION_CAPTURE_CAP:-4G}"
CAP_TIMEOUT="${TEKMERION_CAPTURE_TIMEOUT:-600}"
mc_name="" exec_name="" ctor="X86_MK_CORE_EXEC_RULE"

while [ "$#" -gt 0 ]; do
  case "$1" in
    --task) task="$2"; shift 2;;
    --arch) arch="$2"; shift 2;;
    --object) object="$2"; shift 2;;
    --query) query="$2"; shift 2;;
    --tactic) tactic="$2"; shift 2;;
    --workdir) workdir="$2"; shift 2;;
    --cap) CAP="$2"; shift 2;;
    --timeout) CAP_TIMEOUT="$2"; shift 2;;
    --mc-name) mc_name="$2"; shift 2;;
    --exec-name) exec_name="$2"; shift 2;;
    --ctor) ctor="$2"; shift 2;;
    -h|--help) sed -n '2,20p' "$0"; exit 0;;
    *) echo "run_capture: unknown argument $1" >&2; exit 2;;
  esac
done

for required in task object query tactic workdir; do
  eval "value=\${$required}"
  [ -n "$value" ] || { echo "run_capture: --$required is required" >&2; exit 2; }
done
[ -x "$H/hol.sh" ] || { echo "run_capture: kernel missing: $H" >&2; exit 2; }
[ -f "$object" ] || { echo "run_capture: object not found: $object" >&2; exit 2; }
[ -f "$query" ] || { echo "run_capture: query not found: $query" >&2; exit 2; }
[ -f "$tactic" ] || { echo "run_capture: tactic not found: $tactic" >&2; exit 2; }
[ -f "$PRELUDE/x25_prelude_$arch.cmx" ] || { echo "run_capture: prelude missing" >&2; exit 1; }

theorem="${task##*.}"
base="$(printf '%s' "$task" | cut -d. -f2)"
[ -n "$mc_name" ] || mc_name="${base}_mc"
trim_name="${mc_name%_mc}_tmc"
[ -n "$exec_name" ] || exec_name="$(printf '%s' "$base" | tr '[:lower:]' '[:upper:]')_EXEC"

workdir="$(realpath -m "$workdir")"
object_abs="$(realpath -m "$object")"
query_abs="$(realpath -m "$query")"
tactic_abs="$(realpath -m "$tactic")"
prelude="$(realpath -m "$PRELUDE")"
mkdir -p "$workdir"
tactic_fed="$workdir/tactic.fed"
cp -- "$tactic_abs" "$tactic_fed"
echo "=== tactic ==="
echo "tactic=$tactic_abs sha256=$(sha256sum "$tactic_abs" | cut -d' ' -f1) bytes=$(wc -c < "$tactic_abs")"
echo "tactic_fed=$tactic_fed sha256=$(sha256sum "$tactic_fed" | cut -d' ' -f1)"

PP="camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I \"$H\" pa_j.cmo"
export PATH="$B:/usr/bin:/bin"
export CAML_LD_LIBRARY_PATH="$H/_opam/lib/stublibs"
export LD_LIBRARY_PATH="$H/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu"
export OCAMLPATH="$H/_opam/lib"
export HOLLIGHT_DIR="$H"

cp -- "$ROOT/tools/tomont_memory_probe.ml" "$workdir/tek_mem_probe.ml"

# Build the measurement probe module (module name Tek_mem_probe).
( cd "$workdir" \
  && { "$B/ocamlc" -pp "$PP" -I "$H" -I "$prelude" -I +unix -c tek_mem_probe.mli 2>/dev/null || true
       OCAMLRUNPARAM=l=2000000000 "$ROOT/tools/cap.sh" "$CAP" -- "$B/ocamlopt.byte" -pp "$PP" \
         -I "$H" -I "$prelude" -I +unix \
         -c "$workdir/tek_mem_probe.ml" -w -a ; } > probe.compile.log 2>&1 ) \
  || { echo "PROBE COMPILE FAILED"; tail -40 "$workdir/probe.compile.log"; exit 1; }

{
  echo 'open Hol_lib;;'
  echo 'open Hol_loader;;'
  echo "open X25_prelude_$arch;;"
  echo 'open X25_defs;;'
  echo "let $mc_name = define_from_elf \"$mc_name\" \"$object_abs\";;"
  echo "let $trim_name = define_trimmed \"$trim_name\" $mc_name;;"
  echo "let $exec_name = $ctor $trim_name;;"
  echo 'let capture_goal : term ='
  cat "$query_abs"
  echo ';;'
  echo 'g capture_goal;;'
  echo 'let tek_mem_tactic = ('
  cat "$tactic_fed"
  echo ');;'
  echo '(try e tek_mem_tactic with exn -> (print_string "===TACTIC EXCEPTION===\n"; print_string (Printexc.to_string exn); print_string "\n"; p()));;'
  echo 'print_string "===RESIDUAL===\n";;'
  echo '(try let (_,gl,_) = hd (p()) in if gl = [] then print_string "===CLOSED===\n" else print_goalstack (p()) with exn -> (print_string "===EXTRACTION FAILURE===\n"; print_string (Printexc.to_string exn); print_string "\n"));;'
  echo 'print_string "===END===\n";;'
} > "$workdir/capture.ml"
: > "$workdir/capture.mli"

( cd "$workdir" \
  && { "$B/ocamlc" -pp "$PP" -I "$H" -I "$prelude" -I "$workdir" -I +unix -c capture.mli \
       && OCAMLRUNPARAM=l=2000000000 "$ROOT/tools/cap.sh" "$CAP" -- "$B/ocamlopt.byte" -pp "$PP" \
            -I "$H" -I "$prelude" -I "$workdir" -I +unix \
            -c "$H/hol_lib.cmxa" capture.ml -w -a ; } > capture.compile.log 2>&1 ) \
  || { echo "COMPILE FAILED"; tail -60 "$workdir/capture.compile.log"; exit 1; }
( cd "$workdir" \
  && "$ROOT/tools/cap.sh" "$CAP" -- "$B/ocamlfind" ocamlopt -package zarith,unix -linkpkg \
       "$H/hol_lib.cmxa" -I "$H" -I "$prelude" -I "$workdir" \
       "$prelude/x25_prelude_$arch.cmx" "$prelude/x25_defs.cmx" \
       "$workdir/tek_mem_probe.cmx" "$workdir/capture.cmx" -o "$workdir/capture.exe" \
       > link.log 2>&1 ) \
  || { echo "LINK FAILED"; tail -60 "$workdir/link.log"; exit 1; }

console="$workdir/emitted.console"
( cd "$workdir" \
  && "$ROOT/tools/cap.sh" --timeout "$CAP_TIMEOUT" "$CAP" -- "$workdir/capture.exe" ) \
  > "$console" 2>&1
run_rc=$?
echo "=== capture exit rc=$run_rc ==="
tail -n 30 "$console"
exit "$run_rc"
