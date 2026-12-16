#!/usr/bin/env python3
"""Measure marginal engineering cost per accepted theorem (T11.111.3 / XCII.688).

The metric is derived **only from committed repository bytes** (blobs read with
`git show <ref>:<path>` and trees read with `git ls-tree`).  No value is read
from the working tree, the network, or a hand-edited table.  The output has no
timestamps and is byte-deterministic for a fixed repository state.

Inputs
------
* `research/axis-a/coverage.csv` at every release tag `vX.Y.Z` whose tree
  contains it, plus `HEAD`.  These are the release snapshots and window
  boundaries; a window is `(from_tag, to_tag]` (the last window is
  `v0.5.6..HEAD`).
* `research/axis-a/current-emission.csv` (current accepted emission identity /
  match reconciliation).
* `research/axis-a/construction-records/*.construction.json` and the generated
  `research/axis-a/construction-records/hand-choices.csv` (at every snapshot
  for deltas; strict digest/count reconciliation at `HEAD`).
* `research/receipts/**/*.md` marker blocks
  `<!-- TEKMERION_HARNESS_SESSIONS --> ... <!-- END ... -->` carrying
  `kernel_sessions=<n> elapsed_s=<x> max_session_s=<x> nonzero_rc=<n>` (one or
  more optional-prefixed lines).  A committed erratum that explicitly
  supersedes a hand-computed footer is applied from the erratum's own verbatim
  correction line, and both values are reported.
* Three committed structured primitive inventories for the narrow
  "new mathematical primitives" definition:
  - `src/tools/arith_derive/pass_close_primitives.rs` (`pub const NAME: &str`
    declarations),
  - `research/axis-a/kernel-lemmas.json` (`lemmas[].id`),
  - `research/axis-a/conservation-lemmas.json` (`lemmas[].name`).
* Committed `research/dev-corpus/shared/**` files (reported separately as
  shared-library file count/delta, not folded into primitive counts).

Explicit missing-data rule
--------------------------
Nothing is imputed.  A quantity that is not recorded in committed files is
emitted as `null` with an explicit `status` / `reason`, and the denominator /
sample counts are recorded next to every derived ratio.

Usage
-----
    python3 tools/marginal_cost.py
    python3 tools/marginal_cost.py --check
    python3 tools/marginal_cost.py --root DIR --out-json PATH --out-md PATH
"""

from __future__ import annotations

import argparse
import collections
import csv
import hashlib
import io
import json
import os
import re
import subprocess
import sys
import tempfile
from decimal import Decimal, InvalidOperation, ROUND_HALF_UP
from pathlib import Path

ROOT_DEFAULT = Path(__file__).resolve().parent.parent

SCHEMA = "tekmerion.marginal-cost/1"
TICKET = "T11.111.3"
RECEIPT = "XCII.688"

COVERAGE_REL = "research/axis-a/coverage.csv"
CURRENT_EMISSION_REL = "research/axis-a/current-emission.csv"
CONSTRUCTION_RECORDS_REL = "research/axis-a/construction-records"
HAND_CHOICES_REL = "research/axis-a/construction-records/hand-choices.csv"
RECEIPTS_REL = "research/receipts"
SHARED_LIBRARY_REL = "research/dev-corpus/shared"

DEFAULT_JSON_REL = "research/axis-a/marginal-cost.json"
DEFAULT_MD_REL = "research/axis-a/marginal-cost.md"

START_MARKER = "<!-- TEKMERION_HARNESS_SESSIONS -->"
END_MARKER = "<!-- END TEKMERION_HARNESS_SESSIONS -->"
BLOCK_RE = re.compile(
    re.escape(START_MARKER) + r"\n(.*?)\n" + re.escape(END_MARKER), re.S
)
SUMMARY_LINE_RE = re.compile(
    r"^(?:(?P<label>\S+)\s+)?"
    r"kernel_sessions=(?P<sessions>\d+)\s+"
    r"elapsed_s=(?P<elapsed>[0-9]+(?:\.[0-9]+)?)\s+"
    r"max_session_s=(?P<maximum>[0-9]+(?:\.[0-9]+)?)\s+"
    r"nonzero_rc=(?P<nonzero>\d+)$"
)
VERSION_TAG_RE = re.compile(r"^v(\d+)\.(\d+)\.(\d+)$")
PUB_CONST_RE = re.compile(r"^pub const ([A-Z0-9_]+):\s*&str\s*=", re.M)

QUANTUM_S = Decimal("0.001")
QUANTUM_RATIO = Decimal("0.000001")

PRIMITIVE_INVENTORIES = {
    "pass_close_primitives": {
        "path": "src/tools/arith_derive/pass_close_primitives.rs",
        "kind": "rust_pub_const_str",
    },
    "kernel_lemmas": {
        "path": "research/axis-a/kernel-lemmas.json",
        "kind": "json_lemmas_id",
    },
    "conservation_lemmas": {
        "path": "research/axis-a/conservation-lemmas.json",
        "kind": "json_lemmas_name",
    },
}

PRIMITIVE_DEFINITION = (
    "Count of named reusable mathematical primitives in three committed "
    "structured inventories: pub const NAME: &str declarations in "
    "src/tools/arith_derive/pass_close_primitives.rs; lemmas[].id in "
    "research/axis-a/kernel-lemmas.json; lemmas[].name in "
    "research/axis-a/conservation-lemmas.json. It is not a count of every "
    "lemma proved, and a lemma added without a new named declaration in these "
    "inventories is not counted."
)

SESSION_DEFINITION = (
    "A measured kernel session is one command recorded by tools/cap.sh and "
    "summarised in a committed receipt marker block by tools/session_budget.py "
    "as kernel_sessions=<n> elapsed_s=<x>; it counts capped harness sessions "
    "(compile, link, kernel run and retry), not only kernel verdict attempts. "
    "Block lines may carry an optional ledger label prefix."
)

MISSING_SESSION_REASON = (
    "not-recorded: no receipt introduced in this window carries a parseable "
    "TEKMERION_HARNESS_SESSIONS footer (footer instrumentation starts at "
    "XCII.654; earlier sessions and elapsed time are not recorded)"
)


class MetricError(Exception):
    """The committed evidence cannot be parsed or reconciled unambiguously."""


# ---------------------------------------------------------------------------
# git access and hashing
# ---------------------------------------------------------------------------


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def git_bytes(root: Path, *args: str, check: bool = True) -> bytes:
    completed = subprocess.run(
        ["git", "-C", str(root), *args],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        check=False,
    )
    if check and completed.returncode != 0:
        message = completed.stderr.decode("utf-8", errors="replace").strip()
        raise MetricError(f"git {' '.join(args)} failed: {message}")
    return completed.stdout


def read_blob(root: Path, ref: str, path: str) -> bytes | None:
    completed = subprocess.run(
        ["git", "-C", str(root), "show", f"{ref}:{path}"],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        check=False,
    )
    if completed.returncode != 0:
        return None
    return completed.stdout


def list_tree(root: Path, ref: str, path: str) -> list[str]:
    raw = git_bytes(root, "ls-tree", "-r", "--name-only", ref, "--", path)
    return sorted(line for line in raw.decode("utf-8").splitlines() if line.strip())


def commit_of(root: Path, ref: str) -> str:
    return git_bytes(root, "rev-list", "-n1", ref).decode("utf-8").strip()


def is_ancestor(root: Path, older: str, newer: str) -> bool:
    completed = subprocess.run(
        ["git", "-C", str(root), "merge-base", "--is-ancestor", older, newer],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        check=False,
    )
    if completed.returncode in (0, 1):
        return completed.returncode == 0
    raise MetricError(
        f"git merge-base --is-ancestor {older} {newer} failed: "
        + completed.stderr.decode("utf-8", errors="replace").strip()
    )


def first_add_commit(root: Path, path: str) -> str | None:
    raw = git_bytes(
        root,
        "log",
        "--reverse",
        "--diff-filter=A",
        "--format=%H",
        "HEAD",
        "--",
        path,
        check=True,
    )
    lines = [line.strip() for line in raw.decode("utf-8").splitlines() if line.strip()]
    return lines[0] if lines else None


# ---------------------------------------------------------------------------
# formatting helpers
# ---------------------------------------------------------------------------


def parse_decimal(value: str, label: str) -> Decimal:
    try:
        number = Decimal(value)
    except (InvalidOperation, ValueError):
        raise MetricError(f"{label} is not a decimal: {value!r}")
    if not number.is_finite() or number < 0:
        raise MetricError(f"{label} is not a finite non-negative decimal: {value!r}")
    return number


def fmt_seconds(value: Decimal) -> str:
    return f"{value.quantize(QUANTUM_S, rounding=ROUND_HALF_UP):.3f}"


def fmt_ratio(numerator: Decimal, denominator: Decimal) -> str:
    return f"{(numerator / denominator).quantize(QUANTUM_RATIO, rounding=ROUND_HALF_UP):.6f}"


def ratio_block(
    numerator: int | Decimal | None,
    denominator: int,
    numerator_key: str,
    status_if_missing: str,
    missing_reason: str,
) -> dict:
    if numerator is None:
        return {
            "value": None,
            "numerator": None,
            "numerator_field": numerator_key,
            "denominator": denominator,
            "denominator_field": "accepted_delta",
            "status": status_if_missing,
            "reason": missing_reason,
        }
    if denominator <= 0:
        return {
            "value": None,
            "numerator": numerator if isinstance(numerator, int) else str(numerator),
            "numerator_field": numerator_key,
            "denominator": denominator,
            "denominator_field": "accepted_delta",
            "status": "no-positive-denominator",
            "reason": "window accepted_delta <= 0; a per-additional-theorem ratio is not defined",
        }
    return {
        "value": fmt_ratio(Decimal(numerator), Decimal(denominator)),
        "numerator": numerator if isinstance(numerator, int) else str(numerator),
        "numerator_field": numerator_key,
        "denominator": denominator,
        "denominator_field": "accepted_delta",
        "status": "derived",
        "reason": None,
    }


def sorted_counts(counter: collections.Counter) -> dict:
    return dict(sorted(counter.items(), key=lambda item: item[0]))


def display_path(path: Path, root: Path) -> str:
    try:
        return path.resolve().relative_to(root.resolve()).as_posix()
    except ValueError:
        return path.as_posix()


class InputRecorder:
    def __init__(self) -> None:
        self._entries: dict[tuple[str, str, str], dict] = {}

    def add(self, ref: str, commit: str | None, path: str, data: bytes, role: str) -> str:
        digest = sha256_bytes(data)
        key = (ref, commit or "", path)
        entry = self._entries.get(key)
        if entry is None:
            entry = {
                "path": path,
                "ref": ref,
                "commit": commit,
                "sha256": digest,
                "roles": [],
            }
            self._entries[key] = entry
        if role not in entry["roles"]:
            entry["roles"].append(role)
            entry["roles"].sort()
        return digest

    def entries(self) -> list[dict]:
        return [
            self._entries[key]
            for key in sorted(self._entries.keys(), key=lambda k: (k[0], k[2], k[1]))
        ]


# ---------------------------------------------------------------------------
# coverage snapshots
# ---------------------------------------------------------------------------


def parse_construction(value: str) -> tuple[str, str]:
    if ":" in value:
        kind, path = value.split(":", 1)
        return kind.strip(), path.strip()
    return "", value.strip()


def parse_coverage(raw: bytes, label: str) -> dict:
    text = raw.decode("utf-8")
    reader = csv.DictReader(io.StringIO(text))
    required = {
        "task",
        "arch",
        "op",
        "family",
        "status",
        "solver",
        "provenance",
        "construction",
    }
    if reader.fieldnames is None or not required.issubset(set(reader.fieldnames)):
        raise MetricError(f"{label}: coverage CSV columns are incomplete")
    rows = list(reader)
    tasks = [row["task"] for row in rows]
    if len(tasks) != len(set(tasks)):
        raise MetricError(f"{label}: duplicate task ids in coverage CSV")
    accepted = {row["task"]: row for row in rows if row["status"] == "official_accepted"}
    by_status = collections.Counter(row["status"] for row in rows)
    return {
        "rows": rows,
        "row_count": len(rows),
        "statuses": sorted_counts(by_status),
        "accepted": accepted,
        "accepted_count": len(accepted),
        "accepted_by_arch": sorted_counts(
            collections.Counter(row["arch"] for row in accepted.values())
        ),
        "accepted_by_op": sorted_counts(
            collections.Counter(row["op"] for row in accepted.values())
        ),
        "accepted_by_family": sorted_counts(
            collections.Counter(row["family"] for row in accepted.values())
        ),
        "accepted_by_provenance": sorted_counts(
            collections.Counter(row["provenance"] for row in accepted.values())
        ),
        "accepted_by_solver": sorted_counts(
            collections.Counter(row["solver"] for row in accepted.values())
        ),
        "accepted_by_construction_kind": sorted_counts(
            collections.Counter(
                parse_construction(row["construction"])[0]
                for row in accepted.values()
            )
        ),
    }


# ---------------------------------------------------------------------------
# construction records and hand-choices ledger
# ---------------------------------------------------------------------------


def record_hand_summary(doc: dict, label: str) -> dict:
    if not isinstance(doc, dict):
        raise MetricError(f"{label}: construction record is not an object")
    task = str(doc.get("task") or "").strip()
    if not task:
        raise MetricError(f"{label}: construction record has no task")
    choices = doc.get("hand_choices")
    if not isinstance(choices, dict):
        raise MetricError(f"{label}: record has no hand_choices object")
    inventory = choices.get("hand_authored_texts", [])
    if not isinstance(inventory, list):
        raise MetricError(f"{label}: hand_authored_texts is not an array")
    texts_total = 0
    text_entries = 0
    routine_texts = 0
    decisions_total = 0
    decisions_routine = 0
    lines_total = 0
    for position, entry in enumerate(inventory):
        if not isinstance(entry, dict):
            raise MetricError(f"{label}: hand_authored_texts[{position}] is not an object")
        kind = str(entry.get("kind") or "text")
        routine = entry.get("routine_specific") is True
        used = entry.get("used_by_emitter") is True
        independent = entry.get("independently_derived") is True
        if kind == "text":
            text_entries += 1
            if routine and used and not independent:
                routine_texts += 1
                lines = entry.get("lines", 0)
                if isinstance(lines, int) and lines > 0:
                    lines_total += lines
        elif kind == "decision":
            decisions_total += 1
            if routine and used and not independent:
                decisions_routine += 1
        else:
            raise MetricError(f"{label}: unknown hand_authored_texts kind {kind!r}")
    still = choices.get("still_hand_supplied")
    if not isinstance(still, int) or isinstance(still, bool):
        items = choices.get("items")
        if isinstance(items, list):
            still = sum(
                1
                for item in items
                if isinstance(item, dict) and item.get("state") == "still_hand_supplied"
            )
        else:
            still = 0
    count = choices.get("count")
    if not isinstance(count, int) or isinstance(count, bool) or count < 0:
        raise MetricError(f"{label}: hand_choices.count is not a non-negative integer")
    exposure = doc.get("exposure")
    if isinstance(exposure, dict):
        exposure_class = exposure.get("exposure_class")
        human_proof_consulted = exposure.get("human_proof_consulted")
    else:
        exposure_class = None
        human_proof_consulted = None
    return {
        "task": task,
        "record_path": label,
        "method": doc.get("method"),
        "independently_constructed": doc.get("independently_constructed"),
        "emitter_reproduces": doc.get("emitter_reproduces"),
        "hand_choice_count": count,
        "still_hand_supplied": still,
        "routine_specific_hand_authored_texts": routine_texts,
        "hand_authored_decisions": decisions_total,
        "routine_specific_hand_authored_decisions": decisions_routine,
        "hand_authored_text_entries_total": text_entries,
        "hand_authored_texts_total": texts_total,
        "routine_specific_hand_authored_text_source_lines": lines_total,
        "exposure_class": exposure_class if exposure_class is not None else "not-recorded",
        "human_proof_consulted": (
            human_proof_consulted
            if human_proof_consulted is not None
            else "not-recorded"
        ),
    }


def summarize_record_docs(record_docs: list[tuple[str, bytes, dict]]) -> dict:
    summaries = [record_hand_summary(doc, path) for path, _raw, doc in record_docs]
    tasks = sorted(item["task"] for item in summaries)
    methods = collections.Counter(str(item["method"]) for item in summaries)
    exposure = collections.Counter(item["exposure_class"] for item in summaries)
    independent = collections.Counter(
        "true"
        if item["independently_constructed"] is True
        else ("false" if item["independently_constructed"] is False else "not-recorded")
        for item in summaries
    )
    emitter = collections.Counter(
        "true"
        if item["emitter_reproduces"] is True
        else ("false" if item["emitter_reproduces"] is False else "not-recorded")
        for item in summaries
    )
    return {
        "record_count": len(summaries),
        "tasks": tasks,
        "methods": sorted_counts(methods),
        "exposure_classes": sorted_counts(exposure),
        "independently_constructed": sorted_counts(independent),
        "emitter_reproduces": sorted_counts(emitter),
        "hand_choice_count": sum(item["hand_choice_count"] for item in summaries),
        "still_hand_supplied": sum(item["still_hand_supplied"] for item in summaries),
        "routine_specific_hand_authored_texts": sum(
            item["routine_specific_hand_authored_texts"] for item in summaries
        ),
        "routine_specific_hand_authored_decisions": sum(
            item["routine_specific_hand_authored_decisions"] for item in summaries
        ),
        "hand_authored_decisions": sum(
            item["hand_authored_decisions"] for item in summaries
        ),
        "hand_authored_text_entries_total": sum(
            item["hand_authored_text_entries_total"] for item in summaries
        ),
        "routine_specific_hand_authored_text_source_lines": sum(
            item["routine_specific_hand_authored_text_source_lines"]
            for item in summaries
        ),
    }


def parse_hand_choices_csv(raw: bytes, label: str) -> list[dict]:
    reader = csv.DictReader(io.StringIO(raw.decode("utf-8")))
    if reader.fieldnames is None:
        raise MetricError(f"{label}: hand-choices CSV has no header")
    required = {
        "task",
        "count",
        "still_hand_supplied",
        "routine_specific_hand_authored_texts",
        "record_sha256",
    }
    if not required.issubset(set(reader.fieldnames)):
        raise MetricError(f"{label}: hand-choices CSV columns are incomplete")
    rows = list(reader)
    tasks = [row["task"] for row in rows]
    if len(tasks) != len(set(tasks)):
        raise MetricError(f"{label}: duplicate task rows in hand-choices CSV")
    return rows


def summarize_hand_choices_csv(rows: list[dict], path: str, present: bool) -> dict:
    if not present:
        return {
            "path": path,
            "present": False,
            "rows": None,
            "sum_count": None,
            "sum_routine_specific_hand_authored_texts": None,
            "sum_still_hand_supplied": None,
        }
    return {
        "path": path,
        "present": True,
        "rows": len(rows),
        "sum_count": sum(int(row["count"]) for row in rows),
        "sum_routine_specific_hand_authored_texts": sum(
            int(row["routine_specific_hand_authored_texts"]) for row in rows
        ),
        "sum_still_hand_supplied": sum(
            int(row["still_hand_supplied"]) for row in rows
        ),
    }


def crosscheck_hand_choices(
    record_docs: list[tuple[str, bytes, dict]], ledger_rows: list[dict]
) -> list[str]:
    problems: list[str] = []
    by_task = {row["task"]: row for row in ledger_rows}
    record_tasks = set()
    for path, raw, doc in record_docs:
        summary = record_hand_summary(doc, path)
        task = summary["task"]
        record_tasks.add(task)
        row = by_task.get(task)
        if row is None:
            problems.append(f"missing-hand-choices-row:{task}")
            continue
        digest = sha256_bytes(raw)
        if row.get("record_sha256") != digest:
            problems.append(
                f"record-sha-mismatch:{task}:{row.get('record_sha256')}!={digest}"
            )
        expected = {
            "count": summary["hand_choice_count"],
            "still_hand_supplied": summary["still_hand_supplied"],
            "routine_specific_hand_authored_texts": summary[
                "routine_specific_hand_authored_texts"
            ],
        }
        for column, value in expected.items():
            try:
                actual = int(row.get(column, ""))
            except (TypeError, ValueError):
                problems.append(f"hand-choices-non-integer:{task}:{column}")
                continue
            if actual != value:
                problems.append(
                    f"hand-choices-count-mismatch:{task}:{column}:{actual}!={value}"
                )
    for task in sorted(set(by_task) - record_tasks):
        problems.append(f"extra-hand-choices-row:{task}")
    return problems


# ---------------------------------------------------------------------------
# primitive inventories and shared library files
# ---------------------------------------------------------------------------


def parse_primitive_inventory(kind: str, raw: bytes, label: str) -> list[str]:
    text = raw.decode("utf-8")
    if kind == "rust_pub_const_str":
        names = PUB_CONST_RE.findall(text)
    elif kind in ("json_lemmas_id", "json_lemmas_name"):
        try:
            document = json.loads(text)
        except json.JSONDecodeError as error:
            raise MetricError(f"{label}: invalid JSON: {error}")
        lemmas = document.get("lemmas")
        if not isinstance(lemmas, list):
            raise MetricError(f"{label}: lemmas is not an array")
        field = "id" if kind == "json_lemmas_id" else "name"
        names = []
        for position, lemma in enumerate(lemmas):
            if not isinstance(lemma, dict) or not str(lemma.get(field) or "").strip():
                raise MetricError(f"{label}: lemmas[{position}].{field} is missing")
            names.append(str(lemma[field]).strip())
    else:
        raise MetricError(f"unknown primitive inventory kind {kind!r}")
    if len(names) != len(set(names)):
        raise MetricError(f"{label}: duplicate primitive names")
    return sorted(names)


def load_snapshot(
    root: Path,
    label: str,
    ref: str,
    commit: str | None,
    raw_coverage: bytes,
    recorder: InputRecorder,
    coverage_role: str,
) -> dict:
    coverage = parse_coverage(raw_coverage, f"coverage@{label}")
    recorder.add(ref, commit, COVERAGE_REL, raw_coverage, coverage_role)
    snapshot = {
        "label": label,
        "ref": ref,
        "commit": commit,
        "coverage_sha256": sha256_bytes(raw_coverage),
        "coverage_rows": coverage["row_count"],
        "statuses": coverage["statuses"],
        "accepted": coverage["accepted_count"],
        "accepted_by_arch": coverage["accepted_by_arch"],
        "accepted_by_op": coverage["accepted_by_op"],
        "accepted_by_family": coverage["accepted_by_family"],
        "accepted_by_provenance": coverage["accepted_by_provenance"],
        "accepted_by_solver": coverage["accepted_by_solver"],
        "accepted_by_construction_kind": coverage["accepted_by_construction_kind"],
    }

    # Primitive inventories at this tree.
    categories = {}
    total_primitives = 0
    for name, spec in sorted(PRIMITIVE_INVENTORIES.items()):
        blob = read_blob(root, ref if commit is None else commit, spec["path"])
        if blob is None:
            categories[name] = {
                "path": spec["path"],
                "present": False,
                "count": None,
                "sha256": None,
                "names": None,
            }
            continue
        recorder.add(ref, commit, spec["path"], blob, "mathematical-primitive-inventory")
        names = parse_primitive_inventory(spec["kind"], blob, f"{spec['path']}@{label}")
        categories[name] = {
            "path": spec["path"],
            "present": True,
            "count": len(names),
            "sha256": sha256_bytes(blob),
            "names": names,
        }
        total_primitives += len(names)
    snapshot["mathematical_primitives"] = {
        "definition": PRIMITIVE_DEFINITION,
        "categories": categories,
        "total_count": total_primitives,
    }

    # Shared library files at this tree.
    shared_paths = list_tree(root, ref if commit is None else commit, SHARED_LIBRARY_REL)
    shared_files = []
    for path in shared_paths:
        blob = read_blob(root, ref if commit is None else commit, path)
        if blob is None:
            raise MetricError(f"{path}@{label}: listed in tree but unreadable")
        recorder.add(ref, commit, path, blob, "shared-library-file")
        shared_files.append({"path": path, "sha256": sha256_bytes(blob)})
    snapshot["shared_library_files"] = {
        "path_prefix": SHARED_LIBRARY_REL,
        "count": len(shared_files),
        "files": shared_files,
    }

    # Construction records and hand-choices ledger at this tree.
    record_paths = [
        path
        for path in list_tree(
            root, ref if commit is None else commit, CONSTRUCTION_RECORDS_REL
        )
        if path.endswith(".construction.json")
    ]
    record_docs = []
    for path in record_paths:
        raw = read_blob(root, ref if commit is None else commit, path)
        if raw is None:
            raise MetricError(f"{path}@{label}: listed in tree but unreadable")
        recorder.add(ref, commit, path, raw, "construction-record-snapshot")
        try:
            doc = json.loads(raw.decode("utf-8"))
        except json.JSONDecodeError as error:
            raise MetricError(f"{path}@{label}: invalid JSON: {error}")
        record_docs.append((path, raw, doc))
    construction_summary = summarize_record_docs(record_docs)
    ledger_path = HAND_CHOICES_REL
    ledger_raw = read_blob(root, ref if commit is None else commit, ledger_path)
    if ledger_raw is None:
        ledger_rows = []
        ledger_summary = summarize_hand_choices_csv([], ledger_path, False)
    else:
        recorder.add(ref, commit, ledger_path, ledger_raw, "hand-choices-ledger-snapshot")
        ledger_rows = parse_hand_choices_csv(ledger_raw, f"{ledger_path}@{label}")
        ledger_summary = summarize_hand_choices_csv(ledger_rows, ledger_path, True)
    construction_summary["hand_choices_ledger"] = ledger_summary
    snapshot["construction_records"] = construction_summary

    # Internal maps used for window deltas (removed before JSON output).
    snapshot["_accepted_map"] = coverage["accepted"]
    return snapshot


# ---------------------------------------------------------------------------
# receipt footer parsing and erratum corrections
# ---------------------------------------------------------------------------


def parse_summary_block(block: str, label: str) -> dict:
    components = []
    total_sessions = 0
    total_elapsed = Decimal("0")
    max_session = Decimal("0")
    total_nonzero = 0
    seen = False
    for raw_line in block.splitlines():
        line = raw_line.strip()
        if not line:
            continue
        match = SUMMARY_LINE_RE.match(line)
        if not match:
            raise MetricError(f"{label}: unparsed footer line: {line!r}")
        sessions = int(match.group("sessions"))
        elapsed = parse_decimal(match.group("elapsed"), f"{label}:elapsed_s")
        maximum = parse_decimal(match.group("maximum"), f"{label}:max_session_s")
        nonzero = int(match.group("nonzero"))
        seen = True
        total_sessions += sessions
        total_elapsed += elapsed
        max_session = max(max_session, maximum)
        total_nonzero += nonzero
        components.append(
            {
                "label": match.group("label"),
                "kernel_sessions": sessions,
                "elapsed_s": fmt_seconds(elapsed),
                "max_session_s": fmt_seconds(maximum),
                "nonzero_rc": nonzero,
            }
        )
    if not seen:
        raise MetricError(f"{label}: empty footer block")
    return {
        "kernel_sessions": total_sessions,
        "elapsed_s": fmt_seconds(total_elapsed),
        "max_session_s": fmt_seconds(max_session),
        "nonzero_rc": total_nonzero,
        "components": components,
    }


def enclosing_fence(lines: list[str], line_index: int) -> tuple[int, int] | None:
    inside = False
    fence_start = None
    for index in range(line_index + 1):
        if lines[index].strip().startswith("```"):
            if not inside:
                inside = True
                fence_start = index
            else:
                inside = False
                fence_start = None
    if not inside or fence_start is None:
        return None
    for index in range(line_index, len(lines)):
        if lines[index].strip().startswith("```"):
            return fence_start, index
    return None


def parse_receipt_markers(
    path: str, raw: bytes
) -> tuple[dict | None, list[dict]]:
    text = raw.decode("utf-8")
    lines = text.splitlines()
    parsed = None
    skipped: list[dict] = []
    digest = sha256_bytes(raw)
    for match in BLOCK_RE.finditer(text):
        start_line = text.count("\n", 0, match.start())
        block = match.group(1)
        line_number = start_line + 1
        if "<" in block or ">" in block:
            skipped.append(
                {
                    "path": path,
                    "sha256": digest,
                    "line": line_number,
                    "reason": "non-numeric-template",
                }
            )
            continue
        fence = enclosing_fence(lines, start_line)
        if fence is not None:
            fence_lines = lines[fence[0] : fence[1] + 1]
            cat_paths = []
            receipt_args = []
            for line in fence_lines:
                cat_match = re.match(r"^\s*\$\s*cat\s+(.+?)\s*$", line)
                if cat_match:
                    cat_paths.append(cat_match.group(1).strip("'\""))
                if "session_budget.py" in line:
                    receipt_match = re.search(r"--receipt\s+(\S+)", line)
                    if receipt_match:
                        receipt_args.append(receipt_match.group(1).strip("'\""))
            if any(candidate != path for candidate in cat_paths):
                skipped.append(
                    {
                        "path": path,
                        "sha256": digest,
                        "line": line_number,
                        "reason": "demo-or-quoted-other-receipt",
                    }
                )
                continue
            if any(candidate != path for candidate in receipt_args):
                skipped.append(
                    {
                        "path": path,
                        "sha256": digest,
                        "line": line_number,
                        "reason": "footer-for-other-receipt",
                    }
                )
                continue
        try:
            stats = parse_summary_block(block, f"{path}:{line_number}")
        except MetricError:
            skipped.append(
                {
                    "path": path,
                    "sha256": digest,
                    "line": line_number,
                    "reason": "unparsed-footer-block",
                }
            )
            continue
        if parsed is not None:
            raise MetricError(f"{path}: more than one measured footer block")
        parsed = stats
    return parsed, skipped


def parse_erratum_corrections(
    receipt_texts: dict[str, tuple[bytes, str]]
) -> dict[str, dict]:
    corrections: dict[str, dict] = {}
    for path, (raw, text) in sorted(receipt_texts.items()):
        if "supersedes the footer numbers only" not in text:
            continue
        if "hand-computed" not in text:
            continue
        target_match = re.search(
            r"\*\*Historical receipt left untouched:\*\*\s+`([^`]+)`", text
        )
        if not target_match:
            continue
        target = target_match.group(1).strip()
        anchor = text.find("Verbatim output of")
        if anchor < 0:
            continue
        after = text[anchor:]
        block_match = re.search(r"```[^\n]*\n(.*?)\n```", after, re.S)
        if not block_match:
            continue
        try:
            stats = parse_summary_block(
                block_match.group(1), f"{path}:erratum-correction"
            )
        except MetricError:
            continue
        if target in corrections:
            raise MetricError(f"multiple erratum corrections for {target}")
        corrections[target] = {
            "correction_receipt": path,
            "correction_sha256": sha256_bytes(raw),
            "kernel_sessions": stats["kernel_sessions"],
            "elapsed_s": stats["elapsed_s"],
            "max_session_s": stats["max_session_s"],
            "nonzero_rc": stats["nonzero_rc"],
            "components": stats["components"],
        }
    return corrections


# ---------------------------------------------------------------------------
# metric assembly
# ---------------------------------------------------------------------------


def build_metric(root: Path) -> tuple[dict, str]:
    recorder = InputRecorder()

    head_coverage = read_blob(root, "HEAD", COVERAGE_REL)
    if head_coverage is None:
        raise MetricError(f"HEAD:{COVERAGE_REL} is missing")

    # Release tags vX.Y.Z whose tree contains coverage.csv.
    raw_tags = git_bytes(root, "tag", "-l").decode("utf-8").split()
    versioned: list[tuple[tuple[int, int, int], str]] = []
    skipped_tags = []
    for tag in sorted(raw_tags):
        version = VERSION_TAG_RE.match(tag)
        if not version:
            continue
        if read_blob(root, tag, COVERAGE_REL) is None:
            skipped_tags.append(tag)
            continue
        versioned.append(
            (tuple(int(part) for part in version.groups()), tag)
        )
    versioned.sort(key=lambda item: item[0])

    snapshots: list[dict] = []
    for _version, tag in versioned:
        commit = commit_of(root, tag)
        blob = read_blob(root, commit, COVERAGE_REL)
        if blob is None:
            raise MetricError(f"{tag}:{COVERAGE_REL} unreadable")
        snapshots.append(
            load_snapshot(
                root,
                label=tag,
                ref=tag,
                commit=commit,
                raw_coverage=blob,
                recorder=recorder,
                coverage_role="release-coverage-snapshot",
            )
        )
    head_snapshot = load_snapshot(
        root,
        label="HEAD",
        ref="HEAD",
        commit=None,
        raw_coverage=head_coverage,
        recorder=recorder,
        coverage_role="current-coverage",
    )
    snapshots.append(head_snapshot)
    if len(snapshots) < 2:
        raise MetricError("at least two coverage snapshots are required to form a window")

    # Current emission census (reconciliation only).
    emission_raw = read_blob(root, "HEAD", CURRENT_EMISSION_REL)
    if emission_raw is None:
        raise MetricError(f"HEAD:{CURRENT_EMISSION_REL} is missing")
    recorder.add("HEAD", None, CURRENT_EMISSION_REL, emission_raw, "current-emission-census")
    emission_rows = list(
        csv.DictReader(io.StringIO(emission_raw.decode("utf-8")))
    )
    emission_tasks = {row["task"] for row in emission_rows}
    accepted_current = head_snapshot["_accepted_map"]
    emission_matches = collections.Counter(row.get("matches", "") for row in emission_rows)

    # Construction records at HEAD (strict reconciliation).
    head_record_paths = [
        path
        for path in list_tree(root, "HEAD", CONSTRUCTION_RECORDS_REL)
        if path.endswith(".construction.json")
    ]
    head_record_docs: list[tuple[str, bytes, dict]] = []
    for path in head_record_paths:
        raw = read_blob(root, "HEAD", path)
        if raw is None:
            raise MetricError(f"HEAD:{path} is missing")
        recorder.add("HEAD", None, path, raw, "construction-record")
        try:
            doc = json.loads(raw.decode("utf-8"))
        except json.JSONDecodeError as error:
            raise MetricError(f"{path}: invalid JSON: {error}")
        head_record_docs.append((path, raw, doc))
    hand_choices_raw = read_blob(root, "HEAD", HAND_CHOICES_REL)
    if hand_choices_raw is None:
        raise MetricError(f"HEAD:{HAND_CHOICES_REL} is missing")
    recorder.add("HEAD", None, HAND_CHOICES_REL, hand_choices_raw, "hand-choices-ledger")
    hand_choices_rows = parse_hand_choices_csv(hand_choices_raw, HAND_CHOICES_REL)
    reconciliation_problems = crosscheck_hand_choices(head_record_docs, hand_choices_rows)
    if reconciliation_problems:
        raise MetricError(
            "construction-record ledger disagreement: "
            + "; ".join(reconciliation_problems)
        )
    head_record_summaries = [
        record_hand_summary(doc, path) for path, _raw, doc in head_record_docs
    ]
    head_record_by_task = {item["task"]: item for item in head_record_summaries}
    records_not_accepted = sorted(
        set(head_record_by_task) - set(accepted_current)
    )
    if records_not_accepted:
        raise MetricError(
            "construction record task not in accepted coverage rows: "
            + ", ".join(records_not_accepted)
        )

    # Receipts at HEAD.
    receipt_paths = [
        path for path in list_tree(root, "HEAD", RECEIPTS_REL) if path.endswith(".md")
    ]
    receipt_texts: dict[str, tuple[bytes, str]] = {}
    for path in receipt_paths:
        raw = read_blob(root, "HEAD", path)
        if raw is None:
            raise MetricError(f"HEAD:{path} is unreadable")
        receipt_texts[path] = (raw, raw.decode("utf-8"))
    corrections = parse_erratum_corrections(receipt_texts)
    correction_receipts = {
        info["correction_receipt"] for info in corrections.values()
    }
    for path in sorted(correction_receipts):
        raw, _text = receipt_texts[path]
        recorder.add(
            "HEAD", None, path, raw, "session-footer-erratum-receipt"
        )

    parsed_receipts: dict[str, dict] = {}
    skipped_blocks: list[dict] = []
    for path in receipt_paths:
        raw, _text = receipt_texts[path]
        if START_MARKER not in _text:
            continue
        parsed_stats, skipped = parse_receipt_markers(path, raw)
        skipped_blocks.extend(skipped)
        if parsed_stats is not None:
            recorder.add("HEAD", None, path, raw, "measured-receipt-footer")
            parsed_receipts[path] = parsed_stats
        for item in skipped:
            if item["path"] == path and item["reason"] != "unparsed-footer-block":
                recorder.add("HEAD", None, path, raw, "skipped-marker-receipt")
    if len(parsed_receipts) == 0:
        raise MetricError("no receipt carries a parseable harness session footer")

    # Build per-window acceptance deltas before assigning receipts to windows.
    windows: list[dict] = []
    for index in range(1, len(snapshots)):
        previous = snapshots[index - 1]
        current = snapshots[index]
        prev_map = previous["_accepted_map"]
        curr_map = current["_accepted_map"]
        added_tasks = sorted(set(curr_map) - set(prev_map))
        removed_tasks = sorted(set(prev_map) - set(curr_map))
        added_rows = [curr_map[task] for task in added_tasks]
        removed_rows = [prev_map[task] for task in removed_tasks]
        accepted_delta = current["accepted"] - previous["accepted"]
        windows.append(
            {
                "id": f"{previous['label']}..{current['label']}",
                "from": previous["label"],
                "to": current["label"],
                "accepted_start": previous["accepted"],
                "accepted_end": current["accepted"],
                "accepted_delta": accepted_delta,
                "accepted_added_count": len(added_tasks),
                "accepted_removed_count": len(removed_tasks),
                "accepted_added": added_tasks,
                "accepted_removed": removed_tasks,
                "added_by_arch": sorted_counts(
                    collections.Counter(row["arch"] for row in added_rows)
                ),
                "removed_by_arch": sorted_counts(
                    collections.Counter(row["arch"] for row in removed_rows)
                ),
                "added_by_op": sorted_counts(
                    collections.Counter(row["op"] for row in added_rows)
                ),
                "removed_by_op": sorted_counts(
                    collections.Counter(row["op"] for row in removed_rows)
                ),
                "added_by_family": sorted_counts(
                    collections.Counter(row["family"] for row in added_rows)
                ),
                "removed_by_family": sorted_counts(
                    collections.Counter(row["family"] for row in removed_rows)
                ),
            }
        )
        # Mathematical primitive deltas.
        primitive_categories = {}
        primitive_total_delta = 0
        prev_categories = previous["mathematical_primitives"]["categories"]
        curr_categories = current["mathematical_primitives"]["categories"]
        for name in sorted(PRIMITIVE_INVENTORIES):
            prev_cat = prev_categories[name]
            curr_cat = curr_categories[name]
            if prev_cat["present"] and curr_cat["present"]:
                delta = curr_cat["count"] - prev_cat["count"]
                basis = "count-delta"
            elif not prev_cat["present"] and curr_cat["present"]:
                delta = curr_cat["count"]
                basis = "inventory-added"
            elif prev_cat["present"] and not curr_cat["present"]:
                delta = -prev_cat["count"]
                basis = "inventory-removed"
            else:
                delta = 0
                basis = "absent-both"
            primitive_total_delta += delta
            primitive_categories[name] = {
                "previous_present": prev_cat["present"],
                "current_present": curr_cat["present"],
                "previous_count": prev_cat["count"],
                "current_count": curr_cat["count"],
                "delta": delta,
                "basis": basis,
            }
        windows[-1]["new_mathematical_primitives"] = {
            "total_delta": primitive_total_delta,
            "basis": (
                "sum of per-category deltas; an inventory absent at the previous "
                "snapshot and present now contributes its full current count "
                "(basis=inventory-added); absent-both contributes 0"
            ),
            "categories": primitive_categories,
        }
        windows[-1][
            "marginal_new_mathematical_primitives_per_additional_accepted_theorem"
        ] = ratio_block(
            primitive_total_delta,
            accepted_delta,
            "new_mathematical_primitives_total_delta",
            "no-positive-denominator",
            "",
        )

        prev_shared = {item["path"] for item in previous["shared_library_files"]["files"]}
        curr_shared = {item["path"] for item in current["shared_library_files"]["files"]}
        windows[-1]["shared_library_files"] = {
            "previous_count": previous["shared_library_files"]["count"],
            "current_count": current["shared_library_files"]["count"],
            "delta": current["shared_library_files"]["count"]
            - previous["shared_library_files"]["count"],
            "added_files": sorted(curr_shared - prev_shared),
            "removed_files": sorted(prev_shared - curr_shared),
        }

        prev_records = previous["construction_records"]
        curr_records = current["construction_records"]
        record_fields = [
            "record_count",
            "hand_choice_count",
            "still_hand_supplied",
            "routine_specific_hand_authored_texts",
            "routine_specific_hand_authored_decisions",
            "hand_authored_decisions",
            "hand_authored_text_entries_total",
            "routine_specific_hand_authored_text_source_lines",
        ]
        windows[-1]["construction_records"] = {
            "deltas": {
                field: curr_records[field] - prev_records[field]
                for field in record_fields
            },
            "added_record_tasks": sorted(
                set(curr_records["tasks"]) - set(prev_records["tasks"])
            ),
            "removed_record_tasks": sorted(
                set(prev_records["tasks"]) - set(curr_records["tasks"])
            ),
        }

    # Receipt entries with effective stats (erratum applied) and window.
    snapshot_commits = [
        snapshot["commit"] for snapshot in snapshots if snapshot["commit"] is not None
    ]
    measured_receipts: dict[str, dict] = {}
    for path in sorted(parsed_receipts):
        recorded = parsed_receipts[path]
        raw, _text = receipt_texts[path]
        correction = corrections.get(path)
        if correction is not None:
            effective = {
                "kernel_sessions": correction["kernel_sessions"],
                "elapsed_s": correction["elapsed_s"],
                "max_session_s": correction["max_session_s"],
                "nonzero_rc": correction["nonzero_rc"],
                "components": correction["components"],
            }
            status = "measured-corrected-by-erratum"
        else:
            effective = recorded
            status = "measured"
        introduced = first_add_commit(root, path)
        window_index = None
        if introduced is not None:
            for index, snapshot in enumerate(snapshots):
                if snapshot["commit"] is None:
                    # HEAD: introduced commit is an ancestor if it is reachable
                    # from HEAD (it came from git log HEAD, so yes).
                    window_index = index
                    break
                if is_ancestor(root, introduced, snapshot["commit"]):
                    window_index = index
                    break
        if window_index is None:
            window_id = None
        elif window_index == 0:
            window_id = f"baseline:{snapshots[0]['label']}"
        else:
            window_id = windows[window_index - 1]["id"]
        measured_receipts[path] = {
            "path": path,
            "sha256": sha256_bytes(raw),
            "introduced_commit": introduced,
            "window": window_id,
            "status": status,
            "kernel_sessions": effective["kernel_sessions"],
            "elapsed_s": effective["elapsed_s"],
            "max_session_s": effective["max_session_s"],
            "nonzero_rc": effective["nonzero_rc"],
            "components": effective["components"],
            "recorded_footer": (
                {
                    "kernel_sessions": recorded["kernel_sessions"],
                    "elapsed_s": recorded["elapsed_s"],
                    "max_session_s": recorded["max_session_s"],
                    "nonzero_rc": recorded["nonzero_rc"],
                    "components": recorded["components"],
                }
                if correction is not None
                else None
            ),
            "correction_receipt": (
                correction["correction_receipt"] if correction is not None else None
            ),
            "accepted_rows_referencing": [],
        }

    # Link accepted rows to construction receipts.
    receipt_references: dict[str, list[str]] = collections.defaultdict(list)
    for task in sorted(accepted_current):
        row = accepted_current[task]
        _kind, receipt_path = parse_construction(row["construction"])
        receipt_references[receipt_path].append(task)
    for path, entry in measured_receipts.items():
        entry["accepted_rows_referencing"] = sorted(
            receipt_references.get(path, [])
        )

    # Populate per-window measured sessions and construction-linked cost.
    for window in windows:
        receipt_entries = [
            entry
            for entry in measured_receipts.values()
            if entry["window"] == window["id"]
        ]
        receipt_entries.sort(key=lambda entry: entry["path"])
        accepted_delta = window["accepted_delta"]
        if receipt_entries:
            total_sessions = sum(entry["kernel_sessions"] for entry in receipt_entries)
            total_elapsed = sum(
                (Decimal(entry["elapsed_s"]) for entry in receipt_entries),
                Decimal("0"),
            )
            total_nonzero = sum(entry["nonzero_rc"] for entry in receipt_entries)
            max_session = max(
                Decimal(entry["max_session_s"]) for entry in receipt_entries
            )
            window["all_measured_receipts_in_window"] = {
                "status": "measured-partial",
                "reason": (
                    "sum over receipts introduced in the window that carry a "
                    "parseable footer; receipts without a footer and earlier "
                    "unrecorded sessions are not counted"
                ),
                "measured_receipt_count": len(receipt_entries),
                "measured_receipts": [entry["path"] for entry in receipt_entries],
                "kernel_sessions": total_sessions,
                "elapsed_s": fmt_seconds(total_elapsed),
                "max_session_s": fmt_seconds(max_session),
                "nonzero_rc": total_nonzero,
                "marginal_kernel_sessions_per_additional_accepted_theorem": ratio_block(
                    total_sessions,
                    accepted_delta,
                    "measured_kernel_sessions",
                    "not-recorded",
                    "",
                ),
                "marginal_elapsed_s_per_additional_accepted_theorem": ratio_block(
                    total_elapsed,
                    accepted_delta,
                    "measured_elapsed_s",
                    "not-recorded",
                    "",
                ),
            }
        else:
            window["all_measured_receipts_in_window"] = {
                "status": "not-recorded",
                "reason": MISSING_SESSION_REASON,
                "measured_receipt_count": 0,
                "measured_receipts": [],
                "kernel_sessions": None,
                "elapsed_s": None,
                "max_session_s": None,
                "nonzero_rc": None,
                "marginal_kernel_sessions_per_additional_accepted_theorem": ratio_block(
                    None,
                    accepted_delta,
                    "measured_kernel_sessions",
                    "not-recorded",
                    MISSING_SESSION_REASON,
                ),
                "marginal_elapsed_s_per_additional_accepted_theorem": ratio_block(
                    None,
                    accepted_delta,
                    "measured_elapsed_s",
                    "not-recorded",
                    MISSING_SESSION_REASON,
                ),
            }

        # Construction-receipt-linked subset of the rows added in this window.
        window_snapshot_index = None
        for index, window_obj in enumerate(windows):
            if window_obj["id"] == window["id"]:
                window_snapshot_index = index + 1
                break
        if window_snapshot_index is None:
            raise MetricError(f"internal error: window {window['id']} not found")
        to_map = snapshots[window_snapshot_index]["_accepted_map"]
        added_tasks = window["accepted_added"]
        linked_paths = set()
        linked_tasks = []
        unlinked_tasks = []
        for task in added_tasks:
            _kind, receipt_path = parse_construction(to_map[task]["construction"])
            if receipt_path in measured_receipts:
                linked_tasks.append(task)
                linked_paths.add(receipt_path)
            else:
                unlinked_tasks.append(task)
        if linked_paths:
            linked_entries = [
                measured_receipts[path] for path in sorted(linked_paths)
            ]
            linked_sessions = sum(entry["kernel_sessions"] for entry in linked_entries)
            linked_elapsed = sum(
                (Decimal(entry["elapsed_s"]) for entry in linked_entries),
                Decimal("0"),
            )
            linked_nonzero = sum(entry["nonzero_rc"] for entry in linked_entries)
            window["construction_linked"] = {
                "status": "measured-linked-construction-receipts",
                "reason": (
                    "kernel_sessions/elapsed_s summed once per distinct measured "
                    "construction receipt referenced by accepted rows added in "
                    "this window; the ratio denominator is the window accepted "
                    "delta"
                ),
                "added_rows": len(added_tasks),
                "linked_rows": len(linked_tasks),
                "linked_tasks": sorted(linked_tasks),
                "unlinked_rows": len(unlinked_tasks),
                "unlinked_tasks": sorted(unlinked_tasks),
                "measured_receipts": sorted(linked_paths),
                "kernel_sessions": linked_sessions,
                "elapsed_s": fmt_seconds(linked_elapsed),
                "nonzero_rc": linked_nonzero,
                "marginal_kernel_sessions_per_additional_accepted_theorem": ratio_block(
                    linked_sessions,
                    accepted_delta,
                    "construction_linked_kernel_sessions",
                    "not-recorded",
                    "",
                ),
                "marginal_elapsed_s_per_additional_accepted_theorem": ratio_block(
                    linked_elapsed,
                    accepted_delta,
                    "construction_linked_elapsed_s",
                    "not-recorded",
                    "",
                ),
            }
        else:
            reason = (
                "not-recorded: no accepted row added in this window points at a "
                "construction receipt carrying a measured session footer"
            )
            window["construction_linked"] = {
                "status": "not-recorded",
                "reason": reason,
                "added_rows": len(added_tasks),
                "linked_rows": 0,
                "linked_tasks": [],
                "unlinked_rows": len(unlinked_tasks),
                "unlinked_tasks": sorted(unlinked_tasks),
                "measured_receipts": [],
                "kernel_sessions": None,
                "elapsed_s": None,
                "nonzero_rc": None,
                "marginal_kernel_sessions_per_additional_accepted_theorem": ratio_block(
                    None,
                    accepted_delta,
                    "construction_linked_kernel_sessions",
                    "not-recorded",
                    reason,
                ),
                "marginal_elapsed_s_per_additional_accepted_theorem": ratio_block(
                    None,
                    accepted_delta,
                    "construction_linked_elapsed_s",
                    "not-recorded",
                    reason,
                ),
            }

    # Per-row accepted breakdown.
    measured_construction_paths = set()
    all_construction_paths = set()
    accepted_by_task_rows = {}
    for task in sorted(accepted_current):
        row = accepted_current[task]
        kind, receipt_path = parse_construction(row["construction"])
        all_construction_paths.add(receipt_path)
        measured_entry = measured_receipts.get(receipt_path)
        if measured_entry is not None:
            measured_construction_paths.add(receipt_path)
        record = head_record_by_task.get(task)
        # Emission row lookup by task.
        emission_row = next(
            (r for r in emission_rows if r["task"] == task), None
        )
        accepted_by_task_rows[task] = {
            "task": task,
            "arch": row["arch"],
            "op": row["op"],
            "family": row["family"],
            "status": row["status"],
            "solver": row["solver"],
            "provenance": row["provenance"],
            "construction": row["construction"],
            "construction_kind": kind,
            "construction_receipt": receipt_path,
            "construction_receipt_measured": measured_entry is not None,
            "construction_receipt_kernel_sessions": (
                measured_entry["kernel_sessions"] if measured_entry else None
            ),
            "construction_receipt_elapsed_s": (
                measured_entry["elapsed_s"] if measured_entry else None
            ),
            "construction_receipt_window": (
                measured_entry["window"] if measured_entry else None
            ),
            "construction_record_present": record is not None,
            "construction_record_method": (
                record["method"] if record is not None else None
            ),
            "hand_choice_count": (
                record["hand_choice_count"] if record is not None else None
            ),
            "routine_specific_hand_authored_texts": (
                record["routine_specific_hand_authored_texts"]
                if record is not None
                else None
            ),
            "hand_authored_decisions": (
                record["hand_authored_decisions"] if record is not None else None
            ),
            "exposure_class": (
                record["exposure_class"] if record is not None else None
            ),
            "independently_constructed": (
                record["independently_constructed"] if record is not None else None
            ),
            "emission_present": emission_row is not None,
            "emission_matches": (
                emission_row.get("matches") if emission_row is not None else None
            ),
        }

    rows_with_measured = sorted(
        task
        for task, row in accepted_by_task_rows.items()
        if row["construction_receipt_measured"]
    )
    constructed_paths_total = len(all_construction_paths)
    constructed_paths_measured = len(measured_construction_paths)
    current_record_count = len(head_record_summaries)
    head_construction_summary = head_snapshot["construction_records"]

    measured_total_sessions = sum(
        entry["kernel_sessions"] for entry in measured_receipts.values()
    )
    measured_total_elapsed = sum(
        (Decimal(entry["elapsed_s"]) for entry in measured_receipts.values()),
        Decimal("0"),
    )
    measured_total_nonzero = sum(
        entry["nonzero_rc"] for entry in measured_receipts.values()
    )
    measured_max_session = max(
        Decimal(entry["max_session_s"]) for entry in measured_receipts.values()
    )

    windows_measured = [
        window["id"]
        for window in windows
        if window["all_measured_receipts_in_window"]["status"] != "not-recorded"
    ]
    windows_construction_linked = [
        window["id"]
        for window in windows
        if window["construction_linked"]["status"] != "not-recorded"
    ]

    document = {
        "schema": SCHEMA,
        "ticket": TICKET,
        "receipt": RECEIPT,
        "scope": (
            "Derived metric over committed repository files only. It makes no "
            "coverage, synthesis, admission or soundness claim and runs no "
            "kernel or network command."
        ),
        "definitions": {
            "accepted_theorem": (
                "a research/axis-a/coverage.csv row with status == official_accepted"
            ),
            "window": (
                "consecutive coverage snapshot pair (from_release, to_release]; "
                "release snapshots are git tags vX.Y.Z whose tree contains "
                "research/axis-a/coverage.csv, plus HEAD; accepted_delta is "
                "accepted(to) - accepted(from)"
            ),
            "measured_kernel_session": SESSION_DEFINITION,
            "new_mathematical_primitives": PRIMITIVE_DEFINITION,
            "routine_specific_hand_authored_text": (
                "a hand_choices.hand_authored_texts entry with kind=text, "
                "routine_specific=true, used_by_emitter=true and "
                "independently_derived=false; kind=decision entries document "
                "choices inside a text and are counted separately, never in "
                "the hand-choice count"
            ),
            "construction_linked_cost": (
                "kernel_sessions and elapsed_s summed once per distinct receipt "
                "named by the construction field of accepted rows added in the "
                "window; ratios divide by the window accepted_delta"
            ),
            "missing_data": (
                "null plus explicit status/reason; nothing is imputed and no "
                "historical session total is invented"
            ),
        },
        "inputs": recorder.entries(),
        "skipped_release_tags": skipped_tags,
        "snapshots": [
            {key: value for key, value in snapshot.items() if not key.startswith("_")}
            for snapshot in snapshots
        ],
        "windows": windows,
        "current_emission": {
            "path": CURRENT_EMISSION_REL,
            "sha256": sha256_bytes(emission_raw),
            "rows": len(emission_rows),
            "matches": sorted_counts(emission_matches),
            "accepted_tasks": len(accepted_current),
            "tasks_equal_accepted_set": emission_tasks == set(accepted_current),
        },
        "current_summary": {
            "coverage_rows": head_snapshot["coverage_rows"],
            "statuses": head_snapshot["statuses"],
            "accepted": head_snapshot["accepted"],
            "unsupported": head_snapshot["statuses"].get("unsupported", 0),
            "accepted_by_arch": head_snapshot["accepted_by_arch"],
            "accepted_by_op": head_snapshot["accepted_by_op"],
            "accepted_by_family": head_snapshot["accepted_by_family"],
            "accepted_by_provenance": head_snapshot["accepted_by_provenance"],
            "accepted_by_solver": head_snapshot["accepted_by_solver"],
            "accepted_by_construction_kind": head_snapshot[
                "accepted_by_construction_kind"
            ],
            "construction_receipts_referenced": constructed_paths_total,
            "construction_receipts_with_measured_footer": constructed_paths_measured,
            "construction_receipts_without_measured_footer": constructed_paths_total
            - constructed_paths_measured,
            "accepted_rows_with_measured_construction_receipt": len(rows_with_measured),
            "accepted_rows_without_measured_construction_receipt": len(
                accepted_current
            )
            - len(rows_with_measured),
            "accepted_rows_with_construction_record": sum(
                1 for task in accepted_current if task in head_record_by_task
            ),
            "accepted_rows_without_construction_record": len(accepted_current)
            - sum(1 for task in accepted_current if task in head_record_by_task),
            "receipts_with_measured_footer": len(measured_receipts),
            "measured_sessions_total": {
                "kernel_sessions": measured_total_sessions,
                "elapsed_s": fmt_seconds(measured_total_elapsed),
                "max_session_s": fmt_seconds(measured_max_session),
                "nonzero_rc": measured_total_nonzero,
            },
            "skipped_marker_blocks": len(skipped_blocks),
        },
        "construction_records": {
            "summary": {
                **head_construction_summary,
                "hand_choices_ledger": {
                    **summarize_hand_choices_csv(
                        hand_choices_rows, HAND_CHOICES_REL, True
                    ),
                    "ledger_reconciliation": {
                        "status": "ok",
                        "problems": [],
                        "record_sha256_checked": len(head_record_docs),
                    },
                },
            },
            "records": sorted(
                head_record_summaries, key=lambda item: item["task"]
            ),
        },
        "receipts": {
            "measured": [
                measured_receipts[path] for path in sorted(measured_receipts)
            ],
            "skipped_blocks": sorted(
                skipped_blocks, key=lambda item: (item["path"], item["line"], item["reason"])
            ),
            "corrections": [
                {
                    "target_receipt": target,
                    **corrections[target],
                }
                for target in sorted(corrections)
            ],
        },
        "accepted_rows": [
            accepted_by_task_rows[task] for task in sorted(accepted_by_task_rows)
        ],
        "missing_data": {
            "accepted_rows_total": len(accepted_current),
            "accepted_rows_with_measured_construction_receipt": len(rows_with_measured),
            "accepted_rows_without_measured_construction_receipt": len(
                accepted_current
            )
            - len(rows_with_measured),
            "construction_receipt_paths_referenced": constructed_paths_total,
            "construction_receipt_paths_with_measured_footer": constructed_paths_measured,
            "construction_receipt_paths_without_measured_footer": constructed_paths_total
            - constructed_paths_measured,
            "accepted_rows_with_construction_record": sum(
                1 for task in accepted_current if task in head_record_by_task
            ),
            "accepted_rows_without_construction_record": len(accepted_current)
            - sum(1 for task in accepted_current if task in head_record_by_task),
            "construction_records_missing_exposure_class": sum(
                1
                for item in head_record_summaries
                if item["exposure_class"] == "not-recorded"
            ),
            "windows_total": len(windows),
            "windows_with_measured_receipts": windows_measured,
            "windows_without_measured_receipts": [
                window["id"] for window in windows if window["id"] not in windows_measured
            ],
            "windows_with_construction_linked_measured_receipt": windows_construction_linked,
            "windows_without_construction_linked_measured_receipt": [
                window["id"]
                for window in windows
                if window["id"] not in windows_construction_linked
            ],
            "receipts_with_measured_footer": len(measured_receipts),
            "skipped_marker_blocks": len(skipped_blocks),
            "historical_session_time_note": (
                "tools/cap.sh emitted elapsed_s and tools/session_budget.py "
                "wrote receipt footers only from XCII.654; earlier receipts "
                "have no measured session total or elapsed time (XCII.654b)."
            ),
            "new_mathematical_primitives_note": (
                "Only the three named committed inventories are counted; no "
                "committed per-window ledger of all mathematical lemmas exists."
            ),
        },
        "limitations": [
            "No coverage, synthesis, admission or soundness claim is made; this is a derived metric over committed files.",
            "Session footers begin at XCII.654; windows before instrumentation are emitted as not-recorded rather than estimated.",
            "XCII.680's recorded footer was hand-computed; the effective value used here is the verbatim correction in committed XCII.683, and both recorded and effective values are retained.",
            "Only receipts introduced in a window with parseable marker blocks are summed; receipts without footers and quoted/template blocks are excluded explicitly.",
            "Construction-linked marginal cost covers only accepted rows whose construction field points at a measured receipt (a small sample); other rows are explicitly counted as unmeasured.",
            "Only 7 accepted rows have a committed construction record; hand-authored text/decision counts are therefore not a full-corpus inventory.",
            "New mathematical primitives are narrowly defined as named declarations in three committed inventories; other lemmas without a new named declaration are not counted.",
            "Receipts are attributed to release windows by their first-add commit's earliest enclosing release-tag boundary; receipt work may span commits.",
        ],
    }

    markdown = render_markdown(document)
    return document, markdown


# ---------------------------------------------------------------------------
# Markdown rendering
# ---------------------------------------------------------------------------


def _cell(value) -> str:
    if value is None:
        return "not-recorded"
    if isinstance(value, bool):
        return "true" if value else "false"
    return str(value).replace("|", "\\|")


def _table(headers: list[str], rows: list[list]) -> list[str]:
    lines = ["| " + " | ".join(headers) + " |"]
    lines.append("|" + "|".join("---" for _ in headers) + "|")
    for row in rows:
        lines.append("| " + " | ".join(_cell(value) for value in row) + " |")
    return lines


def render_markdown(doc: dict) -> str:
    summary = doc["current_summary"]
    missing = doc["missing_data"]
    lines: list[str] = []
    lines.append("# Marginal engineering cost per accepted theorem")
    lines.append("")
    lines.append(
        f"Task `{doc['ticket']}` / receipt `{doc['receipt']}`. Generated by "
        "`tools/marginal_cost.py` from committed repository files only; no "
        "timestamps, no hand-entered values, no network."
    )
    lines.append("")
    lines.append(doc["scope"])
    lines.append("")

    lines.append("## Definitions")
    lines.append("")
    for key in sorted(doc["definitions"]):
        lines.append(f"- **`{key}`** — {doc['definitions'][key]}")
    lines.append("")

    lines.append("## Inputs (paths, refs, sha256)")
    lines.append("")
    input_rows = []
    for item in doc["inputs"]:
        hash_value = item["sha256"]
        input_rows.append(
            [
                f"`{item['path']}`",
                item["ref"],
                item["commit"] if item["commit"] else "HEAD (unpinned commit)",
                ",".join(item["roles"]),
                f"`{hash_value}`",
            ]
        )
    lines.extend(
        _table(["path", "ref", "commit", "role", "sha256"], input_rows)
    )
    lines.append("")

    lines.append("## Current snapshot")
    lines.append("")
    lines.append(
        f"- Coverage rows: **{summary['coverage_rows']}**; "
        f"accepted: **{summary['accepted']}**; "
        f"unsupported: **{summary['unsupported']}**; "
        f"statuses: {json.dumps(summary['statuses'], sort_keys=True)}"
    )
    lines.append(
        "- Accepted by arch: "
        + json.dumps(summary["accepted_by_arch"], sort_keys=True)
    )
    lines.append(
        "- Accepted by construction kind: "
        + json.dumps(summary["accepted_by_construction_kind"], sort_keys=True)
    )
    lines.append(
        "- Accepted by provenance: "
        + json.dumps(summary["accepted_by_provenance"], sort_keys=True)
    )
    lines.append(
        "- Accepted by solver: "
        + json.dumps(summary["accepted_by_solver"], sort_keys=True)
    )
    lines.append(
        f"- Construction receipts referenced: **{summary['construction_receipts_referenced']}** "
        f"(measured footer: **{summary['construction_receipts_with_measured_footer']}**, "
        f"without: **{summary['construction_receipts_without_measured_footer']}**)"
    )
    lines.append(
        f"- Accepted rows with measured construction receipt: "
        f"**{summary['accepted_rows_with_measured_construction_receipt']}**; "
        f"without: **{summary['accepted_rows_without_measured_construction_receipt']}**"
    )
    lines.append(
        f"- Accepted rows with construction record: "
        f"**{summary['accepted_rows_with_construction_record']}**; "
        f"without: **{summary['accepted_rows_without_construction_record']}**"
    )
    totals = summary["measured_sessions_total"]
    lines.append(
        f"- Measured receipt footers: **{summary['receipts_with_measured_footer']}**; "
        f"skipped marker blocks: **{summary['skipped_marker_blocks']}**; "
        f"kernel sessions: **{totals['kernel_sessions']}**; "
        f"elapsed_s: **{totals['elapsed_s']}**; "
        f"max_session_s: **{totals['max_session_s']}**; "
        f"nonzero_rc: **{totals['nonzero_rc']}**"
    )
    emission = doc["current_emission"]
    lines.append(
        f"- Current emission rows: **{emission['rows']}**; matches: "
        + json.dumps(emission["matches"], sort_keys=True)
        + f"; tasks equal accepted set: **{_cell(emission['tasks_equal_accepted_set'])}**"
    )
    lines.append("")

    lines.append("## Release snapshots")
    lines.append("")
    snapshot_rows = []
    previous_accepted = None
    for snapshot in doc["snapshots"]:
        delta = (
            None
            if previous_accepted is None
            else snapshot["accepted"] - previous_accepted
        )
        snapshot_rows.append(
            [
                snapshot["label"],
                snapshot["commit"] if snapshot["commit"] else "HEAD",
                snapshot["accepted"],
                delta,
                snapshot["accepted_by_arch"],
                snapshot["mathematical_primitives"]["total_count"],
                snapshot["shared_library_files"]["count"],
                snapshot["construction_records"]["record_count"],
                snapshot["construction_records"][
                    "routine_specific_hand_authored_texts"
                ],
                snapshot["construction_records"]["hand_authored_decisions"],
            ]
        )
        previous_accepted = snapshot["accepted"]
    lines.extend(
        _table(
            [
                "snapshot",
                "commit",
                "accepted",
                "delta",
                "by arch",
                "math primitives",
                "shared lib files",
                "construction records",
                "routine-specific texts",
                "hand-authored decisions",
            ],
            snapshot_rows,
        )
    )
    lines.append("")

    lines.append("## Per-window deltas and marginal cost")
    lines.append("")
    window_rows = []
    for window in doc["windows"]:
        broad = window["all_measured_receipts_in_window"]
        linked = window["construction_linked"]
        primitive = window["new_mathematical_primitives"]
        records = window["construction_records"]["deltas"]
        broad_ratio = broad["marginal_kernel_sessions_per_additional_accepted_theorem"]
        linked_ratio = linked[
            "marginal_kernel_sessions_per_additional_accepted_theorem"
        ]
        window_rows.append(
            [
                window["id"],
                window["accepted_delta"],
                window["accepted_added_count"],
                window["accepted_removed_count"],
                window["added_by_arch"],
                window["added_by_op"],
                primitive["total_delta"],
                records["routine_specific_hand_authored_texts"],
                records["routine_specific_hand_authored_decisions"],
                broad["measured_receipt_count"],
                broad["kernel_sessions"],
                broad["elapsed_s"],
                broad_ratio["value"],
                linked["linked_rows"],
                linked["kernel_sessions"],
                linked["elapsed_s"],
                linked_ratio["value"],
            ]
        )
    lines.extend(
        _table(
            [
                "window",
                "accepted Δ",
                "added",
                "removed",
                "added by arch",
                "added by op",
                "new math primitives Δ",
                "routine texts Δ",
                "routine decisions Δ",
                "measured receipts",
                "all measured sessions",
                "all measured elapsed_s",
                "all sessions / added theorem",
                "construction-linked rows",
                "construction-linked sessions",
                "construction-linked elapsed_s",
                "construction-linked sessions / added theorem",
            ],
            window_rows,
        )
    )
    lines.append("")
    lines.append(
        "`not-recorded` means the window has no measured data; `null` in JSON "
        "carries the same meaning with a reason. Zero-session windows with no "
        "receipts are not recorded, not zero. Ratios divide by the window "
        "`accepted_delta` and are omitted when it is not positive."
    )
    lines.append("")

    lines.append("### Per-window added and removed task ids")
    lines.append("")
    for window in doc["windows"]:
        lines.append(
            f"- `{window['id']}`: added "
            + (", ".join(f"`{task}`" for task in window["accepted_added"]) or "none")
            + "; removed "
            + (", ".join(f"`{task}`" for task in window["accepted_removed"]) or "none")
        )
    lines.append("")

    lines.append("## Construction records (current)")
    lines.append("")
    record_rows = []
    for record in doc["construction_records"]["records"]:
        record_rows.append(
            [
                f"`{record['task']}`",
                record["method"],
                record["hand_choice_count"],
                record["routine_specific_hand_authored_texts"],
                record["hand_authored_decisions"],
                record["routine_specific_hand_authored_text_source_lines"],
                record["exposure_class"],
                record["independently_constructed"],
                record["emitter_reproduces"],
            ]
        )
    lines.extend(
        _table(
            [
                "task",
                "method",
                "hand choice count",
                "routine-specific texts",
                "decisions",
                "counted text source lines",
                "exposure class",
                "independently constructed",
                "emitter reproduces",
            ],
            record_rows,
        )
    )
    lines.append("")
    construction_summary = doc["construction_records"]["summary"]
    lines.append(
        "- Totals: "
        f"records **{construction_summary['record_count']}**, "
        f"hand choices **{construction_summary['hand_choice_count']}**, "
        f"routine-specific hand-authored texts **{construction_summary['routine_specific_hand_authored_texts']}**, "
        f"routine-specific decisions **{construction_summary['routine_specific_hand_authored_decisions']}**, "
        f"still hand supplied **{construction_summary['still_hand_supplied']}**."
    )
    ledger = construction_summary["hand_choices_ledger"]
    lines.append(
        "- `hand-choices.csv` reconciliation: "
        f"**{ledger['ledger_reconciliation']['status']}** "
        f"({ledger['ledger_reconciliation']['record_sha256_checked']} record sha256 checked; "
        f"ledger rows {ledger['rows']}, sum count {ledger['sum_count']})."
    )
    lines.append("")

    lines.append("## Measured receipt footers")
    lines.append("")
    receipt_rows = []
    for entry in doc["receipts"]["measured"]:
        receipt_rows.append(
            [
                f"`{entry['path']}`",
                entry["window"],
                entry["kernel_sessions"],
                entry["elapsed_s"],
                entry["max_session_s"],
                entry["nonzero_rc"],
                entry["status"],
                len(entry["accepted_rows_referencing"]),
            ]
        )
    lines.extend(
        _table(
            [
                "receipt",
                "window",
                "kernel_sessions",
                "elapsed_s",
                "max_session_s",
                "nonzero_rc",
                "status",
                "referenced by accepted rows",
            ],
            receipt_rows,
        )
    )
    lines.append("")
    if doc["receipts"]["skipped_blocks"]:
        lines.append("Skipped marker blocks (never treated as measurements):")
        lines.append("")
        for item in doc["receipts"]["skipped_blocks"]:
            lines.append(
                f"- `{item['path']}` line {item['line']}: {item['reason']} "
                f"(sha256 `{item['sha256']}`)"
            )
        lines.append("")
    if doc["receipts"]["corrections"]:
        lines.append("Applied footer corrections:")
        lines.append("")
        for item in doc["receipts"]["corrections"]:
            lines.append(
                f"- `{item['target_receipt']}` effective "
                f"`kernel_sessions={item['kernel_sessions']} elapsed_s={item['elapsed_s']} "
                f"max_session_s={item['max_session_s']} nonzero_rc={item['nonzero_rc']}` "
                f"from `{item['correction_receipt']}` "
                f"(sha256 `{item['correction_sha256']}`)"
            )
        lines.append("")

    lines.append("## Missing-data accounting")
    lines.append("")
    missing_rows = []
    for key in sorted(missing):
        value = missing[key]
        if isinstance(value, (list, dict)):
            rendered = json.dumps(value, sort_keys=True)
        else:
            rendered = value
        missing_rows.append([f"`{key}`", rendered])
    lines.extend(_table(["field", "value"], missing_rows))
    lines.append("")

    lines.append("## Limitations")
    lines.append("")
    for item in doc["limitations"]:
        lines.append(f"- {item}")
    lines.append("")
    return "\n".join(lines)


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def write_atomic(path: Path, content: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    handle, temporary = tempfile.mkstemp(
        dir=str(path.parent), prefix=".marginal-cost-", suffix=".tmp"
    )
    try:
        with os.fdopen(handle, "w", encoding="utf-8", newline="") as stream:
            stream.write(content)
        os.replace(temporary, path)
    except BaseException:
        if os.path.exists(temporary):
            os.unlink(temporary)
        raise


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(
        description=__doc__,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument(
        "--root",
        default=str(ROOT_DEFAULT),
        help="repository root (default: the checkout containing this tool)",
    )
    parser.add_argument(
        "--out-json",
        default=None,
        help=f"output JSON path (default: <root>/{DEFAULT_JSON_REL})",
    )
    parser.add_argument(
        "--out-md",
        default=None,
        help=f"output Markdown path (default: <root>/{DEFAULT_MD_REL})",
    )
    parser.add_argument(
        "--check",
        action="store_true",
        help="verify the committed outputs match the derived metric; write nothing",
    )
    args = parser.parse_args(argv)

    root = Path(args.root).resolve()
    out_json = (
        Path(args.out_json).resolve()
        if args.out_json
        else root / DEFAULT_JSON_REL
    )
    out_md = (
        Path(args.out_md).resolve() if args.out_md else root / DEFAULT_MD_REL
    )
    try:
        document, markdown = build_metric(root)
    except MetricError as error:
        print(f"marginal_cost: {error}", file=sys.stderr)
        return 2
    json_text = json.dumps(document, indent=2, sort_keys=True, ensure_ascii=False) + "\n"
    summary = document["current_summary"]
    totals = summary["measured_sessions_total"]
    status_line = (
        "marginal_cost: "
        f"accepted={summary['accepted']}/{summary['coverage_rows']} "
        f"windows={len(document['windows'])} "
        f"measured_receipts={summary['receipts_with_measured_footer']} "
        f"measured_kernel_sessions={totals['kernel_sessions']} "
        f"measured_elapsed_s={totals['elapsed_s']} "
        f"construction_linked_rows={summary['accepted_rows_with_measured_construction_receipt']} "
        f"unmeasured_rows={summary['accepted_rows_without_measured_construction_receipt']} "
        f"construction_records={summary['accepted_rows_with_construction_record']}"
    )
    if args.check:
        problems = []
        for path, expected, kind in (
            (out_json, json_text, "json"),
            (out_md, markdown, "md"),
        ):
            if not path.is_file():
                problems.append(f"missing {kind} output: {display_path(path, root)}")
                continue
            actual = path.read_text(encoding="utf-8")
            if actual != expected:
                problems.append(f"drift in {kind} output: {display_path(path, root)}")
        if problems:
            for problem in problems:
                print(f"marginal_cost: {problem}", file=sys.stderr)
            return 1
        print(status_line)
        print(
            "marginal_cost: check=ok "
            f"json={display_path(out_json, root)} "
            f"md={display_path(out_md, root)}"
        )
        return 0

    write_atomic(out_json, json_text)
    write_atomic(out_md, markdown)
    print(status_line)
    print(
        f"marginal_cost: wrote {display_path(out_json, root)} "
        f"bytes={len(json_text.encode('utf-8'))}"
    )
    print(
        f"marginal_cost: wrote {display_path(out_md, root)} "
        f"bytes={len(markdown.encode('utf-8'))}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
