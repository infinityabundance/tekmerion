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
    python3 - "$task" "$manifest" "$query" <<'PY'
import hashlib
import json
import os
import sys

task, manifest_path, query = sys.argv[1], sys.argv[2], sys.argv[3]


def fail(code, message):
    print(message, file=sys.stderr)
    sys.exit(code)


def hex64(value):
    value = (value or "").strip().lower()
    return value if len(value) == 64 and all(c in "0123456789abcdef" for c in value) else ""


try:
    with open(manifest_path, "r", encoding="utf-8") as handle:
        data = json.load(handle)
except (OSError, ValueError) as exc:
    fail(2, f"sealed-binding: cannot read sealed manifest {manifest_path}: {exc}")

tasks = data.get("tasks") if isinstance(data, dict) else None
if not isinstance(tasks, list):
    fail(2, f"sealed-binding: {manifest_path} has no tasks array")

entry = None
for candidate in tasks:
    if isinstance(candidate, dict) and candidate.get("task") == task:
        entry = candidate
        break
if entry is None:
    fail(4, f"sealed-binding: no sealed manifest entry for {task} in {manifest_path}")

object_sha = hex64(entry.get("object_sha256"))
statement_sha = hex64(entry.get("statement_sha256"))
if not object_sha or not statement_sha:
    fail(4, f"sealed-binding: sealed manifest entry for {task} carries no digest")

if query:
    try:
        with open(query, "rb") as handle:
            actual = hashlib.sha256(handle.read()).hexdigest()
    except OSError as exc:
        fail(2, f"sealed-binding: cannot read query {query}: {exc}")
    if actual != statement_sha:
        fail(
            4,
            "sealed-binding: query sha256 %s does not match the sealed query %s"
            % (actual, statement_sha),
        )

print("expected_source=manifest")
print("derive_expected=1")
print("object_sha256=%s" % object_sha)
print("statement_sha256=%s" % statement_sha)
print("object_path=%s" % (entry.get("object_path") or ""))
if query:
    print("query_verified=yes")
PY
    ;;
  extract)
    [ -n "$transcript" ] || { echo "sealed-binding: extract needs --transcript" >&2; exit 2; }
    [ -f "$transcript" ] || { echo "sealed-binding: transcript not found: $transcript" >&2; exit 2; }
    python3 - "$transcript" <<'PY'
import re
import sys

path = sys.argv[1]
try:
    with open(path, "r", encoding="utf-8", errors="replace") as handle:
        text = handle.read()
except OSError as exc:
    print(f"sealed-binding: cannot read transcript {path}: {exc}", file=sys.stderr)
    sys.exit(2)

found = set(re.findall(r"(?m)^===EXPECTED=== ([0-9a-fA-F]{64})$", text))
found = {value.lower() for value in found}
if len(found) != 1:
    print(
        "sealed-binding: expected exactly one ===EXPECTED=== digest, found %d"
        % len(found),
        file=sys.stderr,
    )
    sys.exit(4)
print(found.pop())
PY
    ;;
  *)
    echo "sealed-binding: unknown mode '$mode' (lookup, extract)" >&2
    exit 2;;
esac
