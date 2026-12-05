#!/bin/bash
# capture_emitted.sh -- measure the subgoal count of the tactic the emitter
# actually produces (T11.29.2).
#
# The XCII.151/152 captures applied a fixed, hand-written candidate, so their
# residual counts described that candidate and not the emitter's output.  This
# driver runs `emit` for the target, feeds *its* tactic into the stamped kernel,
# and reports the residual subgoal count of that artifact.  If the emitter
# refuses before writing a tactic (the normal `--mode answer` behaviour for a
# task with no complete close), the count is reported as `unknown` together with
# the exact refusal -- it is never replaced by an older candidate's number.
#
# The environment is the same sealed one the XCII.150-152 captures used:
#   * the stamp3 kernel at .bench/hol-light-stamp3 (no rebuild);
#   * the genuine replay prelude x25_prelude_<arch> + x25_defs;
#   * zero or more extra lemma files (e.g. the XCII.151 exit-bridge algebra);
#   * the machine code from the object (`define_from_elf`), not the upstream
#     proof file, which is not on the load path.
#
# Every process is memory-capped through tools/cap.sh; one capture at a time.
#
# Usage:
#   tools/capture_emitted.sh --task <task> --arch <arm|x86> \
#       --object <file> --query <file> [--mode answer|partial] \
#       [--prelude <dir>] [--lemmas <file>]... [--cap 12G] [--timeout 2400] \
#       [--workdir <dir>] [--mc-name <name>] [--exec-name <name>] \
#       [--emit-bin <path>]
#
# Exit status: 0 when the emitted tactic ran and left a countable residual,
# 3 when `emit` refused before producing a tactic, 1 on a capture/build failure,
# 2 on bad arguments or missing inputs.
set -u

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
H="$ROOT/.bench/hol-light-stamp3"
B="$H/_opam/bin"
CAP="${TEKMERION_CAPTURE_CAP:-12G}"
CAP_TIMEOUT="${TEKMERION_CAPTURE_TIMEOUT:-2400}"

task="" arch="" mode="answer" object="" query=""
prelude="$ROOT/.bench/xcii34/gen"
lemmas=()
workdir="" mc_name="" exec_name=""
emit_bin="$ROOT/target/debug/emit"

while [ "$#" -gt 0 ]; do
  case "$1" in
    --task) task="$2"; shift 2;;
    --arch) arch="$2"; shift 2;;
    --mode) mode="$2"; shift 2;;
    --object) object="$2"; shift 2;;
    --query) query="$2"; shift 2;;
    --prelude) prelude="$2"; shift 2;;
    --lemmas) lemmas+=("$2"); shift 2;;
    --cap) CAP="$2"; shift 2;;
    --timeout) CAP_TIMEOUT="$2"; shift 2;;
    --workdir) workdir="$2"; shift 2;;
    --mc-name) mc_name="$2"; shift 2;;
    --exec-name) exec_name="$2"; shift 2;;
    --emit-bin) emit_bin="$2"; shift 2;;
    -h|--help) sed -n '2,40p' "$0"; exit 0;;
    *) echo "capture_emitted: unknown argument $1" >&2; exit 2;;
  esac
done

for required in task arch object query; do
  eval "value=\${$required}"
  [ -n "$value" ] || { echo "capture_emitted: --$required is required" >&2; exit 2; }
done
case "$arch" in
  arm|x86) ;;
  *) echo "capture_emitted: unsupported architecture '$arch' (supported: arm, x86)" >&2; exit 2;;
esac
case "$mode" in
  answer|partial) ;;
  *) echo "capture_emitted: --mode must be answer or partial" >&2; exit 2;;
esac
[ -x "$H/hol.sh" ] || { echo "capture_emitted: stamp3 kernel missing: $H" >&2; exit 2; }
[ -x "$emit_bin" ] || { echo "capture_emitted: emitter missing: $emit_bin (cargo build --offline --bin emit)" >&2; exit 2; }
[ -f "$object" ] || { echo "capture_emitted: object not found: $object" >&2; exit 2; }
[ -f "$query" ] || { echo "capture_emitted: query not found: $query" >&2; exit 2; }
[ -f "$prelude/x25_prelude_$arch.cmx" ] || { echo "capture_emitted: prelude missing: $prelude" >&2; exit 2; }
[ -f "$prelude/x25_defs.cmx" ] || { echo "capture_emitted: x25_defs missing: $prelude" >&2; exit 2; }
for lemma in "${lemmas[@]:-}"; do
  [ -z "$lemma" ] || [ -f "$lemma" ] || { echo "capture_emitted: lemma not found: $lemma" >&2; exit 2; }
done

theorem="${task##*.}"
base="$(printf '%s' "$task" | cut -d. -f2)"
exec_ctor="" trim_name=""
case "$arch" in
  arm)
    [ -n "$mc_name" ] || mc_name="${base}_mc"
    exec_ctor="ARM_MK_EXEC_RULE"
    ;;
  x86)
    case "$theorem" in
      *WINDOWS*) [ -n "$mc_name" ] || mc_name="${base}_windows_mc";;
      *) [ -n "$mc_name" ] || mc_name="${base}_mc";;
    esac
    case "$mc_name" in
      *_mc) trim_name="${mc_name%_mc}_tmc";;
      *) trim_name="${mc_name}_tmc";;
    esac
    exec_ctor="X86_MK_EXEC_RULE"
    ;;
esac
[ -n "$exec_name" ] || exec_name="$(printf '%s' "$base" | tr '[:lower:]' '[:upper:]')_EXEC"

[ -n "$workdir" ] || workdir="$ROOT/.bench/capture_emitted/$task"
workdir="$(realpath -m "$workdir")"
prelude="$(realpath -m "$prelude")"
mkdir -p "$workdir"
object_abs="$(realpath -m "$object")"
query_abs="$(realpath -m "$query")"
tactic_file="$workdir/emitted.tactic"

# --- 1. Ask the emitter for the target's tactic -------------------------------
echo "=== emitter ==="
echo "\$ emit --task $task --mode $mode --out $tactic_file"
if [ "$mode" = "partial" ]; then
  # The partial candidate is opt-in inside the emitter (`TEKMERION_PARTIAL`).
  TEKMERION_PARTIAL=1 "$emit_bin" --task "$task" --mode "$mode" --out "$tactic_file" \
    > "$workdir/emit.stdout" 2> "$workdir/emit.stderr"
else
  "$emit_bin" --task "$task" --mode "$mode" --out "$tactic_file" \
    > "$workdir/emit.stdout" 2> "$workdir/emit.stderr"
fi
emit_rc=$?
tail -n 5 "$workdir/emit.stdout"
if [ "$emit_rc" -ne 0 ]; then
  echo "=== emit refused (rc=$emit_rc) ==="
  cat "$workdir/emit.stderr"
  echo
  echo "EMITTED_SUBGOALS=unknown reason=the emitter refused before producing a tactic (rc=$emit_rc)"
  exit 3
fi
if [ ! -s "$tactic_file" ]; then
  echo "EMITTED_SUBGOALS=unknown reason=the emitter exited 0 but wrote no tactic"
  exit 3
fi
echo "emitted tactic: $tactic_file bytes=$(wc -c < "$tactic_file") sha256=$(sha256sum "$tactic_file" | cut -d' ' -f1)"

# --- 2. Build the sealed capture around the emitted tactic --------------------
{
  echo 'open Hol_lib;;'
  echo 'open Hol_loader;;'
  echo "open X25_prelude_$arch;;"
  echo 'open X25_defs;;'
  for lemma in "${lemmas[@]:-}"; do
    [ -z "$lemma" ] || cat "$lemma"
  done
  if [ "$arch" = "x86" ]; then
    echo "let $mc_name = define_from_elf \"$mc_name\" \"$object_abs\";;"
    echo "let $trim_name = define_trimmed \"$trim_name\" $mc_name;;"
    echo "let $exec_name = $exec_ctor $trim_name;;"
  else
    echo "let $mc_name = define_from_elf \"$mc_name\" \"$object_abs\";;"
    echo "let $exec_name = $exec_ctor $mc_name;;"
  fi
  echo 'let capture_goal : term ='
  cat "$query_abs"
  echo ';;'
  echo 'g capture_goal;;'
  echo '(try e ('
  cat "$tactic_file"
  echo ') with exn -> (print_string "===TACTIC EXCEPTION===\n"; print_string (Printexc.to_string exn); print_string "\n"; p()));;'
  echo 'print_string "===RESIDUAL===\n";;'
  echo '(try let (_,gl,_) = hd (p()) in if gl = [] then print_string "===CLOSED===\n" else print_goalstack (p()) with _ -> ());;'
  echo 'print_string "===END===\n";;'
} > "$workdir/capture.ml"
: > "$workdir/capture.mli"

PP="camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I \"$H\" pa_j.cmo"
export PATH="$B:/usr/bin:/bin"
export CAML_LD_LIBRARY_PATH="$H/_opam/lib/stublibs"
export LD_LIBRARY_PATH="$H/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu"
export OCAMLPATH="$H/_opam/lib"
export HOLLIGHT_DIR="$H"

( cd "$workdir" \
  && { "$B/ocamlc" -pp "$PP" -I "$H" -I "$prelude" -I +unix -c capture.mli \
       && OCAMLRUNPARAM=l=2000000000 "$ROOT/tools/cap.sh" "$CAP" -- "$B/ocamlopt.byte" -pp "$PP" \
            -I "$H" -I "$prelude" -I +unix \
            -c "$H/hol_lib.cmxa" capture.ml -w -a ; } > capture.compile.log 2>&1 ) \
  || { echo "COMPILE FAILED"; tail -40 "$workdir/capture.compile.log"; exit 1; }
( cd "$workdir" \
  && "$ROOT/tools/cap.sh" "$CAP" -- "$B/ocamlfind" ocamlopt -package zarith,unix -linkpkg \
       "$H/hol_lib.cmxa" -I "$H" -I "$prelude" \
       "$prelude/x25_prelude_$arch.cmx" "$prelude/x25_defs.cmx" capture.cmx -o capture.exe \
       >/dev/null 2>&1 ) \
  || { echo "LINK FAILED"; exit 1; }

# --- 3. Run it and count the residual ---------------------------------------
console="$workdir/emitted.console"
( cd "$workdir" && "$ROOT/tools/cap.sh" --timeout "$CAP_TIMEOUT" "$CAP" -- "$workdir/capture.exe" ) \
  > "$console" 2>&1
run_rc=$?
echo "=== capture exit rc=$run_rc ==="
if grep -q '===TACTIC EXCEPTION===' "$console"; then
  sed -n '/===TACTIC EXCEPTION===/,/===RESIDUAL===/p' "$console"
fi
if grep -q '===CLOSED===' "$console"; then
  grep '===RESIDUAL===' -A3 "$console" | tail -n 4
  echo "EMITTED_SUBGOALS=0 (closed)"
  exit 0
fi
count="$(sed -n 's/^\([0-9][0-9]*\) subgoals\?.*/\1/p' "$console" | tail -n 1)"
if [ -n "$count" ]; then
  grep '===RESIDUAL===' -A3 "$console" | tail -n 4
  echo "EMITTED_SUBGOALS=$count"
  exit 0
fi
echo "EMITTED_SUBGOALS=unknown reason=the emitted tactic did not reach a countable residual (see $console)"
exit 1
