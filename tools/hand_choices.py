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

T11.77.1 / XCII.442: a record may also carry
`hand_choices.hand_authored_texts`, the inventory of hand-authored source texts
the emitter applies.  The reported count is

    (routine-specific kind=text entries that are used by the emitter and not
     independently derived) + (still_hand_supplied historical items)

so a routine-specific closing template is never hidden behind a zero item
count. The same rule applies to a `templated` construction record: a
routine-specific route template is a hand-authored text and is counted.  A `kind=decision` entry documents a choice inside a text and carries
`part_of`; it is never counted as a second text.  A record that claims zero
while a routine-specific text is present is refused by name
(`hand-authored-text-uncounted:<name>`), and an inventory entry with no
`source` or `evidence` pointer is refused.  The historical arrays and `items`
are retained unchanged as input.

The tool exits 1 on a record with no count, a malformed count, a missing state,
arrays that disagree with it, or a malformed inventory.  It never infers a
missing count and never invents a state.
"""

from __future__ import annotations

import argparse
import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DEFAULT_RECORDS = os.path.join(ROOT, "research", "axis-a", "construction-records")
STATES = ("derived", "no_longer_needed", "still_hand_supplied")
TEXT_KINDS = ("text", "decision")
AUTHORED_TEXT_FLAGS = (
    "routine_specific",
    "independently_derived",
    "used_by_emitter",
)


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


def authored_text_counts(choices: dict):
    """Validate `hand_choices.hand_authored_texts` and return the counted texts.

    Returns `(entries, counted)`.  Every entry must name a `source` and at
    least one `evidence` pointer; an entry without either is refused by name.
    Only a top-level `kind=text` entry that is `routine_specific`, used by the
    emitter and not independently derived contributes to the count.  A
    `kind=decision` entry documents a choice inside a text and is never counted
    twice.
    """
    entries = choices.get("hand_authored_texts")
    if entries is None:
        return [], []
    if not isinstance(entries, list):
        raise ValueError("hand_choices.hand_authored_texts must be an array")

    counted = []
    names = set()
    for position, entry in enumerate(entries):
        if not isinstance(entry, dict):
            raise ValueError(
                f"hand_choices.hand_authored_texts[{position}] is not an object"
            )
        name = str(entry.get("name") or "").strip()
        if not name:
            raise ValueError(
                f"hand-authored-text-name-missing:{position}"
            )
        if name in names:
            raise ValueError(f"hand-authored-text-duplicate:{name}")
        names.add(name)

        if not str(entry.get("source") or "").strip():
            raise ValueError(f"hand-authored-text-missing-source:{name}")
        evidence = entry.get("evidence")
        if isinstance(evidence, str):
            evidence_values = [evidence.strip()] if evidence.strip() else []
        elif isinstance(evidence, list):
            evidence_values = [str(value).strip() for value in evidence if str(value).strip()]
        else:
            evidence_values = []
        if not evidence_values:
            raise ValueError(f"hand-authored-text-missing-evidence:{name}")

        kind = str(entry.get("kind") or "text").strip()
        if kind not in TEXT_KINDS:
            raise ValueError(f"hand-authored-text-bad-kind:{name}:{kind!r}")
        for flag in AUTHORED_TEXT_FLAGS:
            if not isinstance(entry.get(flag), bool):
                raise ValueError(
                    f"hand-authored-text-{flag.replace('_', '-')}-not-a-boolean:{name}"
                )
        if (
            kind == "text"
            and entry["routine_specific"] is True
            and entry["independently_derived"] is False
            and entry["used_by_emitter"] is True
        ):
            counted.append(entry)
    return entries, counted


def manual_switch_count(choices: dict) -> int:
    """Validate and return `hand_choices.manual_switch_hand_choices`.

    A manual execution-constructor switch is a hand choice (T11.118.7).  The
    field is optional for records that did not use one and must be a
    non-negative integer when present.
    """
    value = choices.get("manual_switch_hand_choices", 0)
    if isinstance(value, bool) or not isinstance(value, int) or value < 0:
        raise ValueError(
            f"manual_switch_hand_choices is not a non-negative integer: {value!r}"
        )
    return value


def record_count(path: str):
    """Return `(task, count, premises, terminal, item_counts, historical,
    text_count, counted_texts, still, manual_switch)`.

    `item_counts` is `{state: n}` when the record carries `hand_choices.items`,
    else `None`.  `historical` is `len(premises) + len(terminal_stitch_facts)`.
    `count` is the reported count: `text_count` routine-specific hand-authored
    texts plus `still` still-hand-supplied historical items plus
    `manual_switch` manual execution-constructor switches.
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

    entries, counted_texts = authored_text_counts(choices)
    text_count = len(counted_texts)
    if text_count > 0 and count == 0:
        # The defect this tool exists to catch: a routine-specific hand-authored
        # text is present but the record reports zero.  Name the text.
        raise ValueError(f"hand-authored-text-uncounted:{counted_texts[0]['name']}")

    manual_count = manual_switch_count(choices)
    items = choices.get("items")
    if items is None:
        expected = historical + text_count + manual_count
        if count != expected:
            raise ValueError(
                f"hand_choices.count {count} != premises {len(premises)} "
                f"+ terminal_stitch_facts {len(terminal)} = {historical} "
                f"+ routine-specific hand-authored texts {text_count} "
                f"+ manual-switch hand choices {manual_count} = {expected}"
            )
        return (
            task,
            count,
            len(premises),
            len(terminal),
            None,
            historical,
            text_count,
            counted_texts,
            historical,
            manual_count,
        )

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
    still = item_counts["still_hand_supplied"]
    expected = still + text_count + manual_count
    if count != expected:
        raise ValueError(
            f"hand_choices.count {count} != still_hand_supplied {still} "
            f"+ routine-specific hand-authored texts {text_count} "
            f"+ manual-switch hand choices {manual_count} = {expected} "
            f"over {len(items)} items"
        )
    if len(items) != historical:
        raise ValueError(
            f"hand_choices.items {len(items)} != historical premises {len(premises)} "
            f"+ terminal_stitch_facts {len(terminal)} = {historical}"
        )
    if "still_hand_supplied" in choices and choices["still_hand_supplied"] != still:
        raise ValueError(
            f"hand_choices.still_hand_supplied {choices['still_hand_supplied']!r} "
            f"!= {still}"
        )
    if (
        "routine_specific_hand_authored_texts" in choices
        and choices["routine_specific_hand_authored_texts"] != text_count
    ):
        raise ValueError(
            "hand_choices.routine_specific_hand_authored_texts "
            f"{choices['routine_specific_hand_authored_texts']!r} != {text_count}"
        )
    return (
        task,
        count,
        len(premises),
        len(terminal),
        item_counts,
        historical,
        text_count,
        counted_texts,
        still,
        manual_count,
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
        (
            task,
            count,
            premises,
            terminal,
            item_counts,
            historical,
            text_count,
            counted_texts,
            still,
            manual_count,
        ) = summary
        manual_phrase = (
            f" + {manual_count} manual-switch hand choice"
            f"{'s' if manual_count != 1 else ''}"
            if manual_count
            else ""
        )
        if item_counts is None:
            print(
                f"{short_label(task)}: {count}  "
                f"({text_count} routine-specific hand-authored text"
                f"{'s' if text_count != 1 else ''} + {still} still-hand-supplied "
                f"historical items{manual_phrase}; historical {premises} premises + {terminal} "
                f"terminal-stitch facts; task {task})"
            )
        else:
            print(
                f"{short_label(task)}: "
                f"{text_count} routine-specific hand-authored text"
                f"{'s' if text_count != 1 else ''} + "
                f"{still} still-hand-supplied historical items{manual_phrase} "
                f"({item_counts['derived']} derived, "
                f"{item_counts['no_longer_needed']} no longer needed of "
                f"{historical})"
            )
            for entry in counted_texts:
                source = str(entry.get("source") or "")
                lines = entry.get("lines")
                keyed = str(entry.get("keyed_on") or "")
                evidence = ", ".join(
                    str(value) for value in (entry.get("evidence") or [])
                )
                detail = f"{entry['name']} ({source}"
                if lines is not None:
                    detail += f", {lines} lines"
                if keyed:
                    detail += f", keyed on {keyed}"
                detail += ", routine-specific"
                if evidence:
                    detail += f"; evidence {evidence}"
                detail += ")"
                print(f"  hand-authored: {detail}")
            print(
                f"  historical: {premises} premises + {terminal} terminal-stitch "
                f"facts retained as input ({historical} items; "
                f"{item_counts['derived']} derived + "
                f"{item_counts['no_longer_needed']} no longer needed + "
                f"{item_counts['still_hand_supplied']} still hand-supplied)"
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
    total_texts = sum(row[6] for row in rows)
    total_still = sum(row[8] for row in rows)
    total_manual = sum(row[9] for row in rows)
    classified = [row for row in rows if row[4] is not None]
    if classified:
        total_derived = sum(row[4]["derived"] for row in classified)
        total_no_longer = sum(row[4]["no_longer_needed"] for row in classified)
        manual_total = (
            f" + {total_manual} manual-switch hand choice"
            f"{'s' if total_manual != 1 else ''}"
            if total_manual
            else ""
        )
        print(
            f"TOTAL: {total_count} hand choice(s) across {len(rows)} record(s) "
            f"({total_texts} routine-specific hand-authored text"
            f"{'s' if total_texts != 1 else ''} + {total_still} still hand-supplied "
            f"historical items{manual_total}; {total_derived} derived, {total_no_longer} no longer "
            f"needed; historical {total_premises} premises + {total_terminal} "
            f"terminal-stitch facts)"
        )
    else:
        manual_total = (
            f" + {total_manual} manual-switch hand choice"
            f"{'s' if total_manual != 1 else ''}"
            if total_manual
            else ""
        )
        print(
            f"TOTAL: {total_count} hand choice(s) across {len(rows)} record(s) "
            f"({total_texts} routine-specific hand-authored text"
            f"{'s' if total_texts != 1 else ''} + {total_still} still hand-supplied "
            f"historical items{manual_total}; historical {total_premises} premises + "
            f"{total_terminal} terminal-stitch facts)"
        )
    print(
        "note: the count is routine-specific hand-authored emitter texts plus "
        "still-hand-supplied historical items, not proof size; a zero row is the "
        "level-3 claim only when no routine-specific hand-authored text is present."
    )
    return 0


def recompute(path: str) -> int:
    """Recompute `hand_choices.count` from the item states and inventory.

    The reported count is the number of `still_hand_supplied` items plus the
    number of routine-specific hand-authored texts.  The inventory and the item
    states are the authority; this helper only recomputes their sum.  It refuses
    a record without `hand_choices.items` (there is nothing to count) and writes
    the record only when the count changes.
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
    try:
        _entries, counted_texts = authored_text_counts(choices)
    except ValueError as exc:
        print(f"hand_choices: FAIL: {exc}", file=sys.stderr)
        return 1
    text_count = len(counted_texts)
    try:
        manual_count = manual_switch_count(choices)
    except ValueError as exc:
        print(f"hand_choices: FAIL: {exc}", file=sys.stderr)
        return 1
    reported = still + text_count + manual_count
    old = choices.get("count")
    if (
        old == reported
        and choices.get("still_hand_supplied") == still
        and choices.get("routine_specific_hand_authored_texts") == text_count
    ):
        print(
            f"hand_choices: {os.path.relpath(path, ROOT)}: "
            f"count {reported} (unchanged)"
        )
        return 0
    choices["count"] = reported
    choices["still_hand_supplied"] = still
    choices["routine_specific_hand_authored_texts"] = text_count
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
        f"count {old} -> {reported} "
        f"({text_count} routine-specific hand-authored text(s) + "
        f"{still} still_hand_supplied)"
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
        help="recompute hand_choices.count from items and hand_authored_texts",
    )
    args = parser.parse_args(argv)
    if args.recompute:
        return recompute(args.recompute)
    return total(args.records)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
