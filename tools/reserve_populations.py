#!/usr/bin/env python3
"""T11.112.3 (XCII.705): two complementary protected evaluation populations.

This module preregisters a deterministic partition of the remaining protected
reserve ids into two disjoint, exhaustive evaluation populations without
spending any reserve id:

* Population A -- supported-shape reliability / implementation generalisation.
  An id is assigned to A at registration iff its typed query shape has a valid
  kernel-checked witness (exposed target or ``private_dev_corpus`` routine of
  the exact same shape and arch) in the canonical witness table, evaluated by
  ``tools/reserve_scope.py``.  Selection takes every currently eligible A id,
  sorted by task id, up to the preregistered batch cap (4); if none qualify,
  nothing is selected and nothing is spent.

* Population B -- previously unsupported-shape mathematical discovery /
  algorithmic generalisation.  An id is assigned to B at registration iff its
  typed query shape has no such witness.  A B id cannot be spent under the
  current frozen constructors.  It becomes eligible only after a constructor
  demonstrates a kernel-checked witness on a same-shaped *non-benchmark*
  private/development instance (never the reserve target itself, never a
  benchmark classification task, never a human-proof consultation) **and** a
  separate Population B protocol is preregistered and anchored.

Assignments are frozen in the registry once written.  Capability fields
(``shape_supported_now``, ``private_dev_witness_ready``, ``eligibility``) are
recomputed from the current witness table, so the deterministic classifier can
reclassify capability as capabilities grow without silently migrating an id's
assigned population.  Migration requires a new versioned preregistration.

Reads only the committed reserve, spent record, public-statement
classification, canonical witness table, and the receipts cited by valid
witnesses.  No human proof file, proof tree, network, or kernel is accessed.
No reserve spend, targets file or spent record is mutated.

Usage:
    python3 tools/reserve_populations.py --write
    python3 tools/reserve_populations.py --check
    python3 tools/reserve_populations.py --select A [--cap 4]
    python3 tools/reserve_populations.py --select B --b-protocol PATH
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parent.parent
TOOLS = Path(__file__).resolve().parent
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

import reserve_scope  # noqa: E402

SCHEMA = "tekmerion.reserve-populations/v1"
SCHEMA_V2 = "tekmerion.reserve-populations/v2"
SCHEMA_V3 = "tekmerion.reserve-populations/v3"
SCHEMA_V4 = "tekmerion.reserve-populations/v4"
B_PROTOCOL_SCHEMA = "tekmerion.reserve-population-b-protocol/v1"
PROTECTED_RESERVE_SIZE = 33
MAX_TARGETS = 4
ASSIGNED_A = "A"
ASSIGNED_B = "B"
SHA256_RE = re.compile(r"^[0-9a-f]{64}$")

RESERVE_REL = "research/axis-a/sealed-reserve.json"
WITNESSES_REL = "research/axis-a/reserve-shape-witnesses.json"
CLASSIFICATION_REL = "research/experiments/xcii678/reserve-classification.json"
SPENT_REL = "research/axis-a/sealed-reserve-spent.json"
DEFAULT_REGISTRY_REL = "research/sealed/reserve-populations.json"
DEFAULT_REGISTRY_V2_REL = "research/sealed/reserve-populations-v2.json"
DEFAULT_REGISTRY_V3_REL = "research/sealed/reserve-populations-v3.json"
DEFAULT_REGISTRY_V4_REL = "research/sealed/reserve-populations-v4.json"
TARGET_CONTRACTS_V4_REL = "research/axis-a/reserve-target-contracts-v4.json"
DEFAULT_V4_REPORT_REL = "research/sealed/reserve-populations-v4-eligibility.json"

SELECTION_RULE_A = (
    "Among ids assigned Population A whose typed query shape has a valid "
    "kernel-checked same-shape witness (exposed target or private/dev-corpus "
    "routine of the exact same typed query shape and arch, validated by "
    "tools/reserve_scope.py), take all sorted lexicographically by task id up "
    "to max_targets (4); if none qualify, select nothing and spend nothing."
)
SELECTION_RULE_B = (
    "Population B ids are held and cannot be spent under the current frozen "
    "constructors. After a constructor demonstrates a kernel-checked witness "
    "on a same-shaped non-benchmark private/development instance (never the "
    "reserve target itself and never from human-proof consultation) AND a "
    "separate Population B protocol is preregistered and anchored, take all "
    "eligible sorted ids up to max_targets (4) under that separate protocol; "
    "otherwise refuse and spend nothing."
)

ASSIGNMENT_RULE = (
    "At v1 registration an id is assigned Population A iff the canonical "
    "witness table contains a valid kernel-checked same-shape witness for its "
    "typed query shape and arch (tools/reserve_scope.evaluate_candidate "
    "in_scope=true); otherwise it is assigned Population B. Assignments are "
    "frozen in this registry and never silently migrate when capability grows."
)


ASSIGNMENT_RULE_V2 = (
    "At v2 preregistration an id is assigned Population A iff the canonical "
    "witness table contains a valid kernel-checked same-shape witness for its "
    "typed query shape and arch (tools/reserve_scope.evaluate_candidate "
    "in_scope=true); otherwise it is assigned Population B. Assignments are "
    "frozen in this v2 registry; v1 remains byte-identical and is not edited. "
    "A v2 B id is never silently migrated later; any reassignment requires "
    "another versioned preregistration."
)

MIGRATION_POLICY_V2 = (
    "v1 assignments are frozen and are not edited. v2 is a new deterministic "
    "preregistration whose own assigned_population snapshot is frozen once "
    "written: capability reclassification may update shape_supported_now and "
    "eligibility only. A v2 Population B id that later gains a witness is NOT "
    "migrated to A; it stays B and requires the separate preregistered B "
    "protocol. Any reassignment or partition change requires a new versioned "
    "preregistration committed and anchored before any run, never a silent edit."
)

ASSIGNMENT_RULE_V3 = (
    "At v3 preregistration an id is assigned Population A iff the canonical "
    "witness table contains a valid kernel-checked same-shape witness for its "
    "typed query shape and arch (tools/reserve_scope.evaluate_candidate "
    "in_scope=true); otherwise it is assigned Population B. Assignments are "
    "frozen in this v3 registry; v1 and v2 remain byte-identical and are not "
    "edited. A v3 B id is never silently migrated later; any reassignment "
    "requires another versioned preregistration."
)

MIGRATION_POLICY_V3 = (
    "v1 and v2 assignments are frozen and are not edited. v3 is a new "
    "deterministic preregistration whose own assigned_population snapshot is "
    "frozen once written: capability reclassification may update "
    "shape_supported_now and eligibility only. A v3 Population B id that later "
    "gains a witness is NOT migrated to A; it stays B and requires the separate "
    "preregistered B protocol. Any reassignment or partition change requires a "
    "new versioned preregistration committed and anchored before any run, never "
    "a silent edit."
)

ASSIGNMENT_RULE_V4 = (
    "At v4 preregistration an id is assigned Population A iff the canonical "
    "witness table contains a valid kernel-checked witness matching its "
    "public-query v4 target contract: precondition guard shape, limb count, "
    "reduction requirement and modulus class (residue class of 2^(64n) MOD p "
    "and word-boundary-Mersenne class), plus arch, validated by "
    "tools/reserve_scope.evaluate_candidate_v4 against target contracts derived "
    "from public queries and committed public modulus definitions; otherwise it "
    "is assigned Population B. A witness lacking v4 metadata is refused in v4 "
    "mode. v1, v2 and v3 remain byte-frozen; a v4 B id never silently migrates."
)

MIGRATION_POLICY_V4 = (
    "v1, v2 and v3 registries and assignments are frozen and are not edited. "
    "v4 is a new deterministic preregistration whose own assigned_population "
    "snapshot is frozen once written: capability reclassification may update "
    "shape_supported_now and eligibility only. A v4 Population B id that later "
    "gains a v4-matching witness is NOT migrated to A; it stays B and requires "
    "the separate preregistered B protocol. Any reassignment or partition "
    "change requires a new versioned preregistration committed and anchored "
    "before any run, never a silent edit."
)


class PopulationError(RuntimeError):
    """Raised when a population rule is violated or a registry check fails."""


class SelectionRefused(PopulationError):
    """Raised when a population selection must be refused."""


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def canonical_text(document: dict) -> str:
    return json.dumps(document, indent=2, sort_keys=True) + "\n"


def _resolve(root: Path, rel: str) -> Path:
    return root / rel


def _rel_label(root: Path, path: Path) -> str:
    try:
        return path.resolve().relative_to(root.resolve()).as_posix()
    except ValueError:
        return str(path)


_PROOF_GUARD_DEPTH = 0
_PROOF_GUARD_HOOK_INSTALLED = False


def _proof_open_hook(event: str, args: tuple) -> None:
    if event != "open" or _PROOF_GUARD_DEPTH <= 0:
        return
    path = args[0]
    if not isinstance(path, (str, bytes, Path)):
        return
    text = path.decode("utf-8", "replace") if isinstance(path, bytes) else str(path)
    normalized = text.replace("\\", "/")
    if (
        "/proofs/" in normalized
        or normalized.endswith(".ml")
        or "/.bench/s2n-bignum" in normalized
    ):
        raise PermissionError(f"reserve_populations: forbidden path open: {text}")


def install_proof_open_guard() -> None:
    """Fail closed while the caller is active (main decrements on exit)."""
    global _PROOF_GUARD_DEPTH, _PROOF_GUARD_HOOK_INSTALLED
    if not _PROOF_GUARD_HOOK_INSTALLED:
        sys.addaudithook(_proof_open_hook)
        _PROOF_GUARD_HOOK_INSTALLED = True
    _PROOF_GUARD_DEPTH += 1


# ---------------------------------------------------------------------------
# source loading and validation
# ---------------------------------------------------------------------------


def load_reserve(
    root: Path, snapshot_path: Path | str | None = None
) -> tuple[dict, bytes, str]:
    path = (
        Path(snapshot_path)
        if snapshot_path is not None
        else _resolve(root, RESERVE_REL)
    )
    label = RESERVE_REL if snapshot_path is None else str(path)
    if not path.is_file():
        raise PopulationError(f"reserve file missing: {label}")
    raw = path.read_bytes()
    try:
        doc = json.loads(raw.decode("utf-8"))
    except ValueError as exc:
        raise PopulationError(f"reserve file unreadable: {exc}") from exc
    if doc.get("schema") != "tekmerion.sealed-reserve.v1":
        raise PopulationError(f"reserve schema mismatch: {doc.get('schema')!r}")
    tasks = doc.get("tasks")
    if not isinstance(tasks, list) or not all(isinstance(t, str) and t for t in tasks):
        raise PopulationError("reserve tasks must be a list of non-empty task ids")
    if tasks != sorted(tasks) or len(set(tasks)) != len(tasks):
        raise PopulationError("reserve task list is not sorted/unique")
    # T11.117.15: 33 is the pre-spend protected size (the frozen v1-v4
    # snapshot).  A sanctioned preregistered spend removes an id from the
    # active list, so the live active reserve may only shrink; it can never
    # grow past the protected snapshot or become empty.
    if len(tasks) > PROTECTED_RESERVE_SIZE or not tasks:
        raise PopulationError(
            f"protected reserve must contain at most {PROTECTED_RESERVE_SIZE} "
            f"remaining ids and at least one, found {len(tasks)}"
        )
    if doc.get("size") != len(tasks):
        raise PopulationError(
            f"reserve size field mismatch: {doc.get('size')!r} != {len(tasks)}"
        )
    computed = sha256_bytes(("\n".join(sorted(tasks)) + "\n").encode("utf-8"))
    if doc.get("sha256") != computed:
        raise PopulationError(
            f"reserve task-list sha256 mismatch: {doc.get('sha256')!r} != {computed}"
        )
    return doc, raw, computed


def _spent_history_entries(doc: dict, key: str) -> list[dict]:
    value = doc.get(key)
    if value is None:
        return []
    if not isinstance(value, list):
        raise PopulationError(f"spent record {key} must be a list")
    for entry in value:
        if not isinstance(entry, dict):
            raise PopulationError(f"spent record {key} entry is not an object")
    return value


def analyze_spent_ledger(doc: dict) -> dict:
    """Classify current spent ids, void-restored ids and attempt history.

    Current spent ids are the keys of the ``spent`` mapping plus targets of
    attempt records whose status is ``spent`` (fail-closed union).  A target
    voided with ``returned_to_active_reserve=true`` is restored only while it
    is not currently spent: after a later attempt spends it again, it is
    current spent while the void and both attempts remain in history.
    """
    spent = doc.get("spent")
    if not isinstance(spent, dict):
        raise PopulationError("spent record has no spent mapping")
    spent_map_ids = {str(task) for task in spent}
    attempt_spent_ids: set[str] = set()
    voided_ids: set[str] = set()
    restored_ids: set[str] = set()
    unrestored_ids: set[str] = set()
    attempt_history: list[dict] = []
    for entry in _spent_history_entries(doc, "attempts"):
        target = entry.get("target")
        if not isinstance(target, str) or not target:
            raise PopulationError("spent record attempt entry lacks target")
        status = entry.get("status")
        returned = entry.get("returned_to_active_reserve")
        history_entry = {
            "attempt": entry.get("attempt"),
            "target": target,
            "status": status,
        }
        if returned is not None:
            history_entry["returned_to_active_reserve"] = bool(returned)
        attempt_history.append(history_entry)
        if status == "spent":
            attempt_spent_ids.add(target)
        if status == "voided" or returned is True:
            voided_ids.add(target)
            if returned is True:
                restored_ids.add(target)
            else:
                unrestored_ids.add(target)
    for entry in _spent_history_entries(doc, "voids"):
        target = entry.get("target")
        if not isinstance(target, str) or not target:
            raise PopulationError("spent record void entry lacks target")
        voided_ids.add(target)
        if entry.get("returned_to_active_reserve") is True:
            restored_ids.add(target)
        else:
            unrestored_ids.add(target)
    current_spent_ids = spent_map_ids | attempt_spent_ids | (
        unrestored_ids - restored_ids
    )
    restored_now = restored_ids - current_spent_ids
    return {
        "spent_map_ids_sorted": sorted(spent_map_ids),
        "attempt_spent_ids_sorted": sorted(attempt_spent_ids),
        "current_spent_ids_sorted": sorted(current_spent_ids),
        "voided_ids_sorted": sorted(voided_ids),
        "voided_but_restored_ids_sorted": sorted(restored_now),
        "attempt_history": attempt_history,
    }


def current_spent_ids(doc: dict) -> set[str]:
    return set(analyze_spent_ledger(doc)["current_spent_ids_sorted"])


def load_ledger_analysis(root: Path) -> dict:
    path = _resolve(root, SPENT_REL)
    if not path.is_file():
        return {
            "spent_map_ids_sorted": [],
            "attempt_spent_ids_sorted": [],
            "current_spent_ids_sorted": [],
            "voided_ids_sorted": [],
            "voided_but_restored_ids_sorted": [],
            "attempt_history": [],
        }
    try:
        doc = json.loads(path.read_text(encoding="utf-8"))
    except ValueError as exc:
        raise PopulationError(f"spent record unreadable: {exc}") from exc
    return analyze_spent_ledger(doc)


def load_spent(
    root: Path,
    reserve_tasks: list[str],
    reserve_raw: bytes,
    task_list_sha: str,
    override: tuple[dict, bytes] | None = None,
) -> tuple[dict, bytes]:
    if override is not None:
        doc, raw = override
        if not isinstance(doc, dict):
            raise PopulationError("spent override is not a JSON object")
    else:
        path = _resolve(root, SPENT_REL)
        if not path.is_file():
            raise PopulationError(f"spent record missing: {SPENT_REL}")
        raw = path.read_bytes()
        try:
            doc = json.loads(raw.decode("utf-8"))
        except ValueError as exc:
            raise PopulationError(f"spent record unreadable: {exc}") from exc
    spent = doc.get("spent")
    if not isinstance(spent, dict):
        raise PopulationError("spent record has no spent mapping")
    analysis = analyze_spent_ledger(doc)
    overlap = sorted(set(reserve_tasks) & set(analysis["current_spent_ids_sorted"]))
    if overlap:
        raise PopulationError(
            "active reserve overlaps spent record: " + ", ".join(overlap)
        )
    if doc.get("active_size") is not None and doc.get("active_size") != len(reserve_tasks):
        raise PopulationError(
            f"spent record active_size mismatch: {doc.get('active_size')!r} != {len(reserve_tasks)}"
        )
    if doc.get("active_file_sha256") is not None and doc.get("active_file_sha256") != sha256_bytes(reserve_raw):
        raise PopulationError("spent record active_file_sha256 does not match active reserve")
    if doc.get("active_task_list_sha256") is not None and doc.get("active_task_list_sha256") != task_list_sha:
        raise PopulationError("spent record active_task_list_sha256 does not match active reserve")
    return doc, raw


def load_classification(root: Path, reserve_tasks: list[str]) -> tuple[dict, bytes, dict[str, dict]]:
    path = _resolve(root, CLASSIFICATION_REL)
    if not path.is_file():
        raise PopulationError(f"classification file missing: {CLASSIFICATION_REL}")
    raw = path.read_bytes()
    try:
        doc = json.loads(raw.decode("utf-8"))
    except ValueError as exc:
        raise PopulationError(f"classification unreadable: {exc}") from exc
    rows = doc.get("rows")
    if not isinstance(rows, list):
        raise PopulationError("classification has no rows list")
    by_task: dict[str, dict] = {}
    for row in rows:
        if not isinstance(row, dict):
            raise PopulationError("classification row is not an object")
        task = row.get("task")
        if not isinstance(task, str) or not task:
            raise PopulationError("classification row missing task")
        if task in by_task:
            raise PopulationError(f"duplicate classification row: {task}")
        by_task[task] = row
    missing = sorted(set(reserve_tasks) - set(by_task))
    if missing:
        raise PopulationError(
            "classification missing active reserve id(s): " + ", ".join(missing)
        )
    for task in reserve_tasks:
        row = by_task[task]
        shape = row.get("query_shape_class")
        if not isinstance(shape, str) or not shape:
            raise PopulationError(f"classification row lacks query_shape_class: {task}")
        arch = task.split(".")[0]
        if row.get("arch") != arch:
            raise PopulationError(
                f"classification arch mismatch for {task}: {row.get('arch')!r} != {arch!r}"
            )
        query_sha = row.get("query_sha256")
        if not isinstance(query_sha, str) or not SHA256_RE.match(query_sha):
            raise PopulationError(f"classification row lacks valid query_sha256: {task}")
    return doc, raw, by_task


def _arch_matches(witness: dict, arch: str) -> bool:
    warch = witness.get("arch")
    return warch in (None, "", "any") or warch == arch


def load_target_contracts_v4(
    root: Path,
    contracts_override: tuple[dict, bytes] | None = None,
) -> tuple[dict, bytes]:
    if contracts_override is not None:
        document, raw = contracts_override
    else:
        path = _resolve(root, TARGET_CONTRACTS_V4_REL)
        if not path.is_file():
            raise PopulationError(f"v4 target contracts missing: {TARGET_CONTRACTS_V4_REL}")
        raw = path.read_bytes()
        try:
            document = json.loads(raw.decode("utf-8"))
        except ValueError as exc:
            raise PopulationError(f"v4 target contracts unreadable: {exc}") from exc
    if document.get("schema") != reserve_scope.TARGET_CONTRACTS_SCHEMA_V4:
        raise PopulationError(
            f"v4 target contracts schema mismatch: {document.get('schema')!r}"
        )
    if document.get("rule_version") != reserve_scope.WITNESS_RULE_VERSION_V4:
        raise PopulationError(
            f"v4 target contracts rule_version mismatch: {document.get('rule_version')!r}"
        )
    rows = document.get("rows")
    if not isinstance(rows, list) or not rows:
        raise PopulationError("v4 target contracts has no rows list")
    return document, raw


def validate_private_dev_witness(
    witness: Any,
    reserve_tasks: set[str],
    classification_tasks: set[str],
    candidate_task: str,
    root: Path,
) -> tuple[bool, str]:
    """Strict Population B witness rule.

    Beyond the canonical kernel-checked witness validation:
      * source_class must be private_dev_corpus (not an exposed benchmark target);
      * human_proof_consulted must be explicitly false;
      * the witness task/routine must not be the reserve target itself nor any
        benchmark/reserve classification task.
    """
    ok, reason = reserve_scope.validate_witness(witness, root=root)
    if not ok:
        return False, reason
    if witness.get("source_class") != "private_dev_corpus":
        return (
            False,
            f"Population B requires source_class=private_dev_corpus, got "
            f"{witness.get('source_class')!r}",
        )
    if witness.get("human_proof_consulted") is not False:
        return (
            False,
            "Population B witness must record human_proof_consulted=false explicitly",
        )
    wtask = str(witness.get("task", ""))
    routine = str(witness.get("routine", ""))
    if wtask == candidate_task or wtask in reserve_tasks or routine in reserve_tasks:
        return (
            False,
            "the protected reserve target cannot witness itself (reserve id named by witness)",
        )
    if wtask in classification_tasks:
        return (
            False,
            "witness names a benchmark/reserve classification task; a B witness must be "
            "a non-benchmark private/development instance",
        )
    return True, "valid kernel-checked non-benchmark private/dev same-shape witness"


# ---------------------------------------------------------------------------
# deterministic registry construction
# ---------------------------------------------------------------------------


def _assignment_snapshot_from_existing(existing: dict, tasks: list[str]) -> dict[str, dict]:
    rows = existing.get("rows")
    if not isinstance(rows, list):
        raise PopulationError("existing registry has no rows list")
    by_task = {row.get("task"): row for row in rows if isinstance(row, dict)}
    missing = [task for task in tasks if task not in by_task]
    extra = sorted(set(by_task) - set(tasks))
    if missing or extra:
        raise PopulationError(
            "existing registry task set does not match active reserve: "
            f"missing={missing} extra={extra}"
        )
    snapshot: dict[str, dict] = {}
    for task in tasks:
        row = by_task[task]
        assigned = row.get("assigned_population")
        if assigned not in (ASSIGNED_A, ASSIGNED_B):
            raise PopulationError(f"existing registry bad assigned_population for {task}: {assigned!r}")
        at_reg = row.get("shape_supported_at_registration")
        if not isinstance(at_reg, bool):
            raise PopulationError(
                f"existing registry bad shape_supported_at_registration for {task}: {at_reg!r}"
            )
        if (assigned == ASSIGNED_A) != at_reg:
            raise PopulationError(
                f"existing registry assignment snapshot inconsistent for {task}: "
                f"assigned={assigned!r} shape_supported_at_registration={at_reg!r}"
            )
        reason = row.get("assignment_reason")
        if not isinstance(reason, str) or not reason:
            raise PopulationError(f"existing registry lacks assignment_reason for {task}")
        snapshot[task] = {
            "assigned_population": assigned,
            "shape_supported_at_registration": at_reg,
            "assignment_reason": reason,
        }
    return snapshot


def build_registry(
    root: Path = ROOT,
    existing: dict | None = None,
    witness_override: tuple[dict, bytes] | None = None,
    witness_rule: str = "v3",
    contracts_override: tuple[dict, bytes] | None = None,
    reserve_override: tuple[dict, bytes, str] | None = None,
    spent_override: tuple[dict, bytes] | None = None,
) -> dict:
    if reserve_override is not None:
        reserve_doc, reserve_raw, task_list_sha = reserve_override
    else:
        reserve_doc, reserve_raw, task_list_sha = load_reserve(root)
    tasks = list(reserve_doc["tasks"])
    reserve_tasks = set(tasks)
    spent_doc, spent_raw = load_spent(
        root, tasks, reserve_raw, task_list_sha, override=spent_override
    )
    classification_doc, classification_raw, class_rows = load_classification(root, tasks)
    classification_tasks = set(class_rows)
    witnesses_path = _resolve(root, WITNESSES_REL)
    if witness_override is not None:
        witness_doc, witness_raw = witness_override
    else:
        if not witnesses_path.is_file():
            raise PopulationError(f"witness document missing: {WITNESSES_REL}")
        witness_raw = witnesses_path.read_bytes()
        witness_doc = reserve_scope.load_witnesses(witnesses_path)

    snapshot = (
        _assignment_snapshot_from_existing(existing, tasks) if existing is not None else None
    )
    contracts_doc: dict | None = None
    if witness_rule == "v4":
        contracts_doc, _contracts_raw = load_target_contracts_v4(
            root, contracts_override=contracts_override
        )

    class_cache: dict[str, dict] = {}
    rows: list[dict] = []
    for task in tasks:
        class_row = class_rows[task]
        shape_class = str(class_row["query_shape_class"])
        arch = str(class_row["arch"])
        row_for_eval = {
            "task": task,
            "arch": arch,
            "query_shape_class": shape_class,
        }
        if witness_rule == "v4":
            assert contracts_doc is not None
            evaluation = reserve_scope.evaluate_candidate_v4(
                row_for_eval, witness_doc, contracts_doc, root=root
            )
            class_info = {"valid_witnesses": list(evaluation.get("valid_witnesses", []))}
        else:
            evaluation = reserve_scope.evaluate_candidate(row_for_eval, witness_doc, root=root)
            if shape_class not in class_cache:
                class_cache[shape_class] = reserve_scope.evaluate_class(
                    shape_class, witness_doc, root=root
                )
            class_info = class_cache[shape_class]
        valid_witnesses = list(class_info.get("valid_witnesses", []))
        arch_witnesses = [w for w in valid_witnesses if _arch_matches(w, arch)]
        exposed = [w for w in arch_witnesses if w.get("source_class") == "exposed"]
        private = [w for w in arch_witnesses if w.get("source_class") == "private_dev_corpus"]
        private_valid: list[dict] = []
        private_reasons: list[str] = []
        for witness in private:
            ok, reason = validate_private_dev_witness(
                witness, reserve_tasks, classification_tasks, task, root
            )
            if ok:
                private_valid.append(witness)
            else:
                private_reasons.append(f"{witness.get('task')}: {reason}")

        shape_supported_now = bool(evaluation.get("in_scope"))
        private_dev_ready = bool(private_valid)

        if snapshot is not None:
            snap = snapshot[task]
            assigned = snap["assigned_population"]
            supported_at_reg = snap["shape_supported_at_registration"]
            assignment_reason = snap["assignment_reason"]
        else:
            supported_at_reg = shape_supported_now
            if supported_at_reg:
                assigned = ASSIGNED_A
                assignment_reason = (
                    f"assigned Population A at registration: typed query shape "
                    f"{shape_class!r} has a valid kernel-checked same-shape witness "
                    f"({evaluation.get('reason')})"
                )
            else:
                assigned = ASSIGNED_B
                assignment_reason = (
                    f"assigned Population B at registration: typed query shape "
                    f"{shape_class!r} had no valid kernel-checked same-shape witness "
                    f"({evaluation.get('reason')}); held pending a separately "
                    "preregistered protocol"
                )

        if assigned == ASSIGNED_A:
            eligible = shape_supported_now
            if eligible:
                eligibility_reason = (
                    f"Population A eligible: valid kernel-checked same-shape witness "
                    f"({evaluation.get('reason')})"
                )
                spend_block = (
                    "none: witness-backed Population A selection may proceed under the "
                    "existing preregistration/preflight protocol"
                )
            else:
                eligibility_reason = (
                    f"Population A ineligible: {evaluation.get('reason')}"
                )
                spend_block = (
                    "no valid kernel-checked same-shape witness for this assigned "
                    "Population A id"
                )
            spendable = bool(eligible)
        else:
            eligible = False
            if not private_dev_ready:
                detail = "; ".join(sorted(private_reasons)) or str(evaluation.get("reason"))
                eligibility_reason = (
                    "Population B held: no valid kernel-checked non-benchmark "
                    f"private/development same-shape witness ({detail})"
                )
            else:
                eligibility_reason = (
                    "Population B held: valid private/dev same-shape witness is present "
                    "but a separately preregistered Population B protocol is required"
                )
            spend_block = (
                "Population B cannot be spent under the current frozen constructors; "
                "requires a separately preregistered Population B protocol and a valid "
                "non-benchmark private/development same-shape witness"
            )
            spendable = False

        migration_blocked = assigned == ASSIGNED_B and shape_supported_now
        row_doc = {
            "task": task,
            "arch": arch,
            "op": str(class_row.get("op", "")),
            "family": str(class_row.get("family", "")),
            "query_shape_class": shape_class,
            "query_sha256": str(class_row["query_sha256"]),
            "assigned_population": assigned,
            "assignment_reason": assignment_reason,
            "shape_supported_at_registration": supported_at_reg,
            "shape_supported_now": shape_supported_now,
            "capability_changed_since_registration": (
                shape_supported_now != supported_at_reg
            ),
            "migration_blocked": migration_blocked,
            "valid_witness_count_in_class": len(valid_witnesses),
            "valid_witness_count_for_arch": len(arch_witnesses),
            "witness_source_classes": sorted(
                {str(w.get("source_class")) for w in arch_witnesses}
            ),
            "exposed_witness_count": len(exposed),
            "private_dev_corpus_witness_count": len(private),
            "private_dev_witness_ready": private_dev_ready,
            "private_dev_witness_tasks": sorted(
                str(w.get("task")) for w in private_valid
            ),
            "private_dev_witness_rejections": sorted(private_reasons),
            "eligibility": {
                "eligible": bool(eligible),
                "reason": eligibility_reason,
            },
            "spendable": spendable,
            "spend_block_reason": spend_block,
        }
        if witness_rule == "v4":
            row_doc["v4_eligible"] = bool(evaluation.get("in_scope"))
            row_doc["v4_reason"] = str(evaluation.get("reason"))
            row_doc["v4_witness_rejections"] = sorted(
                f"{item.get('task')}: {item.get('reason')}"
                for item in evaluation.get("invalid_witnesses", [])
            )
        rows.append(row_doc)

    rows.sort(key=lambda row: row["task"])
    assigned_a = [row["task"] for row in rows if row["assigned_population"] == ASSIGNED_A]
    assigned_b = [row["task"] for row in rows if row["assigned_population"] == ASSIGNED_B]
    eligible_a = [
        row["task"]
        for row in rows
        if row["assigned_population"] == ASSIGNED_A and row["eligibility"]["eligible"]
    ]
    # In the static registry Population B never authorizes spend on its own:
    # a separate preregistered B protocol is required in addition to a witness.
    private_ready_b = [
        row["task"]
        for row in rows
        if row["assigned_population"] == ASSIGNED_B and row["private_dev_witness_ready"]
    ]
    eligible_b: list[str] = []
    spendable_ids = [row["task"] for row in rows if row["spendable"]]

    document = {
        "schema": SCHEMA,
        "generated_for": (
            "T11.112.3 (XCII.705) two complementary protected evaluation populations"
        ),
        "generated_by": "tools/reserve_populations.py",
        "protocol_version": "reserve-populations/v1",
        "freeze_policy": {
            "registry_has_no_timestamp": True,
            "registry_has_no_self_hash": True,
            "self_hash_policy": (
                "This file never embeds its own sha256. Compute sha256 externally and "
                "record it in the receipt and in a separate preregistration file."
            ),
            "anchor_sequence": [
                "Generate the registry deterministically and compute its sha256.",
                "Record registry sha256, selected ids (or explicit empty selection), exact "
                "commands, freeze commit and source digests in a separate deterministic "
                "preregistration JSON built without timestamps or self-hashes.",
                "Fix the preregistration bytes, compute their sha256, and OTS-anchor them "
                "to preregistration.json.ots BEFORE preflight and BEFORE any spend/run.",
                "Never edit or regenerate a file after it is anchored: any change in any "
                "source digest (reserve, witness table, classification, selection, freeze) "
                "is a new freeze with a new preregistration file/hash and a new run. Do "
                "not overwrite an existing .ots anchor.",
                "Archive the active reserve byte-identically before any spend; apply spend "
                "only after the preregistration anchor and through the existing "
                "jail/preflight protocol.",
            ],
            "ordering_rule": (
                "mtime/preregistration bytes fixed and OTS-anchored before preflight stamp "
                "and before any selected answer/result file is written"
            ),
            "assignment_policy": ASSIGNMENT_RULE,
            "migration_policy": (
                "An id's assigned_population is frozen once registered. Capability "
                "reclassification may change shape_supported_now and eligibility only. A "
                "Population B id that becomes supported is NOT migrated to A and cannot "
                "be spent under A; it stays B and needs the separate preregistered B "
                "protocol. Any reassignment or partition change requires a new versioned "
                "preregistration committed and anchored before any run, never a silent edit."
            ),
        },
        "sources": {
            "reserve": {
                "path": RESERVE_REL,
                "file_sha256": sha256_bytes(reserve_raw),
                "size": len(tasks),
                "task_list_sha256": task_list_sha,
            },
            "witnesses": {
                "path": WITNESSES_REL,
                "file_sha256": sha256_bytes(witness_raw),
                "schema": witness_doc.get("schema"),
            },
            "classification": {
                "path": CLASSIFICATION_REL,
                "file_sha256": sha256_bytes(classification_raw),
                "generated_by": classification_doc.get("generated_by"),
                "public_statement_only": True,
                "note": (
                    "Static XCII.678 classification from public query strings only; no "
                    "human proof was opened or read."
                ),
            },
            "spent": {
                "path": SPENT_REL,
                "file_sha256": sha256_bytes(spent_raw),
                "spent_count": len(spent_doc.get("spent", {})),
                "active_size": len(tasks),
            },
        },
        "partition": {
            "rule": ASSIGNMENT_RULE,
            "total": len(tasks),
            "A": sorted(assigned_a),
            "B": sorted(assigned_b),
            "counts": {
                "A": len(assigned_a),
                "B": len(assigned_b),
                "total": len(tasks),
            },
            "disjoint": not (set(assigned_a) & set(assigned_b)),
            "exhaustive": sorted(assigned_a + assigned_b) == sorted(tasks),
            "assignment_frozen": True,
        },
        "populations": {
            "A": {
                "label": "supported-shape reliability and implementation generalisation",
                "purpose": (
                    "Measure reliability and implementation generalisation on specification "
                    "shapes already supported by the frozen constructor."
                ),
                "definition": (
                    "Ids whose typed query shape has a valid kernel-checked witness on an "
                    "exposed target or a private/development-corpus routine of the exact "
                    "same typed query shape and arch."
                ),
                "assigned_ids_sorted": sorted(assigned_a),
                "assigned_count": len(assigned_a),
                "eligibility_rule": (
                    "assigned_population == A AND tools/reserve_scope.evaluate_candidate "
                    "reports in_scope=true against the canonical witness table at selection "
                    "time (same typed query shape and arch; verdict status=checked; cited "
                    "receipt digest verified)."
                ),
                "selection_rule": SELECTION_RULE_A,
                "ordering": "lexicographic by task id",
                "max_targets": MAX_TARGETS,
                "current_eligible_ids_sorted": sorted(eligible_a),
                "current_eligible_count": len(eligible_a),
                "spendable_ids_sorted": sorted(
                    row["task"]
                    for row in rows
                    if row["assigned_population"] == ASSIGNED_A and row["spendable"]
                ),
                "spend_permitted": bool(eligible_a),
                "spend_statement": (
                    "no Population A id currently has a valid kernel-checked same-shape "
                    "witness; select nothing and spend nothing"
                    if not eligible_a
                    else f"{len(eligible_a)} witness-backed Population A id(s) are eligible "
                    "for selection under the preregistered cap"
                ),
            },
            "B": {
                "label": (
                    "previously unsupported-shape mathematical discovery and algorithmic "
                    "generalisation"
                ),
                "purpose": (
                    "Measure mathematical discovery and algorithmic generalisation on "
                    "specification shapes that were unsupported at registration."
                ),
                "definition": (
                    "A preregistered held-out population of target ids whose typed query "
                    "shapes are unsupported at registration (static public-statement "
                    "classification only) and therefore lack a same-shape kernel-checked "
                    "witness at registration."
                ),
                "assigned_ids_sorted": sorted(assigned_b),
                "assigned_count": len(assigned_b),
                "eligibility_rule": (
                    "assigned_population == B AND a separately preregistered Population B "
                    "protocol is active AND the canonical witness table records a valid "
                    "kernel-checked witness for the exact same typed query shape and arch "
                    "on a non-benchmark private/development instance "
                    "(source_class=private_dev_corpus, human_proof_consulted=false, "
                    "witness task/routine is neither the reserve target nor a benchmark "
                    "classification task). By construction no B id is spendable under "
                    "the current frozen constructors."
                ),
                "selection_rule": SELECTION_RULE_B,
                "ordering": "lexicographic by task id",
                "max_targets": MAX_TARGETS,
                "requires_private_dev_corpus_witness": True,
                "requires_separate_preregistered_protocol": True,
                "separate_protocol_schema": B_PROTOCOL_SCHEMA,
                "b_protocol_present_in_registry": False,
                "private_dev_witness_ready_ids_sorted": sorted(private_ready_b),
                "private_dev_witness_ready_count": len(private_ready_b),
                "current_eligible_ids_sorted": sorted(eligible_b),
                "current_eligible_count": len(eligible_b),
                "spendable_ids_sorted": [],
                "spend_permitted": False,
                "spend_statement": (
                    "Population B is held: no reserve spend is permitted under the current "
                    "frozen constructors; a B id becomes eligible only after a constructor "
                    "demonstrates a kernel-checked witness on a same-shaped non-benchmark "
                    "private/development instance and a separate Population B protocol is "
                    "preregistered and anchored; no spend is made"
                ),
            },
        },
        "rules": {
            "ordering": "lexicographic ascending by full task id",
            "batch_cap": MAX_TARGETS,
            "batch_cap_note": "at most 4 targets per preregistered run; cap may not be raised in a run",
            "no_retry": True,
            "no_retry_rule": (
                "Each selected target is attempted once. A refusal, residual, crash or cap "
                "is recorded as the result; it is never retried in the same or a new run."
            ),
            "no_cherry_pick": True,
            "no_cherry_pick_rule": (
                "Every selected id is reported including refused/residual/crashed rows; no "
                "post-hoc dropping, replacement, or selection of a subset from a run."
            ),
            "no_rerun": True,
            "no_rerun_rule": (
                "A spent reserve id is removed from the active reserve and never re-entered, "
                "re-selected or rerun on another engine; a new engine needs a fresh "
                "preregistered reserve selection from unspent ids."
            ),
            "no_spend_without_witness": True,
            "no_spend_without_witness_rule": (
                "No reserve id may be selected or spent without a valid kernel-checked "
                "same-shape witness for its assigned population; Population B additionally "
                "requires a separately preregistered protocol."
            ),
            "no_silent_migration": True,
            "static_classification_no_human_proofs": True,
            "isolation_required": True,
            "preflight_required": True,
            "preflight_ok_required": True,
            "jail_required": True,
            "preflight_gates": [
                "blindness (with explicit publicly-enumerated-reserve relaxation declaration; no blindness claim)",
                "freeze_identity (immutable commit SHA and verified emitters)",
                "jail_selftest",
                "digest_pins (targets, queries, manifests, guard/frozen/attestation, registry)",
                "reserve (active reserve disjoint from spent record and selected population)",
            ],
            "isolation_rules": [
                "Run only inside the existing jailed sealed harness with proof roots locked.",
                "No network, no human proof access, no development-corpus mutation.",
                "No kernel run in the orchestrator foreground; one capped process at a time.",
                "Each heavy command runs through tools/cap.sh with the recorded cap and timeout; "
                "a fired cap is a recorded result, never silently retried.",
            ],
            "result_schema": {
                "columns": [
                    "task",
                    "assigned_population",
                    "arch",
                    "op",
                    "family",
                    "query_shape_class",
                    "emitted",
                    "kernel_verdict",
                    "answer_sha256",
                    "answer_bytes",
                    "session_count",
                    "cap_fired",
                    "exposure_class",
                    "notes",
                ],
                "emitted_definition": (
                    "emitted=true means only that the frozen emitter produced an answer "
                    "inside the jail; it is not a proof and never fills kernel_verdict."
                ),
                "kernel_verdict_values": [
                    "not-run",
                    "checked",
                    "residual",
                    "missing",
                    "refused",
                    "unknown",
                ],
                "kernel_verdict_default": "not-run",
                "kernel_verdict_rule": (
                    "Kernel status belongs only in kernel_verdict. An emitter outcome must "
                    "never be reported as proved/checked; a run that performs no kernel "
                    "check leaves kernel_verdict=not-run."
                ),
                "session_count_note": (
                    "session_count counts capped harness sessions (compile, link, kernel run "
                    "and retries) recorded by tools/cap.sh for that population; it is not a "
                    "count of target verdicts alone. Report session counts separately per "
                    "population and pair them with the population's own row count."
                ),
                "reporting_rule": (
                    "Report Population A and Population B separately with their own "
                    "denominators, row tables and session counts. Never sum A+B into a single "
                    "rate, never compare or pool a held-out reserve population with "
                    "development-corpus results, and never describe Population B results as "
                    "algorithmic discovery unless an actual private/development same-shape "
                    "witness was recorded before the run."
                ),
            },
            "exposure_accounting": (
                "The protected reserve is publicly enumerated (not blind). Every spent "
                "reserve id becomes development-exposed permanently and is recorded in "
                "research/axis-a/sealed-reserve-spent.json and the exposure ledger; spent "
                "ids are removed from the active reserve and never reused. Results are "
                "reported with explicit exposure class and no independent-synthesis claim "
                "beyond what the preregistered protocol supports."
            ),
        },
        "counts": {
            "total": len(rows),
            "assigned_A": len(assigned_a),
            "assigned_B": len(assigned_b),
            "eligible_A": len(eligible_a),
            "eligible_B": len(eligible_b),
            "private_dev_witness_ready_B": len(private_ready_b),
            "spendable_total": len(spendable_ids),
            "reserve_spent_this_operation": 0,
        },
        "spend": {
            "reserve_spent": False,
            "spent_this_operation": 0,
            "targets_json_modified": False,
            "spent_record_modified": False,
            "spendable_ids_sorted": sorted(spendable_ids),
            "statement": (
                "Registering the two populations spends no reserve id. No targets.json, "
                "spent record, coverage cell or reserve task list was modified."
            ),
        },
        "rows": rows,
    }
    return document


def build_registry_v2(
    root: Path = ROOT,
    existing: dict | None = None,
    witness_override: tuple[dict, bytes] | None = None,
    reserve_override: tuple[dict, bytes, str] | None = None,
    spent_override: tuple[dict, bytes] | None = None,
) -> dict:
    """Build the deterministic v2 preregistration.

    v2 uses the same witness-backed Population A rule at registration time as
    v1, but is a new versioned preregistration: it is generated from the
    current canonical witness table and never mutates the frozen v1 file.
    Passing an existing v2 registry preserves its frozen assignment snapshot
    and recomputes capability fields (so --check works deterministically).
    """
    base = build_registry(
        root,
        existing=existing,
        witness_override=witness_override,
        reserve_override=reserve_override,
        spent_override=spent_override,
    )
    doc = json.loads(json.dumps(base))
    doc["schema"] = SCHEMA_V2
    doc["generated_for"] = (
        "T11.114.1 (XCII.715) witness-backed v2 reserve-population preregistration"
    )
    doc["protocol_version"] = "reserve-populations/v2"
    doc["freeze_policy"]["assignment_policy"] = ASSIGNMENT_RULE_V2
    doc["freeze_policy"]["migration_policy"] = MIGRATION_POLICY_V2
    doc["freeze_policy"]["supersedes_for_new_preregistration_only"] = (
        "research/sealed/reserve-populations.json (v1 remains frozen and unchanged)"
    )
    doc["partition"]["rule"] = ASSIGNMENT_RULE_V2
    doc["populations"]["A"]["assignment_rule"] = ASSIGNMENT_RULE_V2
    doc["populations"]["B"]["assignment_rule"] = ASSIGNMENT_RULE_V2
    doc["populations"]["A"]["version"] = "reserve-populations/v2"
    doc["populations"]["B"]["version"] = "reserve-populations/v2"
    doc["spend"]["statement"] = (
        "Registering the v2 populations spends no reserve id. No targets.json, "
        "spent record, coverage cell, v1 registry or reserve task list was modified."
    )
    return doc


def build_registry_v4(
    root: Path = ROOT,
    existing: dict | None = None,
    witness_override: tuple[dict, bytes] | None = None,
    contracts_override: tuple[dict, bytes] | None = None,
    reserve_override: tuple[dict, bytes, str] | None = None,
    spent_override: tuple[dict, bytes] | None = None,
) -> dict:
    """Build the deterministic v4 preregistration.

    v4 applies the public-query precondition and modulus-class witness rule at
    its own registration time.  v1, v2 and v3 stay frozen and byte-identical;
    passing an existing v4 registry preserves its frozen assignment snapshot.
    """
    base = build_registry(
        root,
        existing=existing,
        witness_override=witness_override,
        witness_rule="v4",
        contracts_override=contracts_override,
        reserve_override=reserve_override,
        spent_override=spent_override,
    )
    doc = json.loads(json.dumps(base))
    doc["schema"] = SCHEMA_V4
    doc["generated_for"] = (
        "T11.115.1 (XCII.718) v4 public-query precondition and modulus-class "
        "reserve-population preregistration"
    )
    doc["protocol_version"] = "reserve-populations/v4"
    doc["freeze_policy"]["assignment_policy"] = ASSIGNMENT_RULE_V4
    doc["freeze_policy"]["migration_policy"] = MIGRATION_POLICY_V4
    doc["freeze_policy"]["supersedes_for_new_preregistration_only"] = (
        "research/sealed/reserve-populations.json (v1), "
        "research/sealed/reserve-populations-v2.json (v2), and "
        "research/sealed/reserve-populations-v3.json (v3) remain frozen and unchanged"
    )
    doc["partition"]["rule"] = ASSIGNMENT_RULE_V4
    doc["populations"]["A"]["assignment_rule"] = ASSIGNMENT_RULE_V4
    doc["populations"]["B"]["assignment_rule"] = ASSIGNMENT_RULE_V4
    doc["populations"]["A"]["version"] = "reserve-populations/v4"
    doc["populations"]["B"]["version"] = "reserve-populations/v4"
    if contracts_override is not None:
        _contracts_doc, contracts_raw = contracts_override
    else:
        contracts_path = _resolve(root, TARGET_CONTRACTS_V4_REL)
        if not contracts_path.is_file():
            raise PopulationError(
                f"v4 target contracts missing: {TARGET_CONTRACTS_V4_REL}"
            )
        contracts_raw = contracts_path.read_bytes()
    doc["sources"]["target_contracts_v4"] = {
        "path": TARGET_CONTRACTS_V4_REL,
        "file_sha256": sha256_bytes(contracts_raw),
        "schema": reserve_scope.TARGET_CONTRACTS_SCHEMA_V4,
        "rule_version": reserve_scope.WITNESS_RULE_VERSION_V4,
    }
    doc["spend"]["statement"] = (
        "Registering the v4 populations spends no reserve id. No targets.json, "
        "spent record, coverage cell, v1/v2/v3 registry or reserve task list was modified."
    )
    return doc


def build_registry_v3(
    root: Path = ROOT,
    existing: dict | None = None,
    witness_override: tuple[dict, bytes] | None = None,
    reserve_override: tuple[dict, bytes, str] | None = None,
    spent_override: tuple[dict, bytes] | None = None,
) -> dict:
    """Build the deterministic v3 preregistration.

    v3 applies the same witness-backed Population A rule at its own
    registration time. v1 and v2 stay frozen and byte-identical; passing an
    existing v3 registry preserves its frozen assignment snapshot.
    """
    base = build_registry(
        root,
        existing=existing,
        witness_override=witness_override,
        reserve_override=reserve_override,
        spent_override=spent_override,
    )
    doc = json.loads(json.dumps(base))
    doc["schema"] = SCHEMA_V3
    doc["generated_for"] = (
        "T11.114.2 (XCII.716) witness-backed v3 reserve-population preregistration"
    )
    doc["protocol_version"] = "reserve-populations/v3"
    doc["freeze_policy"]["assignment_policy"] = ASSIGNMENT_RULE_V3
    doc["freeze_policy"]["migration_policy"] = MIGRATION_POLICY_V3
    doc["freeze_policy"]["supersedes_for_new_preregistration_only"] = (
        "research/sealed/reserve-populations.json (v1) and "
        "research/sealed/reserve-populations-v2.json (v2) remain frozen and unchanged"
    )
    doc["partition"]["rule"] = ASSIGNMENT_RULE_V3
    doc["populations"]["A"]["assignment_rule"] = ASSIGNMENT_RULE_V3
    doc["populations"]["B"]["assignment_rule"] = ASSIGNMENT_RULE_V3
    doc["populations"]["A"]["version"] = "reserve-populations/v3"
    doc["populations"]["B"]["version"] = "reserve-populations/v3"
    doc["spend"]["statement"] = (
        "Registering the v3 populations spends no reserve id. No targets.json, "
        "spent record, coverage cell, v1/v2 registry or reserve task list was modified."
    )
    return doc


# ---------------------------------------------------------------------------
# verification
# ---------------------------------------------------------------------------


def _validate_structure(doc: dict, reserve_doc: dict) -> None:
    if doc.get("schema") not in (SCHEMA, SCHEMA_V2, SCHEMA_V3, SCHEMA_V4):
        raise PopulationError(f"registry schema mismatch: {doc.get('schema')!r}")
    tasks = list(reserve_doc["tasks"])
    rows = doc.get("rows")
    if not isinstance(rows, list):
        raise PopulationError("registry has no rows list")
    row_tasks = [row.get("task") for row in rows if isinstance(row, dict)]
    if row_tasks != sorted(tasks):
        raise PopulationError("registry rows do not match the active reserve task list")
    partition = doc.get("partition", {})
    part_a = partition.get("A")
    part_b = partition.get("B")
    if not isinstance(part_a, list) or not isinstance(part_b, list):
        raise PopulationError("registry partition lists missing")
    if sorted(part_a) != part_a or sorted(part_b) != part_b:
        raise PopulationError("registry partition lists are not sorted")
    if set(part_a) & set(part_b):
        raise PopulationError("registry populations are not disjoint")
    if sorted(part_a + part_b) != sorted(tasks):
        raise PopulationError("registry populations are not exhaustive over the 33 ids")
    if partition.get("counts") != {
        "A": len(part_a),
        "B": len(part_b),
        "total": len(tasks),
    }:
        raise PopulationError("registry partition counts inconsistent")
    if partition.get("disjoint") is not True or partition.get("exhaustive") is not True:
        raise PopulationError("registry partition flags not true")
    for row in rows:
        assigned = row.get("assigned_population")
        if assigned == ASSIGNED_A and row["task"] not in part_a:
            raise PopulationError(f"row assigned A missing from partition A: {row['task']}")
        if assigned == ASSIGNED_B and row["task"] not in part_b:
            raise PopulationError(f"row assigned B missing from partition B: {row['task']}")
        if assigned == ASSIGNED_B and row.get("spendable") is not False:
            raise PopulationError(
                f"Population B row must not be spendable in the static registry: {row['task']}"
            )
        if not isinstance(row.get("spendable"), bool):
            raise PopulationError(f"row spendable is not boolean: {row['task']}")
    counts = doc.get("counts", {})
    if counts.get("total") != len(tasks):
        raise PopulationError("registry total count mismatch")
    if counts.get("assigned_A") != len(part_a) or counts.get("assigned_B") != len(part_b):
        raise PopulationError("registry assigned counts mismatch")
    if counts.get("reserve_spent_this_operation") != 0:
        raise PopulationError("registry claims a reserve spend")
    spend = doc.get("spend", {})
    if spend.get("reserve_spent") is not False or spend.get("spent_this_operation") != 0:
        raise PopulationError("registry spend statement is not no-spend")


def _find_archived_reserve(
    root: Path, recorded_sha: str
) -> tuple[dict, bytes, str] | None:
    """Find a byte-exact archived pre-spend reserve matching the recorded digest."""
    for candidate in sorted((root / "research/axis-a").glob("sealed-reserve-v*.json")):
        raw = candidate.read_bytes()
        if sha256_bytes(raw) == recorded_sha:
            doc, raw2, task_list_sha = load_reserve(root, snapshot_path=candidate)
            return doc, raw2, task_list_sha
    return None


def _find_archived_reserve_with_path(
    root: Path, recorded_sha: str
) -> tuple[dict, bytes, str, str] | None:
    """Find an archived reserve snapshot and return it with its repository label."""
    for candidate in sorted((root / "research/axis-a").glob("sealed-reserve-v*.json")):
        raw = candidate.read_bytes()
        if sha256_bytes(raw) == recorded_sha:
            doc, raw2, task_list_sha = load_reserve(root, snapshot_path=candidate)
            return doc, raw2, task_list_sha, _rel_label(root, candidate)
    return None


def _find_archived_spent(root: Path, recorded_sha: str) -> tuple[dict, bytes] | None:
    """Find a byte-exact archived spent-record snapshot matching the digest."""
    for candidate in sorted((root / "research/axis-a").glob("sealed-reserve-spent-*.json")):
        raw = candidate.read_bytes()
        if sha256_bytes(raw) == recorded_sha:
            try:
                doc = json.loads(raw.decode("utf-8"))
            except ValueError as exc:
                raise PopulationError(f"spent snapshot unreadable: {candidate}: {exc}") from exc
            return doc, raw
    return None


def verify_registry(root: Path, registry_path: Path) -> dict:
    if not registry_path.is_file():
        raise PopulationError(f"registry missing: {registry_path}")
    raw = registry_path.read_bytes()
    try:
        existing = json.loads(raw.decode("utf-8"))
    except ValueError as exc:
        raise PopulationError(f"registry unreadable: {exc}") from exc
    reserve_doc, live_reserve_raw, _task_list = load_reserve(root)
    recorded_reserve_sha = existing.get("sources", {}).get("reserve", {}).get(
        "file_sha256"
    )
    reserve_override = None
    if (
        isinstance(recorded_reserve_sha, str)
        and sha256_bytes(live_reserve_raw) != recorded_reserve_sha
    ):
        # T11.117.15: a frozen registry records the pre-spend 33-id reserve.
        # After a sanctioned preregistered spend shrinks the active reserve,
        # verify the historical registry against the byte-exact archived
        # pre-spend snapshot, never against the shrunken live list.
        reserve_override = _find_archived_reserve(root, recorded_reserve_sha)
        if reserve_override is None:
            raise PopulationError(
                "registry reserve source digest "
                f"{recorded_reserve_sha} has no archived byte-exact snapshot"
            )
        reserve_doc = reserve_override[0]
    _validate_structure(existing, reserve_doc)
    recorded_spent_sha = existing.get("sources", {}).get("spent", {}).get(
        "file_sha256"
    )
    spent_override = None
    live_spent_path = _resolve(root, SPENT_REL)
    live_spent_sha = (
        sha256_file(live_spent_path) if live_spent_path.is_file() else None
    )
    if isinstance(recorded_spent_sha, str) and live_spent_sha != recorded_spent_sha:
        spent_override = _find_archived_spent(root, recorded_spent_sha)
        if spent_override is None:
            raise PopulationError(
                "registry spent source digest "
                f"{recorded_spent_sha} has no archived byte-exact snapshot"
            )
    schema = existing.get("schema")
    # A v1/v2/v3 registry is a frozen historical artifact.  If the live
    # witness table has legitimately grown since that registration, verify
    # integrity against the committed byte snapshot of the witness source
    # recorded in the registry's sources digest.  Fixture registries without a
    # snapshot continue to use the live witness table, so witness drift is
    # still rejected fail-closed.
    recorded_witness_sha = existing.get("sources", {}).get("witnesses", {}).get(
        "file_sha256"
    )
    live_witness_path = _resolve(root, WITNESSES_REL)
    live_witness_sha = sha256_file(live_witness_path) if live_witness_path.is_file() else None
    witness_override = None
    if recorded_witness_sha and live_witness_sha != recorded_witness_sha:
        snapshot_rel = {
            SCHEMA: "research/sealed/reserve-populations-v1-witnesses.json",
            SCHEMA_V2: "research/sealed/reserve-populations-v2-witnesses.json",
            SCHEMA_V3: "research/sealed/reserve-populations-v3-witnesses.json",
            SCHEMA_V4: "research/sealed/reserve-populations-v4-witnesses.json",
        }[schema]
        snapshot_path = _resolve(root, snapshot_rel)
        if snapshot_path.is_file():
            snapshot_raw = snapshot_path.read_bytes()
            if sha256_bytes(snapshot_raw) != recorded_witness_sha:
                raise PopulationError(
                    f"frozen {schema} witness snapshot does not match the registry's recorded witness digest"
                )
            snapshot_doc = json.loads(snapshot_raw.decode("utf-8"))
            witness_override = (snapshot_doc, snapshot_raw)
    if schema == SCHEMA_V4:
        expected = build_registry_v4(
            root,
            existing=existing,
            witness_override=witness_override,
            reserve_override=reserve_override,
            spent_override=spent_override,
        )
    elif schema == SCHEMA_V3:
        expected = build_registry_v3(
            root,
            existing=existing,
            witness_override=witness_override,
            reserve_override=reserve_override,
            spent_override=spent_override,
        )
    elif schema == SCHEMA_V2:
        expected = build_registry_v2(
            root,
            existing=existing,
            witness_override=witness_override,
            reserve_override=reserve_override,
            spent_override=spent_override,
        )
    else:
        expected = build_registry(
            root,
            existing=existing,
            witness_override=witness_override,
            reserve_override=reserve_override,
            spent_override=spent_override,
        )
    expected_text = canonical_text(expected)
    if raw != expected_text.encode("utf-8"):
        raise PopulationError(
            "registry drift or tamper detected: bytes differ from deterministic "
            "recomputation from current sources and the frozen assignment snapshot"
        )
    return existing


# ---------------------------------------------------------------------------
# selection
# ---------------------------------------------------------------------------


def _check_cap(cap: Any, max_targets: int) -> int:
    if not isinstance(cap, int) or isinstance(cap, bool):
        raise SelectionRefused(f"cap must be an integer, got {cap!r}")
    if cap < 0:
        raise SelectionRefused(f"cap must be non-negative, got {cap}")
    if cap > max_targets:
        raise SelectionRefused(
            f"cap {cap} exceeds preregistered batch cap {max_targets}"
        )
    return cap


def validate_b_protocol(
    protocol_path: Path, registry_path: Path, registry: dict, root: Path
) -> dict:
    if not protocol_path.is_file():
        raise SelectionRefused(f"Population B protocol missing: {protocol_path}")
    normalized = str(protocol_path).replace("\\", "/")
    if "/proofs/" in normalized or normalized.endswith(".ml"):
        raise SelectionRefused("Population B protocol path points into a proof tree")
    try:
        protocol = json.loads(protocol_path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        raise SelectionRefused(f"Population B protocol unreadable: {exc}") from exc
    if protocol.get("schema") != B_PROTOCOL_SCHEMA:
        raise SelectionRefused(
            f"Population B protocol schema mismatch: {protocol.get('schema')!r}"
        )
    if protocol.get("population") != ASSIGNED_B:
        raise SelectionRefused("Population B protocol must declare population='B'")
    if protocol.get("status") != "preregistered":
        raise SelectionRefused(
            f"Population B protocol status must be 'preregistered', got {protocol.get('status')!r}"
        )
    if protocol.get("preregistered_before_run") is not True:
        raise SelectionRefused(
            "Population B protocol must record preregistered_before_run=true"
        )
    registry_sha = sha256_file(registry_path)
    if protocol.get("registry_sha256") != registry_sha:
        raise SelectionRefused(
            "Population B protocol registry_sha256 does not match the registry bytes"
        )
    reserve_doc, reserve_raw, task_list_sha = load_reserve(root)
    if protocol.get("reserve_file_sha256") != sha256_bytes(reserve_raw):
        raise SelectionRefused(
            "Population B protocol reserve_file_sha256 does not match active reserve"
        )
    if protocol.get("reserve_task_list_sha256") != task_list_sha:
        raise SelectionRefused(
            "Population B protocol reserve_task_list_sha256 does not match active reserve"
        )
    anchor = protocol.get("anchor")
    if not isinstance(anchor, dict):
        raise SelectionRefused("Population B protocol lacks an anchor object")
    ots_rel = anchor.get("ots_path")
    ots_sha = anchor.get("ots_sha256")
    if not isinstance(ots_rel, str) or not ots_rel.strip():
        raise SelectionRefused("Population B protocol anchor.ots_path missing")
    if not isinstance(ots_sha, str) or not SHA256_RE.match(ots_sha):
        raise SelectionRefused("Population B protocol anchor.ots_sha256 invalid")
    if "/proofs/" in ots_rel.replace("\\", "/") or ots_rel.endswith(".ml"):
        raise SelectionRefused("Population B protocol anchor points into a proof tree")
    ots_path = root / ots_rel
    if not ots_path.is_file():
        raise SelectionRefused(
            f"Population B protocol anchor proof does not exist: {ots_rel}"
        )
    if sha256_file(ots_path) != ots_sha:
        raise SelectionRefused(
            "Population B protocol anchor.ots_sha256 does not match the anchor file"
        )
    registry_tasks = {row["task"] for row in registry["rows"]}
    if registry_tasks != set(reserve_doc["tasks"]):
        raise SelectionRefused("registry task set does not match active reserve")
    return protocol


def select_population(
    population: str,
    root: Path = ROOT,
    registry_path: Path | None = None,
    cap: int | None = None,
    b_protocol_path: Path | None = None,
) -> dict:
    registry_file = registry_path or _resolve(root, DEFAULT_REGISTRY_REL)
    registry = verify_registry(root, registry_file)
    if population not in (ASSIGNED_A, ASSIGNED_B):
        raise SelectionRefused(f"unknown population: {population!r}")

    registry_schema = registry.get("schema")
    if population == ASSIGNED_A:
        pop = registry["populations"][ASSIGNED_A]
        max_targets = int(pop["max_targets"])
        chosen_cap = max_targets if cap is None else _check_cap(cap, max_targets)
        rows_by_task = {row["task"]: row for row in registry["rows"]}
        reserve_doc, _reserve_raw, _reserve_list_sha = load_reserve(root)
        active_reserve_tasks = set(reserve_doc["tasks"])
        ledger = load_ledger_analysis(root)
        live_spent = set(ledger["current_spent_ids_sorted"])
        restored_ids = set(ledger["voided_but_restored_ids_sorted"])
        # A spent id (including an attempt-spent id) is never reselected, and
        # only ids in the live active reserve are currently eligible. A
        # voided-but-restored id is active and eligible again until re-spent.
        registry_a_witness_eligible = [
            row["task"]
            for row in registry["rows"]
            if row["assigned_population"] == ASSIGNED_A
            and row["eligibility"]["eligible"] is True
        ]
        spent_excluded = sorted(
            task for task in registry_a_witness_eligible if task in live_spent
        )
        eligible = sorted(
            task
            for task in registry_a_witness_eligible
            if task in active_reserve_tasks and task not in live_spent
        )
        # Re-validate every eligible id through the canonical scope module.
        witness_doc = reserve_scope.load_witnesses(root / WITNESSES_REL)
        classification_doc, _raw, class_rows = load_classification(
            root, [row["task"] for row in registry["rows"]]
        )
        _ = classification_doc
        contracts_doc = None
        if registry_schema == SCHEMA_V4:
            contracts_doc, _contracts_raw = load_target_contracts_v4(root)
        for task in eligible:
            row = rows_by_task[task]
            row_for_eval = {
                "task": task,
                "arch": row["arch"],
                "query_shape_class": row["query_shape_class"],
            }
            if registry_schema == SCHEMA_V4:
                assert contracts_doc is not None
                evaluation = reserve_scope.evaluate_candidate_v4(
                    row_for_eval, witness_doc, contracts_doc, root=root
                )
            else:
                evaluation = reserve_scope.evaluate_candidate(
                    row_for_eval,
                    witness_doc,
                    root=root,
                )
            if evaluation.get("in_scope") is not True:
                raise SelectionRefused(
                    f"refusing to select {task}: {evaluation.get('reason')}"
                )
        selected = eligible[:chosen_cap]
        return {
            "population": ASSIGNED_A,
            "registry_sha256": sha256_file(registry_file),
            "cap": chosen_cap,
            "max_targets": max_targets,
            "assigned_ids_sorted": sorted(
                row["task"]
                for row in registry["rows"]
                if row["assigned_population"] == ASSIGNED_A
            ),
            "eligible_ids_sorted": eligible,
            "spent_excluded_ids_sorted": spent_excluded,
            "voided_but_restored_ids_sorted": sorted(
                task
                for task in registry_a_witness_eligible
                if task in restored_ids and task in active_reserve_tasks and task not in live_spent
            ),
            "selected_task_ids": selected,
            "spend_permitted": bool(selected),
            "spent": False,
            "spend_statement": (
                "no witness-backed eligible Population A id; select nothing and spend nothing"
                if not selected
                else f"{len(selected)} witness-backed Population A id(s) selected; no spend "
                "occurs in select mode and a preregistered run is still required"
            ),
        }

    # Population B
    pop = registry["populations"][ASSIGNED_B]
    max_targets = int(pop["max_targets"])
    chosen_cap = max_targets if cap is None else _check_cap(cap, max_targets)
    if b_protocol_path is None:
        raise SelectionRefused(
            "Population B selection refused: no separately preregistered Population B "
            "protocol supplied"
        )
    protocol_path = Path(b_protocol_path)
    if not protocol_path.is_absolute():
        protocol_path = root / protocol_path
    validate_b_protocol(protocol_path, registry_file, registry, root)

    rows_by_task = {row["task"]: row for row in registry["rows"]}
    witness_doc = reserve_scope.load_witnesses(root / WITNESSES_REL)
    _classification_doc, _raw, class_rows = load_classification(
        root, [row["task"] for row in registry["rows"]]
    )
    reserve_doc, _reserve_raw, _task_list = load_reserve(root)
    reserve_tasks = set(reserve_doc["tasks"])
    classification_tasks = set(class_rows)
    contracts_doc = None
    if registry_schema == SCHEMA_V4:
        contracts_doc, _contracts_raw = load_target_contracts_v4(root)
    ledger = load_ledger_analysis(root)
    live_spent = set(ledger["current_spent_ids_sorted"])
    restored_ids = set(ledger["voided_but_restored_ids_sorted"])
    eligible: list[str] = []
    rejections: list[str] = []
    for row in registry["rows"]:
        if row["assigned_population"] != ASSIGNED_B:
            continue
        if row["task"] in live_spent:
            rejections.append(
                f"{row['task']}: already spent or attempt-spent; never reselected"
            )
            continue
        if not row["private_dev_witness_ready"]:
            rejections.append(f"{row['task']}: {row['eligibility']['reason']}")
            continue
        if registry_schema == SCHEMA_V4:
            assert contracts_doc is not None
            v4_eval = reserve_scope.evaluate_candidate_v4(
                {
                    "task": row["task"],
                    "arch": row["arch"],
                    "query_shape_class": row["query_shape_class"],
                },
                witness_doc,
                contracts_doc,
                root=root,
            )
            class_info = {"valid_witnesses": list(v4_eval.get("valid_witnesses", []))}
        else:
            class_info = reserve_scope.evaluate_class(
                row["query_shape_class"], witness_doc, root=root
            )
        ok_any = False
        for witness in class_info.get("valid_witnesses", []):
            if not _arch_matches(witness, row["arch"]):
                continue
            ok, _reason = validate_private_dev_witness(
                witness, reserve_tasks, classification_tasks, row["task"], root
            )
            if ok:
                ok_any = True
                break
        if ok_any:
            eligible.append(row["task"])
        else:
            rejections.append(
                f"{row['task']}: no valid stored private/dev same-shape witness"
            )
    eligible.sort()
    if not eligible:
        detail = "; ".join(rejections[:3]) if rejections else "no Population B witness"
        raise SelectionRefused(
            "Population B selection refused: no valid recorded non-benchmark private/dev "
            f"same-shape witness in the registry ({detail})"
        )
    selected = eligible[:chosen_cap]
    for task in selected:
        row = rows_by_task[task]
        if row.get("spendable") is True and row["assigned_population"] == ASSIGNED_B:
            raise SelectionRefused(
                f"internal refusal: B row reported spendable in static registry: {task}"
            )
    return {
        "population": ASSIGNED_B,
        "registry_sha256": sha256_file(registry_file),
        "protocol_path": protocol_path.resolve().relative_to(root.resolve()).as_posix()
        if protocol_path.resolve().is_relative_to(root.resolve())
        else str(protocol_path),
        "protocol_sha256": sha256_file(protocol_path),
        "cap": chosen_cap,
        "max_targets": max_targets,
        "assigned_ids_sorted": sorted(
            row["task"]
            for row in registry["rows"]
            if row["assigned_population"] == ASSIGNED_B
        ),
        "eligible_ids_sorted": eligible,
        "spent_excluded_ids_sorted": sorted(
            row["task"]
            for row in registry["rows"]
            if row["assigned_population"] == ASSIGNED_B
            and row["task"] in live_spent
        ),
        "voided_but_restored_ids_sorted": sorted(
            row["task"]
            for row in registry["rows"]
            if row["assigned_population"] == ASSIGNED_B
            and row["task"] in restored_ids
            and row["task"] not in live_spent
        ),
        "selected_task_ids": selected,
        "spend_permitted": bool(selected),
        "spent": False,
        "spend_statement": (
            f"{len(selected)} private/dev-witness-backed Population B id(s) selected "
            "under the separately preregistered protocol; no spend occurs in select mode"
        ),
    }


def rederive_v4_eligibility(
    root: Path = ROOT,
    contracts_override: tuple[dict, bytes] | None = None,
    reserve_snapshot: Path | str | None = None,
    spent_snapshot: Path | str | None = None,
) -> dict:
    """Deterministically re-derive v4 eligibility excluding current spent ids.

    The report evaluates the frozen 33-id v4 contract universe, then classifies
    each id against the live (or explicitly snapshotted) active reserve and
    spent ledger.  ``v4_eligible`` means currently eligible in the active
    reserve and not current spent; structural witness matches are reported
    separately as ``v4_witness_eligible``.  ``spent_excluded`` and
    ``voided_but_restored`` distinguish excluded spent ids from an id returned
    to the active reserve by an append-only void before any later spend.
    """
    contracts_doc, contracts_raw = load_target_contracts_v4(
        root, contracts_override=contracts_override
    )
    contract_rows = {
        row.get("task"): row
        for row in contracts_doc.get("rows", [])
        if isinstance(row, dict)
    }
    live_reserve_doc, live_reserve_raw, live_task_list_sha = load_reserve(root)
    if reserve_snapshot is not None:
        snapshot_path = Path(reserve_snapshot)
        if not snapshot_path.is_absolute():
            snapshot_path = root / snapshot_path
        active_doc, active_raw, active_task_list_sha = load_reserve(
            root, snapshot_path=snapshot_path
        )
        active_label = _rel_label(root, snapshot_path)
    else:
        active_doc, active_raw, active_task_list_sha = (
            live_reserve_doc,
            live_reserve_raw,
            live_task_list_sha,
        )
        active_label = RESERVE_REL

    # Evaluation rows are tied to the frozen 33-id v4 contract universe.
    if set(active_doc["tasks"]) == set(contract_rows):
        reserve_doc, reserve_raw, task_list_sha = (
            active_doc,
            active_raw,
            active_task_list_sha,
        )
        reserve_label = active_label
    elif set(live_reserve_doc["tasks"]) == set(contract_rows):
        reserve_doc, reserve_raw, task_list_sha = (
            live_reserve_doc,
            live_reserve_raw,
            live_task_list_sha,
        )
        reserve_label = RESERVE_REL
    else:
        # After a sanctioned spend the live active reserve is smaller than the
        # frozen 33-id contract universe.  Evaluate the frozen universe from
        # the archived pre-spend reserve recorded by the v4 registry.
        v4_path = _resolve(root, DEFAULT_REGISTRY_V4_REL)
        recorded = None
        if v4_path.is_file():
            v4_doc = json.loads(v4_path.read_text(encoding="utf-8"))
            recorded = v4_doc.get("sources", {}).get("reserve", {}).get(
                "file_sha256"
            )
        found = (
            _find_archived_reserve_with_path(root, recorded)
            if isinstance(recorded, str)
            else None
        )
        if found is None:
            raise PopulationError(
                "v4 evaluation reserve does not match target contracts and no "
                "archived byte-exact pre-spend reserve was found"
            )
        reserve_doc, reserve_raw, task_list_sha, reserve_label = found
    tasks = list(reserve_doc["tasks"])

    if spent_snapshot is not None:
        spent_path = Path(spent_snapshot)
        if not spent_path.is_absolute():
            spent_path = root / spent_path
        if not spent_path.is_file():
            raise PopulationError(f"spent snapshot missing: {spent_path}")
        spent_raw = spent_path.read_bytes()
        try:
            spent_doc_override = json.loads(spent_raw.decode("utf-8"))
        except ValueError as exc:
            raise PopulationError(f"spent snapshot unreadable: {exc}") from exc
        spent_doc, spent_raw = load_spent(
            root,
            active_doc["tasks"],
            active_raw,
            active_task_list_sha,
            override=(spent_doc_override, spent_raw),
        )
        spent_label = _rel_label(root, spent_path)
    else:
        spent_doc, spent_raw = load_spent(
            root, active_doc["tasks"], active_raw, active_task_list_sha
        )
        spent_label = SPENT_REL
    ledger = analyze_spent_ledger(spent_doc)
    current_spent = set(ledger["current_spent_ids_sorted"])
    voided_restored = set(ledger["voided_but_restored_ids_sorted"])
    active_tasks = set(active_doc["tasks"])

    classification_doc, classification_raw, class_rows = load_classification(root, tasks)
    witness_path = _resolve(root, WITNESSES_REL)
    if not witness_path.is_file():
        raise PopulationError(f"witness document missing: {WITNESSES_REL}")
    witness_raw = witness_path.read_bytes()
    witness_doc = reserve_scope.load_witnesses(witness_path)
    missing = sorted(set(tasks) - set(contract_rows))
    extra = sorted(set(contract_rows) - set(tasks))
    if missing or extra:
        raise PopulationError(
            f"v4 target contracts task set mismatch: missing={missing} extra={extra}"
        )
    for task in tasks:
        if contract_rows[task].get("query_sha256") != class_rows[task].get("query_sha256"):
            raise PopulationError(f"v4 target contract query_sha256 mismatch: {task}")

    v3_path = _resolve(root, DEFAULT_REGISTRY_V3_REL)
    v3_by_task: dict[str, dict] = {}
    v3_info: dict | None = None
    if v3_path.is_file():
        v3_raw = v3_path.read_bytes()
        v3_doc = json.loads(v3_raw.decode("utf-8"))
        v3_by_task = {
            row.get("task"): row
            for row in v3_doc.get("rows", [])
            if isinstance(row, dict)
        }
        v3_info = {
            "path": DEFAULT_REGISTRY_V3_REL,
            "file_sha256": sha256_bytes(v3_raw),
            "schema": v3_doc.get("schema"),
        }

    rows: list[dict] = []
    for task in tasks:
        class_row = class_rows[task]
        arch = str(class_row["arch"])
        shape_class = str(class_row["query_shape_class"])
        contract = contract_rows[task]
        row_for_eval = {
            "task": task,
            "arch": arch,
            "query_shape_class": shape_class,
        }
        evaluation = reserve_scope.evaluate_candidate_v4(
            row_for_eval, witness_doc, contracts_doc, root=root
        )
        v3_row = v3_by_task.get(task, {})
        v3_elig = v3_row.get("eligibility", {}) if isinstance(v3_row, dict) else {}
        witness_eligible = bool(evaluation.get("in_scope") is True)
        in_active = task in active_tasks
        currently_spent = task in current_spent
        restored = task in voided_restored and not currently_spent
        eligible = witness_eligible and in_active and not currently_spent
        if witness_eligible and currently_spent:
            eligibility_state = "spent_excluded"
            eligibility_reason = (
                "excluded: currently spent (active spent ledger); "
                f"witness rule: {evaluation.get('reason')}"
            )
        elif witness_eligible and restored and in_active:
            eligibility_state = "voided_but_restored"
            eligibility_reason = (
                "eligible in active reserve: voided attempt restored this id "
                "and no later spend is current; "
                f"witness rule: {evaluation.get('reason')}"
            )
        elif eligible:
            eligibility_state = "eligible_in_active_reserve"
            eligibility_reason = str(evaluation.get("reason"))
        elif witness_eligible and not in_active:
            eligibility_state = "inactive_not_spent"
            eligibility_reason = (
                "excluded: not in the active reserve and not in current spent; "
                f"witness rule: {evaluation.get('reason')}"
            )
        else:
            eligibility_state = "ineligible"
            eligibility_reason = str(evaluation.get("reason"))
        rows.append(
            {
                "task": task,
                "arch": arch,
                "query_shape_class": shape_class,
                "query_sha256": str(class_row["query_sha256"]),
                "target_v4_supported": bool(contract.get("v4_supported")),
                "target_preconditions": contract.get("preconditions"),
                "target_modulus_class": contract.get("modulus_class"),
                "v3_assigned_population": v3_row.get("assigned_population")
                if isinstance(v3_row, dict)
                else None,
                "v3_eligible": bool(v3_elig.get("eligible") is True)
                if isinstance(v3_elig, dict)
                else False,
                "v4_witness_eligible": witness_eligible,
                "v4_eligible": eligible,
                "in_active_reserve": in_active,
                "currently_spent": currently_spent,
                "spent_excluded": witness_eligible and currently_spent,
                "voided_but_restored": restored,
                "eligibility_state": eligibility_state,
                "eligibility_reason": eligibility_reason,
                "v4_reason": str(evaluation.get("reason")),
                "v4_matching_witnesses": sorted(
                    str(w.get("task"))
                    for w in evaluation.get("valid_witnesses", [])
                    if isinstance(w, dict)
                ),
                "v4_witness_rejections": [
                    {
                        "index": item.get("index"),
                        "task": item.get("task"),
                        "reason": item.get("reason"),
                    }
                    for item in evaluation.get("invalid_witnesses", [])
                ],
            }
        )
    rows.sort(key=lambda row: row["task"])
    v3_previous = sorted(row["task"] for row in rows if row["v3_eligible"])
    witness_eligible_ids = sorted(
        row["task"] for row in rows if row["v4_witness_eligible"]
    )
    v4_eligible_ids = sorted(row["task"] for row in rows if row["v4_eligible"])
    spent_excluded_ids = sorted(row["task"] for row in rows if row["spent_excluded"])
    previous_still = sorted(set(v3_previous) & set(v4_eligible_ids))
    previous_still_witness = sorted(set(v3_previous) & set(witness_eligible_ids))
    previous_now_ineligible = sorted(set(v3_previous) - set(v4_eligible_ids))
    previous_spent_excluded = sorted(set(v3_previous) & set(spent_excluded_ids))
    return {
        "schema": "tekmerion.reserve-v4-rederivation/v2",
        "rule_version": reserve_scope.WITNESS_RULE_VERSION_V4,
        "generated_for": (
            "T11.118.6 deterministic v4 eligibility re-derivation excluding "
            "currently spent ids and distinguishing active-reserve eligibility, "
            "spent exclusion and void-restored ids"
        ),
        "generated_by": "tools/reserve_populations.py",
        "sources": {
            "reserve": {
                "path": reserve_label,
                "file_sha256": sha256_bytes(reserve_raw),
                "size": len(tasks),
                "task_list_sha256": task_list_sha,
            },
            "active_reserve": {
                "path": active_label,
                "file_sha256": sha256_bytes(active_raw),
                "size": len(active_doc["tasks"]),
                "task_list_sha256": active_task_list_sha,
            },
            "spent": {
                "path": spent_label,
                "file_sha256": sha256_bytes(spent_raw),
                "spent_count": len(spent_doc.get("spent", {})),
                "current_spent_count": len(current_spent),
                "voided_count": len(ledger["voided_ids_sorted"]),
                "voided_but_restored_count": len(voided_restored),
                "attempt_count": len(ledger["attempt_history"]),
                "active_size": spent_doc.get("active_size"),
            },
            "classification": {
                "path": CLASSIFICATION_REL,
                "file_sha256": sha256_bytes(classification_raw),
            },
            "witnesses": {
                "path": WITNESSES_REL,
                "file_sha256": sha256_bytes(witness_raw),
                "schema": witness_doc.get("schema"),
            },
            "target_contracts_v4": {
                "path": TARGET_CONTRACTS_V4_REL,
                "file_sha256": sha256_bytes(contracts_raw),
                "schema": contracts_doc.get("schema"),
                "rule_version": contracts_doc.get("rule_version"),
            },
            "v3_registry": v3_info,
        },
        "previously_v3_eligible_ids_sorted": v3_previous,
        "v4_witness_eligible_ids_sorted": witness_eligible_ids,
        "v4_eligible_ids_sorted": v4_eligible_ids,
        "eligible_in_active_reserve_ids_sorted": v4_eligible_ids,
        "spent_excluded_ids_sorted": spent_excluded_ids,
        "voided_but_restored_ids_sorted": ledger["voided_but_restored_ids_sorted"],
        "voided_history_ids_sorted": ledger["voided_ids_sorted"],
        "current_spent_ids_sorted": ledger["current_spent_ids_sorted"],
        "attempt_history": ledger["attempt_history"],
        "previously_v3_eligible_still_v4_eligible_sorted": previous_still,
        "previously_v3_eligible_still_v4_witness_eligible_sorted": previous_still_witness,
        "previously_v3_eligible_now_v4_ineligible_sorted": previous_now_ineligible,
        "previously_v3_eligible_spent_excluded_sorted": previous_spent_excluded,
        "counts": {
            "total": len(rows),
            "v4_witness_eligible": len(witness_eligible_ids),
            "v4_eligible": len(v4_eligible_ids),
            "v4_ineligible": len(rows) - len(v4_eligible_ids),
            "eligible_in_active_reserve": len(v4_eligible_ids),
            "spent_excluded": len(spent_excluded_ids),
            "voided_but_restored": len(voided_restored),
            "currently_spent_total": len(current_spent),
            "previously_v3_eligible": len(v3_previous),
            "previously_v3_eligible_still_v4_eligible": len(previous_still),
            "previously_v3_eligible_still_v4_witness_eligible": len(
                previous_still_witness
            ),
            "previously_v3_eligible_now_v4_ineligible": len(
                previous_now_ineligible
            ),
            "previously_v3_eligible_spent_excluded": len(previous_spent_excluded),
            "reserve_spent_this_operation": 0,
        },
        "spend": {
            "reserve_spent": False,
            "spent_this_operation": 0,
            "statement": (
                "v4 eligibility re-derivation is report-only; no reserve id is spent."
            ),
        },
        "rows": rows,
    }


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", default=str(ROOT), help="repository root")
    parser.add_argument(
        "--registry",
        default=None,
        help=f"registry path (default {DEFAULT_REGISTRY_REL})",
    )
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--write", action="store_true", help="write deterministic registry")
    mode.add_argument("--check", action="store_true", help="verify no drift/tamper")
    mode.add_argument(
        "--select",
        choices=[ASSIGNED_A, ASSIGNED_B],
        help="select for Population A or B (never spends)",
    )
    mode.add_argument(
        "--rederive-v4-report",
        metavar="PATH",
        help=(
            "deterministically re-derive v4 eligibility over the current witness "
            "table and write JSON to PATH ('-' prints JSON)"
        ),
    )
    parser.add_argument("--cap", type=int, default=None, help="batch cap (<= preregistered 4)")
    parser.add_argument("--b-protocol", default=None, help="Population B preregistered protocol")
    parser.add_argument(
        "--contracts-v4",
        default=None,
        help=f"v4 target contracts path (default {TARGET_CONTRACTS_V4_REL})",
    )
    parser.add_argument(
        "--reserve-snapshot",
        default=None,
        help="archived byte-exact reserve snapshot for historical v4 re-derivation",
    )
    parser.add_argument(
        "--spent-snapshot",
        default=None,
        help="archived byte-exact spent-ledger snapshot for historical v4 re-derivation",
    )
    parser.add_argument(
        "--schema-version",
        choices=["v1", "v2", "v3", "v4", "4"],
        default=None,
        help="registry schema version to write (default: infer from existing registry/path; v1 otherwise)",
    )
    args = parser.parse_args(argv)
    if args.schema_version == "4":
        args.schema_version = "v4"
    root = Path(args.root).resolve()
    if args.registry:
        registry_path = Path(args.registry)
    elif args.schema_version == "v4":
        registry_path = _resolve(root, DEFAULT_REGISTRY_V4_REL)
    elif args.schema_version == "v3":
        registry_path = _resolve(root, DEFAULT_REGISTRY_V3_REL)
    elif args.schema_version == "v2":
        registry_path = _resolve(root, DEFAULT_REGISTRY_V2_REL)
    else:
        registry_path = _resolve(root, DEFAULT_REGISTRY_REL)
    if not registry_path.is_absolute():
        registry_path = root / registry_path

    install_proof_open_guard()
    try:
        if args.rederive_v4_report is not None:
            contracts_override = None
            if args.contracts_v4:
                contracts_path = Path(args.contracts_v4)
                if not contracts_path.is_absolute():
                    contracts_path = root / contracts_path
                contracts_raw = contracts_path.read_bytes()
                contracts_override = (
                    json.loads(contracts_raw.decode("utf-8")),
                    contracts_raw,
                )
            report = rederive_v4_eligibility(
                root,
                contracts_override=contracts_override,
                reserve_snapshot=args.reserve_snapshot,
                spent_snapshot=args.spent_snapshot,
            )
            text = canonical_text(report)
            if args.rederive_v4_report == "-":
                print(text, end="")
                return 0
            out_path = Path(args.rederive_v4_report)
            if not out_path.is_absolute():
                out_path = root / out_path
            out_path.parent.mkdir(parents=True, exist_ok=True)
            out_path.write_text(text, encoding="utf-8")
            rel_out = (
                out_path.relative_to(root).as_posix()
                if out_path.is_relative_to(root)
                else str(out_path)
            )
            print(f"wrote {rel_out}")
            print(f"witnesses_sha256 {report['sources']['witnesses']['file_sha256']}")
            counts = report["counts"]
            print(
                "counts "
                f"total={counts['total']} "
                f"v4_eligible={counts['v4_eligible']} "
                f"v4_ineligible={counts['v4_ineligible']} "
                f"v4_witness_eligible={counts['v4_witness_eligible']} "
                f"eligible_in_active_reserve={counts['eligible_in_active_reserve']} "
                f"spent_excluded={counts['spent_excluded']} "
                f"voided_but_restored={counts['voided_but_restored']} "
                f"v3_eligible_previously={counts['previously_v3_eligible']} "
                f"still_v4_eligible={counts['previously_v3_eligible_still_v4_eligible']} "
                f"now_v4_ineligible={counts['previously_v3_eligible_now_v4_ineligible']} "
                f"reserve_spent_this_operation={counts['reserve_spent_this_operation']}"
            )
            for row in report["rows"]:
                if row["v3_eligible"]:
                    print(
                        f"previously_v3_eligible {row['task']} "
                        f"v4_eligible={str(row['v4_eligible']).lower()} "
                        f"state={row['eligibility_state']} "
                        f"reason={row['eligibility_reason']}"
                    )
            return 0
        if args.write:
            existing = None
            if registry_path.is_file():
                try:
                    existing = json.loads(registry_path.read_text(encoding="utf-8"))
                except ValueError as exc:
                    raise PopulationError(f"existing registry unreadable: {exc}") from exc
            requested = args.schema_version
            if requested is None:
                if existing is not None:
                    if existing.get("schema") == SCHEMA_V4:
                        requested = "v4"
                    elif existing.get("schema") == SCHEMA_V3:
                        requested = "v3"
                    elif existing.get("schema") == SCHEMA_V2:
                        requested = "v2"
                    elif existing.get("schema") == SCHEMA:
                        requested = "v1"
                    else:
                        raise PopulationError(
                            f"existing registry has unknown schema: {existing.get('schema')!r}"
                        )
                elif registry_path.name.endswith("-v4.json"):
                    requested = "v4"
                elif registry_path.name.endswith("-v3.json"):
                    requested = "v3"
                elif registry_path.name.endswith("-v2.json"):
                    requested = "v2"
                else:
                    requested = "v1"
            if existing is not None:
                existing_schema = existing.get("schema")
                expected_schema = {
                    "v1": SCHEMA,
                    "v2": SCHEMA_V2,
                    "v3": SCHEMA_V3,
                    "v4": SCHEMA_V4,
                }[requested]
                if existing_schema != expected_schema:
                    raise PopulationError(
                        f"refusing to rewrite a frozen {existing_schema!r} registry as {requested}; use a new versioned registry path"
                    )
            contracts_override = None
            if args.contracts_v4:
                contracts_path = Path(args.contracts_v4)
                if not contracts_path.is_absolute():
                    contracts_path = root / contracts_path
                contracts_raw = contracts_path.read_bytes()
                contracts_override = (
                    json.loads(contracts_raw.decode("utf-8")),
                    contracts_raw,
                )
            if requested == "v4":
                doc = build_registry_v4(
                    root, existing=existing, contracts_override=contracts_override
                )
            elif requested == "v3":
                doc = build_registry_v3(root, existing=existing)
            elif requested == "v2":
                doc = build_registry_v2(root, existing=existing)
            else:
                doc = build_registry(root, existing=existing)
            text = canonical_text(doc)
            registry_path.parent.mkdir(parents=True, exist_ok=True)
            registry_path.write_text(text, encoding="utf-8")
            print(f"wrote {registry_path.relative_to(root).as_posix() if registry_path.is_relative_to(root) else registry_path}")
            print(f"registry_sha256 {sha256_bytes(text.encode('utf-8'))}")
            print(
                "counts "
                f"total={doc['counts']['total']} "
                f"assigned_A={doc['counts']['assigned_A']} "
                f"assigned_B={doc['counts']['assigned_B']} "
                f"eligible_A={doc['counts']['eligible_A']} "
                f"eligible_B={doc['counts']['eligible_B']} "
                f"spendable_total={doc['counts']['spendable_total']} "
                f"reserve_spent_this_operation={doc['counts']['reserve_spent_this_operation']}"
            )
            for name in sorted(doc["partition"]["counts"]):
                if name in ("A", "B"):
                    print(f"population {name} count={doc['partition']['counts'][name]}")
            print("spend_permitted false")
            return 0
        if args.check:
            doc = verify_registry(root, registry_path)
            if doc.get("schema") in (SCHEMA_V2, SCHEMA_V3, SCHEMA_V4):
                print(f"schema {doc.get('schema')}")
            print(
                "check: OK "
                f"total={doc['counts']['total']} "
                f"assigned_A={doc['counts']['assigned_A']} "
                f"assigned_B={doc['counts']['assigned_B']} "
                f"eligible_A={doc['counts']['eligible_A']} "
                f"eligible_B={doc['counts']['eligible_B']} "
                f"spendable_total={doc['counts']['spendable_total']} "
                "reserve_spent_this_operation=0"
            )
            return 0
        if args.select:
            result = select_population(
                args.select,
                root=root,
                registry_path=registry_path,
                cap=args.cap,
                b_protocol_path=Path(args.b_protocol) if args.b_protocol else None,
            )
            print(f"population {result['population']}")
            print(f"registry_sha256 {result['registry_sha256']}")
            print(f"cap {result['cap']} max_targets {result['max_targets']}")
            print(f"assigned_ids_sorted {','.join(result['assigned_ids_sorted'])}")
            print(f"eligible_ids_sorted {','.join(result['eligible_ids_sorted'])}")
            print(f"selected_task_ids {','.join(result['selected_task_ids'])}")
            print(f"spend_permitted {str(result['spend_permitted']).lower()}")
            print(f"spended {str(result['spent']).lower()}")
            print(f"spend_statement {result['spend_statement']}")
            return 0
        # default: summary
        doc = verify_registry(root, registry_path)
        print(canonical_text(doc), end="")
        return 0
    except SelectionRefused as exc:
        print(f"selection refused: {exc}", file=sys.stderr)
        return 2
    except PopulationError as exc:
        print(f"reserve_populations: {exc}", file=sys.stderr)
        return 1
    finally:
        global _PROOF_GUARD_DEPTH
        if _PROOF_GUARD_DEPTH > 0:
            _PROOF_GUARD_DEPTH -= 1


if __name__ == "__main__":
    raise SystemExit(main())
