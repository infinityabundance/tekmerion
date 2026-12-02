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
exec python3 - "$JSON" "${1:-}" <<'PY'
import json, sys

path, want = sys.argv[1], sys.argv[2]
with open(path) as f:
    audit = json.load(f)

profiles = {}
for p in audit.get("inference_profiles", {}).get("tasks", []):
    profiles[p["task"]] = p

tasks = audit.get("tasks", [])
if want:
    tasks = [t for t in tasks if t.get("task") == want]
    if not tasks:
        syls = [t.get("task") for t in audit.get("tasks", [])]
        sys.exit(f"no such task {want!r} (audit has {len(syls)} tasks)")

for t in tasks:
    task = t.get("task")
    print(task)
    print(f"  provenance:       {t.get('provenance')}")
    print(f"  own_upstream:     {t.get('own_upstream')}")
    print(f"  own_run:          {t.get('own_run')}")
    print(f"  other_file:       {t.get('other_file')}")
    print(f"  other_run:        {t.get('other_run')}")
    print(f"  nontrivial_lines: {t.get('nontrivial_lines')}")
    print(f"  answer_sha256:    {t.get('answer_sha256')}")
    p = profiles.get(task)
    if p:
        h, g = p["human_body"], p["generated_body"]
        print(f"  human_body:       {h}")
        print(f"  generated_body:   {g}")
        print(f"  abs_diff:         {g - h:+d}")
        print(f"  ratio:            {g / h:.6f}")
        print(f"  classification:   {p.get('classification')}")
        print(f"  solver:           {p.get('solver')}")
    print()
PY
