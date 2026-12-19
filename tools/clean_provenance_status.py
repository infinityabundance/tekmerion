#!/usr/bin/env python3
"""Third headline: post-lock clean-provenance self-contained accepted rows.

This tool derives a separate, fail-closed status report over the
``official_accepted`` rows in ``research/axis-a/coverage.csv``.  It reads:

* the classified row view ``research/axis-a/template-provenance-rows.json``
  (origin exposure, construction receipt commit/date, lock relation);
* the template map ``research/axis-a/template-provenance.json`` (template tag
  exposure classes and human-proof provenance);
* the committed scanner report ``research/axis-a/answer-self-containment.json``.

The third headline counts a row only when **all** of the following hold:

1. it is ``official_accepted`` in the coverage ledger (279 rows);
2. its construction receipt was introduced strictly after the decision-0002
   lock commit timestamp (``2026-12-16T10:42:19Z``, commit
   ``84b59dba7e3a9e0da6092d7e91d288789f340dd4``);
3. its origin exposure is clean post-lock construction: summary and every
   origin/template class are exactly ``post-lock-no-human-proof-recorded``, no
   ``consulted-proof-derived`` / ``mixed`` / ``pre-lock-*`` /
   ``unknown-needs-review`` class appears, every matched template records
   ``human_proof_consulted`` beginning with ``no``, and the row construction
   exposure is ``candidate-clean`` (never ``development-exposed``/``unknown``);
4. its answer is strictly self-contained: scanner status
   ``self_contained``, ``strict_admission_eligible = true`` and zero unbound
   identifiers.

This headline is **separate** from the 279/898 historical accepted rows, the
246 strict self-contained accepted rows (+33 pending repair), and any
independent-construction claim.  No coverage, admission or answer ledger is
modified.  It is published as the goal metric to grow.

Usage::

    python3 tools/clean_provenance_status.py            # print summary
    python3 tools/clean_provenance_status.py --write    # write JSON + Markdown
    python3 tools/clean_provenance_status.py --check    # verify committed reports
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
ROWS_REL = "research/axis-a/template-provenance-rows.json"
MAP_REL = "research/axis-a/template-provenance.json"
SCANNER_REPORT_REL = "research/axis-a/answer-self-containment.json"
STRICT_STATUS_REL = "research/axis-a/self-containment-admission-status.json"
REPORT_JSON_REL = "research/axis-a/clean-provenance-status.json"
REPORT_MD_REL = "research/axis-a/clean-provenance-status.md"

SCHEMA = "tekmerion.clean-provenance-status.v1"
ROWS_SCHEMA = "tekmerion.template-provenance-rows.v1"
MAP_SCHEMA = "tekmerion.template-provenance.v1"
SCANNER_SCHEMA = "tekmerion.answer-self-containment.v1"
STRICT_SCHEMA = "tekmerion.self-containment-admission-status.v1"

CLEAN_EXPOSURE = "post-lock-no-human-proof-recorded"
RULE_ID = "post-lock-clean-provenance-self-contained-accepted"
RULE_DEFINITION = (
    "A row counts for the third headline iff it is official_accepted in "
    "research/axis-a/coverage.csv; its committed construction-receipt commit "
    "is strictly after the decision-0002 lock commit timestamp "
    "(2026-12-16T10:42:19Z, commit 84b59dba7e3a9e0da6092d7e91d288789f340dd4); "
    "its origin exposure summary and every origin/template exposure class are "
    "exactly post-lock-no-human-proof-recorded (no consulted-proof-derived, "
    "mixed, pre-lock-* or unknown-needs-review class; every matched template "
    "records human_proof_consulted beginning with 'no'); any committed "
    "construction record must record human_proof_consulted beginning with 'no' "
    "and must not be unknown (a reserve-spent/public-diagnostic "
    "development-exposed label with human_proof_consulted=no is recorded as a "
    "caveat, not treated as human-proof consultation); and its answer is "
    "strictly self-contained (scanner status self_contained, "
    "strict_admission_eligible=true, zero unbound identifiers). Post-lock rows "
    "with consulted/mixed/unknown provenance or unbound answers are excluded."
)
HEADLINE_PREFIX = "post-lock clean-provenance self-contained accepted"


class StatusError(RuntimeError):
    """Input, schema or count disagreement; fail closed rather than guess."""


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def load_json(path: Path) -> dict:
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        raise StatusError(f"cannot read {path}: {exc}") from exc
    if not isinstance(data, dict):
        raise StatusError(f"{path}: expected a JSON object")
    return data


def load_csv(path: Path) -> list[dict[str, str]]:
    try:
        with path.open(newline="", encoding="utf-8") as handle:
            return list(csv.DictReader(handle))
    except OSError as exc:
        raise StatusError(f"cannot read {path}: {exc}") from exc


def _clean_row_reasons(
    row: dict,
    tags_by_id: dict[str, dict],
    scanner_by_task: dict[str, dict],
    construction_record: dict | None,
) -> list[str]:
    reasons: list[str] = []
    summary = row.get("template_origin_exposure_summary")
    classes = row.get("template_origin_exposure_classes") or []
    if summary != CLEAN_EXPOSURE:
        reasons.append(
            f"origin exposure summary is {summary!r}, not {CLEAN_EXPOSURE!r}"
        )
    if classes != [CLEAN_EXPOSURE]:
        reasons.append(
            f"origin exposure classes are {classes!r}, not exclusively {CLEAN_EXPOSURE!r}"
        )
    if "consulted-proof-derived" in classes:
        reasons.append("provenance includes consulted-proof-derived")
    if "mixed" in classes:
        reasons.append("provenance is mixed (includes a non-clean origin)")
    for cls in classes:
        if cls.startswith("pre-lock") or cls == "unknown-needs-review":
            reasons.append(f"provenance includes non-clean class {cls}")
    if row.get("template_origin_legacy_exposure_class") != "candidate-clean":
        reasons.append(
            "origin legacy exposure is "
            f"{row.get('template_origin_legacy_exposure_class')!r}, not 'candidate-clean'"
        )
    if row.get("row_construction_exposure_class") == "unknown":
        reasons.append("row construction exposure is 'unknown' (not clean)")
    if isinstance(construction_record, dict):
        exposure = construction_record.get("exposure") or {}
        human = str(exposure.get("human_proof_consulted") or "")
        if not human.lower().startswith("no"):
            reasons.append(
                "construction record human_proof_consulted is "
                f"{human!r}, not 'no...'"
            )
        if exposure.get("exposure_class") == "unknown":
            reasons.append("construction record exposure_class is 'unknown' (not clean)")
        if (
            exposure.get("exposure_class") == "development-exposed"
            and not human.lower().startswith("no")
        ):
            reasons.append(
                "construction record is development-exposed without a recorded "
                "no-human-proof finding"
            )
    oc = row.get("origin_classification")
    if isinstance(oc, dict):
        if oc.get("status") != "classified":
            reasons.append(f"origin classification status is {oc.get('status')!r}")
        if oc.get("exposure_class") != CLEAN_EXPOSURE:
            reasons.append(
                f"origin_classification exposure is {oc.get('exposure_class')!r}"
            )
        human = str(oc.get("human_proof_consulted") or "")
        if not human.lower().startswith("no"):
            reasons.append(
                f"origin_classification human_proof_consulted is {human!r}, not 'no...'"
            )
    for tag in row.get("template_tags") or []:
        tid = tag.get("id")
        entry = tags_by_id.get(str(tid))
        if entry is None:
            reasons.append(f"template tag {tid!r} is missing from the template map")
            continue
        if entry.get("exposure_class") != CLEAN_EXPOSURE:
            reasons.append(
                f"template {tid} exposure is {entry.get('exposure_class')!r}, "
                f"not {CLEAN_EXPOSURE!r}"
            )
        human = str(entry.get("human_proof_consulted") or "")
        if not human.lower().startswith("no"):
            reasons.append(
                f"template {tid} human_proof_consulted is {human!r}, not 'no...'"
            )
        if entry.get("legacy_exposure_class") != "candidate-clean":
            reasons.append(
                f"template {tid} legacy exposure is {entry.get('legacy_exposure_class')!r}"
            )
    status = row.get("self_contained_status")
    eligible = row.get("strict_admission_eligible")
    unbound = row.get("unbound_identifiers") or []
    if status != "self_contained":
        reasons.append(f"self_contained_status is {status!r}, not 'self_contained'")
    if eligible is not True:
        reasons.append(f"strict_admission_eligible is {eligible!r}, not True")
    if unbound:
        reasons.append(f"unbound identifiers: {unbound!r}")
    scan = scanner_by_task.get(str(row.get("task")))
    if scan is None:
        reasons.append("task is missing from answer-self-containment.json")
    else:
        if scan.get("status") != "self_contained":
            reasons.append(
                f"scanner status is {scan.get('status')!r}, not 'self_contained'"
            )
        if scan.get("unbound_identifiers"):
            reasons.append(
                f"scanner reports unbound identifiers: "
                f"{[u.get('name') for u in scan.get('unbound_identifiers') or []]!r}"
            )
    return reasons


def derive_status(root: Path) -> dict:
    root = Path(root)
    coverage = load_csv(root / COVERAGE_REL)
    rows_doc = load_json(root / ROWS_REL)
    map_doc = load_json(root / MAP_REL)
    scanner_doc = load_json(root / SCANNER_REPORT_REL)
    strict_doc = load_json(root / STRICT_STATUS_REL)

    if rows_doc.get("schema") != ROWS_SCHEMA:
        raise StatusError("template-provenance-rows.json schema mismatch")
    if map_doc.get("schema") != MAP_SCHEMA:
        raise StatusError("template-provenance.json schema mismatch")
    if scanner_doc.get("schema") != SCANNER_SCHEMA:
        raise StatusError("answer-self-containment.json schema mismatch")
    if strict_doc.get("schema") != STRICT_SCHEMA:
        raise StatusError("self-containment-admission-status.json schema mismatch")

    accepted = [r for r in coverage if (r.get("status") or "").strip() == "official_accepted"]
    accepted_tasks = sorted(str(r.get("task") or "").strip() for r in accepted)
    rows = rows_doc.get("rows")
    if not isinstance(rows, list):
        raise StatusError("template-provenance-rows.json has no rows list")
    row_tasks = sorted(str(r.get("task") or "") for r in rows)
    if row_tasks != accepted_tasks:
        raise StatusError(
            "template-provenance row tasks disagree with official_accepted coverage rows"
        )
    scanner_rows = scanner_doc.get("rows")
    if not isinstance(scanner_rows, list):
        raise StatusError("answer-self-containment.json has no rows list")
    scanner_by_task = {
        str(r.get("task")): r for r in scanner_rows if isinstance(r, dict) and r.get("task")
    }
    if sorted(scanner_by_task) != accepted_tasks:
        raise StatusError(
            "answer-self-containment rows disagree with official_accepted coverage rows"
        )
    strict_rows = strict_doc.get("rows")
    if not isinstance(strict_rows, list) or len(strict_rows) != len(accepted):
        raise StatusError("self-containment-admission-status rows disagree with accepted rows")
    construction_records: dict[str, dict | None] = {}
    for row in rows:
        rel = row.get("construction_record")
        if not rel:
            construction_records[str(row.get("task"))] = None
            continue
        rec_path = root / str(rel)
        construction_records[str(row.get("task"))] = (
            load_json(rec_path) if rec_path.is_file() else None
        )
        if rec_path.is_file() and construction_records[str(row.get("task"))] is None:
            raise StatusError(f"construction record unreadable: {rel}")

    lock_raw = (rows_doc.get("scope") or {}).get("lock")
    if not isinstance(lock_raw, dict):
        raise StatusError("template-provenance-rows.json is missing lock metadata")
    if (
        lock_raw.get("history_status") != "determined"
        or lock_raw.get("timestamp") == "unknown"
        or lock_raw.get("commit") == "unknown"
    ):
        raise StatusError("lock metadata is not determined")
    lock = {
        "decision_record": lock_raw.get("decision_record"),
        "commit": lock_raw.get("commit"),
        "timestamp": lock_raw.get("timestamp"),
        "date": lock_raw.get("date"),
        "subject": lock_raw.get("subject"),
        "rule": lock_raw.get("rule"),
    }
    if not (root / str(lock["decision_record"])).is_file():
        raise StatusError(f"lock decision record missing: {lock['decision_record']}")

    tags_by_id: dict[str, dict] = {}
    for item in map_doc.get("templates") or []:
        if isinstance(item, dict) and item.get("id"):
            tags_by_id[str(item["id"])] = item
    for item in map_doc.get("related_lemma_sources") or []:
        if isinstance(item, dict) and item.get("id"):
            tags_by_id[str(item["id"])] = item

    post_lock_rows = []
    included_rows = []
    excluded_post_lock_rows = []
    calendar_rows = []
    calendar_included = []
    calendar_excluded = []

    for row in sorted(rows, key=lambda r: str(r.get("task") or "")):
        task = str(row.get("task") or "")
        lock_rel = row.get("construction_lock_relation")
        crec = construction_records.get(task)
        reasons = _clean_row_reasons(row, tags_by_id, scanner_by_task, crec)
        crev_exposure = (crec.get("exposure") or {}) if isinstance(crec, dict) else {}
        base = {
            "task": task,
            "arch": row.get("arch"),
            "construction_receipt": row.get("construction_receipt"),
            "construction_receipt_commit": row.get("construction_receipt_commit"),
            "construction_receipt_timestamp": row.get("construction_receipt_timestamp"),
            "construction_receipt_date": row.get("construction_receipt_date"),
            "construction_lock_relation": lock_rel,
            "origin_exposure_summary": row.get("template_origin_exposure_summary"),
            "origin_exposure_classes": row.get("template_origin_exposure_classes"),
            "row_construction_exposure_class": row.get("row_construction_exposure_class"),
            "construction_record": row.get("construction_record"),
            "construction_record_exposure_class": crev_exposure.get("exposure_class"),
            "construction_record_human_proof_consulted": crev_exposure.get(
                "human_proof_consulted"
            ),
            "template_ids": row.get("template_ids"),
            "self_contained_status": row.get("self_contained_status"),
            "strict_admission_eligible": row.get("strict_admission_eligible"),
            "answer_sha256": row.get("answer_sha256"),
        }
        if lock_rel == "post-lock":
            post_lock_rows.append(base)
            if reasons:
                excluded_post_lock_rows.append({**base, "exclusion_reasons": reasons})
            else:
                included_rows.append(base)
        if row.get("construction_receipt_date") == lock["date"]:
            calendar_rows.append(base)
            if reasons:
                calendar_excluded.append({**base, "exclusion_reasons": reasons})
            else:
                calendar_included.append(base)

    included_tasks = [r["task"] for r in included_rows]
    headline = f"{len(included_rows)} {HEADLINE_PREFIX} row(s) ({', '.join(included_tasks) or 'none'})"
    summary = strict_doc.get("summary") or {}
    strict_self = summary.get("self_contained_accepted")
    strict_pending = summary.get("pending_repair_unbound")
    if not isinstance(strict_self, int) or not isinstance(strict_pending, int):
        raise StatusError("self-containment-admission-status summary is malformed")
    if strict_self + strict_pending != len(accepted):
        raise StatusError(
            "self-containment-admission-status counts disagree with accepted rows"
        )

    counts = {
        "official_accepted_rows": len(accepted),
        "strict_self_contained_accepted": strict_self,
        "strict_pending_repair": strict_pending,
        "post_lock_rows_exact_boundary": len(post_lock_rows),
        "included_rows": len(included_rows),
        "excluded_post_lock_rows": len(excluded_post_lock_rows),
        "calendar_day_post_lock_rows": len(calendar_rows),
        "calendar_day_included_rows": len(calendar_included),
        "calendar_day_excluded_rows": len(calendar_excluded),
        "unmatched_rows_classified": (
            rows_doc.get("counts") or {}
        ).get("rows_by_origin_resolution", {}).get(
            "classified-from-construction-receipt", 0
        ),
        "unmatched_rows_unresolved": (
            rows_doc.get("counts") or {}
        ).get("rows_by_origin_resolution", {}).get("unresolved", 0),
    }

    source_rels = [
        COVERAGE_REL,
        ROWS_REL,
        MAP_REL,
        SCANNER_REPORT_REL,
        STRICT_STATUS_REL,
        str(lock["decision_record"]),
    ]
    for rel in sorted({str(r.get("construction_record")) for r in rows if r.get("construction_record")}):
        if (root / rel).is_file():
            source_rels.append(rel)
    sources = [
        {"path": rel, "sha256": sha256_file(root / rel)}
        for rel in source_rels
    ]

    return {
        "schema": SCHEMA,
        "generated_by": "tools/clean_provenance_status.py",
        "scope": (
            "Separate third headline over the 279 official_accepted rows. It counts "
            "only rows built after the decision-0002 lock with clean post-lock "
            "provenance and a strictly self-contained answer. It is separate from "
            "the 279/898 historical accepted ledger, the 246 strict self-contained "
            "accepted (+33 pending repair) status, and any independent-construction "
            "claim (none is made). No coverage/admission/answer ledger is modified."
        ),
        "separate_from_official_coverage": True,
        "separate_from_strict_self_containment": True,
        "independently_constructed_claim": False,
        "goal_metric": True,
        "coverage_mutated": False,
        "lock": lock,
        "rule": {
            "id": RULE_ID,
            "definition": RULE_DEFINITION,
            "clean_exposure_class": CLEAN_EXPOSURE,
            "required_self_contained_status": "self_contained",
            "required_strict_admission_eligible": True,
            "excluded_provenance_classes": [
                "consulted-proof-derived",
                "mixed",
                "pre-lock-unknown",
                "pre-lock-local-source",
                "unknown-needs-review",
            ],
        },
        "counts": counts,
        "headline": headline,
        "third_headline": {
            "name": "Post-lock clean-provenance self-contained accepted",
            "count": len(included_rows),
            "tasks": included_tasks,
            "goal_metric_to_grow": True,
            "separate_from": {
                "historical_accepted": f"{len(accepted)}/{len(coverage)} accepted",
                "strict_self_containment": (
                    f"{strict_self} self-contained accepted + {strict_pending} pending repair"
                ),
                "independent_construction": "yes 0 (not claimed)",
            },
        },
        "included_rows": included_rows,
        "excluded_post_lock_rows": excluded_post_lock_rows,
        "lock_boundary_sensitivity": {
            "note": (
                "The primary boundary is the exact decision-0002 commit timestamp "
                f"({lock['timestamp']}). If the boundary were instead the calendar "
                f"date {lock['date']} (>=00:00Z), the same included row remains and "
                "the two pre-timestamp consulted-proof-derived rows on that date are "
                "still excluded (consulted provenance)."
            ),
            "calendar_date": lock["date"],
            "post_lock_rows": len(calendar_rows),
            "included_rows": len(calendar_included),
            "excluded_rows": len(calendar_excluded),
            "calendar_included_tasks": [r["task"] for r in calendar_included],
            "calendar_excluded": calendar_excluded,
        },
        "sources": sources,
    }


def render_json(doc: dict) -> str:
    return json.dumps(doc, indent=2, sort_keys=True, ensure_ascii=False) + "\n"


def render_md(doc: dict) -> str:
    lines = []
    lines.append("# Post-lock clean-provenance self-contained headline (T11.120.5)")
    lines.append("")
    lines.append(
        "Deterministic output of `tools/clean_provenance_status.py --write`; do not hand-edit."
    )
    lines.append("")
    lines.append(
        "This is a **separate third headline** over the 279 official accepted rows. It is "
        "not the 279/898 historical accepted count, not the 246 strict self-contained "
        "accepted (+33 pending repair) status, and not an independent-construction claim."
    )
    lines.append("")
    lines.append(f"- headline: **{doc['headline']}**")
    lines.append(f"- rule id: `{doc['rule']['id']}`")
    lines.append("- rule: " + doc["rule"]["definition"])
    lines.append(f"- lock decision: `{doc['lock']['decision_record']}` commit `{doc['lock']['commit']}` ({doc['lock']['timestamp']})")
    lines.append(f"- locked rule: {doc['lock']['rule']}")
    lines.append("")
    c = doc["counts"]
    lines.append("## Counts")
    lines.append("")
    lines.append(f"- official accepted rows: **{c['official_accepted_rows']}**")
    lines.append(f"- strict self-contained accepted: **{c['strict_self_contained_accepted']}**")
    lines.append(f"- strict pending repair: **{c['strict_pending_repair']}**")
    lines.append(f"- post-lock rows (exact commit boundary): **{c['post_lock_rows_exact_boundary']}**")
    lines.append(f"- included third-headline rows: **{c['included_rows']}**")
    lines.append(f"- excluded post-lock rows: **{c['excluded_post_lock_rows']}**")
    lines.append(
        f"- calendar-day sensitivity ({doc['lock_boundary_sensitivity']['calendar_date']}): "
        f"post-lock rows **{c['calendar_day_post_lock_rows']}**, included "
        f"**{c['calendar_day_included_rows']}**, excluded **{c['calendar_day_excluded_rows']}**"
    )
    lines.append(
        f"- classified unmatched rows from template provenance: "
        f"**{c['unmatched_rows_classified']}** (unresolved **{c['unmatched_rows_unresolved']}**)"
    )
    lines.append("")
    lines.append("## Included rows (goal metric to grow)")
    lines.append("")
    lines.append(
        "| task | arch | construction receipt | build date | origin exposure | row construction exposure | construction record exposure / human proof | self-contained | answer sha256 |"
    )
    lines.append("|---|---|---|---|---|---|---|---|---|")
    for row in doc["included_rows"]:
        crev = (
            f"`{row.get('construction_record_exposure_class')}` / "
            f"`{row.get('construction_record_human_proof_consulted')}`"
            if row.get("construction_record")
            else "—"
        )
        lines.append(
            f"| `{row['task']}` | {row['arch']} | `{row['construction_receipt']}` | "
            f"{row['construction_receipt_date']} | `{row['origin_exposure_summary']}` | "
            f"`{row['row_construction_exposure_class']}` | {crev} | "
            f"`{row['self_contained_status']}` | `{row['answer_sha256']}` |"
        )
    lines.append("")
    lines.append("## Excluded post-lock rows")
    lines.append("")
    lines.append("| task | origin exposure | construction exposure | self-contained | exclusion reasons |")
    lines.append("|---|---|---|---|---|")
    for row in doc["excluded_post_lock_rows"]:
        lines.append(
            f"| `{row['task']}` | `{row['origin_exposure_summary']}` | "
            f"`{row['row_construction_exposure_class']}` | `{row['self_contained_status']}` | "
            + "; ".join(row["exclusion_reasons"]).replace("|", "\\|")
            + " |"
        )
    lines.append("")
    lines.append("## Lock-boundary sensitivity")
    lines.append("")
    lines.append(doc["lock_boundary_sensitivity"]["note"])
    lines.append("")
    lines.append("Calendar-date excluded rows:")
    lines.append("")
    lines.append("| task | origin exposure | exclusion reasons |")
    lines.append("|---|---|---|")
    for row in doc["lock_boundary_sensitivity"]["calendar_excluded"]:
        lines.append(
            f"| `{row['task']}` | `{row['origin_exposure_summary']}` | "
            + "; ".join(row["exclusion_reasons"]).replace("|", "\\|")
            + " |"
        )
    lines.append("")
    lines.append("## Sources")
    lines.append("")
    for src in doc["sources"]:
        lines.append(f"- `{src['path']}` (`{src['sha256']}`)")
    lines.append("")
    return "\n".join(lines) + "\n"


def _write_text(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", default=str(ROOT_DEFAULT))
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--write", action="store_true", help="write JSON + Markdown reports")
    group.add_argument("--check", action="store_true", help="verify committed reports")
    args = parser.parse_args(argv)
    root = Path(args.root).resolve()
    try:
        doc = derive_status(root)
    except StatusError as exc:
        print(f"clean_provenance_status: REFUSED: {exc}", file=sys.stderr)
        return 2
    json_text = render_json(doc)
    md_text = render_md(doc)
    c = doc["counts"]

    if args.write:
        _write_text(root / REPORT_JSON_REL, json_text)
        _write_text(root / REPORT_MD_REL, md_text)
        print(
            "clean_provenance_status: wrote "
            f"{REPORT_JSON_REL} ({len(json_text.encode('utf-8'))} bytes), "
            f"{REPORT_MD_REL} ({len(md_text.encode('utf-8'))} bytes); "
            f"official_accepted={c['official_accepted_rows']} "
            f"strict_self_contained={c['strict_self_contained_accepted']} "
            f"included={c['included_rows']} "
            f"post_lock_rows={c['post_lock_rows_exact_boundary']} "
            f"excluded={c['excluded_post_lock_rows']} "
            f"headline='{doc['headline']}'"
        )
        return 0

    if args.check:
        ok = True
        for rel, expected in ((REPORT_JSON_REL, json_text), (REPORT_MD_REL, md_text)):
            path = root / rel
            if not path.is_file():
                print(f"clean_provenance_status: missing report {rel}", file=sys.stderr)
                ok = False
                continue
            if path.read_text(encoding="utf-8") != expected:
                print(f"clean_provenance_status: DRIFT: stale report {rel}", file=sys.stderr)
                ok = False
        if not ok:
            return 1
        print(
            "clean_provenance_status: OK "
            f"official_accepted={c['official_accepted_rows']} "
            f"strict_self_contained={c['strict_self_contained_accepted']} "
            f"included={c['included_rows']} "
            f"post_lock_rows={c['post_lock_rows_exact_boundary']} "
            f"excluded={c['excluded_post_lock_rows']} "
            f"headline='{doc['headline']}'"
        )
        return 0

    print(
        f"clean_provenance_status: official_accepted={c['official_accepted_rows']} "
        f"strict_self_contained={c['strict_self_contained_accepted']} "
        f"included={c['included_rows']} "
        f"post_lock_rows={c['post_lock_rows_exact_boundary']} "
        f"excluded={c['excluded_post_lock_rows']} "
        f"headline='{doc['headline']}'"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
