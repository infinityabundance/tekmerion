#!/usr/bin/env python3
"""Build the public-only reserve3 attempt-2 manifests (T11.118.5).

The attempt-2 preregistration is a separate, new artifact: the anchored
attempt-1 preregistration and run-result are left untouched.  These manifests
carry only the public object/query digests and the immutable post-XCII.748
freeze commit.  No upstream proof path is stored, read, listed or hashed.

Usage:
    python3 research/sealed/reserve3/attempt2/build_manifests.py \
        --freeze-commit <40-hex-sha> --write
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
HERE = Path(__file__).resolve().parent
TASK = "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT"
OBJECT = ".bench/s2n-bignum/arm/p384/bignum_tomont_p384.o"
QUERY = "research/sealed/reserve3/attempt2/queries/" + TASK + ".txt"
CONTRACTS = ROOT / "research/axis-a/reserve-target-contracts-v4.json"


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def build(freeze_commit: str) -> tuple[dict, dict, dict, dict]:
    if len(freeze_commit) != 40 or any(c not in "0123456789abcdef" for c in freeze_commit):
        raise SystemExit(f"reserve3 attempt2: freeze commit is not a 40-hex sha: {freeze_commit!r}")
    obj = ROOT / OBJECT
    statement = ROOT / QUERY
    if not obj.is_file() or not statement.is_file():
        raise SystemExit("reserve3 attempt2: missing public object or query")
    object_sha = sha256_file(obj)
    statement_sha = sha256_file(statement)
    contracts = json.loads(CONTRACTS.read_text(encoding="utf-8"))
    contract = next(
        (row for row in contracts.get("rows", []) if isinstance(row, dict) and row.get("task") == TASK),
        None,
    )
    if not isinstance(contract, dict):
        raise SystemExit("reserve3 attempt2: target absent from v4 contracts")
    if contract.get("query_sha256") != statement_sha:
        raise SystemExit("reserve3 attempt2: public query digest disagrees with v4 contract")
    if contract.get("object_sha256") not in (None, object_sha):
        raise SystemExit("reserve3 attempt2: object digest disagrees with v4 contract")
    if contract.get("preconditions", {}).get("limb_count") != 6:
        raise SystemExit("reserve3 attempt2: unexpected target limb count")
    if contract.get("modulus_class", {}).get("modulus_symbol") != "p_384":
        raise SystemExit("reserve3 attempt2: target modulus is not the real public p_384")
    object_path = os.path.relpath(obj, HERE).replace(os.sep, "/")
    targets = {
        "schema": "tekmerion.reserve3-attempt2-targets/v1",
        "generated_by": "research/sealed/reserve3/attempt2/build_manifests.py",
        "generated_for": "T11.118.5 (XCII.750) second attempt; first refused at routing before the kernel",
        "population": "reserve3",
        "attempt_number": 2,
        "public_query_only": True,
        "proof_accessed": False,
        "selection": {
            "rule": (
                "Single same target returned to the active reserve by the append-only "
                "void of attempt 1 (T11.118.5); one target only, no re-selection."
            ),
            "max_targets": 1,
            "ordering": "single selected id",
        },
        "targets": [
            {
                "task": TASK,
                "arch": "arm",
                "op": "tomont",
                "family": "p384",
                "query_shape_class": contract.get("query_shape_class"),
                "object": OBJECT,
                "object_sha256": object_sha,
                "query": QUERY,
                "query_sha256": statement_sha,
                "query_bytes": statement.stat().st_size,
                "query_source": "problems.json#query",
                "modulus_symbol": "p_384",
                "real_public_modulus": True,
                "like_modulus": False,
                "proof_accessed": False,
            }
        ],
    }
    tasks = [
        {
            "task": TASK,
            "arch": "arm",
            "object_path": object_path,
            "object_sha256": object_sha,
            "statement_path": "queries/" + TASK + ".txt",
            "statement_sha256": statement_sha,
            "status": "valid",
            "query_source": "problems.json#query",
            "proof_accessed": False,
        }
    ]
    base = {
        "protocol": "tekmerion-sealed",
        "version": 1,
        "synthetic": False,
        "generated_by": "research/sealed/reserve3/attempt2/build_manifests.py",
        "source_targets": "research/sealed/reserve3/attempt2/targets.json",
        "source_queries": "research/sealed/reserve3/queries.json",
        "public_query_object_only": True,
        "validation_proof_omitted": True,
        "tasks": tasks,
    }
    guard = {
        "freeze_commit": freeze_commit,
        "freeze_tag": freeze_commit,
        "sealed_ids": [TASK],
        "note": (
            "T11.118.5 / XCII.750 reserve3 attempt 2: second attempt; first refused at "
            "routing before the kernel. Immutable commit SHA freeze identity, one arm "
            "forward-Montgomery p384 target, public query/object only; no proof path "
            "is stored, read or hashed."
        ),
    }
    jail = dict(base)
    jail["sealed_guard"] = {
        "manifest": "guard-manifest.json",
        "freeze_tag": freeze_commit,
        "freeze_attestation": "freeze-attestation.json",
    }
    return targets, base, jail, guard


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--freeze-commit", required=True)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args(argv)
    targets, base, jail, guard = build(args.freeze_commit)
    outputs = {
        "targets.json": targets,
        "harness-manifest.json": base,
        "harness-manifest-jail.json": jail,
        "guard-manifest.json": guard,
    }
    for name, doc in outputs.items():
        text = json.dumps(doc, indent=2, sort_keys=True) + "\n"
        if args.write:
            (HERE / name).write_text(text, encoding="utf-8")
            print(f"wrote research/sealed/reserve3/attempt2/{name}")
        print(f"{name}_sha256 {hashlib.sha256(text.encode('utf-8')).hexdigest()}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
