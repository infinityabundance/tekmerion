#!/usr/bin/env python3
"""Per-target kernel attempt budget and bounded failure-information accounting (T11.117.10).

This tool implements the protocol in ``research/sealed/attempt-budget-protocol.json``
(schema ``tekmerion.kernel-attempt-budget-protocol/v1``):

* a per-target ``attempt_budget`` is a positive integer recorded before runs
  (default 1); unlimited, zero, negative, boolean and missing budgets are refused;
* every kernel attempt -- default, automatic retry and manual switch -- counts
  against the target budget, and an attempt after the budget is exhausted is
  refused;
* a ledger may record its own ``attempt_budget`` but it may not conflict with or
  exceed the preregistered budget (no ad-hoc increase after results);
* failed attempts carry a bounded ``failure_information`` object (failure class,
  bounded failure-message SHA-256/bytes/lines/truncation flag) and never a full
  transcript dump;
* ``table`` builds the committed attempt table deterministically from committed
  evidence with ``--write`` / ``--check`` (byte-identical canonical JSON and
  Markdown).

Usage::

    python3 tools/attempt_budget.py validate-protocol \
        --protocol research/sealed/attempt-budget-protocol.json
    python3 tools/attempt_budget.py validate-preregistration \
        --preregistration PREREG.json [--target TASK]
    python3 tools/attempt_budget.py check-ledger \
        --ledger LEDGER.json (--budget 1 | --preregistration PREREG.json) \
        [--target TASK] [--base-dir DIR] [--allow-missing-transcript]
    python3 tools/attempt_budget.py table --write
    python3 tools/attempt_budget.py table --check
"""

from __future__ import annotations

import argparse
import json
import os
import re
import sys
from pathlib import Path
from typing import Any

TOOLS_DIR = Path(__file__).resolve().parent
if str(TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(TOOLS_DIR))

import attempt_ledger as al  # noqa: E402

REPO = TOOLS_DIR.parent
PROTOCOL_SCHEMA = "tekmerion.kernel-attempt-budget-protocol/v1"
PROTOCOL_ID = "kernel-attempt-budget-v1"
TABLE_SCHEMA = "tekmerion.kernel-attempt-budget-table/v1"
PROTOCOL_PATH = REPO / "research" / "sealed" / "attempt-budget-protocol.json"
TABLE_JSON = REPO / "research" / "axis-a" / "kernel-attempt-budget-table.json"
TABLE_MD = REPO / "research" / "axis-a" / "kernel-attempt-budget-table.md"

UNLIMITED_STRINGS = {"unlimited", "infinite", "inf", "infinity", "none", "null", "*", "any"}
BUDGET_RECORD_INTS = ("attempt_budget", "per_target_attempt_budget", "max_attempts")
FORBIDDEN_TRUE_FLAGS = (
    "unlimited",
    "allow_unlimited",
    "unlimited_allowed",
    "allow_budget_increase_after_results",
    "increase_after_results_allowed",
    "budget_increase_allowed",
)

# Re-export the generic failure-information helpers for callers that import only
# this module.
classify_failure = al.classify_failure
build_failure_information = al.build_failure_information
validate_failure_information = al.validate_failure_information


def _is_int(value: Any) -> bool:
    return isinstance(value, int) and not isinstance(value, bool)


def _dedupe(items: list[str]) -> list[str]:
    seen: set[str] = set()
    out: list[str] = []
    for item in items:
        if item not in seen:
            seen.add(item)
            out.append(item)
    return out


def _canonical_json(data: Any, *, compact: bool = True) -> str:
    if compact:
        return json.dumps(data, sort_keys=True, separators=(",", ":"), ensure_ascii=True, allow_nan=False)
    return json.dumps(data, sort_keys=True, indent=2, ensure_ascii=True, allow_nan=False) + "\n"


def check_budget_value(value: Any, *, label: str = "attempt_budget") -> dict[str, Any]:
    """Return a structured check for one positive-integer attempt budget."""
    problems: list[str] = []
    if value is None:
        problems.append(f"{label}:missing")
    elif isinstance(value, str):
        lowered = value.strip().lower()
        if lowered in UNLIMITED_STRINGS:
            problems.append(f"{label}:unlimited-forbidden:{value!r}")
        else:
            problems.append(f"{label}:not-an-integer:{value!r}")
    elif isinstance(value, bool):
        problems.append(f"{label}:boolean-not-allowed:{value!r}")
    elif not isinstance(value, int):
        problems.append(f"{label}:not-an-integer:{value!r}")
    elif value < 1:
        problems.append(f"{label}:must-be-positive:{value}")
    ok = not problems
    return {"ok": ok, "value": value if ok else None, "problems": problems}


# Common aliases for callers.
check_budget = check_budget_value
validate_budget = check_budget_value


def _parse_budget_record(record: dict[str, Any], *, label: str) -> tuple[int | None, list[str]]:
    problems: list[str] = []
    for flag in FORBIDDEN_TRUE_FLAGS:
        if record.get(flag) is True:
            problems.append(f"{label}:{flag}-forbidden")
    values: list[tuple[str, int]] = []
    for key in BUDGET_RECORD_INTS:
        if key not in record:
            continue
        result = check_budget_value(record.get(key), label=f"{label}.{key}")
        if result["ok"]:
            values.append((key, int(result["value"])))
        else:
            problems.extend(result["problems"])
    if not values and not problems:
        problems.append(f"{label}:missing-positive-integer")
    unique = {value for _, value in values}
    if len(unique) > 1:
        problems.append(
            f"{label}:conflicting-budgets:"
            + ",".join(f"{key}={value}" for key, value in values)
        )
        return None, problems
    return (values[0][1] if values and not problems else None), problems


def _load_json_input(value: Any, *, label: str) -> tuple[Any, list[str]]:
    if isinstance(value, (str, os.PathLike)):
        path = Path(value)
        try:
            return json.loads(path.read_text(encoding="utf-8")), []
        except (OSError, json.JSONDecodeError) as exc:
            return None, [f"{label}-unreadable:{path}:{exc}"]
    return value, []


def validate_protocol(protocol: Any) -> dict[str, Any]:
    """Validate the machine-readable attempt-budget protocol."""
    doc, load_problems = _load_json_input(protocol, label="protocol")
    if load_problems:
        return {"ok": False, "problems": load_problems}
    problems: list[str] = []
    if not isinstance(doc, dict):
        return {"ok": False, "problems": ["protocol-not-an-object"]}
    if doc.get("schema") != PROTOCOL_SCHEMA:
        problems.append(f"protocol-schema:{doc.get('schema')!r}")
    if not str(doc.get("protocol_id") or "").strip():
        problems.append("protocol-id-missing")
    if doc.get("retroactive") is not False:
        problems.append("protocol-retroactive-must-be-false")
    budget = doc.get("budget")
    if not isinstance(budget, dict):
        problems.append("protocol-budget-missing-or-not-an-object")
    else:
        default_result = check_budget_value(budget.get("default"), label="budget.default")
        if not default_result["ok"]:
            problems.extend(default_result["problems"])
        required_true = (
            "per_target",
            "required_before_runs",
            "positive_integer_only",
            "retry_counts_toward_budget",
            "exhaustion_stops_run",
        )
        for key in required_true:
            if budget.get(key) is not True:
                problems.append(f"budget.{key}:must-be-true:{budget.get(key)!r}")
        required_false = (
            "unlimited_allowed",
            "zero_or_negative_allowed",
            "increase_after_results_allowed",
            "ad_hoc_budget_increase_allowed",
        )
        for key in required_false:
            if budget.get(key) is not False:
                problems.append(f"budget.{key}:must-be-false:{budget.get(key)!r}")
        counts = budget.get("counts")
        if not isinstance(counts, list) or not set(counts) >= set(al.SWITCH_KINDS):
            problems.append(f"budget.counts-missing-switch-kinds:{counts!r}")
        exhaustion_outcome = budget.get("exhaustion_outcome")
        if exhaustion_outcome != "exhausted":
            problems.append(f"budget.exhaustion-outcome:{exhaustion_outcome!r}")
        for flag in FORBIDDEN_TRUE_FLAGS:
            if budget.get(flag) is True:
                problems.append(f"budget.{flag}-forbidden")
    failure = doc.get("failure_information")
    if not isinstance(failure, dict):
        problems.append("protocol-failure-information-missing-or-not-an-object")
    else:
        if failure.get("required_for_failed_attempts") is not True:
            problems.append("failure_information.required_for_failed_attempts-not-true")
        if failure.get("dump_unbounded_transcript") is not False:
            problems.append("failure_information.dump_unbounded_transcript-must-be-false")
        if failure.get("transcript_digest_retained") is not True:
            problems.append("failure_information.transcript_digest_retained-must-be-true")
        classes = failure.get("failure_classes")
        if not isinstance(classes, list) or set(classes) != set(al.FAILURE_CLASSES):
            problems.append(f"failure_information.failure_classes:{classes!r}")
        fields = failure.get("fields")
        required_fields = {"failure_class", "message_sha256", "message_bytes", "message_lines"}
        if not isinstance(fields, list) or not required_fields <= set(fields):
            problems.append(f"failure_information.fields:{fields!r}")
        if failure.get("max_message_bytes") != al.MAX_FAILURE_MESSAGE_BYTES:
            problems.append(
                "failure_information.max_message_bytes:"
                f"{failure.get('max_message_bytes')!r}:expected={al.MAX_FAILURE_MESSAGE_BYTES}"
            )
        if failure.get("max_message_lines") != al.MAX_FAILURE_MESSAGE_LINES:
            problems.append(
                "failure_information.max_message_lines:"
                f"{failure.get('max_message_lines')!r}:expected={al.MAX_FAILURE_MESSAGE_LINES}"
            )
    reporting = doc.get("reporting")
    if not isinstance(reporting, dict):
        problems.append("protocol-reporting-missing-or-not-an-object")
    else:
        for key in ("show_closes_alongside_attempts", "forbid_unlimited_trial_and_error_fitting"):
            if reporting.get(key) is not True:
                problems.append(f"reporting.{key}:must-be-true:{reporting.get(key)!r}")
        if reporting.get("source_tool") != "tools/attempt_budget.py":
            problems.append(f"reporting.source_tool:{reporting.get('source_tool')!r}")
    return {
        "ok": not problems,
        "schema": doc.get("schema"),
        "protocol_id": doc.get("protocol_id"),
        "default_attempt_budget": (budget or {}).get("default") if isinstance(budget, dict) else None,
        "failure_classes": list(al.FAILURE_CLASSES),
        "max_message_bytes": al.MAX_FAILURE_MESSAGE_BYTES,
        "max_message_lines": al.MAX_FAILURE_MESSAGE_LINES,
        "problems": _dedupe(problems),
    }


def _add_int_candidate(
    candidates: list[dict[str, Any]],
    problems: list[str],
    value: Any,
    *,
    source: str,
) -> None:
    if isinstance(value, dict):
        parsed, record_problems = _parse_budget_record(value, label=source)
        problems.extend(record_problems)
        if parsed is not None:
            candidates.append({"source": source, "budget": parsed})
        return
    result = check_budget_value(value, label=source)
    if result["ok"]:
        candidates.append({"source": source, "budget": int(result["value"])})
    else:
        problems.extend(result["problems"])


def extract_preregistered_budget(
    preregistration: Any,
    *,
    target_task: str | None = None,
) -> dict[str, Any]:
    """Extract a required positive-integer per-target attempt budget from a preregistration.

    Recognised locations (all generic): a target record's ``attempt_budget`` /
    ``per_target_attempt_budget``, top-level ``per_target_attempt_budget``,
    top-level ``attempt_budget`` (int or object with ``max_attempts``), and
    ``attempt.attempt_budget``.  Missing, invalid or conflicting budgets are
    refused; no unlimited budget is accepted.
    """
    doc, load_problems = _load_json_input(preregistration, label="preregistration")
    if load_problems:
        return {"ok": False, "budget": None, "sources": [], "problems": load_problems}
    problems: list[str] = []
    candidates: list[dict[str, Any]] = []
    if not isinstance(doc, dict):
        return {
            "ok": False,
            "budget": None,
            "sources": [],
            "problems": ["preregistration-not-an-object"],
        }
    targets = doc.get("targets")
    target_missing: list[str] = []
    if isinstance(targets, list):
        for index, target in enumerate(targets):
            if not isinstance(target, dict):
                continue
            task = target.get("task")
            if target_task is not None and task != target_task:
                continue
            label = f"targets[{index}]"
            found_target_budget = False
            for key in BUDGET_RECORD_INTS:
                if key in target:
                    found_target_budget = True
                    _add_int_candidate(
                        candidates,
                        problems,
                        target.get(key),
                        source=f"{label}.{key}",
                    )
            if not found_target_budget:
                target_missing.append(str(task or label))
    global_present = False
    if "per_target_attempt_budget" in doc:
        global_present = True
        _add_int_candidate(
            candidates,
            problems,
            doc.get("per_target_attempt_budget"),
            source="per_target_attempt_budget",
        )
    if "attempt_budget" in doc:
        global_present = True
        _add_int_candidate(
            candidates,
            problems,
            doc.get("attempt_budget"),
            source="attempt_budget",
        )
    attempt = doc.get("attempt")
    if isinstance(attempt, dict) and "attempt_budget" in attempt:
        global_present = True
        _add_int_candidate(
            candidates,
            problems,
            attempt.get("attempt_budget"),
            source="attempt.attempt_budget",
        )
    if target_missing and not global_present:
        problems.append(
            "attempt-budget:missing-for-target:" + ",".join(target_missing)
        )
    if target_task is not None and isinstance(targets, list) and not any(
        isinstance(row, dict) and row.get("task") == target_task for row in targets
    ):
        problems.append(f"target-not-in-preregistration:{target_task}")
    if not candidates:
        if not problems:
            problems.append("attempt-budget:missing")
        return {
            "ok": False,
            "budget": None,
            "sources": [c["source"] for c in candidates],
            "problems": _dedupe(problems),
        }
    budgets = sorted({int(c["budget"]) for c in candidates})
    if len(budgets) != 1:
        problems.append(
            "attempt-budget:conflicting:"
            + ",".join(f"{c['source']}={c['budget']}" for c in candidates)
        )
    ok = not problems and len(budgets) == 1
    return {
        "ok": ok,
        "budget": budgets[0] if len(budgets) == 1 and ok else None,
        "sources": [c["source"] for c in candidates],
        "problems": _dedupe(problems),
    }


def validate_preregistration_budget(
    preregistration: Any,
    *,
    target_task: str | None = None,
) -> dict[str, Any]:
    """Validate that a preregistration records a usable attempt budget."""
    return extract_preregistered_budget(preregistration, target_task=target_task)


def validate_budgeted_ledger(
    ledger: dict[str, Any],
    *,
    budget: int,
    ledger_path: str = "",
    base_dir: str | None = None,
    require_transcripts: bool = True,
    require_failure_information: bool = True,
    target_task: str | None = None,
) -> dict[str, Any]:
    """Validate a kernel-attempt ledger against an explicit preregistered budget.

    Returns a structured result with ``ok`` and ``problems``.  It refuses a
    missing/invalid budget, an attempt count above the budget, an attempt after
    budget exhaustion, a recorded ledger budget that differs from or exceeds the
    preregistered budget, missing failure-information accounting for failed
    attempts, and any base ledger validation problem.
    """
    result: dict[str, Any] = {
        "ok": False,
        "budget": None,
        "attempts": 0,
        "outcome": None,
        "failure_class_counts": {},
        "problems": [],
    }
    budget_check = check_budget_value(budget)
    if not budget_check["ok"]:
        result["problems"] = budget_check["problems"]
        return result
    resolved_budget = int(budget_check["value"])
    result["budget"] = resolved_budget
    if not isinstance(ledger, dict):
        result["problems"] = ["ledger-not-an-object"]
        return result
    problems: list[str] = []
    problems.extend(
        al.validate_ledger_data(
            ledger,
            ledger_path=ledger_path,
            base_dir=base_dir,
            require_transcripts=require_transcripts,
            require_failure_information=require_failure_information,
        )
    )
    attempts = ledger.get("attempts")
    attempts = attempts if isinstance(attempts, list) else []
    result["attempts"] = len(attempts)
    result["outcome"] = ledger.get("outcome")
    task = str(ledger.get("task") or "")
    if target_task is not None and task != target_task:
        problems.append(f"target-mismatch:{task!r}:expected={target_task!r}")
    if "attempt_budget" in ledger:
        recorded_check = check_budget_value(
            ledger.get("attempt_budget"), label="ledger.attempt_budget"
        )
        if not recorded_check["ok"]:
            problems.extend(recorded_check["problems"])
        else:
            recorded_budget = int(recorded_check["value"])
            if recorded_budget > resolved_budget:
                problems.append(
                    "attempt-budget-increase-refused:"
                    f"recorded={recorded_budget}:preregistered={resolved_budget}"
                )
            elif recorded_budget != resolved_budget:
                problems.append(
                    "attempt-budget-mismatch:"
                    f"recorded={recorded_budget}:preregistered={resolved_budget}"
                )
    if len(attempts) > resolved_budget:
        problems.append(
            f"budget-overspend:attempts={len(attempts)}:budget={resolved_budget}"
        )
    exhausted_at = ledger.get("budget_exhausted_at_attempt")
    if exhausted_at is not None:
        if not _is_int(exhausted_at) or exhausted_at < 1:
            problems.append(f"budget-exhausted-at-attempt:{exhausted_at!r}")
        elif exhausted_at > resolved_budget:
            problems.append(
                "budget-exhausted-at-exceeds-budget:"
                f"{exhausted_at}:budget={resolved_budget}"
            )
        else:
            for position, attempt in enumerate(attempts, 1):
                index = attempt.get("attempt_index") if isinstance(attempt, dict) else position
                if _is_int(index) and index > exhausted_at:
                    problems.append(
                        "attempt-after-budget-exhausted:"
                        f"attempt={index}:exhausted_at={exhausted_at}"
                    )
    if ledger.get("outcome") == "exhausted":
        if len(attempts) < resolved_budget:
            problems.append(
                "budget-exhausted-before-limit:"
                f"attempts={len(attempts)}:budget={resolved_budget}"
            )
        if ledger.get("budget_exhausted") is False:
            problems.append("exhausted-outcome-disagrees-with-budget-exhausted-flag")
    for position, attempt in enumerate(attempts, 1):
        index = attempt.get("attempt_index") if isinstance(attempt, dict) else position
        if _is_int(index) and index > resolved_budget:
            problems.append(
                "attempt-after-budget-exhausted:"
                f"attempt={index}:budget={resolved_budget}"
            )
    counts: dict[str, int] = {}
    for attempt in attempts:
        if not isinstance(attempt, dict) or attempt.get("status") != "failed":
            continue
        info = attempt.get("failure_information")
        if isinstance(info, dict):
            failure_class = str(info.get("failure_class") or "other")
            counts[failure_class] = counts.get(failure_class, 0) + 1
    result["failure_class_counts"] = dict(sorted(counts.items()))
    result["problems"] = _dedupe(problems)
    result["ok"] = not result["problems"]
    return result


# Common aliases for callers.
validate_ledger_budget = validate_budgeted_ledger
validate_against_budget = validate_budgeted_ledger


# ---------------------------------------------------------------------------
# Recorded attempt table
# ---------------------------------------------------------------------------


def _read_text(path: Path) -> str:
    return path.read_text(encoding="utf-8")


def _line_of(path: Path, needle: str, occurrence: int = 0) -> int:
    hits = [
        number
        for number, line in enumerate(_read_text(path).splitlines(), 1)
        if needle in line
    ]
    if len(hits) <= occurrence:
        raise RuntimeError(
            f"{path}: needle {needle!r} occurrence {occurrence} not found (hits={hits})"
        )
    return hits[occurrence]


def _source(rel: str, field: str, line: int) -> dict[str, Any]:
    return {"path": rel, "field": field, "line": line}


def _derive_failure_class(
    *,
    reason: str = "",
    text: str = "",
    kernel_rc: int = 0,
    adjudicator_rc: int | None = None,
) -> str:
    return al.classify_failure(
        reason=reason,
        text=text,
        kernel_rc=kernel_rc,
        adjudicator_rc=adjudicator_rc,
    )


def _construction_row(repo: Path, path: Path) -> dict[str, Any]:
    rel = path.relative_to(repo).as_posix()
    doc = json.loads(_read_text(path))
    task = str(doc.get("task") or "")
    verdict = doc.get("sealed_verdict") if isinstance(doc.get("sealed_verdict"), dict) else {}
    status = str(verdict.get("status") or "")
    outcome = "checked" if status == "CHECKED" else (status.lower() or "unknown")
    closed = outcome == "checked"
    refused = outcome in ("refused", "rejected")
    sources = [
        _source(rel, "task", _line_of(path, '"task":')),
        _source(
            rel,
            "sealed_verdict.status",
            _line_of(path, f'"status": "{status}"') if status else _line_of(path, '"sealed_verdict"'),
        ),
    ]
    accounting = doc.get("attempt_accounting")
    failure_classes: list[str] = []
    if isinstance(accounting, dict) and isinstance(accounting.get("attempts"), list):
        attempts = [item for item in accounting["attempts"] if isinstance(item, dict)]
        attempts_taken: int | None = len(attempts)
        attempts_recorded = True
        sources.append(
            _source(
                rel,
                "attempt_accounting.attempts",
                _line_of(path, '"attempt_accounting"'),
            )
        )
        for index, attempt in enumerate(attempts):
            if attempt.get("status") != "failed":
                continue
            reason = str(attempt.get("reason") or "")
            failure_class = _derive_failure_class(
                reason=reason,
                kernel_rc=attempt.get("kernel_rc") if _is_int(attempt.get("kernel_rc")) else 0,
                adjudicator_rc=(
                    attempt.get("adjudicator_rc")
                    if _is_int(attempt.get("adjudicator_rc"))
                    else None
                ),
            )
            failure_classes.append(failure_class)
            try:
                line = _line_of(path, f'"reason": "{reason}"')
            except RuntimeError:
                line = _line_of(path, '"attempt_accounting"')
            sources.append(
                _source(rel, f"attempt_accounting.attempts[{index}].reason", line)
            )
    else:
        attempts_taken = None
        attempts_recorded = False
    budget = _extract_recorded_budget(doc, accounting)
    budget_status = "recorded" if budget is not None else "budget_not_recorded"
    if budget is not None:
        sources.append(
            _source(rel, "attempt_budget", _line_of(path, '"attempt_budget"'))
        )
    return _make_row(
        row_id=f"construction:{task}",
        kind="construction-record",
        task=task,
        outcome=outcome,
        closed=closed,
        refused=refused,
        attempts_taken=attempts_taken,
        attempts_recorded=attempts_recorded,
        attempt_budget=budget,
        budget_status=budget_status,
        budget_exhausted=None,
        failure_classes=failure_classes,
        failure_information_present=None,
        sources=sources,
        notes=(
            "Derived from committed construction record; historical budget field is absent "
            "and labelled budget_not_recorded rather than invented."
            if budget is None
            else "Derived from committed construction record."
        ),
    )


def _extract_recorded_budget(doc: dict[str, Any], accounting: Any) -> int | None:
    candidates: list[Any] = []
    if isinstance(doc.get("attempt_budget"), (int, dict)) and not isinstance(
        doc.get("attempt_budget"), bool
    ):
        candidates.append(doc.get("attempt_budget"))
    if isinstance(accounting, dict) and "attempt_budget" in accounting:
        candidates.append(accounting.get("attempt_budget"))
    for candidate in candidates:
        if isinstance(candidate, int) and not isinstance(candidate, bool) and candidate >= 1:
            return candidate
        if isinstance(candidate, dict):
            for key in BUDGET_RECORD_INTS:
                value = candidate.get(key)
                if isinstance(value, int) and not isinstance(value, bool) and value >= 1:
                    return value
    return None


def _mutation_kernel_row(
    repo: Path, path: Path, *, experiment: str, ledger_dir: Path | None = None
) -> dict[str, Any]:
    rel = path.relative_to(repo).as_posix()
    doc = json.loads(_read_text(path))
    task = str(doc.get("task") or "")
    kernel = doc.get("kernel") if isinstance(doc.get("kernel"), dict) else {}
    status = str(doc.get("status") or kernel.get("status") or "")
    killed = doc.get("killed") is True
    refused = bool(kernel.get("refused_line")) or (
        status == "killed_kernel_or_adjudicator" and killed
    )
    checked = bool(kernel.get("checked_line")) or bool(kernel.get("has_verdict_checked"))
    outcome = "checked" if checked else ("refused" if refused else (status or "unknown"))
    closed = outcome == "checked"
    stdout_tail = str(kernel.get("stdout_tail") or "")
    attempts_taken: int | None = None
    attempts_source = "not_recorded"
    match = re.search(r"\battempts=(\d+)\b", stdout_tail)
    if match:
        attempts_taken = int(match.group(1))
        attempts_source = "kernel.stdout_tail:attempts=N"
    else:
        ctor_match = re.search(r"===EXEC CTOR===\s+ctor=\S+\s+retried=(\d+)", stdout_tail)
        if ctor_match:
            attempts_taken = 1 + int(ctor_match.group(1))
            attempts_source = "kernel.stdout_tail:===EXEC CTOR=== retried=R -> attempts=1+R"
    tactic = kernel.get("tactic_exception") is True
    adjudicator_rejected = kernel.get("adjudicator_rejected") is True
    failure_classes: list[str] = []
    if tactic or adjudicator_rejected:
        failure_class = _derive_failure_class(
            text="TacticException" if tactic else "",
            reason="adjudicator rejected" if adjudicator_rejected else "",
            kernel_rc=0,
            adjudicator_rc=1 if adjudicator_rejected else None,
        )
        failure_classes.append(failure_class)
    sources = [
        _source(rel, "task", _line_of(path, '"task":')),
        _source(
            rel,
            "kernel.status",
            _line_of(path, f'"status": "{kernel.get("status")}"')
            if kernel.get("status")
            else _line_of(path, '"kernel":'),
        ),
        _source(
            rel,
            "kernel.adjudicator_rejected",
            _line_of(path, '"adjudicator_rejected":'),
        ),
        _source(
            rel,
            "kernel.tactic_exception",
            _line_of(path, '"tactic_exception":'),
        ),
        _source(rel, "kernel.stdout_tail", _line_of(path, '"stdout_tail":')),
    ]
    budget = _extract_recorded_budget(doc, kernel)
    if budget is not None:
        sources.append(_source(rel, "attempt_budget", _line_of(path, '"attempt_budget":')))
    ledger_rel = None
    ledger_failure_information = False
    if ledger_dir is not None:
        ledger_path = ledger_dir / f"{path.stem}.json"
        if ledger_path.is_file():
            ledger_rel = ledger_path.relative_to(repo).as_posix()
            ledger_doc = json.loads(ledger_path.read_text(encoding="utf-8"))
            ledger_failure_information = all(
                isinstance(attempt.get("failure_information"), dict)
                for attempt in ledger_doc.get("attempts", [])
                if isinstance(attempt, dict)
                and attempt.get("status") == "failed"
            ) and any(
                isinstance(attempt, dict) and attempt.get("status") == "failed"
                for attempt in ledger_doc.get("attempts", [])
            )
            if ledger_doc.get("attempt_budget") is not None:
                sources.append(
                    _source(
                        ledger_rel,
                        "attempt_budget",
                        _line_of(ledger_path, '"attempt_budget":'),
                    )
                )
    budget_status = "recorded" if budget is not None else "budget_not_recorded"
    budget_note = (
        f"preregistered attempt_budget={budget} recorded"
        if budget is not None
        else "historical budget not recorded"
    )
    ledger_note = (
        f"; attempt ledger copy {ledger_rel}"
        if ledger_rel is not None
        else ""
    )
    return _make_row(
        row_id=f"{experiment}:kernel/{path.stem}",
        kind="mutation-kernel-result",
        task=task,
        outcome=outcome,
        closed=closed,
        refused=refused,
        attempts_taken=attempts_taken,
        attempts_recorded=attempts_taken is not None,
        attempt_budget=budget,
        budget_status=budget_status,
        budget_exhausted=None,
        failure_classes=failure_classes,
        failure_information_present=ledger_failure_information if ledger_rel else False,
        sources=sources,
        notes=(
            f"Attempts derived from {attempts_source}; {budget_note}{ledger_note}. "
            "failure_class derived from committed kernel flags/reason."
        ),
    )


def _reserve3_attempt2_row(repo: Path) -> dict[str, Any]:
    targets_rel = "research/sealed/reserve3/attempt2/targets.json"
    targets_path = repo / targets_rel
    targets_doc = json.loads(_read_text(targets_path))
    task = str(targets_doc["targets"][0]["task"])
    builder_rel = "research/sealed/reserve3/attempt2/build_preregistration.py"
    builder_path = repo / builder_rel
    builder_text = _read_text(builder_path)
    budget_values = {
        int(value)
        for value in re.findall(
            r'"(?:max_attempts|attempt_budget)":\s*(\d+)', builder_text
        )
    }
    if len(budget_values) != 1:
        raise RuntimeError(
            f"{builder_rel}: expected one consistent recorded budget, got {sorted(budget_values)}"
        )
    budget = next(iter(budget_values))
    if budget < 1:
        raise RuntimeError(f"{builder_rel}: recorded budget is not positive: {budget}")
    receipt_rel = "research/receipts/xcii750-void-attempt1-attempt2-cold-spend.md"
    receipt_path = repo / receipt_rel
    receipt_text = _read_text(receipt_path)
    outcome_match = re.search(r"recorded outcome:\s*`([^`]+)`", receipt_text)
    if not outcome_match:
        raise RuntimeError(f"{receipt_rel}: recorded outcome line not found")
    outcome = outcome_match.group(1)
    exhausted_match = re.search(r"attempt budget (\d+) is exhausted", receipt_text)
    if not exhausted_match:
        raise RuntimeError(f"{receipt_rel}: budget exhaustion statement not found")
    receipt_budget = int(exhausted_match.group(1))
    if receipt_budget != budget:
        raise RuntimeError(
            f"{receipt_rel}: budget {receipt_budget} disagrees with builder budget {budget}"
        )
    attempts_match = re.search(
        r"emission_attempts\s+(\d+),\s+kernel_replays_started\s+(\d+)", receipt_text
    )
    if not attempts_match:
        raise RuntimeError(f"{receipt_rel}: attempt counters not found")
    emission_attempts = int(attempts_match.group(1))
    kernel_replays = int(attempts_match.group(2))
    kernel_rc_match = re.search(r"kernel rc=(\d+)", receipt_text)
    adjudicator_rc_match = re.search(r"adjudicator rejected \(rc=(\d+)", receipt_text)
    failure_class = _derive_failure_class(
        text=receipt_text,
        kernel_rc=int(kernel_rc_match.group(1)) if kernel_rc_match else 0,
        adjudicator_rc=int(adjudicator_rc_match.group(1)) if adjudicator_rc_match else None,
    )
    sources = [
        _source(targets_rel, "targets[0].task", _line_of(targets_path, f'"task": "{task}"')),
        _source(
            builder_rel,
            "attempt.attempt_budget",
            _line_of(builder_path, f'"attempt_budget": {budget},'),
        ),
        _source(
            builder_rel,
            "attempt_budget.max_attempts",
            _line_of(builder_path, f'"max_attempts": {budget},'),
        ),
        _source(
            receipt_rel,
            "recorded outcome / attempt budget exhausted",
            _line_of(receipt_path, "recorded outcome: `" + outcome + "`"),
        ),
        _source(
            receipt_rel,
            "attempt budget is exhausted",
            _line_of(receipt_path, f"attempt budget {receipt_budget} is exhausted"),
        ),
        _source(
            receipt_rel,
            "emission_attempts / kernel_replays_started",
            _line_of(
                receipt_path,
                f"emission_attempts {emission_attempts}, kernel_replays_started {kernel_replays}",
            ),
        ),
    ]
    return _make_row(
        row_id="reserve3:attempt2",
        kind="protected-reserve-attempt",
        task=task,
        outcome=outcome,
        closed=False,
        refused=False,
        attempts_taken=kernel_replays,
        attempts_recorded=True,
        attempt_budget=budget,
        budget_status="recorded",
        budget_exhausted=True,
        failure_classes=[failure_class],
        failure_information_present=False,
        sources=sources,
        notes=(
            f"Non-anchored committed metadata/receipt evidence only; budget={budget} was preregistered, "
            f"emission_attempts={emission_attempts}, kernel_replays_started={kernel_replays}, "
            f"outcome={outcome}; no retry after the capped attempt."
        ),
    )


def _make_row(
    *,
    row_id: str,
    kind: str,
    task: str,
    outcome: str,
    closed: bool,
    refused: bool,
    attempts_taken: int | None,
    attempts_recorded: bool,
    attempt_budget: int | None,
    budget_status: str,
    budget_exhausted: bool | None,
    failure_classes: list[str],
    failure_information_present: bool | None,
    sources: list[dict[str, Any]],
    notes: str,
) -> dict[str, Any]:
    closes = 1 if closed else 0
    attempts_gt_closes = (
        (attempts_taken > closes) if isinstance(attempts_taken, int) else None
    )
    return {
        "id": row_id,
        "kind": kind,
        "task": task,
        "outcome": outcome,
        "closes": closes,
        "closed": closed,
        "refused": refused,
        "attempts_taken": attempts_taken,
        "attempts_recorded": attempts_recorded,
        "attempt_budget": attempt_budget,
        "budget_status": budget_status,
        "budget_exhausted": budget_exhausted,
        "failure_classes": sorted(set(failure_classes)),
        "failure_information_present": failure_information_present,
        "attempts_gt_closes": attempts_gt_closes,
        "sources": sources,
        "notes": notes,
    }


def build_table(repo: Path = REPO) -> dict[str, Any]:
    """Build the recorded attempt table deterministically from committed evidence."""
    rows: list[dict[str, Any]] = []
    construction_dir = repo / "research" / "dev-corpus"
    for path in sorted(construction_dir.glob("*/construction-records/*.construction.json")):
        rows.append(_construction_row(repo, path))
    for experiment in ("xcii747", "xcii771"):
        kernel_dir = repo / "research" / "experiments" / experiment / "kernel"
        ledger_dir = repo / "research" / "experiments" / experiment / "attempt-ledgers"
        if not ledger_dir.is_dir():
            ledger_dir = None
        for path in sorted(kernel_dir.glob("*.json")):
            rows.append(
                _mutation_kernel_row(
                    repo, path, experiment=experiment, ledger_dir=ledger_dir
                )
            )
    rows.append(_reserve3_attempt2_row(repo))
    rows.sort(key=lambda row: row["id"])
    recorded_rows = [row for row in rows if row["attempts_recorded"]]
    numeric_rows = [row for row in rows if isinstance(row["attempts_taken"], int)]
    attempts_total = sum(int(row["attempts_taken"]) for row in numeric_rows)
    closes_total = sum(int(row["closes"]) for row in rows)
    refusals_total = sum(1 for row in rows if row["refused"])
    capped_total = sum(1 for row in rows if row["outcome"] == "capped")
    gt_rows = [row for row in rows if row["attempts_gt_closes"] is True]
    totals = {
        "rows_total": len(rows),
        "rows_with_recorded_attempts": len(recorded_rows),
        "rows_without_recorded_attempts": len(rows) - len(recorded_rows),
        "attempts_total": attempts_total,
        "closes_total": closes_total,
        "refusals_total": refusals_total,
        "capped_total": capped_total,
        "rows_attempts_gt_closes": len(gt_rows),
        "rows_attempts_gt_closes_ids": [row["id"] for row in gt_rows],
        "closes_vs_attempts": f"{closes_total} closes / {attempts_total} attempts",
        "refusals_vs_attempts": f"{refusals_total} refused / {attempts_total} attempts",
    }
    return {
        "schema": TABLE_SCHEMA,
        "generated_by": "tools/attempt_budget.py",
        "policy": {
            "protocol": "research/sealed/attempt-budget-protocol.json",
            "unlimited_budget_forbidden": True,
            "missing_historical_budget_label": "budget_not_recorded",
            "attempts_include_retries": True,
        },
        "rows": rows,
        "totals": totals,
    }


def render_table_json(doc: dict[str, Any]) -> str:
    return _canonical_json(doc, compact=False)


def _fmt_cell(value: Any) -> str:
    if value is None:
        return "—"
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, list):
        return ",".join(str(item) for item in value) if value else "—"
    return str(value)


def render_table_md(doc: dict[str, Any]) -> str:
    totals = doc["totals"]
    lines: list[str] = []
    lines.append("# Kernel attempt budget and recorded attempt table (T11.117.10)")
    lines.append("")
    lines.append(
        "Generated deterministically by `tools/attempt_budget.py table` from committed "
        "evidence. Every count, outcome, attempts-taken value and budget below is derived "
        "from the cited committed files; historical records without an explicit budget "
        "are labelled `budget_not_recorded` rather than given an invented budget."
    )
    lines.append("")
    lines.append("- Protocol: `research/sealed/attempt-budget-protocol.json` "
                 "(schema `tekmerion.kernel-attempt-budget-protocol/v1`).")
    lines.append("- Reproduce/check: `python3 tools/attempt_budget.py table --check`.")
    lines.append(
        "- Unlimited per-target trial-and-error is forbidden; every default, automatic "
        "retry and manual-switch kernel attempt counts against the preregistered budget."
    )
    lines.append("")
    lines.append("## Totals")
    lines.append("")
    lines.append(f"- Rows: {totals['rows_total']} "
                 f"({totals['rows_with_recorded_attempts']} with recorded attempts, "
                 f"{totals['rows_without_recorded_attempts']} without recorded attempts).")
    lines.append(f"- Attempts taken: {totals['attempts_total']}; closes: "
                 f"{totals['closes_total']}; refused rows: {totals['refusals_total']}; "
                 f"capped rows: {totals['capped_total']}.")
    lines.append(f"- Closes vs attempts: {totals['closes_vs_attempts']}.")
    lines.append(f"- Refusal vs attempt: {totals['refusals_vs_attempts']}.")
    lines.append(
        f"- Rows where attempts exceed closes: {totals['rows_attempts_gt_closes']}"
        + (
            " (" + ", ".join(f"`{item}`" for item in totals["rows_attempts_gt_closes_ids"]) + ")"
            if totals["rows_attempts_gt_closes_ids"]
            else ""
        )
        + "."
    )
    lines.append("")
    lines.append("## Recorded rows")
    lines.append("")
    lines.append(
        "| id | kind | task | outcome | closes | attempts | attempt_budget | budget_status | "
        "failure_classes | attempts>closes |"
    )
    lines.append("|---|---|---|---|---:|---:|---:|---|---|---|")
    for row in doc["rows"]:
        lines.append(
            "| `{id}` | `{kind}` | `{task}` | `{outcome}` | {closes} | {attempts} | "
            "{budget} | `{budget_status}` | {failure_classes} | {gt} |".format(
                id=row["id"],
                kind=row["kind"],
                task=row["task"],
                outcome=row["outcome"],
                closes=row["closes"],
                attempts=_fmt_cell(row["attempts_taken"]),
                budget=_fmt_cell(row["attempt_budget"]),
                budget_status=row["budget_status"],
                failure_classes=_fmt_cell(row["failure_classes"]),
                gt=_fmt_cell(row["attempts_gt_closes"]),
            )
        )
    lines.append("")
    lines.append("## Row details and sources")
    lines.append("")
    for row in doc["rows"]:
        lines.append(f"### `{row['id']}`")
        lines.append("")
        lines.append(
            f"- Task: `{row['task']}`; kind: `{row['kind']}`; outcome: `{row['outcome']}`; "
            f"closes: {row['closes']}; attempts taken: {_fmt_cell(row['attempts_taken'])}; "
            f"attempt budget: {_fmt_cell(row['attempt_budget'])} (`{row['budget_status']}`); "
            f"failure classes: {_fmt_cell(row['failure_classes'])}; "
            f"attempts>closes: {_fmt_cell(row['attempts_gt_closes'])}."
        )
        lines.append(f"- Notes: {row['notes']}")
        lines.append("- Sources:")
        for source in row["sources"]:
            lines.append(
                f"  - `{source['path']}` field `{source['field']}` line {source['line']}"
            )
        lines.append("")
    return "\n".join(lines)


def _display(path: Path, repo: Path) -> str:
    try:
        return path.resolve().relative_to(repo.resolve()).as_posix()
    except ValueError:
        return path.as_posix()


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def _cmd_validate_protocol(args: argparse.Namespace) -> int:
    result = validate_protocol(args.protocol)
    print(_canonical_json(result, compact=True))
    return 0 if result.get("ok") else 1


def _cmd_validate_preregistration(args: argparse.Namespace) -> int:
    result = validate_preregistration_budget(
        args.preregistration, target_task=args.target or None
    )
    print(_canonical_json(result, compact=True))
    return 0 if result.get("ok") else 1


def _cmd_check_ledger(args: argparse.Namespace) -> int:
    budget = args.budget
    prereg_result: dict[str, Any] | None = None
    if args.preregistration:
        prereg_result = extract_preregistered_budget(
            args.preregistration, target_task=args.target or None
        )
        if not prereg_result["ok"]:
            print(
                _canonical_json(
                    {
                        "ok": False,
                        "budget": None,
                        "attempts": 0,
                        "problems": prereg_result["problems"],
                        "preregistration": prereg_result,
                    },
                    compact=True,
                )
            )
            return 1
        if budget is not None and budget != prereg_result["budget"]:
            print(
                _canonical_json(
                    {
                        "ok": False,
                        "budget": budget,
                        "problems": [
                            "budget-argument-disagrees-with-preregistration:"
                            f"argument={budget}:preregistered={prereg_result['budget']}"
                        ],
                    },
                    compact=True,
                )
            )
            return 1
        budget = prereg_result["budget"]
    if budget is None:
        print(
            _canonical_json(
                {"ok": False, "budget": None, "problems": ["attempt_budget:missing"]},
                compact=True,
            )
        )
        return 1
    ledger_path = args.ledger
    if not os.path.isfile(ledger_path):
        print(
            _canonical_json(
                {
                    "ok": False,
                    "budget": budget,
                    "attempts": 0,
                    "problems": [f"ledger-missing:{ledger_path}"],
                },
                compact=True,
            )
        )
        return 1
    try:
        with open(ledger_path, "r", encoding="utf-8") as handle:
            ledger = json.load(handle)
    except (OSError, json.JSONDecodeError) as exc:
        print(
            _canonical_json(
                {
                    "ok": False,
                    "budget": budget,
                    "attempts": 0,
                    "problems": [f"ledger-unreadable:{exc}"],
                },
                compact=True,
            )
        )
        return 1
    result = validate_budgeted_ledger(
        ledger,
        budget=budget,
        ledger_path=ledger_path,
        base_dir=args.base_dir or None,
        require_transcripts=not args.allow_missing_transcript,
        require_failure_information=not args.no_require_failure_information,
        target_task=args.target or None,
    )
    if prereg_result is not None:
        result["preregistration"] = prereg_result
    print(_canonical_json(result, compact=True))
    return 0 if result.get("ok") else 1


def _cmd_table(args: argparse.Namespace) -> int:
    repo = Path(args.repo).resolve() if args.repo else REPO
    doc = build_table(repo)
    json_text = render_table_json(doc)
    md_text = render_table_md(doc)
    json_path = Path(args.json).resolve() if args.json else (repo / "research/axis-a/kernel-attempt-budget-table.json")
    md_path = Path(args.md).resolve() if args.md else (repo / "research/axis-a/kernel-attempt-budget-table.md")
    if args.write:
        json_path.parent.mkdir(parents=True, exist_ok=True)
        md_path.parent.mkdir(parents=True, exist_ok=True)
        json_path.write_text(json_text, encoding="utf-8")
        md_path.write_text(md_text, encoding="utf-8")
        print(
            f"attempt_budget_table: wrote rows={len(doc['rows'])} "
            f"attempts={doc['totals']['attempts_total']} closes={doc['totals']['closes_total']} "
            f"json={_display(json_path, repo)} md={_display(md_path, repo)}"
        )
        return 0
    if args.check:
        problems: list[str] = []
        if not json_path.exists() or json_path.read_text(encoding="utf-8") != json_text:
            problems.append(_display(json_path, repo))
        if not md_path.exists() or md_path.read_text(encoding="utf-8") != md_text:
            problems.append(_display(md_path, repo))
        if problems:
            print("attempt_budget_table: check=FAILED mismatch=" + ",".join(problems))
            return 1
        print(
            f"attempt_budget_table: check=ok rows={len(doc['rows'])} "
            f"attempts={doc['totals']['attempts_total']} closes={doc['totals']['closes_total']} "
            f"json={_display(json_path, repo)} md={_display(md_path, repo)}"
        )
        return 0
    print(
        f"attempt_budget_table: rows={len(doc['rows'])} "
        "use --write or --check"
    )
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="command", required=True)

    protocol = sub.add_parser("validate-protocol", help="validate the attempt-budget protocol")
    protocol.add_argument("--protocol", required=True)
    protocol.set_defaults(func=_cmd_validate_protocol)

    prereg = sub.add_parser(
        "validate-preregistration",
        help="validate that a preregistration records an explicit attempt budget",
    )
    prereg.add_argument("--preregistration", required=True)
    prereg.add_argument("--target", default="")
    prereg.set_defaults(func=_cmd_validate_preregistration)

    check = sub.add_parser(
        "check-ledger",
        aliases=["validate-budget", "validate-ledger"],
        help="validate a kernel-attempt ledger against an explicit budget",
    )
    check.add_argument("--ledger", required=True)
    check.add_argument("--budget", type=int, default=None)
    check.add_argument("--preregistration", default="")
    check.add_argument("--target", default="")
    check.add_argument("--base-dir", default="")
    check.add_argument("--allow-missing-transcript", action="store_true")
    check.add_argument("--no-require-failure-information", action="store_true")
    check.set_defaults(func=_cmd_check_ledger)

    table = sub.add_parser("table", help="generate or check the recorded attempt table")
    mode = table.add_mutually_exclusive_group()
    mode.add_argument("--write", action="store_true")
    mode.add_argument("--check", action="store_true")
    table.add_argument("--repo", default="")
    table.add_argument("--json", default="")
    table.add_argument("--md", default="")
    table.set_defaults(func=_cmd_table)

    args = parser.parse_args(argv)
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
