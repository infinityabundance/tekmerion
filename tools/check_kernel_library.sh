#!/bin/bash
# check_kernel_library.sh -- reproduce the committed kernel library and fail on
# any statement drift (T11.29.5).
#
# From a clean checkout this script:
#   1. runs tools/telescope_check.ml and tools/mul_forms_check.ml against the
#      stamped HOL Light image (.bench/hol-light-stamp3), through tools/cap.sh;
#   2. extracts every theorem's `hyps`, axiom `mask` and canonical statement
#      `sha256` from the report the proof session prints;
#   3. compares them with research/axis-a/kernel-lemmas.json, failing on any
#      missing theorem, changed digest, changed hypothesis count or changed mask;
#   4. re-derives the inlined `madd` library from the same scripts and checks
#      theorem-for-theorem agreement: every selected block is the canonical
#      script block, every core lemma has a matched kernel report, and every
#      prelude lemma has the recorded hyps/mask (T11.30.5).  The prelude
#      lemmas are word/memory theorems the plain stamp cannot prove; their
#      digests are recorded by the genuine-prelude capture
#      (research/receipts/xcii160-madd-stitch.md).
#
# The only untracked prerequisite is the stamped kernel image under `.bench/`
# (git-ignored, reused as-is; no HOL rebuild).  Everything else -- the two proof
# scripts and the expected-digest JSON -- is read from the checkout itself, so an
# `git archive` extraction plus a `.bench` symlink reproduces the result.
#
# The image is shared with the sealed captures, so runs are serial (one proof
# process at a time) and every process is memory-capped through tools/cap.sh.
#
# Usage:
#   tools/check_kernel_library.sh [--cap 16G] [--timeout 1800] [--log-dir DIR]
#
# Exit status: 0 when every theorem matches, 1 on drift or a failed proof run,
# 2 on a missing prerequisite.
set -u

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
H="$ROOT/.bench/hol-light-stamp3"
HOL="$H/hol.sh"
JSON="$ROOT/research/axis-a/kernel-lemmas.json"
CAP="${TEKMERION_KERNEL_CAP:-16G}"
TIMEOUT="${TEKMERION_KERNEL_TIMEOUT:-1800}"
LOG_DIR="${TEKMERION_KERNEL_LOG_DIR:-$ROOT/.bench/kernel-library-check}"

while [ "$#" -gt 0 ]; do
  case "$1" in
    --cap) CAP="$2"; shift 2;;
    --timeout) TIMEOUT="$2"; shift 2;;
    --log-dir) LOG_DIR="$2"; shift 2;;
    -h|--help) sed -n '2,40p' "$0"; exit 0;;
    *) echo "check_kernel_library: unknown argument $1" >&2; exit 2;;
  esac
done

[ -x "$HOL" ] || { echo "check_kernel_library: stamped image missing: $HOL" >&2; exit 2; }
[ -f "$JSON" ] || { echo "check_kernel_library: expected digests missing: $JSON" >&2; exit 2; }
[ -x "$ROOT/tools/cap.sh" ] || { echo "check_kernel_library: tools/cap.sh missing" >&2; exit 2; }
mkdir -p "$LOG_DIR"

# Run one proof script against the stamped image and keep its full transcript.
run_script() {
  local script="$1" tag="$2" log="$LOG_DIR/$2.log"
  local src="$ROOT/tools/$script"
  [ -f "$src" ] || { echo "check_kernel_library: $src missing" >&2; return 2; }
  echo "=== $script ==="
  "$ROOT/tools/cap.sh" --timeout "$TIMEOUT" "$CAP" -- \
    bash -c "cat '$src' | '$HOL'" > "$log" 2>&1
  local rc=$?
  if [ "$rc" -ne 0 ]; then
    echo "check_kernel_library: $script failed (rc=$rc); tail of $log:" >&2
    tail -20 "$log" >&2
    return 1
  fi
  echo "  transcript: $log"
  return 0
}

# Compare one transcript against a JSON section.  `section` is the top-level key
# that owns the `lemmas` array ("lemmas" for the telescope script, or
# "mul_library" for the multiply-forms script).
compare_section() {
  "$ROOT/tools/run_native.sh" "$ROOT" script_support kernel-compare \
    --json "$JSON" --log "$1" --section "$2" --ok-marker "$3"
}

# Re-derive the inlined `madd` library from the canonical scripts and check the
# theorem-for-theorem agreement the emitter relies on.  The selection algorithm
# mirrors src/tools/arith_derive/madd_library.rs; MADD_ROOTS is read from that
# source so the check follows the Rust constant rather than a second copy.
check_generation() {
  "$ROOT/tools/run_native.sh" "$ROOT" script_support kernel-generation-check --root "$ROOT"
}

status=0
run_script telescope_check.ml telescope || status=1
if [ "$status" -eq 0 ]; then
  compare_section "$LOG_DIR/telescope.log" "" "===TELESCOPE_OK===" || status=1
fi
run_script mul_forms_check.ml mul_forms || status=1
if [ "$status" -eq 0 ]; then
  compare_section "$LOG_DIR/mul_forms.log" "mul_library" "===MUL_FORMS_OK===" || status=1
fi

if [ "$status" -eq 0 ]; then
  echo "=== generation agreement ==="
  check_generation || status=1
fi

if [ "$status" -eq 0 ]; then
  echo "===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)"
else
  echo "===KERNEL_LIBRARY_DRIFT==="
fi
exit "$status"
