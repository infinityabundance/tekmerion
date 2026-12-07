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
# The measurement is classified by `capture_outcome`, a strict typed adjudicator
# (T11.30.1/T11.31.1).  It returns Closed only for a structured checked verdict
# *and* an admitted adjudication; a non-zero exit or a tactic exception is
# ProcessFailed/TacticFailed and is never a countable residual.  The residual
# count is read only inside the unique final `===RESIDUAL=== … ===END===` block.
#
# Every record carries two identities (T11.31.2/T11.31.3):
#   P = ProblemContextId = H(binary, specification, logical environment, kernel)
#   A = AttemptId        = H(P, candidate, execution environment)
# P is stable across refinement attempts; A additionally binds the candidate,
# the Rust emitter executable, the linked native objects and the compiler.  The
# logical environment (prelude + lemma files) is hashed in load order and is
# never sorted: OCaml declaration order can change meaning.
#
# Usage:
#   tools/capture_emitted.sh --task <task> --arch <arm|x86> \
#       --object <file> --query <file> [--mode answer|partial] \
#       [--prelude <dir>] [--lemmas <file>]... [--cap 12G] [--timeout 2400] \
#       [--workdir <dir>] [--mc-name <name>] [--exec-name <name>] \
#       [--emit-bin <path>] [--outcome-bin <path>] \
#       [--conclusion-sha256 <hex>] [--object-sha256 <hex>] \
#       [--answer <file>] [--adjudicator <path>]
#
# Exit status: 0 only when the outcome is `Closed`.  A residual is 20, a tactic
# failure 21, a process failure 22, an unobservable capture 23 (always non-zero);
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
outcome_bin="$ROOT/target/debug/capture_outcome"
conclusion_sha="" object_sha="" answer_file="" adjudicator="$ROOT/target/debug/adjudicate"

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
    --outcome-bin) outcome_bin="$2"; shift 2;;
    --conclusion-sha256) conclusion_sha="$2"; shift 2;;
    --object-sha256) object_sha="$2"; shift 2;;
    --answer) answer_file="$2"; shift 2;;
    --adjudicator) adjudicator="$2"; shift 2;;
    -h|--help) sed -n '2,60p' "$0"; exit 0;;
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
[ -x "$outcome_bin" ] || { echo "capture_emitted: outcome adjudicator missing: $outcome_bin (cargo build --offline --bin capture_outcome)" >&2; exit 2; }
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
  # It is built from the same object/query the capture binds, so forward them
  # explicitly instead of relying on a problem-set lookup; the op token is the
  # object stem without the `bignum_` prefix.
  TEKMERION_PARTIAL=1 "$emit_bin" \
    --object "$object_abs" --query "$query_abs" --theorem "$theorem" \
    --op "${base#bignum_}" --mode "$mode" --out "$tactic_file" \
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

# --- 1b. Bind the two identities (T11.31.2/T11.31.3) ------------------------
# P = H(binary, specification, logical environment, kernel) is stable across
# refinement attempts.  A = H(P, candidate, execution environment) adds the
# candidate, the Rust emitter executable, the linked native objects and the
# compiler.  The logical environment is recorded in load order: prelude, defs,
# then every lemma in the order given on the command line.  It is deliberately
# not sorted, because OCaml declaration order can change meaning.
context_dir="$workdir/context-key"
mkdir -p "$context_dir"
library_manifest="$context_dir/library.manifest"
kernel_manifest="$context_dir/kernel.manifest"
execution_manifest="$context_dir/execution.manifest"

# The toolchain the manifests are resolved against.  It is exported before the
# manifests are written so `ocamlfind ocamlopt -where` and the compiler version
# are read from the same toolchain the capture links with.
PP="camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I \"$H\" pa_j.cmo"
export PATH="$B:/usr/bin:/bin"
export CAML_LD_LIBRARY_PATH="$H/_opam/lib/stublibs"
export LD_LIBRARY_PATH="$H/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu"
export OCAMLPATH="$H/_opam/lib"
export HOLLIGHT_DIR="$H"

# write_manifest <kind> <output> <args...>
#
# `capture_outcome manifest` records the closure status explicitly (T11.33.2):
#   * every `--hash` component is expected; if it cannot be read the manifest
#     records `missing=<path>` and the tool exits 5.  That is an error, not a
#     skip: the capture is refused rather than bound to an incomplete
#     environment.
#   * every `--unhashed` component is declared out of scope; the closure is
#     then `open` and the tool exits 4.  The capture may proceed, but its
#     identity binds the openness — it is never silently assumed closed.
write_manifest() {
  local kind="$1" output="$2"; shift 2
  "$outcome_bin" manifest --kind "$kind" --output "$output" "$@"
  local rc=$?
  case "$rc" in
    0) echo "MANIFEST_${kind}=complete";;
    4)
      echo "MANIFEST_${kind}=open"
      grep '^unhashed=' "$output" || true  # allow-fail-open: grep exit 1 means "no unhashed lines"; the manifest rc (0/4/5) already classified the closure, and a real manifest failure exits above
      ;;
    *)
      echo "capture_emitted: the ${kind} manifest cannot be closed (rc=$rc)" >&2
      cat "$output" >&2
      exit 1
      ;;
  esac
}

# Logical environment, in load order.  Each `.cmx` is hashed with its `.cmi`
# and native `.o` so the interface and the linked object are bound together.
library_args=(--hash "$prelude/x25_prelude_$arch.cmx"
              --hash "$prelude/x25_prelude_$arch.cmi"
              --hash "$prelude/x25_prelude_$arch.o"
              --hash "$prelude/x25_defs.cmx"
              --hash "$prelude/x25_defs.cmi"
              --hash "$prelude/x25_defs.o")
for lemma in "${lemmas[@]:-}"; do
  [ -z "$lemma" ] || library_args+=(--hash "$lemma")
done
write_manifest library "$library_manifest" "${library_args[@]}"

# Kernel image.
write_manifest kernel "$kernel_manifest" \
  --hash "$H/hol.sh" --hash "$H/hol_lib.cmxa" --hash "$H/hol_lib.cmi" --hash "$H/hol_lib.a"

# Execution environment: the emitter, the compiler that actually links, the
# linked archives and the native objects.  The findlib stdlib interfaces, the
# system linker and libc are not hashed; they are declared, so the closure is
# honestly `open` rather than silently assumed complete.
stdlib_where="$("$B/ocamlfind" ocamlopt -where 2>/dev/null)" \
  || { echo "capture_emitted: cannot resolve the findlib stdlib path" >&2; exit 1; }
execution_args=(--hash "$emit_bin"
                --hash "$B/ocamlopt.byte"
                --hash "$B/ocamlopt"
                --hash "$H/hol_lib.cmxa"
                --hash "$H/hol_lib.a"
                --hash "$prelude/x25_prelude_$arch.cmx"
                --hash "$prelude/x25_prelude_$arch.cmi"
                --hash "$prelude/x25_prelude_$arch.o"
                --hash "$prelude/x25_defs.cmx"
                --hash "$prelude/x25_defs.cmi"
                --hash "$prelude/x25_defs.o"
                --hash "$stdlib_where/libasmrun.a"
                --hash "$H/_opam/lib/zarith/libzarith.a"
                --note "compiler_version=$("$B/ocamlopt.byte" -version 2>/dev/null)"
                --note "linker=$("$B/ocamlfind" ocamlopt -version 2>/dev/null)"
                --note "findlib_stdlib=$stdlib_where"
                --unhashed "findlib-stdlib-interfaces:$stdlib_where"
                --unhashed "system-linker:$(command -v ld || echo ld)"
                --unhashed "system-libc")
write_manifest execution "$execution_manifest" "${execution_args[@]}"
context_line="$("$outcome_bin" context-key \
  --binary "$object_abs" --specification "$query_abs" --candidate "$tactic_file" \
  --library "$library_manifest" --kernel "$kernel_manifest" --execution "$execution_manifest")" \
  || { echo "capture_emitted: could not compute the identities" >&2; exit 1; }
problem_id="$(printf '%s\n' "$context_line" | sed -n 's/^P=//p')"
attempt_id="$(printf '%s\n' "$context_line" | sed -n 's/^A=//p')"
for identity in "$problem_id" "$attempt_id"; do
  case "$identity" in
    ''|*[!0-9a-fA-F]*) echo "capture_emitted: bad identity '$identity'" >&2; exit 1;;
  esac
  [ "${#identity}" -eq 64 ] || { echo "capture_emitted: identity is not a SHA-256 digest" >&2; exit 1; }
done
echo "CAPTURE_PROBLEM_ID=$problem_id"
echo "CAPTURE_ATTEMPT_ID=$attempt_id"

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
  echo '(try let (_,gl,_) = hd (p()) in if gl = [] then print_string "===CLOSED===\n" else print_goalstack (p()) with exn -> (print_string "===EXTRACTION FAILURE===\n"; print_string (Printexc.to_string exn); print_string "\n"));;'
  echo 'print_string "===END===\n";;'
} > "$workdir/capture.ml"
: > "$workdir/capture.mli"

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

# --- 3. Run it and classify the outcome (T11.30.1) ---------------------------
# The decision is made by `capture_outcome`, not here.  The old tail returned a
# residual count even after a non-zero exit and printed tactic exceptions without
# rejecting the measurement; both are now typed failures.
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
fi

# An adjudication is required before anything may be called Closed.  It is opt-in
# because the emitted-capture flow normally carries no structured verdict: the
# tactic is applied directly and usually leaves a residual.  When a verdict and
# the independently prepared digests are supplied, run the adjudicator and let
# `capture_outcome` require its admission.
adjudicate_args=""
if grep -q '===VERDICT===' "$console"; then
  if [ -n "$conclusion_sha" ] && [ -n "$object_sha" ] && [ -x "$adjudicator" ]; then
    [ -n "$answer_file" ] || answer_file="$tactic_file"
    "$adjudicator" --theorem "$theorem" \
      --conclusion-sha256 "$conclusion_sha" --object-sha256 "$object_sha" \
      --answer "$answer_file" --transcript "$console" --exit-code "$run_rc" \
      --source "$task" > "$workdir/adjudicate.log" 2>&1
    adjudicate_rc=$?
    adjudicate_args="--adjudicate-exit $adjudicate_rc --adjudicator-log $workdir/adjudicate.log"
  else
    echo "capture_emitted: a verdict was printed but no adjudication was supplied; not closable" >&2
  fi
fi

outcome_line="$("$outcome_bin" classify --transcript "$console" --exit-code "$run_rc" \
  --problem "$problem_id" --attempt "$attempt_id" $adjudicate_args)"
outcome_rc=$?
echo "CAPTURE_OUTCOME=$outcome_line"
case "$outcome_line" in
  *'"outcome":"Closed"'*)
    echo "EMITTED_SUBGOALS=0 (closed)";;
  *'"outcome":"Residual"'*)
    count="$(printf '%s\n' "$outcome_line" | sed -n 's/.*"subgoals":\([0-9][0-9]*\).*/\1/p')"
    echo "EMITTED_SUBGOALS=$count";;
  *'"outcome":"TacticFailed"'*)
    echo "EMITTED_SUBGOALS=unknown reason=the emitted tactic raised (TacticFailed)";;
  *'"outcome":"ProcessFailed"'*)
    echo "EMITTED_SUBGOALS=unknown reason=the capture process failed (ProcessFailed)";;
  *)
    echo "EMITTED_SUBGOALS=unknown reason=the capture was unobservable (see $console)";;
esac
# 0 only for Closed; every other outcome is a non-zero exit by construction.
exit "$outcome_rc"
