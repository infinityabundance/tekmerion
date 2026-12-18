#!/usr/bin/env bash
# check_mont_help_image_replay.sh -- full-replay firing control for the
# preloaded Mont_help image (T11.114.3).
#
# Regenerates the image and semantic table from the committed helper proof
# sources with the real kernel (never `--use-image`) and compares BOTH the
# regenerated image bytes and the real-kernel semantic table against the
# committed `mont_help.image`, `mont_help_image.semantics.txt` and the pins in
# `mont_help_image.digest`.  Any missing file, digest mismatch, byte
# difference, or missing/shifted marker fails closed (non-zero, no OK line).
#
# The heavy generator/compile/load steps run inside build_mont_help_image.sh
# through tools/cap.sh, one process at a time.  This wrapper itself performs no
# uncapped heavy work.  Unit tests exercise the comparison logic without a
# kernel run via `--compare-only <image> <semantics>`.
#
# Usage:
#   research/dev-corpus/mont/check_mont_help_image_replay.sh \
#       [--workdir DIR] [--cap MEM] [--generate-timeout SECS]
#   research/dev-corpus/mont/check_mont_help_image_replay.sh \
#       --compare-only <image> <semantics>
#
# Environment: HOL_LIGHT_DIR, APPROVED_LIB_DIR, MONT_CAP, MONT_COMPILE_TIMEOUT,
#              MONT_GENERATE_TIMEOUT, MONT_RUN_TIMEOUT (read by
#              build_mont_help_image.sh).

set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
COMMITTED_IMAGE="$HERE/mont_help.image"
COMMITTED_SEMANTICS="$HERE/mont_help_image.semantics.txt"
DIGEST_FILE="$HERE/mont_help_image.digest"
BUILD="$HERE/build_mont_help_image.sh"
MARKER_TOKEN="TEKMERION_PRELOADED_IMAGE_MARKER_V1"

WORKDIR="${MONT_REPLAY_CHECK_DIR:-$ROOT/.bench/mont_help_replay_check}"
CAP="${MONT_CAP:-6G}"
GENERATE_TIMEOUT="${MONT_GENERATE_TIMEOUT:-1200}"
COMPILE_TIMEOUT="${MONT_COMPILE_TIMEOUT:-900}"
RUN_TIMEOUT="${MONT_RUN_TIMEOUT:-300}"
COMPARE_ONLY=0
COMPARE_IMAGE=""
COMPARE_SEMANTICS=""

fail() {
  echo "check_mont_help_image_replay: FAIL reason=$1" >&2
  echo "MONT_HELP_REPLAY_CHECK_FAIL" >&2
  exit 1
}

compare_artifacts() {
  local image="$1" semantics="$2"
  [ -f "$image" ] || fail "image-missing:$image"
  [ -f "$semantics" ] || fail "semantics-missing:$semantics"
  [ -f "$COMMITTED_IMAGE" ] || fail "committed-image-missing:$COMMITTED_IMAGE"
  [ -f "$COMMITTED_SEMANTICS" ] || fail "committed-semantics-missing:$COMMITTED_SEMANTICS"
  [ -f "$DIGEST_FILE" ] || fail "digest-file-missing:$DIGEST_FILE"

  local want_image want_sem
  want_image="$(sed -n 's/^image_sha256=//p' "$DIGEST_FILE" | head -1)"
  want_sem="$(sed -n 's/^semantics_sha256=//p' "$DIGEST_FILE" | head -1)"
  [ -n "$want_image" ] || fail "digest-missing-image_sha256"
  [ -n "$want_sem" ] || fail "digest-missing-semantics_sha256"

  local committed_image_sha committed_sem_sha
  committed_image_sha="$(sha256sum "$COMMITTED_IMAGE" | cut -d' ' -f1)"
  committed_sem_sha="$(sha256sum "$COMMITTED_SEMANTICS" | cut -d' ' -f1)"
  [ "$want_image" = "$committed_image_sha" ] || fail "committed-image-digest-drift:digest=$want_image:file=$committed_image_sha"
  [ "$want_sem" = "$committed_sem_sha" ] || fail "committed-semantics-digest-drift:digest=$want_sem:file=$committed_sem_sha"

  local got_image got_sem
  got_image="$(sha256sum "$image" | cut -d' ' -f1)"
  got_sem="$(sha256sum "$semantics" | cut -d' ' -f1)"
  [ "$got_image" = "$want_image" ] || fail "image-sha256-mismatch:got=$got_image:expected=$want_image"
  [ "$got_sem" = "$want_sem" ] || fail "semantics-sha256-mismatch:got=$got_sem:expected=$want_sem"
  cmp -s "$image" "$COMMITTED_IMAGE" || fail "image-bytes-differ-from-committed:got=$image"
  cmp -s "$semantics" "$COMMITTED_SEMANTICS" || fail "semantics-bytes-differ-from-committed:got=$semantics"

  echo "check_mont_help_image_replay: image_sha256=$got_image semantics_sha256=$got_sem"
  echo "MONT_HELP_REPLAY_CHECK_OK"
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    --workdir)
      [ "$#" -ge 2 ] || fail "missing-value-for---workdir"
      WORKDIR="$2"; shift 2;;
    --cap)
      [ "$#" -ge 2 ] || fail "missing-value-for---cap"
      CAP="$2"; shift 2;;
    --generate-timeout)
      [ "$#" -ge 2 ] || fail "missing-value-for---generate-timeout"
      GENERATE_TIMEOUT="$2"; shift 2;;
    --compare-only)
      [ "$#" -ge 3 ] || fail "compare-only-needs-image-and-semantics"
      COMPARE_ONLY=1; COMPARE_IMAGE="$2"; COMPARE_SEMANTICS="$3"; shift 3;;
    -h|--help) sed -n '2,34p' "$0"; exit 0;;
    *) fail "unknown-argument:$1";;
  esac
done

if [ "$COMPARE_ONLY" -eq 1 ]; then
  compare_artifacts "$COMPARE_IMAGE" "$COMPARE_SEMANTICS"
  exit 0
fi

[ -x "$ROOT/tools/cap.sh" ] || fail "missing-tools-cap-sh"
[ -f "$BUILD" ] || fail "missing-build-script:$BUILD"
mkdir -p "$WORKDIR"

if ! MONT_CAP="$CAP" \
     MONT_GENERATE_TIMEOUT="$GENERATE_TIMEOUT" \
     MONT_COMPILE_TIMEOUT="$COMPILE_TIMEOUT" \
     MONT_RUN_TIMEOUT="$RUN_TIMEOUT" \
     "$BUILD" "$WORKDIR"; then
  fail "full-replay-build-failed:workdir=$WORKDIR"
fi

[ -f "$WORKDIR/real_lib/mont_help.ml" ] || fail "real-lib-source-missing"
[ -f "$WORKDIR/preloaded_lib/mont_help.ml" ] || fail "preloaded-lib-source-missing"
if [ -e "$WORKDIR/real_lib/TEKMERION_PRELOADED_IMAGE_MARKER" ] \
   || grep -q "$MARKER_TOKEN" "$WORKDIR/real_lib/mont_help.ml" \
   || grep -q 'Marshal.from_string' "$WORKDIR/real_lib/mont_help.ml"; then
  fail "real-lib-carries-preloaded-marker"
fi
[ -f "$WORKDIR/preloaded_lib/TEKMERION_PRELOADED_IMAGE_MARKER" ] || fail "preloaded-lib-marker-file-missing"
grep -q "$MARKER_TOKEN" "$WORKDIR/preloaded_lib/mont_help.ml" || fail "preloaded-loader-marker-missing"

compare_artifacts "$WORKDIR/images/mont_help.image" "$WORKDIR/build/semantics.real.txt"
echo "MONT_HELP_REPLAY_CONTROL_RAN workdir=$WORKDIR"
