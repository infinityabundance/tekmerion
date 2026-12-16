#!/usr/bin/env python3
"""T11.109.1 (XCII.679): deterministic reserve2 selection from static classification.

Selection rule (written before any engine run):

    Among active reserve ids classified in-scope for a frozen constructor by
    public query shape alone, take all sorted by task id, up to 4 targets; if
    none, do not spend.

Reads the deterministic Phase 1 classification
(research/experiments/xcii678/reserve-classification.json), takes its
in-scope ids sorted up to 4, and writes research/sealed/reserve2/targets.json
with the public metadata (arch/op/family), the ELF object path and SHA-256,
and the upstream proof path with its SHA-256 computed by hash only. The proof
text is never opened for content, parsed, or copied.

Usage:
    python3 research/sealed/reserve2/select_reserve2.py --write-targets
"""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
CLASSIFICATION = ROOT / "research/experiments/xcii678/reserve-classification.json"
RESERVE = ROOT / "research/axis-a/sealed-reserve.json"
OUT_DIR = Path(__file__).resolve().parent
TARGETS = OUT_DIR / "targets.json"
S2N = ROOT / ".bench/s2n-bignum"

SELECTION_RULE = (
    "Among active reserve ids classified in-scope for a frozen constructor by "
    "public query shape alone, take all sorted by task id, up to 4 targets; "
    "if none, do not spend."
)
MAX_TARGETS = 4


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def derive_paths(task: str) -> tuple[str, Path, Path]:
    parts = task.split(".")
    if len(parts) != 3:
        raise SystemExit(f"malformed task id: {task}")
    arch, base, _theorem = parts
    if arch not in ("arm", "x86"):
        raise SystemExit(f"unsupported arch in task id: {task}")
    objects = sorted(
        path
        for path in (S2N / arch).rglob(f"{base}.o")
        if "proofs" not in path.parts
    )
    if len(objects) != 1:
        raise SystemExit(
            f"expected exactly one object for {task}, found {len(objects)}: {objects}"
        )
    object_path = objects[0]
    spec_path = S2N / arch / "proofs" / f"{base}.ml"
    if not spec_path.is_file():
        raise SystemExit(f"proof path not found for {task}: {spec_path}")
    return arch, object_path, spec_path


def build_targets() -> dict:
    classification_raw = CLASSIFICATION.read_bytes()
    classification = json.loads(classification_raw.decode("utf-8"))
    reserve_raw = RESERVE.read_bytes()
    reserve = json.loads(reserve_raw.decode("utf-8"))
    active = set(reserve["tasks"])

    in_scope = sorted(
        row["task"] for row in classification["rows"] if row.get("in_scope") is True
    )
    selected = in_scope[:MAX_TARGETS]
    for task in selected:
        if task not in active:
            raise SystemExit(f"selected task not in active reserve: {task}")

    rows_by_task = {row["task"]: row for row in classification["rows"]}
    targets = []
    for task in selected:
        row = rows_by_task[task]
        arch, object_path, spec_path = derive_paths(task)
        targets.append(
            {
                "task": task,
                "arch": arch,
                "op": row["op"],
                "family": row["family"],
                "query_shape_class": row["query_shape_class"],
                "object": object_path.resolve().relative_to(ROOT.resolve()).as_posix(),
                "object_sha256": sha256_file(object_path),
                "spec": spec_path.resolve().relative_to(ROOT.resolve()).as_posix(),
                "spec_sha256": sha256_file(spec_path),
                "excluded_reason": None,
            }
        )
    targets.sort(key=lambda item: item["task"])
    return {
        "schema": "tekmerion.xcii679.reserve2-targets/v1",
        "generated_by": "research/sealed/reserve2/select_reserve2.py",
        "population": "reserve2",
        "classification_path": "research/experiments/xcii678/reserve-classification.json",
        "classification_sha256": hashlib.sha256(classification_raw).hexdigest(),
        "reserve_path": "research/axis-a/sealed-reserve.json",
        "reserve_file_sha256": hashlib.sha256(reserve_raw).hexdigest(),
        "reserve_task_list_sha256": reserve["sha256"],
        "reserve_size": reserve["size"],
        "selection_rule": {
            "rule": SELECTION_RULE,
            "max_targets": MAX_TARGETS,
            "ordering": "selected ids sorted by task id",
            "written_before_any_engine_run": True,
            "selector": "research/sealed/reserve2/select_reserve2.py",
        },
        "in_scope_ids_sorted": in_scope,
        "selected_task_ids": selected,
        "targets": targets,
        "spec_hashing_note": (
            "spec_sha256 is computed by hash-only streaming of the upstream .ml path "
            "for manifest identity; proof content is never opened for text, parsed, or copied."
        ),
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write-targets", action="store_true")
    parser.add_argument("--out", default=str(TARGETS))
    args = parser.parse_args(argv)
    document = build_targets()
    text = json.dumps(document, indent=2, sort_keys=True) + "\n"
    if args.write_targets:
        destination = Path(args.out)
        destination.write_text(text, encoding="utf-8")
        print(f"wrote {destination.resolve().relative_to(ROOT.resolve()).as_posix()}")
    print("selected_task_ids " + ",".join(document["selected_task_ids"]))
    print("targets_count " + str(len(document["targets"])))
    print("targets_sha256 " + hashlib.sha256(text.encode("utf-8")).hexdigest())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
