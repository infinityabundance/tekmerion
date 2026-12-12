#!/usr/bin/env python3
"""Build the sealed-bench harness manifest from the preregistered targets.

T11.87.9.  This is a producer, not a result.  It reads the committed
``research/sealed/targets.json`` (the preregistered 12 targets) and
``research/sealed/queries.json`` (the extracted formal queries) and writes
``research/sealed/harness-manifest.json`` for ``tools/sealed_bench.py``.

The manifest is non-synthetic: ``synthetic: false`` and every task has status
``valid``.  Before writing, every declared digest is recomputed from the bytes
on disk:

* the object's SHA-256 must equal the target's ``object_sha256``;
* the extracted query's SHA-256 must equal ``queries.json``'s ``sha256``;
* the human target proof's SHA-256 must equal the target's ``spec_sha256``.

The query's ``source`` must be one of exactly two recorded forms: a retrieved
``.bench/*/<task>/query.txt`` artefact, or the opt-in benchmark-dataset field
``problems.json#query`` (``tools/extract_sealed_queries.py --query-from-problems``).
A ``.ml`` source is refused.  The proof file is only hashed, never opened for its
content.

Paths in the manifest are written relative to the manifest's own directory,
because ``tools/sealed_bench.py`` resolves them there (``base_dir`` is the
manifest's parent).  The harness re-verifies every object/statement digest
before it runs any construction engine.

Usage:
    python3 tools/make_sealed_manifest.py
"""

from __future__ import annotations

import hashlib
import json
import os
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
TARGETS = REPO / "research" / "sealed" / "targets.json"
QUERIES = REPO / "research" / "sealed" / "queries.json"
OUT = REPO / "research" / "sealed" / "harness-manifest.json"

PROTOCOL = "tekmerion-sealed"
VERSION = 1
EXPECTED_STATUS = "extracted"
MANIFEST_STATUS = "valid"
QUERY_SOURCE_PROBLEMS = "problems.json#query"


def refuse(message: str) -> "None":
    print(f"make_sealed_manifest: REFUSE: {message}", file=sys.stderr)
    raise SystemExit(2)


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def relative_to_manifest(path: Path, base: Path) -> str:
    """A path the harness resolves against the manifest's own directory."""
    return os.path.relpath(path.resolve(), base.resolve())


def main() -> int:
    try:
        targets_doc = json.loads(TARGETS.read_text(encoding="utf-8"))
    except FileNotFoundError:
        refuse(f"targets file not found: {TARGETS}")
    except json.JSONDecodeError as error:
        refuse(f"targets file is not valid JSON: {error}")
    try:
        queries_doc = json.loads(QUERIES.read_text(encoding="utf-8"))
    except FileNotFoundError:
        refuse(f"queries file not found: {QUERIES}")
    except json.JSONDecodeError as error:
        refuse(f"queries file is not valid JSON: {error}")

    targets = targets_doc.get("targets")
    queries = queries_doc.get("targets")
    if not isinstance(targets, list) or not targets:
        refuse("targets.json has no non-empty 'targets' list")
    if not isinstance(queries, list) or not queries:
        refuse("queries.json has no non-empty 'targets' list")
    if len(targets) != len(queries):
        refuse(
            f"target/query count disagrees: targets={len(targets)} queries={len(queries)}"
        )

    counts = queries_doc.get("counts")
    if not isinstance(counts, dict):
        refuse("queries.json has no 'counts' object")
    if counts.get("targets") != len(targets):
        refuse(
            f"queries.json counts.targets={counts.get('targets')!r} disagrees with "
            f"target count {len(targets)}"
        )
    if counts.get("extracted") != len(targets):
        refuse(
            f"queries.json counts.extracted={counts.get('extracted')!r} disagrees "
            f"with target count {len(targets)}"
        )

    by_task: dict[str, dict] = {}
    for query in queries:
        task = query.get("task")
        if not isinstance(task, str) or not task:
            refuse(f"query entry without a task id: {query!r}")
        if task in by_task:
            refuse(f"duplicate query for task {task!r}")
        by_task[task] = query

    base = OUT.parent
    tasks_out: list[dict] = []
    seen: set[str] = set()
    for index, target in enumerate(targets):
        task = target.get("task")
        arch = target.get("arch")
        if not isinstance(task, str) or not task:
            refuse(f"targets[{index}] has no task id")
        if task in seen:
            refuse(f"duplicate target task {task!r}")
        seen.add(task)
        if arch not in ("arm", "x86"):
            refuse(f"target {task!r} has unsupported arch {arch!r}")

        query = by_task.get(task)
        if query is None:
            refuse(f"no extracted query for target {task!r}")
        if query.get("arch") != arch:
            refuse(
                f"target {task!r} arch {arch!r} disagrees with query arch "
                f"{query.get('arch')!r}"
            )
        if query.get("status") != EXPECTED_STATUS:
            refuse(
                f"target {task!r} query status is {query.get('status')!r}, "
                f"expected {EXPECTED_STATUS!r}"
            )
        source = query.get("source")
        if not isinstance(source, str) or not source:
            refuse(f"target {task!r} query has no recorded source")
        if source.lower().endswith(".ml"):
            refuse(f"target {task!r} query source points at a .ml proof: {source!r}")
        if source != QUERY_SOURCE_PROBLEMS and "query.txt" not in source:
            refuse(
                f"target {task!r} query source {source!r} is neither a retrieved "
                f"query.txt nor {QUERY_SOURCE_PROBLEMS!r}"
            )

        object_path = REPO / target["object"]
        spec_path = REPO / target["spec"]
        query_path = REPO / query["query"]

        for label, path, expected in (
            ("object", object_path, target.get("object_sha256")),
            ("spec", spec_path, target.get("spec_sha256")),
            ("query", query_path, query.get("sha256")),
        ):
            if not isinstance(expected, str) or not expected:
                refuse(f"target {task!r} has no declared {label} digest")
            if not path.is_file():
                refuse(f"target {task!r} {label} is not a file: {path}")
            actual = sha256_file(path)
            if actual != expected.lower():
                refuse(
                    f"target {task!r} {label} digest mismatch: "
                    f"declared={expected.lower()} actual={actual}"
                )

        tasks_out.append(
            {
                "task": task,
                "arch": arch,
                "object_path": relative_to_manifest(object_path, base),
                "object_sha256": target["object_sha256"],
                "statement_path": relative_to_manifest(query_path, base),
                "statement_sha256": query["sha256"],
                "status": MANIFEST_STATUS,
                "validation_proof_path": relative_to_manifest(spec_path, base),
                "validation_proof_sha256": target["spec_sha256"],
            }
        )

    if len(tasks_out) != len(targets):
        refuse(f"emitted task count {len(tasks_out)} != target count {len(targets)}")

    manifest = {
        "protocol": PROTOCOL,
        "version": VERSION,
        "synthetic": False,
        "generated_by": "tools/make_sealed_manifest.py",
        "source_targets": TARGETS.relative_to(REPO).as_posix(),
        "source_queries": QUERIES.relative_to(REPO).as_posix(),
        "tasks": tasks_out,
    }

    OUT.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    digest = sha256_file(OUT)
    print(f"wrote {OUT.relative_to(REPO).as_posix()} ({len(tasks_out)} tasks)")
    print(f"manifest_sha256 {digest}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
