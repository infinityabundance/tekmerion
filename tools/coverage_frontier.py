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
import contextlib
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
PORTFOLIO_SCHEMA = "tekmerion.capability-portfolio/v1"
TASK = "T11.116.25"
EXTENSION_TASK = "T11.118.15"
LABEL = "public_metadata_capability_frontier"
GRAPH_LABEL = "declared_heuristic_capability_dependency_graph"
PORTFOLIO_LABEL = "declared_and_or_hypergraph_portfolio_with_heuristic_or_partially_calibrated_costs"
METAMORPHIC_TASK = "T11.118.15"

DEFAULT_JSON = Path("research/axis-a/coverage-frontier.json")
DEFAULT_MD = Path("research/axis-a/coverage-frontier.md")
DEFAULT_GRAPH = Path("research/axis-a/capability-dependency-graph.json")
DEFAULT_PORTFOLIO = Path("research/axis-a/capability-portfolio.json")
DEFAULT_METAMORPHIC = Path("research/axis-a/coverage-frontier-metamorphic.json")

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

# ---------------------------------------------------------------------------
# Level 2 capability decomposition: bound_derivation primitives.
# These are independently testable sub-capabilities of bound_derivation.
# Costs are declared relative effort units, not measurements.
# ---------------------------------------------------------------------------
PRIMITIVES = {
    "affine_inequality_closure": {
        "order": 1,
        "parent": "bound_derivation",
        "heuristic_cost": 1,
        "description": "Close affine/linear inequalities, comparison/canonicality and conditional-select bounds.",
    },
    "weighted_limb_bounds": {
        "order": 2,
        "parent": "bound_derivation",
        "heuristic_cost": 1,
        "description": "Bound limb/digit/lane widths and positional weights under fixed or symbolic lengths.",
    },
    "nonlinear_product_envelopes": {
        "order": 3,
        "parent": "bound_derivation",
        "heuristic_cost": 2,
        "description": "Bound nonlinear product/square/accumulator envelopes before reduction or combination.",
    },
    "carry_chain_invariants": {
        "order": 4,
        "parent": "bound_derivation",
        "heuristic_cost": 1,
        "description": "Maintain limb-wise carry/borrow propagation and no-overflow invariants across chains.",
    },
    "quotient_error_bounds": {
        "order": 5,
        "parent": "bound_derivation",
        "heuristic_cost": 2,
        "description": "Bound quotient/remainder, inverse, square-root or reduction error terms.",
    },
    "nonword_aligned_modulus_folding": {
        "order": 6,
        "parent": "bound_derivation",
        "heuristic_cost": 2,
        "description": "Fold bounds for moduli whose bit width is not word-aligned (e.g. 255/521-bit public moduli).",
    },
    "conditional_correction_bounds": {
        "order": 7,
        "parent": "bound_derivation",
        "heuristic_cost": 1,
        "description": "Bound conditional add/subtract/negate correction steps and selection branches.",
    },
    "inductive_range_preservation": {
        "order": 8,
        "parent": "bound_derivation",
        "heuristic_cost": 2,
        "description": "Preserve range bounds across loop/recursive/scalar/variable-length induction.",
    },
}
PRIMITIVE_ORDER = sorted(PRIMITIVES, key=lambda name: PRIMITIVES[name]["order"])

PRIMITIVE_MAPPING_RULES = [
    {
        "rule": "rule_conditional_select_ops",
        "primitive": "conditional_correction_bounds",
        "description": "op/family indicates conditional add/sub/negate, select, normalize, bitfield or mux correction.",
        "source_fields": ["op", "family", "refusal.reason_signature"],
    },
    {
        "rule": "rule_affine_ops",
        "primitive": "affine_inequality_closure",
        "description": "op/family indicates affine, exact-division, comparison or table/copy bounds.",
        "source_fields": ["op", "family", "refusal.reason_signature"],
    },
    {
        "rule": "rule_nonword_modulus",
        "primitive": "nonword_aligned_modulus_folding",
        "description": "public modulus definition has bit_length % 64 != 0 and its public symbol appears in op/family or refusal operands.",
        "source_fields": ["op", "family", "public-modulus-definitions.json", "refusal.reason_signature"],
    },
    {
        "rule": "rule_limb_or_lane_structure",
        "primitive": "weighted_limb_bounds",
        "description": "op/family is product/modular/curve/PQ or family encodes limb/lane/width structure.",
        "source_fields": ["op", "family"],
    },
    {
        "rule": "rule_nonlinear_product_ops",
        "primitive": "nonlinear_product_envelopes",
        "description": "op performs multiplication/squaring/composition/reduction with nonlinear product terms.",
        "source_fields": ["op", "family"],
    },
    {
        "rule": "rule_carry_chain_ops",
        "primitive": "carry_chain_invariants",
        "description": "op performs multi-limb addition/subtraction/carry-chain arithmetic.",
        "source_fields": ["op", "family"],
    },
    {
        "rule": "rule_quotient_reduction",
        "primitive": "quotient_error_bounds",
        "description": "modular_reduction is required or op/refusal signature indicates reduction, quotient, inverse, root or division.",
        "source_fields": ["missing_capabilities", "op", "family", "refusal.reason_signature"],
    },
    {
        "rule": "rule_inductive_range",
        "primitive": "inductive_range_preservation",
        "description": "invariant_synthesis is required or op/family/signature indicates loop, scalar, variable-length, recurrence or iterative phases.",
        "source_fields": ["missing_capabilities", "op", "family", "refusal.reason_signature"],
    },
    {
        "rule": "rule_fallback_core_bound",
        "primitive": "affine_inequality_closure",
        "description": "fallback core affine/range bound when no more specific primitive rule matched.",
        "source_fields": ["op", "family"],
    },
]

PRODUCT_OPS = {
    "mul", "sqr", "kmul", "ksqr", "madd", "muladd10", "cmul",
    "montmul", "montsqr", "amontmul", "amontsqr", "montifier", "amontifier",
    "deamont", "demont", "tomont", "montredc", "emontredc", "amontredc",
    "cmadd", "cmnegadd", "modexp", "inv", "invsqrt", "sqrt", "montinv",
    "modinv", "negmodinv", "mod", "cmod", "cdiv", "divmod10", "word",
    "edwards25519", "curve25519", "p256", "p384", "p521", "sm2", "secp256k1",
    "mlkem", "mldsa",
}
CARRY_OPS = {
    "cmadd", "cmnegadd", "cmul", "madd", "muladd10", "mul", "sqr", "kmul", "ksqr",
    "montmul", "montsqr", "amontmul", "amontsqr", "montifier", "amontifier",
    "deamont", "demont", "tomont", "montredc", "emontredc", "amontredc",
    "mod", "cmod", "cdiv", "divmod10", "inv", "montinv", "modinv", "negmodinv",
    "invsqrt", "sqrt", "modexp", "word", "bitfield", "normalize", "optneg", "optsubadd",
    "edwards25519", "curve25519", "p256", "p384", "p521", "sm2", "secp256k1",
    "mlkem", "mldsa",
}
CONDITIONAL_OPS = {
    "cmadd", "cmnegadd", "optneg", "optsubadd", "normalize", "modifier", "bitfield",
    "mux16", "optsub", "optadd", "cneg", "cselect",
}
CONDITIONAL_FAMILY_TOKENS = ("opt", "cneg", "select", "normalize", "modifier", "mux", "hint", "caddq", "reduce")
AFFINE_OPS = {
    "cmadd", "cmnegadd", "optneg", "optsubadd", "normalize", "modifier", "bitfield",
    "mux16", "copy", "cmneg", "cneg", "cselect", "cdiv", "exact", "mod", "word",
    "add", "sub", "neg", "double", "triple", "half", "eq", "cmp", "ge", "gt", "lt", "le",
}
QUOTIENT_OPS = {
    "mod", "cmod", "cdiv", "divmod10", "inv", "montinv", "modinv", "negmodinv",
    "invsqrt", "sqrt", "modexp", "montredc", "emontredc", "amontredc", "demont",
    "deamont", "tomont", "montifier", "amontifier", "montmul", "montsqr",
    "amontmul", "amontsqr", "cmul", "word",
}
INDUCTIVE_OPS = {
    "inv", "montinv", "modinv", "negmodinv", "modexp", "sqrt", "invsqrt", "cdiv",
    "divmod10", "word", "mlkem", "mldsa", "edwards25519", "curve25519",
}
ITERATIVE_FAMILY_RE = re.compile(
    r"(scalarmul|ladderstep|x25519|rej_uniform|ntt|intt|keccak|xts_|divstep|recip|basemul|pointwise|reduce|poly|"
    r"jadd|jdouble|jmixadd|jscalarmul|scalarmulbase|scalarmuldouble|epadd|epdouble|pdouble|pepadd|montj)"
)
LIMB_STRUCTURED_FAMILY_RE = re.compile(r"(?:^|_)(?:\d+_\d+|\d+|n?\d+_\d+|m\d+|p\d+|n\d+|sm\d+)(?:_|$)")

SIGNATURE_KEYWORDS = {
    "modular_reduction": ("montgomery", "modular", "reduction", "reduce", "quotient", "inverse", "square_root", "square root", "sqrt", "modulus", "mod "),
    "certificate_construction": ("no constructor", "needs ", "witness", "quotient", "inverse", "square root", "square_root"),
    "arithmetic_recognition": ("edwards", "group", "scalar", "point", "montgomery", "product", "mul", "square", "lane"),
    "invariant_synthesis": ("variable-length", "variable length", "phases=", "loop", "recurrence", "pow_mod", "scalar", "iter", "divstep"),
    "relationship_discovery": ("carry", "borrow", "conditional", "select", "cneg", "linear_minus", "div_exact", "quotient"),
    "semantic_decoding": ("decode", "encode", "parses as", "postcondition", "universal quantifier", "whole-body"),
    "bound_derivation": ("range", "limbs", "bytes", "padding", "carry", "canonical", "bound"),
}

NONWORD_MODULUS_FAMILY_TOKENS = {"p25519", "m25519", "n25519", "25519", "p521", "n521", "521"}

# Level 4 observed-outcome calibration labels and declared parameters.
CALIBRATION_MIN_SAMPLES = 5
CALIBRATION_SECONDS_PER_RELATIVE_UNIT = Decimal("600")
CALIBRATION_BLEND_WEIGHT_HEURISTIC = Decimal("0.5")
CALIBRATION_BLEND_WEIGHT_OBSERVED = Decimal("0.5")
PORTFOLIO_BUDGETS = (4, 8, 12, 16, 20, 24)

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
PUBLIC_MODULI_REL = Path("research/axis-a/public-modulus-definitions.json")
MARGINAL_COST_REL = Path("research/axis-a/marginal-cost.json")
KERNEL_ATTEMPT_TABLE_REL = Path("research/axis-a/kernel-attempt-budget-table.json")
OBSERVATIONS_REL = Path("research/axis-a/observations")
OBSERVATION_REFUSAL_PATTERN = "*/refusal.json"
CONSTRUCTION_RECORD_PATTERNS = [
    ("research/axis-a/construction-records", "*.construction.json"),
    ("research/dev-corpus/*/construction-records", "*.construction.json"),
]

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
    [
        COVERAGE_REL,
        SUMMARY_REL,
        EMISSION_REL,
        LATTICE_TOOL_REL,
        PROOF_LOG_REL,
        PUBLIC_MODULI_REL,
        MARGINAL_COST_REL,
        KERNEL_ATTEMPT_TABLE_REL,
    ]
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


_PROOF_GUARD_STATE = {"depth": 0, "violations": []}
_PROOF_GUARD_HOOK_INSTALLED = False


def _proof_open_hook(event: str, args: tuple) -> None:
    if event != "open" or _PROOF_GUARD_STATE["depth"] <= 0:
        return
    path = args[0]
    if not isinstance(path, (str, bytes, os.PathLike)):
        return
    text = path.decode("utf-8", "replace") if isinstance(path, bytes) else str(path)
    normalized = text.replace("\\", "/")
    if normalized.endswith(".ml") or any(m in normalized for m in FORBIDDEN_PROOF_MARKERS):
        _PROOF_GUARD_STATE["violations"].append(normalized)
        raise PermissionError(f"coverage_frontier: forbidden proof path open: {text}")


def _ensure_proof_open_hook() -> None:
    global _PROOF_GUARD_HOOK_INSTALLED
    if not _PROOF_GUARD_HOOK_INSTALLED:
        sys.addaudithook(_proof_open_hook)
        _PROOF_GUARD_HOOK_INSTALLED = True


def install_proof_open_guard() -> dict:
    """Fail closed if anything opens a human-proof or forbidden path.

    This permanent form is kept for standalone callers.  ``build_report`` uses
    the scoped form below so in-process callers (for example the metamorphic
    report generator and its tests) do not leave a process-wide audit hook
    rejecting unrelated later ``.ml`` reads.
    """
    _ensure_proof_open_hook()
    _PROOF_GUARD_STATE["depth"] += 1
    return {
        "violations": _PROOF_GUARD_STATE["violations"],
        "human_proof_files_opened": 0,
    }


@contextlib.contextmanager
def proof_open_guard_scope():
    """Enable the proof-open guard only for the enclosed build."""
    _ensure_proof_open_hook()
    _PROOF_GUARD_STATE["depth"] += 1
    start = len(_PROOF_GUARD_STATE["violations"])
    try:
        yield {
            "violations": _PROOF_GUARD_STATE["violations"][start:],
            "human_proof_files_opened": 0,
        }
    finally:
        _PROOF_GUARD_STATE["depth"] -= 1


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


def _read_csv_with_lines(path: Path) -> list[tuple[dict[str, str], int]]:
    _require_file(path)
    out: list[tuple[dict[str, str], int]] = []
    with path.open("r", encoding="utf-8", newline="") as handle:
        reader = csv.DictReader(handle)
        for row in reader:
            out.append((row, reader.line_num))
    return out


def _json_field_line(path: Path, task: str, field_key: str) -> int:
    lines = path.read_text(encoding="utf-8").splitlines()
    start = None
    for index, line in enumerate(lines, start=1):
        if task in line:
            start = index
            break
    if start is None:
        raise FrontierError(f"cannot locate task provenance line in {path}")
    for index in range(start, len(lines) + 1):
        if f'"{field_key}"' in lines[index - 1]:
            return index
    for index in range(start - 1, 0, -1):
        if f'"{field_key}"' in lines[index - 1]:
            return index
    return start


def _coverage_task_lines(path: Path) -> dict[str, int]:
    lines: dict[str, int] = {}
    for row, line in _read_csv_with_lines(path):
        task = row.get("task")
        if task:
            lines[task] = line
    return lines


def collect_input_paths(root: Path) -> list[Path]:
    """All committed public metadata paths read by this tool, deterministic."""
    paths: set[Path] = set(INPUT_FILES)
    observations_dir = root / OBSERVATIONS_REL
    if not observations_dir.is_dir():
        raise FrontierError(f"missing observation refusal source directory: {OBSERVATIONS_REL.as_posix()}")
    observation_paths = sorted(
        path.relative_to(root) for path in observations_dir.glob(OBSERVATION_REFUSAL_PATTERN)
    )
    if not observation_paths:
        raise FrontierError(f"no observation refusal files in {OBSERVATIONS_REL.as_posix()}")
    paths.update(observation_paths)
    for dir_pattern, file_pattern in CONSTRUCTION_RECORD_PATTERNS:
        matches = sorted(
            path.relative_to(root) for path in root.glob(f"{dir_pattern}/{file_pattern}")
        )
        if not matches:
            raise FrontierError(f"no construction records matching {dir_pattern}/{file_pattern}")
        paths.update(matches)
    marginal_cost_path = root / MARGINAL_COST_REL
    marginal_cost_doc = _read_json(marginal_cost_path)
    receipts = (marginal_cost_doc.get("receipts") or {}).get("measured")
    if not isinstance(receipts, list):
        raise FrontierError(f"malformed {MARGINAL_COST_REL.as_posix()}: receipts.measured must be a list")
    for entry in receipts:
        if not isinstance(entry, dict):
            raise FrontierError(f"malformed measured receipt entry in {MARGINAL_COST_REL.as_posix()}")
        rel = entry.get("path")
        if not isinstance(rel, str) or not rel.startswith("research/receipts/"):
            raise FrontierError(f"malformed measured receipt path in {MARGINAL_COST_REL.as_posix()}")
        receipt_path = root / rel
        if not receipt_path.is_file():
            raise FrontierError(f"missing referenced measured receipt: {rel}")
        expected_sha = entry.get("sha256")
        if not isinstance(expected_sha, str):
            raise FrontierError(f"missing sha256 for measured receipt {rel}")
        actual_sha = _sha256_file(receipt_path)
        if actual_sha != expected_sha:
            raise FrontierError(
                f"measured receipt sha256 mismatch for {rel}: expected {expected_sha}, found {actual_sha}"
            )
        paths.add(Path(rel))
    return sorted(paths, key=lambda item: item.as_posix())


def _load_public_moduli(root: Path) -> dict:
    path = root / PUBLIC_MODULI_REL
    doc = _read_json(path)
    moduli = doc.get("moduli")
    if not isinstance(moduli, dict) or not moduli:
        raise FrontierError(f"malformed {PUBLIC_MODULI_REL.as_posix()}: moduli must be a non-empty object")
    symbols: dict[str, dict] = {}
    nonword: set[str] = set()
    for symbol, entry in sorted(moduli.items()):
        if not isinstance(entry, dict) or "decimal" not in entry:
            raise FrontierError(f"malformed modulus entry {symbol!r} in {PUBLIC_MODULI_REL.as_posix()}")
        try:
            value = int(str(entry["decimal"]))
        except ValueError as error:
            raise FrontierError(f"malformed modulus decimal for {symbol!r}: {error}") from error
        bits = value.bit_length()
        aligned = bits % 64 == 0
        if not aligned:
            nonword.add(symbol)
        symbols[symbol] = {
            "bit_length": bits,
            "word_aligned": aligned,
            "expression": entry.get("expression"),
        }
    return {
        "source": PUBLIC_MODULI_REL.as_posix(),
        "sha256": _sha256_file(path),
        "symbols": symbols,
        "nonword_aligned_symbols": sorted(nonword),
    }


def _extract_structural_signature(
    stage: str,
    reason_class: str,
    reason: str,
    source_path: str,
    source_field: str,
    source_line: int,
    stage_inferred: bool,
) -> dict:
    """Generic structural signature; no target identity or proof path is retained."""
    text = reason or ""
    lower = text.lower()
    parsed_shape = None
    match = re.search(r"parses as ([A-Za-z0-9_]+)", text)
    if match:
        parsed_shape = match.group(1)
    modulus_symbol = None
    match = re.search(r"modulo\s+([A-Za-z0-9_]+)", text)
    if match:
        modulus_symbol = match.group(1)
    limb_match = re.search(r"\((\d+)\s+limbs?\)", text)
    byte_match = re.search(r"\((\d+)\s+bytes?\)", text)
    phases_match = re.search(r"phases=(\d+)", text)
    operand_traits = {
        "modulus_symbol": modulus_symbol,
        "factor_power_of_two": bool(re.search(r"factor\s+2\s*(?:\^|EXP)", text)),
        "symbolic_length": "val k" in text,
        "limb_count": int(limb_match.group(1)) if limb_match else None,
        "byte_count": int(byte_match.group(1)) if byte_match else None,
        "phases": int(phases_match.group(1)) if phases_match else None,
    }
    return {
        "stage": stage,
        "reason_class": reason_class,
        "stage_inferred": stage_inferred,
        "failure_kind": _failure_kind(lower),
        "parsed_shape": parsed_shape,
        "operand_traits": operand_traits,
        "requested_tokens": _requested_tokens(lower),
        "source": {"path": source_path, "field": source_field, "line": source_line},
    }


def _failure_kind(lower: str) -> str:
    if "capture-refused" in lower or "unbound value" in lower:
        return "capture_failure"
    if "no-audited-answer-identity" in lower:
        return "missing_audited_answer"
    if "not a bignum" in lower:
        return "registry_rejection"
    if "no constructor is registered" in lower:
        return "missing_constructor"
    if "refused by structure" in lower:
        return "structure_rejection"
    if any(
        token in lower
        for token in (
            "cannot derive",
            "unrecognised postcondition",
            "cannot find nonoverlapping",
            "whole-body statement",
            "universal quantifier",
        )
    ):
        return "structure_rejection"
    if "refused at close" in lower:
        return "close_refusal"
    if "parses as" in lower:
        return "parsed_without_constructor"
    return "other"


def _requested_tokens(lower: str) -> list[str]:
    vocabulary = [
        "modular inverse",
        "montgomery inverse",
        "montgomery reduction",
        "square root",
        "square_root",
        "quotient",
        "witness",
        "recurrence",
        "conditional",
        "carry",
        "variable-length",
        "scalar",
        "group_pow",
        "group_mul",
        "edwards",
        "decode",
        "encode",
        "pow_mod",
        "word_mod",
        "div_exact",
        "linear_minus",
    ]
    return [token.replace(" ", "_") for token in vocabulary if token in lower]


def _signature_text(signature: dict | None) -> str:
    if not signature:
        return ""
    parts = [signature.get("parsed_shape") or ""]
    parts.extend(signature.get("requested_tokens") or [])
    traits = signature.get("operand_traits") or {}
    if traits.get("factor_power_of_two"):
        parts.append("factor_power_of_two")
    if traits.get("symbolic_length"):
        parts.append("symbolic_length")
    if traits.get("limb_count") is not None:
        parts.append("limbs")
    if traits.get("byte_count") is not None:
        parts.append("bytes")
    if traits.get("phases") is not None and int(traits["phases"]) > 1:
        parts.append("variable-length phases")
    if traits.get("modulus_symbol"):
        parts.append("modulus " + str(traits["modulus_symbol"]))
    return " ".join(parts).lower()


def _diagnostic_parent_additions(signature: dict | None) -> list[tuple[str, str]]:
    if not signature:
        return []
    text = _signature_text(signature)
    additions: list[tuple[str, str]] = []
    for cap in CAPABILITY_ORDER:
        keywords = SIGNATURE_KEYWORDS.get(cap, ())
        if any(keyword in text for keyword in keywords):
            additions.append((cap, "diagnostic_parent_keyword_" + cap))
    return additions


def _nonword_modulus_trigger(
    op: str,
    family: str,
    signature: dict | None,
    nonword_symbols: list[str],
) -> tuple[bool, list[str]]:
    evidence: list[str] = []
    symbol_set = set(nonword_symbols)
    modulus_symbol = None
    if signature:
        modulus_symbol = (signature.get("operand_traits") or {}).get("modulus_symbol")
    if modulus_symbol in symbol_set:
        evidence.append("refusal_operand_symbol:" + str(modulus_symbol))
    tokens = set(re.split(r"[^a-z0-9]+", f"{op}_{family}".lower()))
    tokens.discard("")
    for symbol in sorted(symbol_set):
        low = symbol.lower()
        aliases = {low, low.replace("_", "")}
        digits = "".join(ch for ch in low if ch.isdigit())
        if digits:
            aliases.add(digits)
        for alias in sorted(aliases):
            if len(alias) < 3:
                continue
            if alias in tokens or any(alias in token for token in tokens if len(alias) >= 4):
                evidence.append("op_or_family_alias:" + alias)
                break
        if evidence and evidence[-1].startswith("op_or_family"):
            break
    combined = f"{op}_{family}".lower()
    for marker in sorted(NONWORD_MODULUS_FAMILY_TOKENS):
        if marker in combined:
            evidence.append("family_marker:" + marker)
            break
    return bool(evidence), sorted(set(evidence))


def _metadata_primitive_rules_fired(op: str, family: str, caps: set[str], signature: dict | None, nonword_symbols: list[str]) -> list[tuple[str, str]]:
    op_l = op.lower()
    family_l = family.lower()
    signature_text = _signature_text(signature)
    fired: list[tuple[str, str]] = []
    nonword_hit, _ = _nonword_modulus_trigger(op, family, signature, nonword_symbols)
    if nonword_hit:
        fired.append(("rule_nonword_modulus", "nonword_aligned_modulus_folding"))
    if (
        op_l in CONDITIONAL_OPS
        or any(token in family_l for token in CONDITIONAL_FAMILY_TOKENS)
        or any(token in signature_text for token in ("conditional", "select", "cneg", "correction"))
    ):
        fired.append(("rule_conditional_select_ops", "conditional_correction_bounds"))
    if (
        op_l in AFFINE_OPS
        or family_l in {"exact", "decode", "decode_alt", "encode", "row_from_table"}
        or any(token in signature_text for token in ("affine", "linear_minus", "div_exact"))
    ):
        fired.append(("rule_affine_ops", "affine_inequality_closure"))
    if (
        op_l in PRODUCT_OPS
        or op_l in {"aes", "sha3", "bitfield", "mux16"}
        or LIMB_STRUCTURED_FAMILY_RE.search(family_l)
        or any(token in family_l for token in ("limb", "lane", "byte", "word"))
    ):
        fired.append(("rule_limb_or_lane_structure", "weighted_limb_bounds"))
    if op_l in PRODUCT_OPS or any(token in signature_text for token in ("square", "product", "mul")):
        fired.append(("rule_nonlinear_product_ops", "nonlinear_product_envelopes"))
    if op_l in CARRY_OPS or any(token in signature_text for token in ("carry", "borrow")):
        fired.append(("rule_carry_chain_ops", "carry_chain_invariants"))
    if (
        "modular_reduction" in caps
        or op_l in QUOTIENT_OPS
        or any(
            token in signature_text
            for token in ("reduction", "quotient", "inverse", "root", "division", "modular", "montgomery")
        )
    ):
        fired.append(("rule_quotient_reduction", "quotient_error_bounds"))
    if (
        "invariant_synthesis" in caps
        or op_l in INDUCTIVE_OPS
        or ITERATIVE_FAMILY_RE.search(family_l)
        or any(
            token in signature_text
            for token in ("variable-length", "recurrence", "loop", "iter", "scalar", "pow_mod", "divstep")
        )
        or (signature and (signature.get("operand_traits") or {}).get("symbolic_length"))
        or (signature and int((signature.get("operand_traits") or {}).get("phases") or 1) > 1)
    ):
        fired.append(("rule_inductive_range", "inductive_range_preservation"))
    return fired


def _diagnostic_primitive_rules_fired(signature: dict | None, nonword_symbols: list[str]) -> list[tuple[str, str]]:
    if not signature:
        return []
    text = _signature_text(signature)
    traits = signature.get("operand_traits") or {}
    fired: list[tuple[str, str]] = []
    modulus_symbol = traits.get("modulus_symbol")
    if modulus_symbol in set(nonword_symbols):
        fired.append(("diag_nonword_modulus_symbol", "nonword_aligned_modulus_folding"))
    if any(token in text for token in ("conditional", "select", "cneg", "correction")):
        fired.append(("diag_conditional_signature", "conditional_correction_bounds"))
    if any(
        token in text
        for token in ("reduction", "quotient", "inverse", "root", "modular", "montgomery", "pow_mod", "word_mod", "div_exact")
    ):
        fired.append(("diag_quotient_signature", "quotient_error_bounds"))
    if (
        traits.get("symbolic_length")
        or int(traits.get("phases") or 1) > 1
        or any(token in text for token in ("variable-length", "recurrence", "loop", "iter", "scalar", "pow_mod", "divstep"))
    ):
        fired.append(("diag_inductive_signature", "inductive_range_preservation"))
    if any(token in text for token in ("square", "product", "mul", "montgomery_square")):
        fired.append(("diag_nonlinear_signature", "nonlinear_product_envelopes"))
    if traits.get("limb_count") is not None or traits.get("byte_count") is not None:
        fired.append(("diag_width_signature", "weighted_limb_bounds"))
    if any(token in text for token in ("reduction", "montgomery", "carry", "borrow")):
        fired.append(("diag_carry_signature", "carry_chain_invariants"))
    return fired


def _select_bound_primitives(
    op: str,
    family: str,
    caps: set[str],
    signature: dict | None,
    nonword_symbols: list[str],
) -> dict:
    fired = _metadata_primitive_rules_fired(op, family, caps, signature, nonword_symbols)
    diag_fired = _diagnostic_primitive_rules_fired(signature, nonword_symbols)
    primitives: set[str] = {primitive for _, primitive in fired}
    diag_rules: list[tuple[str, str]] = []
    for rule, primitive in diag_fired:
        if primitive not in primitives:
            diag_rules.append((rule, primitive))
            primitives.add(primitive)
        else:
            diag_rules.append((rule, primitive))
    if not primitives:
        fired.append(("rule_fallback_core_bound", "affine_inequality_closure"))
        primitives.add("affine_inequality_closure")
    ordered = sorted(primitives, key=PRIMITIVE_ORDER.index)
    return {
        "primitives": ordered,
        "metadata_rules": fired,
        "diagnostic_rules": diag_rules,
    }


def _load_observation_evidence(root: Path, unsupported_tasks: set[str]) -> dict:
    source_records: list[dict] = []
    failure_kind_counts: collections.Counter[str] = collections.Counter()
    parsed_shape_counts: collections.Counter[str] = collections.Counter()
    requested_token_counts: collections.Counter[str] = collections.Counter()
    failure_kind_counts_obs: collections.Counter[str] = collections.Counter()
    parsed_shape_counts_obs: collections.Counter[str] = collections.Counter()
    unsupported_affected = 0
    rows = 0
    for rel_path in sorted(
        path.relative_to(root)
        for path in (root / OBSERVATIONS_REL).glob(OBSERVATION_REFUSAL_PATTERN)
    ):
        path = root / rel_path
        doc = _read_json(path)
        if not isinstance(doc, dict) or not all(key in doc for key in ("task", "status", "reason", "observation")):
            raise FrontierError(f"malformed observation refusal record: {rel_path.as_posix()}")
        task = doc.get("task")
        status = doc.get("status")
        reason = doc.get("reason")
        if not isinstance(task, str) or not task or not isinstance(status, str) or not isinstance(reason, str):
            raise FrontierError(f"malformed observation refusal fields: {rel_path.as_posix()}")
        rows += 1
        line = _json_field_line(path, task, "reason")
        signature = _extract_structural_signature(
            stage="observation_refusal",
            reason_class=_reason_class(reason),
            reason=reason,
            source_path=rel_path.as_posix(),
            source_field="reason",
            source_line=line,
            stage_inferred=True,
        )
        failure_kind_counts_obs[signature["failure_kind"]] += 1
        if signature["parsed_shape"]:
            parsed_shape_counts_obs[signature["parsed_shape"]] += 1
        for token in signature["requested_tokens"]:
            requested_token_counts[token] += 1
        if task in unsupported_tasks:
            unsupported_affected += 1
            failure_kind_counts[signature["failure_kind"]] += 1
            if signature["parsed_shape"]:
                parsed_shape_counts[signature["parsed_shape"]] += 1
        source_records.append(
            {
                "path": rel_path.as_posix(),
                "sha256": _sha256_file(path),
                "bytes": path.stat().st_size,
                "kind": "observation_refusal_json",
                "status": status,
                "task_in_unsupported_ledger": task in unsupported_tasks,
            }
        )
    return {
        "sources": source_records,
        "rows": rows,
        "unsupported_tasks_affected": unsupported_affected,
        "failure_kind_counts_in_observations": dict(sorted(failure_kind_counts_obs.items())),
        "parsed_shape_counts_in_observations": dict(sorted(parsed_shape_counts_obs.items())),
        "requested_token_counts_in_observations": dict(sorted(requested_token_counts.items())),
        "failure_kind_counts_for_unsupported_obligations": dict(sorted(failure_kind_counts.items())),
        "parsed_shape_counts_for_unsupported_obligations": dict(sorted(parsed_shape_counts.items())),
        "label": "observation_refusals_are_committed_public_metadata_not_proof_access",
    }


def _load_construction_records(root: Path) -> dict:
    source_records: list[dict] = []
    records: list[dict] = []
    for dir_pattern, file_pattern in CONSTRUCTION_RECORD_PATTERNS:
        for path in sorted(root.glob(f"{dir_pattern}/{file_pattern}")):
            doc = _read_json(path)
            if not isinstance(doc, dict) or doc.get("schema") != "tekmerion.construction-record/1":
                raise FrontierError(f"malformed construction record schema: {path.relative_to(root).as_posix()}")
            for required in ("task", "method", "emitter_reproduces", "sealed_verdict", "hand_choices"):
                if required not in doc:
                    raise FrontierError(
                        f"malformed construction record missing {required}: {path.relative_to(root).as_posix()}"
                    )
            task = doc.get("task")
            sealed_verdict = doc.get("sealed_verdict")
            hand_choices = doc.get("hand_choices")
            if not isinstance(task, str) or not task or not isinstance(sealed_verdict, dict) or not isinstance(hand_choices, dict):
                raise FrontierError(f"malformed construction record fields: {path.relative_to(root).as_posix()}")
            verdict_status = sealed_verdict.get("status")
            hand_count = hand_choices.get("count")
            if hand_count is not None:
                try:
                    hand_count = int(hand_count)
                except (TypeError, ValueError) as error:
                    raise FrontierError(f"malformed hand_choices.count in construction record: {error}") from error
            items = hand_choices.get("items")
            items_len = len(items) if isinstance(items, list) else None
            rel = path.relative_to(root).as_posix()
            line = _json_field_line(path, task, "task")
            records.append(
                {
                    "path": rel,
                    "sha256": _sha256_file(path),
                    "bytes": path.stat().st_size,
                    "task": task,
                    "method": doc.get("method"),
                    "emitter_reproduces": bool(doc.get("emitter_reproduces")),
                    "sealed_verdict_status": verdict_status,
                    "hand_choices_count": hand_count,
                    "hand_choices_items_len": items_len,
                    "task_line": line,
                }
            )
            source_records.append(
                {
                    "path": rel,
                    "sha256": records[-1]["sha256"],
                    "bytes": records[-1]["bytes"],
                    "kind": "construction_record_json",
                    "task_line": line,
                }
            )
    return {"records": records, "sources": source_records, "count": len(records)}


def _parse_receipt_marker_blocks(path: Path) -> list[dict]:
    lines = path.read_text(encoding="utf-8").splitlines()
    start_marker = "<!-- TEKMERION_HARNESS_SESSIONS -->"
    end_marker = "<!-- END TEKMERION_HARNESS_SESSIONS -->"
    summary_re = re.compile(
        r"^(?:(?P<label>\S+)\s+)?"
        r"kernel_sessions=(?P<sessions>\d+)\s+"
        r"elapsed_s=(?P<elapsed>[0-9]+(?:\.[0-9]+)?)\s+"
        r"max_session_s=(?P<maximum>[0-9]+(?:\.[0-9]+)?)\s+"
        r"nonzero_rc=(?P<nonzero>\d+)$"
    )
    parsed: list[dict] = []
    index = 0
    while index < len(lines):
        if lines[index].strip() == start_marker:
            block_start = index + 1
            index += 1
            found_line = False
            while index < len(lines) and lines[index].strip() != end_marker:
                match = summary_re.match(lines[index].strip())
                if match:
                    found_line = True
                    parsed.append(
                        {
                            "line": index + 1,
                            "label": match.group("label"),
                            "kernel_sessions": int(match.group("sessions")),
                            "elapsed_s": Decimal(match.group("elapsed")),
                            "max_session_s": Decimal(match.group("maximum")),
                            "nonzero_rc": int(match.group("nonzero")),
                        }
                    )
                index += 1
            if lines[index].strip() == end_marker:
                if not found_line:
                    raise FrontierError(
                        f"malformed harness-session marker block in {path.as_posix()} near line {block_start}"
                    )
                index += 1
                continue
            raise FrontierError(f"unterminated harness-session marker block in {path.as_posix()}")
        index += 1
    return parsed


def _median_decimal(values: list[Decimal]) -> Decimal:
    ordered = sorted(values)
    n = len(ordered)
    if n == 0:
        raise FrontierError("median of empty list")
    if n % 2 == 1:
        return ordered[n // 2]
    return (ordered[n // 2 - 1] + ordered[n // 2]) / Decimal(2)


def _decimal_quantize(value: Decimal, places: str = "0.000001") -> Decimal:
    return value.quantize(Decimal(places), rounding=ROUND_HALF_UP)


def _load_level4_calibration(
    root: Path,
    lattice_module,
    coverage_rows_by_task: dict[str, dict],
    construction: dict,
    nonword_moduli: dict,
) -> tuple[dict, dict[str, Decimal]]:
    marginal_cost_path = root / MARGINAL_COST_REL
    marginal_cost_doc = _read_json(marginal_cost_path)
    measured = (marginal_cost_doc.get("receipts") or {}).get("measured")
    if not isinstance(measured, list):
        raise FrontierError(f"malformed {MARGINAL_COST_REL.as_posix()}: receipts.measured must be a list")
    observations_by_cap: dict[str, list[dict]] = {cap: [] for cap in CAPABILITY_ORDER}
    measured_receipts_count = 0
    ambiguous_task_receipts: list[dict] = []
    zero_task_receipts: list[dict] = []
    non_accepted_task_receipts: list[dict] = []
    unmapped_capability_receipts: list[dict] = []
    verified_receipt_paths: list[str] = []
    for entry in measured:
        if not isinstance(entry, dict):
            raise FrontierError(f"malformed measured receipt entry in {MARGINAL_COST_REL.as_posix()}")
        if entry.get("status") != "measured":
            continue
        rel = entry.get("path")
        if not isinstance(rel, str) or not rel.startswith("research/receipts/"):
            raise FrontierError(f"malformed measured receipt path in {MARGINAL_COST_REL.as_posix()}")
        path = root / rel
        if not path.is_file():
            raise FrontierError(f"missing referenced measured receipt: {rel}")
        expected_sha = entry.get("sha256")
        actual_sha = _sha256_file(path)
        if expected_sha != actual_sha:
            raise FrontierError(
                f"measured receipt sha256 mismatch for {rel}: expected {expected_sha}, found {actual_sha}"
            )
        verified_receipt_paths.append(rel)
        measured_receipts_count += 1
        blocks = _parse_receipt_marker_blocks(path)
        if not blocks:
            raise FrontierError(f"measured receipt has no parseable session marker block: {rel}")
        elapsed_s = sum((item["elapsed_s"] for item in blocks), Decimal("0"))
        kernel_sessions = sum(item["kernel_sessions"] for item in blocks)
        nonzero_rc = sum(item["nonzero_rc"] for item in blocks)
        first_line = blocks[0]["line"]
        text = path.read_text(encoding="utf-8")
        mentioned_tasks = sorted(task for task in coverage_rows_by_task if task in text)
        if not mentioned_tasks:
            zero_task_receipts.append({"path": rel, "sha256": actual_sha})
            continue
        if len(mentioned_tasks) != 1:
            ambiguous_task_receipts.append(
                {"path": rel, "sha256": actual_sha, "ambiguous_task_count": len(mentioned_tasks)}
            )
            continue
        task = mentioned_tasks[0]
        row = coverage_rows_by_task[task]
        if row.get("status") != "official_accepted":
            non_accepted_task_receipts.append(
                {"path": rel, "sha256": actual_sha, "task_status": row.get("status")}
            )
            continue
        legacy_caps = set(lattice_module.capabilities_for(row.get("op", ""), row.get("family", "")))
        unknown_legacy = legacy_caps - set(LEGACY_TO_FRONTIER)
        if unknown_legacy:
            raise FrontierError(f"unmapped legacy capability in measured receipt task: {sorted(unknown_legacy)}")
        caps = sorted({LEGACY_TO_FRONTIER[cap] for cap in legacy_caps}, key=CAPABILITY_ORDER.index)
        if not caps:
            unmapped_capability_receipts.append({"path": rel, "sha256": actual_sha})
            continue
        for cap in caps:
            observations_by_cap[cap].append(
                {
                    "receipt_path": rel,
                    "receipt_sha256": actual_sha,
                    "marker_line": first_line,
                    "elapsed_s": elapsed_s,
                    "kernel_sessions": kernel_sessions,
                    "nonzero_rc": nonzero_rc,
                }
            )

    capability_costs: dict[str, dict] = {}
    effective_costs: dict[str, Decimal] = {}
    calibrated_capabilities: list[str] = []
    heuristic_only_capabilities: list[str] = []
    for cap in CAPABILITY_ORDER:
        heuristic = Decimal(CAPABILITIES[cap]["heuristic_cost"])
        observations = observations_by_cap[cap]
        n = len(observations)
        elapsed_values = [item["elapsed_s"] for item in observations]
        session_values = [item["kernel_sessions"] for item in observations]
        entry = {
            "capability": cap,
            "heuristic_cost": int(CAPABILITIES[cap]["heuristic_cost"]),
            "heuristic_cost_label": "heuristic_not_measured",
            "sample_count": n,
            "sample_unit": "unambiguous_single_accepted_task_measured_receipt",
            "observed_elapsed_s": None,
            "observed_kernel_sessions": None,
            "calibrated_cost": None,
            "calibrated_cost_label": None,
            "effective_cost": _q6(heuristic),
            "effective_cost_label": "heuristic_not_measured",
            "cost_calibrated": False,
            "observations": [],
        }
        if observations:
            entry["observations"] = [
                {
                    "receipt_path": item["receipt_path"],
                    "receipt_sha256": item["receipt_sha256"],
                    "marker_line": item["marker_line"],
                    "elapsed_s": _q6(item["elapsed_s"]),
                    "kernel_sessions": item["kernel_sessions"],
                    "nonzero_rc": item["nonzero_rc"],
                }
                for item in observations
            ]
            entry["observed_elapsed_s"] = {
                "min": _q6(min(elapsed_values)),
                "median": _q6(_median_decimal(elapsed_values)),
                "max": _q6(max(elapsed_values)),
                "mean": _q6(sum(elapsed_values, Decimal("0")) / Decimal(n)),
            }
            entry["observed_kernel_sessions"] = {
                "min": min(session_values),
                "median": _median_decimal([Decimal(value) for value in session_values]),
                "max": max(session_values),
            }
            entry["observed_kernel_sessions"]["median"] = int(
                entry["observed_kernel_sessions"]["median"].to_integral_value(rounding=ROUND_HALF_UP)
            )
        if n >= CALIBRATION_MIN_SAMPLES:
            median_elapsed = _median_decimal(elapsed_values)
            scaled_median = median_elapsed / CALIBRATION_SECONDS_PER_RELATIVE_UNIT
            calibrated = (
                CALIBRATION_BLEND_WEIGHT_HEURISTIC * heuristic
                + CALIBRATION_BLEND_WEIGHT_OBSERVED * scaled_median
            )
            calibrated = _decimal_quantize(calibrated, "0.001")
            min_scaled = min(elapsed_values) / CALIBRATION_SECONDS_PER_RELATIVE_UNIT
            max_scaled = max(elapsed_values) / CALIBRATION_SECONDS_PER_RELATIVE_UNIT
            blend_min = _decimal_quantize(
                CALIBRATION_BLEND_WEIGHT_HEURISTIC * heuristic + CALIBRATION_BLEND_WEIGHT_OBSERVED * min_scaled,
                "0.001",
            )
            blend_max = _decimal_quantize(
                CALIBRATION_BLEND_WEIGHT_HEURISTIC * heuristic + CALIBRATION_BLEND_WEIGHT_OBSERVED * max_scaled,
                "0.001",
            )
            entry["calibrated_cost"] = _q6(calibrated)
            entry["calibrated_cost_label"] = "blended_heuristic_and_observed_receipt_elapsed_not_capability_isolated"
            entry["calibrated_cost_uncertainty_range"] = {"min": _q6(blend_min), "max": _q6(blend_max)}
            entry["effective_cost"] = _q6(calibrated)
            entry["effective_cost_label"] = entry["calibrated_cost_label"]
            entry["cost_calibrated"] = True
            entry["calibration_reason"] = "sample_count_at_or_above_threshold"
            effective_costs[cap] = calibrated
            calibrated_capabilities.append(cap)
        else:
            entry["calibration_reason"] = (
                "no_unambiguous_observed_receipt_observations"
                if n == 0
                else "insufficient_unambiguous_observed_receipt_observations"
            )
            effective_costs[cap] = heuristic
            heuristic_only_capabilities.append(cap)
            if observations:
                entry["calibrated_cost_label"] = "heuristic_only_insufficient_samples"
        capability_costs[cap] = entry

    for primitive in PRIMITIVE_ORDER:
        heuristic = Decimal(PRIMITIVES[primitive]["heuristic_cost"])
        effective_costs[primitive] = heuristic

    sealed_result_summaries: list[dict] = []
    for rel, _priority in REFUSAL_CSV_SOURCES:
        path = root / rel
        rows = _read_csv(path)
        if rows and not {"task", "observed_outcome", "duration_s"}.issubset(rows[0].keys()):
            raise FrontierError(f"malformed sealed-results CSV header: {rel.as_posix()}")
        outcomes = collections.Counter(str(row.get("observed_outcome", "")) for row in rows)
        durations: list[Decimal] = []
        for row in rows:
            raw_duration = (row.get("duration_s") or "").strip()
            if raw_duration:
                try:
                    durations.append(Decimal(raw_duration))
                except Exception as error:
                    raise FrontierError(f"malformed duration_s in {rel.as_posix()}: {error}") from error
        sealed_result_summaries.append(
            {
                "path": rel.as_posix(),
                "sha256": _sha256_file(path),
                "rows": len(rows),
                "outcome_counts": dict(sorted(outcomes.items())),
                "measured_duration_s": (
                    {
                        "count": len(durations),
                        "min": _q6(min(durations)),
                        "median": _q6(_median_decimal(durations)),
                        "max": _q6(max(durations)),
                    }
                    if durations
                    else None
                ),
                "label": "observed_harness_evaluation_seconds_not_capability_construction_effort",
            }
        )

    attempt_path = root / KERNEL_ATTEMPT_TABLE_REL
    attempt_doc = _read_json(attempt_path)
    attempt_rows = attempt_doc.get("rows")
    if not isinstance(attempt_rows, list):
        raise FrontierError(f"malformed {KERNEL_ATTEMPT_TABLE_REL.as_posix()}: rows must be a list")
    kind_counts: collections.Counter[str] = collections.Counter()
    outcome_counts: collections.Counter[str] = collections.Counter()
    attempts_recorded_true = 0
    attempts_recorded_false = 0
    excluded_protected_rows = 0
    for row in attempt_rows:
        if not isinstance(row, dict) or not all(key in row for key in ("id", "kind", "task", "outcome")):
            raise FrontierError(f"malformed kernel attempt table row in {KERNEL_ATTEMPT_TABLE_REL.as_posix()}")
        kind_counts[str(row["kind"])] += 1
        outcome_counts[str(row["outcome"])] += 1
        if row.get("attempts_recorded") is True:
            attempts_recorded_true += 1
        elif row.get("attempts_recorded") is False:
            attempts_recorded_false += 1
        if row.get("kind") == "protected-reserve-attempt":
            excluded_protected_rows += 1

    construction_summary = {
        "records": construction["count"],
        "sealed_verdict_status_counts": dict(
            sorted(collections.Counter(str(item["sealed_verdict_status"]) for item in construction["records"]).items())
        ),
        "method_counts": dict(
            sorted(collections.Counter(str(item["method"]) for item in construction["records"]).items())
        ),
        "emitter_reproduces_true": sum(1 for item in construction["records"] if item["emitter_reproduces"]),
        "hand_choices_counts": dict(
            sorted(
                collections.Counter(
                    str(item["hand_choices_count"]) for item in construction["records"] if item["hand_choices_count"] is not None
                ).items()
            )
        ),
        "label": "committed_construction_record_outcomes_aggregate_only",
    }

    level4 = {
        "label": "observed_outcome_evidence_with_heuristic_fallback",
        "calibration_rule": {
            "min_unambiguous_samples": CALIBRATION_MIN_SAMPLES,
            "sample_unit": "one receipt citing exactly one coverage task whose status is official_accepted",
            "declared_scale": {
                "seconds_per_relative_unit": _q6(CALIBRATION_SECONDS_PER_RELATIVE_UNIT),
                "label": "declared_comparability_scale_not_measured",
            },
            "blend": {
                "formula": "calibrated_cost = 0.5 * heuristic_cost + 0.5 * (median_observed_elapsed_s / 600)",
                "weight_heuristic": _q6(CALIBRATION_BLEND_WEIGHT_HEURISTIC),
                "weight_observed": _q6(CALIBRATION_BLEND_WEIGHT_OBSERVED),
                "quantum": 0.001,
            },
            "below_threshold_rule": "keep heuristic cost and label heuristic_only_insufficient_samples or no observations",
        },
        "sources": {
            "marginal_cost_index": {
                "path": MARGINAL_COST_REL.as_posix(),
                "sha256": _sha256_file(marginal_cost_path),
            },
            "measured_receipts_verified": measured_receipts_count,
            "indexed_receipt_entries_total": len(measured),
            "excluded_non_measured_status_entries": len(measured) - measured_receipts_count,
            "measured_receipt_paths_sha256_verified": True,
            "observed_receipt_issuance_note": "Only receipts already indexed as measured in committed marginal-cost.json are read; their SHA-256 is verified against the committed index.",
            "construction_records": construction_summary,
            "sealed_results_csv": sealed_result_summaries,
            "kernel_attempt_budget_table": {
                "path": KERNEL_ATTEMPT_TABLE_REL.as_posix(),
                "sha256": _sha256_file(attempt_path),
                "rows": len(attempt_rows),
                "kind_counts": dict(sorted(kind_counts.items())),
                "outcome_counts": dict(sorted(outcome_counts.items())),
                "attempts_recorded_true": attempts_recorded_true,
                "attempts_recorded_false": attempts_recorded_false,
                "excluded_protected_outcome_rows_aggregate_only": excluded_protected_rows,
                "label": "committed_kernel_attempt_table_aggregate_only",
            },
        },
        "receipt_signature_classification": {
            "zero_task_receipts": {"count": len(zero_task_receipts), "paths": [item["path"] for item in zero_task_receipts]},
            "ambiguous_task_receipts": {
                "count": len(ambiguous_task_receipts),
                "paths": [item["path"] for item in ambiguous_task_receipts],
            },
            "non_accepted_task_receipts_excluded": {
                "count": len(non_accepted_task_receipts),
                "paths": [item["path"] for item in non_accepted_task_receipts],
            },
            "unmapped_capability_receipts": len(unmapped_capability_receipts),
        },
        "capability_costs": capability_costs,
        "calibrated_capabilities": calibrated_capabilities,
        "heuristic_only_capabilities": heuristic_only_capabilities,
        "primitive_cost_model": {
            primitive: {
                "heuristic_cost": PRIMITIVES[primitive]["heuristic_cost"],
                "effective_cost": PRIMITIVES[primitive]["heuristic_cost"],
                "effective_cost_label": "heuristic_not_measured_no_primitive_granularity_observations",
                "cost_calibrated": False,
                "sample_count": 0,
            }
            for primitive in PRIMITIVE_ORDER
        },
        "limitations": [
            "Observed receipt elapsed time is harness/session time for a whole receipt, not an isolated incremental cost of one capability.",
            "Receipt observations are attributed equally to every capability derived from the cited accepted task's public op/family mapping; a receipt is not split per capability.",
            "Repeated receipts for the same development task are not independent capability measurements; uncertainty ranges span min..max and may be dominated by retries.",
            "Capabilities below the sample threshold keep authored heuristic costs; no statistical calibration is claimed.",
            "Sealed-results CSV duration_s is short harness evaluation time and is reported for completeness only, not used to calibrate construction effort.",
            "Primitive sub-capabilities have no primitive-granularity observations and therefore remain heuristic.",
            "Protected reserve outcome rows are excluded from cost calibration and reported only as an aggregate excluded row count.",
        ],
        "not_a_claim": [
            "not a measured cost model or probability of success",
            "not a coverage, reserve, admission, kernel or soundness claim",
        ],
    }
    return level4, effective_costs


def _portfolio_requirement_groups(obligations: list[dict]) -> list[dict]:
    groups: dict[tuple, dict] = {}
    for item in obligations:
        caps = item["refined_parent_capabilities"]
        requirements: list[str] = []
        for cap in caps:
            if cap == "bound_derivation":
                requirements.extend(item["bound_derivation_primitives"])
            else:
                requirements.append(cap)
        requirements = sorted(set(requirements), key=lambda name: (
            0 if name in CAPABILITIES else 1,
            CAPABILITY_ORDER.index(name) if name in CAPABILITIES else PRIMITIVE_ORDER.index(name),
        ))
        if not requirements:
            raise FrontierError(f"{item['task']}: empty hypergraph requirement set")
        signature = (tuple(requirements),)
        family = item["family"] or "(unassigned)"
        entry = groups.setdefault(
            signature,
            {
                "requirements": requirements,
                "routes": [requirements],
                "model": "and_only",
                "obligation_count": 0,
                "by_arch": collections.Counter(),
                "by_family": collections.Counter(),
            },
        )
        entry["obligation_count"] += 1
        entry["by_arch"][item["arch"]] += 1
        entry["by_family"][family] += 1
    out: list[dict] = []
    for signature in sorted(groups):
        entry = groups[signature]
        out.append(
            {
                "requirement_signature": entry["requirements"],
                "routes": entry["routes"],
                "model": entry["model"],
                "obligation_count": entry["obligation_count"],
                "by_arch": dict(sorted(entry["by_arch"].items())),
                "_by_family": entry["by_family"],
            }
        )
    return out


def _item_sort_key(item: str) -> tuple:
    if item in CAPABILITIES:
        return (0, CAPABILITY_ORDER.index(item), item)
    if item in PRIMITIVES:
        return (1, PRIMITIVE_ORDER.index(item), item)
    return (2, 0, item)


def optimise_portfolio_for_budget(
    items: list[str],
    costs: dict[str, Fraction],
    requirement_groups: list[dict],
    budget: Fraction,
) -> dict:
    """Exact exhaustive optimiser for small item sets under AND/OR routes."""
    ordered_items = sorted(items, key=_item_sort_key)
    item_index = {item: index for index, item in enumerate(ordered_items)}
    compiled_groups = []
    for group in requirement_groups:
        routes = group.get("routes")
        if not routes:
            raise FrontierError("requirement group has no routes")
        compiled_routes = []
        for route in routes:
            mask = 0
            for requirement in route:
                if requirement not in item_index:
                    raise FrontierError(f"requirement item not selectable: {requirement}")
                mask |= 1 << item_index[requirement]
            compiled_routes.append(mask)
        compiled_groups.append((compiled_routes, int(group.get("obligation_count", 0)), group))
    best_unlocked = -1
    best_cost = Fraction(0)
    best_selection: tuple[str, ...] = tuple()
    total_cost = [Fraction(0)] * len(ordered_items)
    for index, item in enumerate(ordered_items):
        if item not in costs:
            raise FrontierError(f"missing cost for selectable item: {item}")
        total_cost[index] = costs[item]

    def evaluate(selected_mask: int) -> int:
        unlocked = 0
        for routes, count, _group in compiled_groups:
            if any((selected_mask & route) == route for route in routes):
                unlocked += count
        return unlocked

    def search(index: int, selected_mask: int, cost: Fraction, selected: tuple[str, ...]) -> None:
        nonlocal best_unlocked, best_cost, best_selection
        if cost > budget:
            return
        if index == len(ordered_items):
            unlocked = evaluate(selected_mask)
            candidate_selection = tuple(sorted(selected, key=_item_sort_key))
            if (
                unlocked > best_unlocked
                or (unlocked == best_unlocked and cost < best_cost)
                or (
                    unlocked == best_unlocked
                    and cost == best_cost
                    and candidate_selection < best_selection
                )
            ):
                best_unlocked = unlocked
                best_cost = cost
                best_selection = candidate_selection
            return
        search(index + 1, selected_mask, cost, selected)
        item = ordered_items[index]
        search(index + 1, selected_mask | (1 << index), cost + total_cost[index], selected + (item,))

    search(0, 0, Fraction(0), tuple())
    if best_unlocked < 0:
        best_unlocked = 0
    selected_set = set(best_selection)
    by_arch: collections.Counter[str] = collections.Counter()
    by_family: collections.Counter[str] = collections.Counter()
    for routes, count, group in compiled_groups:
        if any(
            all(item in selected_set for item in route)
            for route in group.get("routes", [])
        ):
            for arch, arch_count in (group.get("by_arch") or {}).items():
                by_arch[arch] += int(arch_count)
            for family, family_count in (group.get("_by_family") or {}).items():
                by_family[family] += int(family_count)
    return {
        "budget": _q6(budget),
        "budget_exact": str(budget),
        "selected_items": list(best_selection),
        "total_cost": _q6(best_cost),
        "total_cost_exact": str(best_cost),
        "unlocked_obligations": best_unlocked,
        "unlocked_by_arch": dict(sorted(by_arch.items())),
        "unlocked_by_family_top": [
            {"family": family, "obligations": count}
            for family, count in sorted(by_family.items(), key=lambda pair: (-pair[1], pair[0]))[:20]
        ],
    }


def _build_portfolio_document(
    obligations: list[dict],
    effective_costs: dict[str, Decimal],
    level4: dict,
    leverage_entries: list[dict],
) -> dict:
    requirement_groups = _portfolio_requirement_groups(obligations)
    required_items: set[str] = set()
    for group in requirement_groups:
        for route in group["routes"]:
            required_items.update(route)
    item_costs: dict[str, Fraction] = {}
    selectable_items: list[dict] = []
    for item in sorted(required_items, key=_item_sort_key):
        if item in CAPABILITIES:
            cost = effective_costs[item]
            cost_entry = level4["capability_costs"][item]
            cost_label = cost_entry["effective_cost_label"]
            cost_calibrated = bool(cost_entry["cost_calibrated"])
            kind = "capability"
            parent = None
            order = CAPABILITIES[item]["order"]
            heuristic_cost = CAPABILITIES[item]["heuristic_cost"]
            description = CAPABILITIES[item]["description"]
        elif item in PRIMITIVES:
            cost = effective_costs[item]
            cost_label = "heuristic_not_measured_no_primitive_granularity_observations"
            cost_calibrated = False
            kind = "primitive"
            parent = PRIMITIVES[item]["parent"]
            order = PRIMITIVES[item]["order"]
            heuristic_cost = PRIMITIVES[item]["heuristic_cost"]
            description = PRIMITIVES[item]["description"]
        else:
            raise FrontierError(f"unknown selectable item: {item}")
        item_costs[item] = Fraction(cost)
        selectable_items.append(
            {
                "id": item,
                "kind": kind,
                "parent": parent,
                "order": order,
                "description": description,
                "heuristic_cost": heuristic_cost,
                "effective_cost": _q6(cost),
                "effective_cost_label": cost_label,
                "cost_calibrated": cost_calibrated,
                "obligations_requiring": sum(1 for obligation in obligations if item in (
                    [cap for cap in obligation["refined_parent_capabilities"] if cap != "bound_derivation"]
                    + (obligation["bound_derivation_primitives"] if "bound_derivation" in obligation["refined_parent_capabilities"] else [])
                )),
            }
        )
    hypergraph_groups = [
        {
            "requirement_signature": group["requirement_signature"],
            "routes": group["routes"],
            "model": group["model"],
            "obligation_count": group["obligation_count"],
            "by_arch": group["by_arch"],
        }
        for group in requirement_groups
    ]
    or_group_count = sum(1 for group in requirement_groups if len(group["routes"]) > 1)
    portfolios = []
    for budget_value in PORTFOLIO_BUDGETS:
        result = optimise_portfolio_for_budget(
            sorted(required_items, key=_item_sort_key),
            item_costs,
            requirement_groups,
            Fraction(budget_value),
        )
        selected_set = set(result["selected_items"])
        equal_share_credit = Fraction(0)
        for obligation in obligations:
            requirements = set()
            for cap in obligation["refined_parent_capabilities"]:
                if cap == "bound_derivation":
                    requirements.update(obligation["bound_derivation_primitives"])
                else:
                    requirements.add(cap)
            if requirements:
                equal_share_credit += Fraction(len(requirements & selected_set), len(requirements))
        result["equal_share_single_item_credit_sum_if_ranked_independently"] = _q6(equal_share_credit)
        result["credit_label"] = "heuristic_equal_share_credit_not_measured"
        result["unlocked_fraction"] = _q6(Fraction(result["unlocked_obligations"], len(obligations)))
        result["optimality"] = "exact_exhaustive_search_within_budget_over_requirement_items"
        result["selection_basis"] = "max_unlocked_then_min_cost_then_lexicographic_item_order"
        portfolios.append(result)
    toy_example = {
        "label": "illustrative_synthetic_not_measured",
        "items": ["A", "B", "C"],
        "costs": {"A": 1, "B": 1, "C": 1},
        "obligations": [
            {"id": "t1", "requirements": ["A", "B"]},
            {"id": "t2", "requirements": ["A", "B"]},
            {"id": "t3", "requirements": ["C"]},
        ],
        "budget": 2,
        "single_item_equal_share_reach": {"A": 1.0, "B": 1.0, "C": 1.0},
        "single_item_ranked_pair": ["A", "C"],
        "single_item_ranked_pair_credit_sum": 2.0,
        "single_item_ranked_pair_unlocked": 1,
        "optimal_pair": ["A", "B"],
        "optimal_pair_unlocked": 2,
        "explanation": (
            "Single-capability equal-share reach credits 0.5 per obligation requiring {A,B}, so A and C each have reach 1.0; "
            "the top-two independent items {A,C} sum to 2.0 credited reach but jointly unlock only t3 (1 obligation), whereas "
            "the combination {A,B} unlocks both t1 and t2 (2 obligations). Partial credit over-counts progress under AND semantics."
        ),
    }
    document = {
        "schema": PORTFOLIO_SCHEMA,
        "task": EXTENSION_TASK,
        "label": PORTFOLIO_LABEL,
        "generated_by": "tools/coverage_frontier.py",
        "scope": "public_committed_metadata_only",
        "not_a_claim": [
            "no coverage change or closability claim",
            "no reserve spend or eligibility/admission claim",
            "portfolio costs are heuristic or partially calibrated, not measured guarantees",
            "no guarantee that selecting a capability or primitive removes a blocker",
        ],
        "definitions": {
            "and_or_semantics": (
                "Each obligation has a list of routes. A route is an AND set of selectable items and is complete when all its "
                "items are selected. An obligation unlocks when any route is complete (OR across routes). In the committed "
                "ledger every obligation has exactly one AND route; no OR alternatives are invented without committed evidence."
            ),
            "cost_units": "relative effort units; heuristic or partially calibrated from observed receipt elapsed time as labelled per item",
            "budgets": list(PORTFOLIO_BUDGETS),
            "selectable_items": list(item_costs),
            "item_cost_sources": {
                item: {
                    "effective_cost": _q6(effective_costs[item]),
                    "label": (
                        level4["capability_costs"][item]["effective_cost_label"]
                        if item in CAPABILITIES
                        else "heuristic_not_measured_no_primitive_granularity_observations"
                    ),
                }
                for item in sorted(item_costs, key=_item_sort_key)
            },
            "or_alternatives_justification": "none_found_in_committed_evidence_all_obligations_and_only",
        },
        "selectable_items": selectable_items,
        "hypergraph": {
            "obligation_nodes": len(obligations),
            "requirement_group_count": len(hypergraph_groups),
            "or_alternative_group_count": or_group_count,
            "requirement_groups": hypergraph_groups,
            "counts": {
                "obligations": len(obligations),
                "requirement_groups": len(hypergraph_groups),
                "or_alternative_groups": or_group_count,
                "selectable_items": len(item_costs),
                "and_routes": sum(len(group["routes"]) for group in requirement_groups),
            },
            "label": "declared_and_or_requirement_hypergraph_from_public_metadata",
        },
        "portfolios": portfolios,
        "single_capability_illustration": toy_example,
        "limitations": [
            "Cost units are relative effort units; calibrated entries blend declared heuristic units with observed receipt elapsed time using a declared 600 s/unit comparability scale and are not capability-isolated measurements.",
            "The greedy single-capability leverage formula credits partial shares to capabilities even when an AND requirement is incomplete.",
            "The optimiser is exact for the small selectable-item set; if the item set grows this exhaustive search should be replaced by a bounded method.",
        ],
    }
    return document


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
        for index, row in enumerate(tasks):
            if not isinstance(row, dict):
                raise FrontierError(f"malformed refusal row in {rel.as_posix()}")
            task = row.get("task")
            if not task:
                continue
            stage = str(row.get("stage", "unknown"))
            reason = str(row.get("reason", ""))
            line = _json_field_line(path, str(task), "reason")
            candidates[task].append(
                (
                    priority,
                    {
                        "stage": stage,
                        "reason_class": _reason_class(reason),
                        "caps": _overlay_caps_for_refusal(stage, reason),
                        "source": rel.as_posix(),
                        "field": f"tasks[{index}].reason",
                        "line": line,
                        "reason": reason,
                        "stage_inferred": False,
                    },
                )
            )

    for rel, priority in REFUSAL_CSV_SOURCES:
        path = root / rel
        rows_with_lines = _read_csv_with_lines(path)
        rows = [row for row, _line in rows_with_lines]
        source_records.append(
            {
                "path": rel.as_posix(),
                "sha256": _sha256_file(path),
                "rows": len(rows),
                "kind": "sealed_results_csv",
            }
        )
        for index, (row, line) in enumerate(rows_with_lines):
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
                        "field": f"rows[{index}].detail",
                        "line": line,
                        "reason": detail,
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
        line = _json_field_line(reserve3_path, str(task), "refusal_line")
        candidates[task].append(
            (
                98,
                {
                    "stage": stage,
                    "reason_class": _reason_class(str(refusal_line)),
                    "caps": _overlay_caps_for_refusal(stage, str(refusal_line)),
                    "source": RESERVE3_RESULT_REL.as_posix(),
                    "field": "emission.refusal_line",
                    "line": line,
                    "reason": str(refusal_line),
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
            "field": chosen["field"],
            "line": chosen["line"],
            "reason": chosen["reason"],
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
    with proof_open_guard_scope() as proof_guard:
        return _build_report_with_guard(root, proof_guard)


def _build_report_with_guard(
    root: Path, proof_guard: dict
) -> tuple[dict, dict, dict]:
    missing_inputs = [rel.as_posix() for rel in INPUT_FILES if not (root / rel).is_file()]
    if missing_inputs:
        raise FrontierError("missing input files: " + ", ".join(missing_inputs))
    input_paths = collect_input_paths(root)

    lattice_module, lattice_path = _load_lattice_module(root)
    rows, unsupported, accepted, summary, emission_rows = _load_coverage(root)
    coverage_rows_by_task = {row["task"]: row for row in rows}
    coverage_lines = _coverage_task_lines(root / COVERAGE_REL)
    overlay, overlay_meta = load_refusal_overlay(root)
    population_metadata = _load_population_metadata(root)
    auxiliary = _auxiliary_blockers(population_metadata)
    public_moduli = _load_public_moduli(root)
    observation_evidence = _load_observation_evidence(
        root, {row["task"] for row in unsupported}
    )
    construction = _load_construction_records(root)
    level4, effective_costs = _load_level4_calibration(
        root, lattice_module, coverage_rows_by_task, construction, public_moduli
    )

    input_digests = {}
    for rel in input_paths:
        path = root / rel
        input_digests[rel.as_posix()] = {
            "sha256": _sha256_file(path),
            "bytes": path.stat().st_size,
        }
    input_digests[LATTICE_TOOL_REL.as_posix()] = {
        "sha256": _sha256_file(lattice_path),
        "bytes": lattice_path.stat().st_size,
    }
    nonword_symbols = public_moduli["nonword_aligned_symbols"]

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
    primitive_tasks: dict[str, list[str]] = {primitive: [] for primitive in PRIMITIVE_ORDER}
    primitive_by_arch: dict[str, collections.Counter[str]] = {
        primitive: collections.Counter() for primitive in PRIMITIVE_ORDER
    }
    primitive_by_family: dict[str, collections.Counter[str]] = {
        primitive: collections.Counter() for primitive in PRIMITIVE_ORDER
    }
    primitive_by_op: dict[str, collections.Counter[str]] = {
        primitive: collections.Counter() for primitive in PRIMITIVE_ORDER
    }
    family_counts: dict[str, dict] = {}
    arch_counts = collections.Counter()
    refusal_overlay_stage_counts = collections.Counter()
    refusal_overlay_rows = 0
    diagnostic_failure_kind_counts: collections.Counter[str] = collections.Counter()
    diagnostic_parsed_shape_counts: collections.Counter[str] = collections.Counter()
    diagnostic_requested_token_counts: collections.Counter[str] = collections.Counter()
    parent_addition_counts: collections.Counter[str] = collections.Counter()
    diagnostic_rule_counts: collections.Counter[str] = collections.Counter()
    primitive_rule_counts: collections.Counter[str] = collections.Counter()
    diagnostic_primitive_rule_counts: collections.Counter[str] = collections.Counter()
    obligations_with_diagnostic_evidence = 0
    obligations_with_diagnostic_refinement = 0
    obligations_with_parent_additions = 0
    refinement_records_total = 0
    baseline_bound_obligations = 0
    refined_bound_obligations = 0
    fallback_obligations = 0

    for row in sorted(unsupported, key=lambda r: r["task"]):
        task = row["task"]
        arch = row["arch"]
        op = row["op"]
        family = row["family"]
        family_key = family or "(unassigned)"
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
            signature = _extract_structural_signature(
                stage=overlay_entry["stage"],
                reason_class=overlay_entry["reason_class"],
                reason=overlay_entry["reason"],
                source_path=overlay_entry["source"],
                source_field=overlay_entry["field"],
                source_line=overlay_entry["line"],
                stage_inferred=overlay_entry["stage_inferred"],
            )
        else:
            overlay_caps = []
            signature = None
        combined = sorted(set(derived) | set(overlay_caps), key=CAPABILITY_ORDER.index)
        if not combined:
            raise FrontierError(f"{task}: no missing capability classified")
        unknown_frontier = set(combined) - set(CAPABILITIES)
        if unknown_frontier:
            raise FrontierError(f"{task}: unknown frontier capability {sorted(unknown_frontier)}")
        refinement_provenance: list[dict] = []
        additions = _diagnostic_parent_additions(signature)
        refined_parent = set(combined)
        if signature is not None:
            obligations_with_diagnostic_evidence += 1
            diagnostic_failure_kind_counts[signature["failure_kind"]] += 1
            if signature["parsed_shape"]:
                diagnostic_parsed_shape_counts[signature["parsed_shape"]] += 1
            for token in signature["requested_tokens"]:
                diagnostic_requested_token_counts[token] += 1
            refinement_provenance.append(
                {
                    "target": {"kind": "diagnostic_signature"},
                    "rule": "diagnostic_signature_extraction",
                    "source": signature["source"],
                }
            )
        for cap, rule in additions:
            if cap not in refined_parent:
                refined_parent.add(cap)
                parent_addition_counts[cap] += 1
                diagnostic_rule_counts[rule] += 1
                obligations_with_parent_additions += 1
                refinement_provenance.append(
                    {
                        "target": {"kind": "parent_capability", "capability": cap},
                        "rule": rule,
                        "source": signature["source"],
                    }
                )
        refined_parent_sorted = sorted(refined_parent, key=CAPABILITY_ORDER.index)
        if "bound_derivation" in combined:
            baseline_bound_obligations += 1
        if "bound_derivation" in refined_parent_sorted:
            refined_bound_obligations += 1
        primitives: list[str] = []
        decomposition_rules: list[str] = []
        if "bound_derivation" in refined_parent_sorted:
            selection = _select_bound_primitives(
                op, family, set(refined_parent_sorted), signature, nonword_symbols
            )
            primitives = selection["primitives"]
            coverage_source = {
                "path": COVERAGE_REL.as_posix(),
                "field": "op,family",
                "line": coverage_lines.get(task),
            }
            if coverage_source["line"] is None:
                raise FrontierError(f"{task}: missing coverage provenance line")
            for rule, primitive in selection["metadata_rules"]:
                decomposition_rules.append(rule)
                primitive_rule_counts[rule] += 1
                refinement_provenance.append(
                    {
                        "target": {"kind": "primitive", "capability": "bound_derivation", "primitive": primitive},
                        "rule": rule,
                        "source": coverage_source,
                    }
                )
            for rule, primitive in selection["diagnostic_rules"]:
                decomposition_rules.append(rule)
                diagnostic_primitive_rule_counts[rule] += 1
                refinement_provenance.append(
                    {
                        "target": {"kind": "primitive", "capability": "bound_derivation", "primitive": primitive},
                        "rule": rule,
                        "source": signature["source"],
                    }
                )
            if not primitives:
                raise FrontierError(f"{task}: bound_derivation has no primitive sub-capabilities")
            if "rule_fallback_core_bound" in decomposition_rules:
                fallback_obligations += 1
            for primitive in primitives:
                primitive_tasks[primitive].append(task)
                primitive_by_arch[primitive][arch] += 1
                primitive_by_family[primitive][family_key] += 1
                primitive_by_op[primitive][op] += 1
        if signature is not None and refinement_provenance:
            obligations_with_diagnostic_refinement += 1
        refinement_records_total += len(refinement_provenance)
        share = Fraction(1, len(combined))
        for cap in combined:
            capability_tasks[cap].append(task)
            capability_by_arch[cap][arch] += 1
            capability_by_family[cap][family_key] += 1
            capability_by_op[cap][op] += 1
        arch_counts[arch] += 1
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
                "refined_parent_capabilities": refined_parent_sorted,
                "bound_derivation_primitives": primitives,
                "decomposition_rules": sorted(set(decomposition_rules)),
                "diagnostic_evidence": signature,
                "refinement_provenance": refinement_provenance,
                "heuristic_probability_share": _q6(share),
            }
        )

    # Validate edge consistency and duplicates.
    if len({row["task"] for row in obligations}) != len(obligations):
        raise FrontierError("duplicate obligation task id in frontier")
    if len(unsupported) != len(obligations):
        raise FrontierError("not every unsupported obligation classified")
    if baseline_bound_obligations != len(capability_tasks["bound_derivation"]):
        raise FrontierError("bound_derivation baseline rollup disagrees")
    primitive_union = {task for primitive in PRIMITIVE_ORDER for task in primitive_tasks[primitive]}
    refined_bound_tasks = {
        obligation["task"]
        for obligation in obligations
        if "bound_derivation" in obligation["refined_parent_capabilities"]
    }
    if primitive_union != refined_bound_tasks:
        raise FrontierError("primitive rollup does not match refined bound_derivation obligations")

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

    primitive_to_obligations = {
        primitive: sorted(primitive_tasks[primitive]) for primitive in PRIMITIVE_ORDER
    }
    primitive_counts_by_name = {}
    for primitive in PRIMITIVE_ORDER:
        primitive_counts_by_name[primitive] = {
            "obligations": len(primitive_tasks[primitive]),
            "by_arch": {
                arch: primitive_by_arch[primitive].get(arch, 0)
                for arch in sorted(arch_counts)
            },
            "distinct_families": len(primitive_by_family[primitive]),
            "distinct_ops": len(primitive_by_op[primitive]),
            "families_top": [
                {"family": family, "obligations": count}
                for family, count in sorted(
                    primitive_by_family[primitive].items(), key=lambda item: (-item[1], item[0])
                )[:10]
            ],
        }
    graph_document["primitive_nodes"] = [
        {
            "id": primitive,
            "kind": "primitive_capability",
            "parent": PRIMITIVES[primitive]["parent"],
            "order": PRIMITIVES[primitive]["order"],
            "description": PRIMITIVES[primitive]["description"],
            "heuristic_cost": PRIMITIVES[primitive]["heuristic_cost"],
            "heuristic_cost_label": "heuristic_not_measured",
            "direct_blocked_obligations": len(primitive_tasks[primitive]),
        }
        for primitive in PRIMITIVE_ORDER
    ]
    graph_document["primitive_edges"] = [
        {
            "from": PRIMITIVES[primitive]["parent"],
            "to": primitive,
            "kind": "declared_and_decomposition",
            "measured": False,
            "label": "declared_not_measured",
        }
        for primitive in PRIMITIVE_ORDER
    ]
    graph_document["primitive_to_obligations"] = primitive_to_obligations
    graph_document["counts"].update(
        {
            "primitive_nodes": len(PRIMITIVE_ORDER),
            "primitive_decomposition_edges": len(PRIMITIVE_ORDER),
            "primitive_obligation_edges": sum(len(v) for v in primitive_to_obligations.values()),
        }
    )

    primitive_section = {
        "label": "declared_bound_derivation_primitive_decomposition_with_parent_rollup",
        "parent_capability": "bound_derivation",
        "vocabulary": {
            primitive: {
                "order": PRIMITIVES[primitive]["order"],
                "parent": PRIMITIVES[primitive]["parent"],
                "description": PRIMITIVES[primitive]["description"],
                "heuristic_cost": PRIMITIVES[primitive]["heuristic_cost"],
                "heuristic_cost_label": "heuristic_not_measured",
            }
            for primitive in PRIMITIVE_ORDER
        },
        "mapping_rules": PRIMITIVE_MAPPING_RULES,
        "baseline_parent_obligations": baseline_bound_obligations,
        "refined_parent_obligations": refined_bound_obligations,
        "obligations_with_primitives": len(primitive_union),
        "primitive_membership_incidences": sum(
            len(obligation["bound_derivation_primitives"]) for obligation in obligations
        ),
        "rollup": {
            "primitive_parent": "bound_derivation",
            "union_of_primitive_obligations_equals_refined_parent_obligations": primitive_union == refined_bound_tasks,
            "baseline_parent_preserved_in_counts_by_capability": True,
            "baseline_parent_preserved_in_obligation_missing_capabilities": True,
            "no_double_count_note": (
                "counts.by_capability reports the baseline parent capability membership unchanged; "
                "primitive memberships are reported separately and roll up to bound_derivation. "
                "An obligation's parent bound_derivation incidence is counted once; its primitive "
                "incidences are additional detail and are never added to capability_membership_incidences."
            ),
        },
        "fallback_obligations": fallback_obligations,
        "rule_application_counts": dict(sorted(primitive_rule_counts.items())),
        "diagnostic_rule_application_counts": dict(sorted(diagnostic_primitive_rule_counts.items())),
        "counts_by_primitive": primitive_counts_by_name,
        "labels": {
            "primitives": "declared_sub_capabilities_derived_from_public_op_family_and_generic_refusal_signatures",
            "heuristic_costs": "heuristic_not_measured",
            "counts": "measured_public_ledger_incidence_counts",
        },
    }

    level2_section = {
        "label": "diagnostic_refinement_level2_from_committed_refusal_and_construction_evidence",
        "sources": {
            "refusal_classification_sources": overlay_meta["sources"],
            "observation_refusal_sources": {
                "count": len(observation_evidence["sources"]),
                "rows": observation_evidence["rows"],
                "unsupported_tasks_affected": observation_evidence["unsupported_tasks_affected"],
                "failure_kind_counts_in_observations": observation_evidence["failure_kind_counts_in_observations"],
                "parsed_shape_counts_in_observations": observation_evidence["parsed_shape_counts_in_observations"],
                "requested_token_counts_in_observations": observation_evidence["requested_token_counts_in_observations"],
                "records": observation_evidence["sources"],
                "label": observation_evidence["label"],
            },
            "construction_record_sources": construction["sources"],
        },
        "obligations_with_diagnostic_evidence": obligations_with_diagnostic_evidence,
        "obligations_with_diagnostic_refinement_records": obligations_with_diagnostic_refinement,
        "failure_kind_counts": dict(sorted(diagnostic_failure_kind_counts.items())),
        "parsed_shape_counts": dict(sorted(diagnostic_parsed_shape_counts.items())),
        "requested_token_counts": dict(sorted(diagnostic_requested_token_counts.items())),
        "parent_capability_addition_counts": dict(sorted(parent_addition_counts.items())),
        "parent_capability_additions_total": sum(parent_addition_counts.values()),
        "obligations_with_parent_additions": obligations_with_parent_additions,
        "diagnostic_parent_rule_counts": dict(sorted(diagnostic_rule_counts.items())),
        "refinement_records_total": refinement_records_total,
        "provenance_rule": (
            "Every diagnostic refinement record carries source path + field + line; metadata decomposition rules "
            "carry the coverage.csv row line and op,family fields. Raw refusal text and target-specific addresses "
            "are not emitted; only generic structural signatures are retained."
        ),
        "labels": {
            "failure_kind_counts": "derived_generic_structural_signature_counts",
            "parsed_shape_counts": "derived_generic_structural_shape_counts",
            "parent_additions": "evidence_supported_additions_to_refined_parent_classification",
            "baseline_missing_capabilities": "unchanged_parent_baseline_for_existing_consumers",
            "human_proof_access": "none",
        },
    }

    portfolio_document = _build_portfolio_document(
        obligations,
        effective_costs,
        level4,
        leverage_entries,
    )
    level3_section = {
        "label": "and_or_hypergraph_and_portfolio_summary_level3",
        "document_path": DEFAULT_PORTFOLIO.as_posix(),
        "schema": PORTFOLIO_SCHEMA,
        "hypergraph_counts": portfolio_document["hypergraph"]["counts"],
        "selectable_item_count": len(portfolio_document["selectable_items"]),
        "or_alternatives_justification": portfolio_document["definitions"]["or_alternatives_justification"],
        "portfolios": [
            {
                "budget": item["budget"],
                "selected_items": item["selected_items"],
                "total_cost": item["total_cost"],
                "unlocked_obligations": item["unlocked_obligations"],
                "unlocked_fraction": item["unlocked_fraction"],
                "equal_share_single_item_credit_sum_if_ranked_independently": item[
                    "equal_share_single_item_credit_sum_if_ranked_independently"
                ],
                "optimality": item["optimality"],
                "selection_basis": item["selection_basis"],
            }
            for item in portfolio_document["portfolios"]
        ],
        "single_capability_illustration": portfolio_document["single_capability_illustration"],
        "labels": {
            "costs": "heuristic_or_partially_calibrated_as_labelled_per_item",
            "and_or_semantics": "declared_and_or_hypergraph_from_public_metadata",
            "illustrative_example": "illustrative_synthetic_not_measured",
            "portfolio_optimality": "exact_exhaustive_search_over_requirement_items_within_declared_budget",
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
            "no calibrated cost is a measured guarantee or probability of success",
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
            "primitive_capabilities": {
                primitive: {
                    "order": PRIMITIVES[primitive]["order"],
                    "parent": PRIMITIVES[primitive]["parent"],
                    "description": PRIMITIVES[primitive]["description"],
                    "heuristic_cost": PRIMITIVES[primitive]["heuristic_cost"],
                    "heuristic_cost_label": "heuristic_not_measured",
                }
                for primitive in PRIMITIVE_ORDER
            },
            "primitive_mapping_rule_ids": [rule["rule"] for rule in PRIMITIVE_MAPPING_RULES],
            "public_modulus_structure": public_moduli,
            "missing_capability_rule": (
                "Base set = legacy lattice capabilities derived from coverage.csv op/family via "
                "tools/coverage_lattice.py, mapped through legacy_lattice_capability_map; "
                "committed per-task refusal classifications (if any) union additional "
                "stage-specific capabilities; every unsupported row receives a non-empty set. "
                "Level 2 adds refined_parent_capabilities and bound_derivation primitives without "
                "changing the baseline missing_capabilities used by existing consumers."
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
        "capability_portfolio": portfolio_document,
        "level2_diagnostic_refinement": level2_section,
        "primitive_decomposition": primitive_section,
        "level3_hypergraph_portfolio": level3_section,
        "level4_calibrated_costs": level4,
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
            "per_target_protected_ids_emitted_in_portfolio": False,
            "used_for_diagnostic_refinement": False,
            "used_for_calibrated_costs": False,
            "caveat": (
                "Protected reserve populations are reported only as aggregate committed snapshots. "
                "Reserve membership and query-shape class are not inputs to the heuristic weights, "
                "costs, diagnostic refinements, decomposition, hypergraph requirements, portfolio selection "
                "or ranking. The ranking is over aggregate public ledger metadata; any overlap "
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
            "Level 2 diagnostic refinement uses generic structural signatures derived from committed public refusal metadata (census/result files and observation refusal records) plus committed construction records; raw refusal text is not emitted, no protected membership metadata is used, and no human proof file was opened.",
            "bound_derivation is decomposed into eight declared primitive sub-capabilities; the baseline parent membership and counts.by_capability are preserved, and primitive incidences roll up to bound_derivation without being added to capability_membership_incidences.",
            "Level 3 AND/OR semantics are explicit: in the committed ledger every obligation has one AND route; OR alternatives are supported by the optimiser and tests but are not invented where committed evidence does not justify them. Portfolio costs are heuristic or partially calibrated as labelled per item.",
            "Level 4 calibration blends authored heuristic costs with observed committed receipt elapsed time only for capabilities with at least five unambiguous single-accepted-task receipt observations, using a declared 600 s/relative-unit comparability scale; those observations share task-level harness time and are not capability-isolated measurements. All other capabilities and all primitives keep heuristic labels.",
            "Protected population membership metadata is aggregate-only and excluded from diagnostic refinement, cost calibration, hypergraph requirements and rankings; the metamorphic noninterference proof is a separate generated artifact research/axis-a/coverage-frontier-metamorphic.json.",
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
    level2 = report["level2_diagnostic_refinement"]
    lines.append("## Level 2 diagnostic refinement (from committed refusal/refusal-observation evidence)")
    lines.append("")
    lines.append(f"- Obligations with a generic structural diagnostic signature: "
                 f"**{level2['obligations_with_diagnostic_evidence']}**.")
    lines.append(f"- Commitment-preserving refinement records: {level2['refinement_records_total']}; "
                 f"obligations with parent-capability additions: {level2['obligations_with_parent_additions']} "
                 f"(total additions: {level2['parent_capability_additions_total']}).")
    lines.append("- Failure kinds: " + (', '.join(
        f"`{key}`={value}" for key, value in level2['failure_kind_counts'].items()) or "none") + ".")
    lines.append("- Parsed shapes: " + (', '.join(
        f"`{key}`={value}" for key, value in level2['parsed_shape_counts'].items()) or "none") + ".")
    obs_src = level2["sources"]["observation_refusal_sources"]
    lines.append(f"- Observation refusal files discovered and checked: {obs_src['count']}; rows: {obs_src['rows']}; "
                 f"unsupported tasks affected: {obs_src['unsupported_tasks_affected']}.")
    lines.append(f"- Construction records checked: {len(level2['sources']['construction_record_sources'])}; "
                 "their provenance is in the JSON report.")
    lines.append("")
    lines.append("Every refinement record carries source path, field and line provenance in the JSON report; "
                 "only generic structural signatures are retained (no raw refusal text or target-specific addresses).")
    lines.append("")
    primitive = report["primitive_decomposition"]
    lines.append("## Capability decomposition: bound_derivation primitives")
    lines.append("")
    lines.append(f"- Baseline parent obligations: **{primitive['baseline_parent_obligations']}**; "
                 f"refined parent obligations: **{primitive['refined_parent_obligations']}**; "
                 f"obligations with at least one primitive: **{primitive['obligations_with_primitives']}**.")
    lines.append(f"- Primitive membership incidences (not disjoint, separate from parent counts): "
                 f"{primitive['primitive_membership_incidences']}.")
    lines.append(f"- Rollup union matches refined bound_derivation obligations: "
                 f"{primitive['rollup']['union_of_primitive_obligations_equals_refined_parent_obligations']}; "
                 f"fallback obligations: {primitive['fallback_obligations']}.")
    lines.append("")
    lines.append("| primitive | heuristic cost | obligations | arm | x86 | distinct families | description |")
    lines.append("|---|---:|---:|---:|---:|---:|---|")
    for primitive_name in PRIMITIVE_ORDER:
        pentry = primitive["vocabulary"][primitive_name]
        pcount = primitive["counts_by_primitive"][primitive_name]
        lines.append(
            f"| `{primitive_name}` | {pentry['heuristic_cost']} | {pcount['obligations']} | "
            f"{pcount['by_arch'].get('arm', 0)} | {pcount['by_arch'].get('x86', 0)} | "
            f"{pcount['distinct_families']} | {pentry['description']} |"
        )
    lines.append("")
    lines.append("Primitive costs are authored heuristic relative units; the parent rollup is preserved and primitive "
                 "incidences are not double-counted in `capability_membership_incidences`.")
    lines.append("")
    level3 = report["level3_hypergraph_portfolio"]
    portfolio = report["capability_portfolio"]
    lines.append("## Level 3 AND/OR hypergraph and portfolio optimiser")
    lines.append("")
    hc = level3["hypergraph_counts"]
    lines.append(f"- Obligation nodes: **{hc['obligations']}** in {hc['requirement_groups']} requirement groups; "
                 f"OR-alternative groups: {hc['or_alternative_groups']}; selectable items: {hc['selectable_items']}.")
    lines.append("- Semantics: each obligation has AND requirement routes; it unlocks only when all items of at least "
                 "one route are selected. Committed evidence justifies no OR alternatives, so all real obligations are AND-only.")
    lines.append("")
    lines.append("| budget | cost | selected items | unlocked obligations | unlocked fraction | equal-share credit sum |")
    lines.append("|---:|---:|---|---:|---:|---:|")
    for entry in level3["portfolios"]:
        lines.append(
            f"| {entry['budget']} | {entry['total_cost']:.3f} | "
            + ", ".join(f"`{item}`" for item in entry["selected_items"])
            + f" | {entry['unlocked_obligations']} | {entry['unlocked_fraction']:.6f} | "
            f"{entry['equal_share_single_item_credit_sum_if_ranked_independently']:.6f} |"
        )
    lines.append("")
    toy = level3["single_capability_illustration"]
    lines.append("### Illustrative single-capability leverage over-count "
                 f"(`{toy['label']}`)")
    lines.append("")
    lines.append(f"- Items/costs: {toy['costs']}; obligations: {toy['obligations']}; budget: {toy['budget']}.")
    lines.append(f"- Independent equal-share reach: {toy['single_item_equal_share_reach']}; "
                 f"top pair {toy['single_item_ranked_pair']} sums to credit {toy['single_item_ranked_pair_credit_sum']} "
                 f"but unlocks {toy['single_item_ranked_pair_unlocked']}; optimal pair {toy['optimal_pair']} "
                 f"unlocks {toy['optimal_pair_unlocked']}.")
    lines.append("- " + toy["explanation"])
    lines.append("")
    lines.append("This example is synthetic and illustrative, not a measured ledger result. Portfolio costs are "
                 "heuristic or partially calibrated as labelled per item, and the optimiser is exhaustive over the "
                 "small selectable item set.")
    lines.append("")
    level4 = report["level4_calibrated_costs"]
    lines.append("## Level 4 calibrated costs from committed outcome observations")
    lines.append("")
    lines.append(f"- Measured receipts indexed and SHA-256 verified: "
                 f"**{level4['sources']['measured_receipts_verified']}**; calibration threshold: "
                 f"{level4['calibration_rule']['min_unambiguous_samples']} unambiguous single accepted-task receipts.")
    lines.append(f"- Calibrated capabilities: {', '.join(f'`{x}`' for x in level4['calibrated_capabilities']) or 'none'}; "
                 f"heuristic-only capabilities: {', '.join(f'`{x}`' for x in level4['heuristic_only_capabilities']) or 'none'}.")
    lines.append("- Declared comparability scale: "
                 f"{level4['calibration_rule']['declared_scale']['seconds_per_relative_unit']} s per relative unit "
                 f"(`{level4['calibration_rule']['declared_scale']['label']}`).")
    lines.append("")
    lines.append("| capability | heuristic | samples | observed median elapsed_s | calibrated | effective | label |")
    lines.append("|---|---:|---:|---:|---:|---:|---|")
    for cap in CAPABILITY_ORDER:
        centry = level4["capability_costs"][cap]
        median = centry["observed_elapsed_s"]["median"] if centry["observed_elapsed_s"] else None
        calibrated = centry["calibrated_cost"]
        lines.append(
            f"| `{cap}` | {centry['heuristic_cost']} | {centry['sample_count']} | "
            f"{median if median is not None else '—'} | "
            f"{calibrated if calibrated is not None else '—'} | {centry['effective_cost']} | "
            f"`{centry['effective_cost_label']}` |"
        )
    lines.append("")
    lines.append("Observed receipt elapsed time is whole-receipt harness time shared across the cited task's capabilities; "
                 "it is not a capability-isolated measurement. Sparse capabilities and all primitives keep heuristic labels, "
                 "and no statistical calibration is claimed. Limitations are recorded in the JSON report.")
    lines.append("")
    lines.append("The metamorphic noninterference proof for protected-population membership is generated as "
                 "`research/axis-a/coverage-frontier-metamorphic.json`.")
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
                 f"{protected['used_for_leverage_weights_or_costs']}; used for diagnostic refinement: "
                 f"{protected['used_for_diagnostic_refinement']}; used for calibrated costs: "
                 f"{protected['used_for_calibrated_costs']}; per-target protected ids emitted in leverage: "
                 f"{protected['per_target_protected_ids_emitted_in_leverage']}; in portfolio: "
                 f"{protected['per_target_protected_ids_emitted_in_portfolio']}.")
    lines.append("- Individual reserve/protected target identities and query-shape classes are not "
                 "used to tune weights, costs, refinements, hypergraph requirements or priorities and must not be "
                 "read as constructor-development hints.")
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


def write_outputs(
    root: Path,
    report: dict,
    graph: dict,
    out_json: Path,
    out_md: Path,
    out_graph: Path,
    out_portfolio: Path = DEFAULT_PORTFOLIO,
) -> None:
    targets = [
        (root / out_json, render_json(report)),
        (root / out_md, render_markdown(report)),
        (root / out_graph, render_json(graph)),
        (root / out_portfolio, render_json(report["capability_portfolio"])),
    ]
    for path, text in targets:
        path.parent.mkdir(parents=True, exist_ok=True)
        tmp = path.with_name(f".{path.name}.tmp.{os.getpid()}")
        tmp.write_text(text, encoding="utf-8")
        os.replace(tmp, path)


def check_outputs(
    root: Path,
    report: dict,
    graph: dict,
    out_json: Path,
    out_md: Path,
    out_graph: Path,
    out_portfolio: Path = DEFAULT_PORTFOLIO,
) -> list[str]:
    problems: list[str] = []
    expected = [
        (root / out_json, render_json(report)),
        (root / out_md, render_markdown(report)),
        (root / out_graph, render_json(graph)),
        (root / out_portfolio, render_json(report["capability_portfolio"])),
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
    parser.add_argument("--out-portfolio", default=str(DEFAULT_PORTFOLIO))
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
        out_portfolio = Path(args.out_portfolio)
        if args.check:
            problems = check_outputs(root, report, graph, out_json, out_md, out_graph, out_portfolio)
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
        write_outputs(root, report, graph, out_json, out_md, out_graph, out_portfolio)
        c = report["counts"]
        top = report["leverage"]["entries"][0] if report["leverage"]["entries"] else None
        print(
            "coverage_frontier: wrote "
            f"{out_json} {out_md} {out_graph} {out_portfolio}"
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
