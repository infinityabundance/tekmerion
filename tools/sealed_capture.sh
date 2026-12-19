#!/bin/bash
# XCII.110 -- sealed synthesis capture (T11.18.1).
#
# TWO ENVIRONMENTS, EXPLICITLY SEPARATED
# --------------------------------------
# retrospective (tools/residual_capture.sh)
#   Loads the upstream proof file and keeps every theorem preceding the target.
#   Permitted for: replaying a known proof, checking the checker, measuring the
#   residual stack of a candidate against the human prefix.
#   Forbidden for: any claim of independent synthesis.  The preceding theorems
#   can supply exactly the structure the synthesis experiment must withhold.
#
# sealed (this script)
#   * the upstream proof file for the target is NOT on any load path and is not
#     read -- not even its preceding theorems (there is no prefix stage here);
#   * the machine-code definition is built from the ELF/object only
#     (`define_from_elf`, which reads the object's `.text` section);
#   * the goal statement comes from a specification text supplied with
#     `--statement` or `--statement-from-problems` (the retrieved problem
#     statement, not the capture);
#   * the expected conclusion digest comes from
#     `research/axis-a/expected-statements.csv`, an input prepared independently
#     of the candidate;
#   * the approved general-purpose library is passed explicitly with
#     `--library-dir` and its file digests are recorded;
#   * the tool refuses when the target's upstream proof file is reachable on the
#     effective load path.
#
# This script proves the environment.  It does NOT claim that any answer was
# independently synthesised: the candidate is whatever `--answer` names.
#
# Usage:
#   tools/sealed_capture.sh --task <task> --arch <arm|x86> \
#       --statement <file> --library-dir <dir> [--answer <file>] \
#       [--expected-statements <csv>] [--object <path>] \
#       [--mc-name <name>] [--exec-name <name>] [--exec-ctor <ctor>] \
#       [--adjudicator <path>] [--extra-load-path <dir>]... [--extra-module <name>]
#       [--derive-expected] [--sealed-manifest <json>] [--plan-only] \
#       [--cap <mem>] [--timeout <secs>] [--workdir <dir>] \
#       [--attempt-budget <n>] [--allow-preloaded-image-dev-corpus]
#
#   --adjudicator       path to the independent verdict adjudicator
#                       (default: target/debug/adjudicate, or $TEKMERION_ADJUDICATOR).
#                       A capture is admitted only when this returns a
#                       CheckedVerdict; a zero kernel exit is not enough.
#
#   --derive-expected   parse the specification statement in the sealed
#                       environment and print its canonical conclusion digest;
#                       does not run the candidate.  Used once to populate
#                       `research/axis-a/expected-statements.csv`.
#
#   --sealed-manifest   the frozen population manifest used when a target has
#                       no row in `expected-statements.csv`
#                       (default: research/sealed/population2/harness-manifest.json).
#                       A target present there is admitted by the standard path
#                       with its conclusion digest derived in the capture process
#                       (the same computation as --derive-expected) and its object
#                       digest bound from the manifest.  The supplied statement
#                       must hash to the manifest's frozen query digest.  A target
#                       in neither the CSV nor the manifest keeps the refusal.
#
#   --plan-only         resolve the binding and print it, then stop before any
#                       compile or kernel run.  Diagnostic; used by the binding
#                       test.
#
#   --attempt-budget    preregistered per-target kernel attempt budget written
#                       to attempt-ledger.json before the kernel run.  When
#                       absent the historical behaviour is unchanged (no
#                       attempt_budget field is recorded).  A budget is a
#                       positive integer; a retry beyond it is refused.
#
#   --allow-preloaded-image-dev-corpus
#                       narrow development-corpus opt-in for a helper library
#                       marked as a preloaded OCaml Marshal image (T11.114.3).
#                       Refused unless the task/object/statement/manifest are
#                       demonstrably under research/dev-corpus/ and the task is
#                       not a benchmark or reserve id.  Default deny: any
#                       preloaded-image helper is refused before compile/kernel
#                       for normal sealed/admitted/official-evaluator/reserve
#                       captures.
#
#   --exec-ctor         override the machine-code execution constructor.
#                       arm: ARM_MK_EXEC_RULE; x86: X86_MK_EXEC_RULE or
#                       X86_MK_CORE_EXEC_RULE.  The default remains
#                       X86_MK_EXEC_RULE for x86.  Without an explicit override,
#                       an x86 capture whose first transcript contains the
#                       `can't find bytes_loaded` constructor-mismatch failure
#                       is rebuilt once with X86_MK_CORE_EXEC_RULE; the
#                       transcript handed to the adjudicator is the successful
#                       second run, never the failed first one.  Every kernel
#                       attempt (failed and passing) is recorded in
#                       `attempt-ledger.json` with its constructor, exit code,
#                       reason, transcript digest and switch classification
#                       (default, automatic_retry or manual_switch); a manual
#                       switch is accounted as a hand choice (T11.118.7).
#
# `--library-dir` is required.  The approved library is never located by a
# hidden default: the invocation names it, and its digests are recorded.
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
H="$ROOT/.bench/hol-light-stamp3"
B="$H/_opam/bin"
S2N="$ROOT/.bench/s2n-bignum"
CAP="${TEKMERION_CAPTURE_CAP:-16G}"
CAP_TIMEOUT="${TEKMERION_CAPTURE_TIMEOUT:-1800}"
ADJUDICATOR="${TEKMERION_ADJUDICATOR:-$ROOT/target/debug/adjudicate}"
EXPECTED_CSV="$ROOT/research/axis-a/expected-statements.csv"
ARTIFACTS="$ROOT/research/axis-a/artifact-bindings.csv"
SEALED_MANIFEST="$ROOT/research/sealed/population2/harness-manifest.json"
BINDING="$ROOT/tools/sealed_capture_binding.sh"
LIBRARY_GUARD="$ROOT/tools/library_trust_guard.py"

task="" arch="" statement="" library_dir="" answer="" object="" mc_name="" exec_name=""
exec_ctor_explicit=""
problems_json=""
extra_modules=()
derive=0 plan_only=0 workdir="" extra_load=()
allow_preloaded_dev=0 attempt_budget=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    --task) task="$2"; shift 2;;
    --arch) arch="$2"; shift 2;;
    --statement) statement="$2"; shift 2;;
    --statement-from-problems) problems_json="$2"; shift 2;;
    --library-dir) library_dir="$2"; shift 2;;
    --extra-module) extra_modules+=("$2"); shift 2;;
    --answer) answer="$2"; shift 2;;
    --expected-statements) EXPECTED_CSV="$2"; shift 2;;
    --object) object="$2"; shift 2;;
    --mc-name) mc_name="$2"; shift 2;;
    --exec-name) exec_name="$2"; shift 2;;
    --exec-ctor) exec_ctor_explicit="$2"; shift 2;;
    --extra-load-path) extra_load+=("$2"); shift 2;;
    --adjudicator) ADJUDICATOR="$2"; shift 2;;
    --sealed-manifest) SEALED_MANIFEST="$2"; shift 2;;
    --attempt-budget) attempt_budget="$2"; shift 2;;
    --derive-expected) derive=1; shift;;
    --plan-only) plan_only=1; shift;;
    --allow-preloaded-image-dev-corpus) allow_preloaded_dev=1; shift;;
    --cap) CAP="$2"; shift 2;;
    --timeout) CAP_TIMEOUT="$2"; shift 2;;
    --workdir) workdir="$2"; shift 2;;
    -h|--help) sed -n '2,74p' "$0"; exit 0;;
    *) echo "sealed: unknown argument $1" >&2; exit 2;;
  esac
done

for required in task arch library_dir; do
  eval "value=\${$required}"
  [ -n "$value" ] || { echo "sealed: --$required is required" >&2; exit 2; }
done
if [ -n "$attempt_budget" ]; then
  case "$attempt_budget" in
    ''|*[!0-9]*)
      echo "sealed: --attempt-budget must be a positive integer" >&2
      exit 2;;
  esac
  [ "$attempt_budget" -ge 1 ] || {
    echo "sealed: --attempt-budget must be a positive integer" >&2
    exit 2
  }
fi
# The specification statement can be named directly or extracted from the
# benchmark problem set (`.bench/problems.json`, field `query`).  Extraction is
# deferred until `--task` is known.
if [ -n "$problems_json" ]; then
  [ -z "$statement" ] || { echo "sealed: use --statement or --statement-from-problems, not both" >&2; exit 2; }
  [ -f "$problems_json" ] || { echo "sealed: problem set not found: $problems_json" >&2; exit 2; }
  tmp="$ROOT/.bench/sealed_capture/_statement.$task"
  mkdir -p "$(dirname "$tmp")"
  if ! python3 - "$problems_json" "$task" "$tmp" <<'PY'
import json, sys
problems, task, out = sys.argv[1], sys.argv[2], sys.argv[3]
data = json.load(open(problems, "r", encoding="utf-8"))
entry = data.get(task)
if not isinstance(entry, dict) or "query" not in entry:
    sys.exit("sealed: no query field for %s in %s" % (task, problems))
with open(out, "w", encoding="utf-8") as handle:
    handle.write(entry["query"])
PY
  then
    echo "sealed: failed to extract specification statement" >&2
    exit 2
  fi
  statement="$tmp"
fi
[ -n "$statement" ] || { echo "sealed: --statement or --statement-from-problems is required" >&2; exit 2; }
# Resolve the library directory now: the compile/link steps run from the
# work directory, so a relative --library-dir would otherwise stop resolving.
library_dir="$(realpath -m "$library_dir")"
if [ "$derive" -eq 0 ] && [ -z "$answer" ]; then
  echo "sealed: --answer is required unless --derive-expected is set" >&2
  exit 2
fi
if [ "$derive" -eq 1 ] && [ -n "$answer" ]; then
  echo "sealed: --derive-expected does not run a candidate; drop --answer" >&2
  exit 2
fi
# Validate the architecture before touching any library or object.  Only `arm`
# and `x86` are supported; there is no default and no ARM fallback (T11.19.1).
case "$arch" in
  arm|x86) ;;
  *)
    echo "sealed: refused: unsupported architecture '$arch' (supported: arm, x86)" >&2
    exit 2;;
esac
[ -f "$statement" ] || { echo "sealed: statement file not found: $statement" >&2; exit 2; }
if [ "$derive" -eq 0 ]; then
  [ -f "$answer" ] || { echo "sealed: answer file not found: $answer" >&2; exit 2; }
fi
lib_prelude="$library_dir/x25_prelude_$arch.cmx"
lib_defs="$library_dir/x25_defs.cmx"
for lib in "$lib_prelude" "$lib_defs"; do
  [ -f "$lib" ] || { echo "sealed: approved library missing: $lib" >&2; exit 2; }
done
# One or more explicitly approved helper modules are additive: each is opened
# after the frozen prelude/defs and linked into the unit, in the order given,
# and its bytes are recorded in the manifest.  A helper must never be the
# target's own proof module.  (XCII.602: the mod corpus needs X25_bridge plus
# dev_moduli_mod; a single module is just the one-element case.)
for extra_module in ${extra_modules[@]+"${extra_modules[@]}"}; do
  case "$extra_module" in
    *[!A-Za-z0-9_]*|'') echo "sealed: invalid --extra-module name: $extra_module" >&2; exit 2;;
  esac
  extra_cmx="$library_dir/$extra_module.cmx"
  extra_cmi="$library_dir/$extra_module.cmi"
  for lib in "$extra_cmx" "$extra_cmi"; do
    [ -f "$lib" ] || { echo "sealed: approved helper module missing: $lib" >&2; exit 2; }
  done
done
[ -d "$H" ] || { echo "sealed: stamp3 kernel missing: $H" >&2; exit 2; }

theorem="${task##*.}"
base="$(printf '%s' "$task" | cut -d. -f2)"
upstream="$S2N/$arch/proofs/$base.ml"
for extra_module in ${extra_modules[@]+"${extra_modules[@]}"}; do
  if [ "$extra_module" = "$base" ]; then
    echo "sealed: refused: helper module is the target's own proof module: $extra_module" >&2
    exit 3
  fi
done

# ---------------------------------------------------------------------------
# Architecture dispatch (T11.19.1).
#
# Three machine-code shapes are supported and nothing else.  The constructor is
# chosen by architecture; the x86 shapes add a *trimmed* definition because the
# emitted x86 answers and the x86 goal statements name `<base>_tmc` (or
# `<base>_windows_tmc` for the Windows ABI), never the raw `define_from_elf`
# constant:
#
#   arm                          `<base>_mc`            ARM_MK_EXEC_RULE
#   x86                          `<base>_tmc`           X86_MK_EXEC_RULE
#   x86   theorem *WINDOWS*      `<base>_windows_tmc`   X86_MK_EXEC_RULE
#
# `--mc-name` overrides the raw constant; the trimmed name is derived from it
# (`_mc` -> `_tmc`).  An unknown architecture or an unrecognised x86 shape is an
# explicit refusal: there is no ARM fallback.
#
# `--exec-ctor` overrides the constructor explicitly.  Without it, an x86
# capture that fails in the first run with `can't find `bytes_loaded` is rebuilt
# once with X86_MK_CORE_EXEC_RULE.  This is a structural rule keyed to the
# failure signature, not to a task name: the x86 proofs in the corpus use one of
# the two constructors, and the transcript states which one the goal needs.  An
# explicit --exec-ctor disables the retry.
# ---------------------------------------------------------------------------
exec_ctor=""
trim_name=""
object_const=""
case "$arch" in
  arm)
    [ -n "$mc_name" ] || mc_name="${base}_mc"
    exec_ctor="ARM_MK_EXEC_RULE"
    object_const="$mc_name"
    ;;
  x86)
    case "$theorem" in
      *WINDOWS*)
        [ -n "$mc_name" ] || mc_name="${base}_windows_mc"
        ;;
      *)
        [ -n "$mc_name" ] || mc_name="${base}_mc"
        ;;
    esac
    case "$mc_name" in
      *_mc) trim_name="${mc_name%_mc}_tmc";;
      *) trim_name="${mc_name}_tmc";;
    esac
    exec_ctor="X86_MK_EXEC_RULE"
    # The producer selects the asserted object by the constant the goal names.
    object_const="$trim_name"
    ;;
  *)
    echo "sealed: refused: unsupported architecture '$arch' (supported: arm, x86)" >&2
    exit 2;;
esac
default_exec_ctor="$exec_ctor"
if [ -n "$exec_ctor_explicit" ]; then
  case "$arch:$exec_ctor_explicit" in
    arm:ARM_MK_EXEC_RULE|x86:X86_MK_EXEC_RULE|x86:X86_MK_CORE_EXEC_RULE)
      exec_ctor="$exec_ctor_explicit";;
    *)
      echo "sealed: refused: exec constructor '$exec_ctor_explicit' is not valid for arch '$arch'" >&2
      exit 2;;
  esac
fi
explicit_ctor_flag=0
first_switch_kind="default"
if [ -n "$exec_ctor_explicit" ]; then
  explicit_ctor_flag=1
  if [ "$exec_ctor" != "$default_exec_ctor" ]; then
    first_switch_kind="manual_switch"
  fi
fi
manual_switch_flag=0
[ "$first_switch_kind" = "manual_switch" ] && manual_switch_flag=1
[ -n "$exec_name" ] || exec_name="$(printf '%s' "$base" | tr '[:lower:]' '[:upper:]')_EXEC"

# The object path is an independent committed binding, not a line read from the
# upstream proof.  `--object` overrides it; otherwise it comes from
# `research/axis-a/artifact-bindings.csv`, and for a frozen sealed-population
# target with no CSV row it comes from the manifest's recorded object path.
if [ -z "$object" ]; then
  object="$(python3 - "$ARTIFACTS" "$task" <<'PY'
import csv, sys
path, task = sys.argv[1], sys.argv[2]
with open(path, newline="", encoding="utf-8") as handle:
    for row in csv.DictReader(handle):
        if row.get("task") == task:
            print(row.get("object_path") or row.get("object") or "")
            break
PY
)"
fi
if [ -z "$object" ] && [ -x "$BINDING" ]; then
  manifest_rel="$("$BINDING" lookup --task "$task" --manifest "$SEALED_MANIFEST" 2>/dev/null \
    | sed -n 's/^object_path=//p' | head -1)"
  if [ -n "$manifest_rel" ]; then
    case "$manifest_rel" in
      /*) object="$manifest_rel";;
      *) object="$(dirname "$(realpath -m "$SEALED_MANIFEST")")/$manifest_rel";;
    esac
  fi
fi
[ -n "$object" ] || { echo "sealed: no artifact binding for $task; pass --object" >&2; exit 2; }
case "$object" in
  /*) object_abs="$object";;
  *) object_abs="$ROOT/$object";;
esac
[ -f "$object_abs" ] || { echo "sealed: object not found: $object_abs" >&2; exit 2; }

# T11.114.3: default-deny guard for preloaded-image helper libraries.  A
# preloaded Mont_help library carries a marker and/or Marshal.from_string
# loader and bypasses kernel proof replay; it is refused before any compile or
# kernel run unless the narrowly scoped development-corpus opt-in applies.
[ -f "$LIBRARY_GUARD" ] || { echo "sealed: missing helper-library trust guard: $LIBRARY_GUARD" >&2; exit 2; }
guard_args=(--task "$task" --arch "$arch" --library-dir "$library_dir" \
  --object "$object_abs" --statement "$(realpath -m "$statement")" \
  --manifest "$(realpath -m "$SEALED_MANIFEST")")
for extra_module in ${extra_modules[@]+"${extra_modules[@]}"}; do
  guard_args+=(--extra-module "$extra_module")
done
if [ "$allow_preloaded_dev" -eq 1 ]; then
  guard_args+=(--allow-preloaded-image-dev-corpus)
fi
python3 "$LIBRARY_GUARD" "${guard_args[@]}" || exit $?

# ---------------------------------------------------------------------------
# Refuse when the target's upstream proof is reachable on the load path.
#
# The effective include path is the stamp3 kernel, the explicitly approved
# library directory, OCAMLPATH, and any caller-added --extra-load-path.  A file
# is reachable if one of those directories is an ancestor of it, or if it
# contains the target proof module (`<base>.ml`, `.cmx`, `.cmi`) at the
# top level, under `proofs/`, or under `<arch>/proofs/`.
# ---------------------------------------------------------------------------
refuse_if_reachable() {
  local up rd d cand
  up="$(realpath -m "$upstream")"
  local dirs=("$H" "$lib_dir" "$H/_opam/lib")
  local d2
  for d2 in "${extra_load[@]:-}"; do
    [ -n "$d2" ] && dirs+=("$d2")
  done
  for d in "${dirs[@]}"; do
    [ -n "$d" ] || continue
    rd="$(realpath -m "$d")"
    case "$up" in
      "$rd"/*)
        echo "sealed: refused: upstream proof file reachable on load path: $up under $rd" >&2
        exit 3;;
    esac
    for cand in "$d/$base.ml" "$d/$base.cmx" "$d/$base.cmi" \
                "$d/proofs/$base.ml" "$d/proofs/$base.cmx" \
                "$d/$arch/proofs/$base.ml" "$d/$arch/proofs/$base.cmx"; do
      if [ -e "$cand" ]; then
        echo "sealed: refused: upstream proof module reachable on load path: $cand" >&2
        exit 3
      fi
    done
  done
}
lib_dir="$library_dir"
refuse_if_reachable

# The expected conclusion digest is an input prepared independently of the
# candidate.  Sealed capture refuses without it; `--derive-expected` computes
# the same value from the specification statement and reports it.
expected=""
if [ -f "$EXPECTED_CSV" ]; then
  expected="$(python3 - "$EXPECTED_CSV" "$task" <<'PY'
import csv, sys
path, task = sys.argv[1], sys.argv[2]
with open(path, newline="", encoding="utf-8") as handle:
    for row in csv.DictReader(handle):
        if row.get("task") == task:
            print((row.get("expected_statement_sha256") or "").strip().lower())
            break
PY
)"
fi
expected_source="none"
if [ -n "$expected" ]; then
  expected_source="expected-statements.csv"
fi
derive_inline=0

# The expected object digest is the *independent* artifact binding, not the
# manifest's own re-hash of the file the producer read.  The adjudicator compares
# it to the digest the producer computed inside the capture process.
expected_object=""
if [ -f "$ARTIFACTS" ]; then
  expected_object="$(python3 - "$ARTIFACTS" "$task" <<'PY'
import csv, sys
path, task = sys.argv[1], sys.argv[2]
with open(path, newline="", encoding="utf-8") as handle:
    for row in csv.DictReader(handle):
        if row.get("task") == task:
            print((row.get("object_sha256") or "").strip().lower())
            break
PY
)"
fi
if [ "$derive" -eq 0 ] && [ -z "$expected" ]; then
  # The target has no independently prepared conclusion digest.  If it is a
  # frozen sealed-population target, the standard path may derive the digest
  # from the supplied query inside the same unit that applies the tactic, and
  # bind the object digest from the manifest.  The supplied statement must hash
  # to the manifest's frozen query digest: otherwise it is not the sealed query
  # and nothing is derivable.
  if [ -x "$BINDING" ] \
     && binding_out="$("$BINDING" lookup --task "$task" --manifest "$SEALED_MANIFEST" \
          --query "$(realpath -m "$statement")" 2>&1)"; then
    manifest_object="$(printf '%s\n' "$binding_out" | sed -n 's/^object_sha256=//p' | head -1)"
    manifest_statement="$(printf '%s\n' "$binding_out" | sed -n 's/^statement_sha256=//p' | head -1)"
    derive_inline=1
    expected_source="sealed-manifest (conclusion derived in capture)"
    if [ -z "$expected_object" ]; then
      expected_object="$manifest_object"
    fi
  else
    echo "sealed: refused: no independently prepared expected statement digest for $task in $EXPECTED_CSV and no derivable sealed manifest entry in $SEALED_MANIFEST" >&2
    [ -n "${binding_out:-}" ] && printf '%s\n' "$binding_out" | sed 's/^/sealed:   /' >&2
    exit 4
  fi
fi
if [ "$derive" -eq 0 ] && [ -z "$expected_object" ]; then
  echo "sealed: refused: no independently prepared expected object digest for $task in $ARTIFACTS" >&2
  exit 4
fi

if [ "$plan_only" -eq 1 ]; then
  echo "===CAPTURE PLAN==="
  echo "task=$task"
  echo "arch=$arch"
  echo "statement=$(realpath -m "$statement") sha256=$(sha256sum "$statement" | cut -d' ' -f1)"
  echo "object=$(realpath -m "$object_abs") sha256=$(sha256sum "$object_abs" | cut -d' ' -f1)"
  echo "expected_source=$expected_source"
  if [ "$derive_inline" -eq 1 ]; then
    echo "expected_statement_sha256=derive-in-capture"
    echo "manifest_statement_sha256=$manifest_statement"
    echo "sealed_manifest=$(realpath -m "$SEALED_MANIFEST")"
  else
    echo "expected_statement_sha256=$expected"
  fi
  echo "expected_object_sha256=$expected_object"
  echo "===END PLAN==="
  exit 0
fi

# ---------------------------------------------------------------------------
# Build one sealed OCaml unit.  It contains no upstream prefix: the machine
# code is read from the object, the goal from the specification statement, and
# the candidate is applied to that goal.  The structured verdict producer is
# extracted verbatim from tools/w1_hol_capture.ml (one producer, no drift).
# ---------------------------------------------------------------------------
[ -n "$workdir" ] || workdir="$ROOT/.bench/sealed_capture/$task"
mkdir -p "$workdir"
statement_abs="$(realpath -m "$statement")"
object_abs="$(realpath -m "$object_abs")"
# The producer selects the asserted object by scanning TEKMERION_CAPTURE_SETUP
# for a `define_assert_from_elf "<const>" "<path>"` pair whose name occurs in
# the goal.  The constant here is the one the goal/answer names (the trimmed x86
# constant, the raw ARM constant).  This stub is generated from the committed
# artifact binding; it is not the upstream proof and contains no theorem.
setup_stub="$workdir/setup.stub"
printf 'define_assert_from_elf "%s" "%s"\n' "$object_const" "$object_abs" > "$setup_stub"

# T11.20.2: bind the answer bytes that are actually fed to the kernel.  Copy the
# candidate once, hash the copy, and feed that same copy into the generated unit.
# A file swapped between this point and adjudication no longer matches the
# recorded digest and is refused.
answer_fed=""
answer_fed_sha256=""
if [ "$derive" -eq 0 ] && [ -n "$answer" ]; then
  answer_fed="$workdir/answer.fed"
  cp -- "$answer" "$answer_fed"
  answer_fed_sha256="$(sha256sum "$answer_fed" | cut -d' ' -f1)"
fi

PP="camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I \"$H\" pa_j.cmo"
export PATH="$B:/usr/bin:/bin"
export CAML_LD_LIBRARY_PATH="$H/_opam/lib/stublibs"
export LD_LIBRARY_PATH="$H/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu"
export OCAMLPATH="$H/_opam/lib"
export HOLLIGHT_DIR="$H"

# Build one sealed unit with the requested execution constructor.  `sealed.ml`
# is regenerated each time because the constructor is part of the unit.
build_unit() {
  local ctor="$1"
  {
    echo 'open Hol_lib;;'
    echo 'open Hol_loader;;'
    echo "open X25_prelude_$arch;;"
    echo 'open X25_defs;;'
    for extra_module in ${extra_modules[@]+"${extra_modules[@]}"}; do
      echo "open ${extra_module^};;"
    done
    echo
    echo "let $mc_name = define_from_elf \"$mc_name\" \"$object_abs\";;"
    if [ -n "$trim_name" ]; then
      echo "let $trim_name = define_trimmed \"$trim_name\" $mc_name;;"
      echo "let $exec_name = $ctor $trim_name;;"
    else
      echo "let $exec_name = $ctor $mc_name;;"
    fi
    echo
    echo 'let out = stdout;;'
    awk '/^let report_closed/{exit} /^let canon s =/{f=1} f{print}' \
      "$ROOT/tools/w1_hol_capture.ml"
    echo
    echo 'let capture_goal : term ='
    cat "$statement_abs"
    echo ';;'
    if [ "$derive" -eq 1 ]; then
      echo 'Printf.printf "===EXPECTED=== %s\n" (sha256_hex (canon (string_of_term capture_goal)));;'
      echo 'Printf.printf "===GOAL=== %s\n" (canon (string_of_term capture_goal));;'
    else
      if [ "$derive_inline" -eq 1 ]; then
        # The conclusion digest is computed from the same `capture_goal` term
        # this unit then proves, so the adjudicator's comparison binds the
        # verdict to the supplied query.  No separate capture and no second run.
        echo 'Printf.printf "===EXPECTED=== %s\n" (sha256_hex (canon (string_of_term capture_goal)));;'
      fi
      echo 'g capture_goal;;'
      echo '(try e ('
      cat "$answer_fed"
      echo ') with exn -> (print_string "===TACTIC EXCEPTION===\n"; print_string (Printexc.to_string exn); print_string "\n"; p()));;'
      echo 'print_string "===RESIDUAL===\n";;'
      echo '(try let (_,gl,_) = hd (p()) in if gl = [] then (print_string "===CLOSED===\n"; report_structured "'"$theorem"'" capture_goal (top_thm())) else print_goalstack (p()) with _ -> ());;'  # allow-fail-open: the handler only suppresses the goal printer when the stack is unreadable; capture_outcome classifies a missing residual block as Unobservable, never as a zero residual
      echo 'print_string "===END===\n";;'
    fi
  } > "$workdir/sealed.ml"
  : > "$workdir/sealed.mli"
  ( cd "$workdir" \
    && { "$B/ocamlc" -pp "$PP" -I "$H" -I "$lib_dir" -I +unix -c sealed.mli \
         && OCAMLRUNPARAM=l=2000000000 "$ROOT/tools/cap.sh" "$CAP" -- "$B/ocamlopt.byte" -pp "$PP" \
              -I "$H" -I "$lib_dir" -I +unix \
              -c "$H/hol_lib.cmxa" sealed.ml -w -a ; } > sealed.compile.log 2>&1 ) \
    || { echo "sealed: COMPILE FAILED"; tail -30 "$workdir/sealed.compile.log"; return 1; }
  extra_cmx_args=()
  for extra_module in ${extra_modules[@]+"${extra_modules[@]}"}; do
    extra_cmx_args+=("$lib_dir/$extra_module.cmx")
  done
  ( cd "$workdir" \
    && "$ROOT/tools/cap.sh" "$CAP" -- "$B/ocamlfind" ocamlopt -package zarith,unix -linkpkg \
         "$H/hol_lib.cmxa" -I "$H" -I "$lib_dir" \
         "$lib_prelude" "$lib_defs" ${extra_cmx_args[@]+"${extra_cmx_args[@]}"} sealed.cmx -o sealed.exe \
         >/dev/null 2>&1 ) \
    || { echo "sealed: LINK FAILED"; return 1; }
  return 0
}

# One manifest per attempt, so the admitted attempt's constructor is recorded.
write_manifest() {
  local ctor="$1" tag="$2" mode="$3"
  {
    echo "===SEALED MANIFEST==="
    echo "mode=sealed"
    echo "task=$task"
    echo "arch=$arch"
    echo "kernel=$H"
    echo "exec_ctor=$ctor"
    echo "exec_ctor_mode=$mode"
    echo "library_dir=$(realpath -m "$lib_dir")"
    for extra_module in ${extra_modules[@]+"${extra_modules[@]}"}; do
      for ext in cmx cmi ml; do
        extra_file="$lib_dir/$extra_module.$ext"
        if [ -f "$extra_file" ]; then
          echo "helper_library=$(realpath -m "$extra_file") sha256=$(sha256sum "$extra_file" | cut -d' ' -f1)"
        fi
      done
    done
    for lib in "$lib_prelude" "$lib_defs"; do
      if [ -f "$lib" ]; then
        echo "library=$(realpath -m "$lib") sha256=$(sha256sum "$lib" | cut -d' ' -f1)"
      fi
      src="${lib%.cmx}.ml"
      if [ -f "$src" ]; then
        echo "library_source=$(realpath -m "$src") sha256=$(sha256sum "$src" | cut -d' ' -f1)"
      fi
    done
    echo "object=$(realpath -m "$object_abs") sha256=$(sha256sum "$object_abs" | cut -d' ' -f1)"
    echo "statement=$(realpath -m "$statement_abs") sha256=$(sha256sum "$statement_abs" | cut -d' ' -f1)"
    echo "expected_statement_source=$expected_source"
    if [ -n "$expected" ]; then
      echo "expected_statement_sha256=$expected"
    fi
    echo "expected_object_sha256=$expected_object"
    if [ -n "$ADJUDICATOR" ] && [ -f "$ADJUDICATOR" ]; then
      echo "adjudicator=$(realpath -m "$ADJUDICATOR") sha256=$(sha256sum "$ADJUDICATOR" | cut -d' ' -f1)"
    fi
    echo "upstream_proof=$upstream reachable=no read=no"
    if [ -n "$answer" ]; then
      echo "answer=$(realpath -m "$answer") sha256=$(sha256sum "$answer" | cut -d' ' -f1)"
      if [ -n "$answer_fed_sha256" ]; then
        echo "answer_fed=$(realpath -m "$answer_fed") sha256=$answer_fed_sha256"
      fi
    fi
    echo "===END MANIFEST==="
  } > "$workdir/manifest.$tag.txt"
}

run_kernel() {
  local transcript="$1" rc
  ( cd "$workdir" \
    && TEKMERION_CAPTURE_SETUP="$setup_stub" \
       "$ROOT/tools/cap.sh" --timeout "$CAP_TIMEOUT" "$CAP" -- "$workdir/sealed.exe" ) \
    > "$transcript" 2>&1
  rc=$?
  cat "$transcript"
  return "$rc"
}

ATTEMPT_LEDGER="$workdir/attempt-ledger.json"
if [ -n "$attempt_budget" ]; then
  python3 "$ROOT/tools/attempt_ledger.py" init \
    --ledger "$ATTEMPT_LEDGER" \
    --task "$task" \
    --arch "$arch" \
    --default-constructor "$default_exec_ctor" \
    --attempt-budget "$attempt_budget" || {
    echo "sealed: REFUSED: cannot preregister the kernel attempt budget" >&2
    exit 7
  }
fi
record_attempt() {
  local transcript="$1" ctor="$2" rc="$3" switch_kind="$4" explicit_flag="$5"
  local -a record_args=(
    python3 "$ROOT/tools/attempt_ledger.py" record
    --ledger "$ATTEMPT_LEDGER"
    --task "$task"
    --arch "$arch"
    --default-constructor "$default_exec_ctor"
    --constructor "$ctor"
    --switch-kind "$switch_kind"
    --kernel-rc "$rc"
    --transcript "$transcript"
  )
  if [ "$explicit_flag" = "1" ]; then
    record_args+=(--explicit-constructor)
  fi
  if [ -n "$attempt_budget" ]; then
    record_args+=(--attempt-budget "$attempt_budget")
  fi
  "${record_args[@]}"
}

finalize_attempt() {
  local outcome="$1" status="$2" reason="$3" adj_rc="${4:-}"
  local -a finalize_args=(
    python3 "$ROOT/tools/attempt_ledger.py" finalize
    --ledger "$ATTEMPT_LEDGER"
    --outcome "$outcome"
    --status "$status"
    --reason "$reason"
  )
  if [ -n "$adj_rc" ]; then
    finalize_args+=(--adjudicator-rc "$adj_rc")
  fi
  "${finalize_args[@]}"
}

validate_attempt_ledger() {
  python3 "$ROOT/tools/attempt_ledger.py" validate --ledger "$ATTEMPT_LEDGER" "$@"
}

ctor_mode="default"
[ -z "$exec_ctor_explicit" ] || ctor_mode="explicit"
build_unit "$exec_ctor" || exit 1
write_manifest "$exec_ctor" attempt1 "$ctor_mode"

if [ "$derive" -eq 1 ]; then
  cp "$workdir/manifest.attempt1.txt" "$workdir/manifest.txt"
  cat "$workdir/manifest.txt"
  derive_transcript="$workdir/verdict.transcript"
  run_kernel "$derive_transcript"
  derive_rc=$?
  record_attempt "$derive_transcript" "$exec_ctor" "$derive_rc" "$first_switch_kind" "$explicit_ctor_flag" || {
    echo "sealed: REFUSED: cannot record the kernel attempt" >&2
    exit 7
  }
  validate_attempt_ledger || {
    echo "sealed: REFUSED: kernel attempt ledger invalid" >&2
    exit 7
  }
  exit "$derive_rc"
fi

# ---------------------------------------------------------------------------
# T11.19.2 -- a zero kernel exit is NOT an admission.
#
# Run the kernel, capture the whole transcript and its exit status, then hand
# the transcript, the emitted answer bytes, the independently prepared expected
# statement digest and the independent artifact binding to the separate
# adjudicator.  The script succeeds only when the adjudicator returns a
# CheckedVerdict (mask [1,2,3], hyp 0, frees 0).
#
# Constructor dispatch is structural: the x86 corpus uses either
# X86_MK_EXEC_RULE or X86_MK_CORE_EXEC_RULE.  With no explicit --exec-ctor, a
# first transcript that contains the `can't find `bytes_loaded` failure is
# rebuilt once with X86_MK_CORE_EXEC_RULE.  Only the successful run is passed to
# the adjudicator; the failed transcript is retained as
# `verdict.attempt1.transcript`.
# ---------------------------------------------------------------------------
first_transcript="$workdir/verdict.attempt1.transcript"
run_kernel "$first_transcript"
kernel_rc=$?
final_ctor="$exec_ctor"
final_tag="attempt1"
retried=0
record_attempt "$first_transcript" "$exec_ctor" "$kernel_rc" "$first_switch_kind" "$explicit_ctor_flag" || {
  echo "sealed: REFUSED: cannot record the kernel attempt" >&2
  exit 7
}
if [ -z "$exec_ctor_explicit" ] && [ "$arch" = "x86" ] \
   && [ "$exec_ctor" = "X86_MK_EXEC_RULE" ] \
   && grep -q "can.t find .*bytes_loaded" "$first_transcript"; then
  retried=1
  cp "$workdir/sealed.ml" "$workdir/sealed.attempt1.ml"
  cp "$workdir/sealed.compile.log" "$workdir/sealed.attempt1.compile.log" \
    || { echo "sealed: cannot retain the first-attempt compile log" >&2; exit 1; }
  echo "sealed: RETRY: first transcript shows the bytes_loaded constructor mismatch; rebuilding with X86_MK_CORE_EXEC_RULE"
  build_unit "X86_MK_CORE_EXEC_RULE" || exit 1
  write_manifest "X86_MK_CORE_EXEC_RULE" attempt2 "retry-after-bytes-loaded-mismatch"
  second_transcript="$workdir/verdict.attempt2.transcript"
  run_kernel "$second_transcript"
  kernel_rc=$?
  cp "$second_transcript" "$workdir/verdict.transcript"
  record_attempt "$second_transcript" "X86_MK_CORE_EXEC_RULE" "$kernel_rc" "automatic_retry" "0" || {
    echo "sealed: REFUSED: cannot record the automatic-retry kernel attempt" >&2
    exit 7
  }
  final_ctor="X86_MK_CORE_EXEC_RULE"
  final_tag="attempt2"
else
  cp "$first_transcript" "$workdir/verdict.transcript"
fi
transcript="$workdir/verdict.transcript"
if [ ! -f "$transcript" ]; then
  echo "sealed: REFUSED: the final kernel transcript is missing" >&2
  exit 7
fi
validate_attempt_ledger || {
  echo "sealed: REFUSED: kernel attempt ledger invalid or a transcript is missing" >&2
  exit 7
}
if [ "$derive_inline" -eq 1 ]; then
  # The digest was printed by the same unit that applied the tactic.  Extract it
  # from the admitted transcript; no second capture and no side channel.
  if ! expected="$("$BINDING" extract --transcript "$transcript")"; then
    finalize_attempt refused failed expected-digest-missing
    echo "sealed: REFUSED: the capture printed no derivable expected statement digest" >&2
    exit 4
  fi
  echo "===EXPECTED SOURCE=== source=sealed-manifest conclusion_sha256=$expected object_sha256=$expected_object"
fi
cp "$workdir/manifest.$final_tag.txt" "$workdir/manifest.txt"
{
  echo "attempt_ledger=$ATTEMPT_LEDGER"
  echo "exec_ctor_default=$default_exec_ctor"
  echo "exec_ctor_explicit=$explicit_ctor_flag"
  echo "exec_ctor_attempts=$((1 + retried))"
  echo "exec_ctor_manual_switch=$manual_switch_flag"
  echo "hand_choice_count=$manual_switch_flag"
} >> "$workdir/manifest.$final_tag.txt"
{
  echo "attempt_ledger=$ATTEMPT_LEDGER"
  echo "exec_ctor_default=$default_exec_ctor"
  echo "exec_ctor_explicit=$explicit_ctor_flag"
  echo "exec_ctor_attempts=$((1 + retried))"
  echo "exec_ctor_manual_switch=$manual_switch_flag"
  echo "hand_choice_count=$manual_switch_flag"
} >> "$workdir/manifest.txt"
if [ "$derive_inline" -eq 1 ]; then
  for mf in "$workdir/manifest.$final_tag.txt" "$workdir/manifest.txt"; do
    {
      echo "sealed_manifest=$(realpath -m "$SEALED_MANIFEST") sha256=$(sha256sum "$SEALED_MANIFEST" | cut -d' ' -f1)"
      echo "sealed_manifest_statement_sha256=$manifest_statement"
      echo "expected_statement_sha256=$expected"
    } >> "$mf"
  done
fi
cat "$workdir/manifest.txt"
echo "===EXEC CTOR=== ctor=$final_ctor retried=$retried attempts=$((1 + retried)) manual_switch=$manual_switch_flag hand_choice_count=$manual_switch_flag"

if [ ! -x "$ADJUDICATOR" ]; then
  finalize_attempt refused failed adjudicator-missing
  echo "sealed: REFUSED: adjudicator not found or not executable: $ADJUDICATOR" >&2
  echo "sealed: build it with: cargo build --offline --bin adjudicate" >&2
  exit 6
fi

"$ADJUDICATOR" \
  --theorem "$theorem" \
  --conclusion-sha256 "$expected" \
  --object-sha256 "$expected_object" \
  --answer "$answer" \
  --answer-digest "$answer_fed_sha256" \
  --transcript "$transcript" \
  --exit-code "$kernel_rc" \
  --source "$task"
adj_rc=$?
if [ "$adj_rc" -ne 0 ]; then
  finalize_attempt refused failed "adjudicator-rejected-rc-$adj_rc" "$adj_rc"
  echo "sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=$adj_rc, kernel rc=$kernel_rc)" >&2
  exit 5
fi
finalize_attempt checked passing adjudicated-checked 0 || {
  echo "sealed: REFUSED: cannot finalize the kernel attempt ledger" >&2
  exit 7
}
validate_attempt_ledger --expect-outcome checked || {
  echo "sealed: REFUSED: final kernel attempt ledger invalid" >&2
  exit 7
}
# A zero adjudicator exit is a checked kernel verdict, not an admission.  The
# sealed line says CHECKED; historical capture logs printed `sealed: ADMITTED:`
# and parsers accept both forms.
echo "sealed: CHECKED: kernel rc=$kernel_rc, adjudicator rc=0"
