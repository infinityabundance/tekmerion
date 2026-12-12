#!/usr/bin/env python3
"""Append the XCII.533 continuation results to the receipt (append-only)."""

import json
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
MANIFEST = REPO / "research/experiments/xcii533/variant-manifest.json"
RECEIPT = REPO / "research/receipts/xcii533-heldout-seed.md"
BENCH = REPO / ".bench/xcii533"
ABBREV = {"register_permutation": "reg", "schedule_reordering": "sched",
          "instruction_substitution": "subst"}


def read(path):
    path = Path(path)
    return path.read_text().strip() if path.is_file() else ""


def ranges(indices):
    out = []
    start = prev = None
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


def main():
    data = json.loads(MANIFEST.read_text())
    variants = data["variants"]
    counts = {op: {"checked": 0, "refused": 0, "crashed": 0, "not_run": 0, "total": 0}
              for op in data["operators_order"]}
    remaining = {}
    tactic = []
    for entry in variants:
        op = entry["operator"]
        b = counts[op]
        b["total"] += 1
        status = entry["kernel_status"]
        if status == "checked":
            b["checked"] += 1
        elif status == "not-run":
            b["not_run"] += 1
            remaining.setdefault(op, []).append(entry["index"])
        elif status == "tactic-failed" or entry.get("verdict_line"):
            b["refused"] += 1
            if status == "tactic-failed":
                tactic.append((op, entry["index"]))
        else:
            b["crashed"] += 1

    lines = []
    add = lines.append
    add("")
    add("---")
    add("")
    add("## 7. Continuation (same day) — register 50/50; schedule/substitution partial")
    add("")
    add("This section is **appended**; it supersedes the per-operator counts in §3 for the")
    add("rows below. Same rules: one HOL process at a time,")
    add("`tools/cap.sh --timeout 900 3G --`, no commit or push.")
    add("")
    add("Resource record for the continuation:")
    add("")
    add("```")
    add(read(BENCH / "resource_after_cont.txt") or "(not captured)")
    add("```")
    add("")
    add("Updated counts by operator (checked / refused / crashed / not run):")
    add("")
    add("| operator | total | checked | refused | crashed | not run |")
    add("| --- | --- | --- | --- | --- | --- |")
    for op in data["operators_order"]:
        b = counts[op]
        add(f"| {op} | {b['total']} | {b['checked']} | {b['refused']} | "
            f"{b['crashed']} | {b['not_run']} |")
    total_checked = sum(b["checked"] for b in counts.values())
    add("")
    add(f"**register_permutation is {counts['register_permutation']['checked']}/50 checked.**")
    add("")
    add("Remaining `not-run` indices (a clean prefix per operator, so the first undone")
    add("index is the next to run):")
    add("")
    add("| operator | remaining not-run indices | count |")
    add("| --- | --- | --- |")
    for op in data["operators_order"]:
        idx = remaining.get(op, [])
        add(f"| {op} | {ranges(idx)} | {len(idx)} |")
    add("")
    if tactic:
        add("Kernel tactic failures (a row, not skipped): "
            + ", ".join(f"{ABBREV[op]}_{idx:03d}" for op, idx in tactic) + ".")
        add("")
    add(f"Total rows with a kernel outcome: {total_checked} checked, "
        f"{sum(b['refused'] for b in counts.values())} refused, "
        f"{sum(b['crashed'] for b in counts.values())} crashed, "
        f"{sum(b['not_run'] for b in counts.values())} not run.")
    add("")
    add("Stopping point: **" + str(data.get("stop")) + "**.")
    add("")
    add("Standard `madd` digest after the continuation:")
    add("")
    add("```")
    add(f"{read(BENCH / 'std_after_cont.sha')}  {read(BENCH / 'std_after_cont.bytes')} B")
    add("```")
    add("")
    add("`git --no-optional-locks status --short`:")
    add("")
    add("```")
    add(read(BENCH / "git_status_after_cont.txt"))
    add("```")
    add("")
    add("Boundary: still **same-algorithm mutations** (register permutation, "
        "independence-checked schedule reordering, dead-flag-guarded substitution), not")
    add("blind synthesis. `status=checked hyp=0 frees=0 axiom_mask=1,2,3` proves the")
    add("mutated object's own statement; strict admission remains a separate identity gate")
    add("(`ConclusionMismatch`/`ObjectMismatch`). The schedule tactic failures are a")
    add("held-out robustness gap, recorded as `refused`, not hidden.")

    with RECEIPT.open("a") as handle:
        handle.write("\n".join(lines) + "\n")
    print(f"appended to {RECEIPT.relative_to(REPO)}")
    print(json.dumps(counts, sort_keys=True))


if __name__ == "__main__":
    main()
