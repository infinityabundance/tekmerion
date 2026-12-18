#!/usr/bin/env python3
"""Build the single-target reserve3 target record (T11.117.15, XCII.728).

Reads only the public benchmark query field in ``.bench/problems.json`` and the
public ELF object metadata (its bytes hashed for manifest integrity).  It never
opens, lists or hashes the upstream proof path ``.bench/s2n-bignum/arm/proofs``.

Usage:
    python3 research/sealed/reserve3/build_targets.py --write
"""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent
TASK = "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT"
OBJECT = ".bench/s2n-bignum/arm/p384/bignum_tomont_p384.o"
PROBLEMS = ROOT / ".bench/problems.json"
CONTRACTS = ROOT / "research/axis-a/reserve-target-contracts-v4.json"


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def build() -> dict:
    obj = ROOT / OBJECT
    if not obj.is_file():
        raise SystemExit(f"reserve3: public object missing: {obj}")
    object_sha = sha256_bytes(obj.read_bytes())
    problems = json.loads(PROBLEMS.read_text(encoding="utf-8"))
    entry = problems.get(TASK)
    if not isinstance(entry, dict) or not isinstance(entry.get("query"), str):
        raise SystemExit(f"reserve3: no public query for {TASK}")
    query_text = entry["query"]
    query_bytes = query_text.encode("utf-8")
    query_sha = sha256_bytes(query_bytes)
    contracts = json.loads(CONTRACTS.read_text(encoding="utf-8"))
    rows = {
        row.get("task"): row
        for row in contracts.get("rows", [])
        if isinstance(row, dict)
    }
    contract = rows.get(TASK)
    if not isinstance(contract, dict) or contract.get("query_sha256") != query_sha:
        raise SystemExit("reserve3: public query digest disagrees with v4 contract")
    if contract.get("preconditions", {}).get("limb_count") != 6:
        raise SystemExit("reserve3: unexpected target limb count")
    if contract.get("modulus_class", {}).get("modulus_symbol") != "p_384":
        raise SystemExit("reserve3: target modulus is not the real public p_384")

    queries_dir = HERE / "queries"
    queries_dir.mkdir(parents=True, exist_ok=True)
    (queries_dir / f"{TASK}.txt").write_bytes(query_bytes)

    return {
        "schema": "tekmerion.reserve3-targets/v1",
        "generated_by": "research/sealed/reserve3/build_targets.py",
        "generated_for": "T11.117.15 (XCII.728) single-target cold protected spend",
        "population": "reserve3",
        "public_query_only": True,
        "proof_accessed": False,
        "selection": {
            "rule": (
                "Single preregistered reserve id selected by T11.117.15: the "
                "lexicographically first arm forward_montgomery_conversion id "
                "with a valid v4 matching private tomont witness in the v4 "
                "eligibility re-derivation; one target only."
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
                "query_shape_class": "forward_montgomery_conversion",
                "object": OBJECT,
                "object_sha256": object_sha,
                "query": f"research/sealed/reserve3/queries/{TASK}.txt",
                "query_sha256": query_sha,
                "query_bytes": len(query_bytes),
                "query_source": "problems.json#query",
                "modulus_symbol": "p_384",
                "real_public_modulus": True,
                "like_modulus": False,
                "proof_accessed": False,
            }
        ],
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args(argv)
    doc = build()
    text = json.dumps(doc, indent=2, sort_keys=True) + "\n"
    if args.write:
        destination = HERE / "targets.json"
        destination.write_text(text, encoding="utf-8")
        print(f"wrote {destination.relative_to(ROOT).as_posix()}")
    print("targets_sha256 " + sha256_bytes(text.encode("utf-8")))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
