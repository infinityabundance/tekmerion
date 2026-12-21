#!/bin/bash
# XCII.554 -- sealed-population binding lookup for the standard capture path
# (T11.95.2).
#
# The standard sealed capture refuses a target unless it has an independently
# prepared expected-statement digest in
# `research/axis-a/expected-statements.csv`.  The eight Montgomery census
# targets are frozen in the population-2 sealed manifest
# (`research/sealed/population2/harness-manifest.json`) but have no row in that
# CSV, so the standard path refused them before any kernel run.
#
# This helper resolves the manifest half of the binding -- the frozen object
# digest and the frozen query digest -- and reports that the conclusion digest
# must be derived inside the capture process by the `--derive-expected` logic.
# It reads data only; it does not run a proof and it cannot admit anything.
#
# Usage:
#   tools/sealed_capture_binding.sh lookup --task <task> --manifest <json> \
#       [--query <file>]
#   tools/sealed_capture_binding.sh extract --transcript <file>
#
# `lookup` exits 0 and prints one `name=value` per line:
#   expected_source=manifest
#   derive_expected=1
#   object_sha256=<hex>          frozen object digest from the manifest
#   statement_sha256=<hex>       frozen query digest from the manifest
#   object_path=<path>           manifest object path (relative to the manifest)
#   query_verified=yes           only when --query was supplied and matched
#
# Exit 4 when the task has no manifest entry (no digest is derivable), or when
# --query does not hash to the manifest statement digest (the supplied statement
# is not the sealed query).  Exit 2 on usage or unreadable input.
#
# `extract` prints the single `===EXPECTED=== <hex>` digest from a capture
# transcript.  Exit 4 when there is no such line, more than one distinct digest,
# or the digest is not 64 hex characters.
set -u
ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"

usage() {
  sed -n '20,42p' "$0"
  exit "${1:-2}"
}

[ "$#" -ge 1 ] || usage 2
mode="$1"; shift

task="" manifest="" query="" transcript=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    --task) task="${2:-}"; shift 2;;
    --manifest) manifest="${2:-}"; shift 2;;
    --query) query="${2:-}"; shift 2;;
    --transcript) transcript="${2:-}"; shift 2;;
    -h|--help) usage 0;;
    *) echo "sealed-binding: unknown argument $1" >&2; exit 2;;
  esac
done

case "$mode" in
  lookup)
    [ -n "$task" ] || { echo "sealed-binding: lookup needs --task" >&2; exit 2; }
    [ -n "$manifest" ] || { echo "sealed-binding: lookup needs --manifest" >&2; exit 2; }
    args=(lookup --task "$task" --manifest "$manifest")
    if [ -n "$query" ]; then args+=(--query "$query"); fi
    exec "$ROOT/tools/run_native.sh" "$ROOT" sealed_capture_binding "${args[@]}"
    ;;
  extract)
    [ -n "$transcript" ] || { echo "sealed-binding: extract needs --transcript" >&2; exit 2; }
    [ -f "$transcript" ] || { echo "sealed-binding: transcript not found: $transcript" >&2; exit 2; }
    exec "$ROOT/tools/run_native.sh" "$ROOT" sealed_capture_binding extract --transcript "$transcript"
    ;;
  *)
    echo "sealed-binding: unknown mode '$mode' (lookup, extract)" >&2
    exit 2;;
esac
