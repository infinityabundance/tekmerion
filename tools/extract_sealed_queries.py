#!/usr/bin/env python3
"""Separate the formal sealed queries from the upstream proofs (XCII.228 / T11.43.7).

The pilot must hash the *query* — the formal statement handed to the engine —
without ever opening the upstream `.ml` proof.  In this clone a query that has
already been retrieved by the benchmark lives at a stable, task-named path:

    .bench/*/<task>/query.txt

For each of the 12 frozen tasks this tool looks for such an artefact.

* Found: it is copied verbatim to ``research/sealed/queries/<task>.txt``,
  hashed, and recorded with ``status: extracted`` and its source path.
* Not found: it is recorded with ``status: absent`` and the exact reason
  ``not retrieved locally; requires the benchmark retrieval step, not the
  upstream .ml``.  The proof is **not** opened, parsed, or reconstructed from;
  absence stays absence.

``--query-from-problems`` (opt-in; the default is unchanged) adds one explicit,
recorded fallback source for a fresh population that has no retrieved
``query.txt``.  When no retrieved artefact exists, the query is taken verbatim
from the benchmark dataset ``.bench/problems.json`` field ``query`` (a benchmark
artefact, not the human proof script) and recorded as
``source: "problems.json#query"`` with the SHA-256 and byte length of the exact
bytes taken.  The upstream ``.ml`` proof is still never opened; it is only
hashed by the selector.  Without the flag the output is byte-for-byte what this
tool produced before (the frozen pilot's default behaviour).

The output ``research/sealed/queries.json`` therefore separates the query from
the proof: the query is committed under ``research/sealed/queries/`` and the
proof is never consulted.

Determinism: targets are sorted by task id, source paths are sorted, and no
timestamp is written.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MANIFEST = ROOT / "research/sealed/targets.json"
QUERIES_DIR = ROOT / "research/sealed/queries"
BENCH = ROOT / ".bench"
PROBLEMS = BENCH / "problems.json"
PROBLEMS_SOURCE = "problems.json#query"

ABSENT_REASON = (
    "not retrieved locally; requires the benchmark retrieval step, not the "
    "upstream .ml"
)

PROBLEMS_ABSENT_REASON = (
    "no retrieved .bench/*/<task>/query.txt and no 'query' field in "
    ".bench/problems.json; the upstream .ml proof is not used"
)

RULE = (
    "The query is never taken from the proof. A query is recorded only from an "
    "already-retrieved benchmark artefact under .bench/*/<task>/query.txt; the "
    "upstream .ml proof is not opened, parsed, or reconstructed from. When no "
    "retrieved query exists the status is 'absent'."
)

PROBLEMS_RULE = (
    "The query is never taken from the proof. A query is recorded from an "
    "already-retrieved benchmark artefact under .bench/*/<task>/query.txt when "
    "one exists. With --query-from-problems, and only when no retrieved "
    "artefact exists, it is taken verbatim from the 'query' field of the "
    "benchmark dataset .bench/problems.json (a benchmark artefact, not the "
    "human proof script) and recorded as source 'problems.json#query' with the "
    "SHA-256 of the exact bytes taken. The upstream .ml proof is only hashed, "
    "never opened, parsed, or reconstructed from. When neither source exists "
    "the status is 'absent'."
)


def manifest_digest() -> tuple[str, str]:
    text = MANIFEST.read_text(encoding="utf-8")
    digest = hashlib.sha256(text.encode("utf-8")).hexdigest()
    return digest, digest[:8]


def load_targets() -> list[dict]:
    with MANIFEST.open(encoding="utf-8") as handle:
        document = json.load(handle)
    return document["targets"]


def retrieved_queries() -> dict[str, list[str]]:
    """Map task id -> sorted list of repository-relative ``query.txt`` paths."""
    found: dict[str, list[str]] = {}
    if not BENCH.is_dir():
        return found
    for dirpath, dirnames, filenames in os.walk(BENCH):
        # The sealed benchmark tree is off-limits (brief: do not touch it).
        if "s2n-bignum-bench" in dirnames:
            dirnames.remove("s2n-bignum-bench")
        if "query.txt" not in filenames:
            continue
        task = os.path.basename(dirpath)
        path = Path(dirpath) / "query.txt"
        found.setdefault(task, []).append(path.relative_to(ROOT).as_posix())
    for paths in found.values():
        paths.sort()
    return found


def load_problems() -> dict[str, object]:
    """The benchmark problem set: task id -> entry with a ``query`` field."""
    with PROBLEMS.open(encoding="utf-8") as handle:
        document = json.load(handle)
    if not isinstance(document, dict):
        raise SystemExit(f"extract_sealed_queries: {PROBLEMS} is not a JSON object")
    return document


def display_query_path(destination: Path) -> str:
    """Repository-relative when possible, absolute otherwise (unchanged default)."""
    resolved = destination.resolve()
    try:
        return resolved.relative_to(ROOT.resolve()).as_posix()
    except ValueError:
        return resolved.as_posix()


def problems_query(problems: dict[str, object], task: str) -> str | None:
    entry = problems.get(task)
    if not isinstance(entry, dict):
        return None
    text = entry.get("query")
    if not isinstance(text, str) or not text.strip():
        return None
    return text


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--out",
        default=str(ROOT / "research/sealed/queries.json"),
        help="output path (default: research/sealed/queries.json)",
    )
    parser.add_argument(
        "--queries-dir",
        default=str(QUERIES_DIR),
        help="directory for extracted query copies",
    )
    parser.add_argument(
        "--query-from-problems",
        action="store_true",
        help="when no retrieved query.txt exists, take the task's verbatim "
        "'query' field from .bench/problems.json and record source "
        "'problems.json#query' (benchmark dataset, not the proof)",
    )
    args = parser.parse_args(argv)

    queries_dir = Path(args.queries_dir)
    digest, prefix = manifest_digest()
    available = retrieved_queries()
    problems = load_problems() if args.query_from_problems else None
    problems_digest = (
        hashlib.sha256(PROBLEMS.read_bytes()).hexdigest()
        if args.query_from_problems
        else None
    )

    entries = []
    extracted = 0
    absent = 0
    for target in sorted(load_targets(), key=lambda item: item["task"]):
        task = target["task"]
        sources = available.get(task, [])
        if sources:
            source = sources[0]
            data = (ROOT / source).read_bytes()
            queries_dir.mkdir(parents=True, exist_ok=True)
            destination = queries_dir / f"{task}.txt"
            destination.write_bytes(data)
            entries.append(
                {
                    "task": task,
                    "arch": target["arch"],
                    "status": "extracted",
                    "source": source,
                    "query": display_query_path(destination),
                    "sha256": hashlib.sha256(data).hexdigest(),
                    "bytes": len(data),
                    "reason": None,
                }
            )
            extracted += 1
            continue

        problem_text = (
            problems_query(problems, task) if problems is not None else None
        )
        if problem_text is not None:
            data = problem_text.encode("utf-8")
            queries_dir.mkdir(parents=True, exist_ok=True)
            destination = queries_dir / f"{task}.txt"
            destination.write_bytes(data)
            entries.append(
                {
                    "task": task,
                    "arch": target["arch"],
                    "status": "extracted",
                    "source": PROBLEMS_SOURCE,
                    "query": display_query_path(destination),
                    "sha256": hashlib.sha256(data).hexdigest(),
                    "bytes": len(data),
                    "reason": None,
                }
            )
            extracted += 1
        else:
            entries.append(
                {
                    "task": task,
                    "arch": target["arch"],
                    "status": "absent",
                    "source": None,
                    "query": None,
                    "sha256": None,
                    "bytes": None,
                    "reason": (
                        PROBLEMS_ABSENT_REASON
                        if args.query_from_problems
                        else ABSENT_REASON
                    ),
                }
            )
            absent += 1

    document = {
        "schema": "sealed-query-separation/v1",
        "generated_by": "tools/extract_sealed_queries.py",
        "manifest_sha256": digest,
        "manifest_sha256_prefix": prefix,
        "rule": PROBLEMS_RULE if args.query_from_problems else RULE,
        "counts": {
            "targets": len(entries),
            "extracted": extracted,
            "absent": absent,
        },
        "targets": entries,
    }
    if problems_digest is not None:
        document["problems_sha256"] = problems_digest

    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(document, indent=2, sort_keys=True) + "\n", encoding="utf-8")

    print(
        f"extract_sealed_queries: wrote {out} "
        f"(extracted={extracted}, absent={absent}, targets={len(entries)})"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
