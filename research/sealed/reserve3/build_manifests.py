#!/usr/bin/env python3
"""Build the public-only reserve3 harness and guard manifests (T11.117.15).

The harness manifest carries only public object/query digests.  It deliberately
omits any ``validation_proof_path``: the upstream proof tree is never read,
listed or hashed.  All digests are recomputed from the files on disk.

Usage:
    python3 research/sealed/reserve3/build_manifests.py --freeze-commit <40-hex-sha> --write
"""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def relative(path: Path) -> str:
    return path.resolve().relative_to(ROOT.resolve()).as_posix()


def build(freeze_commit: str) -> tuple[dict, dict, dict]:
    targets_doc = json.loads((HERE / "targets.json").read_text(encoding="utf-8"))
    queries_doc = json.loads((HERE / "queries.json").read_text(encoding="utf-8"))
    targets = targets_doc["targets"]
    queries = {row["task"]: row for row in queries_doc["targets"]}
    tasks: list[dict] = []
    for target in targets:
        task = target["task"]
        objective = ROOT / target["object"]
        statement = ROOT / target["query"]
        query = queries[task]
        if not objective.is_file() or not statement.is_file():
            raise SystemExit(f"reserve3: missing public input for {task}")
        object_sha = sha256_file(objective)
        statement_sha = sha256_file(statement)
        if object_sha != target["object_sha256"]:
            raise SystemExit(f"reserve3: object digest mismatch for {task}")
        if statement_sha != target["query_sha256"] or statement_sha != query["sha256"]:
            raise SystemExit(f"reserve3: query digest mismatch for {task}")
        tasks.append(
            {
                "task": task,
                "arch": target["arch"],
                "object_path": "../../../" + target["object"],
                "object_sha256": object_sha,
                "statement_path": "queries/" + f"{task}.txt",
                "statement_sha256": statement_sha,
                "status": "valid",
                "query_source": query["source"],
                "proof_accessed": False,
            }
        )
    base = {
        "protocol": "tekmerion-sealed",
        "version": 1,
        "synthetic": False,
        "generated_by": "research/sealed/reserve3/build_manifests.py",
        "source_targets": "research/sealed/reserve3/targets.json",
        "source_queries": "research/sealed/reserve3/queries.json",
        "public_query_object_only": True,
        "validation_proof_omitted": True,
        "tasks": tasks,
    }
    guard = {
        "freeze_commit": freeze_commit,
        "freeze_tag": freeze_commit,
        "sealed_ids": [task["task"] for task in tasks],
        "note": (
            "T11.117.15 / XCII.728 single-target reserve3 spend: immutable commit "
            "SHA freeze identity, one arm forward-Montgomery p384 target, public "
            "query/object only; no proof path is stored, read or hashed."
        ),
    }
    jail = dict(base)
    jail["sealed_guard"] = {
        "manifest": "guard-manifest.json",
        "freeze_tag": freeze_commit,
        "freeze_attestation": "freeze-attestation.json",
    }
    return base, jail, guard


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--freeze-commit", required=True)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args(argv)
    base, jail, guard = build(args.freeze_commit)
    outputs = {
        "harness-manifest.json": base,
        "harness-manifest-jail.json": jail,
        "guard-manifest.json": guard,
    }
    for name, doc in outputs.items():
        text = json.dumps(doc, indent=2, sort_keys=True) + "\n"
        if args.write:
            (HERE / name).write_text(text, encoding="utf-8")
            print(f"wrote research/sealed/reserve3/{name}")
        print(f"{name}_sha256 {hashlib.sha256(text.encode('utf-8')).hexdigest()}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
