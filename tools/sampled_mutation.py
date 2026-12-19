#!/usr/bin/env python3
"""Deterministic sampled mutation testing over the 246 self-contained accepted rows (T11.119.8).

This tool extends the single-row mutation harness (``tools/mutation_harness.py``)
to a pre-registered, deterministic, stratified sample of the strict
self-containment-admitted population reported by
``research/axis-a/self-containment-admission-status.json`` (246 rows; the 33
pending-repair/unbound rows are excluded).

Selection
---------
The sample rule is fixed and depends only on committed metadata
(architecture, operation class, provenance, construction kind) and a fixed
seed string.  It never looks at mutation outcomes:

* population: the 246 rows with ``strict_admission_eligible=True`` and
  ``classification == "self_contained_accepted"``;
* strata: ``(arch, op_class, provenance, construction_kind)``;
* allocation: ``quota_s = sample_size * N_s / N``, each stratum receives
  ``max(1, floor(quota_s))``, then deterministic surplus/remainder adjustment
  reaches exactly ``sample_size``;
* within-stratum order: ascending ``sha256(seed + "|" + task)`` (ties by task),
  taking the first ``n_s`` rows.

Every sampled row is evaluated at the specification level (two statement
mutants: weakened conclusion, loosened precondition) and, where the bounded
straight-line ARM concrete model and source/object inputs support it, at the
instruction level (drop / flip / swap mutants from ``tools/mutation_harness.py``).
Rows whose architecture, parser or concrete model is unsupported, or whose
concrete specification oracle is not derived, are recorded as honest
refusals/blockers and excluded from the score denominators.  Refusals are never
counted as kills and surviving mutants are kept as explicit defect-ledger
entries.

Safety
------
Human proof trees (``.bench/s2n-bignum/*/proofs``, ``.bench/ml_files``,
``.bench/toplevel-thms/*.ml``) are refused before any read by the shared
path guard.  Only committed evidence and non-proof s2n-bignum sources/objects
are read.  The concrete counterexample search is a bounded development oracle,
never a proof: ``proves_correct`` is always false.  All outputs are canonical
JSON (sorted keys) so ``--check`` can verify byte-for-byte determinism.

Usage
-----
    python3 tools/sampled_mutation.py sample --out research/experiments/xcii772/sample.json
    python3 tools/sampled_mutation.py sample --check research/experiments/xcii772/sample.json
    python3 tools/sampled_mutation.py run --out-dir research/experiments/xcii772
    python3 tools/sampled_mutation.py run --check --out-dir research/experiments/xcii772
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import io
import json
import math
import os
import random
import re
import subprocess
import sys
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(HERE))

import concrete_counterexample as cc  # noqa: E402
import mutation_harness as mh  # noqa: E402

TASK = "T11.119.8"
SCHEMA_SAMPLE = "tekmerion.sampled-mutation-sample/v1"
SCHEMA_RESULTS = "tekmerion.sampled-mutation-results/v1"
SCHEMA_REPORT = "tekmerion.sampled-mutation-report/v1"
SCHEMA_BINDING = "tekmerion.sampled-mutation-binding-manifest/v1"
SEED = "T11.119.8:xcii772:seed-v1"
DEFAULT_SAMPLE_SIZE = 48
MUTATION_SEED = 77211908
RANDOM_CASES = 32

ADMISSION_PATH = ROOT / "research/axis-a/self-containment-admission-status.json"
COVERAGE_PATH = ROOT / "research/axis-a/coverage.csv"
EXPECTED_STATEMENTS_PATH = ROOT / "research/axis-a/expected-statements.csv"
OBSERVATIONS_DIR = ROOT / "research/axis-a/observations"
BINDING_SCRIPT = HERE / "sealed_capture_binding.sh"
S2N_INCLUDE = ROOT / ".bench/s2n-bignum/include"
DEFAULT_WORK_DIR = ROOT / ".bench/xcii772/work"

MASK64 = (1 << 64) - 1

OP_CLASSES = {
    "addsub": (
        "add", "sub", "optadd", "optsub", "modadd", "modsub", "moddouble",
        "modoptneg", "double", "triple", "neg", "optneg",
    ),
    "mulmont": (
        "mul", "sqr", "muladd10", "cmadd", "madd", "montmul", "montsqr",
        "demont", "deamont",
    ),
    "modhalf": ("mod", "half"),
    "mux": ("mux",),
    "word": (
        "word", "bitsize", "clz", "ctz", "nonzero", "iszero", "even", "odd",
        "digit", "digitsize", "cld", "ctd", "copy", "pow2", "shl", "shr",
    ),
    "compare": ("eq", "ge", "gt", "le", "lt", "of"),
    "endian": ("bigendian", "littleendian", "fromlebytes", "tolebytes"),
}

# Modulus constants are expressions derived from widely published definitions;
# each value is cross-checked against the cited committed file in tests.
MODULI = {
    "p_25519": {
        "value": (1 << 255) - 19,
        "source": "research/receipts/ix57/probe_stamps.ml",
    },
    "p_256": {
        "value": (1 << 256) - (1 << 224) + (1 << 192) + (1 << 96) - 1,
        "source": "tools/csat_bridge.ml",
    },
    "p_256k1": {
        "value": (1 << 256) - (1 << 32) - 977,
        "source": "research/receipts/xcii584-demont-p256k1-replay.md",
    },
    "p_384": {
        "value": (1 << 384) - (1 << 128) - (1 << 96) + (1 << 32) - 1,
        "source": "research/receipts/xcii727-sealed-clean-tomont-reclose.md",
    },
    "p_521": {
        "value": (1 << 521) - 1,
        "source": "research/receipts/xcii727-sealed-clean-tomont-reclose.md",
    },
    "p_sm2": {
        "value": (1 << 256) - (1 << 224) - (1 << 96) + (1 << 64) - 1,
        "source": "research/receipts/xcii565-demont-replay.md",
    },
    "m_25519": {
        "value": 0x80000000000000000000000000000000A6F7CEF517BCE6B2C09318D2E7AE9F68,
        "source": "tools/x25_moduli_extra.ml",
    },
    "n_256k1": {
        "value": (1 << 256) - 432420386565659656852420866394968145599,
        "source": "tools/x25_moduli_extra.ml",
    },
    "n_sm2": {
        "value": 0xFFFFFFFEFFFFFFFFFFFFFFFFFFFFFFFF7203DF6B21C6052B53BBF40939D54123,
        "source": "tools/x25_moduli_extra.ml",
    },
}


class SampledRefusal(Exception):
    """A typed fail-closed refusal."""

    def __init__(self, reason: str, detail: str = "") -> None:
        self.reason = reason
        self.detail = detail
        super().__init__(f"{reason}: {detail}" if detail else reason)

    def as_dict(self) -> dict[str, str]:
        return {"reason": self.reason, "detail": self.detail}


def canonical_json(obj: Any) -> str:
    return json.dumps(obj, indent=2, sort_keys=True, ensure_ascii=True) + "\n"


def sha256_text(text: str) -> str:
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def path_sha256(path: Path) -> str:
    return sha256_bytes(mh.read_bytes_allowed(path))


def read_json_allowed(path: Path) -> Any:
    text = mh.read_text_allowed(path)
    try:
        return json.loads(text)
    except ValueError as exc:
        raise SampledRefusal("malformed-json", f"{mh._display(path)}: {exc}") from exc


def relative_path(path: Path) -> str:
    return mh._display(path)


def op_class(op: str) -> str:
    norm = (op or "").strip().lower()
    for name, members in OP_CLASSES.items():
        if norm in members:
            return name
    return "other"


def construction_kind(construction: str) -> str:
    text = (construction or "").strip()
    if ":" in text:
        return text.split(":", 1)[0] or "none"
    return text or "none"


# ---------------------------------------------------------------------------
# Population loading and deterministic stratified selection
# ---------------------------------------------------------------------------


def load_population() -> dict[str, Any]:
    admission = read_json_allowed(ADMISSION_PATH)
    rows = admission.get("rows")
    if not isinstance(rows, list):
        raise SampledRefusal("malformed-population", "admission status has no rows array")
    eligible_rows = [
        row
        for row in rows
        if isinstance(row, dict)
        and row.get("strict_admission_eligible") is True
        and row.get("classification") == "self_contained_accepted"
        and row.get("status") == "self_contained"
        and row.get("pending_repair") is False
    ]
    excluded_rows = [row for row in rows if row not in eligible_rows]
    if len(eligible_rows) != 246:
        raise SampledRefusal(
            "population-size-mismatch",
            f"expected 246 eligible self-contained accepted rows, got {len(eligible_rows)}",
        )
    if len(excluded_rows) != 33 or any(
        row.get("classification") != "pending_repair_unbound" for row in excluded_rows
    ):
        raise SampledRefusal(
            "excluded-population-mismatch",
            f"expected 33 pending_repair_unbound exclusions, got {len(excluded_rows)}",
        )

    coverage_text = mh.read_text_allowed(COVERAGE_PATH)
    coverage_rows = list(csv.DictReader(io.StringIO(coverage_text)))
    coverage = {row["task"]: row for row in coverage_rows}
    expected_text = mh.read_text_allowed(EXPECTED_STATEMENTS_PATH)
    expected_rows = {
        row["task"]: row for row in csv.DictReader(io.StringIO(expected_text))
    }

    entries: list[dict[str, Any]] = []
    for row in eligible_rows:
        task = row["task"]
        if task not in coverage:
            raise SampledRefusal("missing-coverage-row", task)
        if task not in expected_rows:
            raise SampledRefusal("missing-expected-statement", task)
        answer_path = row["answer_path"]
        query_path = row["query_path"]
        obs_path_str = (Path(answer_path).parent / "observation.json").as_posix()
        obs_path = ROOT / obs_path_str
        obs = read_json_allowed(obs_path)
        artifact = obs.get("artifact") or {}
        statement = obs.get("statement") or {}
        cov = coverage[task]
        arch = task.split(".", 1)[0]
        klass = op_class(cov.get("op", ""))
        ckind = construction_kind(cov.get("construction", ""))
        stratum = f"{arch}|{klass}|{cov.get('provenance', '')}|{ckind}"
        entries.append(
            {
                "task": task,
                "arch": arch,
                "op": cov.get("op", ""),
                "op_class": klass,
                "family": cov.get("family", ""),
                "provenance": cov.get("provenance", ""),
                "construction": cov.get("construction", ""),
                "construction_kind": ckind,
                "stratum": stratum,
                "answer_path": answer_path,
                "answer_sha256": row["answer_sha256"],
                "query_path": query_path,
                "query_sha256": statement.get("file_sha256"),
                "expected_conclusion_sha256": statement.get("expected_statement_sha256"),
                "expected_statement_row_sha256": expected_rows[task].get(
                    "expected_statement_sha256"
                ),
                "object_path": artifact.get("path"),
                "object_sha256": artifact.get("sha256"),
                "artifact_bytes": artifact.get("bytes"),
                "observation_path": obs_path_str,
                "observation_sha256": path_sha256(obs_path),
                "unbound_count": row.get("unbound_count"),
            }
        )
    entries.sort(key=lambda item: item["task"])
    excluded_tasks = sorted(row["task"] for row in excluded_rows)
    return {
        "entries": entries,
        "excluded_tasks": excluded_tasks,
        "admission_sha256": path_sha256(ADMISSION_PATH),
        "coverage_sha256": path_sha256(COVERAGE_PATH),
        "expected_statements_sha256": path_sha256(EXPECTED_STATEMENTS_PATH),
    }


def allocate_strata(strata: dict[str, list[str]], sample_size: int) -> dict[str, int]:
    population = sum(len(tasks) for tasks in strata.values())
    if sample_size < len(strata) or sample_size > population:
        raise SampledRefusal(
            "bad-sample-size",
            f"sample_size {sample_size} must be in [{len(strata)}, {population}]",
        )
    names = sorted(strata)
    quotas = {name: sample_size * len(strata[name]) / population for name in names}
    allocation = {
        name: max(1, min(len(strata[name]), math.floor(quotas[name])))
        for name in names
    }
    while sum(allocation.values()) > sample_size:
        candidates = [name for name in names if allocation[name] > 1]
        chosen = max(
            candidates,
            key=lambda name: (
                allocation[name] - quotas[name],
                -len(strata[name]),
                name,
            ),
        )
        allocation[chosen] -= 1
    while sum(allocation.values()) < sample_size:
        candidates = [name for name in names if allocation[name] < len(strata[name])]
        chosen = max(
            candidates,
            key=lambda name: (
                quotas[name] - allocation[name],
                len(strata[name]),
                name,
            ),
        )
        allocation[chosen] += 1
    if sum(allocation.values()) != sample_size:
        raise SampledRefusal("allocation-failed", str(allocation))
    return allocation


def selection_key(seed: str, task: str) -> str:
    return hashlib.sha256(f"{seed}|{task}".encode("utf-8")).hexdigest()


def build_sample(
    *, sample_size: int = DEFAULT_SAMPLE_SIZE, seed: str = SEED
) -> dict[str, Any]:
    pop = load_population()
    entries = pop["entries"]
    if not (1 <= sample_size <= len(entries)):
        raise SampledRefusal("bad-sample-size", str(sample_size))
    strata: dict[str, list[dict[str, Any]]] = {}
    for entry in entries:
        strata.setdefault(entry["stratum"], []).append(entry)
    strata_tasks = {
        name: sorted(item["task"] for item in items) for name, items in strata.items()
    }
    allocation = allocate_strata(strata_tasks, sample_size)
    selected_tasks: set[str] = set()
    for name in sorted(strata):
        ordered = sorted(
            strata[name],
            key=lambda item: (selection_key(seed, item["task"]), item["task"]),
        )
        for item in ordered[: allocation[name]]:
            selected_tasks.add(item["task"])
    selected_entries = [entry for entry in entries if entry["task"] in selected_tasks]
    if len(selected_entries) != sample_size:
        raise SampledRefusal(
            "selection-size-mismatch",
            f"selected {len(selected_entries)} != {sample_size}",
        )

    strata_records = []
    for name in sorted(strata):
        pop_size = len(strata[name])
        count = allocation[name]
        strata_records.append(
            {
                "stratum": name,
                "arch": strata[name][0]["arch"],
                "op_class": strata[name][0]["op_class"],
                "provenance": strata[name][0]["provenance"],
                "construction_kind": strata[name][0]["construction_kind"],
                "population": pop_size,
                "sample": count,
                "inclusion_probability": f"{count}/{pop_size}",
                "inclusion_probability_float": round(count / pop_size, 6),
                "selected": [t for t in sorted(strata_tasks[name]) if t in selected_tasks],
            }
        )

    selected_public = []
    for entry in selected_entries:
        item = dict(entry)
        item["inclusion_probability"] = (
            f"{allocation[entry['stratum']]}/{len(strata[entry['stratum']])}"
        )
        item["selection_key_sha256"] = selection_key(seed, entry["task"])
        selected_public.append(item)

    return {
        "schema": SCHEMA_SAMPLE,
        "task": TASK,
        "seed": seed,
        "population": {
            "total_admission_rows": 279,
            "eligible_self_contained_accepted": 246,
            "excluded_pending_repair_unbound": 33,
            "excluded_reason": "strict_admission_eligible is false; pending_repair_unbound rows are never sampled",
            "source": relative_path(ADMISSION_PATH),
            "source_sha256": pop["admission_sha256"],
            "coverage_source": relative_path(COVERAGE_PATH),
            "coverage_sha256": pop["coverage_sha256"],
            "expected_statements_source": relative_path(EXPECTED_STATEMENTS_PATH),
            "expected_statements_sha256": pop["expected_statements_sha256"],
        },
        "sample_size": sample_size,
        "stratum_count": len(strata),
        "selection_rule": {
            "strata": "arch x op_class x provenance x construction_kind",
            "allocation": "quota_s = sample_size * N_s / N; base = max(1, floor(quota_s)); deterministic surplus/remainder adjustment to sample_size",
            "within_stratum": "ascending sha256(seed + '|' + task), tie by task; take first n_s",
            "seed": seed,
            "op_class_groups": {name: list(members) for name, members in OP_CLASSES.items()},
            "construction_kind": "text before ':' in coverage.construction, else 'none'",
            "no_hand_picking": True,
        },
        "strata": strata_records,
        "selected": selected_public,
        "exclusions": {
            "pending_repair_unbound_count": 33,
            "pending_repair_unbound_tasks": pop["excluded_tasks"],
            "note": "all 33 pending-repair/unbound rows are excluded before selection",
        },
    }


# ---------------------------------------------------------------------------
# Bounded concrete specification oracle derived from committed statements
# ---------------------------------------------------------------------------


def _extract_limbs(value: int, n: int) -> tuple[int, ...]:
    return tuple((value >> (64 * i)) & MASK64 for i in range(n))


def _limbs_to_int(values: tuple[int, ...]) -> int:
    total = 0
    for i, limb in enumerate(values):
        total |= int(limb) << (64 * i)
    return total


def derive_spec(statement_text: str) -> tuple[dict[str, Any] | None, dict[str, str] | None]:
    """Derive a supported concrete specification descriptor from statement text."""
    arch_m = re.search(r"ensures\s+(arm|x86)\b", statement_text)
    if not arch_m:
        return None, {"reason": "statement-arch-not-found", "detail": ""}
    arch = arch_m.group(1)
    args_m = re.search(r"C_ARGUMENTS\s*\[([^\]]+)\]", statement_text)
    if not args_m:
        return None, {"reason": "statement-arguments-not-found", "detail": ""}
    args = [part.strip() for part in args_m.group(1).split(";")]
    if "C_RETURN s = word_umax a b" in statement_text and args == ["a", "b"]:
        return {
            "kind": "word_max", "arch": arch, "width": 1, "args": args,
        }, None
    if "C_RETURN s = word_umin a b" in statement_text and args == ["a", "b"]:
        return {
            "kind": "word_min", "arch": arch, "width": 1, "args": args,
        }, None
    width_m = re.search(
        r"bignum_from_memory\s*\(\s*z\s*,\s*(?:8\s*\*\s*)?(\d+)\s*\)", statement_text
    )
    if not width_m:
        return None, {
            "reason": "statement-output-width-not-found",
            "detail": "dynamic or non-numeric bignum_from_memory width",
        }
    width = int(width_m.group(1))

    def spec(kind: str, **kwargs: Any) -> tuple[dict[str, Any] | None, dict[str, str] | None]:
        base = {"kind": kind, "arch": arch, "width": width, "args": args}
        base.update(kwargs)
        if "modulus_name" in base and base["modulus_name"] is not None:
            name = base["modulus_name"]
            if name not in MODULI:
                return None, {
                    "reason": "unsupported-modulus-constant",
                    "detail": f"modulus {name!r} is not in the committed-constant table",
                }
            base["modulus"] = MODULI[name]["value"]
        return base, None

    add_m = re.search(r"bignum_from_memory\s*\(\s*z\s*,\s*\d+\s*\)\s*s\s*=\s*\(\s*m\s*\+\s*n\s*\)\s*MOD\s+([A-Za-z0-9_]+)", statement_text)
    if add_m and args == ["z", "x", "y"]:
        return spec("add", modulus_name=add_m.group(1))
    sub_m = re.search(r"&\(bignum_from_memory\s*\(\s*z\s*,\s*\d+\s*\)\s*s\)\s*=\s*\(&m\s*-\s*&n\)\s*rem\s*&([A-Za-z0-9_]+)", statement_text)
    if sub_m and args == ["z", "x", "y"]:
        return spec("sub", modulus_name=sub_m.group(1))
    double_m = re.search(r"bignum_from_memory\s*\(\s*z\s*,\s*\d+\s*\)\s*s\s*=\s*\(2\s*\*\s*n\)\s*MOD\s+([A-Za-z0-9_]+)", statement_text)
    if double_m and args == ["z", "x"]:
        return spec("double", modulus_name=double_m.group(1))
    optneg_m = re.search(
        r"if\s*~\(p\s*=\s*word\s*0\)\s*then\s*\(\s*([A-Za-z0-9_]+)\s*-\s*n\s*\)\s*MOD\s*([A-Za-z0-9_]+)\s*else\s*n",
        statement_text,
    )
    if optneg_m and args == ["z", "p", "x"] and optneg_m.group(1) == optneg_m.group(2):
        return spec("optneg", modulus_name=optneg_m.group(1), precondition="n < p")
    neg_m = re.search(
        r"bignum_from_memory\s*\(\s*z\s*,\s*\d+\s*\)\s*s\s*=\s*\(\s*([A-Za-z0-9_]+)\s*-\s*n\s*\)\s*MOD\s*([A-Za-z0-9_]+)",
        statement_text,
    )
    if neg_m and args == ["z", "x"] and neg_m.group(1) == neg_m.group(2):
        pre = "n <= p" if re.search(r"n\s*<=\s*" + re.escape(neg_m.group(1)), statement_text) else "n < p"
        return spec("neg", modulus_name=neg_m.group(1), precondition=pre)
    mod_m = re.search(
        r"bignum_from_memory\s*\(\s*z\s*,\s*\d+\s*\)\s*s\s*=\s*n\s*MOD\s+([A-Za-z0-9_]+)",
        statement_text,
    )
    if mod_m and args == ["z", "x"]:
        return spec("mod", modulus_name=mod_m.group(1))
    mux_m = re.search(
        r"bignum_from_memory\s*\(\s*z\s*,\s*\d+\s*\)\s*s\s*=\s*if\s*~\(p\s*=\s*word\s*0\)\s*then\s*m\s*else\s*n",
        statement_text,
        re.S,
    )
    if mux_m and args == ["p", "z", "x", "y"]:
        return spec("mux")
    mul_m = re.search(
        r"bignum_from_memory\s*\(\s*z\s*,\s*\d+\s*\)\s*s\s*=\s*a\s*\*\s*b",
        statement_text,
    )
    if mul_m and args == ["z", "x", "y"]:
        in_m = re.search(r"bignum_from_memory\s*\(\s*x\s*,\s*(\d+)\s*\)", statement_text)
        if not in_m:
            return None, {"reason": "statement-input-width-not-found", "detail": ""}
        in_width = int(in_m.group(1))
        if width != 2 * in_width:
            return None, {
                "reason": "statement-mul-width-mismatch",
                "detail": f"output width {width} != 2 * input width {in_width}",
            }
        return spec("mul", input_width=in_width)
    demont_m = re.search(
        r"inverse_mod\s+([A-Za-z0-9_]+)\s+\(2\s*EXP\s*(\d+)\)\s*\*\s*a\)\s*MOD\s*([A-Za-z0-9_]+)",
        statement_text,
    )
    if demont_m and args == ["z", "x"] and demont_m.group(1) == demont_m.group(3):
        return spec(
            "demont",
            modulus_name=demont_m.group(1),
            exponent=int(demont_m.group(2)),
        )
    return None, {
        "reason": "no-concrete-spec-oracle",
        "detail": "statement postcondition is not one of the supported concrete spec templates",
    }


def _interesting_values(modulus: int | None, width: int, limit: int = 80) -> list[int]:
    bits = 64 * width
    max_val = (1 << bits) - 1
    candidates: list[int] = [
        0,
        1,
        2,
        3,
        MASK64,
        MASK64 - 1,
        MASK64 - 18,
        MASK64 - 19,
        MASK64 - 37,
        MASK64 - 40,
        1 << 63,
        1 << 64,
        max_val,
        max_val - 1,
    ]
    candidates.append(sum(0xAAAAAAAAAAAAAAAA << (64 * i) for i in range(width)))
    candidates.append(sum(0x5555555555555555 << (64 * i) for i in range(width)))
    if modulus is not None:
        candidates.extend(
            [
                modulus - 1,
                modulus - 2,
                modulus,
                modulus + 1,
                (modulus - 1) // 2,
                (modulus + 1) // 2,
                1 << (modulus.bit_length() - 1),
            ]
        )
    high = 1 << max(0, bits - 2)
    for low in (0, 1, MASK64, MASK64 - 18, 0x5555555555555555, 0xAAAAAAAAAAAAAAAA):
        candidates.append(high | low)
    for i in range(width):
        candidates.append(1 << (64 * i))
        candidates.append(1 << (64 * i + 63))
        candidates.append(MASK64 << (64 * i))
        candidates.append(0xAAAAAAAAAAAAAAAA << (64 * i))
        candidates.append(0x5555555555555555 << (64 * i))
    for i in range(width):
        for j in range(i + 1, width):
            for limb in (1, 0x5555555555555555, 0xAAAAAAAAAAAAAAAA):
                candidates.append((limb << (64 * i)) | (limb << (64 * j)))
    candidates = [v for v in candidates if 0 <= v <= max_val]
    seen: set[int] = set()
    out: list[int] = []
    for value in candidates:
        if value not in seen:
            seen.add(value)
            out.append(value)
        if len(out) >= limit:
            break
    return out


class ConcreteSpecTask:
    """Bounded concrete oracle for a statement-derived ARM routine specification."""

    family = "sampled-statement-spec"
    arch = "arm"

    def __init__(self, spec: dict[str, Any], instructions: tuple[str, ...] | list[str], name: str) -> None:
        if spec.get("arch") != "arm":
            raise cc.UnsupportedInstruction(
                "unsupported-arch", f"concrete model supports arm only, got {spec.get('arch')!r}"
            )
        self.spec = spec
        self.kind = spec["kind"]
        self.width = int(spec["width"])
        self.name = name
        self.routine = cc.compile_routine(name, "arm", list(instructions))
        self.x_base = 0x10000
        self.y_base = 0x20000
        self.z_disjoint = 0x30000
        self.sentinel = 0x5A5A5A5A5A5A5A5A
        if self.kind in ("add", "sub"):
            self.word_count = 2 * self.width
            self.alias_modes = ("disjoint", "exact_z_x", "exact_z_y")
        elif self.kind in ("double", "neg", "mod", "demont"):
            self.word_count = self.width
            self.alias_modes = ("disjoint", "exact_z_x")
        elif self.kind == "optneg":
            self.word_count = 1 + self.width
            self.alias_modes = ("disjoint", "exact_z_x")
        elif self.kind == "mux":
            self.word_count = 1 + 2 * self.width
            self.alias_modes = ("disjoint", "exact_z_x", "exact_z_y")
        elif self.kind == "mul":
            self.in_width = int(spec["input_width"])
            self.word_count = 2 * self.in_width
            self.alias_modes = ("disjoint", "exact_z_x", "exact_z_y")
        elif self.kind in ("word_max", "word_min"):
            self.word_count = 2
            self.alias_modes = ("disjoint",)
        else:  # pragma: no cover
            raise cc.UnsupportedInstruction("unsupported-spec-kind", str(self.kind))

    def _bases(self, alias_mode: str) -> tuple[int, int, int]:
        if alias_mode == "disjoint":
            return self.x_base, self.y_base, self.z_disjoint
        if alias_mode == "exact_z_x":
            return self.x_base, self.y_base, self.x_base
        if alias_mode == "exact_z_y":
            return self.x_base, self.y_base, self.y_base
        raise cc.MalformedInput("bad-alias-mode", f"unknown alias mode {alias_mode!r}")

    def _check_limbs(self, limbs: tuple[int, ...]) -> None:
        for value in limbs:
            if not isinstance(value, int) or isinstance(value, bool) or value < 0 or value > MASK64:
                raise cc.MalformedInput("bad-values", "each word must be in [0, 2^64)")

    def build_case(
        self, values: tuple[int, ...], alias_mode: str, input_kind: str = "constructed"
    ) -> cc.InputCase:
        if len(values) != self.word_count:
            raise cc.MalformedInput(
                "bad-values", f"expected {self.word_count} words, got {len(values)}"
            )
        self._check_limbs(tuple(values))
        x_base, y_base, z_base = self._bases(alias_mode)
        memory: dict[int, int] = {}
        regs = [0] * 32
        pattern = 0x9E3779B97F4A7C15
        for index in range(1, 31):
            regs[index] = (pattern * (index + 1)) & MASK64
        output_limbs = self.width
        output_addr = z_base
        if self.kind in ("word_max", "word_min"):
            regs[0] = int(values[0])
            regs[1] = int(values[1])
            return cc.InputCase(
                values=tuple(values), alias_mode=alias_mode, registers=regs,
                memory=memory, output_addr=0, output_limbs=0, input_kind=input_kind,
            )
        if self.kind in ("add", "sub"):
            x_val = _limbs_to_int(tuple(values[: self.width]))
            y_val = _limbs_to_int(tuple(values[self.width : 2 * self.width]))
            for i, limb in enumerate(_extract_limbs(x_val, self.width)):
                cc._write64(memory, x_base + 8 * i, limb)
            for i, limb in enumerate(_extract_limbs(y_val, self.width)):
                cc._write64(memory, y_base + 8 * i, limb)
            regs[0], regs[1], regs[2] = z_base, x_base, y_base
        elif self.kind in ("double", "neg", "mod", "demont"):
            x_val = _limbs_to_int(tuple(values[: self.width]))
            for i, limb in enumerate(_extract_limbs(x_val, self.width)):
                cc._write64(memory, x_base + 8 * i, limb)
            regs[0], regs[1] = z_base, x_base
        elif self.kind == "optneg":
            flag = int(values[0])
            x_val = _limbs_to_int(tuple(values[1:]))
            for i, limb in enumerate(_extract_limbs(x_val, self.width)):
                cc._write64(memory, x_base + 8 * i, limb)
            regs[0], regs[1], regs[2] = z_base, flag, x_base
        elif self.kind == "mux":
            flag = int(values[0])
            m_val = _limbs_to_int(tuple(values[1 : 1 + self.width]))
            n_val = _limbs_to_int(tuple(values[1 + self.width :]))
            for i, limb in enumerate(_extract_limbs(m_val, self.width)):
                cc._write64(memory, x_base + 8 * i, limb)
            for i, limb in enumerate(_extract_limbs(n_val, self.width)):
                cc._write64(memory, y_base + 8 * i, limb)
            regs[0], regs[1], regs[2], regs[3] = flag, z_base, x_base, y_base
        elif self.kind == "mul":
            a_val = _limbs_to_int(tuple(values[: self.in_width]))
            b_val = _limbs_to_int(tuple(values[self.in_width :]))
            for i, limb in enumerate(_extract_limbs(a_val, self.in_width)):
                cc._write64(memory, x_base + 8 * i, limb)
            for i, limb in enumerate(_extract_limbs(b_val, self.in_width)):
                cc._write64(memory, y_base + 8 * i, limb)
            regs[0], regs[1], regs[2] = z_base, x_base, y_base
            output_limbs = self.width
        if alias_mode == "disjoint":
            for i in range(output_limbs):
                cc._write64(memory, z_base + 8 * i, self.sentinel)
        return cc.InputCase(
            values=tuple(values), alias_mode=alias_mode, registers=regs,
            memory=memory, output_addr=output_addr, output_limbs=output_limbs,
            input_kind=input_kind,
        )

    def observe(self, execution: cc.Execution, case: cc.InputCase) -> tuple[int, ...]:
        if self.kind in ("word_max", "word_min"):
            return (execution.registers[0] & MASK64,)
        return tuple(
            cc._read64(execution.memory, case.output_addr + 8 * i)
            for i in range(case.output_limbs)
        )

    def reference(self, values: tuple[int, ...]) -> tuple[int, ...]:
        kind = self.kind
        if kind in ("word_max", "word_min"):
            a_val, b_val = int(values[0]), int(values[1])
            return (max(a_val, b_val) if kind == "word_max" else min(a_val, b_val),)
        modulus = self.spec.get("modulus")
        if kind in ("add", "sub"):
            x_val = _limbs_to_int(tuple(values[: self.width]))
            y_val = _limbs_to_int(tuple(values[self.width :]))
            result = (x_val + y_val) % modulus if kind == "add" else (x_val - y_val) % modulus
        elif kind == "double":
            x_val = _limbs_to_int(tuple(values))
            result = (2 * x_val) % modulus
        elif kind == "neg":
            x_val = _limbs_to_int(tuple(values))
            result = (modulus - x_val) % modulus
        elif kind == "optneg":
            flag = int(values[0])
            x_val = _limbs_to_int(tuple(values[1:]))
            result = ((modulus - x_val) % modulus) if flag != 0 else x_val
        elif kind == "mod":
            x_val = _limbs_to_int(tuple(values))
            result = x_val % modulus
        elif kind == "mux":
            flag = int(values[0])
            if flag != 0:
                return tuple(values[1 : 1 + self.width])
            return tuple(values[1 + self.width :])
        elif kind == "mul":
            a_val = _limbs_to_int(tuple(values[: self.in_width]))
            b_val = _limbs_to_int(tuple(values[self.in_width :]))
            result = a_val * b_val
        elif kind == "demont":
            x_val = _limbs_to_int(tuple(values))
            exponent = int(self.spec["exponent"])
            inv = pow(pow(2, exponent, modulus), -1, modulus)
            result = (inv * x_val) % modulus
        else:  # pragma: no cover
            raise SampledRefusal("unsupported-spec-kind", kind)
        return _extract_limbs(result, self.width)

    def describe(self, values: tuple[int, ...]) -> dict[str, Any]:
        return {
            "kind": self.kind,
            "width": self.width,
            "modulus": self.spec.get("modulus_name"),
            "args": self.spec.get("args"),
        }


    def boundary_cases(self) -> list[tuple[str, tuple[int, ...]]]:
        modulus = self.spec.get("modulus")
        w = self.width
        cases: list[tuple[str, tuple[int, ...]]] = []
        if self.kind in ("word_max", "word_min"):
            vals = [0, 1, 2, (1 << 63), MASK64 - 1, MASK64]
            for a in vals:
                for b in vals:
                    cases.append((f"a_{a:x}_b_{b:x}", (a, b)))
            return cases
        if self.kind in ("add", "sub"):
            vals = _interesting_values(modulus, w)
            # enforce x < modulus for bounded modular statements
            vals = [v for v in vals if modulus is None or v < modulus]
            for a in vals[:8]:
                cases.append((f"a_{a:x}_b_0", _extract_limbs(a, w) + _extract_limbs(0, w)))
                cases.append((f"a_0_b_{a:x}", _extract_limbs(0, w) + _extract_limbs(a, w)))
                cases.append((f"a_{a:x}_b_{a:x}", _extract_limbs(a, w) + _extract_limbs(a, w)))
            if modulus is not None and modulus > 1:
                pairs = [
                    (modulus - 1, 1),
                    (1, modulus - 1),
                    (modulus - 1, modulus - 1),
                    (modulus - 1, modulus - 2),
                    ((modulus - 1) // 2, (modulus - 1) // 2),
                    ((modulus + 1) // 2, (modulus - 1) // 2),
                    (MASK64, modulus - 1),
                    (modulus - 1, MASK64),
                    (MASK64 - 1, modulus - 1),
                    (modulus - 1, MASK64 - 1),
                ]
                for a, b in pairs:
                    if a < modulus and b < modulus:
                        cases.append((f"a_{a:x}_b_{b:x}", _extract_limbs(a, w) + _extract_limbs(b, w)))
                pattern_vals = [v for v in vals if v < modulus][:28]
                for a in pattern_vals:
                    for b in pattern_vals:
                        cases.append(
                            (
                                f"cross_a_{a:x}_b_{b:x}",
                                _extract_limbs(a, w) + _extract_limbs(b, w),
                            )
                        )
        elif self.kind in ("double", "neg"):
            vals = _interesting_values(modulus, w)
            if self.kind == "neg" and self.spec.get("precondition") == "n <= p":
                vals = [v for v in vals if v <= modulus]
            else:
                vals = [v for v in vals if v < modulus]
            for v in vals:
                cases.append((f"n_{v:x}", _extract_limbs(v, w)))
            if modulus is not None:
                cases.append(("n_eq_p", _extract_limbs(modulus, w)))
                cases.append(("n_eq_p_minus_1", _extract_limbs(modulus - 1, w)))
        elif self.kind == "mod":
            max_val = (1 << (64 * w)) - 1
            vals = _interesting_values(modulus, w)
            vals.extend([max_val, max_val - 1, (1 << (64 * (w - 1))), (1 << (64 * w - 1))])
            for v in vals:
                if 0 <= v <= max_val:
                    cases.append((f"n_{v:x}", _extract_limbs(v, w)))
            if modulus is not None:
                offsets = [
                    0, 1, 2, 3, MASK64, MASK64 - 1, 1 << 63, 1 << 64,
                    1 << 127, 0x5555555555555555, 0xAAAAAAAAAAAAAAAA,
                    (0x5555555555555555 << 64) | 0x5555555555555555,
                    (0xAAAAAAAAAAAAAAAA << 64) | 0xAAAAAAAAAAAAAAAA,
                ]
                for off in offsets:
                    v = modulus + off
                    if 0 <= v <= max_val:
                        cases.append((f"p_plus_{off:x}", _extract_limbs(v, w)))
                for mult in (1, 2, 3):
                    v = mult * modulus
                    if 0 <= v <= max_val:
                        cases.append((f"mult_{mult}_p", _extract_limbs(v, w)))
                    if 0 <= v - 1 <= max_val:
                        cases.append((f"mult_{mult}_p_minus_1", _extract_limbs(v - 1, w)))
        elif self.kind == "optneg":
            vals = [v for v in _interesting_values(modulus, w) if v < modulus]
            for flag in (0, 1, MASK64):
                for v in vals:
                    cases.append((f"flag_{flag:x}_n_{v:x}", (flag,) + _extract_limbs(v, w)))
        elif self.kind == "mux":
            limb_vals = [0, 1, MASK64, 0xAAAAAAAAAAAAAAAA, 0x5555555555555555]
            for flag in (0, 1, MASK64):
                for idx, lv in enumerate(limb_vals):
                    m = tuple([lv] * w)
                    n = tuple([limb_vals[(idx + 1) % len(limb_vals)]] * w)
                    cases.append((f"flag_{flag:x}_m_{lv:x}", (flag,) + m + n))
        elif self.kind == "mul":
            iw = self.in_width
            small = [0, 1, 2, MASK64, (1 << 63)]
            for a in small:
                for b in small:
                    cases.append(
                        (f"a_{a:x}_b_{b:x}", _extract_limbs(a, iw) + _extract_limbs(b, iw))
                    )
            cases.append(
                ("max_max", _extract_limbs((1 << (64 * iw)) - 1, iw) * 2)
            )
        elif self.kind == "demont":
            vals = [v for v in _interesting_values(modulus, w) if v < modulus]
            for v in vals:
                cases.append((f"a_{v:x}", _extract_limbs(v, w)))
        # Deduplicate preserving order; validate precondition before returning.
        unique: list[tuple[str, tuple[int, ...]]] = []
        seen: set[tuple[int, ...]] = set()
        for label, values in cases:
            if values in seen:
                continue
            if not self._values_allowed(values):
                continue
            seen.add(values)
            unique.append((label, values))
        return unique

    def carry_cases(self) -> list[tuple[str, tuple[int, ...]]]:
        modulus = self.spec.get("modulus")
        w = self.width
        cases: list[tuple[str, tuple[int, ...]]] = []
        if self.kind in ("add", "sub"):
            if modulus is None:
                return cases
            pairs = [
                (modulus - 1, modulus - 1),
                (modulus - 1, modulus - 2),
                (modulus - 2, 1),
                ((modulus - 1) // 2, (modulus - 1) // 2 + 1),
                (MASK64, modulus - 1),
                (modulus - 1, MASK64),
                (MASK64 - 18, modulus - 1),
                (MASK64 - 19, modulus - 1),
            ]
            for a, b in pairs:
                if 0 <= a < modulus and 0 <= b < modulus:
                    cases.append((f"carry_{a:x}_{b:x}", _extract_limbs(a, w) + _extract_limbs(b, w)))
        elif self.kind in ("double", "neg", "optneg", "mod", "demont"):
            if modulus is None:
                return cases
            candidates = [modulus - 1, modulus // 2, (modulus + 1) // 2]
            if self.kind in ("mod", "demont"):
                candidates.extend([modulus, 2 * modulus - 1])
                max_val = (1 << (64 * w)) - 1
                candidates = [v for v in candidates if 0 <= v <= max_val]
            for value in candidates:
                if self.kind == "optneg":
                    for flag in (0, 1):
                        cases.append(
                            (f"flag_{flag}_n_{value:x}", (flag,) + _extract_limbs(value, w))
                        )
                else:
                    cases.append((f"n_{value:x}", _extract_limbs(value, w)))
        elif self.kind == "mul":
            iw = self.in_width
            max_in = (1 << (64 * iw)) - 1
            cases.append(("max_x_max", _extract_limbs(max_in, iw) + _extract_limbs(max_in, iw)))
            cases.append(("max_x_one", _extract_limbs(max_in, iw) + _extract_limbs(1, iw)))
        elif self.kind == "mux":
            # Per-limb alternating values stress limb selection order.
            for flag in (0, 1):
                m = tuple(0xAAAAAAAAAAAAAAAA if i % 2 == 0 else 0x5555555555555555 for i in range(w))
                n = tuple(0x5555555555555555 if i % 2 == 0 else 0xAAAAAAAAAAAAAAAA for i in range(w))
                cases.append((f"alt_flag_{flag}", (flag,) + m + n))
        unique: list[tuple[str, tuple[int, ...]]] = []
        seen: set[tuple[int, ...]] = set()
        for label, values in cases:
            if values in seen or not self._values_allowed(values):
                continue
            seen.add(values)
            unique.append((label, values))
        return unique

    def _values_allowed(self, values: tuple[int, ...]) -> bool:
        kind = self.kind
        modulus = self.spec.get("modulus")
        if kind in ("add", "sub", "double", "optneg", "demont"):
            offset = 1 if kind == "optneg" else 0
            if kind in ("add", "sub"):
                x_val = _limbs_to_int(tuple(values[: self.width]))
                y_val = _limbs_to_int(tuple(values[self.width : 2 * self.width]))
                if x_val >= modulus or y_val >= modulus:
                    return False
                return True
            x_val = _limbs_to_int(tuple(values[offset:]))
            if x_val >= modulus:
                return False
            return True
        if kind == "neg":
            x_val = _limbs_to_int(tuple(values))
            if self.spec.get("precondition") == "n <= p":
                return x_val <= modulus
            return x_val < modulus
        return True

    def random_values(self, rng: random.Random) -> tuple[int, ...]:
        kind = self.kind
        modulus = self.spec.get("modulus")
        w = self.width
        if kind in ("word_max", "word_min"):
            return (rng.getrandbits(64), rng.getrandbits(64))
        if kind in ("add", "sub"):
            x_val = rng.randrange(modulus)
            y_val = rng.randrange(modulus)
            return _extract_limbs(x_val, w) + _extract_limbs(y_val, w)
        if kind == "double":
            return _extract_limbs(rng.randrange(modulus), w)
        if kind == "neg":
            upper = modulus + 1 if self.spec.get("precondition") == "n <= p" else modulus
            return _extract_limbs(rng.randrange(upper), w)
        if kind == "mod":
            return tuple(rng.getrandbits(64) for _ in range(w))
        if kind == "optneg":
            flag = rng.getrandbits(64)
            return (flag,) + _extract_limbs(rng.randrange(modulus), w)
        if kind == "mux":
            flag = 0 if rng.randrange(2) == 0 else rng.getrandbits(64)
            return (
                (flag,)
                + tuple(rng.getrandbits(64) for _ in range(w))
                + tuple(rng.getrandbits(64) for _ in range(w))
            )
        if kind == "mul":
            iw = self.in_width
            return tuple(rng.getrandbits(64) for _ in range(iw)) + tuple(
                rng.getrandbits(64) for _ in range(iw)
            )
        if kind == "demont":
            return _extract_limbs(rng.randrange(modulus), w)
        raise SampledRefusal("unsupported-spec-kind", kind)


# ---------------------------------------------------------------------------
# Statement mutation
# ---------------------------------------------------------------------------


def _find_statement_spans(statement_text: str) -> list[tuple[int, int]]:
    match = re.search(r"ensures\s+(?:arm|x86)\b", statement_text)
    if not match:
        return []
    spans: list[tuple[int, int]] = []
    depth = 0
    i = match.end()
    span_start: int | None = None
    while i < len(statement_text):
        ch = statement_text[i]
        if ch == "(":
            if depth == 0 and re.match(r"\(\\s'?\.", statement_text[i:]):
                span_start = i
            depth += 1
        elif ch == ")":
            depth -= 1
            if depth < 0:
                return []
            if depth == 0 and span_start is not None:
                spans.append((span_start, i + 1))
                span_start = None
        i += 1
    if depth != 0:
        return []
    return spans


def generate_generic_statement_mutants(statement_text: str) -> list[dict[str, Any]]:
    if not isinstance(statement_text, str) or not statement_text.strip():
        raise SampledRefusal("empty-statement", "statement text is empty")
    spans = _find_statement_spans(statement_text)
    if len(spans) != 2:
        raise SampledRefusal(
            "statement-layout-unrecognized",
            f"expected two top-level (\\s. ...) pre/postcondition spans after ensures, found {len(spans)}",
        )
    pre_start, pre_end = spans[0]
    post_start, post_end = spans[1]
    if post_start < pre_start:
        raise SampledRefusal("statement-layout-unrecognized", "postcondition precedes precondition")
    original_sha = sha256_text(statement_text)
    mutants = []
    for ident, operator, description, start, end in (
        (
            "S1",
            "weaken_conclusion",
            "replace the postcondition with the trivial postcondition (binder T): strongest conclusion weakening",
            post_start,
            post_end,
        ),
        (
            "S2",
            "loosen_precondition",
            "replace the precondition with the trivial precondition (binder T): assume nothing about the entry state",
            pre_start,
            pre_end,
        ),
    ):
        old_text = statement_text[start:end]
        binder_match = re.match(r"\(\\s'?\.", old_text)
        binder = (
            old_text[1 : binder_match.end()] if binder_match else "\\s."
        )
        new_text = f"({binder} T)"
        mutated = statement_text[:start] + new_text + statement_text[end:]
        if mutated == statement_text:
            raise SampledRefusal("statement-no-change", operator)
        mutated_sha = sha256_text(mutated)
        if mutated_sha == original_sha:
            raise SampledRefusal("statement-no-change", operator)
        mutants.append(
            {
                "id": ident,
                "operator": operator,
                "description": description,
                "old_text_sha256": sha256_text(old_text),
                "old_text": old_text,
                "new_text": new_text,
                "mutant_statement": mutated,
                "mutant_statement_sha256": mutated_sha,
            }
        )
    return mutants


# ---------------------------------------------------------------------------
# Instruction mutation with statement-derived concrete specification
# ---------------------------------------------------------------------------


def strip_timing(result: dict[str, Any]) -> dict[str, Any]:
    out = dict(result)
    for key in ("elapsed_ms", "detection_ms", "minimization_ms", "total_ms"):
        out.pop(key, None)
    return out


def summarize_result(result: dict[str, Any]) -> dict[str, Any]:
    summary = {
        "status": result.get("status"),
        "routine_sha256": result.get("routine_sha256"),
        "instruction_count": result.get("instruction_count"),
        "cases_run": result.get("cases_run"),
        "cases_planned": result.get("cases_planned"),
        "budget_exhausted": result.get("budget_exhausted"),
        "proves_correct": False,
        "bounded": True,
        "coverage_limited": True,
        "counterexample": mh.summarize_counterexample(result),
    }
    coverage = result.get("coverage") or {}
    summary["coverage"] = {
        "alias_modes": coverage.get("alias_modes"),
        "by_input_kind": coverage.get("by_input_kind"),
        "non_disjoint_alias_cases": coverage.get("non_disjoint_alias_cases"),
    }
    return summary


def preprocess_source(source_path: Path) -> dict[str, Any]:
    try:
        mh.check_path_allowed(source_path)
    except mh.Refusal as exc:
        raise SampledRefusal(exc.reason, exc.detail) from exc
    include_rel = relative_path(S2N_INCLUDE)
    source_rel = relative_path(source_path)
    cmd = [
        "cpp",
        "-E",
        f"-I{include_rel}",
        "-xassembler-with-cpp",
        "-P",
        source_rel,
    ]
    proc = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, check=False)
    if proc.returncode != 0:
        raise SampledRefusal(
            "preprocess-failed", f"cpp rc={proc.returncode}: {proc.stderr.strip()[:300]}"
        )
    text = proc.stdout.replace(";", "\n")
    return {
        "command": " ".join(cmd),
        "rc": proc.returncode,
        "preprocessed_sha256": sha256_text(text),
        "preprocessed_text": text,
    }


def source_for_artifact(object_path: str | None) -> Path | None:
    if not object_path:
        return None
    path = Path(object_path)
    if path.suffix in (".o", ".obj"):
        return path.with_suffix(".S")
    return None


def input_evidence(entry: dict[str, Any]) -> tuple[dict[str, Any], list[dict[str, str]]]:
    problems: list[dict[str, str]] = []
    inputs: dict[str, Any] = {}
    # answer certificate
    answer_path = ROOT / entry["answer_path"]
    try:
        answer_bytes = mh.read_bytes_allowed(answer_path)
        answer_sha = sha256_bytes(answer_bytes)
        inputs["answer_path"] = entry["answer_path"]
        inputs["answer_sha256"] = answer_sha
        inputs["admission_answer_sha256"] = entry["answer_sha256"]
        inputs["answer_bytes"] = len(answer_bytes)
        inputs["answer_digest_ok"] = answer_sha == entry["answer_sha256"]
        if not inputs["answer_digest_ok"]:
            problems.append(
                {
                    "reason": "answer-digest-mismatch",
                    "detail": f"{answer_sha} != admission {entry['answer_sha256']}",
                }
            )
    except mh.Refusal as exc:
        inputs["answer_path"] = entry["answer_path"]
        inputs["answer_digest_ok"] = False
        problems.append({"reason": exc.reason, "detail": f"answer: {exc.detail}"})
        answer_sha = None
    # statement
    try:
        statement_text = mh.read_text_allowed(ROOT / entry["query_path"])
        statement_sha = sha256_text(statement_text)
    except mh.Refusal as exc:
        statement_text = None
        statement_sha = None
        problems.append({"reason": exc.reason, "detail": f"statement: {exc.detail}"})
    inputs["statement_path"] = entry["query_path"]
    inputs["statement_sha256"] = statement_sha
    inputs["observation_statement_file_sha256"] = entry.get("query_sha256")
    inputs["statement_digest_ok"] = statement_sha == entry.get("query_sha256")
    inputs["expected_conclusion_sha256"] = entry.get("expected_conclusion_sha256")
    inputs["expected_statement_row_sha256"] = entry.get("expected_statement_row_sha256")
    inputs["expected_conclusion_matches_row"] = (
        entry.get("expected_conclusion_sha256") == entry.get("expected_statement_row_sha256")
    )
    if not inputs["statement_digest_ok"]:
        problems.append(
            {
                "reason": "statement-digest-mismatch",
                "detail": f"{statement_sha} != observation {entry.get('query_sha256')}",
            }
        )
    if not inputs["expected_conclusion_matches_row"]:
        problems.append(
            {
                "reason": "expected-conclusion-mismatch",
                "detail": f"{entry.get('expected_conclusion_sha256')} != expected-statements row {entry.get('expected_statement_row_sha256')}",
            }
        )
    # object
    object_path_rel = entry.get("object_path")
    object_abs = ROOT / object_path_rel if object_path_rel else None
    object_present = False
    object_sha = None
    if object_abs is not None:
        try:
            mh.check_path_allowed(object_abs)
            object_present = object_abs.is_file()
        except mh.Refusal as exc:
            problems.append({"reason": exc.reason, "detail": f"object: {exc.detail}"})
    if object_present:
        try:
            object_sha = path_sha256(object_abs)
        except mh.Refusal as exc:
            problems.append({"reason": exc.reason, "detail": f"object: {exc.detail}"})
    inputs["object_path"] = object_path_rel
    inputs["object_present"] = object_present
    inputs["object_sha256"] = object_sha
    inputs["observation_object_sha256"] = entry.get("object_sha256")
    inputs["object_digest_ok"] = object_sha == entry.get("object_sha256") if object_present else False
    if not object_present:
        problems.append({"reason": "object-missing", "detail": str(object_path_rel)})
    elif not inputs["object_digest_ok"]:
        problems.append(
            {
                "reason": "object-digest-mismatch",
                "detail": f"{object_sha} != observation {entry.get('object_sha256')}",
            }
        )
    # source
    source_path = source_for_artifact(object_path_rel)
    source_present = False
    source_sha = None
    if source_path is not None:
        source_abs = ROOT / source_path
        try:
            mh.check_path_allowed(source_abs)
            source_present = source_abs.is_file()
        except mh.Refusal as exc:
            problems.append({"reason": exc.reason, "detail": f"source: {exc.detail}"})
    if source_present:
        try:
            source_sha = path_sha256(ROOT / source_path)
        except mh.Refusal as exc:
            problems.append({"reason": exc.reason, "detail": f"source: {exc.detail}"})
    inputs["source_path"] = source_path.as_posix() if source_path else None
    inputs["source_present"] = source_present
    inputs["source_sha256"] = source_sha
    if not source_present and not any(
        p["reason"] == "forbidden-proof-access" for p in problems
    ):
        problems.append({"reason": "source-missing", "detail": str(source_path)})
    return inputs, [
        p
        for p in problems
        if p["reason"]
        in (
            "answer-digest-mismatch",
            "statement-digest-mismatch",
            "expected-conclusion-mismatch",
            "object-missing",
            "object-digest-mismatch",
            "source-missing",
            "forbidden-proof-access",
            "unreadable-input",
        )
    ]


def evaluate_instruction_mutation(
    entry: dict[str, Any], statement_text: str | None, inputs: dict[str, Any]
) -> dict[str, Any]:
    task = entry["task"]
    arch = entry["arch"]
    result: dict[str, Any] = {
        "status": "refused",
        "arch": arch,
        "inputs": {
            key: inputs.get(key)
            for key in (
                "source_path", "source_present", "source_sha256",
                "object_path", "object_present", "object_sha256",
            )
        },
    }
    if arch != "arm":
        result["refusal"] = {
            "reason": "unsupported-arch-concrete-model",
            "detail": f"concrete_counterexample models arm only; {arch} row is refused, not counted as killed",
        }
        return result
    if statement_text is None:
        result["refusal"] = {"reason": "statement-missing", "detail": entry["query_path"]}
        return result
    if not inputs.get("source_present"):
        result["refusal"] = {
            "reason": "source-missing",
            "detail": str(inputs.get("source_path")),
        }
        return result
    source_path = ROOT / inputs["source_path"]
    try:
        pre = preprocess_source(source_path)
    except SampledRefusal as exc:
        result["refusal"] = exc.as_dict()
        return result
    result["preprocess"] = {
        "command": pre["command"],
        "rc": pre["rc"],
        "preprocessed_sha256": pre["preprocessed_sha256"],
    }
    try:
        instructions, _line_indices = mh.extract_instructions(pre["preprocessed_text"])
    except mh.Refusal as exc:
        result["refusal"] = {
            "reason": "parser-refusal",
            "detail": f"{exc.reason}: {exc.detail}",
        }
        return result
    except Exception as exc:  # pragma: no cover - defensive
        result["refusal"] = {"reason": "parser-refusal", "detail": str(exc)}
        return result
    try:
        cc.compile_routine("probe", "arm", list(instructions))
    except cc.Refusal as exc:
        result["refusal"] = {
            "reason": "concrete-model-unsupported",
            "detail": f"{exc.reason}: {exc.detail}",
        }
        return result
    spec, spec_refusal = derive_spec(statement_text)
    if spec is None:
        result["refusal"] = spec_refusal or {
            "reason": "no-concrete-spec-oracle",
            "detail": "",
        }
        return result
    result["spec"] = {
        "kind": spec["kind"],
        "width": spec["width"],
        "modulus_name": spec.get("modulus_name"),
        "args": spec.get("args"),
        "concrete_oracle": "tools/concrete_counterexample.py straight-line ARM subset",
        "proves_correct": False,
    }
    try:
        baseline_task = ConcreteSpecTask(spec, instructions, task)
    except cc.Refusal as exc:
        result["refusal"] = {
            "reason": "concrete-model-unsupported",
            "detail": f"{exc.reason}: {exc.detail}",
        }
        return result
    config = cc.SearchConfig(
        seed=MUTATION_SEED,
        random_cases=RANDOM_CASES,
        minimize=False,
    )
    baseline_raw = cc.search_counterexample(baseline_task, config)
    result["baseline"] = summarize_result(baseline_raw)
    if baseline_raw.get("status") != "no_counterexample_found":
        result["refusal"] = {
            "reason": "baseline-oracle-mismatch",
            "detail": "baseline routine produced a bounded counterexample against the derived specification; mutants not evaluated",
        }
        result["refusal"]["baseline_counterexample"] = mh.summarize_counterexample(baseline_raw)
        return result
    try:
        mutants, excluded = mh.generate_mutants(instructions, int(spec["width"]))
    except (mh.Refusal, cc.Refusal) as exc:
        result["refusal"] = {
            "reason": "mutant-generation-refusal",
            "detail": f"{getattr(exc, 'reason', type(exc).__name__)}: {getattr(exc, 'detail', '')}",
        }
        return result
    mutant_results: list[dict[str, Any]] = []
    killed = 0
    survived = 0
    blocked = 0
    for mutant in mutants:
        base_entry = {
            "id": mutant.id,
            "operator": mutant.operator,
            "index": mutant.index,
            "category": mutant.category,
            "description": mutant.description,
            "original": list(mutant.original),
            "mutated": list(mutant.mutated),
            "instructions_sha256": mutant.canonical_sha256,
        }
        try:
            task_mutant = ConcreteSpecTask(spec, mutant.instructions, f"{task}:{mutant.id}")
            raw = cc.search_counterexample(task_mutant, config)
        except cc.Refusal as exc:
            blocked += 1
            item = dict(base_entry)
            item.update(
                {
                    "status": "blocked",
                    "refusal": {"reason": exc.reason, "detail": exc.detail},
                }
            )
            mutant_results.append(item)
            continue
        item = dict(base_entry)
        item.update(summarize_result(raw))
        if raw.get("status") == "counterexample":
            killed += 1
            item["status"] = "killed"
        elif raw.get("status") == "no_counterexample_found":
            survived += 1
            item["status"] = "survived"
            item["defect_ledger_entry"] = True
            item["defect"] = classify_survivor(entry, mutant, raw, instructions)
            item["equivalence_reason"] = item["defect"]
        else:
            blocked += 1
            item["status"] = "blocked"
            item["refusal"] = {
                "reason": "ambiguous-concrete-status",
                "detail": str(raw.get("status")),
            }
        mutant_results.append(item)
    denominator = killed + survived
    result.update(
        {
            "status": "evaluated",
            "instructions": list(instructions),
            "instruction_count": len(instructions),
            "instruction_sha256": sha256_text("\n".join(instructions) + "\n"),
            "excluded_instructions": excluded,
            "mutants_generated": len(mutants),
            "mutants": mutant_results,
            "killed": killed,
            "survived": survived,
            "blocked_evaluation": blocked,
            "score_denominator": denominator,
            "mutation_score": f"{killed}/{denominator}" if denominator else "0/0",
            "config": {
                "concrete_seed": MUTATION_SEED,
                "random_cases": RANDOM_CASES,
                "minimize": False,
                "proves_correct": False,
            },
        }
    )
    return result


def classify_survivor(
    entry: dict[str, Any],
    mutant: mh.Mutant,
    raw: dict[str, Any],
    instructions: tuple[str, ...],
) -> str:
    """Explicit defect-ledger reason for a surviving instruction mutant."""
    coverage = raw.get("coverage") or {}
    alias_modes = ",".join(coverage.get("alias_modes") or [])
    base = (
        "survivor: bounded concrete search found no counterexample after "
        f"{raw.get('cases_run')} cases (alias modes={alias_modes}, "
        f"seed={MUTATION_SEED}, random_cases={RANDOM_CASES}); "
        "equivalence is not proved by this bounded oracle; recorded as an "
        "explicit defect-ledger entry"
    )
    original = list(mutant.original)
    mutated = list(mutant.mutated)
    if mutant.operator == "swap" and len(original) == 2:
        first, second = original
        if re.match(r"^(?:stp|str)\b", first) and re.match(r"^(?:stp|str)\b", second):
            return (
                base
                + "; equivalent (structural): the swapped stp/str stores write distinct "
                "output offsets and both execute with no intervening read, so their order "
                "is unobservable under the specification"
            )
        if (
            entry.get("op") == "mod"
            and re.match(r"^adcs\s+x\d+,\s*x\d+,\s*xzr$", first)
            and re.match(r"^adcs\s+x\d+,\s*x\d+,\s*xzr$", second)
        ):
            return (
                base
                + "; equivalent (structural, not machine-proved): the csel selects the "
                "computed chain only when the final carry is 1, which requires the high "
                "source limbs to be all-ones; under that condition both adcs orders "
                "produce identical limbs, and when the carry is 0 the csel keeps the "
                "original input"
            )
        return (
            base
            + "; swap survivor: the two instructions conflict syntactically but "
            "the reordering may be unobservable under the tested input class "
            "(candidate equivalence or missing input class)"
        )
    if mutant.operator == "flip" and len(original) == 1 and len(mutated) == 1:
        orig = original[0]
        mut = mutated[0]
        if re.match(r"^cmp\s+.*(?:xzr|#0)$", orig) and re.match(
            r"^cmn\s+.*(?:xzr|#0)$", mut
        ):
            return (
                base
                + "; equivalent (structural): cmp and cmn against zero set the same "
                "Z and N flags; the downstream csel consumes only the eq/ne condition, "
                "so the C/V differences are unobservable"
            )
        if (
            entry.get("op") == "optneg"
            and re.match(r"^sbcs\s", orig)
            and re.match(r"^subs\s", mut)
        ):
            return (
                base
                + "; equivalent (structural, not machine-proved): the preceding subs "
                "subtracts from the all-ones constant register, so it never borrows; "
                "sbcs with guaranteed zero borrow-in equals subs on all inputs"
            )
    if mutant.operator == "drop":
        base += (
            "; drop survivor: the dropped write/flag may be dead or masked by "
            "later writes under the stated preconditions (candidate equivalence)"
        )
    elif mutant.operator == "flip":
        base += (
            "; flip survivor: the flipped semantic effect is not observable "
            "through the specified postcondition on the tested inputs "
            "(candidate equivalence or fragile specification/constructor gap)"
        )
    return base


def evaluate_statement_mutation(
    entry: dict[str, Any],
    statement_text: str | None,
    original_sha256: str | None,
    binding_manifest: Path,
    statements_dir: Path,
) -> dict[str, Any]:
    task = entry["task"]
    result: dict[str, Any] = {
        "status": "blocked",
        "statement_path": entry["query_path"],
        "original_statement_sha256": original_sha256,
        "expected_conclusion_sha256": entry.get("expected_conclusion_sha256"),
    }
    if statement_text is None or original_sha256 is None:
        result["refusal"] = {"reason": "statement-missing", "detail": entry["query_path"]}
        return result
    try:
        mutants = generate_generic_statement_mutants(statement_text)
    except SampledRefusal as exc:
        result["status"] = "blocked"
        result["refusal"] = exc.as_dict()
        return result
    statements_dir.mkdir(parents=True, exist_ok=True)
    safe_task = re.sub(r"[^A-Za-z0-9_.-]", "_", task)
    records: list[dict[str, Any]] = []
    refused = 0
    accepted = 0
    blocked = 0
    for mutant in mutants:
        mutant_sha = mutant["mutant_statement_sha256"]
        digest_refused = mutant_sha != original_sha256
        query_path = statements_dir / f"{safe_task}__{mutant['id']}.txt"
        query_path.write_text(mutant["mutant_statement"], encoding="utf-8")
        lookup = mh.run_binding_lookup(
            BINDING_SCRIPT, binding_manifest, task, query_path
        )
        binding_refused = bool(lookup.get("refused"))
        record = {
            "id": mutant["id"],
            "operator": mutant["operator"],
            "description": mutant["description"],
            "old_text_sha256": mutant["old_text_sha256"],
            "old_text": mutant["old_text"],
            "new_text": mutant["new_text"],
            "mutant_statement": mutant["mutant_statement"],
            "mutant_statement_sha256": mutant_sha,
            "digest_refused": digest_refused,
            "binding_lookup": {
                "rc": lookup.get("rc"),
                "stdout": lookup.get("stdout"),
                "stderr": lookup.get("stderr"),
                "refused": binding_refused,
            },
            "refused_by_binding_checker": binding_refused,
        }
        if digest_refused and binding_refused:
            refused += 1
            record["status"] = "refused"
        else:
            accepted += 1
            record["status"] = "accepted_defect"
            record["defect"] = (
                "statement mutant was not refused by the digest/binding checker"
            )
        records.append(record)
    result.update(
        {
            "status": "evaluated",
            "mutants_generated": len(records),
            "refused": refused,
            "accepted_defects": accepted,
            "blocked_evaluation": blocked,
            "refusal_denominator": refused + accepted,
            "refusal_score": (
                f"{refused}/{refused + accepted}" if refused + accepted else "0/0"
            ),
            "mutants": records,
        }
    )
    return result


# ---------------------------------------------------------------------------
# Binding manifest and run/report assembly
# ---------------------------------------------------------------------------


def build_binding_manifest(sample: dict[str, Any], work_dir: Path) -> tuple[Path, dict[str, Any]]:
    tasks = []
    for entry in sample["selected"]:
        statement_path = ROOT / entry["query_path"]
        statement_sha = path_sha256(statement_path)
        object_path = ROOT / entry["object_path"]
        object_sha = path_sha256(object_path) if object_path.is_file() else None
        tasks.append(
            {
                "task": entry["task"],
                "arch": entry["arch"],
                "object_path": entry["object_path"],
                "object_sha256": object_sha,
                "statement_path": entry["query_path"],
                "statement_sha256": statement_sha,
                "expected_statement_sha256": entry["expected_conclusion_sha256"],
            }
        )
    manifest = {
        "schema": SCHEMA_BINDING,
        "source": "committed observation/statement digests for the sampled rows",
        "tasks": tasks,
    }
    work_dir.mkdir(parents=True, exist_ok=True)
    manifest_path = work_dir / "binding-manifest.json"
    manifest_path.write_text(canonical_json(manifest), encoding="utf-8")
    return manifest_path, {
        "entries": len(tasks),
        "sha256": sha256_text(canonical_json(manifest)),
        "scope": "scratch manifest built from committed observation digests",
    }


def build_results(
    sample: dict[str, Any], work_dir: Path
) -> dict[str, Any]:
    binding_manifest, binding_meta = build_binding_manifest(sample, work_dir)
    statements_dir = work_dir / "statements"
    rows: list[dict[str, Any]] = []
    survivors: list[dict[str, Any]] = []
    statement_defects: list[dict[str, Any]] = []
    blockers: list[dict[str, Any]] = []
    for entry in sample["selected"]:
        statement_text = None
        try:
            statement_text = mh.read_text_allowed(ROOT / entry["query_path"])
        except mh.Refusal:
            statement_text = None
        inputs, input_problems = input_evidence(entry)
        # Statement mutation first (independent of instruction model).
        statement_result = evaluate_statement_mutation(
            entry,
            statement_text,
            sha256_text(statement_text) if statement_text is not None else None,
            binding_manifest,
            statements_dir,
        )
        if statement_result.get("status") != "evaluated":
            blockers.append(
                {
                    "task": entry["task"],
                    "scope": "statement",
                    **statement_result.get("refusal", {}),
                }
            )
        else:
            for mutant in statement_result.get("mutants", []):
                if mutant.get("status") == "accepted_defect":
                    statement_defects.append(
                        {
                            "task": entry["task"],
                            "mutant_id": mutant["id"],
                            "operator": mutant["operator"],
                            "description": mutant["description"],
                            "reason": mutant.get("defect", ""),
                        }
                    )
        # Instruction mutation.
        instruction_result = evaluate_instruction_mutation(entry, statement_text, inputs)
        if instruction_result.get("status") != "evaluated":
            refusal = instruction_result.get("refusal", {})
            blockers.append(
                {
                    "task": entry["task"],
                    "scope": "instruction",
                    "reason": refusal.get("reason"),
                    "detail": refusal.get("detail"),
                }
            )
        else:
            for mutant in instruction_result.get("mutants", []):
                if mutant.get("status") == "survived":
                    survivors.append(
                        {
                            "task": entry["task"],
                            "mutant_id": mutant["id"],
                            "operator": mutant["operator"],
                            "category": mutant["category"],
                            "description": mutant["description"],
                            "reason": mutant.get("defect", ""),
                        }
                    )
        rows.append(
            {
                "task": entry["task"],
                "arch": entry["arch"],
                "op": entry["op"],
                "op_class": entry["op_class"],
                "family": entry["family"],
                "provenance": entry["provenance"],
                "construction": entry["construction"],
                "construction_kind": entry["construction_kind"],
                "stratum": entry["stratum"],
                "inclusion_probability": entry["inclusion_probability"],
                "inputs": inputs,
                "input_problems": input_problems,
                "instruction_mutation": instruction_result,
                "statement_mutation": statement_result,
            }
        )
    aggregate = aggregate_results(rows, blockers)
    return {
        "schema": SCHEMA_RESULTS,
        "task": TASK,
        "seed": SEED,
        "sample_size": sample["sample_size"],
        "population_size": sample["population"]["eligible_self_contained_accepted"],
        "sample_sha256": sha256_text(canonical_json(sample)),
        "config": {
            "mutation_seed": MUTATION_SEED,
            "random_cases": RANDOM_CASES,
            "minimize": False,
            "concrete_model": "tools/concrete_counterexample.py straight-line ARM subset; proves_correct always false",
            "statement_refusal": "SHA-256 digest mismatch against committed observation statement plus tools/sealed_capture_binding.sh lookup against a scratch manifest built from committed observation digests",
            "kernel_or_emission_run": False,
        },
        "binding_manifest": binding_meta,
        "rows": rows,
        "aggregate": aggregate,
        "survivors": survivors,
        "statement_defects": statement_defects,
        "blockers": blockers,
    }


def aggregate_results(
    rows: list[dict[str, Any]], blockers: list[dict[str, Any]]
) -> dict[str, Any]:
    instr_rows_evaluated = 0
    instr_rows_refused = 0
    instr_generated = 0
    instr_killed = 0
    instr_survived = 0
    instr_blocked_eval = 0
    stmt_rows_evaluated = 0
    stmt_rows_blocked = 0
    stmt_generated = 0
    stmt_refused = 0
    stmt_accepted = 0
    stmt_blocked_eval = 0
    instruction_refusal_classes: dict[str, int] = {}
    statement_blocked_classes: dict[str, int] = {}
    for row in rows:
        ins = row["instruction_mutation"]
        if ins.get("status") == "evaluated":
            instr_rows_evaluated += 1
            instr_generated += int(ins.get("mutants_generated", 0))
            instr_killed += int(ins.get("killed", 0))
            instr_survived += int(ins.get("survived", 0))
            instr_blocked_eval += int(ins.get("blocked_evaluation", 0))
        else:
            instr_rows_refused += 1
            reason = (ins.get("refusal") or {}).get("reason", "unknown")
            instruction_refusal_classes[reason] = instruction_refusal_classes.get(reason, 0) + 1
        st = row["statement_mutation"]
        if st.get("status") == "evaluated":
            stmt_rows_evaluated += 1
            stmt_generated += int(st.get("mutants_generated", 0))
            stmt_refused += int(st.get("refused", 0))
            stmt_accepted += int(st.get("accepted_defects", 0))
            stmt_blocked_eval += int(st.get("blocked_evaluation", 0))
        else:
            stmt_rows_blocked += 1
            reason = (st.get("refusal") or {}).get("reason", "unknown")
            statement_blocked_classes[reason] = statement_blocked_classes.get(reason, 0) + 1
    instr_denom = instr_killed + instr_survived
    stmt_denom = stmt_refused + stmt_accepted
    return {
        "instruction": {
            "rows_evaluated": instr_rows_evaluated,
            "rows_refused_or_blocked": instr_rows_refused,
            "mutants_generated": instr_generated,
            "killed": instr_killed,
            "survived": instr_survived,
            "blocked_evaluation": instr_blocked_eval,
            "score_denominator": instr_denom,
            "mutation_score": f"{instr_killed}/{instr_denom}" if instr_denom else "0/0",
            "refusal_classes": dict(sorted(instruction_refusal_classes.items())),
        },
        "statement": {
            "rows_evaluated": stmt_rows_evaluated,
            "rows_blocked": stmt_rows_blocked,
            "mutants_generated": stmt_generated,
            "refused": stmt_refused,
            "accepted_defects": stmt_accepted,
            "blocked_evaluation": stmt_blocked_eval,
            "refusal_denominator": stmt_denom,
            "refusal_score": f"{stmt_refused}/{stmt_denom}" if stmt_denom else "0/0",
            "blocked_classes": dict(sorted(statement_blocked_classes.items())),
        },
        "blocker_entries": len(blockers),
    }


def build_report_json(sample: dict[str, Any], results: dict[str, Any]) -> dict[str, Any]:
    rows = []
    for row in results["rows"]:
        ins = row["instruction_mutation"]
        st = row["statement_mutation"]
        rows.append(
            {
                "task": row["task"],
                "arch": row["arch"],
                "op": row["op"],
                "op_class": row["op_class"],
                "family": row["family"],
                "provenance": row["provenance"],
                "construction_kind": row["construction_kind"],
                "stratum": row["stratum"],
                "inclusion_probability": row["inclusion_probability"],
                "instruction_status": ins.get("status"),
                "instruction_refusal_reason": (ins.get("refusal") or {}).get("reason") if ins.get("status") != "evaluated" else None,
                "instruction_refusal_detail": (ins.get("refusal") or {}).get("detail") if ins.get("status") != "evaluated" else None,
                "instruction_mutants": ins.get("mutants_generated", 0),
                "instruction_killed": ins.get("killed", 0),
                "instruction_survived": ins.get("survived", 0),
                "instruction_blocked_evaluation": ins.get("blocked_evaluation", 0),
                "instruction_score": ins.get("mutation_score", "0/0") if ins.get("status") == "evaluated" else "blocked",
                "statement_status": st.get("status"),
                "statement_mutants": st.get("mutants_generated", 0),
                "statement_refused": st.get("refused", 0),
                "statement_accepted_defects": st.get("accepted_defects", 0),
                "statement_refusal_score": st.get("refusal_score", "0/0") if st.get("status") == "evaluated" else "blocked",
                "statement_refusal_reason": (st.get("refusal") or {}).get("reason") if st.get("status") != "evaluated" else None,
            }
        )
    return {
        "schema": SCHEMA_REPORT,
        "task": TASK,
        "seed": results["seed"],
        "population": sample["population"],
        "sample_size": sample["sample_size"],
        "stratum_count": sample["stratum_count"],
        "strata": [
            {
                "stratum": item["stratum"],
                "population": item["population"],
                "sample": item["sample"],
                "inclusion_probability": item["inclusion_probability"],
                "selected": item["selected"],
            }
            for item in sample["strata"]
        ],
        "aggregate": results["aggregate"],
        "rows": rows,
        "survivors": results["survivors"],
        "statement_defects": results["statement_defects"],
        "blockers": results["blockers"],
        "limits": [
            "Concrete counterexample search is a bounded development oracle, not a proof; proves_correct is always false.",
            "x86 rows are refused for instruction mutation because tools/concrete_counterexample.py models ARM only.",
            "Non-arm-supported or parser/model-unsupported ARM rows are refused with the exact reason and excluded from the instruction score denominator.",
            "Statement mutants are refused by committed statement SHA-256 binding and tools/sealed_capture_binding.sh; they are not parsed by HOL in this run.",
            "No kernel, sealed capture, or emission run was performed for this sample; no coverage, reserve, admission or soundness claim is made.",
            "Survivors are kept as explicit defect-ledger entries; the bounded oracle does not prove equivalence.",
        ],
    }


def render_report_md(report: dict[str, Any]) -> str:
    agg = report["aggregate"]
    lines = [
        f"# Sampled mutation report — {report['task']} (XCII.772)",
        "",
        f"- Seed: `{report['seed']}`",
        f"- Population: {report['population']['eligible_self_contained_accepted']} self-contained accepted rows "
        f"(excluded pending-repair/unbound: {report['population']['excluded_pending_repair_unbound']})",
        f"- Sample size: {report['sample_size']} across {report['stratum_count']} strata",
        f"- Instruction mutants: killed {agg['instruction']['killed']}, survived {agg['instruction']['survived']}, "
        f"blocked evaluations {agg['instruction']['blocked_evaluation']}, denominator {agg['instruction']['score_denominator']}, "
        f"score {agg['instruction']['mutation_score']}",
        f"- Statement mutants: refused {agg['statement']['refused']}, accepted defects {agg['statement']['accepted_defects']}, "
        f"blocked evaluations {agg['statement']['blocked_evaluation']}, denominator {agg['statement']['refusal_denominator']}, "
        f"refusal score {agg['statement']['refusal_score']}",
        f"- Instruction rows evaluated: {agg['instruction']['rows_evaluated']}; "
        f"rows refused/blocked: {agg['instruction']['rows_refused_or_blocked']}",
        "",
        "## Sample composition (strata)",
        "",
        "| stratum | population | sample | inclusion |",
        "|---|---:|---:|---:|",
    ]
    for item in report["strata"]:
        lines.append(
            f"| `{item['stratum']}` | {item['population']} | {item['sample']} | {item['inclusion_probability']} |"
        )
    lines.extend(
        [
            "",
            "## Per-row results",
            "",
            "| task | arch | instruction | killed/survived/blocked | instruction score | statement refused/total | statement refusal | blocker/refusal |",
            "|---|---|---|---:|---:|---:|---:|---|",
        ]
    )
    for row in report["rows"]:
        note = row.get("instruction_refusal_reason") or row.get("statement_refusal_reason") or ""
        if row.get("instruction_refusal_detail"):
            detail = row["instruction_refusal_detail"]
            if len(detail) > 60:
                detail = detail[:57] + "..."
            note = f"{note}: {detail}" if note else detail
        lines.append(
            f"| `{row['task']}` | {row['arch']} | {row['instruction_status']} | "
            f"{row['instruction_killed']}/{row['instruction_survived']}/{row['instruction_blocked_evaluation']} | "
            f"{row['instruction_score']} | {row['statement_refused']}/{row['statement_mutants']} | "
            f"{row['statement_refusal_score']} | {note} |"
        )
    lines.extend(["", "## Refusal/blocker classes", ""])
    lines.append("Instruction:")
    for key, value in sorted(agg["instruction"]["refusal_classes"].items()):
        lines.append(f"- `{key}`: {value}")
    lines.append("")
    lines.append("Statement:")
    for key, value in sorted(agg["statement"]["blocked_classes"].items()):
        lines.append(f"- `{key}`: {value}")
    if not agg["statement"]["blocked_classes"]:
        lines.append("- none")
    lines.extend(["", "## Survivor / defect ledger", ""])
    if report["survivors"]:
        lines.append("| task | mutant | operator | definition | reason |")
        lines.append("|---|---|---|---|---|")
        for item in report["survivors"]:
            lines.append(
                f"| `{item['task']}` | {item['mutant_id']} | {item['operator']} | "
                f"{item['description']} | {item['reason']} |"
            )
    else:
        lines.append("- No instruction survivors.")
    if report["statement_defects"]:
        lines.extend(["", "Statement defects:"])
        for item in report["statement_defects"]:
            lines.append(
                f"- `{item['task']}` {item['mutant_id']} ({item['operator']}): {item['reason']}"
            )
    else:
        lines.append("- No accepted statement-mutant defects.")
    lines.extend(["", "## Limits", ""])
    for limit in report["limits"]:
        lines.append(f"- {limit}")
    lines.append("")
    return "\n".join(lines)


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def _write_canonical(path: Path, obj: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(canonical_json(obj), encoding="utf-8")


def _check_file(path: Path, expected_text: str) -> tuple[bool, str]:
    if not path.is_file():
        return False, f"missing {relative_path(path)}"
    actual = path.read_text(encoding="utf-8")
    if actual != expected_text:
        return False, f"content differs: {relative_path(path)}"
    return True, "ok"


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)

    sample = sub.add_parser("sample", help="generate or check the deterministic sample")
    sample.add_argument("--out", default="")
    sample.add_argument("--check", default="")
    sample.add_argument("--sample-size", type=int, default=DEFAULT_SAMPLE_SIZE)
    sample.add_argument("--seed", default=SEED)

    run = sub.add_parser("run", help="run sampled mutation testing and write evidence")
    run.add_argument("--out-dir", default="research/experiments/xcii772")
    run.add_argument("--work-dir", default=str(DEFAULT_WORK_DIR))
    run.add_argument("--sample-size", type=int, default=DEFAULT_SAMPLE_SIZE)
    run.add_argument("--seed", default=SEED)
    run.add_argument("--check", action="store_true")
    return parser


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    try:
        if args.command == "sample":
            sample = build_sample(sample_size=args.sample_size, seed=args.seed)
            text = canonical_json(sample)
            if args.check:
                ok, message = _check_file(Path(args.check), text)
                if not ok:
                    print(f"sampled_mutation: sample check FAILED: {message}", file=sys.stderr)
                    return 1
                print(
                    "sampled_mutation: sample check OK "
                    f"rows={sample['sample_size']} population={sample['population']['eligible_self_contained_accepted']} "
                    f"strata={sample['stratum_count']}"
                )
                return 0
            if args.out:
                Path(args.out).parent.mkdir(parents=True, exist_ok=True)
                Path(args.out).write_text(text, encoding="utf-8")
                print(
                    f"sampled_mutation: wrote {relative_path(Path(args.out))} "
                    f"rows={sample['sample_size']} strata={sample['stratum_count']}",
                    file=sys.stderr,
                )
            else:
                print(text, end="")
            return 0
        if args.command == "run":
            out_dir = Path(args.out_dir)
            if not out_dir.is_absolute():
                out_dir = ROOT / out_dir
            work_dir = Path(args.work_dir)
            if not work_dir.is_absolute():
                work_dir = ROOT / work_dir
            sample = build_sample(sample_size=args.sample_size, seed=args.seed)
            results = build_results(sample, work_dir)
            report_json = build_report_json(sample, results)
            report_md = render_report_md(report_json)
            outputs = {
                "sample.json": canonical_json(sample),
                "results.json": canonical_json(results),
                "report.json": canonical_json(report_json),
                "report.md": report_md,
            }
            if args.check:
                failures = []
                for name, text in outputs.items():
                    ok, message = _check_file(out_dir / name, text)
                    if not ok:
                        failures.append(message)
                if failures:
                    print(
                        "sampled_mutation: run check FAILED: " + "; ".join(failures),
                        file=sys.stderr,
                    )
                    return 1
                agg = results["aggregate"]
                print(
                    "sampled_mutation: run check OK "
                    f"sample={sample['sample_size']} "
                    f"instruction={agg['instruction']['mutation_score']} "
                    f"statement={agg['statement']['refusal_score']}"
                )
                return 0
            out_dir.mkdir(parents=True, exist_ok=True)
            for name, text in outputs.items():
                (out_dir / name).write_text(text, encoding="utf-8")
            agg = results["aggregate"]
            print(
                "sampled_mutation: wrote evidence "
                f"sample={sample['sample_size']} "
                f"instruction={agg['instruction']['mutation_score']} "
                f"statement={agg['statement']['refusal_score']}",
                file=sys.stderr,
            )
            return 0
    except (SampledRefusal, mh.Refusal, cc.Refusal) as exc:
        print(
            f"sampled_mutation: refused: {getattr(exc, 'reason', type(exc).__name__)}: "
            f"{getattr(exc, 'detail', exc)}",
            file=sys.stderr,
        )
        return 2
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
