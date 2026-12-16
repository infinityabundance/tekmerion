#!/usr/bin/env python3
"""T11.110.1 (XCII.684): re-run query-shape classification on the active reserve
and apply the mechanical kernel-witness scope rule.

Reads only:
  * research/axis-a/sealed-reserve.json (active reserve ids)
  * research/axis-a/coverage.csv (arch/op/family metadata)
  * .bench/problems.json (public query strings)
  * research/axis-a/reserve-shape-witnesses.json (canonical witness table)
  * the receipts cited by the witness table (checked fail-closed)

The XCII.678 classifier is imported and its proof-open audit guard is installed
before any classification work.  No human proof is opened or read.

Usage:
    python3 research/experiments/xcii684/recheck_reserve_scope.py --write
"""

from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
TOOLS = ROOT / "tools"
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

import reserve_scope  # noqa: E402

RESERVE = ROOT / "research/axis-a/sealed-reserve.json"
CLASSIFY_SCRIPT = ROOT / "research/experiments/xcii678/classify_reserve.py"
WITNESSES = ROOT / "research/axis-a/reserve-shape-witnesses.json"
OUT = Path(__file__).resolve().parent / "reserve-scope-recheck.json"
MAX_TARGETS = 4


def load_classifier():
    spec = importlib.util.spec_from_file_location(
        "xcii678_classify_reserve", CLASSIFY_SCRIPT
    )
    if spec is None or spec.loader is None:
        raise SystemExit(f"cannot load classifier: {CLASSIFY_SCRIPT}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def build_recheck() -> dict:
    reserve_raw = RESERVE.read_bytes()
    reserve = json.loads(reserve_raw.decode("utf-8"))
    witness_raw = WITNESSES.read_bytes()
    witness_doc = reserve_scope.load_witnesses(WITNESSES)

    classifier = load_classifier()
    classifier.install_proof_open_guard()
    classification = classifier.build_classification(
        reserve_path=RESERVE,
        reserve_record_path=reserve_path_label(),
    )

    rows_by_task = {row["task"]: row for row in classification["rows"]}
    in_scope_ids, evaluated = reserve_scope.filter_in_scope(
        classification["rows"], witness_doc, root=ROOT
    )
    selected_ids = reserve_scope.select_reserve(
        classification["rows"], witness_doc, cap=MAX_TARGETS, root=ROOT
    )
    if selected_ids:
        reserve_scope.require_witnesses(selected_ids, rows_by_task, witness_doc, root=ROOT)

    evaluated_by_task = {row["task"]: row for row in evaluated}
    rows: list[dict] = []
    counts_by_class: dict[str, int] = {}
    counts_by_witness: dict[str, int] = {"witness_present": 0, "witness_absent": 0}
    for task in sorted(reserve["tasks"]):
        row = rows_by_task[task]
        evaluation = evaluated_by_task[task]
        shape_class = row["query_shape_class"]
        witness_present = bool(evaluation["witness_present"])
        in_scope = bool(evaluation["in_scope"])
        counts_by_class[shape_class] = counts_by_class.get(shape_class, 0) + 1
        if witness_present:
            counts_by_witness["witness_present"] += 1
        else:
            counts_by_witness["witness_absent"] += 1
        rows.append(
            {
                "task": task,
                "arch": row["arch"],
                "op": row["op"],
                "family": row["family"],
                "shape_class": shape_class,
                "witness_present": witness_present,
                "in_scope": in_scope,
                "reason": evaluation["reason"],
            }
        )

    class_summary = {}
    for name in sorted({row["shape_class"] for row in rows}):
        info = reserve_scope.evaluate_class(name, witness_doc, root=ROOT)
        class_summary[name] = {
            "witness_present": info["witness_present"],
            "valid_witness_count": info["valid_witness_count"],
            "arches": info["arches"],
            "reason": info["reason"],
        }

    in_scope_actual = sorted(row["task"] for row in rows if row["in_scope"])
    spend_statement = (
        "no reserve spend is permitted until a frozen constructor has a "
        "kernel-checked witness for a remaining typed query shape; no spend is made"
        if not in_scope_actual
        else f"{len(in_scope_actual)} in-scope reserve id(s) may be selected by "
        "research/sealed/reserve3/select_reserve3.py up to cap 4"
    )

    return {
        "schema": "tekmerion.xcii684.reserve-scope-recheck/v1",
        "generated_for": "T11.110.1 (XCII.684) mechanical shape-tested reserve rule",
        "generated_by": "research/experiments/xcii684/recheck_reserve_scope.py",
        "method": (
            "Re-run the XCII.678 public-query-shape classifier on the current active "
            "reserve (research/axis-a/sealed-reserve.json) with the proof-open audit "
            "guard installed, then apply tools/reserve_scope.py against "
            "research/axis-a/reserve-shape-witnesses.json. A row is in scope only if "
            "its typed query shape has a valid kernel-checked witness in the canonical "
            "witness document; no human proof was opened or read."
        ),
        "rule": (
            "A reserve id is in scope only if the frozen constructor has a "
            "kernel-checked success on at least one exposed target or "
            "private/dev-corpus routine of the same typed query shape, verified "
            "fail-closed against the cited verdict receipt."
        ),
        "inputs": {
            "reserve": {
                "path": "research/axis-a/sealed-reserve.json",
                "file_sha256": hashlib.sha256(reserve_raw).hexdigest(),
                "size": reserve["size"],
                "task_list_sha256": reserve["sha256"],
            },
            "witnesses": {
                "path": "research/axis-a/reserve-shape-witnesses.json",
                "file_sha256": hashlib.sha256(witness_raw).hexdigest(),
                "schema": witness_doc.get("schema"),
            },
            "classifier": {
                "path": "research/experiments/xcii678/classify_reserve.py",
                "file_sha256": hashlib.sha256(CLASSIFY_SCRIPT.read_bytes()).hexdigest(),
            },
        },
        "scope_classes": class_summary,
        "counts": {
            "total": len(rows),
            "witness_present": counts_by_witness["witness_present"],
            "witness_absent": counts_by_witness["witness_absent"],
            "in_scope": len(in_scope_actual),
            "out_of_scope": len(rows) - len(in_scope_actual),
            "by_class": dict(sorted(counts_by_class.items())),
        },
        "in_scope_ids_sorted": in_scope_actual,
        "selected_ids": selected_ids,
        "spend_permitted": bool(in_scope_actual),
        "spend_statement": spend_statement,
        "rows": rows,
    }


def reserve_path_label() -> str:
    try:
        return RESERVE.resolve().relative_to(ROOT.resolve()).as_posix()
    except ValueError:
        return str(RESERVE)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true", help="write reserve-scope-recheck.json")
    parser.add_argument("--out", default=str(OUT))
    args = parser.parse_args(argv)
    document = build_recheck()
    text = json.dumps(document, indent=2, sort_keys=True) + "\n"
    if args.write:
        destination = Path(args.out)
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_text(text, encoding="utf-8")
        print(f"wrote {destination.resolve().relative_to(ROOT.resolve()).as_posix()}")
    print(
        "counts total={} witness_present={} witness_absent={} in_scope={} out_of_scope={}".format(
            document["counts"]["total"],
            document["counts"]["witness_present"],
            document["counts"]["witness_absent"],
            document["counts"]["in_scope"],
            document["counts"]["out_of_scope"],
        )
    )
    for name in sorted(document["counts"]["by_class"]):
        print(f"class {name} count={document['counts']['by_class'][name]}")
    print("in_scope_ids_sorted " + ",".join(document["in_scope_ids_sorted"]))
    print("selected_ids " + ",".join(document["selected_ids"]))
    print("spend_permitted " + str(document["spend_permitted"]).lower())
    print("spend_statement " + document["spend_statement"])
    print("recheck_sha256 " + hashlib.sha256(text.encode("utf-8")).hexdigest())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
