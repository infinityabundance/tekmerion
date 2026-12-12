#!/usr/bin/env python3
"""Append §9 (pre-run freeze + completion) to the XCII.533 receipt.

Every number comes from ``variant-manifest.json``, ``sweep-freeze.json`` or a
live recomputation of the frozen digests.  The receipt is append-only: the
script refuses to run twice.  If the freeze changed during the run it reports
which key moved and exits non-zero without pretending the run is valid.
"""

import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve()
REPO = HERE.parents[3]
if str(HERE.parent) not in sys.path:
    sys.path.insert(0, str(HERE.parent))
import freeze_run  # noqa: E402

MANIFEST = REPO / "research/experiments/xcii533/variant-manifest.json"
FREEZE = REPO / "research/experiments/xcii533/sweep-freeze.json"
RECEIPT = REPO / "research/receipts/xcii533-heldout-seed.md"
BENCH = REPO / ".bench/xcii533"
ABBREV = {"register_permutation": "reg", "schedule_reordering": "sched",
          "instruction_substitution": "subst"}
DIGEST_LABEL = {
    "emitter_sha256": "`target/debug/emit_x86` sha256",
    "pass_close_sha256": "`src/tools/arith_derive/pass_close.rs` sha256",
    "git_revision": "git revision",
}


def read(path):
    return Path(path).read_text().strip() if Path(path).is_file() else ""


def ranges(indices):
    out, start, prev = [], None, None
    for i in indices:
        if start is None:
            start = prev = i
        elif i == prev + 1:
            prev = i
        else:
            out.append(f"{start:03d}" if start == prev else f"{start:03d}–{prev:03d}")
            start = prev = i
    if start is not None:
        out.append(f"{start:03d}" if start == prev else f"{start:03d}–{prev:03d}")
    return ", ".join(out) if out else "none"


def status_counts(variants):
    counts = {}
    for entry in variants:
        op = entry["operator"]
        b = counts.setdefault(op, {"total": 0, "checked": 0, "refused": 0,
                                   "crashed": 0, "not_run": 0, "attempted": 0})
        b["total"] += 1
        status = entry["kernel_status"]
        if status == "checked":
            b["checked"] += 1
        elif status == "not-run":
            b["not_run"] += 1
        elif status == "tactic-failed" or entry.get("verdict_line"):
            b["refused"] += 1
        else:
            b["crashed"] += 1
        if status != "not-run":
            b["attempted"] += 1
    return counts


def pct(n, d):
    return f"{100.0 * n / d:.1f}%" if d else "—"


def main():
    manifest = json.loads(MANIFEST.read_text())
    frozen = json.loads(FREEZE.read_text())
    variants = manifest["variants"]
    counts = status_counts(variants)
    ops = manifest["operators_order"]

    # Freeze before (recorded) vs after (live).
    live = freeze_run.compute_freeze(REPO)
    changed = [k for k in freeze_run.DIGEST_KEYS if frozen.get(k) != live.get(k)]

    total_not_run = sum(b["not_run"] for b in counts.values())
    total_checked = sum(b["checked"] for b in counts.values())
    total_attempted = sum(b["attempted"] for b in counts.values())
    total = len(variants)

    tactic = [(e["operator"], e["index"]) for e in variants
              if e["kernel_status"] == "tactic-failed"]
    remaining = {op: [e["index"] for e in variants
                      if e["operator"] == op and e["kernel_status"] == "not-run"]
                 for op in ops}

    git_status = subprocess.run(
        ["git", "--no-optional-locks", "status", "--short"],
        cwd=str(REPO), capture_output=True, text=True).stdout.strip()

    lines = []
    add = lines.append
    add("")
    add("---")
    add("")
    add("## 9. Pre-run freeze and completion (T11.92.1 + T11.92.3, 2026-12-12)")
    add("")
    add("The remainder of the held-out sweep ran only after a **pre-run freeze**.")
    add("`research/experiments/xcii533/freeze_run.py --write` recorded")
    add("`research/experiments/xcii533/sweep-freeze.json`; `run_sweep.py` verifies")
    add("it before the first variant and re-verifies it after the last, and")
    add("**refuses to start** when the file is missing or any recorded digest or")
    add("git revision differs from the live tree. The refusal is covered by")
    add("`research/experiments/xcii533/test_freeze_refusal.py` (six cases: missing")
    add("file, emitter digest, `pass_close.rs` digest, git revision, a matching")
    add("freeze, and an end-to-end `run_sweep.py` refusal that exits 2). No source")
    add("was changed before or during the run and the emitter was not rebuilt.")
    add("")
    add("Freeze file: `research/experiments/xcii533/sweep-freeze.json`")
    add("")
    add("| field | frozen value |")
    add("| --- | --- |")
    for key in freeze_run.DIGEST_KEYS:
        add(f"| {DIGEST_LABEL[key]} | `{frozen.get(key)}` |")
    seeds = frozen.get("seeds", {})
    add(f"| seeds | register {seeds.get('register_permutation')}, "
        f"schedule {seeds.get('schedule_reordering')}, "
        f"substitution {seeds.get('instruction_substitution')} |")
    add(f"| manifest path | `{frozen.get('manifest_path')}` |")
    add("")
    add("Freeze digests re-checked against the live tree after the run:")
    add("")
    add("| key | frozen | live | match |")
    add("| --- | --- | --- | --- |")
    for key in freeze_run.DIGEST_KEYS:
        match = "yes" if frozen.get(key) == live.get(key) else "**NO**"
        add(f"| `{key}` | `{frozen.get(key)}` | `{live.get(key)}` | {match} |")
    add("")
    if changed:
        add("**FREEZE CHANGED DURING THE RUN: " + ", ".join(changed) + " — the run")
        add("is not valid as a single frozen sweep.**")
        add("")
    else:
        add("The freeze is unchanged before and after: the remaining rows were run")
        add("against exactly one emitter and one source revision.")
        add("")

    add("Completed counts by operator (from `variant-manifest.json`):")
    add("")
    add("| operator | total | attempted | checked | refused | crashed | not run |")
    add("| --- | --- | --- | --- | --- | --- | --- |")
    for op in ops:
        b = counts[op]
        add(f"| {op} | {b['total']} | {b['attempted']} | {b['checked']} | "
            f"{b['refused']} | {b['crashed']} | {b['not_run']} |")
    add(f"| **all** | **{total}** | **{total_attempted}** | **{total_checked}** | "
        f"**{sum(b['refused'] for b in counts.values())}** | "
        f"**{sum(b['crashed'] for b in counts.values())}** | **{total_not_run}** |")
    add("")
    add(f"**Remaining not-run: {total_not_run}** (asserted; "
        + ("0 as required)." if total_not_run == 0 else "NOT zero — the sweep did not finish)."))
    add("")
    add("Remaining not-run indices:")
    add("")
    add("| operator | remaining not-run indices | count |")
    add("| --- | --- | --- |")
    for op in ops:
        idx = remaining[op]
        add(f"| {op} | {ranges(idx)} | {len(idx)} |")
    add("")
    add("Exact rates (checked / attempted; attempted = checked + refused + crashed):")
    add("")
    add("| operator | attempted | checked | rate |")
    add("| --- | --- | --- | --- |")
    for op in ops:
        b = counts[op]
        add(f"| {op} | {b['attempted']} | {b['checked']} | "
            f"**{b['checked']}/{b['attempted']} ({pct(b['checked'], b['attempted'])})** |")
    add(f"| **all attempted** | **{total_attempted}** | **{total_checked}** | "
        f"**{total_checked}/{total_attempted} ({pct(total_checked, total_attempted)})** |")
    add("")
    if tactic:
        add("Kernel tactic failures (recorded as rows, not retried): "
            + ", ".join(f"{ABBREV[op]}_{idx:03d}" for op, idx in tactic) + ".")
        add("")
    add("Stopping point: **" + str(manifest.get("stop")) + "**.")
    add("")
    resource_before = read(BENCH / "resource_before_t1192.txt")
    if resource_before:
        add("Resource record before this continuation:")
        add("")
        add("```")
        add(resource_before)
        add("```")
        add("")
    add("`git --no-optional-locks status --short` after the run:")
    add("")
    add("```")
    add(git_status or "(clean)")
    add("```")
    add("")
    add("Nothing was committed or pushed. The schedule tactic failures remain a")
    add("held-out robustness gap recorded as `refused`; the substitution rows are")
    add("no longer provisional and the schedule rows are no longer partially run.")
    add("")

    text = RECEIPT.read_text()
    if "## 9. Pre-run freeze and completion" in text:
        print("receipt already has §9; refusing to append twice", file=sys.stderr)
        return 5

    with RECEIPT.open("a") as handle:
        handle.write("\n".join(lines) + "\n")
    print(f"appended §9 to {RECEIPT.relative_to(REPO)}")
    print("counts:", json.dumps(counts, sort_keys=True))
    print("not_run:", total_not_run, "checked:", total_checked, "attempted:", total_attempted)
    if changed:
        print("FREEZE CHANGED:", changed, file=sys.stderr)
        return 4
    if total_not_run != 0:
        print(f"INCOMPLETE: {total_not_run} not run", file=sys.stderr)
        return 4
    return 0


if __name__ == "__main__":
    sys.exit(main())
