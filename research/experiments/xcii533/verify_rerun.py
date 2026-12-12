#!/usr/bin/env python3
"""Compare an isolated default-seed re-run against the committed XCII.464 manifest.

Two things are separated:

* **Generator content** — sources, objects, layout and generated queries.  These
  are what the seed/path parameterisation controls.  They must match for all 150
  variants, and a mismatch is a failure.
* **Emitter answer rows** — the emitted answer digests.  These are a function of
  the *emitter binary and `pass_close.rs`*, not of the seed parameterisation.
  The committed manifest predates the current emitter (XCII.483/490/521
  supersede several answers), so drift is reported but does not fail the
  parameterisation check.
"""

import json
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
COMMITTED = REPO / "research/experiments/xcii464/manifest.json"
RERUN = REPO / ".bench/xcii533/repro_default_manifest.json"


def main():
    committed = json.loads(COMMITTED.read_text())
    rerun = json.loads(RERUN.read_text())
    content_problems = []
    answer_drift = {}

    for key in ("seeds", "role_order", "registers", "original_role_map",
                "fixed_abi", "layout_derivation", "baseline_original"):
        if committed.get(key) != rerun.get(key):
            content_problems.append(f"top-level {key} differs")

    for op in committed["operators_order"]:
        c = committed["operators"][op]
        r = rerun["operators"][op]
        if c["assembled"] != r["assembled"]:
            content_problems.append(f"{op}: assembled differs")
        if len(c["variants"]) != len(r["variants"]):
            content_problems.append(f"{op}: variant count differs")
            continue
        for cv, rv in zip(c["variants"], r["variants"]):
            for field in ("index", "source_sha256", "object_sha256",
                          "object_bytes", "text_size", "ret_full_offset",
                          "ret_stripped_offset", "generated_query_sha256",
                          "metadata", "layout_changed",
                          "generated_query_equals_frozen"):
                if cv.get(field) != rv.get(field):
                    content_problems.append(f"{op}[{cv['index']}]: {field} differs")
            if cv.get("role_map") != rv.get("role_map"):
                content_problems.append(f"{op}[{cv['index']}]: role_map differs")
        for arm in ("frozen_query", "generated_query"):
            cres = c["arms"][arm]["results"]
            rres = r["arms"][arm]["results"]
            if len(cres) != len(rres):
                content_problems.append(f"{op}/{arm}: result count differs")
                continue
            drift = 0
            for ca, ra in zip(cres, rres):
                if (ca.get("emitter_rc"), ca.get("answer_sha256"), ca.get("answer_bytes")) != \
                   (ra.get("emitter_rc"), ra.get("answer_sha256"), ra.get("answer_bytes")):
                    drift += 1
            if drift:
                answer_drift[f"{op}/{arm}"] = drift

    if content_problems:
        print(f"GENERATOR CONTENT FAILED: {len(content_problems)} mismatches")
        for problem in content_problems[:40]:
            print("  " + problem)
        sys.exit(1)

    print("GENERATOR CONTENT OK: 150 variants; sources, objects, layout and "
          "generated queries identical")
    print("ANSWER ROWS DRIFT (emitter-version-bound, not a parameterisation "
          f"failure): {json.dumps(answer_drift, sort_keys=True)}")
    print(f"emitter mtime: {REPO / 'target/debug/emit_x86'}")
    sys.exit(0)


if __name__ == "__main__":
    main()
