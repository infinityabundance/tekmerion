#!/usr/bin/env bash
# XCII.142 / T11.9.1 -- packaged-crate gate: emit *and* adjudicate from the .crate.
#
# The older packaging gate (XCII.101) built the published artefact and ran
# `obligations --help`.  That proves the archive compiles; it does not prove the
# distributed tool can emit an answer or that the distributed adjudicator can
# admit one.  This gate exercises a complete workflow from the unpacked crate:
#
#   1. `cargo package --offline` produces and self-verifies the `.crate`;
#   2. the `.crate` is unpacked under a scratch dir;
#   3. the `emit`, `emit_x86` and `adjudicate` binaries are built FROM THE
#      UNPACKED CRATE (never from the source checkout);
#   4. one ARM and one x86 answer are emitted with the installed emitters;
#   5. each emitted answer is checked against the committed audit hash in
#      `research/axis-a/current-emission.csv` (shipped inside the crate);
#   6. each answer is adjudicated with the installed adjudicator against the
#      committed expected-statement digest, the committed object binding, and
#      the genuine sealed kernel transcript, with `--answer-digest` recording
#      the exact emitted bytes.  A `CheckedVerdict` is required;
#   7. a one-byte tamper of each answer must be refused with
#      `AnswerDigestMismatch` (the refusal half of the contract).
#
# ASSET ROOT (.bench is outside the crate by construction)
# -------------------------------------------------------
# The installed binaries read, at run time:
#   * the crate's own `tools/*.ml` (csat_lib.ml, bridge.ml, route support), and
#   * `.bench/` (problems.json, s2n-bignum objects, hol-light/Cadical sources),
# resolved through `tekmerion::tools::guard::repo_root()`, which walks up from
# the current directory to a directory holding both `tools/` and `Cargo.toml`.
# `.bench/` is git-ignored and is NOT in the crate.  Running the installed
# binary from the crate directory therefore finds no `.bench` and fails; the
# gate does not hide that.  Instead it assembles an explicit asset root:
#
#   <work>/root/Cargo.toml     copied from the unpacked crate
#   <work>/root/tools/         copied from the unpacked crate
#   <work>/root/.bench         symlink to <source checkout>/.bench
#
# and runs the installed binaries with cwd = <work>/root.  The support sources
# come from the crate; only the benchmark corpus (`.bench`) is external, and it
# is named explicitly here.
#
# The genuine sealed kernels transcripts default to
#   <source checkout>/.bench/sealed_capture/<task>/verdict.transcript
# and can be overridden with GATE_ARM_TRANSCRIPT / GATE_X86_TRANSCRIPT.
#
# Usage: tools/package_gate.sh [--root <source checkout>] [--crate <path>] [--keep]
#   --root   source checkout holding `.bench` (default: this script's checkout)
#   --crate  adjudicate an existing `.crate` instead of packaging a new one
#   --keep   keep the scratch directory (its path is printed)
#
# Every build runs through tools/cap.sh, one at a time, offline.  The gate exits
# 0 only when both targets emit the audited bytes and are admitted, and both
# tamper controls are refused.

set -u

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/.." && pwd)"
CRATE_ARG=""
KEEP=0
while [ "$#" -gt 0 ]; do
  case "$1" in
    --root) ROOT="$(cd "$2" && pwd)"; shift 2 ;;
    --root=*) ROOT="$(cd "${1#--root=}" && pwd)"; shift ;;
    --crate) CRATE_ARG="$2"; shift 2 ;;
    --crate=*) CRATE_ARG="${1#--crate=}"; shift ;;
    --keep) KEEP=1; shift ;;
    -h|--help) sed -n '2,70p' "$0"; exit 0 ;;
    *) echo "package_gate: unknown argument $1" >&2; exit 2 ;;
  esac
done

ARM_TASK="arm.bignum_add.BIGNUM_ADD_CORRECT"
X86_TASK="x86.bignum_add.BIGNUM_ADD_CORRECT"
ARM_TRANSCRIPT="${GATE_ARM_TRANSCRIPT:-$ROOT/.bench/sealed_capture/$ARM_TASK/verdict.transcript}"
X86_TRANSCRIPT="${GATE_X86_TRANSCRIPT:-$ROOT/.bench/sealed_capture/$X86_TASK/verdict.transcript}"
CAP_SH="$ROOT/tools/cap.sh"

[ -x "$CAP_SH" ] || { echo "package_gate: missing $CAP_SH" >&2; exit 3; }
[ -d "$ROOT/.bench" ] || { echo "package_gate: no .bench under $ROOT" >&2; exit 3; }

# Cap = min(12G, available/3).  Never run a build uncapped (AGENTS.md 7a).
avail_gb="$(free -g | awk '/^Mem:/{print $7+0}')"
cap_gb=12
if [ $((avail_gb / 3)) -lt 12 ]; then cap_gb=$((avail_gb / 3)); fi
if [ "$cap_gb" -lt 2 ]; then
  echo "package_gate: only ${avail_gb}G available; refusing to run (need >= 6G)" >&2
  exit 3
fi
CAP="${cap_gb}G"
RUNTIME_CAP="4G"

WORK="$(mktemp -d "${TMPDIR:-/tmp}/tekmerion-gate.XXXXXX")" || {
  echo "package_gate: cannot create a scratch directory" >&2
  exit 3
}
cleanup() {
  if [ "$KEEP" -eq 1 ]; then
    echo "package_gate: scratch kept at $WORK"
  else
    rm -rf "$WORK"
  fi
}
trap cleanup EXIT

echo "=== environment ==="
free -g
echo "source_root=$ROOT"
echo "cap=$CAP (min(12G, available/3)) runtime_cap=$RUNTIME_CAP"
echo

# --- 1. package ------------------------------------------------------------
echo "=== package ==="
if [ -n "$CRATE_ARG" ]; then
  CRATE="$CRATE_ARG"
  echo "using existing crate: $CRATE"
else
  VERSION="$(awk -F'"' '/^version = /{print $2; exit}' "$ROOT/Cargo.toml")"
  ( cd "$ROOT" && CARGO_NET_OFFLINE=true \
      "$CAP_SH" --timeout 1800 "$CAP" -- cargo package --offline --allow-dirty )
  rc=$?
  if [ "$rc" -ne 0 ]; then echo "package_gate: cargo package failed (rc=$rc)" >&2; exit "$rc"; fi
  CRATE="$ROOT/target/package/tekmerion-$VERSION.crate"
fi
[ -f "$CRATE" ] || { echo "package_gate: no crate at $CRATE" >&2; exit 3; }
CRATE_SHA="$(sha256sum "$CRATE" | awk '{print $1}')"
CRATE_BYTES="$(stat -c '%s' "$CRATE")"
echo "crate=$CRATE"
echo "crate_sha256=$CRATE_SHA"
echo "crate_bytes=$CRATE_BYTES"
echo

# --- 2. unpack -------------------------------------------------------------
UNPACK="$WORK/unpacked"
mkdir -p "$UNPACK"
tar -xzf "$CRATE" -C "$UNPACK" --strip-components=1 || {
  echo "package_gate: cannot unpack $CRATE" >&2; exit 3; }
echo "unpacked=$UNPACK"
echo

# --- 3. build installed binaries from the unpacked crate -------------------
echo "=== build installed binaries ==="
CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=1 \
  "$CAP_SH" --timeout 1800 "$CAP" -- \
  cargo build --offline --manifest-path "$UNPACK/Cargo.toml" \
    --bin emit --bin emit_x86 --bin adjudicate
rc=$?
if [ "$rc" -ne 0 ]; then echo "package_gate: build failed (rc=$rc)" >&2; exit "$rc"; fi
EMIT="$UNPACK/target/debug/emit"
EMIT_X86="$UNPACK/target/debug/emit_x86"
ADJ="$UNPACK/target/debug/adjudicate"
for b in "$EMIT" "$EMIT_X86" "$ADJ"; do
  [ -x "$b" ] || { echo "package_gate: missing $b" >&2; exit 3; }
  echo "installed_binary=$b sha256=$(sha256sum "$b" | awk '{print $1}')"
done
echo

# --- 4. explicit asset root (crate tools + external .bench) ----------------
ASSET_ROOT="$WORK/root"
mkdir -p "$ASSET_ROOT"
cp -a "$UNPACK/tools" "$ASSET_ROOT/tools"
cp -a "$UNPACK/Cargo.toml" "$ASSET_ROOT/Cargo.toml"
ln -s "$ROOT/.bench" "$ASSET_ROOT/.bench"
echo "asset_root=$ASSET_ROOT"
echo "asset_root.tools=$ASSET_ROOT/tools (from crate)"
echo "asset_root.bench=$ASSET_ROOT/.bench -> $ROOT/.bench (external corpus)"
echo

# --- 5. committed bindings, read from the unpacked crate -------------------
EMISSION_CSV="$UNPACK/research/axis-a/current-emission.csv"
STATEMENTS_CSV="$UNPACK/research/axis-a/expected-statements.csv"
ARTIFACTS_CSV="$UNPACK/research/axis-a/artifact-bindings.csv"
for f in "$EMISSION_CSV" "$STATEMENTS_CSV" "$ARTIFACTS_CSV"; do
  [ -f "$f" ] || { echo "package_gate: crate is missing $f" >&2; exit 1; }
done

emission_field() { awk -F, -v t="$2" '$1==t && $2=="standard"{print $4; exit}' "$1" | tr -d '\r'; }
statement_field() { awk -F, -v t="$2" '$1==t{print $3; exit}' "$1" | tr -d '\r'; }
object_path_field() { awk -F, -v t="$2" '$1==t{print $2; exit}' "$1" | tr -d '\r'; }
object_sha_field() { awk -F, -v t="$2" '$1==t{print $3; exit}' "$1" | tr -d '\r'; }

# --- 6. one target: emit, check, adjudicate, tamper control ---------------
FAIL=0
run_target() {
  label="$1"; task="$2"; bin="$3"; answer="$4"; transcript="$5"
  theorem="${task##*.}"
  audit="$(emission_field "$EMISSION_CSV" "$task")"
  stmt="$(statement_field "$STATEMENTS_CSV" "$task")"
  objpath="$(object_path_field "$ARTIFACTS_CSV" "$task")"
  objsha="$(object_sha_field "$ARTIFACTS_CSV" "$task")"

  echo "=== target $label : $task ==="
  echo "committed_statement_sha256=$stmt"
  echo "committed_object_sha256=$objsha"
  echo "committed_object=$objpath"
  echo "committed_audit_sha256=$audit"
  echo "transcript=$transcript"
  if [ -z "$audit" ] || [ -z "$stmt" ] || [ -z "$objpath" ] || [ -z "$objsha" ]; then
    echo "package_gate: $task is missing a committed binding" >&2
    return 1
  fi

  # 6a. emit from the installed binary, cwd = explicit asset root.
  emit_log="$WORK/$label.emit.log"
  ( cd "$ASSET_ROOT" && CARGO_NET_OFFLINE=true \
      "$CAP_SH" --timeout 300 "$RUNTIME_CAP" -- \
      "$bin" --task "$task" --mode answer --out "$answer" ) >"$emit_log" 2>&1
  rc=$?
  grep -E '^wrote |^cap\.sh: group=' "$emit_log" || cat "$emit_log"
  if [ "$rc" -ne 0 ]; then
    echo "package_gate: emit failed for $task (rc=$rc)" >&2
    cat "$emit_log" >&2
    return 1
  fi
  emitted_sha="$(sha256sum "$answer" | awk '{print $1}')"
  emitted_bytes="$(stat -c '%s' "$answer")"
  echo "emitted=$answer"
  echo "emitted_sha256=$emitted_sha"
  echo "emitted_bytes=$emitted_bytes"
  if [ "$emitted_sha" != "$audit" ]; then
    echo "package_gate: emitted bytes do NOT match the committed audit hash" >&2
    echo "  emitted=$emitted_sha audit=$audit" >&2
    return 1
  fi
  echo "audit_match=yes"

  # 6b. the object binding named by the crate must still hash as committed.
  objabs="$ASSET_ROOT/$objpath"
  [ -f "$objabs" ] || { echo "package_gate: object not found: $objabs" >&2; return 1; }
  objactual="$(sha256sum "$objabs" | awk '{print $1}')"
  echo "object_on_disk_sha256=$objactual"
  if [ "$objactual" != "$objsha" ]; then
    echo "package_gate: object digest does NOT match the committed binding" >&2
    return 1
  fi

  # 6c. adjudicate against the genuine sealed transcript; require admission.
  [ -f "$transcript" ] || {
    echo "package_gate: missing sealed transcript $transcript" >&2
    echo "  (produce it with tools/sealed_capture.sh, or set GATE_${label^^}_TRANSCRIPT)" >&2
    return 1
  }
  verdict_out="$WORK/$label.verdict.out"
  verdict_err="$WORK/$label.verdict.err"
  "$CAP_SH" --timeout 120 "$RUNTIME_CAP" -- \
    "$ADJ" --theorem "$theorem" \
    --conclusion-sha256 "$stmt" --object-sha256 "$objsha" \
    --answer "$answer" --transcript "$transcript" --exit-code 0 \
    --answer-digest "$audit" >"$verdict_out" 2>"$verdict_err"
  rc=$?
  echo "--- adjudicate (admit) ---"
  cat "$verdict_out"
  grep -E '^cap\.sh: group=|^Rejection:' "$verdict_err" || true
  if [ "$rc" -ne 0 ] || ! grep -q '^CheckedVerdict ' "$verdict_out"; then
    echo "package_gate: adjudicate did not admit $task (rc=$rc)" >&2
    cat "$verdict_err" >&2
    return 1
  fi

  # 6d. refusal control: one appended byte must be refused, not admitted.
  tampered="$WORK/$label.tampered"
  cp "$answer" "$tampered"
  printf 'X' >> "$tampered"
  neg_out="$WORK/$label.tamper.out"
  neg_err="$WORK/$label.tamper.err"
  "$CAP_SH" --timeout 120 "$RUNTIME_CAP" -- \
    "$ADJ" --theorem "$theorem" \
    --conclusion-sha256 "$stmt" --object-sha256 "$objsha" \
    --answer "$tampered" --transcript "$transcript" --exit-code 0 \
    --answer-digest "$audit" >"$neg_out" 2>"$neg_err"
  rc=$?
  echo "--- adjudicate (tamper control) ---"
  grep -E '^Rejection:' "$neg_err" || true
  if [ "$rc" -eq 0 ] || ! grep -q 'AnswerDigestMismatch' "$neg_err"; then
    echo "package_gate: tampered answer was NOT refused with AnswerDigestMismatch (rc=$rc)" >&2
    cat "$neg_err" >&2
    return 1
  fi
  echo "tamper_control=refused rc=$rc"
  echo
  return 0
}

run_target arm "$ARM_TASK" "$EMIT" "$WORK/arm.answer" "$ARM_TRANSCRIPT" || FAIL=1
run_target x86 "$X86_TASK" "$EMIT_X86" "$WORK/x86.answer" "$X86_TRANSCRIPT" || FAIL=1

echo "=== summary ==="
echo "crate_sha256=$CRATE_SHA"
echo "crate_bytes=$CRATE_BYTES"
echo "installed_emit=$EMIT"
echo "installed_emit_x86=$EMIT_X86"
echo "installed_adjudicate=$ADJ"
if [ "$FAIL" -eq 0 ]; then
  echo "GATE: PASS (both targets emitted the audited bytes and were admitted; both tamper controls refused)"
  exit 0
fi
echo "GATE: FAIL" >&2
exit 1
