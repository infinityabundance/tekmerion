#!/usr/bin/env python3
"""Validate XCII.548 drift accounting in the variant manifest (T11.95.6).

The XCII.548 sweep continued across two commits (`d49d9a4` reproducible build,
`c7b0d0d` answer versioning) that landed after the frozen revision `1ce08bc4`.
Rows completed before the drift are the frozen measurement; rows completed after
it are diagnostic only and must not be counted as frozen `checked` results.

This validator refuses a manifest unless:

  * every variant row declares `phase` in {"pre-drift", "post-drift"} and a
    non-empty `drift_reason`;
  * the top-level `pre_drift_counts` / `post_drift_counts` equal the counts
    recomputed from the rows (no row counted in the wrong phase); and
  * those per-phase counts reconcile with the receipted totals in
    `research/receipts/xcii548-single-engine.md` ("Drift notice"):
      pre-drift  — schedule 29 checked / 21 failed, substitution 18 checked / 0 failed
      post-drift — substitution 30 checked / 0 failed, register 21 checked / 0 failed / 29 not run

Because the frozen tally is derived only from `pre-drift` rows, a `post-drift`
row can never be counted as a frozen `checked` result: promoting one to
`pre-drift` breaks reconciliation with the receipt and is refused.

Usage:
    python3 research/experiments/xcii548/validate_manifest.py [MANIFEST]

Exit status: 0 when the manifest reconciles, 1 otherwise.
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

PRE_DRIFT = "pre-drift"
POST_DRIFT = "post-drift"
PHASES = (PRE_DRIFT, POST_DRIFT)

# Receipted totals: research/receipts/xcii548-single-engine.md, "Drift notice".
EXPECTED_PRE = {
    "schedule_reordering": {"checked": 29, "failed": 21, "not_run": 0},
    "instruction_substitution": {"checked": 18, "failed": 0, "not_run": 0},
}
EXPECTED_POST = {
    "instruction_substitution": {"checked": 30, "failed": 0, "not_run": 0},
    "register_permutation": {"checked": 21, "failed": 0, "not_run": 29},
}

COUNT_FIELDS = ("total", "checked", "failed", "not_run", "crashed")


def _bucket(row: dict) -> str:
    status = row.get("kernel_status")
    if status == "checked":
        return "checked"
    if status in ("tactic-failed", "refused", "failed"):
        return "failed"
    if status in ("not-run", "not_run"):
        return "not_run"
    if status == "crashed":
        return "crashed"
    return "other"


def _empty() -> dict:
    return {"total": 0, "checked": 0, "failed": 0, "not_run": 0, "crashed": 0}


def count_rows(doc: dict) -> tuple[dict, dict]:
    """Return (pre_drift_counts, post_drift_counts) recomputed from the rows."""
    pre: dict[str, dict] = {}
    post: dict[str, dict] = {}
    for row in doc.get("variants") or doc.get("entries") or []:
        phase = row.get("phase")
        if phase == PRE_DRIFT:
            target = pre
        elif phase == POST_DRIFT:
            target = post
        else:
            continue
        counter = target.setdefault(row.get("operator"), _empty())
        counter["total"] += 1
        counter[_bucket(row)] += 1
    return pre, post


def _cmp_declared(computed: dict, declared, label: str, problems: list[str]) -> None:
    declared = declared or {}
    for operator in sorted(set(computed) | set(declared)):
        got = computed.get(operator, {})
        want = declared.get(operator, {})
        for field in COUNT_FIELDS:
            if got.get(field, 0) != want.get(field, 0):
                problems.append(
                    f"{label}[{operator}].{field}: declared {want.get(field, 0)} "
                    f"!= computed {got.get(field, 0)}"
                )


def _cmp_expected(computed: dict, expected: dict, label: str, problems: list[str]) -> None:
    for operator in sorted(set(computed) | set(expected)):
        got = computed.get(operator, {})
        want = expected.get(operator, {})
        for field in ("checked", "failed", "not_run"):
            if got.get(field, 0) != want.get(field, 0):
                problems.append(
                    f"{label}[{operator}].{field}: receipt {want.get(field, 0)} "
                    f"!= computed {got.get(field, 0)}"
                )


def validate(doc: dict) -> list[str]:
    problems: list[str] = []
    rows = doc.get("variants") or doc.get("entries")
    if not isinstance(rows, list) or not rows:
        return ["manifest has no variants"]

    for index, row in enumerate(rows):
        label = f"row {index} {row.get('operator')}/{row.get('index')}"
        phase = row.get("phase")
        if phase not in PHASES:
            problems.append(f"{label}: phase {phase!r} is not one of {PHASES}")
        reason = row.get("drift_reason")
        if not isinstance(reason, str) or not reason.strip():
            problems.append(f"{label}: drift_reason is empty")

    pre, post = count_rows(doc)
    _cmp_declared(pre, doc.get("pre_drift_counts"), "pre_drift_counts", problems)
    _cmp_declared(post, doc.get("post_drift_counts"), "post_drift_counts", problems)
    _cmp_expected(pre, EXPECTED_PRE, "pre_drift_counts", problems)
    _cmp_expected(post, EXPECTED_POST, "post_drift_counts", problems)

    frozen_checked = sum(counter.get("checked", 0) for counter in pre.values())
    receipted_checked = sum(counter["checked"] for counter in EXPECTED_PRE.values())
    if frozen_checked != receipted_checked:
        problems.append(
            f"frozen checked total {frozen_checked} != receipted {receipted_checked}"
        )

    counted = sum(c.get("total", 0) for c in pre.values()) + sum(
        c.get("total", 0) for c in post.values()
    )
    if counted != len(rows):
        problems.append(f"pre+post rows counted {counted} != {len(rows)} variant rows")
    return problems


def main(argv: list[str] | None = None) -> int:
    argv = sys.argv[1:] if argv is None else argv
    default = Path(__file__).with_name("variant-manifest.json")
    path = Path(argv[0]) if argv else default
    doc = json.loads(path.read_text(encoding="utf-8"))
    problems = validate(doc)
    if problems:
        print(f"validate_manifest: REFUSED {path}", file=sys.stderr)
        for problem in problems:
            print(f"  {problem}", file=sys.stderr)
        return 1
    print(
        f"validate_manifest: OK {path} "
        f"(pre-drift + post-drift counts reconcile with the receipt)"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
