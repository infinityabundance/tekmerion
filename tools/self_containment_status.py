#!/usr/bin/env python3
"""Strict self-containment admission status for existing accepted rows.

This tool is a separate, fail-closed **strict admission dimension** over the
rows already admitted to the official coverage ledger.  It derives the status
of every ``official_accepted`` row in ``research/axis-a/coverage.csv`` from the
committed self-containment audit ``research/axis-a/answer-self-containment.json``
and the committed scanner allowlist:

* ``self_contained_accepted`` — every identifier resolves to the answer, the
  public query or the allowlist; ``strict_admission_eligible = true``;
* ``pending_repair_unbound`` — at least one unbound proof-local identifier;
  ``strict_admission_eligible = false`` and the row is listed as pending repair.

The official coverage ledger is **not** modified: its accepted count remains
279/898 and no coverage cell changes.  The strict dimension reports the headline
``246 self-contained accepted + 33 pending repair`` until the pending rows are
repaired.

The gate ``require_self_contained(row, ...)`` refuses pending-repair rows for
strict admission or authoritative evidence.  Existing admitted rows are not
exempt, and no code path marks an unbound row ``strict_admission_eligible``:
eligibility is derived only from a clean scanner status with zero unbound
identifiers, and the gate re-checks every field defensively.

Usage::

    python3 tools/self_containment_status.py            # print summary
    python3 tools/self_containment_status.py --write    # write JSON + Markdown
    python3 tools/self_containment_status.py --check    # verify committed reports
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import json
import sys
from pathlib import Path

ROOT_DEFAULT = Path(__file__).resolve().parent.parent

COVERAGE_REL = "research/axis-a/coverage.csv"
SCANNER_REPORT_REL = "research/axis-a/answer-self-containment.json"
ALLOWLIST_REL = "tools/answer_self_containment_allowlist.json"
REPORT_JSON_REL = "research/axis-a/self-containment-admission-status.json"
REPORT_MD_REL = "research/axis-a/self-containment-admission-status.md"
SCHEMA = "tekmerion.self-containment-admission-status.v1"
SCANNER_SCHEMA = "tekmerion.answer-self-containment.v1"

CLASS_SELF_CONTAINED = "self_contained_accepted"
CLASS_PENDING_REPAIR = "pending_repair_unbound"

EXPECTED_ACCEPTED_ROWS = 279
EXPECTED_SELF_CONTAINED = 246
EXPECTED_PENDING_REPAIR = 33


class StatusError(RuntimeError):
    """Input, schema or count disagreement; fail closed rather than guess."""


class StrictAdmissionRefused(RuntimeError):
    """A row was offered to strict admission without passing the gate."""


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def _is_hex64(value: object) -> bool:
    if not isinstance(value, str) or len(value) != 64:
        return False
    return all(ch in "0123456789abcdef" for ch in value.lower())


def _classify(status: str, unbound_names: list[str]) -> tuple[str, bool]:
    """Derive (classification, strict_admission_eligible) fail closed.

    Only a clean ``self_contained`` scanner status with zero unbound identifiers
    can be eligible.  Anything else is pending repair.
    """
    if status == "self_contained" and not unbound_names:
        return CLASS_SELF_CONTAINED, True
    if status == "unbound" and unbound_names:
        return CLASS_PENDING_REPAIR, False
    raise StatusError(
        f"inconsistent row: status={status!r} unbound={unbound_names!r}"
    )


def _unbound_names(row: dict, task: str) -> tuple[list[str], dict[str, int]]:
    items = row.get("unbound_identifiers")
    if not isinstance(items, list):
        raise StatusError(f"{task}: unbound_identifiers is not a list")
    names: list[str] = []
    occurrences: dict[str, int] = {}
    for item in items:
        if not isinstance(item, dict):
            raise StatusError(f"{task}: unbound identifier entry is not an object")
        name = item.get("name")
        if not isinstance(name, str) or not name:
            raise StatusError(f"{task}: unbound identifier entry has no name")
        occ = item.get("occurrences")
        if not isinstance(occ, int) or occ <= 0:
            raise StatusError(f"{task}: unbound identifier {name} has bad occurrences")
        if name in occurrences:
            raise StatusError(f"{task}: duplicate unbound identifier {name}")
        names.append(name)
        occurrences[name] = occ
    names.sort()
    recorded_count = row.get("unbound_count")
    if recorded_count is not None and recorded_count != len(names):
        raise StatusError(
            f"{task}: unbound_count={recorded_count} disagrees with {len(names)} entries"
        )
    return names, occurrences


def derive_status(root: Path) -> dict:
    """Derive the strict per-row status from committed inputs (fail closed)."""
    root = Path(root)
    coverage_path = root / COVERAGE_REL
    scanner_path = root / SCANNER_REPORT_REL
    allowlist_path = root / ALLOWLIST_REL
    for label, path in (
        ("coverage ledger", coverage_path),
        ("self-containment scanner report", scanner_path),
        ("scanner allowlist", allowlist_path),
    ):
        if not path.is_file():
            raise StatusError(f"{label} missing: {path.relative_to(root).as_posix()}")

    coverage_sha = sha256_file(coverage_path)
    scanner_sha = sha256_file(scanner_path)
    allowlist_sha = sha256_file(allowlist_path)

    with coverage_path.open(newline="", encoding="utf-8") as handle:
        coverage_rows = list(csv.DictReader(handle))
    total_rows = len(coverage_rows)
    accepted_tasks = [
        row["task"] for row in coverage_rows if row.get("status") == "official_accepted"
    ]
    if len(accepted_tasks) != len(set(accepted_tasks)):
        raise StatusError("duplicate official_accepted task in coverage ledger")
    if len(accepted_tasks) != EXPECTED_ACCEPTED_ROWS:
        raise StatusError(
            f"official_accepted rows = {len(accepted_tasks)}, "
            f"expected {EXPECTED_ACCEPTED_ROWS}"
        )

    try:
        scanner = json.loads(scanner_path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        raise StatusError(f"scanner report unreadable: {exc}") from exc
    if not isinstance(scanner, dict):
        raise StatusError("scanner report is not an object")
    if scanner.get("schema") != SCANNER_SCHEMA:
        raise StatusError(
            f"scanner report schema {scanner.get('schema')!r} != {SCANNER_SCHEMA!r}"
        )
    if scanner.get("coverage_sha256") != coverage_sha:
        raise StatusError(
            "scanner report coverage_sha256 disagrees with committed coverage.csv "
            "(regenerate answer-self-containment.json)"
        )
    if scanner.get("allowlist_sha256") != allowlist_sha:
        raise StatusError(
            "scanner report allowlist_sha256 disagrees with committed allowlist "
            "(regenerate answer-self-containment.json)"
        )
    scanner_rows = scanner.get("rows")
    if not isinstance(scanner_rows, list):
        raise StatusError("scanner report rows is not a list")

    rows_by_task: dict[str, dict] = {}
    for raw in scanner_rows:
        if not isinstance(raw, dict):
            raise StatusError("scanner row is not an object")
        task = raw.get("task")
        if not isinstance(task, str) or not task:
            raise StatusError("scanner row has no task")
        if task in rows_by_task:
            raise StatusError(f"duplicate scanner row for task {task}")
        rows_by_task[task] = raw
    missing = sorted(set(accepted_tasks) - set(rows_by_task))
    extra = sorted(set(rows_by_task) - set(accepted_tasks))
    if missing:
        raise StatusError(
            "accepted rows missing from scanner report: " + ", ".join(missing[:10])
        )
    if extra:
        raise StatusError(
            "scanner report has non-accepted rows: " + ", ".join(extra[:10])
        )

    status_rows: list[dict] = []
    name_rows: dict[str, int] = {}
    name_occ: dict[str, int] = {}
    total_occurrences = 0
    self_count = 0
    pending_count = 0
    for task in sorted(accepted_tasks):
        raw = rows_by_task[task]
        status = raw.get("status")
        if status not in ("self_contained", "unbound"):
            raise StatusError(f"{task}: unclassified scanner status {status!r}")
        names, occurrences = _unbound_names(raw, task)
        classification, eligible = _classify(status, names)
        if eligible:
            self_count += 1
        else:
            pending_count += 1
        for name, occ in occurrences.items():
            name_rows[name] = name_rows.get(name, 0) + 1
            name_occ[name] = name_occ.get(name, 0) + occ
            total_occurrences += occ
        answer_sha = raw.get("answer_sha256")
        if not _is_hex64(answer_sha):
            raise StatusError(f"{task}: missing or malformed answer_sha256")
        status_rows.append(
            {
                "task": task,
                "status": status,
                "classification": classification,
                "strict_admission_eligible": eligible,
                "pending_repair": not eligible,
                "unbound_identifiers": names,
                "unbound_count": len(names),
                "answer_sha256": answer_sha,
                "answer_path": raw.get("answer_path"),
                "query_path": raw.get("query_path"),
            }
        )

    if self_count != EXPECTED_SELF_CONTAINED:
        raise StatusError(
            f"self_contained_accepted = {self_count}, "
            f"expected {EXPECTED_SELF_CONTAINED}"
        )
    if pending_count != EXPECTED_PENDING_REPAIR:
        raise StatusError(
            f"pending_repair_unbound = {pending_count}, "
            f"expected {EXPECTED_PENDING_REPAIR}"
        )

    # Cross-check the scanner's own summary against the rows we just derived.
    scanner_summary = scanner.get("summary")
    if not isinstance(scanner_summary, dict):
        raise StatusError("scanner report summary is not an object")
    expected_summary = {
        "accepted_rows": len(accepted_tasks),
        "scanned_rows": len(status_rows),
        "self_contained_rows": self_count,
        "unbound_rows": pending_count,
        "distinct_unbound_identifiers": len(name_rows),
        "unbound_identifier_occurrences": total_occurrences,
    }
    for key, expected in expected_summary.items():
        if scanner_summary.get(key) != expected:
            raise StatusError(
                f"scanner summary {key}={scanner_summary.get(key)!r}, "
                f"derived {expected}"
            )
    expected_names = {
        name: {"rows": name_rows[name], "occurrences": name_occ[name]}
        for name in sorted(name_rows)
    }
    if scanner_summary.get("unbound_names") != expected_names:
        raise StatusError("scanner summary unbound_names disagrees with derived rows")

    pending_tasks = [
        row["task"] for row in status_rows if not row["strict_admission_eligible"]
    ]
    strict_headline = (
        f"{self_count} self-contained accepted + {pending_count} pending repair"
    )
    summary = {
        "official_accepted_rows": len(accepted_tasks),
        "self_contained_accepted": self_count,
        "pending_repair_unbound": pending_count,
        "strict_admission_eligible_rows": self_count,
        "strict_admission_ineligible_rows": pending_count,
        "distinct_unbound_identifiers": len(name_rows),
        "unbound_identifier_occurrences": total_occurrences,
        "unbound_names": expected_names,
        "pending_repair_tasks": pending_tasks,
        "official_coverage": {
            "official_accepted_rows": len(accepted_tasks),
            "total_rows": total_rows,
            "headline": f"{len(accepted_tasks)}/{total_rows}",
        },
        "strict_headline": strict_headline,
    }
    return {
        "schema": SCHEMA,
        "dimension": "strict_self_containment_admission",
        "separate_from_official_coverage": True,
        "coverage_mutated": False,
        "note": (
            "Separate strict admission dimension. The official coverage ledger "
            "remains 279/898 and no coverage cell is modified by this report."
        ),
        "coverage_path": COVERAGE_REL,
        "coverage_sha256": coverage_sha,
        "scanner_report_path": SCANNER_REPORT_REL,
        "scanner_report_sha256": scanner_sha,
        "allowlist_path": ALLOWLIST_REL,
        "allowlist_sha256": allowlist_sha,
        "expected_classes": {
            CLASS_SELF_CONTAINED: EXPECTED_SELF_CONTAINED,
            CLASS_PENDING_REPAIR: EXPECTED_PENDING_REPAIR,
            "official_accepted_rows": EXPECTED_ACCEPTED_ROWS,
        },
        "summary": summary,
        "rows": status_rows,
    }


def render_json(report: dict) -> str:
    return json.dumps(report, indent=1, sort_keys=True) + "\n"


def render_markdown(report: dict) -> str:
    s = report["summary"]
    lines = [
        "# Strict self-containment admission status (T11.119.4)",
        "",
        "Generated by `tools/self_containment_status.py` from the committed",
        "`research/axis-a/coverage.csv` (`status = official_accepted` rows) and the",
        "committed `research/axis-a/answer-self-containment.json` scanner report.",
        "This is a separate strict admission dimension from official coverage: the",
        f"official ledger remains **{s['official_coverage']['headline']}** and no",
        "coverage cell is modified.",
        "",
        f"- schema: `{report['schema']}`",
        f"- coverage: `{report['coverage_path']}` (`{report['coverage_sha256']}`)",
        f"- scanner report: `{report['scanner_report_path']}` (`{report['scanner_report_sha256']}`)",
        f"- allowlist: `{report['allowlist_path']}` (`{report['allowlist_sha256']}`)",
        f"- official accepted rows: **{s['official_accepted_rows']}**",
        f"- self-contained accepted: **{s['self_contained_accepted']}**",
        f"- pending repair (unbound): **{s['pending_repair_unbound']}**",
        f"- strict admission eligible: **{s['strict_admission_eligible_rows']}**",
        f"- strict admission ineligible (pending repair): **{s['strict_admission_ineligible_rows']}**",
        f"- distinct unbound identifiers: **{s['distinct_unbound_identifiers']}**",
        f"- unbound identifier occurrences: **{s['unbound_identifier_occurrences']}**",
        f"- strict headline: **{s['strict_headline']}**",
        "",
        "## Unbound identifiers (pending repair)",
        "",
        "| identifier | rows | occurrences |",
        "|---|---:|---:|",
    ]
    for name, info in sorted(s["unbound_names"].items()):
        lines.append(f"| `{name}` | {info['rows']} | {info['occurrences']} |")
    lines += [
        "",
        "## Per-row strict status",
        "",
        "| task | status | classification | strict_admission_eligible | pending_repair | unbound identifiers | answer sha256 |",
        "|---|---|---|---|---|---|---|",
    ]
    for row in report["rows"]:
        names = ", ".join(f"`{u}`" for u in row["unbound_identifiers"]) or "—"
        lines.append(
            f"| `{row['task']}` | {row['status']} | {row['classification']} | "
            f"{str(row['strict_admission_eligible']).lower()} | "
            f"{str(row['pending_repair']).lower()} | {names} | `{row['answer_sha256']}` |"
        )
    lines += [
        "",
        "## Gate and limits",
        "",
        "- Gate: `require_self_contained(row, ...)` refuses pending-repair rows for",
        "  strict admission or authoritative evidence. It re-checks status,",
        "  classification, eligibility, pending flag and unbound identifiers.",
        "- Existing admitted rows are not exempt from the gate.",
        "- An unbound row cannot be marked `strict_admission_eligible = true`:",
        "  eligibility is derived only from a clean `self_contained` status with",
        "  zero unbound identifiers.",
        "- Rows classified `pending_repair_unbound` remain `official_accepted` in",
        "  the official ledger pending repair/removal review; no coverage cell is",
        "  edited here.",
        "- Derived from committed scanner/coverage inputs only; no proof file, no",
        "  `.bench` file and no network access is used.",
        "",
    ]
    return "\n".join(lines)


def load_status_report(root: Path | str = ROOT_DEFAULT) -> dict:
    """Load the committed strict status report, failing closed on bad shape."""
    root = Path(root)
    path = root / REPORT_JSON_REL
    try:
        report = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        raise StatusError(f"strict status report unavailable: {exc}") from exc
    if not isinstance(report, dict) or report.get("schema") != SCHEMA:
        raise StatusError("strict status report schema mismatch")
    rows = report.get("rows")
    if not isinstance(rows, list) or not rows:
        raise StatusError("strict status report has no rows")
    return report


def is_strict_admission_eligible(row: object) -> bool:
    """An independent, defensive re-check of strict eligibility.

    An unbound or pending-repair row can never pass, even if a caller forges
    ``strict_admission_eligible`` on it.
    """
    if not isinstance(row, dict):
        return False
    unbound = row.get("unbound_identifiers")
    if not isinstance(unbound, list) or unbound:
        return False
    try:
        unbound_count = int(row.get("unbound_count", -1))
    except (TypeError, ValueError):
        return False
    return (
        row.get("status") == "self_contained"
        and row.get("classification") == CLASS_SELF_CONTAINED
        and row.get("strict_admission_eligible") is True
        and row.get("pending_repair") is False
        and unbound_count == 0
    )


def require_self_contained(
    row: object, *, purpose: str = "strict admission or authoritative evidence"
) -> dict:
    """Fail-closed strict gate for one status row (existing rows included)."""
    if not is_strict_admission_eligible(row):
        if not isinstance(row, dict):
            raise StrictAdmissionRefused(
                f"strict-self-containment-refused:row-not-object:purpose={purpose}"
            )
        task = row.get("task", "?")
        names = row.get("unbound_identifiers")
        if not isinstance(names, list):
            names = []
        raise StrictAdmissionRefused(
            "strict-self-containment-refused:"
            f"task={task}:classification={row.get('classification')!r}:"
            f"status={row.get('status')!r}:unbound={','.join(map(str, names)) or '-'}:"
            f"purpose={purpose}"
        )
    return row


def strict_gate_problem(task: str, root: Path | str = ROOT_DEFAULT) -> str:
    """Refusal string for a pending-repair existing accepted task, else ``""``.

    Unknown tasks are not constrained here (the live byte scanner governs new
    admission). A missing or malformed committed report is a refusal.
    """
    try:
        report = load_status_report(root)
    except StatusError as exc:
        return f"self_containment:status-report-unavailable:{exc}"
    rows = {
        row.get("task"): row
        for row in report.get("rows", [])
        if isinstance(row, dict)
    }
    if task not in rows:
        return ""
    try:
        require_self_contained(
            rows[task], purpose=f"existing-row strict admission of {task}"
        )
    except StrictAdmissionRefused as exc:
        return f"self_containment:strict-status-refused:{task}:{exc}"
    return ""


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", default=str(ROOT_DEFAULT))
    parser.add_argument("--write", action="store_true", help="write JSON and Markdown report")
    parser.add_argument("--check", action="store_true", help="verify committed report freshness")
    parser.add_argument("--json", default=REPORT_JSON_REL)
    parser.add_argument("--md", default=REPORT_MD_REL)
    args = parser.parse_args(argv)
    root = Path(args.root).resolve()
    try:
        report = derive_status(root)
    except StatusError as exc:
        print(f"self_containment_status: REFUSED: {exc}", file=sys.stderr)
        return 2
    json_text = render_json(report)
    md_text = render_markdown(report)
    json_path = root / args.json
    md_path = root / args.md
    s = report["summary"]

    if args.write:
        json_path.write_text(json_text, encoding="utf-8")
        md_path.write_text(md_text, encoding="utf-8")
        print(
            f"self_containment_status: wrote {args.json} ({len(json_text.encode('utf-8'))} bytes), "
            f"{args.md} ({len(md_text.encode('utf-8'))} bytes); "
            f"official_accepted={s['official_accepted_rows']} "
            f"self_contained_accepted={s['self_contained_accepted']} "
            f"pending_repair_unbound={s['pending_repair_unbound']} "
            f"strict_headline='{s['strict_headline']}'"
        )
        return 0

    if args.check:
        drift = []
        if not json_path.is_file() or json_path.read_text(encoding="utf-8") != json_text:
            drift.append(args.json)
        if not md_path.is_file() or md_path.read_text(encoding="utf-8") != md_text:
            drift.append(args.md)
        if drift:
            print(
                "self_containment_status: DRIFT: " + ", ".join(drift),
                file=sys.stderr,
            )
            return 1
        print(
            f"self_containment_status: OK official_accepted={s['official_accepted_rows']} "
            f"self_contained_accepted={s['self_contained_accepted']} "
            f"pending_repair_unbound={s['pending_repair_unbound']} "
            f"strict_headline='{s['strict_headline']}'"
        )
        return 0

    print(
        f"self_containment_status: official_accepted={s['official_accepted_rows']} "
        f"self_contained_accepted={s['self_contained_accepted']} "
        f"pending_repair_unbound={s['pending_repair_unbound']} "
        f"distinct_unbound_identifiers={s['distinct_unbound_identifiers']} "
        f"unbound_identifier_occurrences={s['unbound_identifier_occurrences']} "
        f"strict_headline='{s['strict_headline']}'"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
