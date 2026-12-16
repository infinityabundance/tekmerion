#!/usr/bin/env python3
"""Generate the machine-readable sealed-evaluation report.

Reads only recorded files under the repository root and writes:

  research/axis-a/sealed-report.json
  research/axis-a/sealed-report.md

Every number is derived from the records.  No timestamp, no environment data
and no unordered container is written, so a rerun on unchanged inputs is
byte-identical.  The canonical emission outcome is ``emitted`` (an answer was
emitted; not a proof).  Historical CSVs that spell the same outcome ``proved``
are read as legacy aliases for ``emitted`` internally.  A recorded
inconsistency (for example, a row whose observed_outcome is ``emitted`` but
whose answer digest is empty) is a hard data error: the tool prints the
offending row and exits non-zero instead of smoothing it away.
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import json
import re
import sys
from collections import Counter, defaultdict
from collections.abc import Iterable
from decimal import Decimal, InvalidOperation
from pathlib import Path

PROTOCOL = "tekmerion-sealed-report"
VERSION = 1
TOOL = "tools/sealed_report.py"

# The five refusal stages required by the deliverable.  ``emit`` is present in
# the census stage_order but did not occur; a stage outside this tuple is an
# input inconsistency rather than a silently dropped class.
REFUSAL_STAGES = ("parse", "registry", "structure", "close", "unknown")

DEFAULT_JSON = "research/axis-a/sealed-report.json"
DEFAULT_MD = "research/axis-a/sealed-report.md"

# Preregistration of the next blind population.  The plan is data, not a run:
# the report only names it in the fixture statement and the tests validate it.
POPULATION3_PLAN = "research/sealed/population3-plan.json"
POPULATION3_SCHEMA = "tekmerion-sealed-population3-preregistration"
POPULATION3_LEDGER = "research/sealed/coverage-at-freeze.csv"
POPULATION3_QUERY_SOURCE = "problems.json#query"

SYNTHESIS_STATEMENT = (
    "No result on these populations counts as independent synthesis: every target, "
    "answer and refusal is already published, so each population is a development "
    "fixture. An independent-synthesis claim requires a fresh population selected "
    "and frozen before any receipt naming its ops is written "
    "(research/sealed/population3-plan.md)."
)

# Primary record + census per population, in fixed order.
POPULATIONS = (
    {
        "name": "pilot",
        "results": "research/axis-a/sealed-results.csv",
        "census": "research/axis-a/sealed-refusals.json",
    },
    {
        "name": "population2",
        "results": "research/axis-a/sealed-results-population2-sealedguard2.csv",
        "census": "research/sealed/population2/sealed-refusals-sealedguard2.json",
    },
)

# Additional input used as a cross-check: the earlier population-2 run.  It is
# allowed to differ only in run metadata (duration_s, detail); outcome-bearing
# fields must agree with the sealedguard2 file.
POP2_CROSS_CHECK = {
    "population": "population2",
    "primary": "research/axis-a/sealed-results-population2-sealedguard2.csv",
    "other": "research/axis-a/sealed-results-population2.csv",
}

CROSS_CHECK_FIELDS = (
    "task",
    "arch",
    "status",
    "expected_outcome",
    "observed_outcome",
    "correct",
    "exit_code",
    "object_sha256",
    "statement_sha256",
    "validation_proof_sha256",
    "answer_sha256",
)

# Fixed source order.  The digest below is computed over this exact list.
SOURCES = (
    "research/axis-a/sealed-results.csv",
    "research/axis-a/sealed-results-population2.csv",
    "research/axis-a/sealed-results-population2-sealedguard2.csv",
    "research/axis-a/sealed-refusals.json",
    "research/sealed/population2/sealed-refusals-sealedguard2.json",
    "research/receipts/xcii481-sealed-pilot.md",
    "research/receipts/xcii486-sealed-refusals.md",
    "research/receipts/xcii527-sealed-population2-run.md",
    "research/receipts/xcii529-guard-grammar.md",
    "research/sealed/population2/harness-manifest.json",
    "research/axis-a/coverage.csv",
)


OBJECT_PATH_RE = re.compile(r'(?:/[^\s"]+)+\.o')

#: Canonical emission outcomes.  ``emitted`` is an answer emission, not a
#: kernel proof.  Historical result CSVs used ``proved`` for the same event;
#: that spelling is accepted only as a legacy input alias and normalised here.
CANONICAL_OUTCOMES = ("emitted", "refused", "crashed")
LEGACY_OUTCOME_ALIASES = {"proved": "emitted"}


def canonical_outcome(value: str) -> str:
    """Return the canonical emission outcome, accepting the legacy alias."""
    raw = (value or "").strip()
    return LEGACY_OUTCOME_ALIASES.get(raw, raw)


def normalize_reason(reason: str, task: str) -> str:
    """Collapse the per-target parts of a reason so equal classes count together."""
    text = reason.replace(task, "<task>")
    return OBJECT_PATH_RE.sub("<object>", text)


class ReportInputError(Exception):
    """Raised only if the output could not be written."""


class PlanValidationError(ValueError):
    """Raised when the population-3 preregistration is not executable as written."""


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def sha256_text(text: str) -> str:
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def read_sources(root: Path, errors: list[str]) -> list[dict]:
    out = []
    for rel in SOURCES:
        path = root / rel
        if not path.is_file():
            errors.append(f"missing source: {rel}")
            continue
        out.append(
            {
                "path": rel,
                "bytes": path.stat().st_size,
                "sha256": sha256_file(path),
            }
        )
    return out


def generated_from(sources: list[dict]) -> str:
    payload = "".join(f"{s['path']}:{s['sha256']}\n" for s in sources)
    return sha256_text(payload)


def read_csv(path: Path, rel: str, errors: list[str]) -> list[dict]:
    if not path.is_file():
        errors.append(f"missing results csv: {rel}")
        return []
    rows = []
    with path.open("r", encoding="utf-8", newline="") as fh:
        reader = csv.DictReader(fh)
        required = {
            "task",
            "arch",
            "status",
            "expected_outcome",
            "observed_outcome",
            "correct",
            "exit_code",
            "duration_s",
            "object_sha256",
            "statement_sha256",
            "validation_proof_sha256",
            "answer_sha256",
        }
        missing = sorted(required - set(reader.fieldnames or ()))
        if missing:
            errors.append(f"{rel}: missing columns: {', '.join(missing)}")
            return []
        for line_no, row in enumerate(reader, start=2):
            row["_line"] = line_no
            row["_file"] = rel
            rows.append(row)
    return rows


def read_census(path: Path, rel: str, errors: list[str]) -> dict[str, dict]:
    if not path.is_file():
        errors.append(f"missing census json: {rel}")
        return {}
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except json.JSONDecodeError as exc:
        errors.append(f"{rel}: invalid JSON: {exc}")
        return {}
    tasks = data.get("tasks")
    if not isinstance(tasks, list):
        errors.append(f"{rel}: 'tasks' is not a list")
        return {}
    out = {}
    for entry in tasks:
        task = entry.get("task")
        if not isinstance(task, str) or not task:
            errors.append(f"{rel}: census entry without a task id")
            continue
        if task in out:
            errors.append(f"{rel}: duplicate census task: {task}")
            continue
        out[task] = entry
    return out


def read_coverage(path: Path, rel: str, errors: list[str]) -> dict[str, dict]:
    if not path.is_file():
        errors.append(f"missing coverage csv: {rel}")
        return {}
    out: dict[str, dict] = {}
    with path.open("r", encoding="utf-8", newline="") as fh:
        reader = csv.DictReader(fh)
        required = {"task", "arch", "op", "family"}
        missing = sorted(required - set(reader.fieldnames or ()))
        if missing:
            errors.append(f"{rel}: missing columns: {', '.join(missing)}")
            return {}
        for line_no, row in enumerate(reader, start=2):
            task = (row.get("task") or "").strip()
            if not task:
                errors.append(f"{rel}: row {line_no}: empty task")
                continue
            if task in out:
                errors.append(f"{rel}: duplicate coverage task: {task}")
                continue
            out[task] = row
    return out


def parse_duration(row: dict, errors: list[str]) -> Decimal:
    rel, line = row["_file"], row["_line"]
    raw = (row.get("duration_s") or "").strip()
    try:
        value = Decimal(raw)
    except (InvalidOperation, ValueError):
        errors.append(f"{rel}: row {line} task {row['task']}: invalid duration_s {raw!r}")
        return Decimal(0)
    if value < 0:
        errors.append(f"{rel}: row {line} task {row['task']}: negative duration_s {raw!r}")
    return value


def validate_population(
    pop: dict, rows: list[dict], census: dict[str, dict], coverage: dict[str, dict], errors: list[str]
) -> None:
    name = pop["name"]
    results_rel = pop["results"]
    census_rel = pop["census"]

    seen_tasks: set[str] = set()
    for row in rows:
        task = row["task"]
        rel, line = row["_file"], row["_line"]
        if task in seen_tasks:
            errors.append(f"{rel}: row {line} duplicate task: {task}")
        seen_tasks.add(task)

        raw_outcome = (row.get("observed_outcome") or "").strip()
        outcome = canonical_outcome(raw_outcome)
        raw_expected = (row.get("expected_outcome") or "").strip()
        expected = canonical_outcome(raw_expected)
        correct_raw = (row.get("correct") or "").strip().lower()
        if correct_raw not in {"true", "false"}:
            errors.append(f"{rel}: row {line} task {task}: correct must be true/false, got {correct_raw!r}")
        is_correct = correct_raw == "true"
        if outcome not in CANONICAL_OUTCOMES:
            errors.append(f"{rel}: row {line} task {task}: unknown observed_outcome {raw_outcome!r}")
        if expected not in CANONICAL_OUTCOMES:
            errors.append(f"{rel}: row {line} task {task}: unknown expected_outcome {raw_expected!r}")
        if is_correct != (outcome == expected):
            errors.append(
                f"{rel}: row {line} task {task}: correct={correct_raw} disagrees with "
                f"observed_outcome={outcome!r} / expected_outcome={expected!r}"
            )

        digest = (row.get("answer_sha256") or "").strip()
        if outcome == "emitted" and not digest:
            errors.append(
                f"{rel}: row {line} task {task}: DATA ERROR: observed 'emitted' but "
                "answer_sha256 is empty (not smoothed)"
            )
        if digest and outcome != "emitted":
            errors.append(
                f"{rel}: row {line} task {task}: answer_sha256 is present but "
                f"observed_outcome={outcome!r}"
            )

        if task not in coverage:
            errors.append(f"{results_rel}: task {task} is absent from research/axis-a/coverage.csv")
        else:
            cov_arch = (coverage[task].get("arch") or "").strip()
            row_arch = (row.get("arch") or "").strip()
            if cov_arch and row_arch and cov_arch != row_arch:
                errors.append(
                    f"{results_rel}: task {task}: arch={row_arch!r} disagrees with "
                    f"coverage arch={cov_arch!r}"
                )

        if outcome == "refused":
            entry = census.get(task)
            if entry is None:
                errors.append(f"{census_rel}: task {task} is refused but absent from the census")
                continue
            stage = entry.get("stage")
            if stage not in REFUSAL_STAGES:
                errors.append(
                    f"{census_rel}: task {task}: stage {stage!r} is outside "
                    f"{', '.join(REFUSAL_STAGES)}"
                )
            try:
                answer_bytes = int(entry.get("answer_bytes", 0))
            except (TypeError, ValueError):
                errors.append(f"{census_rel}: task {task}: non-integer answer_bytes {entry.get('answer_bytes')!r}")
                answer_bytes = 0
            if answer_bytes < 0:
                errors.append(f"{census_rel}: task {task}: negative answer_bytes {answer_bytes}")
            census_digest = (entry.get("answer_sha256") or "").strip()
            if answer_bytes > 0 and not census_digest:
                errors.append(f"{census_rel}: task {task}: answer_bytes={answer_bytes} but answer_sha256 is empty")
            if census_digest and answer_bytes == 0:
                errors.append(f"{census_rel}: task {task}: answer_sha256 present but answer_bytes=0")
            if outcome == "refused" and (answer_bytes != 0 or census_digest):
                errors.append(
                    f"{census_rel}: task {task}: refused row records an answer "
                    f"(answer_bytes={answer_bytes})"
                )
            try:
                if int(row.get("exit_code", "")) != int(entry.get("exit_code", "")):
                    errors.append(
                        f"{census_rel}: task {task}: exit_code {entry.get('exit_code')!r} "
                        f"disagrees with CSV {row.get('exit_code')!r}"
                    )
            except (TypeError, ValueError):
                errors.append(f"{census_rel}: task {task}: non-integer exit_code")

    # Every census entry must belong to this population.
    extra = sorted(set(census) - seen_tasks)
    for task in extra:
        errors.append(f"{census_rel}: census task {task} is absent from {results_rel}")


def aggregate_population(
    pop: dict,
    rows: list[dict],
    census: dict[str, dict],
    coverage: dict[str, dict],
    errors: list[str],
) -> dict:
    counts = Counter(canonical_outcome(row.get("observed_outcome") or "") for row in rows)
    emitted = counts.get("emitted", 0)
    refused = counts.get("refused", 0)
    crashed = counts.get("crashed", 0)

    expectation_correct = sum(1 for row in rows if (row.get("correct") or "").strip().lower() == "true")

    stage_counts = {stage: 0 for stage in REFUSAL_STAGES}
    reason_counts: Counter[tuple[str, str]] = Counter()
    reason_class_counts: Counter[tuple[str, str]] = Counter()
    answer_bearing_targets = 0
    answer_bytes_total = 0
    answer_bytes_by_target: dict[str, int] = {}

    for row in rows:
        task = row["task"]
        outcome = canonical_outcome(row.get("observed_outcome") or "")
        digest = (row.get("answer_sha256") or "").strip()
        if digest:
            answer_bearing_targets += 1
        entry = census.get(task, {})
        if outcome == "refused" and entry:
            stage = entry.get("stage")
            if stage in stage_counts:
                stage_counts[stage] += 1
            reason = str(entry.get("reason", ""))
            reason_counts[(str(stage), reason)] += 1
            reason_class_counts[(str(stage), normalize_reason(reason, task))] += 1
        try:
            nbytes = int(entry.get("answer_bytes", 0)) if entry else 0
        except (TypeError, ValueError):
            nbytes = 0
        answer_bytes_total += nbytes
        if digest:
            answer_bytes_by_target[task] = nbytes

    reasons = [
        {"stage": stage, "reason": reason, "count": count}
        for (stage, reason), count in sorted(
            reason_counts.items(), key=lambda kv: (REFUSAL_STAGES.index(kv[0][0]) if kv[0][0] in REFUSAL_STAGES else 99, -kv[1], kv[0][1])
        )
    ]
    reason_classes = [
        {"stage": stage, "reason": reason, "count": count}
        for (stage, reason), count in sorted(
            reason_class_counts.items(), key=lambda kv: (REFUSAL_STAGES.index(kv[0][0]) if kv[0][0] in REFUSAL_STAGES else 99, -kv[1], kv[0][1])
        )
    ]

    durations = [parse_duration(row, errors) for row in rows]
    total_duration = sum(durations, Decimal(0))
    mean_duration = (total_duration / len(rows)) if rows else Decimal(0)

    # Cross-family view.  Coverage is the only source of op/family metadata.
    family_to_stages: dict[str, Counter] = defaultdict(Counter)
    family_to_arches: dict[str, set] = defaultdict(set)
    family_targets: Counter[str] = Counter()
    ops: set[str] = set()
    families: set[str] = set()
    arches: set[str] = set()
    tasks_with_empty_family = 0
    for row in rows:
        task = row["task"]
        cov = coverage.get(task, {})
        op = (cov.get("op") or "").strip()
        family = (cov.get("family") or "").strip()
        arch = (row.get("arch") or cov.get("arch") or "").strip()
        if op:
            ops.add(op)
        if family:
            families.add(family)
        else:
            tasks_with_empty_family += 1
        if arch:
            arches.add(arch)
        key = family or "(none)"
        family_to_arches[key].add(arch)
        family_targets[key] += 1
        outcome = canonical_outcome(row.get("observed_outcome") or "")
        entry = census.get(task, {})
        if outcome == "refused" and entry and entry.get("stage") in REFUSAL_STAGES:
            family_to_stages[key][entry["stage"]] += 1

    family_blocks = {}
    for family in sorted(family_to_stages):
        family_blocks[family] = {
            "targets": family_targets[family],
            "arches": sorted(a for a in family_to_arches[family] if a),
            "refusal_classes": {
                stage: family_to_stages[family].get(stage, 0) for stage in REFUSAL_STAGES
            },
        }

    shared_two = [
        stage
        for stage in REFUSAL_STAGES
        if sum(1 for f in family_to_stages if family_to_stages[f].get(stage, 0) > 0) >= 2
    ]
    shared_all = [
        stage
        for stage in REFUSAL_STAGES
        if family_to_stages and all(family_to_stages[f].get(stage, 0) > 0 for f in family_to_stages)
    ]

    return {
        "results": pop["results"],
        "census": pop["census"],
        "targets": len(rows),
        "emitted": emitted,
        "refused": refused,
        "crashed": crashed,
        "expectation_correct": expectation_correct,
        "single_attempt_success": emitted,
        "budget_constrained_success": None,
        "budget_constrained_success_basis": (
            "not recorded: each target was exercised once at the recorded 8G cap; "
            "no larger-budget run exists in the sealed records"
        ),
        "dependency_closed": 0 if answer_bearing_targets == 0 else None,
        "dependency_closed_basis": (
            "no answer was emitted, so there is no certificate to dependency-close"
            if answer_bearing_targets == 0
            else "not recorded for the emitted answers"
        ),
        "answer_bearing_targets": answer_bearing_targets,
        "answer_bytes_total": answer_bytes_total,
        "answer_bytes_by_target": dict(sorted(answer_bytes_by_target.items())),
        "cost": {
            "total_duration_s": float(total_duration),
            "mean_duration_s": float(mean_duration),
        },
        "refusal_classes_by_stage": stage_counts,
        "refusal_reasons": reasons,
        "refusal_reason_classes": reason_classes,
        "independence": {
            "independent_synthesis": False,
            "strict_blind_population": False,
            "checked_theorem": False,
            "route_selection_independence": False,
            "reasons": {
                "independent_synthesis": (
                    "targets are drawn from the s2n-bignum benchmark dataset and accepted-family "
                    "ops; no independently written implementation population"
                ),
                "strict_blind_population": (
                    "the population is capped by the unique-(op,family) selection rule, so it is "
                    "not strict-blind (T11.86.1.3 boundary)"
                ),
                "checked_theorem": (
                    f"no kernel verdict exists for any emitted answer; {answer_bearing_targets} "
                    "answer(s) were emitted in this population"
                ),
                "route_selection_independence": (
                    "route and refusal stages are recorded from the emitter/census, not selected "
                    "independently of the construction engine"
                ),
            },
        },
        "cross_family": {
            "distinct_ops": sorted(ops),
            "distinct_families": sorted(families),
            "distinct_arches": sorted(arches),
            "distinct_op_count": len(ops),
            "distinct_family_count": len(families),
            "distinct_arch_count": len(arches),
            "tasks_with_empty_family": tasks_with_empty_family,
            "families": family_blocks,
            "shared_refusal_classes_at_least_two_families": shared_two,
            "shared_refusal_classes_all_families": shared_all,
            "shared_refusal_class_count": len(shared_two),
        },
    }


def cross_check_pop2(root: Path, rows_by_results: dict[str, list[dict]], errors: list[str]) -> dict:
    primary_rel = POP2_CROSS_CHECK["primary"]
    other_rel = POP2_CROSS_CHECK["other"]
    primary = rows_by_results.get(primary_rel, [])
    other = rows_by_results.get(other_rel, [])
    p = {row["task"]: row for row in primary}
    o = {row["task"]: row for row in other}
    differing = []
    for task in sorted(set(p) | set(o)):
        if task not in p or task not in o:
            differing.append({"task": task, "field": "presence", "primary": task in p, "other": task in o})
            continue
        for field in CROSS_CHECK_FIELDS:
            if (p[task].get(field) or "").strip() != (o[task].get(field) or "").strip():
                differing.append(
                    {
                        "task": task,
                        "field": field,
                        "primary": p[task].get(field),
                        "other": o[task].get(field),
                    }
                )
    if differing:
        for item in differing:
            errors.append(
                f"{other_rel}: cross-check disagreement with {primary_rel}: "
                f"{item['task']} field {item['field']}"
            )
    return {
        "primary": primary_rel,
        "other": other_rel,
        "compared_fields": list(CROSS_CHECK_FIELDS),
        "identical_outcomes": not differing,
        "differences": differing,
    }


def total_report(populations: dict[str, dict]) -> dict:
    stage_totals = {stage: 0 for stage in REFUSAL_STAGES}
    reason_totals: Counter[tuple[str, str]] = Counter()
    reason_class_totals: Counter[tuple[str, str]] = Counter()
    family_to_stages: dict[str, Counter] = defaultdict(Counter)
    ops: set[str] = set()
    families: set[str] = set()
    arches: set[str] = set()
    for pop in populations.values():
        for stage in REFUSAL_STAGES:
            stage_totals[stage] += pop["refusal_classes_by_stage"][stage]
        for item in pop["refusal_reasons"]:
            reason_totals[(item["stage"], item["reason"])] += item["count"]
        for item in pop["refusal_reason_classes"]:
            reason_class_totals[(item["stage"], item["reason"])] += item["count"]
        ops.update(pop["cross_family"]["distinct_ops"])
        families.update(pop["cross_family"]["distinct_families"])
        arches.update(pop["cross_family"]["distinct_arches"])
        for family, block in pop["cross_family"]["families"].items():
            for stage in REFUSAL_STAGES:
                family_to_stages[family][stage] += block["refusal_classes"][stage]

    reasons = [
        {"stage": stage, "reason": reason, "count": count}
        for (stage, reason), count in sorted(
            reason_totals.items(),
            key=lambda kv: (REFUSAL_STAGES.index(kv[0][0]) if kv[0][0] in REFUSAL_STAGES else 99, -kv[1], kv[0][1]),
        )
    ]
    reason_classes = [
        {"stage": stage, "reason": reason, "count": count}
        for (stage, reason), count in sorted(
            reason_class_totals.items(),
            key=lambda kv: (REFUSAL_STAGES.index(kv[0][0]) if kv[0][0] in REFUSAL_STAGES else 99, -kv[1], kv[0][1]),
        )
    ]
    shared_two = [
        stage
        for stage in REFUSAL_STAGES
        if sum(1 for f in family_to_stages if family_to_stages[f].get(stage, 0) > 0) >= 2
    ]
    shared_all = [
        stage
        for stage in REFUSAL_STAGES
        if family_to_stages and all(family_to_stages[f].get(stage, 0) > 0 for f in family_to_stages)
    ]
    answer_bytes = sum(p["answer_bytes_total"] for p in populations.values())
    answer_bearing = sum(p["answer_bearing_targets"] for p in populations.values())
    return {
        "targets": sum(p["targets"] for p in populations.values()),
        "emitted": sum(p["emitted"] for p in populations.values()),
        "refused": sum(p["refused"] for p in populations.values()),
        "crashed": sum(p["crashed"] for p in populations.values()),
        "expectation_correct": sum(p["expectation_correct"] for p in populations.values()),
        "single_attempt_success": sum(p["single_attempt_success"] for p in populations.values()),
        "budget_constrained_success": None,
        "budget_constrained_success_basis": (
            "not recorded in any population: every target was exercised once at the recorded 8G cap"
        ),
        "dependency_closed": 0 if answer_bearing == 0 else None,
        "dependency_closed_basis": (
            "no answer was emitted in either population, so there is no certificate to dependency-close"
            if answer_bearing == 0
            else "not recorded for the emitted answers"
        ),
        "answer_bearing_targets": answer_bearing,
        "answer_bytes_total": answer_bytes,
        "cost": {
            "total_duration_s": float(
                sum(Decimal(str(p["cost"]["total_duration_s"])) for p in populations.values())
            ),
            "mean_duration_s": float(
                sum(Decimal(str(p["cost"]["total_duration_s"])) for p in populations.values())
                / sum(p["targets"] for p in populations.values())
            )
            if sum(p["targets"] for p in populations.values())
            else 0.0,
        },
        "refusal_classes_by_stage": stage_totals,
        "refusal_reasons": reasons,
        "refusal_reason_classes": reason_classes,
        "independence": {
            "independent_synthesis": False,
            "strict_blind_population": False,
            "checked_theorem": False,
            "route_selection_independence": False,
            "reasons": {
                "independent_synthesis": (
                    "all targets are drawn from the s2n-bignum benchmark dataset and accepted-family "
                    "ops; no independently written implementation population"
                ),
                "strict_blind_population": (
                    "both populations are capped by the unique-(op,family) selection rule, so neither "
                    "is strict-blind (T11.86.1.3 boundary)"
                ),
                "checked_theorem": (
                    f"no kernel verdict exists for any emitted answer; {answer_bearing} answer(s) "
                    "were emitted across both populations"
                ),
                "route_selection_independence": (
                    "route and refusal stages are recorded from the emitter/census, not selected "
                    "independently of the construction engine"
                ),
            },
        },
        "cross_family": {
            "distinct_ops": sorted(ops),
            "distinct_families": sorted(families),
            "distinct_arches": sorted(arches),
            "distinct_op_count": len(ops),
            "distinct_family_count": len(families),
            "distinct_arch_count": len(arches),
            "shared_refusal_classes_at_least_two_families": shared_two,
            "shared_refusal_classes_all_families": shared_all,
            "shared_refusal_class_count": len(shared_two),
        },
    }


def population_status(populations: dict[str, dict]) -> dict:
    """Classify every evaluated population as a development fixture.

    The block is a pure function of the aggregated populations: the status is
    fixed, ``targets`` is copied from the population total, and the reason names
    the published record.  No timestamp and no unordered container is used, so
    a rerun on unchanged inputs is byte-identical.
    """
    entries: dict[str, dict] = {}
    for name, pop in populations.items():
        entries[name] = {
            "status": "development-fixture",
            "blind": False,
            "counts_as_independent_synthesis": False,
            "targets": pop["targets"],
            "reason": (
                f"its {pop['targets']} result rows and typed refusals are published in "
                f"{pop['results']} and {pop['census']}, so it can no longer be blind"
            ),
        }
    return {
        "schema": "tekmerion-sealed-population-status",
        "version": 1,
        "populations": entries,
        "population_count": len(entries),
        "target_count": sum(pop["targets"] for pop in populations.values()),
        "statement": SYNTHESIS_STATEMENT,
    }


def load_population3_plan(root: Path) -> dict:
    """Read the population-3 preregistration, refusing an unreadable file."""
    path = root / POPULATION3_PLAN
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except OSError as exc:
        raise PlanValidationError(f"cannot read {POPULATION3_PLAN}: {exc}") from exc
    except json.JSONDecodeError as exc:
        raise PlanValidationError(f"{POPULATION3_PLAN} is not valid JSON: {exc}") from exc


def validate_population3_plan(plan: dict, selected_tasks: Iterable[str] = ()) -> None:
    """Refuse a preregistration that is malformed or overlaps the exclusion set.

    The plan is the contract for a future blind population.  The selection
    inputs must be the frozen ledger and the freeze-epoch touched set, the query
    source must be ``problems.json#query``, receipts must be written only after
    the run, and no selected task may appear in the exclusion set.  A selected
    task that is also excluded is the negative control: the plan refuses rather
    than silently selecting an already exposed target.
    """
    if plan.get("schema") != POPULATION3_SCHEMA:
        raise PlanValidationError(f"unexpected plan schema: {plan.get('schema')!r}")

    selection = plan.get("selection")
    if not isinstance(selection, dict):
        raise PlanValidationError("plan has no selection object")
    if selection.get("ledger") != POPULATION3_LEDGER:
        raise PlanValidationError(
            f"selection ledger must be {POPULATION3_LEDGER!r}, "
            f"got {selection.get('ledger')!r}"
        )
    if selection.get("touched_source") != "freeze-epoch":
        raise PlanValidationError("selection must use the freeze-epoch touched set")
    if selection.get("query_source") != POPULATION3_QUERY_SOURCE:
        raise PlanValidationError(
            f"selection query source must be {POPULATION3_QUERY_SOURCE!r}, "
            f"got {selection.get('query_source')!r}"
        )
    if selection.get("frozen_before_receipts") is not True:
        raise PlanValidationError(
            "selection must be frozen before any receipt naming its ops is written"
        )

    receipt_rule = plan.get("receipt_rule")
    if not isinstance(receipt_rule, dict) or receipt_rule.get("written_after_run") is not True:
        raise PlanValidationError("plan must require receipts only after the run")

    exclusions = plan.get("exclusions")
    if not isinstance(exclusions, dict):
        raise PlanValidationError("plan has no exclusions object")
    pilot = exclusions.get("population1_pilot")
    pop2 = exclusions.get("population2")
    if not isinstance(pilot, list) or not isinstance(pop2, list):
        raise PlanValidationError("exclusions must list population1_pilot and population2")
    combined = [str(task) for task in pilot] + [str(task) for task in pop2]
    if not combined:
        raise PlanValidationError("exclusion lists are empty")
    if len(set(combined)) != len(combined):
        raise PlanValidationError("exclusion lists contain duplicate task ids")
    for name, tasks in (("population1_pilot", pilot), ("population2", pop2)):
        ids = [str(task) for task in tasks]
        if ids != sorted(ids):
            raise PlanValidationError(f"{name} exclusion list is not sorted")
    all_ids = exclusions.get("all_task_ids")
    if all_ids is not None and [str(task) for task in all_ids] != sorted(set(combined)):
        raise PlanValidationError("exclusions.all_task_ids is not the sorted union")

    overlap = sorted(set(combined) & {str(task) for task in selected_tasks})
    if overlap:
        raise PlanValidationError(
            f"selected task(s) overlap an excluded task: {', '.join(overlap)}"
        )


def build_report(root: Path) -> tuple[dict, list[str]]:
    errors: list[str] = []
    sources = read_sources(root, errors)
    coverage = read_coverage(root / "research/axis-a/coverage.csv", "research/axis-a/coverage.csv", errors)

    rows_by_results: dict[str, list[dict]] = {}
    populations: dict[str, dict] = {}
    for pop in POPULATIONS:
        rows = read_csv(root / pop["results"], pop["results"], errors)
        census = read_census(root / pop["census"], pop["census"], errors)
        rows_by_results[pop["results"]] = rows
        validate_population(pop, rows, census, coverage, errors)
        populations[pop["name"]] = aggregate_population(pop, rows, census, coverage, errors)

    # The earlier population-2 run is a cross-check source, not a third population.
    other_rel = POP2_CROSS_CHECK["other"]
    if other_rel not in rows_by_results:
        rows_by_results[other_rel] = read_csv(root / other_rel, other_rel, errors)

    cross = cross_check_pop2(root, rows_by_results, errors)
    total = total_report(populations)

    report = {
        "protocol": PROTOCOL,
        "version": VERSION,
        "generated_by": TOOL,
        "generated_from": generated_from(sources),
        "populations": populations,
        "population_status": population_status(populations),
        "total": total,
        "cross_checks": {"population2_runs": cross},
        "sources": sources,
        "data_errors": errors,
    }
    return report, errors


def fmt_int(value: object) -> str:
    if value is None:
        return "not recorded"
    return str(value)


def render_markdown(report: dict) -> str:
    lines: list[str] = []
    lines.append("# Sealed evaluation report")
    lines.append("")
    lines.append(
        "Generated by `tools/sealed_report.py` from the recorded files below. "
        "Every number is computed from those records; no kernel verdict is asserted."
    )
    lines.append("")
    lines.append(f"- Protocol: `{report['protocol']}` v{report['version']}")
    lines.append(f"- `generated_from`: `{report['generated_from']}`")
    lines.append("")

    lines.append("## Sources")
    lines.append("")
    lines.append("| path | bytes | SHA-256 |")
    lines.append("| --- | ---: | --- |")
    for src in report["sources"]:
        lines.append(f"| `{src['path']}` | {src['bytes']} | `{src['sha256']}` |")
    lines.append("")

    lines.append("## Population status")
    lines.append("")
    lines.append(report["population_status"]["statement"])
    lines.append("")
    lines.append("| population | status | targets | blind | counts as independent synthesis | reason |")
    lines.append("| --- | --- | ---: | --- | --- | --- |")
    for name, entry in report["population_status"]["populations"].items():
        lines.append(
            f"| `{name}` | `{entry['status']}` | {entry['targets']} | "
            f"`{str(entry['blind']).lower()}` | "
            f"`{str(entry['counts_as_independent_synthesis']).lower()}` | "
            f"{entry['reason']} |"
        )
    lines.append("")

    lines.append("## Totals")
    lines.append("")
    t = report["total"]
    lines.append("| metric | value |")
    lines.append("| --- | ---: |")
    for key, label in (
        ("targets", "targets"),
        ("emitted", "emitted (answer only; not a proof)"),
        ("refused", "refused"),
        ("crashed", "crashed"),
        ("expectation_correct", "expectation-correct"),
        ("single_attempt_success", "single-attempt success"),
        ("budget_constrained_success", "budget-constrained success"),
        ("dependency_closed", "dependency-closed"),
        ("answer_bearing_targets", "answer-bearing targets"),
        ("answer_bytes_total", "answer/certificate bytes"),
    ):
        lines.append(f"| {label} | {fmt_int(t[key])} |")
    lines.append("")
    lines.append(f"Budget-constrained basis: {t['budget_constrained_success_basis']}")
    lines.append("")
    lines.append(f"Dependency-closed basis: {t['dependency_closed_basis']}")
    lines.append("")
    lines.append("### Refusal classes (total)")
    lines.append("")
    lines.append("| stage | count |")
    lines.append("| --- | ---: |")
    for stage in REFUSAL_STAGES:
        lines.append(f"| {stage} | {t['refusal_classes_by_stage'][stage]} |")
    lines.append(f"| **sum** | **{sum(t['refusal_classes_by_stage'].values())}** |")
    lines.append("")
    lines.append("### Reason classes (total, task-normalised)")
    lines.append("")
    lines.append("| stage | count | reason |")
    lines.append("| --- | ---: | --- |")
    for item in t["refusal_reason_classes"]:
        lines.append(f"| {item['stage']} | {item['count']} | {item['reason']} |")
    lines.append(f"| **sum** | **{sum(item['count'] for item in t['refusal_reason_classes'])}** | |")
    lines.append("")
    lines.append("### Cross-family coverage (total)")
    lines.append("")
    lines.append(f"- distinct ops: {t['cross_family']['distinct_op_count']}")
    lines.append(f"- distinct families: {t['cross_family']['distinct_family_count']}")
    lines.append(f"- distinct arches: {t['cross_family']['distinct_arch_count']}")
    lines.append(
        f"- refusal classes shared by at least two families: "
        f"{t['cross_family']['shared_refusal_class_count']} "
        f"({', '.join(t['cross_family']['shared_refusal_classes_at_least_two_families']) or 'none'})"
    )
    lines.append(
        f"- refusal classes shared by all families: "
        f"{len(t['cross_family']['shared_refusal_classes_all_families'])} "
        f"({', '.join(t['cross_family']['shared_refusal_classes_all_families']) or 'none'})"
    )
    lines.append("")

    lines.append("### Independence declarations")
    lines.append("")
    lines.append("| field | value | reason |")
    lines.append("| --- | --- | --- |")
    for field in (
        "independent_synthesis",
        "strict_blind_population",
        "checked_theorem",
        "route_selection_independence",
    ):
        lines.append(
            f"| `{field}` | `{str(t['independence'][field]).lower()}` | "
            f"{t['independence']['reasons'][field]} |"
        )
    lines.append("")

    for name, pop in report["populations"].items():
        lines.append(f"## Population: `{name}`")
        lines.append("")
        lines.append(f"- results: `{pop['results']}`")
        lines.append(f"- census: `{pop['census']}`")
        lines.append("")
        lines.append("| metric | value |")
        lines.append("| --- | ---: |")
        for key, label in (
            ("targets", "targets"),
            ("emitted", "emitted (answer only; not a proof)"),
            ("refused", "refused"),
            ("crashed", "crashed"),
            ("expectation_correct", "expectation-correct"),
            ("single_attempt_success", "single-attempt success"),
            ("budget_constrained_success", "budget-constrained success"),
            ("dependency_closed", "dependency-closed"),
            ("answer_bearing_targets", "answer-bearing targets"),
            ("answer_bytes_total", "answer/certificate bytes"),
        ):
            lines.append(f"| {label} | {fmt_int(pop[key])} |")
        lines.append("")
        lines.append(
            f"- cost: total {pop['cost']['total_duration_s']:.3f} s, "
            f"mean {pop['cost']['mean_duration_s']:.6f} s/target"
        )
        lines.append("")
        lines.append("Refusal classes by stage:")
        lines.append("")
        lines.append("| stage | count |")
        lines.append("| --- | ---: |")
        for stage in REFUSAL_STAGES:
            lines.append(f"| {stage} | {pop['refusal_classes_by_stage'][stage]} |")
        lines.append(f"| **sum** | **{sum(pop['refusal_classes_by_stage'].values())}** |")
        lines.append("")
        lines.append("Reason text counts (verbatim):")
        lines.append("")
        lines.append("```text")
        lines.append("count\tstage\treason")
        for item in pop["refusal_reasons"]:
            lines.append(f"{item['count']}\t{item['stage']}\t{item['reason']}")
        lines.append("```")
        lines.append("")
        lines.append("Reason classes (task-normalised):")
        lines.append("")
        lines.append("| stage | count | reason |")
        lines.append("| --- | ---: | --- |")
        for item in pop["refusal_reason_classes"]:
            lines.append(f"| {item['stage']} | {item['count']} | {item['reason']} |")
        lines.append(f"| **sum** | **{sum(item['count'] for item in pop['refusal_reason_classes'])}** | |")
        lines.append("")
        cf = pop["cross_family"]
        lines.append("Cross-family coverage:")
        lines.append("")
        lines.append(f"- distinct ops: {cf['distinct_op_count']} ({', '.join(cf['distinct_ops'])})")
        lines.append(
            f"- distinct families: {cf['distinct_family_count']} "
            f"({', '.join(cf['distinct_families']) or 'none'})"
        )
        lines.append(f"- distinct arches: {cf['distinct_arch_count']} ({', '.join(cf['distinct_arches'])})")
        lines.append(f"- targets with an empty family field: {cf['tasks_with_empty_family']}")
        lines.append(
            f"- refusal classes shared by at least two families: {cf['shared_refusal_class_count']} "
            f"({', '.join(cf['shared_refusal_classes_at_least_two_families']) or 'none'})"
        )
        lines.append(
            f"- refusal classes shared by all families: "
            f"{len(cf['shared_refusal_classes_all_families'])} "
            f"({', '.join(cf['shared_refusal_classes_all_families']) or 'none'})"
        )
        lines.append("")
        lines.append("Per-family refusal classes:")
        lines.append("")
        lines.append("| family | targets | arches | " + " | ".join(REFUSAL_STAGES) + " |")
        lines.append("| --- | ---: | --- | " + " | ".join("---:" for _ in REFUSAL_STAGES) + " |")
        for family, block in cf["families"].items():
            arches = ", ".join(block["arches"])
            counts = " | ".join(str(block["refusal_classes"][stage]) for stage in REFUSAL_STAGES)
            lines.append(f"| `{family}` | {block['targets']} | {arches} | {counts} |")
        lines.append("")
        lines.append("Independence declarations:")
        lines.append("")
        lines.append("| field | value | reason |")
        lines.append("| --- | --- | --- |")
        for field in (
            "independent_synthesis",
            "strict_blind_population",
            "checked_theorem",
            "route_selection_independence",
        ):
            lines.append(
                f"| `{field}` | `{str(pop['independence'][field]).lower()}` | "
                f"{pop['independence']['reasons'][field]} |"
            )
        lines.append("")

    lines.append("## Cross-checks")
    lines.append("")
    cc = report["cross_checks"]["population2_runs"]
    lines.append(f"- primary: `{cc['primary']}`")
    lines.append(f"- other: `{cc['other']}`")
    lines.append(f"- outcome-bearing fields identical: `{str(cc['identical_outcomes']).lower()}`")
    lines.append(f"- compared fields: {', '.join(cc['compared_fields'])}")
    if cc["differences"]:
        lines.append("")
        lines.append("Differences:")
        lines.append("")
        for item in cc["differences"]:
            lines.append(
                f"- `{item['task']}` field `{item['field']}`: "
                f"{item.get('primary')!r} vs {item.get('other')!r}"
            )
    lines.append("")

    lines.append("## Data errors")
    lines.append("")
    if report["data_errors"]:
        for err in report["data_errors"]:
            lines.append(f"- {err}")
    else:
        lines.append("None. Every recorded row reconciled with its census and coverage row.")
    lines.append("")
    return "\n".join(lines)


def dump_json(report: dict) -> str:
    return json.dumps(report, indent=2, sort_keys=True, ensure_ascii=False) + "\n"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--root",
        default=str(Path(__file__).resolve().parent.parent),
        help="repository root (default: parent of tools/)",
    )
    parser.add_argument("--json-out", default=None, help=f"default: <root>/{DEFAULT_JSON}")
    parser.add_argument("--md-out", default=None, help=f"default: <root>/{DEFAULT_MD}")
    args = parser.parse_args(argv)

    root = Path(args.root).resolve()
    report, errors = build_report(root)
    if errors:
        for err in errors:
            print(f"DATA_ERROR: {err}", file=sys.stderr)
        print(
            f"sealed_report: refused: {len(errors)} data error(s); no outputs written",
            file=sys.stderr,
        )
        return 2

    json_path = Path(args.json_out) if args.json_out else root / DEFAULT_JSON
    md_path = Path(args.md_out) if args.md_out else root / DEFAULT_MD
    try:
        json_path.parent.mkdir(parents=True, exist_ok=True)
        md_path.parent.mkdir(parents=True, exist_ok=True)
        json_path.write_text(dump_json(report), encoding="utf-8")
        md_path.write_text(render_markdown(report), encoding="utf-8")
    except OSError as exc:
        print(f"sealed_report: write failed: {exc}", file=sys.stderr)
        return 2

    t = report["total"]
    print(
        f"sealed_report: populations={len(report['populations'])} targets={t['targets']} "
        f"emitted={t['emitted']} refused={t['refused']} crashed={t['crashed']} "
        f"expectation_correct={t['expectation_correct']}"
    )
    print(f"sealed_report: generated_from={report['generated_from']}")
    print(f"sealed_report: wrote {json_path}")
    print(f"sealed_report: wrote {md_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
