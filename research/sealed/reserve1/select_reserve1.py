#!/usr/bin/env python3
"""T11.105.12 (XCII.639): deterministic reserve1 selection + blindness check.

Selection rule (written before any engine run): read the sorted task list of
research/axis-a/sealed-reserve.json (the active v1 reserve), take the first two
ids whose arch prefix is ``arm.`` and the first two whose arch prefix is
``x86.`` (4 targets, 2 per architecture), then sort the four by task id for the
manifest.

The blindness check scans research/receipts/** (metadata/text, never a proof)
for the 4 selected task ids and the 4 selected op tokens. The reserve is
publicly enumerated in research/axis-a/sealed-reserve.json and in
research/receipts/xcii599-reserve.md; the result is recorded honestly and no
blind claim is made.

Usage:
    python3 research/sealed/reserve1/select_reserve1.py --dry-run
    python3 research/sealed/reserve1/select_reserve1.py --write-preregistration
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[3]
RESERVE = ROOT / "research/axis-a/sealed-reserve.json"
COVERAGE = ROOT / "research/axis-a/coverage.csv"
RECEIPTS = ROOT / "research/receipts"
OUT_DIR = ROOT / "research/sealed/reserve1"
PREREG = OUT_DIR / "preregistration.json"
CHECK_TXT = OUT_DIR / "blindness-check-prefreeze.txt"
FREEZE_COMMIT = "90a6d8699e6bcc6bb3b997ad7eb8f9961cd0ea82"

SELECTION_RULE = (
    "Read the sorted task list of research/axis-a/sealed-reserve.json (the "
    "original 40-task protected, development-excluded evaluation reserve, "
    "v1). Take the first two ids prefixed 'arm.' and the first two ids prefixed "
    "'x86.' (4 targets, 2 per architecture). Sort the four by task id."
)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--write-preregistration", action="store_true")
    args = parser.parse_args()

    raw = RESERVE.read_bytes()
    reserve = json.loads(raw)
    tasks = reserve["tasks"]
    if tasks != sorted(tasks):
        raise SystemExit("reserve task list is not sorted")
    arm = [t for t in tasks if t.startswith("arm.")]
    x86 = [t for t in tasks if t.startswith("x86.")]
    selected = sorted(arm[:2] + x86[:2])

    rows = {
        row["task"]: row
        for row in csv.DictReader(COVERAGE.read_text(encoding="utf-8").splitlines())
    }
    targets = [
        {
            "task": task,
            "arch": rows[task]["arch"],
            "op": rows[task]["op"],
            "family": rows[task]["family"],
        }
        for task in selected
    ]

    text = "\n".join(
        path.read_text(encoding="utf-8", errors="ignore")
        for path in sorted(RECEIPTS.rglob("*"))
        if path.is_file()
    )
    named_tasks = sorted(t["task"] for t in targets if t["task"] in text)
    named_ops = sorted({t["op"] for t in targets if t["op"] in text})
    needles = [t["task"] for t in targets] + sorted({t["op"] for t in targets})
    hits = sorted(n for n in needles if n in text)
    result_line = "RECEIPT_NAMES_SELECTED " + repr(hits)
    check_text = (
        result_line
        + "\nselected_task_ids_named "
        + repr(named_tasks)
        + "\nselected_ops_named "
        + repr(named_ops)
        + "\n"
    )

    print("reserve_sha256", hashlib.sha256(raw).hexdigest())
    print("selected", selected)
    print(check_text, end="")

    if args.dry_run:
        return 0

    OUT_DIR.mkdir(parents=True, exist_ok=True)
    CHECK_TXT.write_text(check_text, encoding="utf-8")
    if not args.write_preregistration:
        return 0

    document = {
        "schema": "tekmerion-sealed-reserve1-preregistration/v1",
        "generated_for": "xcii639 / T11.105.12",
        "status": "preregistered-before-emission",
        "reserve": {
            "source": "research/axis-a/sealed-reserve.json",
            "source_sha256": hashlib.sha256(raw).hexdigest(),
            "schema": reserve["schema"],
            "seed": reserve["seed"],
            "seed_sha256": reserve["seed_sha256"],
            "size": reserve["size"],
            "task_list_sha256": reserve["sha256"],
            "note": (
                "At selection time this was the original 40-task protected, "
                "development-excluded evaluation reserve (v1). The 4 selected "
                "ids are recorded as spent in research/axis-a/sealed-reserve-spent.json "
                "and removed from the active 36-task list after archiving v1 "
                "byte-identically as research/axis-a/sealed-reserve-v1.json with "
                "its .ots alongside."
            ),
        },
        "selection_rule": {
            "rule": SELECTION_RULE,
            "per_arch": {"arm": 2, "x86": 2},
            "ordering": "original reserve task list is sorted; first 2 arm.* and first 2 x86.*; manifest sorted by task id",
            "written_before_any_engine_run": True,
            "selector": "research/sealed/reserve1/select_reserve1.py",
        },
        "targets": targets,
        "selected_task_ids": selected,
        "blindness_check": {
            "script": "research/sealed/reserve1/select_reserve1.py",
            "corpus": "research/receipts/**",
            "needles": "the 4 selected task ids and the 4 selected op tokens",
            "exit_code": 1 if hits else 0,
            "result_line": result_line,
            "selected_task_ids_named": named_tasks,
            "selected_ops_named": named_ops,
            "finding": (
                "Not blind. The reserve is publicly enumerated in "
                "research/axis-a/sealed-reserve.json and research/axis-a/sealed-reserve.md, "
                "and research/receipts/xcii599-reserve.md lists all 40 reserved ids, "
                "so all 4 selected task ids and all 4 selected op tokens are named "
                "under research/receipts/**. This is a protected, development-excluded "
                "evaluation reserve run, not a blind/independent-synthesis claim."
            ),
            "saved_output": "research/sealed/reserve1/blindness-check-prefreeze.txt",
        },
        "relaxations": [
            {
                "kind": "public-reserve-enumeration-op-relaxation",
                "ops": named_ops,
                "reason": (
                    "The selected op tokens are already named in research/receipts/** "
                    "because the reserve is publicly enumerated by design "
                    "(xcii599-reserve.md). The selected task ids are likewise named "
                    "there; no claim of blindness is made."
                ),
            }
        ],
        "record_rule": {
            "preregistration_selection_written_before_any_engine_run": True,
            "receipt_written_after_run": True,
        },
        "freeze_identity": {
            "kind": "commit-sha",
            "commit": FREEZE_COMMIT,
            "freeze_tag": FREEZE_COMMIT,
            "note": "immutable commit SHA at dispatch (branch staging, no tag created)",
        },
        "reserve_spend": {
            "planned_spent_ids": selected,
            "planned_active_size": len(tasks) - len(selected),
            "archive": "research/axis-a/sealed-reserve-v1.json",
            "archive_ots": "research/axis-a/sealed-reserve-v1.json.ots",
            "spent_record": "research/axis-a/sealed-reserve-spent.json",
        },
        "harness_repo_root": str(ROOT),
    }
    PREREG.write_text(json.dumps(document, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print("wrote", PREREG)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
