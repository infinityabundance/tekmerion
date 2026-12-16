#!/usr/bin/env python3
"""T11.110.1 (XCII.684): mechanical shape-tested reserve scope.

A reserve id is in scope only if the canonical witness document records at
least one **kernel-checked** success of the same typed query shape on an
exposed target or a private/dev-corpus routine.  A recognised shape without a
witness is not in scope.  An emitted answer, a residual, or a merely recognised
statement shape is not a witness.

The witness document is ``research/axis-a/reserve-shape-witnesses.json``.
Every witness is checked fail-closed:

* the cited receipt exists and matches its recorded sha256;
* the cited ``===VERDICT=== status=checked theorem=<theorem> ...`` line is
  present verbatim in that receipt;
* the verdict is exactly ``checked`` (emitted-only, residual, missing,
  refused, or not-run are rejected);
* the source class is one of ``exposed`` or ``private_dev_corpus``;
* the witness arch matches the candidate arch (when the witness names one).

This module is the single scope gate for future reserve selectors.  Historical
reserve1/reserve2 selectors are not modified; ``research/sealed/reserve3/
select_reserve3.py`` must go through this module and refuses to select or
spend any id without a valid witness.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
from pathlib import Path
from typing import Any, Iterable

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_WITNESSES = ROOT / "research/axis-a/reserve-shape-witnesses.json"

SCHEMA = "tekmerion.reserve-shape-witnesses/v1"
ALLOWED_SOURCE_CLASSES = frozenset({"exposed", "private_dev_corpus"})
REQUIRED_VERDICT = "checked"
REJECTED_VERDICTS = frozenset(
    {"emitted", "emitted-only", "residual", "missing", "not-run", "refused", "unknown"}
)
VERDICT_HEADER = "===VERDICT=== status=checked theorem="
REQUIRED_WITNESS_FIELDS = (
    "task",
    "theorem",
    "source_class",
    "arch",
    "verdict",
    "verdict_line",
    "verdict_receipt",
    "verdict_receipt_sha256",
)


class ScopeError(RuntimeError):
    """Raised when a scope rule is violated or a witness fails validation."""


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def load_witnesses(path: Path | str = DEFAULT_WITNESSES) -> dict:
    witness_path = Path(path)
    if not witness_path.is_file():
        raise ScopeError(f"witness document missing: {witness_path}")
    try:
        document = json.loads(witness_path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        raise ScopeError(f"witness document unreadable: {witness_path}: {exc}") from exc
    if document.get("schema") != SCHEMA:
        raise ScopeError(
            f"witness document schema mismatch: {document.get('schema')!r} != {SCHEMA!r}"
        )
    classes = document.get("classes")
    if not isinstance(classes, dict):
        raise ScopeError("witness document has no classes mapping")
    return document


def _resolve_receipt(receipt: str, root: Path) -> Path:
    path = Path(receipt)
    if path.is_absolute():
        resolved = path
    else:
        resolved = root / path
    return resolved


def validate_witness(witness: Any, root: Path | str = ROOT) -> tuple[bool, str]:
    """Validate one witness record fail-closed.  Returns (valid, reason)."""
    root_path = Path(root)
    if not isinstance(witness, dict):
        return False, "witness is not an object"
    missing = [field for field in REQUIRED_WITNESS_FIELDS if field not in witness]
    if missing:
        return False, f"witness missing required field(s): {', '.join(missing)}"

    source_class = witness.get("source_class")
    if source_class not in ALLOWED_SOURCE_CLASSES:
        return False, f"source_class not allowed: {source_class!r}"

    verdict = witness.get("verdict")
    if not isinstance(verdict, str) or verdict.strip().lower() != REQUIRED_VERDICT:
        return False, f"verdict is not kernel-checked: {verdict!r}"

    theorem = witness.get("theorem")
    if not isinstance(theorem, str) or not theorem.strip():
        return False, "witness theorem is empty"
    theorem = theorem.strip()

    verdict_line = witness.get("verdict_line")
    if not isinstance(verdict_line, str) or not verdict_line.strip():
        return False, "witness verdict_line is empty"
    line = verdict_line.strip()
    if not line.startswith(VERDICT_HEADER):
        lowered = line.lower()
        for bad in ("emitted", "residual", "missing", "not-run", "refused"):
            if bad in lowered and "status=checked" not in lowered:
                return False, f"verdict line is {bad}-only, not kernel-checked"
        return False, "verdict_line lacks ===VERDICT=== status=checked header"
    match = re.search(r"\btheorem=(\S+)", line)
    if not match or match.group(1) != theorem:
        return False, "verdict_line theorem does not match witness theorem"
    if "hyp=0" not in line:
        return False, "verdict_line lacks hyp=0"
    if "frees=0" not in line:
        return False, "verdict_line lacks frees=0"
    if "axiom_mask=" not in line:
        return False, "verdict_line lacks axiom_mask"
    if "object_sha256=" not in line:
        return False, "verdict_line lacks object_sha256"

    receipt = witness.get("verdict_receipt")
    if not isinstance(receipt, str) or not receipt.strip():
        return False, "verdict_receipt is empty"
    receipt_rel = receipt.strip()
    lowered_receipt = receipt_rel.replace("\\", "/")
    if "/proofs/" in lowered_receipt or lowered_receipt.endswith(".ml"):
        return False, "verdict_receipt points into a proof tree (refused)"
    receipt_path = _resolve_receipt(receipt_rel, root_path)
    if not receipt_path.is_file():
        return False, f"verdict_receipt does not exist: {receipt_rel}"
    try:
        actual_sha = sha256_file(receipt_path)
    except OSError as exc:
        return False, f"verdict_receipt unreadable: {receipt_rel}: {exc}"
    expected_sha = witness.get("verdict_receipt_sha256")
    if not isinstance(expected_sha, str) or expected_sha.strip() != actual_sha:
        return False, "verdict_receipt sha256 mismatch or missing"
    try:
        receipt_text = receipt_path.read_text(encoding="utf-8", errors="replace")
    except OSError as exc:
        return False, f"verdict_receipt could not be read: {receipt_rel}: {exc}"
    if line not in receipt_text:
        return False, "cited kernel verdict line not found verbatim in verdict_receipt"
    if f"theorem={theorem}" not in receipt_text:
        return False, "cited theorem target not found in verdict_receipt"
    if line not in receipt_text.splitlines():
        # Allow lines embedded with surrounding whitespace only if exact stripped
        # line match exists; fail closed otherwise.
        return False, "cited kernel verdict line is not a receipt line"

    admission_receipt = witness.get("admission_receipt")
    admission_sha = witness.get("admission_receipt_sha256")
    if admission_receipt is not None:
        if not isinstance(admission_receipt, str) or not admission_receipt.strip():
            return False, "admission_receipt is not a path"
        admission_path = _resolve_receipt(admission_receipt.strip(), root_path)
        if not admission_path.is_file():
            return False, f"admission_receipt does not exist: {admission_receipt}"
        if not isinstance(admission_sha, str) or sha256_file(admission_path) != admission_sha.strip():
            return False, "admission_receipt sha256 mismatch or missing"
    return True, "valid kernel-checked witness"


def evaluate_class(
    shape_class: str, document: dict, root: Path | str = ROOT
) -> dict:
    classes = document.get("classes", {})
    entry = classes.get(shape_class)
    if not isinstance(entry, dict):
        return {
            "shape_class": shape_class,
            "witness_present": False,
            "valid_witness_count": 0,
            "valid_witnesses": [],
            "invalid_witnesses": [],
            "arches": [],
            "reason": f"shape class absent from witness document: {shape_class}",
        }
    witnesses = entry.get("witnesses", [])
    if not isinstance(witnesses, list):
        return {
            "shape_class": shape_class,
            "witness_present": False,
            "valid_witness_count": 0,
            "valid_witnesses": [],
            "invalid_witnesses": [],
            "arches": [],
            "reason": "witnesses is not a list (fail closed)",
        }
    valid: list[dict] = []
    invalid: list[dict] = []
    for index, witness in enumerate(witnesses):
        ok, reason = validate_witness(witness, root=root)
        if ok:
            valid.append(witness)
        else:
            invalid.append({"index": index, "reason": reason})
    arches = sorted({str(w.get("arch")) for w in valid if w.get("arch") not in (None, "", "any")})
    if valid:
        reason = f"{len(valid)} valid kernel-checked witness(es) for {shape_class}"
    elif witnesses:
        reason = "no valid kernel-checked witness: " + "; ".join(
            f"[{item['index']}] {item['reason']}" for item in invalid
        )
    else:
        reason = entry.get("reason", "no witness recorded for shape class")
    return {
        "shape_class": shape_class,
        "witness_present": bool(valid),
        "valid_witness_count": len(valid),
        "valid_witnesses": valid,
        "invalid_witnesses": invalid,
        "arches": arches,
        "reason": reason,
    }


def evaluate_candidate(
    row: dict, document: dict, root: Path | str = ROOT
) -> dict:
    shape_class = row.get("query_shape_class") or row.get("shape_class")
    if not isinstance(shape_class, str) or not shape_class:
        return {
            "task": row.get("task"),
            "shape_class": shape_class,
            "witness_present": False,
            "in_scope": False,
            "reason": "candidate has no query_shape_class (fail closed)",
        }
    class_info = evaluate_class(shape_class, document, root=root)
    arch = row.get("arch")
    witness_present = class_info["witness_present"]
    if not witness_present:
        return {
            "task": row.get("task"),
            "shape_class": shape_class,
            "witness_present": False,
            "in_scope": False,
            "reason": class_info["reason"],
        }
    if class_info["arches"] and arch not in class_info["arches"]:
        return {
            "task": row.get("task"),
            "shape_class": shape_class,
            "witness_present": True,
            "in_scope": False,
            "reason": (
                f"valid witnesses exist for arches {class_info['arches']}, "
                f"candidate arch is {arch!r}"
            ),
        }
    return {
        "task": row.get("task"),
        "shape_class": shape_class,
        "witness_present": True,
        "in_scope": True,
        "reason": f"in scope via {class_info['valid_witness_count']} kernel-checked witness(es)",
    }


def filter_in_scope(
    rows: Iterable[dict],
    document: dict | None = None,
    root: Path | str = ROOT,
) -> tuple[list[str], list[dict]]:
    """Return (sorted in-scope task ids, evaluated rows sorted by task)."""
    doc = document if document is not None else load_witnesses()
    evaluated = [evaluate_candidate(row, doc, root=root) for row in rows]
    evaluated.sort(key=lambda item: str(item.get("task")))
    in_scope = sorted(
        str(item["task"]) for item in evaluated if item.get("in_scope") is True
    )
    return in_scope, evaluated


def select_reserve(
    rows: Iterable[dict],
    document: dict | None = None,
    cap: int = 4,
    root: Path | str = ROOT,
) -> list[str]:
    """Deterministically take sorted in-scope ids up to cap.

    Only rows with a valid kernel-checked same-shape witness can be in scope;
    the function never returns an id without a witness.
    """
    if cap < 0:
        raise ScopeError("cap must be non-negative")
    doc = document if document is not None else load_witnesses()
    in_scope, evaluated = filter_in_scope(rows, doc, root=root)
    scope = {item["task"] for item in evaluated if item.get("in_scope") is True}
    selected = in_scope[:cap]
    for task in selected:
        if task not in scope:
            raise ScopeError(f"internal refusal: selected task lacks witness: {task}")
    return selected


def require_witnesses(
    task_ids: Iterable[str],
    rows_by_task: dict[str, dict],
    document: dict | None = None,
    root: Path | str = ROOT,
) -> None:
    """Refuse to select/spend any id that lacks a valid witness."""
    doc = document if document is not None else load_witnesses()
    for task in task_ids:
        row = rows_by_task.get(task)
        if row is None:
            raise ScopeError(f"refusing to select/spend {task}: no classification row")
        evaluation = evaluate_candidate(row, doc, root=root)
        if evaluation.get("in_scope") is not True:
            raise ScopeError(
                f"refusing to select/spend {task}: {evaluation.get('reason')}"
            )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--witnesses",
        default=str(DEFAULT_WITNESSES),
        help="witness document path",
    )
    parser.add_argument("--class", dest="shape_class", help="report one shape class")
    parser.add_argument(
        "--rows",
        help="optional JSON list of classification rows to evaluate",
    )
    args = parser.parse_args(argv)
    document = load_witnesses(Path(args.witnesses))
    if args.shape_class:
        info = evaluate_class(args.shape_class, document)
        print(json.dumps(info, indent=2, sort_keys=True))
        return 0 if info["witness_present"] else 1
    if args.rows:
        rows = json.loads(Path(args.rows).read_text(encoding="utf-8"))
        in_scope, evaluated = filter_in_scope(rows, document)
        print(
            json.dumps(
                {
                    "in_scope_ids_sorted": in_scope,
                    "counts": {
                        "total": len(evaluated),
                        "in_scope": len(in_scope),
                    },
                    "rows": evaluated,
                },
                indent=2,
                sort_keys=True,
            )
        )
        return 0
    summary = {
        name: {
            "witness_present": info["witness_present"],
            "valid_witness_count": info["valid_witness_count"],
            "arches": info["arches"],
            "reason": info["reason"],
        }
        for name in sorted(document.get("classes", {}))
        for info in [evaluate_class(name, document)]
    }
    print(json.dumps(summary, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
