#!/usr/bin/env python3
"""Total the hand choices recorded in the construction records (T11.70.7).

A construction record lists the premises and the terminal stitch facts that a
human/agent chose by hand.  The count is a metric of *chosen premises*, not of
proof size and not of kernel steps: a large hand-guided proof may choose few
premises, and a small independent synthesis chooses none.  A record with zero
hand choices is the level-3 claim ("from the decoder and the certificates
alone"); it is reported as `0`, not treated as missing data.

Usage:

    python3 tools/hand_choices.py [--records DIR]

The default directory is `research/axis-a/construction-records/`.  Every record
must carry `hand_choices.count`, and that count must equal
`len(premises) + len(terminal_stitch_facts)`.  The tool exits 1 on a record
with no count, a malformed count, or arrays that disagree with it.  It never
infers a missing count.
"""

from __future__ import annotations

import argparse
import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DEFAULT_RECORDS = os.path.join(ROOT, "research", "axis-a", "construction-records")


def short_label(task: str) -> str:
    """`x86.bignum_madd.BIGNUM_MADD_CORRECT` -> `x86 madd`.

    The records are named `<arch>.<operation>.<THEOREM>`.  The display label is
    the architecture plus the operation with the `bignum_` prefix removed, so a
    row reads `x86 madd`, not a 45-character task id.
    """
    parts = [part for part in task.split(".") if part]
    if len(parts) < 2:
        return task
    operation = parts[1]
    if operation.startswith("bignum_"):
        operation = operation[len("bignum_") :]
    return f"{parts[0]} {operation}"


def record_count(path: str) -> tuple[str, int, int, int]:
    """Return `(task, count, premises, terminal_stitch_facts)` for one record."""
    with open(path, "rb") as handle:
        record = json.load(handle)
    task = str(record.get("task") or "").strip()
    if not task:
        raise ValueError("record has no task")
    choices = record.get("hand_choices")
    if not isinstance(choices, dict):
        raise ValueError("record has no hand_choices object")
    premises = choices.get("premises")
    terminal = choices.get("terminal_stitch_facts")
    if not isinstance(premises, list) or not isinstance(terminal, list):
        raise ValueError(
            "hand_choices must carry premises and terminal_stitch_facts arrays"
        )
    if "count" not in choices:
        raise ValueError("hand_choices has no count (the count is never inferred)")
    count = choices["count"]
    if isinstance(count, bool) or not isinstance(count, int) or count < 0:
        raise ValueError(f"hand_choices.count is not a non-negative integer: {count!r}")
    derived = len(premises) + len(terminal)
    if count != derived:
        raise ValueError(
            f"hand_choices.count {count} != premises {len(premises)} "
            f"+ terminal_stitch_facts {len(terminal)} = {derived}"
        )
    return task, count, len(premises), len(terminal)


def total(directory: str) -> int:
    if not os.path.isdir(directory):
        print(f"hand_choices: FAIL: records directory is missing: {directory}", file=sys.stderr)
        return 2
    names = sorted(
        name
        for name in os.listdir(directory)
        if name.endswith(".json") and name != "schema.json"
    )
    if not names:
        print(f"hand_choices: FAIL: no construction records in {directory}", file=sys.stderr)
        return 2

    print(f"hand_choices: {os.path.relpath(directory, ROOT)}")
    rows: list[tuple[str, int, int, int]] = []
    failures = 0
    for name in names:
        path = os.path.join(directory, name)
        try:
            task, count, premises, terminal = record_count(path)
        except (OSError, json.JSONDecodeError, ValueError) as exc:
            print(f"hand_choices: FAIL: {name}: {exc}", file=sys.stderr)
            failures += 1
            continue
        rows.append((task, count, premises, terminal))
        print(
            f"{short_label(task)}: {count}  "
            f"({premises} premises + {terminal} terminal-stitch facts; task {task})"
        )

    if failures:
        print(
            f"hand_choices: FAIL: {failures} record(s) without a usable count",
            file=sys.stderr,
        )
        return 1

    rows.sort(key=lambda row: row[0])
    total_count = sum(row[1] for row in rows)
    total_premises = sum(row[2] for row in rows)
    total_terminal = sum(row[3] for row in rows)
    print(
        f"TOTAL: {total_count} hand choices across {len(rows)} record(s) "
        f"({total_premises} premises + {total_terminal} terminal-stitch facts)"
    )
    print(
        "note: this counts chosen premises and terminal stitch facts, "
        "not proof size; a zero-hand-choice row is the level-3 claim."
    )
    return 0


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--records",
        default=DEFAULT_RECORDS,
        help=f"construction-record directory (default: {DEFAULT_RECORDS})",
    )
    args = parser.parse_args(argv)
    return total(args.records)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
