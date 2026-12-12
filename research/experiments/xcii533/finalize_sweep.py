#!/usr/bin/env python3
"""Reclassify recorded sweep rows and rewrite the variant manifest.

The sweep records a row immediately after each run.  A run that reached the
kernel but raised a tactic has no ``===VERDICT===`` line; that is a kernel
refusal (``tactic-failed``), not an infrastructure crash.  This step corrects
that label and rewrites ``variant-manifest.json`` without re-running any proof.
"""

import json
from pathlib import Path

import importlib.util

HERE = Path(__file__).resolve()
REPO = HERE.parents[3]
spec = importlib.util.spec_from_file_location("run_sweep", HERE.parent / "run_sweep.py")
run_sweep = importlib.util.module_from_spec(spec)
spec.loader.exec_module(run_sweep)


def main():
    generator_manifest = REPO / ".bench/xcii533/generator-manifest.json"
    results_path = REPO / ".bench/xcii533/results.jsonl"
    manifest_path = REPO / "research/experiments/xcii533/variant-manifest.json"

    generator_data, plan = run_sweep.load_plan(generator_manifest)
    rows = []
    for line in results_path.read_text().splitlines():
        if not line.strip():
            continue
        row = json.loads(line)
        if row.get("kernel_status") == "no-verdict" and row.get("tactic_exception"):
            row["kernel_status"] = "tactic-failed"
        rows.append(row)

    stop = "wall-clock deadline reached"
    if manifest_path.is_file():
        stop = json.loads(manifest_path.read_text()).get("stop", stop)
    attempted = {(r["operator"], r["index"]) for r in rows
                 if r.get("kernel_status") != "not-run"}
    if all((item["operator"], item["index"]) in attempted for item in plan):
        stop = f"completed all {len(plan)} variants"

    manifest = run_sweep.write_manifest(manifest_path, generator_manifest,
                                        generator_data, plan, rows, stop)
    print("counts:", json.dumps(manifest["counts"], sort_keys=True))
    print("stop:", stop)


if __name__ == "__main__":
    main()
