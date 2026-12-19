#!/usr/bin/env python3
"""T11.110.1 (XCII.684): future reserve selector gated by kernel witnesses.

GUARD: future reserve selection must go through ``tools/reserve_scope.py``.
This selector never classifies a shape as in scope on its own and never
selects or spends a reserve id whose typed query shape lacks a valid
kernel-checked witness in ``research/axis-a/reserve-shape-witnesses.json``.
Historical reserve1/reserve2 selectors are intentionally not modified.

Selection rule:
    Take sorted active reserve ids whose typed query shape has a valid
    kernel-checked witness (exposed target or private/dev-corpus routine of
    the same typed query shape), up to 4 targets; if none, do not spend.

Usage:
    python3 research/sealed/reserve3/select_reserve3.py
    python3 research/sealed/reserve3/select_reserve3.py --write-targets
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

SCOPE_MODULE = TOOLS / "reserve_scope.py"
RESERVE = ROOT / "research/axis-a/sealed-reserve.json"
WITNESSES = ROOT / "research/axis-a/reserve-shape-witnesses.json"
CLASSIFY_SCRIPT = ROOT / "research/experiments/xcii678/classify_reserve.py"
OUT_DIR = Path(__file__).resolve().parent
TARGETS = OUT_DIR / "targets.json"
S2N = ROOT / ".bench/s2n-bignum"
MAX_TARGETS = 4

SELECTION_RULE = (
    "Take sorted active reserve ids whose typed query shape has a valid "
    "kernel-checked witness (exposed target or private/dev-corpus routine of "
    "the same typed query shape), up to 4 targets; if none, do not spend."
)
REQUIRED_SCOPE_FUNCTIONS = (
    "load_witnesses",
    "evaluate_class",
    "evaluate_candidate",
    "filter_in_scope",
    "select_reserve",
    "require_witnesses",
)


def require_scope_module() -> None:
    """Explicit guard: refuse to select unless the canonical scope module is used."""
    try:
        resolved = Path(reserve_scope.__file__).resolve()
    except (TypeError, AttributeError) as exc:
        raise SystemExit(f"reserve3 selector: scope module has no file: {exc}") from exc
    if resolved != SCOPE_MODULE.resolve():
        raise SystemExit(
            "reserve3 selector: tools/reserve_scope.py is not the loaded scope module "
            f"({resolved} != {SCOPE_MODULE.resolve()})"
        )
    missing = [name for name in REQUIRED_SCOPE_FUNCTIONS if not hasattr(reserve_scope, name)]
    if missing:
        raise SystemExit(
            "reserve3 selector: scope module lacks required function(s): "
            + ", ".join(missing)
        )


def load_classifier():
    spec = importlib.util.spec_from_file_location(
        "xcii678_classify_reserve_reserve3", CLASSIFY_SCRIPT
    )
    if spec is None or spec.loader is None:
        raise SystemExit(f"cannot load classifier: {CLASSIFY_SCRIPT}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def derive_paths(task: str, hash_spec: bool = False) -> tuple[str, Path, Path, str | None]:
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
    spec_sha = None
    if hash_spec:
        # Under the default proof-access lock this open fails closed unless the
        # caller runs this selector through tools/proof_access.py unlock-run
        # with a logged exposure record.
        spec_sha = sha256_file(spec_path)
    return arch, object_path, spec_path, spec_sha


def build_selection() -> dict:
    require_scope_module()
    reserve_raw = RESERVE.read_bytes()
    reserve = json.loads(reserve_raw.decode("utf-8"))
    witness_raw = WITNESSES.read_bytes()
    witness_doc = reserve_scope.load_witnesses(WITNESSES)

    classifier = load_classifier()
    with classifier.proof_open_guard_scope():
        classification = classifier.build_classification(
            reserve_path=RESERVE,
            reserve_record_path="research/axis-a/sealed-reserve.json",
        )
    rows_by_task = {row["task"]: row for row in classification["rows"]}
    active = set(reserve["tasks"])
    if set(rows_by_task) != active:
        raise SystemExit("classification rows do not match active reserve ids")

    in_scope_ids, evaluated = reserve_scope.filter_in_scope(
        classification["rows"], witness_doc, root=ROOT
    )
    selected = reserve_scope.select_reserve(
        classification["rows"], witness_doc, cap=MAX_TARGETS, root=ROOT
    )
    if selected:
        reserve_scope.require_witnesses(selected, rows_by_task, witness_doc, root=ROOT)
    for task in selected:
        if task not in active:
            raise SystemExit(f"selected task not in active reserve: {task}")
    for task in selected:
        evaluation = reserve_scope.evaluate_candidate(rows_by_task[task], witness_doc, root=ROOT)
        if evaluation.get("in_scope") is not True:
            raise SystemExit(
                f"refusing to select {task} without a valid kernel-checked witness: "
                f"{evaluation.get('reason')}"
            )

    return {
        "schema": "tekmerion.xcii684.reserve3-selection/v1",
        "generated_by": "research/sealed/reserve3/select_reserve3.py",
        "population": "reserve3",
        "scope_module": "tools/reserve_scope.py",
        "scope_module_sha256": hashlib.sha256(SCOPE_MODULE.read_bytes()).hexdigest(),
        "witness_path": "research/axis-a/reserve-shape-witnesses.json",
        "witness_sha256": hashlib.sha256(witness_raw).hexdigest(),
        "reserve_path": "research/axis-a/sealed-reserve.json",
        "reserve_file_sha256": hashlib.sha256(reserve_raw).hexdigest(),
        "reserve_task_list_sha256": reserve["sha256"],
        "reserve_size": reserve["size"],
        "selection_rule": {
            "rule": SELECTION_RULE,
            "max_targets": MAX_TARGETS,
            "ordering": "selected ids sorted by task id",
            "requires_kernel_checked_witness": True,
            "selector": "research/sealed/reserve3/select_reserve3.py",
        },
        "in_scope_ids_sorted": in_scope_ids,
        "selected_task_ids": selected,
        "spend_permitted": bool(selected),
        "spend_statement": (
            "no reserve spend is permitted until a frozen constructor has a "
            "kernel-checked witness for a remaining typed query shape; no spend is made"
            if not selected
            else f"{len(selected)} witness-backed reserve id(s) selected"
        ),
    }


def build_targets(selection: dict, hash_spec: bool = False) -> dict:
    if not selection["selected_task_ids"]:
        raise SystemExit(
            "reserve3 selector: refusing to build spend targets: "
            + selection["spend_statement"]
        )
    targets = []
    for task in selection["selected_task_ids"]:
        arch, object_path, spec_path, spec_sha = derive_paths(task, hash_spec=hash_spec)
        targets.append(
            {
                "task": task,
                "arch": arch,
                "object": object_path.resolve().relative_to(ROOT.resolve()).as_posix(),
                "object_sha256": sha256_file(object_path),
                "spec": spec_path.resolve().relative_to(ROOT.resolve()).as_posix(),
                "spec_sha256": spec_sha,
                "spec_hash_note": (
                    "spec_sha256 computed by hash-only streaming"
                    if spec_sha is not None
                    else "not hashed (proof access is locked; run under tools/proof_access.py unlock-run with a logged record if required)"
                ),
            }
        )
    document = dict(selection)
    document["targets"] = targets
    return document


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write-targets", action="store_true")
    parser.add_argument("--out", default=str(TARGETS))
    parser.add_argument("--hash-specs", action="store_true")
    args = parser.parse_args(argv)
    selection = build_selection()
    print("selected_task_ids " + ",".join(selection["selected_task_ids"]))
    print("in_scope_ids_sorted " + ",".join(selection["in_scope_ids_sorted"]))
    print("spend_permitted " + str(selection["spend_permitted"]).lower())
    print("spend_statement " + selection["spend_statement"])
    if args.write_targets:
        if not selection["selected_task_ids"]:
            print("refusing to write targets.json: no witness-backed reserve id")
            return 3
        document = build_targets(selection, hash_spec=args.hash_specs)
        text = json.dumps(document, indent=2, sort_keys=True) + "\n"
        destination = Path(args.out)
        destination.write_text(text, encoding="utf-8")
        print(f"wrote {destination.resolve().relative_to(ROOT.resolve()).as_posix()}")
        print("targets_sha256 " + hashlib.sha256(text.encode("utf-8")).hexdigest())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
