#!/bin/sh
# Generate the inference_profiles block of research/receipts/xcii22-provenance-audit.json
# from an XCII.27 measurement run.  The block is derived data: never hand-edit it.
#
# usage:
#   tools/provenance_profiles.sh --write   # replace the block in the audit JSON
#   tools/provenance_profiles.sh --check   # exit 1 if the committed block is stale
#   tools/provenance_profiles.sh --print   # print the freshly generated block
#
# The measurement file is .bench/xcii27/measurements.json, or
# $TEKMERION_PROFILE_MEASUREMENTS.  It is produced by the measurement run
# documented in research/receipts/xcii27-profile-positive-control.md; it needs
# the .bench HOL Light kernel and is therefore not committed.  Without it the
# script fails closed and never invents a profile.
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
AUDIT="$ROOT/research/receipts/xcii22-provenance-audit.json"
MEAS="${TEKMERION_PROFILE_MEASUREMENTS:-$ROOT/.bench/xcii28/measurements.json}"
MODE=${1:---check}

exec "$ROOT/tools/run_native.sh" "$ROOT" script_support provenance-profiles \
  --audit "$AUDIT" --measurements "$MEAS" --mode "$MODE"
