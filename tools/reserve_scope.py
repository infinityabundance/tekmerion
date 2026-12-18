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
WITNESS_METADATA_SCHEMA_V4 = "tekmerion.reserve-witness-metadata/v4"
WITNESS_RULE_VERSION_V4 = "v4"
TARGET_CONTRACTS_SCHEMA_V4 = "tekmerion.reserve-target-contracts/v4"
PUBLIC_MODULUS_SCHEMA = "tekmerion.public-modulus-definitions/v1"
DEFAULT_TARGET_CONTRACTS_V4 = ROOT / "research/axis-a/reserve-target-contracts-v4.json"
PUBLIC_MODULUS_REL = "research/axis-a/public-modulus-definitions.json"
V4_RESIDUE_CLASSES = frozenset(
    {"single_small_limb", "multi_limb", "power_of_two_shift"}
)
V4_SUPPORTED_CLASSES = frozenset(
    {
        "forward_montgomery_conversion",
        "constant_multiply_mod",
        "fixed_width_x86_demont_inverse_mod",
    }
)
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


# ---------------------------------------------------------------------------
# v4 witness rule: public-query preconditions and modulus class
# ---------------------------------------------------------------------------


def load_public_modulus_definitions(
    root: Path | str = ROOT, path: Path | str | None = None
) -> dict[str, int]:
    """Load committed public modulus definitions (symbol -> integer modulus)."""
    root_path = Path(root)
    modulus_path = Path(path) if path is not None else root_path / PUBLIC_MODULUS_REL
    if not modulus_path.is_file():
        raise ScopeError(f"public modulus definitions missing: {modulus_path}")
    try:
        document = json.loads(modulus_path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        raise ScopeError(
            f"public modulus definitions unreadable: {modulus_path}: {exc}"
        ) from exc
    if document.get("schema") != PUBLIC_MODULUS_SCHEMA:
        raise ScopeError(
            "public modulus definitions schema mismatch: "
            f"{document.get('schema')!r} != {PUBLIC_MODULUS_SCHEMA!r}"
        )
    moduli = document.get("moduli")
    if not isinstance(moduli, dict) or not moduli:
        raise ScopeError("public modulus definitions has no moduli mapping")
    result: dict[str, int] = {}
    for symbol, entry in moduli.items():
        if not isinstance(symbol, str) or not symbol:
            raise ScopeError("public modulus symbol is empty")
        if not isinstance(entry, dict):
            raise ScopeError(f"public modulus entry is not an object: {symbol}")
        decimal = entry.get("decimal")
        if not isinstance(decimal, str) or not decimal.isdigit():
            raise ScopeError(f"public modulus decimal is invalid: {symbol}")
        value = int(decimal, 10)
        if value <= 1 or value % 2 == 0:
            raise ScopeError(f"public modulus is not an odd integer > 1: {symbol}")
        result[symbol] = value
    return result


def _classify_residue(residue: int) -> str:
    if residue <= 0:
        raise ScopeError("residue must be positive")
    if residue == 1:
        return "single_small_limb"
    if residue & (residue - 1) == 0:
        return "power_of_two_shift"
    if residue.bit_length() <= 64:
        return "single_small_limb"
    return "multi_limb"


def derive_target_contract_from_query(
    query_shape_class: str,
    query: str,
    modulus_definitions: dict[str, int] | None = None,
    modulus_override: dict[str, int] | None = None,
) -> dict:
    """Derive the v4 contract from a public query string only (fail closed)."""
    if not isinstance(query, str) or not query.strip():
        raise ScopeError("v4 derivation: query is empty")
    if query_shape_class not in V4_SUPPORTED_CLASSES:
        raise ScopeError(
            f"v4 derivation: unsupported query_shape_class {query_shape_class!r}"
        )
    limbs_match = re.search(r"bignum_from_memory\s*\(\s*z\s*,\s*(\d+)\s*\)", query)
    if not limbs_match:
        raise ScopeError("v4 derivation: cannot find result limb count in query")
    limb_count = int(limbs_match.group(1))
    if limb_count <= 0:
        raise ScopeError("v4 derivation: result limb count is not positive")

    guard_match = re.search(
        r"\(\s*([A-Za-z_]\w*)\s*<\s*([^)]+?)\s*==>", query, re.S
    )
    guard_expression = None
    guard_bound_bits = None
    guard_shape = "unguarded"
    if guard_match:
        guard_expression = " ".join(guard_match.group(2).split())

    if query_shape_class == "forward_montgomery_conversion":
        shape_match = re.search(
            r"\(\s*2\s+EXP\s+(\d+)\s*\*\s*[A-Za-z_]\w*\s*\)\s*MOD\s+(p_\w+)",
            query,
        )
        if not shape_match:
            raise ScopeError("v4 derivation: forward-Montgomery conclusion not recognised")
        exponent = int(shape_match.group(1))
        modulus_symbol = shape_match.group(2)
        if exponent != 64 * limb_count:
            raise ScopeError(
                "v4 derivation: forward exponent does not equal 64 * result limbs"
            )
    elif query_shape_class == "constant_multiply_mod":
        shape_match = re.search(
            r"\(\s*val\s+[A-Za-z_]\w*\s*\*\s*[A-Za-z_]\w*\s*\)\s*MOD\s+(p_\w+)",
            query,
        )
        if not shape_match:
            raise ScopeError("v4 derivation: constant-multiply conclusion not recognised")
        exponent = 64 * limb_count
        modulus_symbol = shape_match.group(1)
    else:
        shape_match = re.search(
            r"inverse_mod\s+(p_\w+)\s*\(\s*2\s+EXP\s+(\d+)\s*\)\s*\*\s*[A-Za-z_]\w*\s*\)\s*MOD\s+(p_\w+)",
            query,
        )
        if not shape_match:
            raise ScopeError("v4 derivation: de-Montgomery conclusion not recognised")
        if shape_match.group(1) != shape_match.group(3):
            raise ScopeError("v4 derivation: de-Montgomery moduli disagree")
        modulus_symbol = shape_match.group(1)
        exponent = int(shape_match.group(2))
        if exponent != 64 * limb_count:
            raise ScopeError(
                "v4 derivation: de-Montgomery exponent does not equal 64 * result limbs"
            )

    if guard_expression is not None:
        if guard_expression == modulus_symbol:
            guard_shape = "a_lt_p"
        else:
            power_match = re.fullmatch(r"2\s+EXP\s+(\d+)", guard_expression)
            if power_match:
                guard_shape = "a_lt_2exp_k"
                guard_bound_bits = int(power_match.group(1))
            else:
                guard_shape = "other_a_lt"

    definitions = {}
    if modulus_definitions is not None:
        definitions.update(modulus_definitions)
    if modulus_override is not None:
        definitions.update(modulus_override)
    if modulus_symbol not in definitions:
        raise ScopeError(
            f"v4 derivation: no public modulus definition for {modulus_symbol!r}"
        )
    modulus = int(definitions[modulus_symbol])
    if modulus <= 1 or modulus % 2 == 0:
        raise ScopeError("v4 derivation: modulus is not an odd integer > 1")
    residue = pow(2, exponent, modulus)
    residue_class = _classify_residue(residue)
    word_boundary_mersenne = modulus == (1 << (64 * limb_count)) - 1

    if query_shape_class == "constant_multiply_mod":
        if guard_shape == "a_lt_p":
            reduction_requirement = "full_modular_reduction"
        elif guard_shape == "a_lt_2exp_k" and guard_bound_bits is not None:
            max_product = ((1 << 64) - 1) * ((1 << guard_bound_bits) - 1)
            reduction_requirement = (
                "product_below_modulus"
                if max_product < modulus
                else "full_modular_reduction"
            )
        else:
            reduction_requirement = "full_modular_reduction"
    elif query_shape_class == "forward_montgomery_conversion":
        reduction_requirement = "forward_multiply_mod_reduction"
    else:
        reduction_requirement = "montgomery_reduction"

    return {
        "operation_class": query_shape_class,
        "preconditions": {
            "limb_count": limb_count,
            "guard_shape": guard_shape,
            "guard_bound_bits": guard_bound_bits,
            "guard_expression": guard_expression,
            "reduction_requirement": reduction_requirement,
        },
        "modulus_class": {
            "modulus_symbol": modulus_symbol,
            "modulus_bits": modulus.bit_length(),
            "residue_2exp_exp_mod_p": str(residue),
            "residue_bit_length": residue.bit_length(),
            "residue_class": residue_class,
            "word_boundary_mersenne": word_boundary_mersenne,
        },
    }


def build_v4_witness_metadata(
    query_shape_class: str,
    query: str,
    modulus_definitions: dict[str, int] | None = None,
    modulus_override: dict[str, int] | None = None,
    source: dict | None = None,
) -> dict:
    contract = derive_target_contract_from_query(
        query_shape_class,
        query,
        modulus_definitions=modulus_definitions,
        modulus_override=modulus_override,
    )
    return {
        "schema": WITNESS_METADATA_SCHEMA_V4,
        "rule_version": WITNESS_RULE_VERSION_V4,
        "operation_class": contract["operation_class"],
        "preconditions": contract["preconditions"],
        "modulus_class": contract["modulus_class"],
        "source": source or {},
    }


def load_target_contracts_v4(
    path: Path | str | None = None, root: Path | str = ROOT
) -> dict:
    root_path = Path(root)
    contracts_path = (
        Path(path) if path is not None else root_path / DEFAULT_TARGET_CONTRACTS_V4
    )
    if not contracts_path.is_file():
        raise ScopeError(f"v4 target contracts missing: {contracts_path}")
    try:
        document = json.loads(contracts_path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        raise ScopeError(
            f"v4 target contracts unreadable: {contracts_path}: {exc}"
        ) from exc
    if document.get("schema") != TARGET_CONTRACTS_SCHEMA_V4:
        raise ScopeError(
            "v4 target contracts schema mismatch: "
            f"{document.get('schema')!r} != {TARGET_CONTRACTS_SCHEMA_V4!r}"
        )
    if document.get("rule_version") != WITNESS_RULE_VERSION_V4:
        raise ScopeError(
            "v4 target contracts rule_version mismatch: "
            f"{document.get('rule_version')!r} != {WITNESS_RULE_VERSION_V4!r}"
        )
    rows = document.get("rows")
    if not isinstance(rows, list) or not rows:
        raise ScopeError("v4 target contracts has no rows list")
    seen: set[str] = set()
    for row in rows:
        if not isinstance(row, dict):
            raise ScopeError("v4 target contract row is not an object")
        task = row.get("task")
        if not isinstance(task, str) or not task:
            raise ScopeError("v4 target contract row lacks task")
        if task in seen:
            raise ScopeError(f"duplicate v4 target contract task: {task}")
        seen.add(task)
        if not isinstance(row.get("v4_supported"), bool):
            raise ScopeError(f"v4 target contract lacks v4_supported bool: {task}")
        if row["v4_supported"]:
            if row.get("operation_class") not in V4_SUPPORTED_CLASSES:
                raise ScopeError(f"v4 target contract operation_class invalid: {task}")
            pre = row.get("preconditions")
            mod = row.get("modulus_class")
            if not isinstance(pre, dict) or not isinstance(mod, dict):
                raise ScopeError(f"v4 target contract lacks preconditions/modulus_class: {task}")
            for field in (
                "limb_count",
                "guard_shape",
                "guard_bound_bits",
                "reduction_requirement",
            ):
                if field not in pre:
                    raise ScopeError(
                        f"v4 target contract preconditions missing {field}: {task}"
                    )
            if mod.get("residue_class") not in V4_RESIDUE_CLASSES:
                raise ScopeError(f"v4 target contract residue_class invalid: {task}")
            if not isinstance(mod.get("word_boundary_mersenne"), bool):
                raise ScopeError(
                    f"v4 target contract lacks word_boundary_mersenne: {task}"
                )
    return document


def validate_witness_metadata_v4(
    witness: Any, target_contract: dict
) -> tuple[bool, str]:
    if not isinstance(witness, dict):
        return False, "witness is not an object"
    if not isinstance(target_contract, dict) or target_contract.get("v4_supported") is not True:
        return False, "v4 target contract is missing or not v4-supported (fail closed)"
    metadata = witness.get("v4_metadata")
    if not isinstance(metadata, dict):
        return False, "v4 metadata missing: witness lacks v4_metadata"
    if metadata.get("schema") != WITNESS_METADATA_SCHEMA_V4:
        return (
            False,
            "v4 metadata schema mismatch: "
            f"{metadata.get('schema')!r} != {WITNESS_METADATA_SCHEMA_V4!r}",
        )
    if metadata.get("rule_version") != WITNESS_RULE_VERSION_V4:
        return (
            False,
            "v4 metadata rule_version mismatch: "
            f"{metadata.get('rule_version')!r} != {WITNESS_RULE_VERSION_V4!r}",
        )
    if metadata.get("operation_class") != target_contract.get("operation_class"):
        return (
            False,
            "v4 metadata operation_class mismatch: "
            f"target={target_contract.get('operation_class')!r} "
            f"witness={metadata.get('operation_class')!r}",
        )
    meta_pre = metadata.get("preconditions")
    target_pre = target_contract.get("preconditions")
    if not isinstance(meta_pre, dict):
        return False, "v4 metadata preconditions missing or not an object"
    mismatches: list[str] = []
    for field in (
        "limb_count",
        "guard_shape",
        "guard_bound_bits",
        "reduction_requirement",
    ):
        if field not in meta_pre:
            return False, f"v4 metadata preconditions missing field: {field}"
        if meta_pre.get(field) != target_pre.get(field):
            mismatches.append(
                f"preconditions.{field} target={target_pre.get(field)!r} "
                f"witness={meta_pre.get(field)!r}"
            )
    meta_mod = metadata.get("modulus_class")
    target_mod = target_contract.get("modulus_class")
    if not isinstance(meta_mod, dict):
        return False, "v4 metadata modulus_class missing or not an object"
    if meta_mod.get("residue_class") not in V4_RESIDUE_CLASSES:
        return (
            False,
            "v4 metadata modulus_class.residue_class invalid: "
            f"{meta_mod.get('residue_class')!r}",
        )
    for field in ("residue_class", "word_boundary_mersenne"):
        if field not in meta_mod:
            return False, f"v4 metadata modulus_class missing field: {field}"
        if meta_mod.get(field) != target_mod.get(field):
            mismatches.append(
                f"modulus_class.{field} target={target_mod.get(field)!r} "
                f"witness={meta_mod.get(field)!r}"
            )
    if mismatches:
        return False, "v4 witness/target contract mismatch: " + "; ".join(mismatches)
    return (
        True,
        "valid v4 kernel-checked witness matching preconditions and modulus class",
    )


def validate_witness_v4(
    witness: Any, target_contract: dict, root: Path | str = ROOT
) -> tuple[bool, str]:
    """Validate base witness plus required v4 precondition/modulus metadata."""
    ok, reason = validate_witness(witness, root=root)
    if not ok:
        return False, reason
    return validate_witness_metadata_v4(witness, target_contract)


def _witness_arch_matches(witness: dict, arch: str) -> bool:
    warch = witness.get("arch")
    return warch in (None, "", "any") or warch == arch


def evaluate_candidate_v4(
    row: dict,
    document: dict,
    contracts_document: dict,
    root: Path | str = ROOT,
) -> dict:
    """Evaluate one target under the v4 rule against its public contract."""
    task = row.get("task")
    shape_class = row.get("query_shape_class") or row.get("shape_class")
    contract_rows = {
        item.get("task"): item
        for item in contracts_document.get("rows", [])
        if isinstance(item, dict)
    }
    contract = contract_rows.get(task)
    base = {
        "task": task,
        "shape_class": shape_class,
        "witness_present": False,
        "in_scope": False,
        "valid_witness_count": 0,
        "valid_witnesses": [],
        "invalid_witnesses": [],
    }
    if contract is None:
        base["reason"] = f"no v4 target contract for task: {task!r} (fail closed)"
        return base
    if contract.get("v4_supported") is not True:
        base["reason"] = (
            "v4 target contract unsupported: "
            f"{contract.get('derivation_reason', 'no v4 rule for this shape class')}"
        )
        return base
    if shape_class != contract.get("query_shape_class"):
        base["reason"] = (
            "v4 target contract shape mismatch: "
            f"row={shape_class!r} contract={contract.get('query_shape_class')!r}"
        )
        return base
    arch = row.get("arch")
    if arch != contract.get("arch"):
        base["reason"] = (
            f"v4 target contract arch mismatch: row={arch!r} contract={contract.get('arch')!r}"
        )
        return base
    classes = document.get("classes", {})
    entry = classes.get(shape_class)
    if not isinstance(entry, dict):
        base["reason"] = f"shape class absent from witness document: {shape_class}"
        return base
    witnesses = entry.get("witnesses", [])
    if not isinstance(witnesses, list):
        base["reason"] = "witnesses is not a list (fail closed)"
        return base
    if not witnesses:
        base["reason"] = entry.get("reason", "no witness recorded for shape class")
        return base
    valid: list[dict] = []
    invalid: list[dict] = []
    for index, witness in enumerate(witnesses):
        ok, reason = validate_witness_v4(witness, contract, root=root)
        if ok and not isinstance(arch, str):
            ok, reason = False, "candidate arch missing (fail closed)"
        if ok and not _witness_arch_matches(witness, arch):
            ok = False
            reason = (
                f"witness arch mismatch: witness={witness.get('arch')!r} target={arch!r}"
            )
        if ok:
            valid.append(witness)
        else:
            invalid.append(
                {
                    "index": index,
                    "task": witness.get("task") if isinstance(witness, dict) else None,
                    "reason": reason,
                }
            )
    base["valid_witnesses"] = valid
    base["invalid_witnesses"] = invalid
    base["valid_witness_count"] = len(valid)
    base["witness_present"] = bool(valid)
    base["in_scope"] = bool(valid)
    if valid:
        base["reason"] = (
            f"{len(valid)} valid v4 kernel-checked witness(es) matching public-query "
            f"preconditions and modulus class for {shape_class}"
        )
    else:
        base["reason"] = "no valid v4 witness: " + "; ".join(
            f"[{item['index']}] {item['reason']}" for item in invalid
        )
    return base


def filter_in_scope_v4(
    rows: Iterable[dict],
    document: dict | None = None,
    contracts_document: dict | None = None,
    root: Path | str = ROOT,
) -> tuple[list[str], list[dict]]:
    doc = document if document is not None else load_witnesses()
    contracts = (
        contracts_document
        if contracts_document is not None
        else load_target_contracts_v4(root=root)
    )
    evaluated = [
        evaluate_candidate_v4(row, doc, contracts, root=root) for row in rows
    ]
    evaluated.sort(key=lambda item: str(item.get("task")))
    in_scope = sorted(
        str(item["task"]) for item in evaluated if item.get("in_scope") is True
    )
    return in_scope, evaluated


def evaluate_class_v4(
    shape_class: str,
    document: dict,
    contracts_document: dict,
    root: Path | str = ROOT,
) -> dict:
    targets = []
    for contract in contracts_document.get("rows", []):
        if contract.get("query_shape_class") != shape_class:
            continue
        row = {
            "task": contract.get("task"),
            "arch": contract.get("arch"),
            "query_shape_class": shape_class,
        }
        targets.append(evaluate_candidate_v4(row, document, contracts_document, root=root))
    targets.sort(key=lambda item: str(item.get("task")))
    valid_count = sum(1 for item in targets if item.get("in_scope") is True)
    return {
        "schema_version": WITNESS_RULE_VERSION_V4,
        "shape_class": shape_class,
        "targets": targets,
        "eligible_targets": sorted(
            str(item["task"]) for item in targets if item.get("in_scope") is True
        ),
        "eligible_target_count": valid_count,
        "witness_present": valid_count > 0,
        "reason": (
            f"{valid_count} of {len(targets)} target(s) have a v4-matching witness"
            if targets
            else f"no v4 target contracts for shape class: {shape_class}"
        ),
    }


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
    parser.add_argument(
        "--schema-version",
        dest="schema_version",
        choices=["v1", "v4"],
        default="v1",
        help="witness rule version (default v1; v4 requires target contracts)",
    )
    parser.add_argument(
        "--contracts",
        default=None,
        help=f"v4 target contracts path (default {DEFAULT_TARGET_CONTRACTS_V4})",
    )
    args = parser.parse_args(argv)
    document = load_witnesses(Path(args.witnesses))
    if args.schema_version == "v4":
        contracts = load_target_contracts_v4(args.contracts)
        if args.shape_class:
            info = evaluate_class_v4(args.shape_class, document, contracts)
            print(json.dumps(info, indent=2, sort_keys=True))
            return 0 if info["witness_present"] else 1
        if args.rows:
            rows = json.loads(Path(args.rows).read_text(encoding="utf-8"))
            in_scope, evaluated = filter_in_scope_v4(rows, document, contracts)
            print(
                json.dumps(
                    {
                        "schema_version": "v4",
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
        evaluated = []
        for contract in contracts.get("rows", []):
            row = {
                "task": contract.get("task"),
                "arch": contract.get("arch"),
                "query_shape_class": contract.get("query_shape_class"),
            }
            evaluated.append(evaluate_candidate_v4(row, document, contracts))
        evaluated.sort(key=lambda item: str(item.get("task")))
        summary = {
            "schema_version": "v4",
            "eligible_ids_sorted": sorted(
                str(item["task"]) for item in evaluated if item.get("in_scope") is True
            ),
            "counts": {
                "total": len(evaluated),
                "eligible": sum(
                    1 for item in evaluated if item.get("in_scope") is True
                ),
            },
            "rows": evaluated,
        }
        print(json.dumps(summary, indent=2, sort_keys=True))
        return 0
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
