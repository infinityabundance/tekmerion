#!/usr/bin/env python3
"""Re-write the XCII.534 variant manifest with transcript digests.

The sweep records each row immediately; this finalizer reloads those rows and
rewrites ``variant-manifest.json`` so every variant also carries the sha256 of
its sealed-kernel transcript.  It does not re-run any proof.
"""

import importlib.util
import json
from pathlib import Path

HERE = Path(__file__).resolve()
REPO = HERE.parents[3]
spec = importlib.util.spec_from_file_location("run_sweep", HERE.parent / "run_sweep.py")
run_sweep = importlib.util.module_from_spec(spec)
spec.loader.exec_module(run_sweep)


def main():
    generator_manifest = REPO / "research/experiments/xcii534/generator-manifest.json"
    results_path = REPO / ".bench/xcii534/results.jsonl"
    manifest_path = REPO / "research/experiments/xcii534/variant-manifest.json"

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
    missing = [v["index"] for v in manifest["variants"]
               if v.get("kernel_status") != "not-run" and not v.get("transcript_sha256")]
    print("counts:", json.dumps(manifest["counts"], sort_keys=True))
    print("stop:", stop)
    print("missing transcript digests:", missing)


if __name__ == "__main__":
    main()
