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
    python3 tools/hand_choices.py --recompute RECORD

The default directory is `research/axis-a/construction-records/`.

Legacy records carry `hand_choices.count == len(premises) +
len(terminal_stitch_facts)`.  A record that has been recomputed (T11.72.7 /
XCII.439) additionally carries `hand_choices.items`, one object per historical
choice with a state of `derived`, `no_longer_needed` or `still_hand_supplied`.
For such a record the count is the number of `still_hand_supplied` items, and
the historical arrays are retained as input.  The tool exits 1 on a record
with no count, a malformed count, a missing state, or arrays that disagree with
it.  It never infers a missing count and never invents a state.
"""

from __future__ import annotations

import argparse
import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DEFAULT_RECORDS = os.path.join(ROOT, "research", "axis-a", "construction-records")
STATES = ("derived", "no_longer_needed", "still_hand_supplied")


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


def record_count(path: str):
    """Return `(task, count, premises, terminal, item_counts, historical)`.

    `item_counts` is `{state: n}` when the record carries `hand_choices.items`,
    else `None`.  `historical` is `len(premises) + len(terminal_stitch_facts)`.
    """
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
    historical = len(premises) + len(terminal)

    items = choices.get("items")
    if items is None:
        if count != historical:
            raise ValueError(
                f"hand_choices.count {count} != premises {len(premises)} "
                f"+ terminal_stitch_facts {len(terminal)} = {historical}"
            )
        return task, count, len(premises), len(terminal), None, historical

    if not isinstance(items, list) or not items:
        raise ValueError("hand_choices.items must be a non-empty array")
    item_counts = {state: 0 for state in STATES}
    for position, item in enumerate(items):
        if not isinstance(item, dict):
            raise ValueError(f"hand_choices.items[{position}] is not an object")
        state = str(item.get("state") or "").strip()
        if state not in item_counts:
            raise ValueError(
                f"hand_choices.items[{position}] has no valid state: {state!r}"
            )
        item_counts[state] += 1
    if count != item_counts["still_hand_supplied"]:
        raise ValueError(
            f"hand_choices.count {count} != still_hand_supplied "
            f"{item_counts['still_hand_supplied']} over {len(items)} items"
        )
    if len(items) != historical:
        raise ValueError(
            f"hand_choices.items {len(items)} != historical premises {len(premises)} "
            f"+ terminal_stitch_facts {len(terminal)} = {historical}"
        )
    return (
        task,
        count,
        len(premises),
        len(terminal),
        item_counts,
        historical,
    )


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
    rows = []
    failures = 0
    for name in names:
        path = os.path.join(directory, name)
        try:
            summary = record_count(path)
        except (OSError, json.JSONDecodeError, ValueError) as exc:
            print(f"hand_choices: FAIL: {name}: {exc}", file=sys.stderr)
            failures += 1
            continue
        rows.append(summary)
        task, count, premises, terminal, item_counts, historical = summary
        if item_counts is None:
            print(
                f"{short_label(task)}: {count}  "
                f"({premises} premises + {terminal} terminal-stitch facts; task {task})"
            )
        else:
            print(
                f"{short_label(task)}: {count}  "
                f"({item_counts['derived']} derived + "
                f"{item_counts['no_longer_needed']} no longer needed + "
                f"{item_counts['still_hand_supplied']} still hand-supplied "
                f"of {historical} historical items; "
                f"historical {premises} premises + {terminal} terminal-stitch facts; "
                f"task {task})"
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
    classified = [row for row in rows if row[4] is not None]
    if classified:
        total_derived = sum(row[4]["derived"] for row in classified)
        total_no_longer = sum(row[4]["no_longer_needed"] for row in classified)
        total_still = sum(row[4]["still_hand_supplied"] for row in classified)
        print(
            f"TOTAL: {total_count} hand choices across {len(rows)} record(s) "
            f"({total_derived} derived, {total_no_longer} no longer needed, "
            f"{total_still} still hand-supplied; historical {total_premises} premises "
            f"+ {total_terminal} terminal-stitch facts)"
        )
    else:
        print(
            f"TOTAL: {total_count} hand choices across {len(rows)} record(s) "
            f"({total_premises} premises + {total_terminal} terminal-stitch facts)"
        )
    print(
        "note: this counts chosen premises and terminal stitch facts, "
        "not proof size; a zero-hand-choice row is the level-3 claim."
    )
    return 0


def recompute(path: str) -> int:
    """Recompute `hand_choices.count` from the per-item states, atomically.

    The states are the authority; this helper only recomputes their sum.  It
    refuses a record without `hand_choices.items` (there is nothing to count)
    and writes the record only when the count changes.
    """
    try:
        with open(path, "rb") as handle:
            data = handle.read()
    except OSError as exc:
        print(f"hand_choices: FAIL: unreadable record: {exc}", file=sys.stderr)
        return 2
    try:
        record = json.loads(data)
    except json.JSONDecodeError as exc:
        print(f"hand_choices: FAIL: invalid json: {exc}", file=sys.stderr)
        return 2
    choices = record.get("hand_choices") if isinstance(record, dict) else None
    items = choices.get("items") if isinstance(choices, dict) else None
    if not isinstance(items, list) or not items:
        print(
            "hand_choices: FAIL: record has no hand_choices.items; "
            "use tools/evidence_dimensions.py --recompute-construction-record",
            file=sys.stderr,
        )
        return 1
    still = 0
    for position, item in enumerate(items):
        state = str(item.get("state") or "").strip() if isinstance(item, dict) else ""
        if state not in STATES:
            print(
                f"hand_choices: FAIL: item[{position}] has no valid state: {state!r}",
                file=sys.stderr,
            )
            return 1
        if state == "still_hand_supplied":
            still += 1
    old = choices.get("count")
    if old == still:
        print(f"hand_choices: {os.path.relpath(path, ROOT)}: count {still} (unchanged)")
        return 0
    choices["count"] = still
    temporary = path + ".tmp"
    try:
        with open(temporary, "w", encoding="utf-8") as handle:
            json.dump(record, handle, indent=2, ensure_ascii=False)
            handle.write("\n")
        os.replace(temporary, path)
    except OSError as exc:
        try:
            os.unlink(temporary)
        except OSError:
            pass
        print(f"hand_choices: FAIL: cannot write record: {exc}", file=sys.stderr)
        return 2
    print(
        f"hand_choices: {os.path.relpath(path, ROOT)}: "
        f"count {old} -> {still} (still_hand_supplied)"
    )
    return 0


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--records",
        default=DEFAULT_RECORDS,
        help=f"construction-record directory (default: {DEFAULT_RECORDS})",
    )
    parser.add_argument(
        "--recompute",
        metavar="RECORD",
        help="recompute hand_choices.count from hand_choices.items",
    )
    args = parser.parse_args(argv)
    if args.recompute:
        return recompute(args.recompute)
    return total(args.records)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
