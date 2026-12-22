#!/bin/sh
# Generate provenance prose figures from the machine-readable audit.
#
# Every run length quoted in the XCII.22/23/24/26 receipts is meant to come from
# here, not from a hand copy, so the prose cannot drift from the detector output.
#
# usage: tools/provenance_figures.sh [TASK_ID]
#   with no argument, prints every task in the audit;
#   with a task id, prints that task (and its inference profile, if present).
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
JSON="$ROOT/research/receipts/xcii22-provenance-audit.json"
if [ -n "${1:-}" ]; then
  exec "$ROOT/tools/run_native.sh" "$ROOT" script_support provenance-figures --json "$JSON" --task "$1"
else
  exec "$ROOT/tools/run_native.sh" "$ROOT" script_support provenance-figures --json "$JSON"
fi
