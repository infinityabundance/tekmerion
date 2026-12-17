#!/usr/bin/env python3
"""Reproducible upstream event-trace baseline count from public metadata.

Reads ONLY the public benchmark metadata field ``query``, ``category`` and the
``json.theorem_name`` / ``json.filename`` metadata from
``.bench/s2n-bignum-bench/problems.json``.  It never opens an upstream proof
file or any ``ml_files`` tree.

Method (every count below is defined by one regex over the exact query text):

* ``ensures_word``: regex ``\\bensures\\b`` in the query;
* ``events_word``: regex ``\\bevents\\b`` in the query;
* ``maychange_events``: exact substring ``MAYCHANGE [events]``;
* ``functional_correctness``: ``category`` is
  ``functional_correctness_arm`` or ``functional_correctness_x86``;
* ``ensures_and_events``: both ``ensures_word`` and ``events_word``;
* two-state token counts use word-boundary ``\\bs1\\b`` / ``\\bs2\\b`` and are
  explicitly token counts, not a claim that the query is a two-run theorem.

Usage:
    python3 research/experiments/xcii710/upstream_baseline.py
    python3 research/experiments/xcii710/upstream_baseline.py --check
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
DEFAULT_PROBLEMS = ROOT / ".bench" / "s2n-bignum-bench" / "problems.json"
DEFAULT_OUT = Path(__file__).resolve().parent / "upstream-baseline.json"

ENSURES = re.compile(r"\bensures\b")
EVENTS = re.compile(r"\bevents\b")
READ_EVENTS = re.compile(r"\bread\s+events\b")
S1 = re.compile(r"\bs1\b")
S2 = re.compile(r"\bs2\b")
BOTH_S1_S2 = re.compile(r"(?=.*\bs1\b)(?=.*\bs2\b)", re.S)
ENSURES2 = re.compile(r"\bensures2\b")
STATE_PAIR = re.compile(r"\(\s*s1\s*:\s*\w*state\s*\)")


def measure(problems_path: Path) -> dict:
    data = json.loads(problems_path.read_text())
    keys = sorted(data)
    total = len(keys)
    categories: dict[str, int] = {}
    for key in keys:
        category = data[key].get("category", "")
        categories[category] = categories.get(category, 0) + 1

    def queries(predicate):
        return [key for key in keys if predicate(data[key])]

    def has(pattern, query):
        return pattern.search(query) is not None

    fc_categories = {"functional_correctness_arm", "functional_correctness_x86"}
    fc_keys = [key for key in keys if data[key].get("category") in fc_categories]
    arm_keys = [key for key in keys if key.startswith("arm.")]
    x86_keys = [key for key in keys if key.startswith("x86.")]
    common_keys = [key for key in keys if key.startswith("common.")]

    def stats(subset):
        qs = {key: data[key]["query"] for key in subset}
        return {
            "problems": len(subset),
            "ensures_word": sum(1 for q in qs.values() if has(ENSURES, q)),
            "events_word": sum(1 for q in qs.values() if has(EVENTS, q)),
            "ensures_and_events": sum(
                1 for q in qs.values() if has(ENSURES, q) and has(EVENTS, q)
            ),
            "maychange_events": sum(1 for q in qs.values() if "MAYCHANGE [events]" in q),
            "read_events": sum(1 for q in qs.values() if has(READ_EVENTS, q)),
            "s1_or_s2_token": sum(
                1 for q in qs.values() if has(S1, q) or has(S2, q)
            ),
            "both_s1_and_s2_token": sum(1 for q in qs.values() if has(BOTH_S1_S2, q)),
            "ensures2_word": sum(1 for q in qs.values() if has(ENSURES2, q)),
            "state_pair_s1_annotation": sum(1 for q in qs.values() if has(STATE_PAIR, q)),
        }

    all_stats = stats(keys)
    arm_stats = stats(arm_keys)
    x86_stats = stats(x86_keys)
    common_stats = stats(common_keys)
    fc_stats = stats(fc_keys)
    fc_unique_names = sorted(
        {data[key]["json"].get("theorem_name", "") for key in fc_keys}
    )
    fc_unique_files = sorted(
        {data[key]["json"].get("filename", "") for key in fc_keys}
    )
    return {
        "source": "public problems.json metadata only (query/category/json fields); no proof file read",
        "dataset_sha256": hashlib.sha256(problems_path.read_bytes()).hexdigest(),
        "total_problems": total,
        "categories": dict(sorted(categories.items())),
        "all": all_stats,
        "arm_prefix": arm_stats,
        "x86_prefix": x86_stats,
        "common_prefix": common_stats,
        "functional_correctness": {
            **fc_stats,
            "unique_theorem_names": len(fc_unique_names),
            "unique_filenames": len(fc_unique_files),
            "with_maychange_events_fraction_note": "event-trace-bearing safety-spec queries, not separate two-run CT theorems",
        },
        "notes": [
            "ensures_word over arm.*+x86.* = 1095 matches the review's provisional count.",
            "functional_correctness categories contain 898 problem queries (463 arm + 435 x86); 830 expose MAYCHANGE [events].",
            "The review's provisional 11 s1/s2 two-state count matches common.* queries containing token s1 or s2 (11); it is not a count of functional routines with two-run event-trace theorems, which is 0 in this public query metadata.",
            "SOUNDNESS.md A3 states formal constant-time proofs exist for all functions currently used by AWS-LC; that prose is not a count and those separate proofs are not exposed as problems.json queries.",
        ],
    }


def render(report: dict) -> str:
    return json.dumps(report, indent=2, sort_keys=True) + "\n"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--problems", type=Path, default=DEFAULT_PROBLEMS)
    parser.add_argument("--out", type=Path, default=DEFAULT_OUT)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args(argv)
    report = measure(args.problems)
    text = render(report)
    if args.check:
        if not args.out.exists() or args.out.read_text() != text:
            print(f"upstream_baseline: {args.out} is stale", file=sys.stderr)
            return 1
        print(f"upstream_baseline: OK {args.out}")
        return 0
    args.out.write_text(text)
    print(f"upstream_baseline: wrote {args.out}")
    print(f"total_problems {report['total_problems']}")
    print(f"arm_x86_ensures {report['arm_prefix']['ensures_word'] + report['x86_prefix']['ensures_word']}")
    print(f"functional_correctness {report['functional_correctness']['problems']}")
    print(f"functional_correctness_maychange_events {report['functional_correctness']['maychange_events']}")
    print(f"ensures_and_events_all {report['all']['ensures_and_events']}")
    print(f"common_s1_or_s2 {report['common_prefix']['s1_or_s2_token']}")
    print(f"functional_correctness_both_s1_s2 {report['functional_correctness']['both_s1_and_s2_token']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
