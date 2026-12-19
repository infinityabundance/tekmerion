#!/usr/bin/env python3
"""Coverage frontier, capability dependency graph and leverage scheduling (T11.116.25).

This is a deterministic planning/diagnostic artefact.  It reads ONLY committed
public metadata listed in ``INPUT_FILES`` (the coverage ledger, the declared
mapping in ``tools/coverage_lattice.py``, public refusal classifications,
sealed-reserve population metadata and evidence metadata).  It never opens any
human-proof path (``.bench/s2n-bignum/*/proofs``, ``.bench/ml_files``,
``.bench/toplevel-thms/*.ml`` or any ``.ml`` file), never invokes an emitter,
checker or kernel, and makes no coverage, reserve, admission, kernel or
soundness claim.

Outputs (deterministic; no timestamps, sorted keys/rows):
  * ``research/axis-a/coverage-frontier.json``
  * ``research/axis-a/coverage-frontier.md``
  * ``research/axis-a/capability-dependency-graph.json``

Usage:
  python3 tools/coverage_frontier.py
  python3 tools/coverage_frontier.py --check
  python3 tools/coverage_frontier.py --root DIR --out-json PATH --out-md PATH --out-graph PATH
"""

from __future__ import annotations

import argparse
import collections
import csv
import hashlib
import importlib.util
import json
import os
import re
import sys
from decimal import Decimal, ROUND_HALF_UP
from fractions import Fraction
from pathlib import Path

ROOT_DEFAULT = Path(__file__).resolve().parent.parent

SCHEMA = "tekmerion.coverage-frontier/v1"
GRAPH_SCHEMA = "tekmerion.capability-dependency-graph/v1"
TASK = "T11.116.25"
LABEL = "public_metadata_capability_frontier"
GRAPH_LABEL = "declared_heuristic_capability_dependency_graph"

DEFAULT_JSON = Path("research/axis-a/coverage-frontier.json")
DEFAULT_MD = Path("research/axis-a/coverage-frontier.md")
DEFAULT_GRAPH = Path("research/axis-a/capability-dependency-graph.json")

COVERAGE_REL = Path("research/axis-a/coverage.csv")
SUMMARY_REL = Path("research/axis-a/coverage-summary.json")
EMISSION_REL = Path("research/axis-a/current-emission.csv")
LATTICE_TOOL_REL = Path("tools/coverage_lattice.py")
PROOF_LOG_REL = Path("research/axis-a/proof-consultations.jsonl")

# ---------------------------------------------------------------------------
# Declared capability vocabulary.  Names and order are fixed and reviewable.
# ``heuristic_cost`` is a relative effort unit chosen by the author; it is not
# a measurement, clock estimate or session count.
# ---------------------------------------------------------------------------
CAPABILITIES = {
    "semantic_decoding": {
        "order": 1,
        "heuristic_cost": 2,
        "description": "Parse the public statement / machine semantics and identify the operation, memory/ABI shape and postcondition structure.",
    },
    "arithmetic_recognition": {
        "order": 2,
        "heuristic_cost": 5,
        "description": "Recover the arithmetic structure (product lattice, Montgomery/curve/NTT recurrence, lane layout) from decoded semantics.",
    },
    "relationship_discovery": {
        "order": 3,
        "heuristic_cost": 4,
        "description": "Derive missing algebraic/arithmetic relationships (carry/borrow conservation, zero-carry, cancellation, quotient/correction relations) from machine semantics.",
    },
    "bound_derivation": {
        "order": 4,
        "heuristic_cost": 3,
        "description": "Derive limb, range, overflow, canonicality, padding and guard bounds.",
    },
    "modular_reduction": {
        "order": 5,
        "heuristic_cost": 4,
        "description": "Derive and certify reduction modulo a fixed or variable modulus (Montgomery, pseudo-Mersenne, Smith/quotient reduction).",
    },
    "invariant_synthesis": {
        "order": 6,
        "heuristic_cost": 5,
        "description": "Synthesize inductive loop/recursive/scalar-multiplication or iterative-inverse invariants and termination/ranking facts.",
    },
    "certificate_construction": {
        "order": 7,
        "heuristic_cost": 4,
        "description": "Construct the kernel-checkable certificate/constructor or existential witness (quotient, inverse, square root, linear residual).",
    },
    "kernel_closure": {
        "order": 8,
        "heuristic_cost": 2,
        "description": "Close the constructed proof through the kernel/HOL checker and record the checked verdict.",
    },
    "evidence_admission": {
        "order": 9,
        "heuristic_cost": 2,
        "description": "Complete canonical evidence records, dependency/artifact/statement binding and admission boundaries.",
    },
}
CAPABILITY_ORDER = sorted(CAPABILITIES, key=lambda name: CAPABILITIES[name]["order"])

# Declared prerequisites.  These are a reviewable hypothesis, not measured
# causal dependencies and not an empirical graph.
CAPABILITY_PREREQUISITES = {
    "semantic_decoding": [],
    "arithmetic_recognition": ["semantic_decoding"],
    "relationship_discovery": ["arithmetic_recognition"],
    "bound_derivation": ["arithmetic_recognition"],
    "modular_reduction": ["relationship_discovery", "bound_derivation"],
    "invariant_synthesis": ["relationship_discovery", "bound_derivation"],
    "certificate_construction": ["modular_reduction", "bound_derivation"],
    "kernel_closure": ["certificate_construction"],
    "evidence_admission": ["kernel_closure"],
}

# Mapping from the existing tools/coverage_lattice.py twelve-capability
# vocabulary to this frontier vocabulary.  Every legacy capability is mapped;
# unknown legacy capabilities are refused rather than guessed.
LEGACY_TO_FRONTIER = {
    "carry-conservation": "relationship_discovery",
    "operand-exhaustion": "invariant_synthesis",
    "padding": "bound_derivation",
    "product-channel": "arithmetic_recognition",
    "positional-weight": "arithmetic_recognition",
    "nested-induction": "invariant_synthesis",
    "modular-reduction": "modular_reduction",
    "quotient-witness": "certificate_construction",
    "lane-semantics": "arithmetic_recognition",
    "abi-region": "semantic_decoding",
    "relational": "semantic_decoding",
    "range": "bound_derivation",
}

# Heuristic leverage model, clearly labelled.  None of these is calibrated.
HEURISTIC_MODEL = {
    "formula": "leverage(c) = sum_{t in blocked(c)} w_t * DeltaP_t(c) / estimated_cost(c)",
    "target_weight": {
        "symbol": "w_t",
        "label": "heuristic_uniform_not_measured",
        "value": 1.0,
        "rationale": "Uniform target weight. No target value is estimated from protected membership, reserve shape class or benchmark outcome.",
    },
    "probability_delta": {
        "symbol": "DeltaP_t(c)",
        "label": "heuristic_equal_share_not_measured",
        "definition": "1 / |missing_capabilities(t)| when c is in missing_capabilities(t), else 0",
        "rationale": "Equal-share placeholder for the share of an obligation attributed to one of its missing capabilities; it is not a measured success probability or guarantee.",
    },
    "estimated_cost": {
        "label": "heuristic_relative_cost_not_measured",
        "unit": "relative_effort_units",
        "values": {name: CAPABILITIES[name]["heuristic_cost"] for name in CAPABILITY_ORDER},
        "rationale": "Authored relative cost units; not seconds, sessions, memory or a measurement.",
    },
}

REFUSAL_JSON_SOURCES = [
    (Path("research/sealed/population2/sealed-refusals-xcii546.json"), 100),
    (Path("research/sealed/population2/sealed-refusals-jail2.json"), 90),
    (Path("research/sealed/population2/sealed-refusals-xcii534.json"), 89),
    (Path("research/sealed/population2/sealed-refusals-sealedguard2.json"), 80),
    (Path("research/axis-a/sealed-refusals.json"), 70),
    (Path("research/sealed/population2/sealed-refusals-sealedguard.json"), 60),
]
REFUSAL_CSV_SOURCES = [
    (Path("research/sealed/population3/sealed-results.csv"), 95),
    (Path("research/sealed/reserve1/sealed-results.csv"), 85),
]
RESERVE3_RESULT_REL = Path("research/sealed/reserve3/run-result.json")

POPULATION_FILES = [
    Path("research/axis-a/sealed-reserve.json"),
    Path("research/axis-a/sealed-reserve-spent.json"),
    Path("research/sealed/reserve-populations.json"),
    Path("research/sealed/reserve-populations-v2.json"),
    Path("research/sealed/reserve-populations-v3.json"),
    Path("research/sealed/reserve-populations-v4.json"),
    Path("research/sealed/reserve-populations-v4-eligibility.json"),
    Path("research/sealed/reserve-populations-v4-eligibility-v2.json"),
    Path("research/experiments/xcii678/reserve-classification.json"),
    Path("research/axis-a/reserve-target-contracts-v4.json"),
    Path("research/axis-a/construction-exposure.json"),
    Path("research/axis-a/disclosed-development-allowlist.json"),
    Path("research/axis-a/evidence-refusals.csv"),
    Path("research/axis-a/evidence-record-completeness.json"),
    Path("research/sealed/reserve2/sealed-results.csv"),
    RESERVE3_RESULT_REL,
]

INPUT_FILES = (
    [COVERAGE_REL, SUMMARY_REL, EMISSION_REL, LATTICE_TOOL_REL, PROOF_LOG_REL]
    + [path for path, _ in REFUSAL_JSON_SOURCES]
    + [path for path, _ in REFUSAL_CSV_SOURCES]
    + POPULATION_FILES
)

FORBIDDEN_PROOF_MARKERS = (
    "/proofs/",
    "/.bench/s2n-bignum/",
    "/.bench/ml_files/",
    "/.bench/toplevel-thms/",
)

_DECIMAL_QUANTUM = Decimal("0.000001")


class FrontierError(Exception):
    """A clean, expected refusal to build the frontier."""


def _sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def _sha256_file(path: Path) -> str:
    return _sha256_bytes(path.read_bytes())


def install_proof_open_guard() -> dict:
    """Fail closed if anything opens a human-proof or forbidden path."""
    violations: list[str] = []

    def hook(event: str, args: tuple) -> None:
        if event != "open":
            return
        path = args[0]
        if not isinstance(path, (str, bytes, os.PathLike)):
            return
        text = path.decode("utf-8", "replace") if isinstance(path, bytes) else str(path)
        normalized = text.replace("\\", "/")
        if normalized.endswith(".ml") or any(m in normalized for m in FORBIDDEN_PROOF_MARKERS):
            violations.append(normalized)
            raise PermissionError(f"coverage_frontier: forbidden proof path open: {text}")

    sys.addaudithook(hook)
    return {"violations": violations, "human_proof_files_opened": 0}


def _require_file(path: Path) -> None:
    if not path.is_file():
        raise FrontierError(f"missing input file: {path}")


def _read_json(path: Path):
    _require_file(path)
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except ValueError as exc:
        raise FrontierError(f"invalid JSON in {path}: {exc}") from exc


def _read_csv(path: Path) -> list[dict[str, str]]:
    _require_file(path)
    with path.open("r", encoding="utf-8", newline="") as handle:
        return list(csv.DictReader(handle))


def _load_lattice_module(root: Path):
    candidate = root / LATTICE_TOOL_REL
    if not candidate.is_file():
        candidate = Path(__file__).resolve().parent / "coverage_lattice.py"
    _require_file(candidate)
    spec = importlib.util.spec_from_file_location("coverage_lattice_for_frontier", candidate)
    if spec is None or spec.loader is None:
        raise FrontierError(f"cannot load {candidate}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module, candidate


def _q6(value: Fraction | Decimal | float | int) -> float:
    if isinstance(value, Fraction):
        decimal = Decimal(value.numerator) / Decimal(value.denominator)
    elif isinstance(value, float):
        decimal = Decimal(str(value))
    else:
        decimal = Decimal(value)
    return float(decimal.quantize(_DECIMAL_QUANTUM, rounding=ROUND_HALF_UP))


def _reason_class(reason: str) -> str:
    text = reason.lower()
    checks = [
        ("not a bignum", "operation_not_registered"),
        ("unrecognised postcondition equality shape", "unrecognised_postcondition_shape"),
        ("cannot find nonoverlapping shape in query", "query_shape_not_found"),
        ("unknown-operation placeholder", "unknown_operation_placeholder"),
        ("cannot derive", "family_not_derived"),
        ("returns at offset", "epilogue_mismatch"),
        ("whole-body statement", "statement_shape"),
        ("does not start with a universal quantifier", "query_form"),
        ("no constructor is registered", "no_constructor_registered"),
        ("no structural close is registered", "no_structural_close_registered"),
        ("sealed id is not in the declared format", "sealed_id_format"),
        ("does not match", "shape_mismatch"),
    ]
    for needle, label in checks:
        if needle in text:
            return label
    return "other"


def _infer_stage(reason: str) -> str:
    text = reason.lower()
    if "refused at close" in text or "no structural close" in text or "no constructor is registered" in text:
        return "close"
    if (
        "refused by structure" in text
        or "unrecognised postcondition equality shape" in text
        or "cannot find nonoverlapping shape in query" in text
        or "unknown-operation placeholder" in text
        or "cannot derive" in text
        or "returns at offset" in text
        or "whole-body statement" in text
    ):
        return "structure"
    if "universal quantifier" in text:
        return "parse"
    if "not a bignum" in text:
        return "registry"
    if "sealed id is not in the declared format" in text:
        return "unknown"
    return "unknown"


def _overlay_caps_for_refusal(stage: str, reason: str) -> list[str]:
    text = reason.lower()
    caps: set[str] = set()
    if stage == "close":
        caps.add("certificate_construction")
        if any(
            token in text
            for token in (
                "montgomery reduction",
                "montgomery inverse",
                "modular inverse",
                "square-root",
                "square root",
                "negated modular inverse",
                "pow_mod",
                "word_mod",
            )
        ):
            caps.add("modular_reduction")
        if any(token in text for token in ("inverse", "pow_mod", "scalar", "group_pow", "group_mul")):
            caps.add("invariant_synthesis")
        if any(token in text for token in ("edwards", "group-law", "group law")):
            caps.add("arithmetic_recognition")
        if "decode" in text or "encode" in text:
            caps.add("semantic_decoding")
        if "decode" in text or "range" in text:
            caps.add("bound_derivation")
    elif stage == "registry":
        caps.add("arithmetic_recognition")
    elif stage == "structure":
        if any(
            token in text
            for token in (
                "unknown-operation",
                "kmul",
                "montredc",
            )
        ):
            caps.add("arithmetic_recognition")
        if any(
            token in text
            for token in (
                "cannot derive",
                "unrecognised postcondition",
                "cannot find nonoverlapping",
                "whole-body statement",
                "universal quantifier",
            )
        ):
            caps.add("semantic_decoding")
        if "no arm constructor" in text or "no constructor" in text:
            caps.add("certificate_construction")
        if not caps:
            caps.add("semantic_decoding")
    elif stage == "parse":
        caps.add("semantic_decoding")
    elif stage == "emit":
        caps.add("arithmetic_recognition")
    else:
        caps.add("semantic_decoding")
    return sorted(caps, key=CAPABILITY_ORDER.index)


def load_refusal_overlay(root: Path) -> tuple[dict[str, dict], dict]:
    """Build a deterministic per-task refusal overlay from committed metadata."""
    candidates: dict[str, list[tuple[int, dict]]] = collections.defaultdict(list)
    source_records: list[dict] = []

    for rel, priority in REFUSAL_JSON_SOURCES:
        path = root / rel
        doc = _read_json(path)
        tasks = doc.get("tasks", [])
        source_records.append(
            {
                "path": rel.as_posix(),
                "sha256": _sha256_file(path),
                "rows": len(tasks),
                "kind": "refusal_json_census",
            }
        )
        for row in tasks:
            task = row.get("task")
            if not task:
                continue
            stage = str(row.get("stage", "unknown"))
            reason = str(row.get("reason", ""))
            candidates[task].append(
                (
                    priority,
                    {
                        "stage": stage,
                        "reason_class": _reason_class(reason),
                        "caps": _overlay_caps_for_refusal(stage, reason),
                        "source": rel.as_posix(),
                        "stage_inferred": False,
                    },
                )
            )

    for rel, priority in REFUSAL_CSV_SOURCES:
        path = root / rel
        rows = _read_csv(path)
        source_records.append(
            {
                "path": rel.as_posix(),
                "sha256": _sha256_file(path),
                "rows": len(rows),
                "kind": "sealed_results_csv",
            }
        )
        for row in rows:
            task = row.get("task")
            detail = row.get("detail") or ""
            observed = row.get("observed_outcome") or ""
            if not task or observed != "refused" or not detail:
                continue
            if "cap.sh:" in detail and "rc=" in detail:
                continue
            stage = _infer_stage(detail)
            candidates[task].append(
                (
                    priority,
                    {
                        "stage": stage,
                        "reason_class": _reason_class(detail),
                        "caps": _overlay_caps_for_refusal(stage, detail),
                        "source": rel.as_posix(),
                        "stage_inferred": True,
                    },
                )
            )

    reserve3_path = root / RESERVE3_RESULT_REL
    doc = _read_json(reserve3_path)
    emission = doc.get("emission") or {}
    refusal_line = emission.get("refusal_line")
    task = doc.get("task")
    source_records.append(
        {
            "path": RESERVE3_RESULT_REL.as_posix(),
            "sha256": _sha256_file(reserve3_path),
            "rows": 1 if task else 0,
            "kind": "reserve_run_result",
        }
    )
    if task and refusal_line and doc.get("outcome_class") == "refused":
        stage = _infer_stage(str(refusal_line))
        candidates[task].append(
            (
                98,
                {
                    "stage": stage,
                    "reason_class": _reason_class(str(refusal_line)),
                    "caps": _overlay_caps_for_refusal(stage, str(refusal_line)),
                    "source": RESERVE3_RESULT_REL.as_posix(),
                    "stage_inferred": True,
                },
            )
        )

    overlay: dict[str, dict] = {}
    for task in sorted(candidates):
        ranked = sorted(candidates[task], key=lambda item: (-item[0], item[1]["source"]))
        chosen = ranked[0][1]
        overlay[task] = {
            "stage": chosen["stage"],
            "reason_class": chosen["reason_class"],
            "caps": chosen["caps"],
            "source": chosen["source"],
            "stage_inferred": chosen["stage_inferred"],
        }
    return overlay, {"sources": source_records}


def _load_coverage(root: Path):
    rows = _read_csv(root / COVERAGE_REL)
    summary = _read_json(root / SUMMARY_REL)
    emission_rows = _read_csv(root / EMISSION_REL)

    status_counts = collections.Counter(row["status"] for row in rows)
    unsupported = [row for row in rows if row["status"] == "unsupported"]
    accepted = [row for row in rows if row["status"] == "official_accepted"]

    def require(condition: bool, message: str) -> None:
        if not condition:
            raise FrontierError(message)

    require(len(rows) == summary.get("total"), "coverage-summary.json total disagrees with coverage.csv")
    require(
        status_counts.get("official_accepted", 0) == summary.get("official_accepted"),
        "coverage-summary.json official_accepted disagrees with coverage.csv",
    )
    require(
        status_counts.get("unsupported", 0) == summary.get("unsupported"),
        "coverage-summary.json unsupported disagrees with coverage.csv",
    )
    for arch in sorted({row["arch"] for row in rows}):
        arch_rows = [row for row in rows if row["arch"] == arch]
        arch_accepted = sum(1 for row in arch_rows if row["status"] == "official_accepted")
        arch_unsupported = sum(1 for row in arch_rows if row["status"] == "unsupported")
        entry = (summary.get("by_arch") or {}).get(arch) or {}
        require(entry.get("accepted") == arch_accepted, f"coverage-summary.json by_arch.{arch}.accepted disagrees")
        require(entry.get("unsupported") == arch_unsupported, f"coverage-summary.json by_arch.{arch}.unsupported disagrees")
    emission_tasks = {row["task"] for row in emission_rows}
    accepted_tasks = {row["task"] for row in accepted}
    require(len(emission_rows) == len(accepted), "current-emission.csv row count disagrees with accepted rows")
    require(emission_tasks == accepted_tasks, "current-emission.csv task set disagrees with accepted rows")
    return rows, unsupported, accepted, summary, emission_rows


def _load_population_metadata(root: Path) -> dict:
    """Aggregate public reserve/evidence metadata without per-target hints."""
    metadata: dict[str, dict] = {}
    for rel in POPULATION_FILES:
        path = root / rel
        _require_file(path)
        if rel.suffix == ".json":
            doc = _read_json(path)
        else:
            doc = _read_csv(path)
        metadata[rel.as_posix()] = {
            "sha256": _sha256_file(path),
            "kind": rel.suffix.lstrip("."),
        }
        if rel == Path("research/axis-a/sealed-reserve.json"):
            tasks = doc.get("tasks", [])
            metadata[rel.as_posix()]["summary"] = {
                "declared_size": doc.get("size"),
                "task_count": len(tasks),
                "schema": doc.get("schema"),
                "generated_for": doc.get("generated_for"),
            }
        elif rel == Path("research/axis-a/sealed-reserve-spent.json"):
            spent = doc.get("spent") or {}
            metadata[rel.as_posix()]["summary"] = {
                "active_size": doc.get("active_size"),
                "original_size": doc.get("original_size"),
                "spent_count": len(spent) if isinstance(spent, dict) else doc.get("spent_count"),
            }
        elif rel.name.startswith("reserve-populations") and rel.suffix == ".json":
            rows = doc.get("rows") or []
            summary = {
                "schema": doc.get("schema"),
                "generated_for": doc.get("generated_for"),
                "counts": doc.get("counts"),
            }
            if rows:
                summary["assigned_population_counts"] = dict(
                    sorted(collections.Counter(str(r.get("assigned_population", "")) for r in rows).items())
                )
                summary["query_shape_class_counts"] = dict(
                    sorted(collections.Counter(str(r.get("query_shape_class", "")) for r in rows).items())
                )
            if "v4_eligible_ids_sorted" in doc:
                summary["v4_eligible_count"] = len(doc.get("v4_eligible_ids_sorted") or [])
            if "v4_eligible" in doc.get("counts", {}):
                summary["v4_eligible_count"] = doc["counts"]["v4_eligible"]
            metadata[rel.as_posix()]["summary"] = summary
        elif rel == Path("research/experiments/xcii678/reserve-classification.json"):
            metadata[rel.as_posix()]["summary"] = {
                "schema": doc.get("schema"),
                "generated_for": doc.get("generated_for"),
                "counts": doc.get("counts"),
                "classes": doc.get("classes"),
            }
        elif rel == Path("research/axis-a/reserve-target-contracts-v4.json"):
            metadata[rel.as_posix()]["summary"] = {
                "schema": doc.get("schema"),
                "generated_for": doc.get("generated_for"),
                "counts": doc.get("counts"),
            }
        elif rel == Path("research/axis-a/construction-exposure.json"):
            metadata[rel.as_posix()]["summary"] = {
                "schema": doc.get("schema"),
                "summary": doc.get("summary"),
                "ruling": doc.get("ruling"),
            }
        elif rel == Path("research/axis-a/disclosed-development-allowlist.json"):
            spent = doc.get("spent") or {}
            metadata[rel.as_posix()]["summary"] = {
                "spent_count": len(spent) if isinstance(spent, dict) else None,
            }
        elif rel == Path("research/axis-a/evidence-refusals.csv"):
            rows = doc
            metadata[rel.as_posix()]["summary"] = {
                "rows": len(rows),
                "class_counts": dict(sorted(collections.Counter(r.get("class", "") for r in rows).items())),
                "disposition_counts": dict(sorted(collections.Counter(r.get("disposition", "") for r in rows).items())),
            }
        elif rel == Path("research/axis-a/evidence-record-completeness.json"):
            metadata[rel.as_posix()]["summary"] = {
                "schema": doc.get("schema"),
                "summary": doc.get("summary"),
            }
        elif rel == Path("research/sealed/reserve2/sealed-results.csv"):
            rows = doc
            metadata[rel.as_posix()]["summary"] = {
                "rows": len(rows),
                "outcome_counts": dict(sorted(collections.Counter(r.get("observed_outcome", "") for r in rows).items())),
            }
        elif rel == RESERVE3_RESULT_REL:
            metadata[rel.as_posix()]["summary"] = {
                "task": doc.get("task"),
                "outcome_class": doc.get("outcome_class"),
                "admission": doc.get("admission"),
                "coverage_claim": doc.get("coverage_claim"),
                "kernel_verdict": doc.get("kernel_verdict"),
                "proof_exposure_log_lines": doc.get("proof_exposure_log_lines"),
            }
    return metadata


def _auxiliary_blockers(population_metadata: dict) -> dict:
    evidence_refusals = population_metadata["research/axis-a/evidence-refusals.csv"]["summary"]
    completeness = population_metadata["research/axis-a/evidence-record-completeness.json"]["summary"]["summary"]
    gaps = completeness.get("gap_counts_by_component", {})
    component_to_cap = {
        "certificate": "certificate_construction",
        "kernel": "kernel_closure",
    }
    aux_caps: collections.Counter[str] = collections.Counter()
    aux_caps["evidence_admission"] += evidence_refusals.get("rows", 0)
    for component, count in gaps.items():
        cap = component_to_cap.get(component, "evidence_admission")
        aux_caps[cap] += count
    return {
        "label": "auxiliary_public_evidence_blockers_not_unsupported_ledger",
        "evidence_refusals": {
            "rows": evidence_refusals.get("rows", 0),
            "class_counts": evidence_refusals.get("class_counts", {}),
            "disposition_counts": evidence_refusals.get("disposition_counts", {}),
            "mapped_capability": "evidence_admission",
        },
        "evidence_record_completeness": {
            "rows": completeness.get("rows"),
            "gap_rows": completeness.get("gap_rows"),
            "gaps": completeness.get("gaps"),
            "gap_counts_by_component": gaps,
            "component_to_capability": {
                component: component_to_cap.get(component, "evidence_admission")
                for component in sorted(gaps)
            },
        },
        "auxiliary_blockers_by_capability": {
            cap: aux_caps.get(cap, 0) for cap in CAPABILITY_ORDER
        },
    }


def build_report(root: Path) -> tuple[dict, dict, dict]:
    proof_guard = install_proof_open_guard()
    missing_inputs = [rel.as_posix() for rel in INPUT_FILES if not (root / rel).is_file()]
    if missing_inputs:
        raise FrontierError("missing input files: " + ", ".join(missing_inputs))

    lattice_module, lattice_path = _load_lattice_module(root)
    rows, unsupported, accepted, summary, emission_rows = _load_coverage(root)
    overlay, overlay_meta = load_refusal_overlay(root)
    population_metadata = _load_population_metadata(root)
    auxiliary = _auxiliary_blockers(population_metadata)

    input_digests = {}
    for rel in INPUT_FILES:
        path = root / rel
        input_digests[rel.as_posix()] = {
            "sha256": _sha256_file(path),
            "bytes": path.stat().st_size,
        }
    input_digests[LATTICE_TOOL_REL.as_posix()] = {
        "sha256": _sha256_file(lattice_path),
        "bytes": lattice_path.stat().st_size,
    }

    obligations: list[dict] = []
    capability_tasks: dict[str, list[str]] = {cap: [] for cap in CAPABILITY_ORDER}
    capability_by_arch: dict[str, collections.Counter[str]] = {
        cap: collections.Counter() for cap in CAPABILITY_ORDER
    }
    capability_by_family: dict[str, collections.Counter[str]] = {
        cap: collections.Counter() for cap in CAPABILITY_ORDER
    }
    capability_by_op: dict[str, collections.Counter[str]] = {
        cap: collections.Counter() for cap in CAPABILITY_ORDER
    }
    family_counts: dict[str, dict] = {}
    arch_counts = collections.Counter()
    refusal_overlay_stage_counts = collections.Counter()
    refusal_overlay_rows = 0

    for row in sorted(unsupported, key=lambda r: r["task"]):
        task = row["task"]
        arch = row["arch"]
        op = row["op"]
        family = row["family"]
        legacy_caps = set(lattice_module.capabilities_for(op, family))
        unknown_legacy = legacy_caps - set(LEGACY_TO_FRONTIER)
        if unknown_legacy:
            raise FrontierError(f"{task}: unmapped legacy capability {sorted(unknown_legacy)}")
        if not legacy_caps:
            raise FrontierError(f"{task}: empty legacy capability set")
        derived = sorted(
            {LEGACY_TO_FRONTIER[cap] for cap in legacy_caps}, key=CAPABILITY_ORDER.index
        )
        overlay_entry = overlay.get(task)
        if overlay_entry is not None:
            overlay_caps = overlay_entry["caps"]
            refusal_overlay_rows += 1
            refusal_overlay_stage_counts[overlay_entry["stage"]] += 1
        else:
            overlay_caps = []
        combined = sorted(set(derived) | set(overlay_caps), key=CAPABILITY_ORDER.index)
        if not combined:
            raise FrontierError(f"{task}: no missing capability classified")
        unknown_frontier = set(combined) - set(CAPABILITIES)
        if unknown_frontier:
            raise FrontierError(f"{task}: unknown frontier capability {sorted(unknown_frontier)}")
        share = Fraction(1, len(combined))
        for cap in combined:
            capability_tasks[cap].append(task)
            capability_by_arch[cap][arch] += 1
            capability_by_family[cap][family or "(unassigned)"] += 1
            capability_by_op[cap][op] += 1
        arch_counts[arch] += 1
        family_key = family or "(unassigned)"
        family_entry = family_counts.setdefault(
            family_key,
            {
                "obligations": 0,
                "by_arch": collections.Counter(),
                "by_capability": collections.Counter(),
            },
        )
        family_entry["obligations"] += 1
        family_entry["by_arch"][arch] += 1
        for cap in combined:
            family_entry["by_capability"][cap] += 1
        obligations.append(
            {
                "task": task,
                "arch": arch,
                "op": op,
                "family": family,
                "missing_capabilities": combined,
                "derived_capabilities": derived,
                "refusal_overlay": (
                    {
                        "stage": overlay_entry["stage"],
                        "reason_class": overlay_entry["reason_class"],
                        "capabilities": overlay_caps,
                        "source": overlay_entry["source"],
                    }
                    if overlay_entry is not None
                    else None
                ),
                "heuristic_probability_share": _q6(share),
            }
        )

    # Validate edge consistency and duplicates.
    if len({row["task"] for row in obligations}) != len(obligations):
        raise FrontierError("duplicate obligation task id in frontier")

    # Leverage ranking (exact Fraction arithmetic, deterministic tie-break).
    transitive_dependents: dict[str, set[str]] = {cap: set() for cap in CAPABILITY_ORDER}
    for dependent, prereqs in CAPABILITY_PREREQUISITES.items():
        for prereq in prereqs:
            if prereq not in CAPABILITIES:
                raise FrontierError(f"unknown prerequisite {prereq!r}")
            transitive_dependents[prereq].add(dependent)
    # Close transitively.
    changed = True
    while changed:
        changed = False
        for cap in CAPABILITY_ORDER:
            current = set(transitive_dependents[cap])
            for dep in list(current):
                current |= transitive_dependents[dep]
            if current != transitive_dependents[cap]:
                transitive_dependents[cap] = current
                changed = True

    leverage_entries = []
    for cap in CAPABILITY_ORDER:
        direct_tasks = capability_tasks[cap]
        direct_count = len(direct_tasks)
        weighted_reach = sum(
            (Fraction(1, 1) * Fraction(1, len(o["missing_capabilities"])) for o in obligations if cap in o["missing_capabilities"]),
            Fraction(0, 1),
        )
        cost = CAPABILITIES[cap]["heuristic_cost"]
        score = weighted_reach / cost
        transitive_tasks = set(direct_tasks)
        for dep in transitive_dependents[cap]:
            transitive_tasks.update(capability_tasks[dep])
        leverage_entries.append(
            {
                "capability": cap,
                "direct_blocked_obligations": direct_count,
                "by_arch": {
                    arch: capability_by_arch[cap].get(arch, 0)
                    for arch in sorted(arch_counts)
                },
                "distinct_families": len(capability_by_family[cap]),
                "distinct_ops": len(capability_by_op[cap]),
                "weighted_reach": _q6(weighted_reach),
                "estimated_cost": cost,
                "leverage_score": _q6(score),
                "_score_exact": score,
                "transitive_shared_obligations": len(transitive_tasks),
                "transitive_dependent_capabilities": sorted(
                    transitive_dependents[cap], key=CAPABILITY_ORDER.index
                ),
                "auxiliary_evidence_blockers": auxiliary["auxiliary_blockers_by_capability"][cap],
                "labels": {
                    "direct_blocked_obligations": "measured_public_ledger_count",
                    "weighted_reach": "heuristic_not_measured",
                    "estimated_cost": "heuristic_not_measured",
                    "leverage_score": "heuristic_not_measured",
                    "transitive_shared_obligations": "declared_prerequisite_closure_not_measured",
                },
            }
        )
    leverage_entries.sort(
        key=lambda e: (-e["_score_exact"], -e["direct_blocked_obligations"], e["capability"])
    )
    for index, entry in enumerate(leverage_entries, start=1):
        entry["rank"] = index
        del entry["_score_exact"]

    # Counts, deterministic ordering.
    by_capability_counts = {}
    for cap in CAPABILITY_ORDER:
        by_capability_counts[cap] = {
            "obligations": len(capability_tasks[cap]),
            "by_arch": {
                arch: capability_by_arch[cap].get(arch, 0)
                for arch in sorted(arch_counts)
            },
            "distinct_families": len(capability_by_family[cap]),
            "distinct_ops": len(capability_by_op[cap]),
            "families_top": [
                {"family": family, "obligations": count}
                for family, count in sorted(
                    capability_by_family[cap].items(), key=lambda item: (-item[1], item[0])
                )[:10]
            ],
        }
    family_counts_out = {}
    for family in sorted(family_counts):
        entry = family_counts[family]
        family_counts_out[family] = {
            "obligations": entry["obligations"],
            "by_arch": dict(sorted(entry["by_arch"].items())),
            "by_capability": {
                cap: entry["by_capability"].get(cap, 0)
                for cap in CAPABILITY_ORDER
                if entry["by_capability"].get(cap, 0)
            },
        }
    op_counts = collections.Counter(row["op"] for row in unsupported)

    graph_edges_capability = []
    for dependent in CAPABILITY_ORDER:
        for prereq in sorted(CAPABILITY_PREREQUISITES[dependent], key=CAPABILITY_ORDER.index):
            graph_edges_capability.append(
                {
                    "from": prereq,
                    "to": dependent,
                    "kind": "declared_prerequisite",
                    "measured": False,
                    "label": "declared_not_measured",
                }
            )

    capability_to_obligations = {
        cap: sorted(capability_tasks[cap]) for cap in CAPABILITY_ORDER
    }
    graph_document = {
        "schema": GRAPH_SCHEMA,
        "task": TASK,
        "label": GRAPH_LABEL,
        "measured": False,
        "note": "Declared and heuristic capability dependency graph over public ledger metadata; not a causal graph, not a proof of closability.",
        "capability_nodes": [
            {
                "id": cap,
                "kind": "capability",
                "order": CAPABILITIES[cap]["order"],
                "description": CAPABILITIES[cap]["description"],
                "heuristic_cost": CAPABILITIES[cap]["heuristic_cost"],
                "heuristic_cost_label": "heuristic_not_measured",
                "prerequisites": sorted(
                    CAPABILITY_PREREQUISITES[cap], key=CAPABILITY_ORDER.index
                ),
                "direct_blocked_obligations": len(capability_tasks[cap]),
                "auxiliary_evidence_blockers": auxiliary["auxiliary_blockers_by_capability"][cap],
            }
            for cap in CAPABILITY_ORDER
        ],
        "edges": graph_edges_capability,
        "capability_to_obligations": capability_to_obligations,
        "counts": {
            "capability_nodes": len(CAPABILITY_ORDER),
            "capability_dependency_edges": len(graph_edges_capability),
            "obligation_nodes": len(obligations),
            "capability_obligation_edges": sum(len(v) for v in capability_to_obligations.values()),
        },
    }

    proof_log_lines = None
    proof_log_path = root / PROOF_LOG_REL
    if proof_log_path.is_file():
        proof_log_lines = sum(1 for _ in proof_log_path.open("r", encoding="utf-8"))

    report = {
        "schema": SCHEMA,
        "task": TASK,
        "label": LABEL,
        "generated_by": "tools/coverage_frontier.py",
        "scope": "public_committed_metadata_only",
        "not_a_claim": [
            "no coverage change or closability claim",
            "no reserve spend or reserve eligibility/admission claim",
            "no kernel/HOL verdict or soundness claim",
            "no guarantee that a capability removes a blocker",
        ],
        "inputs": {
            "files": input_digests,
            "coverage_ledger_rows": len(rows),
            "coverage_summary_unsupported": summary.get("unsupported"),
            "current_emission_rows": len(emission_rows),
            "lattice_tool_sha256": input_digests[LATTICE_TOOL_REL.as_posix()]["sha256"],
        },
        "definitions": {
            "capabilities": {
                cap: {
                    "order": CAPABILITIES[cap]["order"],
                    "description": CAPABILITIES[cap]["description"],
                    "heuristic_cost": CAPABILITIES[cap]["heuristic_cost"],
                    "heuristic_cost_label": "heuristic_not_measured",
                    "prerequisites": sorted(
                        CAPABILITY_PREREQUISITES[cap], key=CAPABILITY_ORDER.index
                    ),
                    "prerequisite_label": "declared_not_measured",
                }
                for cap in CAPABILITY_ORDER
            },
            "legacy_lattice_capability_map": LEGACY_TO_FRONTIER,
            "legacy_capability_map_label": "declared_mapping_from_tools_coverage_lattice_py",
            "leverage_model": HEURISTIC_MODEL,
            "missing_capability_rule": (
                "Base set = legacy lattice capabilities derived from coverage.csv op/family via "
                "tools/coverage_lattice.py, mapped through legacy_lattice_capability_map; "
                "committed per-task refusal classifications (if any) union additional "
                "stage-specific capabilities; every unsupported row receives a non-empty set."
            ),
        },
        "counts": {
            "coverage_total": len(rows),
            "accepted": len(accepted),
            "unsupported": len(unsupported),
            "obligations_classified": len(obligations),
            "unclassified": len(unsupported) - len(obligations),
            "by_arch": dict(sorted(arch_counts.items())),
            "capability_membership_incidences": sum(
                len(row["missing_capabilities"]) for row in obligations
            ),
            "refusal_overlay_rows": refusal_overlay_rows,
            "refusal_overlay_by_stage": dict(sorted(refusal_overlay_stage_counts.items())),
            "by_capability": by_capability_counts,
            "by_family": family_counts_out,
            "by_op": {
                op: count for op, count in sorted(op_counts.items(), key=lambda item: (-item[1], item[0]))
            },
            "by_arch_capability": {
                arch: {
                    cap: capability_by_arch[cap].get(arch, 0)
                    for cap in CAPABILITY_ORDER
                }
                for arch in sorted(arch_counts)
            },
        },
        "leverage": {
            "formula": HEURISTIC_MODEL["formula"],
            "heuristic_only": True,
            "not_a_guarantee": True,
            "entries": leverage_entries,
            "top_shared_blockers": leverage_entries[: min(10, len(leverage_entries))],
        },
        "capability_dependency_graph": graph_document,
        "obligations": obligations,
        "auxiliary_metadata": {
            "refusal_classifications": overlay_meta,
            "evidence_and_population_metadata": population_metadata,
            "auxiliary_blockers": auxiliary,
        },
        "protected_population_isolation": {
            "aggregate_only": True,
            "used_for_capability_assignment": False,
            "used_for_leverage_weights_or_costs": False,
            "used_for_ranking_priority": False,
            "per_target_protected_ids_emitted_in_leverage": False,
            "caveat": (
                "Protected reserve populations are reported only as aggregate committed snapshots. "
                "Reserve membership and query-shape class are not inputs to the heuristic weights, "
                "costs or ranking. The ranking is over aggregate public ledger metadata; any overlap "
                "with protected rows is aggregate-level and must not be used as a constructor target hint."
            ),
        },
        "proof_exposure": {
            "human_proof_files_opened": proof_guard["human_proof_files_opened"],
            "guard": "fail_closed_audit_hook",
            "forbidden_patterns": list(FORBIDDEN_PROOF_MARKERS) + ["*.ml"],
            "proof_consultations_log_lines": proof_log_lines,
            "human_proof_access": False,
        },
        "caveats": [
            "Planning/diagnostic artefact only: no coverage, reserve, admission, kernel or soundness claim.",
            "Missing-capability classification is declared from public ledger op/family metadata through tools/coverage_lattice.py plus committed public refusal classifications; it is not a causal model and does not guarantee closability.",
            "Leverage scores use authored heuristic parameters (uniform w_t=1.0, equal-share DeltaP_t(c)=1/|missing_capabilities(t)|, relative cost units). None is measured, calibrated or a probability guarantee.",
            "Protected targets / indirect hints: reserve and protected-population metadata is reported only in aggregate; protected membership and shape class are not used to set capability weights, costs or ranking priority, and no protected target identity is emitted in the leverage ranking.",
            "Refusal classifications come only from committed public census/result files; no human proof file (.bench/s2n-bignum/*/proofs, .bench/ml_files, .bench/toplevel-thms/*.ml) was opened or read; the proof exposure log remains 0 lines.",
            "Counts by capability overlap because one obligation can require several capabilities; family counts use '(unassigned)' for an empty family field.",
            "Declared capability prerequisite edges are a reviewable hypothesis, not measured dependencies; transitive shared leverage sets overlap and do not sum to a total.",
            "Reserve metadata snapshots differ by version (active reserve after spend, v4 registry snapshots and the XCII.678 pre-spend classification); each file is reported as its own snapshot and never summed.",
            "Kernel closure and evidence admission have zero direct unsupported-ledger obligations in the current public metadata; their auxiliary blockers come from evidence completeness/refusal metadata and are reported separately.",
        ],
    }
    return report, graph_document, input_digests


def render_markdown(report: dict) -> str:
    lines: list[str] = []
    lines.append("# Coverage frontier, capability dependency graph and leverage scheduling (T11.116.25)")
    lines.append("")
    lines.append("Generated by `tools/coverage_frontier.py` from public/committed metadata only. "
                 "This is a planning/diagnostic artefact: it changes no coverage, spends no reserve, "
                 "admits no proof and makes no kernel or soundness claim.")
    lines.append("")
    c = report["counts"]
    lines.append("## Counts")
    lines.append("")
    lines.append(f"- Coverage ledger: **{c['coverage_total']}** rows = "
                 f"**{c['accepted']}** official_accepted + **{c['unsupported']}** unsupported.")
    lines.append(f"- Obligations classified by missing capability: **{c['obligations_classified']}** "
                 f"(unclassified: {c['unclassified']}).")
    lines.append("- By architecture: " + ", ".join(f"`{a}` {n}" for a, n in c["by_arch"].items()) + ".")
    lines.append(f"- Capability membership incidences (not disjoint): {c['capability_membership_incidences']}.")
    lines.append(f"- Obligations with a committed refusal overlay: {c['refusal_overlay_rows']} "
                 f"({', '.join(f'{k}={v}' for k, v in c['refusal_overlay_by_stage'].items()) or 'none'}).")
    lines.append("")
    lines.append("## Missing capability vocabulary and heuristic costs")
    lines.append("")
    lines.append("| capability | heuristic cost | description |")
    lines.append("|---|---:|---|")
    for cap in CAPABILITY_ORDER:
        entry = report["definitions"]["capabilities"][cap]
        lines.append(f"| `{cap}` | {entry['heuristic_cost']} | {entry['description']} |")
    lines.append("")
    lines.append("`heuristic_cost` is an authored relative effort unit, not a measurement or clock estimate. "
                 "The legacy lattice mapping and declared prerequisite edges are recorded in the JSON report.")
    lines.append("")
    lines.append("## Counts by capability and architecture")
    lines.append("")
    archs = sorted(c["by_arch"])
    header = "| capability | obligations | " + " | ".join(archs) + " | distinct families | distinct ops |"
    lines.append(header)
    lines.append("|---|---:|" + "---:|" * len(archs) + "---:|---:|")
    for cap in CAPABILITY_ORDER:
        entry = c["by_capability"][cap]
        lines.append(
            f"| `{cap}` | {entry['obligations']} | "
            + " | ".join(str(entry["by_arch"].get(a, 0)) for a in archs)
            + f" | {entry['distinct_families']} | {entry['distinct_ops']} |"
        )
    lines.append("")
    lines.append("Counts overlap: one obligation may list several missing capabilities.")
    lines.append("")
    lines.append("## Top families by capability incidence")
    lines.append("")
    lines.append("| family | obligations | by arch | capabilities |")
    lines.append("|---|---:|---|---|")
    families = sorted(
        c["by_family"].items(), key=lambda item: (-item[1]["obligations"], item[0])
    )
    for family, entry in families[:40]:
        caps = ", ".join(f"{cap}={n}" for cap, n in entry["by_capability"].items())
        arch_text = ", ".join(f"{a}={n}" for a, n in entry["by_arch"].items())
        lines.append(f"| `{family}` | {entry['obligations']} | {arch_text} | {caps} |")
    if len(families) > 40:
        lines.append(f"| *(remaining {len(families) - 40} families)* | | | |")
    lines.append("")
    lines.append("Full family × architecture × capability counts are in the JSON report.")
    lines.append("")
    lines.append("## Leverage prioritisation (heuristic, not a guarantee)")
    lines.append("")
    lines.append(f"Formula: `{report['leverage']['formula']}`")
    lines.append("")
    lines.append("- `w_t = 1.0` — labelled `heuristic_uniform_not_measured`.")
    lines.append("- `DeltaP_t(c) = 1 / |missing_capabilities(t)|` — labelled `heuristic_equal_share_not_measured`.")
    lines.append("- `estimated_cost(c)` — labelled `heuristic_relative_cost_not_measured`.")
    lines.append("")
    lines.append("| rank | capability | direct obligations | weighted reach | cost | leverage | transitive shared | aux evidence blockers |")
    lines.append("|---:|---|---:|---:|---:|---:|---:|---:|")
    for entry in report["leverage"]["entries"]:
        lines.append(
            f"| {entry['rank']} | `{entry['capability']}` | {entry['direct_blocked_obligations']} | "
            f"{entry['weighted_reach']:.6f} | {entry['estimated_cost']} | "
            f"{entry['leverage_score']:.6f} | {entry['transitive_shared_obligations']} | "
            f"{entry['auxiliary_evidence_blockers']} |"
        )
    lines.append("")
    lines.append("`transitive shared` is a declared prerequisite closure over the capability graph and "
                 "overlaps; it is not a measured unlock count. The heuristic score is not a guarantee, "
                 "not a probability of success, and not tuned to protected targets.")
    lines.append("")
    lines.append("## Auxiliary public evidence blockers")
    lines.append("")
    aux = report["auxiliary_metadata"]["auxiliary_blockers"]
    lines.append(f"- Evidence refusals (all `forbidden/target-local`, accepted rows): "
                 f"{aux['evidence_refusals']['rows']} -> mapped to `evidence_admission`.")
    comp = aux["evidence_record_completeness"]
    lines.append(f"- Evidence record completeness: rows={comp['rows']}, gap_rows={comp['gap_rows']}, "
                 f"gaps={comp['gaps']}; gap components: "
                 + ", ".join(f"`{k}`={v}" for k, v in comp["gap_counts_by_component"].items()) + ".")
    lines.append("")
    lines.append("## Protected population aggregate metadata")
    lines.append("")
    protected = report["protected_population_isolation"]
    lines.append(f"- Aggregate-only: {protected['aggregate_only']}; used for capability assignment: "
                 f"{protected['used_for_capability_assignment']}; used for leverage weights/costs: "
                 f"{protected['used_for_leverage_weights_or_costs']}; per-target protected ids emitted "
                 f"in leverage: {protected['per_target_protected_ids_emitted_in_leverage']}.")
    lines.append("- Individual reserve/protected target identities and query-shape classes are not "
                 "used to tune weights or priorities and must not be read as constructor-development hints.")
    lines.append("")
    lines.append("## Caveats")
    lines.append("")
    for caveat in report["caveats"]:
        lines.append(f"- {caveat}")
    lines.append("")
    lines.append("## Inputs")
    lines.append("")
    lines.append("| path | sha256 | bytes |")
    lines.append("|---|---|---:|")
    for path, meta in sorted(report["inputs"]["files"].items()):
        lines.append(f"| `{path}` | `{meta['sha256']}` | {meta['bytes']} |")
    lines.append("")
    return "\n".join(lines)


def render_json(document: dict) -> str:
    return json.dumps(document, indent=2, sort_keys=True, ensure_ascii=True) + "\n"


def write_outputs(root: Path, report: dict, graph: dict, out_json: Path, out_md: Path, out_graph: Path) -> None:
    targets = [
        (root / out_json, render_json(report)),
        (root / out_md, render_markdown(report)),
        (root / out_graph, render_json(graph)),
    ]
    for path, text in targets:
        path.parent.mkdir(parents=True, exist_ok=True)
        tmp = path.with_name(f".{path.name}.tmp.{os.getpid()}")
        tmp.write_text(text, encoding="utf-8")
        os.replace(tmp, path)


def check_outputs(root: Path, report: dict, graph: dict, out_json: Path, out_md: Path, out_graph: Path) -> list[str]:
    problems: list[str] = []
    expected = [
        (root / out_json, render_json(report)),
        (root / out_md, render_markdown(report)),
        (root / out_graph, render_json(graph)),
    ]
    for path, text in expected:
        if not path.is_file():
            problems.append(f"missing output: {path}")
            continue
        actual = path.read_text(encoding="utf-8")
        if actual != text:
            problems.append(f"stale output: {path}")
    return problems


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Build the T11.116.25 coverage frontier report.")
    parser.add_argument("--root", default=str(ROOT_DEFAULT))
    parser.add_argument("--out-json", default=str(DEFAULT_JSON))
    parser.add_argument("--out-md", default=str(DEFAULT_MD))
    parser.add_argument("--out-graph", default=str(DEFAULT_GRAPH))
    parser.add_argument("--check", action="store_true", help="verify committed outputs are byte-current")
    parser.add_argument("--expect-unsupported", type=int, default=None)
    args = parser.parse_args(argv)
    root = Path(args.root).resolve()
    try:
        report, graph, _ = build_report(root)
        if args.expect_unsupported is not None:
            actual = report["counts"]["unsupported"]
            if actual != args.expect_unsupported:
                raise FrontierError(
                    f"expected {args.expect_unsupported} unsupported rows, found {actual}"
                )
        out_json = Path(args.out_json)
        out_md = Path(args.out_md)
        out_graph = Path(args.out_graph)
        if args.check:
            problems = check_outputs(root, report, graph, out_json, out_md, out_graph)
            if problems:
                for problem in problems:
                    print(f"coverage_frontier: {problem}", file=sys.stderr)
                return 1
            c = report["counts"]
            print(
                "coverage_frontier: OK "
                f"(total={c['coverage_total']} accepted={c['accepted']} "
                f"unsupported={c['unsupported']} classified={c['obligations_classified']} "
                f"capabilities={len(CAPABILITY_ORDER)})"
            )
            return 0
        write_outputs(root, report, graph, out_json, out_md, out_graph)
        c = report["counts"]
        top = report["leverage"]["entries"][0] if report["leverage"]["entries"] else None
        print(
            "coverage_frontier: wrote "
            f"{out_json} {out_md} {out_graph}"
        )
        print(
            f"coverage_frontier: total={c['coverage_total']} accepted={c['accepted']} "
            f"unsupported={c['unsupported']} classified={c['obligations_classified']} "
            f"capabilities={len(CAPABILITY_ORDER)}"
        )
        if top:
            print(
                f"coverage_frontier: top_leverage={top['capability']} "
                f"score={top['leverage_score']:.6f} direct={top['direct_blocked_obligations']}"
            )
        return 0
    except (FrontierError, KeyError, ValueError) as error:
        print(f"coverage_frontier: refused: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
