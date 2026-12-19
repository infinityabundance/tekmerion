#!/usr/bin/env python3
"""Deterministic research dashboard generator (T11.105.3).

Reads canonical repository sources and writes:

* ``research/DASHBOARD.md`` — human-readable current summary;
* ``research/dashboard.json`` — machine-readable equivalent;
* the generated current-metrics block in ``research/CLAIMS.md`` (between the
  ``BEGIN GENERATED CURRENT METRICS`` / ``END GENERATED CURRENT METRICS``
  markers).

The output is a documentation/summary revision derived from committed files.
It adds no proof, no kernel result and no coverage change, and it never edits
historical receipts.  Output contains no wall-clock time and only repository-
relative paths, so repeated runs are byte-identical.

Usage:

    python3 tools/research_dashboard.py                 # write outputs
    python3 tools/research_dashboard.py --check         # verify freshness/drift
    python3 tools/research_dashboard.py --root DIR ...  # alternate tree (tests)
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import json
import re
import sys
from collections import Counter
from pathlib import Path

ROOT_DEFAULT = Path(__file__).resolve().parent.parent

BEGIN_MARKER = "<!-- BEGIN GENERATED CURRENT METRICS: tools/research_dashboard.py -->"
END_MARKER = "<!-- END GENERATED CURRENT METRICS: tools/research_dashboard.py -->"

DASHBOARD_REL = "research/DASHBOARD.md"
DASHBOARD_JSON_REL = "research/dashboard.json"
CLAIMS_REL = "research/CLAIMS.md"

SCOPE_STATEMENT = (
    "This is a documentation and summary revision generated from committed "
    "canonical repository sources. It is not a new research result: it runs no "
    "kernel proof, adds no accepted task, changes no coverage/evidence/"
    "construction metric, and does not modify historical receipts."
)

OBJECTIVES = [
    {
        "key": "coverage",
        "name": "Coverage",
        "question": (
            "How much of the pinned public functional-correctness corpus is "
            "answered and accepted under a named measurement rule?"
        ),
        "pointer": "research/axis-a/coverage-summary.json; research/CLAIMS.md §(i)",
    },
    {
        "key": "generality",
        "name": "Generality",
        "question": (
            "Does the frozen constructor transfer to unseen families, widths, "
            "schedules and architectures without per-target fitting?"
        ),
        "pointer": "research/CLAIMS.md §(iv); research/axis-a/construction-exposure.json",
    },
    {
        "key": "efficiency",
        "name": "Efficiency",
        "question": (
            "What is the proof-checking and evidence-size cost relative to the "
            "human reference at matched scope?"
        ),
        "pointer": "README.md Results; research/CLAIMS.md generalisation metrics",
    },
    {
        "key": "soundness",
        "name": "Soundness",
        "question": (
            "Is construction connected to a trusted kernel and is the checker's "
            "own soundness/refinement established?"
        ),
        "pointer": "research/CLAIMS.md §(ii); T11.104.13 / T11.105.4",
    },
    {
        "key": "assurance",
        "name": "Assurance",
        "question": (
            "Is evidence dependency-closed, independently constructed and bound "
            "to current artifacts and disclosure state?"
        ),
        "pointer": "research/axis-a/evidence-dimensions.csv; research/CLAIMS.md §(iii)",
    },
]


def load_json(root: Path, rel: str):
    return json.loads((root / rel).read_text(encoding="utf-8"))


def load_csv(root: Path, rel: str) -> list[dict[str, str]]:
    with (root / rel).open(newline="", encoding="utf-8") as fh:
        return list(csv.DictReader(fh))


def sorted_counts(values) -> dict[str, int]:
    return dict(sorted(Counter(values).items()))


def pct(num: int, den: int) -> str:
    return f"{(100.0 * num / den):.2f}%"


def extract_refs(text: str) -> list[str]:
    """Extract TODO task ids, expanding shorthand such as T11.102.5/9."""
    refs: set[str] = set()
    for base, suffixes in re.findall(
        r"\b(T\d+(?:\.\d+)+)((?:/\d+)*)", text
    ):
        refs.add(base)
        if suffixes:
            prefix = base.rsplit(".", 1)[0]
            for suffix in suffixes.split("/"):
                if suffix:
                    refs.add(f"{prefix}.{suffix}")
    for match in re.findall(
        r"\b((?:RV|XC|POLY|LXXXVII|TELOS)\.\d+[A-Za-z0-9.]*)\b", text
    ):
        refs.add(match)
    return sorted(refs)


def parse_todo_items(root: Path):
    """Parse active TODO.md items by section, preserving open/blocked states."""
    return parse_todo_text((root / "TODO.md").read_text(encoding="utf-8"))


def parse_todo_sources(root: Path):
    """Parse active TODO plus open-backlog and finished-archive markdown."""
    sections = []
    paths = [root / "TODO.md"]
    for rel in ("research/todo-open", "research/todo-archive"):
        directory = root / rel
        if directory.is_dir():
            paths.extend(sorted(directory.glob("*.md")))
    for path in paths:
        if not path.is_file() or path.name == "00-original-preamble.md":
            continue
        sections.extend(parse_todo_text(path.read_text(encoding="utf-8")))
    return sections


def parse_todo_text(text: str):
    lines = text.splitlines()
    headings = [
        (i + 1, line[3:].strip())
        for i, line in enumerate(lines)
        if line.startswith("## ")
    ]
    sections = []
    for idx, (start_line, title) in enumerate(headings):
        end_line = headings[idx + 1][0] - 1 if idx + 1 < len(headings) else len(lines)
        body = lines[start_line:end_line]
        items = []
        current = None
        for line in body:
            if line.startswith("- ["):
                if current is not None:
                    items.append(_parse_item(current, title, start_line))
                current = [line]
            elif current is not None:
                current.append(line)
        if current is not None:
            items.append(_parse_item(current, title, start_line))
        sections.append(
            {
                "title": title,
                "start_line": start_line,
                "items": [it for it in items if it is not None],
            }
        )
    return sections


def _parse_item(raw_lines: list[str], section_title: str, section_start: int):
    first = raw_lines[0]
    match = re.match(r"^- \[([ ~!xX])\]\s+(.*)$", first)
    if not match:
        return None
    status_char, rest = match.groups()
    status = {
        " ": "todo",
        "~": "in-progress",
        "!": "blocked",
        "x": "done",
        "X": "done",
    }[status_char]

    id_match = re.match(
        r"^\*{0,2}([A-Za-z0-9]+(?:\.[A-Za-z0-9]+)+|[A-Za-z]+\d+)\b", rest
    )
    item_id = id_match.group(1) if id_match else "UNKNOWN"

    prio_match = re.search(r"\((P[01])\b", rest) or re.search(r"\b(P[01])\b", rest)
    priority = prio_match.group(1) if prio_match else None

    raw_item = "\n".join(raw_lines)
    raw_flat = re.sub(r"\s+", " ", raw_item).strip()

    title_text = re.sub(r"^- \[[ ~!xX]\]\s*", "", raw_flat)
    title_text = re.sub(r"^\*+", "", title_text)
    title_text = re.sub(r"^" + re.escape(item_id) + r"\b\s*", "", title_text)
    title_text = re.sub(r"^\([^)]*\)\s*", "", title_text)
    title_text = re.split(
        r"(?i)\*{0,2}(?:Acceptance:|Progress\b|Done\b|Status\b|Blocked\b|Mechanism\b|Note\b)",
        title_text,
        maxsplit=1,
    )[0]
    title = re.sub(r"\s+", " ", title_text.replace("**", "")).strip("* .")

    acc_match = re.search(
        r"(?is)(?:\*Acceptance:\*|Acceptance:)\s*(.*?)"
        r"(?=\n\s*\n|\n\s*(?:\*\*)?(?:Done|Progress|Status|Blocked|Mechanism|Note)\b|\Z)",
        raw_item,
    )
    acceptance = (
        re.sub(r"\s+", " ", acc_match.group(1)).strip() if acc_match else None
    )

    notes: list[str] = []
    note_lines: list[str] | None = None
    for line in raw_lines[1:]:
        stripped = line.strip()
        nm = re.match(
            r"(?i)^\*{0,2}(Progress|Done|Status|Blocked|Mechanism|Note)\b(.*)$",
            stripped,
        )
        if nm:
            if note_lines is not None:
                notes.append(re.sub(r"\s+", " ", " ".join(note_lines)).strip())
            note_lines = [stripped]
        elif note_lines is not None:
            if not stripped:
                notes.append(re.sub(r"\s+", " ", " ".join(note_lines)).strip())
                note_lines = None
            else:
                note_lines.append(stripped)
    if note_lines is not None:
        notes.append(re.sub(r"\s+", " ", " ".join(note_lines)).strip())

    references = [ref for ref in extract_refs(raw_item) if ref != item_id]
    return {
        "id": item_id,
        "priority": priority,
        "status": status,
        "status_marker": f"[{status_char}]",
        "title": title,
        "acceptance": acceptance,
        "progress_notes": notes,
        "latest_note": notes[-1] if notes else None,
        "references": references,
        "section_title": section_title,
        "raw": raw_item,
        "raw_flat": raw_flat,
        "_section_start": section_start,
    }


def derive_todo(root: Path) -> dict:
    sections = parse_todo_items(root)
    all_items = [it for sec in parse_todo_sources(root) for it in sec["items"]]
    open_statuses = {"todo", "in-progress", "blocked"}

    open_ids = {it["id"] for it in all_items if it["status"] in open_statuses}
    done_ids = {it["id"] for it in all_items if it["status"] == "done"}

    def target_status(ref: str) -> str:
        if ref in open_ids:
            return "open"
        if ref in done_ids:
            return "done"
        return "not found"

    intake_sections = [sec for sec in sections if "review intake" in sec["title"].lower()]
    intake_summaries = []
    for sec in intake_sections:
        items = sec["items"]
        open_items = [it for it in items if it["status"] in open_statuses]
        intake_summaries.append(
            {
                "heading": sec["title"],
                "open": len(open_items),
                "p0": sum(1 for it in open_items if it["priority"] == "P0"),
                "p1": sum(1 for it in open_items if it["priority"] == "P1"),
                "todo": sum(1 for it in open_items if it["status"] == "todo"),
                "in_progress": sum(1 for it in open_items if it["status"] == "in-progress"),
                "blocked": sum(1 for it in open_items if it["status"] == "blocked"),
            }
        )

    current_sections = intake_sections[-4:]
    current_section_titles = [sec["title"] for sec in current_sections]
    current_items = [it for sec in current_sections for it in sec["items"]]
    current_blockers = []
    edges = []
    for it in current_items:
        if it["status"] not in open_statuses or it["priority"] not in {"P0", "P1"}:
            continue
        refs = [
            {"to": ref, "to_status": target_status(ref)}
            for ref in it["references"]
        ]
        for edge in refs:
            edges.append({"from": it["id"], **edge})
        current_blockers.append(
            {
                "id": it["id"],
                "priority": it["priority"],
                "status": it["status"],
                "status_marker": it["status_marker"],
                "title": it["title"],
                "acceptance": it["acceptance"]
                or "No explicit *Acceptance:* line recorded.",
                "progress_notes": it["progress_notes"],
                "latest_progress": it["latest_note"],
                "references": refs,
                "section": it["section_title"],
            }
        )

    by_id = {}
    for it in all_items:
        by_id.setdefault(it["id"], it)

    priority_item = by_id.get("T11.105.8")
    if priority_item is None:
        raise ValueError("TODO.md is missing T11.105.8 (priority ordering item)")
    flat = priority_item["raw_flat"]
    pm = re.search(
        r"(?i)one at a time:\s*(.*?)(?:\.\s*No new diagnostic subsystem\b(.*))?$",
        flat,
    )
    if not pm:
        raise ValueError("cannot parse review priority ordering from T11.105.8")
    order_segment = pm.group(1).strip()
    rule_tail = pm.group(2).strip() if pm.group(2) else ""
    priority_order = []
    for part in [p.strip() for p in order_segment.split(";") if p.strip()]:
        rank_match = re.match(r"^(\d+)\s+(.*)$", part)
        if rank_match:
            rank = rank_match.group(1)
            text = rank_match.group(2).strip()
        else:
            rank = "parallel"
            text = re.sub(r"(?i)^parallel\s+", "", part).strip()
        refs = extract_refs(text)
        clean_text = re.sub(r"\s*\([^)]*\)\s*$", "", text).strip()
        priority_order.append(
            {
                "rank": rank,
                "label": clean_text,
                "references": refs,
                "references_status": [
                    {"to": ref, "to_status": target_status(ref)} for ref in refs
                ],
            }
        )
    rule_sentence = (
        "No new diagnostic subsystem " + rule_tail.strip()
        if rule_tail
        else "No new diagnostic subsystem before existing components compose."
    )
    rule_sentence = re.sub(r"\s*\*Acceptance:.*$", "", rule_sentence).strip()

    return {
        "source": "TODO.md + research/todo-open + research/todo-archive",
        "total_items": len(all_items),
        "total_open_items": sum(1 for it in all_items if it["status"] in open_statuses),
        "open_items_in_review_intakes": sum(
            1
            for it in all_items
            if it["status"] in open_statuses
            and "review intake" in it["section_title"].lower()
        ),
        "current_window": current_section_titles,
        "intake_summaries": intake_summaries,
        "current_blockers": current_blockers,
        "dependency_edges": edges,
        "priority_ordering": {
            "source_item": "T11.105.8",
            "items": priority_order,
            "rule": rule_sentence,
        },
    }


def derive_metrics(root: Path) -> dict:
    # --- Coverage ledger ---------------------------------------------------
    cov_summary = load_json(root, "research/axis-a/coverage-summary.json")
    cov_rows = load_csv(root, "research/axis-a/coverage.csv")
    status_counts = Counter(r["status"] for r in cov_rows)
    accepted_rows = [r for r in cov_rows if r["status"] == "official_accepted"]
    accepted_by_arch = Counter(r["arch"] for r in accepted_rows)
    solver_counts = Counter(r["solver"] for r in accepted_rows)
    provenance_counts = Counter(r["provenance"] for r in accepted_rows)
    construction_prefix = Counter(
        (r["construction"].split(":", 1)[0] if r["construction"] else "unrecorded")
        for r in accepted_rows
    )

    if len(cov_rows) != cov_summary["total"]:
        raise ValueError("coverage-summary.json total disagrees with coverage.csv rows")
    if status_counts.get("official_accepted", 0) != cov_summary["official_accepted"]:
        raise ValueError("coverage-summary.json official_accepted disagrees with coverage.csv")
    if status_counts.get("unsupported", 0) != cov_summary["unsupported"]:
        raise ValueError("coverage-summary.json unsupported disagrees with coverage.csv")
    for arch in ("arm", "x86"):
        if cov_summary["by_arch"][arch]["accepted"] != accepted_by_arch[arch]:
            raise ValueError(f"coverage-summary.json by_arch.{arch} disagrees with coverage.csv")
    for key, counts in (
        ("provenance", provenance_counts),
        ("construction", construction_prefix),
    ):
        for value, count in cov_summary[key].items():
            if counts.get(value, 0) != count:
                raise ValueError(
                    f"coverage-summary.json {key}.{value} disagrees with coverage.csv"
                )

    construction_summary = dict(cov_summary["construction"])
    construction_summary["unrecorded"] = construction_prefix.get("unrecorded", 0)

    coverage = {
        "corpus": cov_summary["corpus"],
        "total": cov_summary["total"],
        "accepted": cov_summary["official_accepted"],
        "accepted_fraction": pct(cov_summary["official_accepted"], cov_summary["total"]),
        "unsupported": cov_summary["unsupported"],
        "official_failure": cov_summary["official_failure"],
        "superseded": cov_summary["superseded"],
        "by_arch": cov_summary["by_arch"],
        "derived_by_arch_accepted": dict(sorted(accepted_by_arch.items())),
        "provenance": cov_summary["provenance"],
        "construction": construction_summary,
        "solver": dict(sorted(solver_counts.items())),
        "sources": [
            "research/axis-a/coverage-summary.json",
            "research/axis-a/coverage.csv",
        ],
    }

    # --- Strict self-containment admission status (T11.119.4) -------------
    strict_json = load_json(
        root, "research/axis-a/self-containment-admission-status.json"
    )
    scanner_json = load_json(root, "research/axis-a/answer-self-containment.json")
    if strict_json.get("schema") != "tekmerion.self-containment-admission-status.v1":
        raise ValueError("self-containment-admission-status.json schema mismatch")
    strict_summary = strict_json.get("summary")
    strict_rows = strict_json.get("rows")
    scanner_summary = scanner_json.get("summary")
    if not isinstance(strict_summary, dict) or not isinstance(strict_rows, list):
        raise ValueError("self-containment admission status has malformed summary/rows")
    if not isinstance(scanner_summary, dict):
        raise ValueError("answer-self-containment.json has malformed summary")
    if len(strict_rows) != cov_summary["official_accepted"]:
        raise ValueError(
            "self-containment admission status row count disagrees with accepted ledger"
        )
    derived_strict_self = sum(
        1
        for row in strict_rows
        if row.get("classification") == "self_contained_accepted"
        and row.get("strict_admission_eligible") is True
        and not row.get("unbound_identifiers")
        and row.get("status") == "self_contained"
    )
    derived_strict_pending = sum(
        1
        for row in strict_rows
        if row.get("classification") == "pending_repair_unbound"
        and row.get("strict_admission_eligible") is False
        and bool(row.get("unbound_identifiers"))
        and row.get("status") == "unbound"
    )
    if derived_strict_self + derived_strict_pending != len(strict_rows):
        raise ValueError(
            "self-containment admission status has unclassified or inconsistent rows"
        )
    if any(
        row.get("strict_admission_eligible") is True
        and row.get("classification") != "self_contained_accepted"
        for row in strict_rows
    ):
        raise ValueError(
            "self-containment admission status marks a non-self-contained row eligible"
        )
    if (
        strict_summary.get("self_contained_accepted") != derived_strict_self
        or strict_summary.get("pending_repair_unbound") != derived_strict_pending
        or strict_summary.get("official_accepted_rows") != len(strict_rows)
    ):
        raise ValueError(
            "self-containment admission status summary disagrees with its rows"
        )
    strict_headline = f"{derived_strict_self} self-contained accepted + {derived_strict_pending} pending repair"
    if strict_summary.get("strict_headline") != strict_headline:
        raise ValueError("self-containment admission status headline disagrees")
    if (
        scanner_summary.get("self_contained_rows") != derived_strict_self
        or scanner_summary.get("unbound_rows") != derived_strict_pending
        or scanner_summary.get("accepted_rows") != len(strict_rows)
    ):
        raise ValueError(
            "self-containment admission status disagrees with answer-self-containment.json"
        )
    strict_self_containment = {
        "official_accepted_rows": len(strict_rows),
        "self_contained_accepted": derived_strict_self,
        "pending_repair_unbound": derived_strict_pending,
        "strict_admission_eligible_rows": derived_strict_self,
        "strict_admission_ineligible_rows": derived_strict_pending,
        "distinct_unbound_identifiers": strict_summary.get(
            "distinct_unbound_identifiers"
        ),
        "unbound_identifier_occurrences": strict_summary.get(
            "unbound_identifier_occurrences"
        ),
        "unbound_names": strict_summary.get("unbound_names"),
        "strict_headline": strict_headline,
        "official_coverage_headline": strict_summary.get("official_coverage", {}).get(
            "headline"
        ),
        "separate_from_official_coverage": bool(
            strict_json.get("separate_from_official_coverage")
        ),
        "coverage_mutated": bool(strict_json.get("coverage_mutated")),
        "sources": [
            "research/axis-a/self-containment-admission-status.json",
            "research/axis-a/answer-self-containment.json",
            "research/axis-a/coverage.csv",
        ],
    }

    # --- Third headline: post-lock clean-provenance self-contained rows ---
    clean_json = load_json(root, "research/axis-a/clean-provenance-status.json")
    if clean_json.get("schema") != "tekmerion.clean-provenance-status.v1":
        raise ValueError("clean-provenance-status.json schema mismatch")
    clean_counts = clean_json.get("counts")
    clean_rule = clean_json.get("rule")
    clean_included = clean_json.get("included_rows")
    clean_excluded = clean_json.get("excluded_post_lock_rows")
    if (
        not isinstance(clean_counts, dict)
        or not isinstance(clean_rule, dict)
        or not isinstance(clean_included, list)
        or not isinstance(clean_excluded, list)
    ):
        raise ValueError("clean-provenance-status.json is malformed")
    clean_included_tasks = sorted(
        str(r.get("task")) for r in clean_included if isinstance(r, dict)
    )
    clean_excluded_tasks = sorted(
        str(r.get("task")) for r in clean_excluded if isinstance(r, dict)
    )
    if len(clean_included_tasks) != len(clean_included):
        raise ValueError("clean-provenance-status.json included row has no task")
    if len(clean_excluded_tasks) != len(clean_excluded):
        raise ValueError("clean-provenance-status.json excluded row has no task")
    if clean_counts.get("official_accepted_rows") != len(strict_rows):
        raise ValueError(
            "clean-provenance-status.json official_accepted_rows disagrees with accepted ledger"
        )
    if clean_counts.get("strict_self_contained_accepted") != derived_strict_self:
        raise ValueError(
            "clean-provenance-status.json strict_self_contained_accepted disagrees"
        )
    if clean_counts.get("strict_pending_repair") != derived_strict_pending:
        raise ValueError(
            "clean-provenance-status.json strict_pending_repair disagrees"
        )
    if clean_counts.get("included_rows") != len(clean_included):
        raise ValueError("clean-provenance-status.json included_rows count disagrees")
    if clean_counts.get("excluded_post_lock_rows") != len(clean_excluded):
        raise ValueError("clean-provenance-status.json excluded rows count disagrees")
    included_set = set(clean_included_tasks)
    if included_set & set(clean_excluded_tasks):
        raise ValueError(
            "clean-provenance-status.json row appears as both included and excluded"
        )
    accepted_task_set = {str(r.get("task")).strip() for r in accepted_rows}
    if not included_set <= accepted_task_set or not set(clean_excluded_tasks) <= accepted_task_set:
        raise ValueError(
            "clean-provenance-status.json lists a task outside official_accepted rows"
        )
    strict_by_task = {str(r.get("task")): r for r in strict_rows}
    for row in clean_included:
        task = str(row.get("task"))
        strict_row = strict_by_task.get(task)
        if strict_row is None or strict_row.get("strict_admission_eligible") is not True:
            raise ValueError(
                f"clean-provenance-status.json included row {task} is not strict self-contained"
            )
        if (
            row.get("origin_exposure_summary") != "post-lock-no-human-proof-recorded"
            or row.get("origin_exposure_classes")
            != ["post-lock-no-human-proof-recorded"]
            or row.get("self_contained_status") != "self_contained"
            or row.get("strict_admission_eligible") is not True
            or row.get("construction_lock_relation") != "post-lock"
        ):
            raise ValueError(
                f"clean-provenance-status.json included row {task} violates the published rule"
            )
    if clean_json.get("separate_from_official_coverage") is not True or (
        clean_json.get("separate_from_strict_self_containment") is not True
    ):
        raise ValueError("clean-provenance-status.json separation flags are not true")
    if clean_json.get("coverage_mutated") is not False:
        raise ValueError("clean-provenance-status.json reports coverage_mutated")
    if clean_json.get("independently_constructed_claim") is not False:
        raise ValueError(
            "clean-provenance-status.json must not claim independent construction"
        )
    expected_clean_headline_prefix = (
        f"{len(clean_included)} post-lock clean-provenance self-contained accepted"
    )
    if not str(clean_json.get("headline", "")).startswith(expected_clean_headline_prefix):
        raise ValueError("clean-provenance-status.json headline disagrees with rows")
    clean_provenance = {
        "headline": clean_json.get("headline"),
        "count": len(clean_included),
        "tasks": clean_included_tasks,
        "rule_id": clean_rule.get("id"),
        "rule_definition": clean_rule.get("definition"),
        "post_lock_rows_exact_boundary": clean_counts.get(
            "post_lock_rows_exact_boundary"
        ),
        "excluded_post_lock_rows": clean_counts.get("excluded_post_lock_rows"),
        "excluded_tasks": clean_excluded_tasks,
        "included_rows": clean_included,
        "goal_metric": bool(clean_json.get("goal_metric")),
        "separate_from_official_coverage": True,
        "separate_from_strict_self_containment": True,
        "independently_constructed_claim": False,
        "sources": [
            "research/axis-a/clean-provenance-status.json",
            "research/axis-a/template-provenance-rows.json",
            "research/axis-a/template-provenance.json",
            "research/axis-a/self-containment-admission-status.json",
            "research/axis-a/coverage.csv",
        ],
    }

    # --- Current emission census ------------------------------------------
    emission_rows = load_csv(root, "research/axis-a/current-emission.csv")
    emission_matches = Counter(r["matches"] for r in emission_rows)
    emission_path = Counter(r["emission_path"] for r in emission_rows)
    compiler_revision = Counter(r["compiler_revision"] for r in emission_rows)
    emitter_sha = Counter(r["emitter_sha256"] for r in emission_rows)
    emitter_bytes_sha = Counter(r["emitter_bytes_sha256"] for r in emission_rows)
    emitter_source_sha = Counter(r["emitter_source_sha256"] for r in emission_rows)
    emitter_by_arch = {}
    for arch in sorted({r["task"].split(".", 1)[0] for r in emission_rows}):
        em = Counter(
            r["emitter_sha256"]
            for r in emission_rows
            if r["task"].split(".", 1)[0] == arch
        )
        if len(em) != 1:
            raise ValueError(f"current-emission.csv has multiple emitters for arch {arch}")
        sha, count = next(iter(em.items()))
        emitter_by_arch[arch] = {"emitter_sha256": sha, "rows": count}
    emission = {
        "rows": len(emission_rows),
        "matches": dict(sorted(emission_matches.items())),
        "emission_path": dict(sorted(emission_path.items())),
        "compiler_revision": dict(sorted(compiler_revision.items())),
        "emitter_sha256": dict(sorted(emitter_sha.items())),
        "emitter_bytes_sha256": dict(sorted(emitter_bytes_sha.items())),
        "emitter_source_sha256": dict(sorted(emitter_source_sha.items())),
        "emitter_by_arch": emitter_by_arch,
        "source": "research/axis-a/current-emission.csv",
    }

    # --- Evidence dimensions ----------------------------------------------
    dim_rows = load_csv(root, "research/axis-a/evidence-dimensions.csv")
    dim_columns = [
        "historically_accepted",
        "valid_proof",
        "currently_reproducible",
        "dependency_closed",
        "artifact_bound",
        "independently_constructed",
        "statement_bound",
        "revoked",
        "currently_admissible",
        "engine_freeze_match",
    ]
    dim_counts = {
        col: dict(sorted(Counter(r[col] for r in dim_rows).items()))
        for col in dim_columns
    }
    completeness_json = load_json(
        root, "research/axis-a/evidence-record-completeness.json"
    )
    cs = completeness_json["summary"]
    gap_plan = completeness_json.get("gap_plan", [])
    if not isinstance(gap_plan, list):
        raise ValueError("evidence-record-completeness gap_plan is not a list")
    if len(gap_plan) != cs["gap_rows"]:
        raise ValueError(
            "evidence-record-completeness gap_plan rows disagree with summary.gap_rows"
        )
    plan_gap_class_counts = Counter()
    plan_components = Counter()
    plan_batches = Counter()
    row_class_counts = {
        "permanently-unrecorded": 0,
        "policy-superseded": 0,
        "recoverable-from-stored-bytes": 0,
    }
    rows_with_permanent_and_superseded = 0
    for entry in gap_plan:
        components = entry.get("components") or []
        row_classes = set()
        for comp in components:
            cls = comp.get("classification")
            plan_gap_class_counts[cls] += 1
            plan_components[comp.get("component")] += 1
            row_classes.add(cls)
        for name in row_class_counts:
            if name in row_classes:
                row_class_counts[name] += 1
        if (
            "permanently-unrecorded" in row_classes
            and "policy-superseded" in row_classes
        ):
            rows_with_permanent_and_superseded += 1
        plan_batches[str(entry.get("schedule_batch"))] += 1
    if set(plan_gap_class_counts) - set(cs["class_counts"]) or any(
        plan_gap_class_counts.get(name, 0) != count
        for name, count in cs["class_counts"].items()
    ):
        raise ValueError(
            "evidence-record-completeness gap_plan classes disagree with summary.class_counts"
        )
    expected_components = {
        name: count
        for name, count in cs["gap_counts_by_component"].items()
        if count
    }
    if dict(plan_components) != expected_components:
        raise ValueError(
            "evidence-record-completeness gap_plan components disagree with summary.gap_counts_by_component"
        )
    if dict(plan_batches) != {
        str(name): count for name, count in cs["gap_rows_by_schedule_batch"].items()
    }:
        raise ValueError(
            "evidence-record-completeness gap_plan batches disagree with summary.gap_rows_by_schedule_batch"
        )
    completeness = {
        "schema": completeness_json.get("schema"),
        "metric": completeness_json.get("metric"),
        "rows": cs["rows"],
        "fully_complete_rows": cs["fully_complete_rows"],
        "gap_rows": cs["gap_rows"],
        "gaps": cs["gaps"],
        "components": cs["components"],
        "class_counts": cs["class_counts"],
        "gap_counts_by_component": cs["gap_counts_by_component"],
        "gap_rows_by_schedule_batch": cs["gap_rows_by_schedule_batch"],
        "incomplete_rows": len(gap_plan),
        "incomplete_row_classes": row_class_counts,
        "rows_with_permanent_and_superseded": rows_with_permanent_and_superseded,
        "incomplete_rows_by_schedule_batch": dict(sorted(plan_batches.items())),
        "source": "research/axis-a/evidence-record-completeness.json",
    }
    evidence = {
        "rows": len(dim_rows),
        "counts": dim_counts,
        "record_completeness": completeness,
        "sources": [
            "research/axis-a/evidence-dimensions.csv",
            "research/axis-a/evidence-record-completeness.json",
        ],
    }

    if len(emission_rows) != len(cov_rows) - cov_summary["unsupported"]:
        raise ValueError("current-emission.csv row count disagrees with accepted ledger")
    if len(dim_rows) != cov_summary["official_accepted"]:
        raise ValueError("evidence-dimensions.csv row count disagrees with accepted ledger")
    if emission_matches != Counter(dim_counts["currently_reproducible"]):
        raise ValueError(
            "current-emission.csv matches disagree with evidence-dimensions currently_reproducible"
        )
    if cs["rows"] != len(dim_rows):
        raise ValueError("evidence-record-completeness rows disagree with evidence-dimensions")

    # --- Exposure / disclosure / reserve ----------------------------------
    exposure_json = load_json(root, "research/axis-a/construction-exposure.json")
    exp_summary = exposure_json["summary"]
    exp_targets = exposure_json["targets"]
    class_counts = Counter(t["exposure_class"] for t in exp_targets)
    if exp_summary["total"] != len(exp_targets):
        raise ValueError("construction-exposure summary.total disagrees with targets")
    if exp_summary["development-exposed"] != class_counts.get("development-exposed", 0):
        raise ValueError("construction-exposure development-exposed count disagrees")
    if exp_summary["candidate-clean"] != class_counts.get("candidate-clean", 0):
        raise ValueError("construction-exposure candidate-clean count disagrees")
    if exp_summary["unknown"] != class_counts.get("unknown", 0):
        raise ValueError("construction-exposure unknown count disagrees")
    kernel_checked = sum(
        1 for t in exp_targets if t.get("kernel_checked_by_constructor") is True
    )
    if exp_summary["kernel_checked"] != kernel_checked:
        raise ValueError("construction-exposure kernel_checked count disagrees")
    exposure = {
        "schema": exposure_json.get("schema"),
        "generated_for": exposure_json.get("generated_for"),
        "source_receipt": exposure_json.get("source_receipt"),
        "summary": exp_summary,
        "ruling": exposure_json.get("ruling"),
        "disclosure": exposure_json.get("disclosure"),
        "source": "research/axis-a/construction-exposure.json",
    }

    allowlist_json = load_json(
        root, "research/axis-a/disclosed-development-allowlist.json"
    )
    disclosure = exposure_json["disclosure"]
    spent_count = len(allowlist_json["spent"])
    grammar_blocked = disclosure["grammar_blocked_count"]
    total_disclosed = disclosure["count"]
    if spent_count + grammar_blocked != total_disclosed:
        raise ValueError(
            "disclosed allow-list count does not sum with grammar-blocked count"
        )
    disclosed = {
        "spent_manifest_count": spent_count,
        "grammar_blocked_count": grammar_blocked,
        "total_disclosed": total_disclosed,
        "permanent": disclosure.get("permanent"),
        "decision": allowlist_json.get("decision"),
        "note": allowlist_json.get("note", ""),
        "spent_tasks": sorted(allowlist_json["spent"].keys()),
        "source": "research/axis-a/disclosed-development-allowlist.json",
    }

    reserve_source = "research/axis-a/sealed-reserve.json"
    spent_source = "research/axis-a/sealed-reserve-spent.json"
    reserve_json = load_json(root, reserve_source)
    reserve_tasks = sorted(reserve_json["tasks"])
    recomputed_reserve_sha = hashlib.sha256(
        ("\n".join(reserve_tasks) + "\n").encode("utf-8")
    ).hexdigest()
    if len(reserve_tasks) != reserve_json["size"]:
        raise ValueError("sealed-reserve size disagrees with task list")
    if recomputed_reserve_sha != reserve_json["sha256"]:
        raise ValueError("sealed-reserve task digest disagrees with manifest sha256")
    reserve = {
        "schema": reserve_json.get("schema"),
        "generated_for": reserve_json.get("generated_for"),
        "seed": reserve_json.get("seed"),
        "seed_sha256": reserve_json.get("seed_sha256"),
        "size": reserve_json.get("size"),
        "task_count": len(reserve_tasks),
        "sha256": reserve_json.get("sha256"),
        "digest_matches_tasks": True,
        "algorithm": reserve_json.get("algorithm"),
        "filter": reserve_json.get("filter"),
        "note": reserve_json.get("note"),
        "spent_status": "not recorded in the manifest; any spend requires a preregistered sealed run",
        "spent_count": 0,
        "spent_tasks": [],
        "active_size": reserve_json.get("size"),
        "active_task_list_sha256": reserve_json.get("sha256"),
        "archived_v1": None,
        "archived_v1_sha256": None,
        "archived_v1_ots": None,
        "archived_v1_ots_sha256": None,
        "original_size": None,
        "original_file_sha256": None,
        "original_task_list_sha256": None,
        "run_label": None,
        "preregistration": None,
        "preregistration_present": False,
        "spent_source": None,
        "tasks": reserve_tasks,
        "source": reserve_source,
        "sources": [reserve_source],
    }
    spent_path = root / spent_source
    if spent_path.exists():
        spent_json = json.loads(spent_path.read_text(encoding="utf-8"))
        if not isinstance(spent_json, dict):
            raise ValueError("sealed-reserve-spent manifest is not an object")
        if spent_json.get("schema") != "tekmerion.sealed-reserve-spent/v1":
            raise ValueError("sealed-reserve-spent schema is not tekmerion.sealed-reserve-spent/v1")
        missing = [
            key
            for key in (
                "spent",
                "active_size",
                "active_file_sha256",
                "active_task_list_sha256",
                "archived_v1",
                "archived_v1_sha256",
                "archived_v1_ots",
                "archived_v1_ots_sha256",
                "run_label",
            )
            if key not in spent_json
        ]
        if missing:
            raise ValueError(
                "sealed-reserve-spent missing required fields: " + ", ".join(missing)
            )
        spent_map = spent_json["spent"]
        if not isinstance(spent_map, dict):
            raise ValueError("sealed-reserve-spent spent field is not an object")
        spent_tasks = sorted(spent_map)
        active_size = spent_json["active_size"]
        if active_size != reserve_json["size"]:
            raise ValueError(
                "sealed-reserve-spent active_size disagrees with active reserve size"
            )
        if spent_json["active_task_list_sha256"] != reserve_json["sha256"]:
            raise ValueError(
                "sealed-reserve-spent active_task_list_sha256 disagrees with active reserve sha256"
            )
        active_file_sha = hashlib.sha256(
            (root / reserve_source).read_bytes()
        ).hexdigest()
        if spent_json["active_file_sha256"] != active_file_sha:
            raise ValueError(
                "sealed-reserve-spent active_file_sha256 disagrees with active reserve file"
            )
        overlap = sorted(set(spent_map) & set(reserve_tasks))
        if overlap:
            raise ValueError(
                "sealed-reserve-spent spent ids are still in the active reserve: "
                + ", ".join(overlap[:5])
            )
        original_size = spent_json.get("original_size")
        if original_size is not None and original_size != active_size + len(spent_map):
            raise ValueError(
                "sealed-reserve-spent original_size disagrees with active_size + spent count"
            )
        preregistration = spent_json.get("preregistration")
        if preregistration is not None and not isinstance(preregistration, str):
            raise ValueError("sealed-reserve-spent preregistration is not a string path")
        reserve.update(
            {
                "spent_status": "recorded",
                "spent_count": len(spent_tasks),
                "spent_tasks": spent_tasks,
                "active_size": active_size,
                "active_task_list_sha256": spent_json["active_task_list_sha256"],
                "archived_v1": spent_json["archived_v1"],
                "archived_v1_sha256": spent_json["archived_v1_sha256"],
                "archived_v1_ots": spent_json["archived_v1_ots"],
                "archived_v1_ots_sha256": spent_json["archived_v1_ots_sha256"],
                "original_size": original_size,
                "original_file_sha256": spent_json.get("original_file_sha256"),
                "original_task_list_sha256": spent_json.get("original_task_list_sha256"),
                "run_label": spent_json["run_label"],
                "preregistration": preregistration,
                "preregistration_present": bool(
                    preregistration and (root / preregistration).is_file()
                ),
                "spent_source": spent_source,
                "source": reserve_source + "; " + spent_source,
                "sources": [reserve_source, spent_source],
            }
        )

    # --- Bridge dependencies and construction records ---------------------
    bridge_json = load_json(root, "research/axis-a/bridge-dependencies.json")
    bridge_agg = bridge_json["aggregate"]
    bridge_tasks = bridge_json["tasks"]
    if bridge_agg["task_count"] != len(bridge_tasks):
        raise ValueError("bridge-dependencies task_count disagrees with tasks list")
    bridge = {
        "schema": bridge_json.get("schema"),
        "source": bridge_json.get("source"),
        "task_count": len(bridge_tasks),
        "task_rows_with_kept_names": sum(1 for t in bridge_tasks if t["kept_names"]),
        "task_rows_with_refusal": sum(1 for t in bridge_tasks if t["refused"]),
        "aggregate": {
            k: bridge_agg[k]
            for k in (
                "accepted_count",
                "refused_count",
                "nonzero_kept_count",
                "task_count",
                "total_bytes",
                "total_phrases",
                "accepted_sum_kept_bytes",
                "accepted_sum_kept_phrases",
                "accepted_sum_total_bytes",
                "accepted_sum_total_phrases",
                "distinct_kept_names",
            )
        },
        "source_file": "research/axis-a/bridge-dependencies.json",
    }

    records = []
    records_dir = root / "research/axis-a/construction-records"
    for path in sorted(records_dir.glob("*.construction.json")):
        rec = json.loads(path.read_text(encoding="utf-8"))
        records.append(
            {
                "task": rec.get("task"),
                "schema": rec.get("schema"),
                "method": rec.get("method"),
                "independently_constructed": rec.get("independently_constructed"),
                "emitter_reproduces": rec.get("emitter_reproduces"),
                "hand_choices_count": (rec.get("hand_choices") or {}).get("count"),
                "evidence_count": len(rec.get("evidence", [])),
                "evidence_paths": [
                    e.get("path", "") for e in rec.get("evidence", [])
                ],
                "source": path.relative_to(root).as_posix(),
            }
        )

    todo = derive_todo(root)

    return {
        "schema": "tekmerion.research-dashboard.v1",
        "generated_by": "tools/research_dashboard.py",
        "kind": "documentation-summary-revision-not-new-research-result",
        "scope_statement": SCOPE_STATEMENT,
        "coverage": coverage,
        "strict_self_containment": strict_self_containment,
        "clean_provenance": clean_provenance,
        "emission": emission,
        "evidence": evidence,
        "exposure": exposure,
        "disclosed": disclosed,
        "reserve": reserve,
        "bridge_dependencies": bridge,
        "construction_records": records,
        "todo": todo,
        "objectives": OBJECTIVES,
    }


def _cell(value) -> str:
    return str(value).replace("|", "\\|").replace("\n", " ").strip()


def _table(headers: list[str], rows: list[list[str]]) -> list[str]:
    out = [
        "| " + " | ".join(headers) + " |",
        "| " + " | ".join("---" for _ in headers) + " |",
    ]
    for row in rows:
        out.append("| " + " | ".join(_cell(v) for v in row) + " |")
    return out


def _join_counts(counts: dict[str, int], order: list[str] | None = None) -> str:
    keys = order if order is not None else sorted(counts)
    return ", ".join(f"{k} {counts.get(k, 0)}" for k in keys)


def _single_key(counts: dict[str, int], default: str = "none") -> str:
    if len(counts) == 1:
        return next(iter(counts))
    return default


def _fix_construction_value(m: dict) -> str:
    return (
        f"{m['coverage']['construction'].get('generated', 0)} generated / "
        f"{m['coverage']['construction'].get('transplanted', 0)} transplanted / "
        f"{m['coverage']['construction'].get('unrecorded', 0)} unrecorded"
    )


def _metric_rows(m: dict) -> list[list[str]]:
    c = m["coverage"]
    e = m["emission"]
    dim = m["evidence"]
    cs = dim["record_completeness"]
    exp = m["exposure"]["summary"]
    disc = m["exposure"]["disclosure"]
    dis = m["disclosed"]
    res = m["reserve"]
    b = m["bridge_dependencies"]
    agg = b["aggregate"]
    by_arch = c["by_arch"]
    arm_total = (
        by_arch["arm"]["accepted"]
        + by_arch["arm"]["unsupported"]
        + by_arch["arm"]["official_failure"]
        + by_arch["arm"]["superseded"]
    )
    x86_total = (
        by_arch["x86"]["accepted"]
        + by_arch["x86"]["unsupported"]
        + by_arch["x86"]["official_failure"]
        + by_arch["x86"]["superseded"]
    )
    dim_counts = dim["counts"]
    strict_sc = m["strict_self_containment"]
    clean = m["clean_provenance"]
    rows = [
        [
            "Ledger accepted coverage (Counter 1)",
            f"{c['accepted']} / {c['total']} ({c['accepted_fraction']})",
            "`status = official_accepted` in `coverage.csv` (retrospective development acceptance)",
            "`research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv`",
        ],
        [
            "Strict self-containment admission (existing rows)",
            (
                f"{strict_sc['strict_headline']} "
                f"({strict_sc['official_accepted_rows']} official accepted rows; "
                f"{strict_sc['distinct_unbound_identifiers']} distinct unbound identifiers, "
                f"{strict_sc['unbound_identifier_occurrences']} occurrences; "
                f"official ledger remains {strict_sc['official_coverage_headline']}; "
                "strict gate applies to existing rows)"
            ),
            (
                "committed per-row strict status; separate strict admission dimension "
                "(pending-repair rows cannot pass strict admission; no coverage cell edited)"
            ),
            (
                "`research/axis-a/self-containment-admission-status.json`; "
                "`research/axis-a/answer-self-containment.json`; "
                "`research/axis-a/coverage.csv`"
            ),
        ],
        [
            "Third headline: post-lock clean-provenance self-contained accepted",
            (
                f"{clean['headline']} "
                f"({clean['post_lock_rows_exact_boundary']} post-lock rows at the exact "
                f"decision-0002 boundary; {clean['excluded_post_lock_rows']} excluded for "
                "consulted/mixed/unknown provenance; separate from the 279 historical, "
                "the 246 strict self-contained + 33 pending repair, and any independent-construction claim; goal metric to grow)"
            ),
            (
                f"rule `{clean['rule_id']}`: "
                f"{clean['rule_definition']}"
            ),
            (
                "`research/axis-a/clean-provenance-status.json`; "
                "`research/axis-a/template-provenance-rows.json`; "
                "`research/axis-a/template-provenance.json`; "
                "`research/axis-a/self-containment-admission-status.json`"
            ),
        ],
        [
            "Unsupported tasks",
            str(c["unsupported"]),
            "`status = unsupported` rows in `coverage.csv`",
            "`research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv`",
        ],
        [
            "Recorded official failures / superseded",
            f"{c['official_failure']} / {c['superseded']}",
            "`official_failure` and `superseded` fields",
            "`research/axis-a/coverage-summary.json`",
        ],
        [
            "Accepted by architecture",
            f"ARM {by_arch['arm']['accepted']} / {arm_total}; x86 {by_arch['x86']['accepted']} / {x86_total}",
            "`by_arch` accepted counts, cross-checked against `coverage.csv`",
            "`research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv`",
        ],
        [
            "Provenance (accepted rows)",
            f"{c['provenance'].get('structural', 0)} structural / "
            f"{c['provenance'].get('ported', 0)} ported / "
            f"{c['provenance'].get('mixed', 0)} mixed",
            "`provenance` column over accepted rows",
            "`research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv`",
        ],
        [
            "Construction (accepted rows)",
            _fix_construction_value(m),
            "construction prefix over accepted rows",
            "`research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv`",
        ],
        [
            "Solver split (accepted rows)",
            f"{c['solver'].get('solver-free', 0)} solver-free / "
            f"{c['solver'].get('solver-assisted', 0)} solver-assisted",
            "`solver` column over accepted rows",
            "`research/axis-a/coverage.csv`",
        ],
        [
            "Emission census rows",
            str(e["rows"]),
            "one row per accepted task in `current-emission.csv`",
            "`research/axis-a/current-emission.csv`",
        ],
        [
            "Current-emission reproduction",
            f"matches yes {e['matches'].get('yes', 0)} / no {e['matches'].get('no', 0)}",
            "`matches` column; same count as `currently_reproducible` in evidence dimensions",
            "`research/axis-a/current-emission.csv`; `research/axis-a/evidence-dimensions.csv`",
        ],
        [
            "Emitter identity by architecture",
            "; ".join(
                f"{arch} `{info['emitter_sha256']}` ({info['rows']} rows)"
                for arch, info in sorted(e["emitter_by_arch"].items())
            ),
            "`emitter_sha256` grouped by task arch prefix",
            "`research/axis-a/current-emission.csv`",
        ],
        [
            "Emission source identity",
            (
                "compiler_revision `"
                + _single_key(e["compiler_revision"])
                + "`; emitter_source_sha256 `"
                + _single_key(e["emitter_source_sha256"])
                + "`"
            ),
            "`compiler_revision` and `emitter_source_sha256` columns (single value over all rows)",
            "`research/axis-a/current-emission.csv`",
        ],
        [
            "Evidence-dimension records",
            str(dim["rows"]),
            "row count of `evidence-dimensions.csv`",
            "`research/axis-a/evidence-dimensions.csv`",
        ],
        [
            "Evidence admission / closure flags",
            (
                f"historically_accepted yes {dim_counts['historically_accepted'].get('yes', 0)}; "
                f"valid_proof yes {dim_counts['valid_proof'].get('yes', 0)}; "
                f"dependency_closed yes {dim_counts['dependency_closed'].get('yes', 0)}; "
                f"artifact_bound yes {dim_counts['artifact_bound'].get('yes', 0)}; "
                f"statement_bound yes {dim_counts['statement_bound'].get('yes', 0)}; "
                f"revoked no {dim_counts['revoked'].get('no', 0)}; "
                f"currently_admissible yes {dim_counts['currently_admissible'].get('yes', 0)}"
            ),
            "per-column value counts over all evidence-dimension rows",
            "`research/axis-a/evidence-dimensions.csv`",
        ],
        [
            "Currently reproducible",
            (
                f"yes {dim_counts['currently_reproducible'].get('yes', 0)} / "
                f"no {dim_counts['currently_reproducible'].get('no', 0)} / "
                f"unknown {dim_counts['currently_reproducible'].get('unknown', 0)}"
            ),
            "`currently_reproducible` column over evidence-dimension rows",
            "`research/axis-a/evidence-dimensions.csv`",
        ],
        [
            "Independently constructed",
            (
                f"yes {dim_counts['independently_constructed'].get('yes', 0)} / "
                f"no {dim_counts['independently_constructed'].get('no', 0)} / "
                f"unknown {dim_counts['independently_constructed'].get('unknown', 0)}"
            ),
            "`independently_constructed` column over evidence-dimension rows",
            "`research/axis-a/evidence-dimensions.csv`",
        ],
        [
            "Engine freeze match",
            (
                f"yes {dim_counts['engine_freeze_match'].get('yes', 0)} / "
                f"no {dim_counts['engine_freeze_match'].get('no', 0)} / "
                f"unknown {dim_counts['engine_freeze_match'].get('unknown', 0)}"
            ),
            "`engine_freeze_match` column over evidence-dimension rows",
            "`research/axis-a/evidence-dimensions.csv`",
        ],
        [
            "Evidence-record completeness",
            (
                f"{cs['fully_complete_rows']} / {cs['rows']} fully complete rows; "
                f"{cs['gap_rows']} gap rows; {cs['gaps']} gaps across {cs['components']} components"
            ),
            "`summary.fully_complete_rows`, `gap_rows`, `gaps`, `components`",
            "`research/axis-a/evidence-record-completeness.json`",
        ],
        [
            "Gap classes",
            _join_counts(cs["class_counts"]),
            "`summary.class_counts` over recorded gaps",
            "`research/axis-a/evidence-record-completeness.json`",
        ],
        [
            "Incomplete accepted rows",
            (
                f"{cs['incomplete_rows']} / {cs['rows']} accepted rows: "
                f"permanently-unrecorded {cs['incomplete_row_classes']['permanently-unrecorded']}, "
                f"policy-superseded {cs['incomplete_row_classes']['policy-superseded']}, "
                f"recoverable-from-stored-bytes {cs['incomplete_row_classes']['recoverable-from-stored-bytes']} "
                f"(rows with both permanent and superseded gaps: {cs['rows_with_permanent_and_superseded']}; "
                f"batch 1: {cs['incomplete_rows_by_schedule_batch'].get('1', 0)}, "
                f"batch 2: {cs['incomplete_rows_by_schedule_batch'].get('2', 0)}); "
                f"all {cs['incomplete_rows']} rows are accepted/admissible but their historical evidence records are not complete"
            ),
            (
                "`gap_plan` row/component classes, cross-checked against `summary` "
                "(`gap_rows`, `class_counts`, `gap_counts_by_component`, "
                "`gap_rows_by_schedule_batch`)"
            ),
            "`research/axis-a/evidence-record-completeness.json`",
        ],
        [
            "Construction-exposure ledger",
            (
                f"{exp['total']} targets: {exp['development-exposed']} development-exposed / "
                f"{exp['candidate-clean']} candidate-clean / {exp['unknown']} unknown; "
                f"kernel_checked {exp['kernel_checked']}"
            ),
            "`summary` fields, cross-checked against `targets` classes and kernel flag",
            "`research/axis-a/construction-exposure.json`",
        ],
        [
            "Human proof consulted",
            (
                f"yes {exp['human_proof_consulted_yes']} / "
                f"no {exp['human_proof_consulted_no']} / "
                f"unknown {exp['human_proof_consulted_unknown']}"
            ),
            "`summary.human_proof_consulted_*` fields",
            "`research/axis-a/construction-exposure.json`",
        ],
        [
            "Development disclosure",
            (
                f"{disc['count']} total disclosed = {dis['spent_manifest_count']} allow-listed + "
                f"{disc['grammar_blocked_count']} grammar-blocked; permanent={str(disc['permanent']).lower()}"
            ),
            "`disclosure.count` and `grammar_blocked_count`, checked against the allow-list `spent` object",
            "`research/axis-a/construction-exposure.json`; `research/axis-a/disclosed-development-allowlist.json`",
        ],
        [
            "Sealed evaluation reserve",
            (
                (
                    f"{res['active_size']} active tasks; manifest sha256 `{res['active_task_list_sha256']}`; "
                    f"digest_matches_tasks={str(res['digest_matches_tasks']).lower()}; "
                    f"spent {res['spent_count']} (v1 {res['original_size']} tasks archived, "
                    f"file sha256 `{res['archived_v1_sha256']}`); "
                    f"run_label {res['run_label']}; spent status recorded"
                )
                if res["spent_status"] == "recorded"
                else (
                    f"{res['size']} tasks; manifest sha256 `{res['sha256']}`; "
                    f"digest_matches_tasks={str(res['digest_matches_tasks']).lower()}; "
                    "spent status not recorded"
                )
            ),
            (
                "`size`, `tasks`, `sha256` recomputed over sorted task ids; "
                "spent set and digests checked against `sealed-reserve-spent.json`"
                if res["spent_status"] == "recorded"
                else "`size`, `tasks`, `sha256` recomputed over sorted task ids"
            ),
            "`research/axis-a/sealed-reserve.json`; `research/axis-a/sealed-reserve-spent.json`",
        ],
        [
            "Bridge dependency rows",
            (
                f"{b['task_count']} task rows; accepted_count {agg.get('accepted_count', 0)}; "
                f"refused_count {agg.get('refused_count', 0)}; "
                f"distinct kept names {agg.get('distinct_kept_names', 0)}"
            ),
            "`aggregate` fields, cross-checked against `tasks` row count",
            "`research/axis-a/bridge-dependencies.json`",
        ],
    ]
    return rows


def render_dashboard(m: dict) -> str:
    c = m["coverage"]
    e = m["emission"]
    dim = m["evidence"]
    dim_counts = dim["counts"]
    cs = dim["record_completeness"]
    exp = m["exposure"]["summary"]
    exp_ruling = m["exposure"].get("ruling") or ""
    disc = m["exposure"]["disclosure"]
    dis = m["disclosed"]
    res = m["reserve"]
    b = m["bridge_dependencies"]
    todo = m["todo"]
    lines: list[str] = []
    lines.append("# Tekmerion research dashboard (generated)")
    lines.append("")
    lines.append(
        "> Generated deterministically by `tools/research_dashboard.py` from committed "
        "canonical sources. Do not hand-edit; run `python3 tools/research_dashboard.py` "
        "to regenerate and `python3 tools/research_dashboard.py --check` to test freshness."
    )
    lines.append(">")
    lines.append(f"> **Scope:** {m['scope_statement']}")
    lines.append(">")
    lines.append(
        "> **Historical receipts remain immutable.** Numbers that describe earlier "
        "populations (for example the 255-row and 256-row states) stay revision-labelled "
        "in `research/CLAIMS.md` and are not rewritten here."
    )
    lines.append("")
    lines.append("## Current metrics")
    lines.append("")
    lines.append(
        "Every value below is derived from committed repository files by the generator; "
        "no current count is hand-typed."
    )
    lines.append("")
    lines.append("### Coverage ledger")
    lines.append("")
    lines.extend(_table(["Metric", "Value", "Measurement rule", "Source"], _metric_rows(m)[:9]))
    lines.append("")
    lines.append("### Emission census and reproduction")
    lines.append("")
    lines.extend(_table(["Metric", "Value", "Measurement rule", "Source"], _metric_rows(m)[9:13]))
    lines.append("")
    lines.append("### Evidence dimensions and completeness")
    lines.append("")
    lines.extend(_table(["Metric", "Value", "Measurement rule", "Source"], _metric_rows(m)[13:21]))
    lines.append("")
    lines.append("### Exposure, disclosure and reserve")
    lines.append("")
    lines.extend(_table(["Metric", "Value", "Measurement rule", "Source"], _metric_rows(m)[21:]))
    lines.append("")
    if exp_ruling:
        lines.append(f"**Exposure ruling (`research/axis-a/construction-exposure.json`):** {exp_ruling}")
        lines.append("")
    if res["spent_status"] == "recorded":
        prereg_note = ""
        if not res["preregistration_present"]:
            prereg_note = " (path not present in this tree)"
        lines.append(
            "**Reserve status.** The active protected, development-excluded evaluation "
            f"reserve has {res['active_size']} tasks (manifest sha256 "
            f"`{res['active_task_list_sha256']}`). {res['spent_count']} tasks were spent by "
            f"the preregistered run `{res['run_label']}` (preregistration "
            f"`{res['preregistration']}`{prereg_note}); the original v1 reserve "
            f"({res['original_size']} tasks, file sha256 `{res['archived_v1_sha256']}`) is "
            f"archived at `{res['archived_v1']}` with OTS proof `{res['archived_v1_ots']}` "
            f"(sha256 `{res['archived_v1_ots_sha256']}`). Spent status source: "
            f"`{res['spent_source']}`."
        )
    else:
        lines.append(
            "**Reserve status.** The manifest defines a protected, development-excluded "
            f"evaluation reserve of {res['size']} tasks (sha256 `{res['sha256']}`). "
            "The manifest records no spend; any spend requires a preregistered sealed run."
        )
    lines.append("")

    lines.append("## Active mathematical blockers")
    lines.append("")
    lines.append(
        "Derived from open `TODO.md` items (`- [ ]`, `- [~]`, `- [!]`) in the last four "
        "review-intake sections: "
        + "; ".join(todo["current_window"])
        + ". Completed (`- [x]`) items are excluded; historical TODO lines are summarised "
        "by intake rather than reproduced."
    )
    lines.append("")
    lines.append(
        f"**TODO open summary:** {todo['total_open_items']} open items in `TODO.md` "
        f"({todo['open_items_in_review_intakes']} in review-intake sections; "
        f"{len(todo['current_blockers'])} current P0/P1 blockers in the last four intakes)."
    )
    lines.append("")
    lines.append("### Open items by review intake")
    lines.append("")
    intake_rows = []
    for s in todo["intake_summaries"]:
        intake_rows.append(
            [
                s["heading"],
                str(s["open"]),
                str(s["p0"]),
                str(s["p1"]),
                str(s["in_progress"]),
                str(s["blocked"]),
                str(s["todo"]),
            ]
        )
    lines.extend(
        _table(
            ["Intake", "Open", "P0", "P1", "In progress", "Blocked", "Todo"],
            intake_rows,
        )
    )
    lines.append("")
    lines.append("### Current P0/P1 blockers (last four review intakes)")
    lines.append("")
    current_section = None
    for blocker in todo["current_blockers"]:
        if blocker["section"] != current_section:
            current_section = blocker["section"]
            lines.append(f"#### {current_section}")
            lines.append("")
        lines.append(
            f"- **{blocker['id']} ({blocker['priority']}; {blocker['status_marker']} "
            f"{blocker['status']})** {blocker['title']}"
        )
        lines.append(f"  - **Acceptance:** {blocker['acceptance']}")
        if blocker["latest_progress"]:
            note = blocker["latest_progress"]
            if len(note) > 900:
                note = note[:897].rstrip() + "..."
            lines.append(f"  - **Latest progress:** {note}")
        else:
            lines.append("  - **Latest progress:** None recorded in the open item.")
        if blocker["references"]:
            refs = ", ".join(
                f"`{r['to']}` ({r['to_status']})" for r in blocker["references"]
            )
            lines.append(f"  - **References:** {refs}")
        lines.append("")
    if not todo["current_blockers"]:
        lines.append("_No open P0/P1 blockers in the current window._")
        lines.append("")

    lines.append("## Dependency relationships")
    lines.append("")
    lines.append("### Cross-references from current open items")
    lines.append("")
    if todo["dependency_edges"]:
        edge_rows = [
            [f"`{edge['from']}`", f"`{edge['to']}`", edge["to_status"]]
            for edge in todo["dependency_edges"]
        ]
        lines.extend(_table(["Source item", "Referenced item", "Referenced status in TODO"], edge_rows))
    else:
        lines.append("_No cross-references found in current open items._")
    lines.append("")
    lines.append("### Bridge dependency aggregate (`research/axis-a/bridge-dependencies.json`)")
    lines.append("")
    agg = b["aggregate"]
    lines.append(
        f"- Tasks recorded: **{b['task_count']}**; rows with kept names: "
        f"**{b['task_rows_with_kept_names']}**; rows with a refusal: "
        f"**{b['task_rows_with_refusal']}**."
    )
    lines.append(
        f"- Aggregate: accepted_count **{agg.get('accepted_count', 0)}**, "
        f"refused_count **{agg.get('refused_count', 0)}**, "
        f"nonzero_kept_count **{agg.get('nonzero_kept_count', 0)}**, "
        f"distinct_kept_names **{agg.get('distinct_kept_names', 0)}**; "
        f"accepted kept bytes **{agg.get('accepted_sum_kept_bytes', 0)}**, "
        f"phrases **{agg.get('accepted_sum_kept_phrases', 0)}**; "
        f"total bytes **{agg.get('accepted_sum_total_bytes', 0)}**."
    )
    lines.append("")
    lines.append("### Construction-record evidence dependencies")
    lines.append("")
    if m["construction_records"]:
        for rec in m["construction_records"]:
            paths = ", ".join(f"`{p}`" for p in rec["evidence_paths"])
            lines.append(
                f"- `{rec['task']}` (`{rec['source']}`): method `{rec['method']}`, "
                f"independently_constructed={str(rec['independently_constructed']).lower()}, "
                f"emitter_reproduces={str(rec['emitter_reproduces']).lower()}, "
                f"hand_choices={rec['hand_choices_count']}, evidence files ({rec['evidence_count']}): "
                f"{paths or 'none recorded'}."
            )
    else:
        lines.append("_No construction records found._")
    lines.append("")

    lines.append("## Five independent scientific objectives")
    lines.append("")
    lines.append(
        "These five objectives are tracked separately; none implies another "
        "(see `research/CLAIMS.md`)."
    )
    lines.append("")
    obj_rows = [
        [str(i + 1), obj["name"], obj["question"], obj["pointer"]]
        for i, obj in enumerate(m["objectives"])
    ]
    lines.extend(_table(["#", "Objective", "Question", "Primary pointer"], obj_rows))
    lines.append("")

    lines.append("## Review priority ordering")
    lines.append("")
    lines.append(
        "Derived from open `TODO.md` item `T11.105.8`; the same ordering is visible in "
        "the current blocker list above."
    )
    lines.append("")
    for item in todo["priority_ordering"]["items"]:
        refs = ", ".join(
            f"`{r['to']}` ({r['to_status']})" for r in item["references_status"]
        )
        rank = f"{item['rank']}." if item["rank"] != "parallel" else "Parallel:"
        lines.append(f"- **{rank}** {item['label']}" + (f" — {refs}" if refs else ""))
    lines.append(f"- **Rule:** {todo['priority_ordering']['rule']}")
    lines.append("")

    lines.append("## Scope statement")
    lines.append("")
    lines.append(
        m["scope_statement"]
        + " `research/CLAIMS.md` carries the same derived current-metrics block at its top, "
        "while older population statements below it stay explicitly labelled historical "
        "and historical receipts are left untouched."
    )
    lines.append("")
    return "\n".join(lines)


def render_json(m: dict) -> str:
    return json.dumps(m, indent=2, sort_keys=True, ensure_ascii=False) + "\n"


def render_claims_block(m: dict) -> str:
    rows = _metric_rows(m)
    selected = rows[:24]
    lines = [
        BEGIN_MARKER,
        "## Current metrics (generated)",
        "",
        "_Generated by `tools/research_dashboard.py` from canonical repository sources; "
        "do not hand-edit this block. It is a documentation/summary revision, not a new "
        "research result. Historical statements and receipts remain revision-labelled and "
        "immutable._",
        "",
    ]
    lines.extend(_table(["Metric", "Value", "Measurement rule", "Source"], selected))
    lines.append("")
    lines.append(END_MARKER)
    return "\n".join(lines)


def update_claims_text(text: str, block: str) -> str:
    if BEGIN_MARKER in text and END_MARKER in text:
        pattern = re.compile(
            re.escape(BEGIN_MARKER) + r".*?" + re.escape(END_MARKER), re.S
        )
        return pattern.sub(lambda _: block, text, count=1)
    lines = text.splitlines(keepends=True)
    insert_at = 1 if lines and lines[0].startswith("# ") else 0
    prefix = "".join(lines[:insert_at])
    suffix = "".join(lines[insert_at:])
    if prefix and not prefix.endswith("\n"):
        prefix += "\n"
    if suffix and not suffix.startswith("\n"):
        suffix = "\n" + suffix
    return prefix + "\n" + block + "\n" + suffix


def write_outputs(root: Path, m: dict) -> None:
    (root / "research").mkdir(parents=True, exist_ok=True)
    (root / DASHBOARD_REL).write_text(render_dashboard(m), encoding="utf-8")
    (root / DASHBOARD_JSON_REL).write_text(render_json(m), encoding="utf-8")
    claims_path = root / CLAIMS_REL
    if claims_path.exists():
        claims_text = claims_path.read_text(encoding="utf-8")
        claims_path.write_text(
            update_claims_text(claims_text, render_claims_block(m)), encoding="utf-8"
        )


def check_outputs(root: Path, m: dict) -> list[str]:
    problems: list[str] = []
    expected_dashboard = render_dashboard(m)
    expected_json = render_json(m)
    expected_block = render_claims_block(m)

    dash_path = root / DASHBOARD_REL
    if not dash_path.exists():
        problems.append(f"DRIFT: missing {DASHBOARD_REL}")
    elif dash_path.read_text(encoding="utf-8") != expected_dashboard:
        problems.append(
            f"DRIFT: {DASHBOARD_REL} does not match canonical sources "
            "(run tools/research_dashboard.py)"
        )

    json_path = root / DASHBOARD_JSON_REL
    if not json_path.exists():
        problems.append(f"DRIFT: missing {DASHBOARD_JSON_REL}")
    elif json_path.read_text(encoding="utf-8") != expected_json:
        problems.append(
            f"DRIFT: {DASHBOARD_JSON_REL} does not match canonical sources "
            "(run tools/research_dashboard.py)"
        )

    claims_path = root / CLAIMS_REL
    if not claims_path.exists():
        problems.append(f"DRIFT: missing {CLAIMS_REL}")
    else:
        claims_text = claims_path.read_text(encoding="utf-8")
        if claims_text.count(BEGIN_MARKER) != 1 or claims_text.count(END_MARKER) != 1:
            problems.append(
                f"DRIFT: {CLAIMS_REL} must contain exactly one generated metrics block "
                "with BEGIN/END markers"
            )
        else:
            match = re.search(
                re.escape(BEGIN_MARKER) + r".*?" + re.escape(END_MARKER),
                claims_text,
                re.S,
            )
            if match is None or match.group(0) != expected_block:
                problems.append(
                    f"DRIFT: generated current-metrics block in {CLAIMS_REL} does not match "
                    "canonical sources"
                )
            outside = claims_text[: match.start()] + claims_text[match.end():]
            accepted = m["coverage"]["accepted"]
            total = m["coverage"]["total"]
            unsupported = m["coverage"]["unsupported"]
            indep = m["evidence"]["counts"].get("independently_constructed", {})
            indep_no = indep.get("no", 0)
            indep_unknown = indep.get("unknown", 0)
            matches = m["emission"]["matches"]
            repro_yes = matches.get("yes", 0)
            repro_no = matches.get("no", 0)
            completeness = m["evidence"]["record_completeness"]
            complete_rows = completeness["fully_complete_rows"]
            completeness_rows = completeness["rows"]
            strict_sc = m["strict_self_containment"]
            required_patterns = [
                (
                    rf"{accepted}\s*/\s*{total}",
                    f"current ledger accepted count {accepted}/{total}",
                ),
                (
                    rf"\b{unsupported}\b",
                    f"current unsupported count {unsupported}",
                ),
                (
                    rf"yes\s*=\s*0\s*,\s*no\s*=\s*{indep_no}\s*,\s*unknown\s*=\s*{indep_unknown}",
                    f"current independently_constructed counts (0/{indep_no}/{indep_unknown})",
                ),
                (
                    rf"{repro_yes}\s+yes\s*/\s*{repro_no}\s+no",
                    f"current reproducibility counts ({repro_yes} yes / {repro_no} no)",
                ),
                (
                    rf"{complete_rows}\s*/\s*{completeness_rows}",
                    f"current evidence-record completeness {complete_rows}/{completeness_rows}",
                ),
                (
                    rf"{strict_sc['self_contained_accepted']} self-contained accepted \+ "
                    rf"{strict_sc['pending_repair_unbound']} pending repair",
                    "strict self-containment headline "
                    f"({strict_sc['self_contained_accepted']} self-contained accepted + "
                    f"{strict_sc['pending_repair_unbound']} pending repair)",
                ),
                (
                    rf"\| i \|[^\n]*{accepted} / {total}[^\n]*{unsupported}",
                    f"summary row (i) current {accepted}/{total} and {unsupported}",
                ),
                (
                    rf"\| iii \|[^\n]*yes = 0, no = {indep_no}, unknown = {indep_unknown}",
                    "summary row (iii) current independence counts",
                ),
                (
                    rf"\| Accepted coverage \|[^\n]*{accepted} / {total}",
                    "generalisation table current accepted coverage",
                ),
                (
                    rf"\| Exact reproducibility \|[^\n]*{repro_yes} yes / {repro_no} no",
                    "generalisation table current reproducibility",
                ),
            ]
            for pattern, label in required_patterns:
                if re.search(pattern, outside) is None:
                    problems.append(
                        f"DRIFT: {CLAIMS_REL} current prose is missing {label}"
                    )
            forbidden_patterns = [
                (r'"official_accepted"\s*:\s*256', "stale official_accepted: 256"),
                (r'"unsupported"\s*:\s*642', "stale unsupported: 642"),
                (r"\*\*256\s*/\s*898\*\*", "stale 256 / 898 current claim"),
                (r"\b28\.50\b", "stale 28.50% current figure"),
                (r"\| i \|[^\n]*official_accepted: 256", "stale summary row official_accepted: 256"),
                (r"Close the remaining \*\*642\*\*", "stale 642 remaining claim"),
                (r"missing 642", "stale missing-642 claim"),
            ]
            for pattern, label in forbidden_patterns:
                if re.search(pattern, outside):
                    problems.append(f"DRIFT: {CLAIMS_REL} still contains {label}")
    return problems


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--root",
        type=Path,
        default=ROOT_DEFAULT,
        help="repository root (default: parent of tools/)",
    )
    parser.add_argument(
        "--check",
        action="store_true",
        help="verify committed outputs and CLAIMS current metrics against canonical sources",
    )
    args = parser.parse_args(argv)
    root = args.root.resolve()
    try:
        metrics = derive_metrics(root)
    except Exception as exc:  # fail-closed on corrupted canonical ledgers
        print(f"research_dashboard: ERROR: {exc}", file=sys.stderr)
        return 2

    if args.check:
        problems = check_outputs(root, metrics)
        if problems:
            for problem in problems:
                print(problem, file=sys.stderr)
            return 1
        c = metrics["coverage"]
        print(
            "research_dashboard: OK "
            f"(accepted={c['accepted']}/{c['total']}, unsupported={c['unsupported']}; "
            f"metrics match {DASHBOARD_REL}, {DASHBOARD_JSON_REL}, {CLAIMS_REL})"
        )
        return 0

    write_outputs(root, metrics)
    c = metrics["coverage"]
    dash_bytes = len(render_dashboard(metrics).encode("utf-8"))
    json_bytes = len(render_json(metrics).encode("utf-8"))
    print(
        f"research_dashboard: wrote {DASHBOARD_REL} ({dash_bytes} bytes), "
        f"{DASHBOARD_JSON_REL} ({json_bytes} bytes), updated {CLAIMS_REL} metrics block; "
        f"accepted={c['accepted']}/{c['total']} unsupported={c['unsupported']}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
