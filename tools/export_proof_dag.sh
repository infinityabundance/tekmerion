#!/usr/bin/env bash
# Record, content-address and index one theorem's main-tactic proof DAG.
#
# usage: tools/export_proof_dag.sh human <arch> <base> <theorem> <objdir> <outdir>
#        tools/export_proof_dag.sh gen   <arch> <base> <theorem> <answer> <objdir> <outdir>
#
#   arch     arm | x86
#   base     e.g. bignum_sqr_4_8
#   theorem  e.g. BIGNUM_SQR_4_8_CORRECT
#   answer   the emitter's answer file (gen only)
#   objdir   the s2n-bignum object directory (e.g. p256)
#   outdir   scratch directory for the driver, index files and JSON
#
# The recording scope is the measured theorem alone; the emitted answer's
# preamble is evaluated before recording starts and its theorems appear as
# IMPORT leaves.
#
# Transport: by default the raw stream goes through a FIFO and is consumed by
# `proof_dag hash` while the proof runs, so nothing hits disk (an INST-heavy
# proof emits ~3 KB of payload per node).  PROOF_DAG_MODE=file writes the raw
# stream to $out/<tag>.raw and hashes it afterwards; it exists for the
# determinism control and is far slower on large tasks.
#
# Every heavy step runs through tools/cap.sh, one proof at a time.
# Requires target/release/proof_dag (cargo build --release --offline --bin proof_dag).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
HOL="${PROOF_DAG_HOL:-$ROOT/.bench/hol-light-objects}"
ADIR_ROOT="$ROOT/.bench/dropin"
ORIG="$ROOT/.bench/proofdag/orig"
BIN="$ROOT/target/release/proof_dag"

mode=$1
arch=$2
base=$3
theorem=$4

if [ "$mode" = "gen" ]; then
  answer=$5
  objdir=$6
  out=$7
  case "$answer" in /*) ;; *) answer="$ROOT/$answer" ;; esac
  driver_args=(gen "$arch" "$base" "$theorem" "$answer")
else
  objdir=$5
  out=$6
  driver_args=(human "$arch" "$base" "$theorem")
fi
case "$out" in /*) ;; *) out="$ROOT/$out" ;; esac

tag="${arch}__${base}__${theorem}__${mode}"
ADIR="$ADIR_ROOT/$arch"
LIVE="$ADIR/proofs/$base.ml"
PRISTINE="$ORIG/${arch}__${base}.ml.pristine"
DRIVER="$out/$tag.ml"
RAW="$out/$tag.raw"
CHANNEL="$RAW"
RUNLOG="$out/$tag.run.log"
HASHLOG="$out/$tag.hash.log"
COMPILELOG="$out/$tag.compile.log"
INTERNAL="$out/$tag.internal.idx"
LEAVES="$out/$tag.leaves.idx"
transport="${PROOF_DAG_MODE:-fifo}"
canon="${PROOF_DAG_CANON:-free}"

[ -f "$BIN" ] || { echo "missing $BIN (cargo build --release --offline --bin proof_dag)" >&2; exit 2; }
[ -f "$LIVE" ] || { echo "missing live proof $LIVE" >&2; exit 2; }
[ "$mode" != "gen" ] || [ -f "$answer" ] || { echo "missing answer $answer" >&2; exit 2; }
mkdir -p "$out" "$ORIG"

# ---- pristine source -------------------------------------------------------
if [ ! -f "$PRISTINE" ]; then
  if grep -q "proof_record_begin\|proof_export\|emitted_tactic" "$LIVE"; then
    echo "FATAL: live $LIVE is instrumented and no pristine copy exists" >&2
    exit 98
  fi
  cp "$LIVE" "$PRISTINE"
fi

# ---- 1. assemble the driver ------------------------------------------------
"$ROOT/tools/run_native.sh" "$ROOT" proof_dag_build "${driver_args[@]}" "$DRIVER"

# ---- 2. compile (capped; no recording happens here) ------------------------
cp "$PRISTINE" "$LIVE"
cp "$DRIVER" "$LIVE"
rm -f "$ADIR/$objdir/$base.correct" "$ADIR/$objdir/$base.native" "$CHANNEL"

free -g | sed -n '1,2p'
(
  cd "$ADIR" || exit 99
  "$ROOT/tools/cap.sh" --timeout 3600 16G -- \
    opam exec --switch "$HOL" -- \
      make -j1 HOLDIR="$HOL" "$objdir/$base.native"
) > "$COMPILELOG" 2>&1 || {
  rc=$?
  cp "$PRISTINE" "$LIVE"
  echo "COMPILE_FAILED $tag rc=$rc (see $COMPILELOG)" >&2
  tail -20 "$COMPILELOG" >&2
  exit 1
}

# ---- 3. record and content-address -----------------------------------------
if [ "$transport" = "file" ]; then
  (
    cd "$ADIR_ROOT" || exit 99
    TEKMERION_PROOF_RAW="$RAW" \
      "$ROOT/tools/cap.sh" --timeout 7200 16G -- \
        "$arch/$objdir/$base.native"
  ) > "$RUNLOG" 2>&1 || { rc=$?; echo "RECORD_FAILED $tag rc=$rc (see $RUNLOG)" >&2; exit 1; }
  cp "$PRISTINE" "$LIVE"
  rm -f "$ADIR/$objdir/$base.native"
  if [ "${PROOF_DAG_KEEP_RAW:-0}" != "1" ]; then
    :
  fi
  "$ROOT/tools/cap.sh" --timeout 3600 16G -- \
    "$BIN" hash --raw "$RAW" --internal "$INTERNAL" --leaves "$LEAVES" \
      --json "$out/$tag.hash.json" --label "$tag" --canon "$canon" \
    > "$HASHLOG" 2>&1 || {
    echo "HASH_FAILED $tag (see $HASHLOG)" >&2
    tail -10 "$HASHLOG" >&2
    exit 1
  }
  [ "${PROOF_DAG_KEEP_RAW:-0}" = "1" ] || rm -f "$RAW"
else
  mkfifo "$CHANNEL"
  (
    cd "$ADIR_ROOT" || exit 99
    TEKMERION_PROOF_RAW="$CHANNEL" \
      "$ROOT/tools/cap.sh" --timeout 7200 16G -- \
        "$arch/$objdir/$base.native"
  ) > "$RUNLOG" 2>&1 &
  proof_pid=$!
  "$ROOT/tools/cap.sh" --timeout 7200 16G -- \
    "$BIN" hash --raw "$CHANNEL" --internal "$INTERNAL" --leaves "$LEAVES" \
      --json "$out/$tag.hash.json" --label "$tag" --canon "$canon" \
    > "$HASHLOG" 2>&1 &
  hash_pid=$!
  set +e
  wait "$proof_pid"; proof_rc=$?
  wait "$hash_pid"; hash_rc=$?
  set -e
  rm -f "$CHANNEL"
  cp "$PRISTINE" "$LIVE"
  rm -f "$ADIR/$objdir/$base.native"
  if [ "$proof_rc" -ne 0 ]; then
    echo "RECORD_FAILED $tag proof_rc=$proof_rc (see $RUNLOG)" >&2
    tail -20 "$RUNLOG" >&2
    exit 1
  fi
  if [ "$hash_rc" -ne 0 ]; then
    echo "HASH_FAILED $tag hash_rc=$hash_rc (see $HASHLOG)" >&2
    tail -10 "$HASHLOG" >&2
    exit 1
  fi
fi

cp "$PRISTINE" "$LIVE"
if grep -Eq 'Parse error|Exception:|Fatal error|proof_object:' "$RUNLOG"; then
  echo "RECORD_FAILED $tag (toplevel error; see $RUNLOG)" >&2
  grep -nE 'Parse error|Exception:|Fatal error|proof_object:' "$RUNLOG" | head -5 >&2
  exit 1
fi
grep -E 'PROOF_DAG_NODES|Running time|cap\.sh:' "$RUNLOG" | tail -4
grep -E 'HASHED|cap\.sh:' "$HASHLOG" | tail -2
echo "INDEX $INTERNAL $LEAVES"
