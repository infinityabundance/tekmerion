#!/usr/bin/env python3
"""Tracked progress toward the architectural doctrine and 898/898 (T11.126.8).

This tool is a deterministic, read-only derivation from committed reports and
measurement receipts.  It never modifies any input, never reads answer text or
protected proof paths, never runs a kernel/HOL process, and never writes under
`research/axis-a/`.  It emits:

  research/doctrine-progress.json
  research/doctrine-progress.md

The report tracks:
  * strict coverage progress toward 898/898 and its separate assurance lines;
  * the peak-memory 5x/10x/25x/50x/100x ladder anchored to the pinned completed
    witness baseline and the completed checked witness runs;
  * failed-construction scaling, snapshot restore and transaction/rollback
    measurements;
  * measured compact-evidence storage savings;
  * memory gate and decision status (pinned baseline, matched-policy overall and
    supplemental runtime-stage scopes, compile-policy matching);
  * open blockers;
  * the seven doctrine invariants and nine architectural multipliers with
    explicit implemented/prototype/open status and next actions.

Usage:
    python3 tools/doctrine_progress.py            # derive, validate, write
    python3 tools/doctrine_progress.py --check    # verify tracked reports
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path
from typing import Any

ROOT_DEFAULT = Path(__file__).resolve().parent.parent

SCHEMA = "tekmerion.doctrine-progress/v1"
TASK = "T11.126.8"
JSON_REL = "research/doctrine-progress.json"
MD_REL = "research/doctrine-progress.md"

# Inputs whose bytes determine the tracked report.  Everything here is read
# read-only; no generated axis-a file is rewritten.
SOURCE_PATHS = [
    "research/axis-a/coverage-summary.json",
    "research/axis-a/self-containment-admission-status.json",
    "research/axis-a/clean-provenance-status.json",
    "research/axis-a/proof-consultations.jsonl",
    "research/receipts/t11_124_3-measurements/dev_real_p384_old_matched.json",
    "research/receipts/t11_126_4-measurements/bench.json",
    "research/receipts/t11_126_4-measurements/ingest.json",
    "research/receipts/t11_126_5-measurements/t11_126_5_summary.json",
    "research/receipts/t11_126_6-measurements/failed_construction_benchmark.json",
    "research/receipts/t11_126_7-measurements/stats_receipts.json",
    "research/receipts/t11_126_7-measurements/stats_huge.json",
    "research/receipts/t11_126_10-measurements/target_900_summary.json",
    "research/receipts/t11_126_10-measurements/target_900_refusal_lines.txt",
    "research/receipts/t11_126_12-measurements/t11_126_12_summary.json",
    "research/receipts/t11_126_13-measurements/t11_126_13_gate_summary.json",
    "research/receipts/t11_126_14-measurements/dev_real_p384_summary.json",
    "research/decisions/0027-memory-accounting-model-and-exclusive-host-mode.md",
    "research/decisions/0029-runtime-stage-cgroup-gate.md",
]

COVERAGE_REL = "research/axis-a/coverage-summary.json"
STRICT_REL = "research/axis-a/self-containment-admission-status.json"
CLEAN_REL = "research/axis-a/clean-provenance-status.json"
PROOF_LOG_REL = "research/axis-a/proof-consultations.jsonl"
T4_BENCH_REL = "research/receipts/t11_126_4-measurements/bench.json"
T4_INGEST_REL = "research/receipts/t11_126_4-measurements/ingest.json"
T5_SUMMARY_REL = "research/receipts/t11_126_5-measurements/t11_126_5_summary.json"
FCB_REPORT_REL = "research/receipts/t11_126_6-measurements/failed_construction_benchmark.json"
T7_RECEIPTS_REL = "research/receipts/t11_126_7-measurements/stats_receipts.json"
T7_HUGE_REL = "research/receipts/t11_126_7-measurements/stats_huge.json"
T10_SUMMARY_REL = "research/receipts/t11_126_10-measurements/target_900_summary.json"
T10_REFUSAL_REL = "research/receipts/t11_126_10-measurements/target_900_refusal_lines.txt"
T12_SUMMARY_REL = "research/receipts/t11_126_12-measurements/t11_126_12_summary.json"
T13_SUMMARY_REL = "research/receipts/t11_126_13-measurements/t11_126_13_gate_summary.json"
T14_SUMMARY_REL = "research/receipts/t11_126_14-measurements/dev_real_p384_summary.json"
DECISION_0027_REL = "research/decisions/0027-memory-accounting-model-and-exclusive-host-mode.md"
DECISION_0029_REL = "research/decisions/0029-runtime-stage-cgroup-gate.md"

ALLOWED_STATUS = {"implemented", "prototype", "open"}
LADDER_RUNGS = (5, 10, 25, 50, 100)
SUB_GIGABYTE_BYTES = 1024 ** 3

# The doctrine invariants (seven) and multipliers (nine).  Status is an honest
# assessment of the repository mechanisms referenced here: "prototype" means a
# tested standalone tool, benchmark, or unintegrated subsystem mechanism;
# "implemented" means production-wired and measured; "open" means no concrete
# mechanism exists.  Numeric progress is derived from the sources at runtime,
# never stored here.
INVARIANTS = [
    {
        "id": "I1",
        "statement": "Never compute twice what can be snapshotted.",
        "status": "prototype",
        "mechanisms": [
            "tools/math_state_snapshot.py",
            "tools/mathematical_transaction.py",
            "tools/failed_construction_benchmark.py",
        ],
        "evidence": [
            "research/decisions/0017-full-mathematical-state-snapshots-with-trust-fence.md",
            "research/receipts/t11_126_4-mathematical-transactions.md",
            "research/receipts/t11_126_6-failed-construction-scaling.md",
            "tests/test_math_state_snapshot.py",
            "tests/test_mathematical_transaction.py",
        ],
        "tracked_metric": "transactions.snapshot_isolation, transactions.restore, failed_construction.restore",
        "next_action": "Wire layered snapshots/restore into the production construction path with the decision-0017 trust fence (no theorem-value marshaling) and matched-policy measurements.",
        "admission_translation": "Reuse certified intermediate state only through the trust fence; a snapshot never substitutes for a kernel verdict, provenance check, or official admission.",
    },
    {
        "id": "I2",
        "statement": "Never solve twice what can be canonicalised.",
        "status": "prototype",
        "mechanisms": [
            "tools/linear_bound_cert.py",
            "tools/sparse_linear_cert.rs",
            "tools/incremental_dsfb.rs",
            "tools/mathematical_transaction.py",
            "tools/evidence_store.py",
        ],
        "evidence": [
            "research/receipts/xcii756-linear-bound-cert.md",
            "research/receipts/xcii733-adaptive-sparse-linear-certificate.md",
            "research/receipts/t11_126_4-mathematical-transactions.md",
            "research/receipts/t11_126_7-compact-evidence-infrastructure.md",
        ],
        "tracked_metric": "compact_evidence.receipts, compact_evidence.huge, transactions.snapshot_isolation",
        "next_action": "Complete T11.118.11 certified proof-preserving canonicalisation/equivalence recognition and measure correspondence-checking cost; keep canonical identity distinct from semantic equality.",
        "admission_translation": "A canonical form is an indexing/reuse device; admission still requires exact certificate replay, statement binding, and provenance.",
    },
    {
        "id": "I3",
        "statement": "Never prove individually what can be generalised.",
        "status": "prototype",
        "mechanisms": [
            "tools/bridge_fwd_mont.ml",
            "tools/bridge.ml",
            "tools/coverage_frontier.py",
        ],
        "evidence": [
            "research/receipts/t11_126_10-fwd-integrality-aggregate.md",
            "research/receipts/xcii729-width-generic-instantiation.md",
            "research/receipts/xcii756-linear-bound-cert.md",
            "research/axis-a/coverage-frontier.md",
        ],
        "tracked_metric": "open_blockers.fwd_mont_branch_19, coverage.unsupported",
        "next_action": "Capture the 19th-branch state and extend the bounded generic binary-force/carry/CG-rounding closure within explicit caps; generalise by certified primitives rather than routine-specific text.",
        "admission_translation": "Generalised kernel rules can close multiple obligations only after official evaluator OK, independent admission, provenance, and zero-proof-consultation checks.",
    },
    {
        "id": "I4",
        "statement": "Never reconstruct what can be incrementally extended.",
        "status": "prototype",
        "mechanisms": [
            "tools/incremental_dsfb.rs",
            "tools/incremental_dsfb_bench.py",
            "tools/mathematical_transaction.py",
            "tools/lemma_cache.py",
        ],
        "evidence": [
            "research/receipts/xcii734-incremental-dsfb.md",
            "research/receipts/xcii734-incremental-dsfb-benchmark.json",
            "research/receipts/t11_126_4-mathematical-transactions.md",
        ],
        "tracked_metric": "failed_construction.scaling, transactions.verified_commit",
        "next_action": "Port incremental exact RREF/nullspace/residual propagation from the prototype into the production arithmetic-derive path and measure matched sealed captures.",
        "admission_translation": "Incremental extension may reuse verified state, but every newly admitted answer still needs full independent replay and binding.",
    },
    {
        "id": "I5",
        "statement": "Never expand what can be represented compactly.",
        "status": "prototype",
        "mechanisms": [
            "tools/evidence_store.py",
            "tools/linear_bound_cert.py",
            "tools/bridge_fwd_mont.ml",
            "tools/mathematical_transaction.py",
        ],
        "evidence": [
            "research/receipts/t11_126_7-compact-evidence-infrastructure.md",
            "research/receipts/t11_123_9-fwd-linear-certificate.md",
            "research/receipts/t11_126_4-mathematical-transactions.md",
        ],
        "tracked_metric": "compact_evidence.receipts.overall_ratio, compact_evidence.huge.overall_ratio, transactions.failure_rollback.uniform_obstruction",
        "next_action": "Move compact bounded certificates/obstruction records and content-addressed evidence into production use; keep every committed blob below the 8 MiB limit.",
        "admission_translation": "Compression and compact representation are transport/storage optimizations; they do not weaken exact arithmetic, certificate checking, or evidence integrity.",
    },
    {
        "id": "I6",
        "statement": "Never retain what is mathematically dead.",
        "status": "prototype",
        "mechanisms": [
            "tools/mathematical_transaction.py",
            "tools/failed_construction_benchmark.py",
            "tools/bridge.ml",
            "tools/bridge_fwd_mont.ml",
        ],
        "evidence": [
            "research/receipts/t11_126_4-mathematical-transactions.md",
            "research/receipts/t11_126_6-failed-construction-scaling.md",
            "research/receipts/t11_126_14-bridge-cache-retention.md",
        ],
        "tracked_metric": "failed_construction.scaling.slope_bytes_per_failure, transactions.failure_rollback, failed_construction.restore",
        "next_action": "Extend the implemented attempt-scoped bridge cache clearing and measured abandoned-state drop to emitter liveness/dead-fact elimination (T11.123.4/.9) under matched measurements.",
        "admission_translation": "Discarded construction state never counts as knowledge; only bounded obstruction records feed scheduling, and they have no exclusion or verdict authority.",
    },
    {
        "id": "I7",
        "statement": "Never search blindly where an exact obstruction can guide discovery.",
        "status": "prototype",
        "mechanisms": [
            "tools/incremental_dsfb.rs",
            "tools/linear_bound_cert.py",
            "tools/failure_memory.py",
            "tools/coverage_frontier.py",
        ],
        "evidence": [
            "research/receipts/xcii734-incremental-dsfb.md",
            "research/receipts/t11_126_4-mathematical-transactions.md",
            "research/16-DSFB-FRONTIER-2026-12.md",
            "dev/failure_store/store.py",
        ],
        "tracked_metric": "open_blockers.fwd_mont_branch_19, strict_admissions.proof_consultation_log_lines",
        "next_action": "Use exact obstruction witnesses to reject irrelevant candidate rows and guide the 19th-branch closure; keep fail-closed caps and zero human-proof consultation.",
        "admission_translation": "Obstruction-guided discovery proposes; only a kernel-checked verdict with exact provenance and independent admission may add a row.",
    },
]

MULTIPLIERS = [
    {
        "id": "M1",
        "name": "snapshots",
        "status": "prototype",
        "mechanisms": [
            "tools/math_state_snapshot.py",
            "tools/mathematical_transaction.py",
            "tools/failed_construction_benchmark.py",
        ],
        "evidence": [
            "research/decisions/0017-full-mathematical-state-snapshots-with-trust-fence.md",
            "research/receipts/t11_126_6-failed-construction-scaling.md",
            "research/receipts/t11_126_4-mathematical-transactions.md",
        ],
        "observed_in": "transactions.restore, transactions.snapshot_isolation, failed_construction.restore",
        "next_action": "Production-wire layered snapshots/restore with trust-fence verification before obligations.",
    },
    {
        "id": "M2",
        "name": "canonicalisation",
        "status": "prototype",
        "mechanisms": [
            "tools/linear_bound_cert.py",
            "tools/sparse_linear_cert.rs",
            "tools/incremental_dsfb.rs",
            "tools/evidence_store.py",
        ],
        "evidence": [
            "research/receipts/xcii756-linear-bound-cert.md",
            "research/receipts/xcii733-adaptive-sparse-linear-certificate.md",
            "research/receipts/xcii734-incremental-dsfb.md",
            "research/receipts/t11_126_7-compact-evidence-infrastructure.md",
        ],
        "observed_in": "compact_evidence, transactions.snapshot_isolation",
        "next_action": "Complete T11.118.11 certified canonicalisation and proof-preserving equivalence recognition with correspondence-cost metrics.",
    },
    {
        "id": "M3",
        "name": "generalisation",
        "status": "prototype",
        "mechanisms": [
            "tools/bridge_fwd_mont.ml",
            "tools/bridge.ml",
            "tools/coverage_frontier.py",
        ],
        "evidence": [
            "research/receipts/t11_126_10-fwd-integrality-aggregate.md",
            "research/receipts/xcii729-width-generic-instantiation.md",
            "research/axis-a/coverage-frontier.md",
        ],
        "observed_in": "open_blockers.fwd_mont_branch_19, coverage",
        "next_action": "Generalise the bounded certificate/carry closure to the 19th branch and width-parametric constructors (T11.118.13).",
    },
    {
        "id": "M4",
        "name": "hash-consing",
        "status": "prototype",
        "mechanisms": [
            "tools/mathematical_transaction.py",
            "tools/evidence_store.py",
            "tools/math_state_snapshot.py",
        ],
        "evidence": [
            "research/receipts/t11_126_4-mathematical-transactions.md",
            "research/receipts/t11_126_7-compact-evidence-infrastructure.md",
            "research/decisions/0017-full-mathematical-state-snapshots-with-trust-fence.md",
        ],
        "observed_in": "transactions.bounded_cache, compact_evidence.receipts",
        "next_action": "Carry weak interning/content addressing into the shared construction representation without assuming hash identity implies semantic equivalence.",
    },
    {
        "id": "M5",
        "name": "liveness",
        "status": "prototype",
        "mechanisms": [
            "tools/mathematical_transaction.py",
            "tools/failed_construction_benchmark.py",
            "tools/bridge.ml",
            "tools/bridge_fwd_mont.ml",
            "tools/memory_ledger.py",
        ],
        "evidence": [
            "research/receipts/t11_126_6-failed-construction-scaling.md",
            "research/receipts/t11_126_14-bridge-cache-retention.md",
            "research/receipts/t11_126_4-mathematical-transactions.md",
        ],
        "observed_in": "failed_construction.scaling, transactions.failure_rollback, gates",
        "next_action": "Implement emitter last-use dead-fact dropping and pebbling-aware scheduling (T11.123.4/.11); the bridge attempt-scoped cleanup is already source-wired.",
    },
    {
        "id": "M6",
        "name": "incremental computation",
        "status": "prototype",
        "mechanisms": [
            "tools/incremental_dsfb.rs",
            "tools/incremental_dsfb_bench.py",
            "tools/mathematical_transaction.py",
            "tools/lemma_cache.py",
        ],
        "evidence": [
            "research/receipts/xcii734-incremental-dsfb.md",
            "research/receipts/t11_126_4-mathematical-transactions.md",
        ],
        "observed_in": "failed_construction, transactions.verified_commit",
        "next_action": "Integrate the incremental exact engine into production construction and measure matched end-to-end runs.",
    },
    {
        "id": "M7",
        "name": "DSFB",
        "status": "prototype",
        "mechanisms": [
            "tools/incremental_dsfb.rs",
            "tools/linear_bound_cert.py",
            "tools/failure_memory.py",
            "tools/coverage_frontier.py",
        ],
        "evidence": [
            "research/receipts/xcii734-incremental-dsfb.md",
            "research/receipts/t11_126_4-mathematical-transactions.md",
            "research/16-DSFB-FRONTIER-2026-12.md",
        ],
        "observed_in": "transactions.failure_rollback.uniform_obstruction, strict_admissions.proof_consultation_log_lines",
        "next_action": "Advance obstruction-indexed discovery toward a kernel-checked development close with a measured causal ablation; do not claim autonomy.",
    },
    {
        "id": "M8",
        "name": "dependency-directed invalidation",
        "status": "prototype",
        "mechanisms": [
            "tools/mathematical_transaction.py",
            "tools/incremental_dsfb.rs",
            "tools/lemma_cache.py",
            "dev/failure_store/store.py",
        ],
        "evidence": [
            "research/receipts/t11_126_4-mathematical-transactions.md",
            "research/receipts/xcii734-incremental-dsfb.md",
        ],
        "observed_in": "transactions.failure_rollback, transactions.snapshot_isolation, failed_construction.scaling",
        "next_action": "Wire dependency-directed invalidation into the shared construction context and proof/certificate replay (T11.118.16, T11.124.9).",
    },
    {
        "id": "M9",
        "name": "memory-aware planning",
        "status": "prototype",
        "mechanisms": [
            "tools/memory_ledger.py",
            "tools/cap.sh",
            "tools/cap_rss.sh",
            "tools/mem_policy.py",
            "tools/mathematical_transaction.py",
            "tools/tomont_memory_diagnosis.py",
        ],
        "evidence": [
            "research/decisions/0027-memory-accounting-model-and-exclusive-host-mode.md",
            "research/decisions/0029-runtime-stage-cgroup-gate.md",
            "research/receipts/t11_126_5-measurement-taxonomy.md",
            "research/receipts/t11_126_13-runtime-stage-cgroup-gate.md",
            "research/receipts/t11_126_4-mathematical-transactions.md",
        ],
        "observed_in": "memory_ladder, gates_and_decisions, transactions.admission",
        "next_action": "Turn the implemented measurement taxonomy/gates into a predictive planner J(d)=alpha*T+beta*M_peak+gamma*A+delta*S subject to identical assurance.",
    },
]


class DoctrineError(RuntimeError):
    """Raised when an input is missing, malformed, inconsistent, or unsafe."""


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def read_text(root: Path, rel: str) -> str:
    path = root / rel
    if not path.is_file():
        raise DoctrineError(f"missing required input: {rel}")
    try:
        return path.read_text(encoding="utf-8")
    except OSError as exc:
        raise DoctrineError(f"cannot read {rel}: {exc}") from exc


def read_json(root: Path, rel: str) -> dict[str, Any]:
    text = read_text(root, rel)
    try:
        data = json.loads(text)
    except json.JSONDecodeError as exc:
        raise DoctrineError(f"invalid JSON in {rel}: {exc}") from exc
    if not isinstance(data, dict):
        raise DoctrineError(f"{rel}: expected a JSON object")
    return data


def round6(value: float) -> float:
    return round(float(value), 6)


def ocaml_param(obj: dict[str, Any]) -> str | None:
    if isinstance(obj.get("effective_ocamlparam"), str):
        return obj["effective_ocamlparam"]
    policy = obj.get("compile_memory_policy")
    if isinstance(policy, dict):
        for key in ("effective_ocamlparam", "ocamlparam"):
            if isinstance(policy.get(key), str):
                return policy[key]
    return None


def decision_status(text: str) -> str | None:
    match = re.search(r"- \*\*Status:\*\*\s*(.*?)(?=\n- \*\*|\n\n)", text, re.S)
    if not match:
        return None
    return re.sub(r"\s+", " ", match.group(1)).strip()


def build_document(root: Path) -> dict[str, Any]:
    sources: list[dict[str, Any]] = []

    def source_entry(rel: str) -> dict[str, Any]:
        path = root / rel
        if not path.is_file():
            raise DoctrineError(f"missing required source: {rel}")
        entry = {
            "path": rel,
            "bytes": path.stat().st_size,
            "sha256": sha256_file(path),
        }
        if rel not in {item["path"] for item in sources}:
            sources.append(entry)
        return entry

    for rel in SOURCE_PATHS:
        source_entry(rel)

    # --- strict coverage / 898 objective -----------------------------------
    cov = read_json(root, COVERAGE_REL)
    total = int(cov["total"])
    accepted = int(cov["official_accepted"])
    unsupported = int(cov["unsupported"])
    official_failure = int(cov["official_failure"])
    superseded = int(cov["superseded"])
    by_arch = {}
    for arch in ("arm", "x86"):
        arch_row = cov.get("by_arch", {}).get(arch, {})
        by_arch[arch] = {
            "accepted": int(arch_row.get("accepted", 0)),
            "unsupported": int(arch_row.get("unsupported", 0)),
            "official_failure": int(arch_row.get("official_failure", 0)),
            "superseded": int(arch_row.get("superseded", 0)),
        }
    strict_summary = read_json(root, STRICT_REL)["summary"]
    clean = read_json(root, CLEAN_REL)
    clean_count = int(clean.get("count", clean.get("third_headline", {}).get("count", 0)))
    clean_tasks = clean.get("third_headline", {}).get("tasks", [])
    if not isinstance(clean_tasks, list):
        clean_tasks = []
    proof_log_lines = len(read_text(root, PROOF_LOG_REL).splitlines())

    coverage = {
        "corpus": cov.get("corpus"),
        "total": total,
        "official_accepted": accepted,
        "unsupported": unsupported,
        "official_failure": official_failure,
        "superseded": superseded,
        "accepted_fraction_percent": round6(accepted * 100.0 / total) if total else None,
        "by_arch": by_arch,
        "provenance": cov.get("provenance"),
        "construction": cov.get("construction"),
        "strict_admission": {
            "headline": strict_summary.get("strict_headline"),
            "self_contained_accepted": int(strict_summary["self_contained_accepted"]),
            "strict_admission_eligible_rows": int(strict_summary["strict_admission_eligible_rows"]),
            "pending_repair_unbound": int(strict_summary["pending_repair_unbound"]),
            "strict_admission_ineligible_rows": int(strict_summary["strict_admission_ineligible_rows"]),
            "distinct_unbound_identifiers": int(strict_summary["distinct_unbound_identifiers"]),
            "unbound_identifier_occurrences": int(strict_summary["unbound_identifier_occurrences"]),
        },
        "clean_provenance": {
            "rule_id": clean.get("rule_id"),
            "count": clean_count,
            "headline": clean.get("headline"),
            "goal_metric": bool(clean.get("goal_metric", False)),
            "separate_from_official_coverage": bool(clean.get("separate_from_official_coverage", False)),
            "separate_from_strict_self_containment": bool(clean.get("separate_from_strict_self_containment", False)),
            "independently_constructed_claim": bool(clean.get("independently_constructed_claim", False)),
            "excluded_post_lock_rows": len(clean.get("excluded_post_lock_rows", []) or []),
            "post_lock_rows_exact_boundary": int(strict_summary.get("post_lock_rows", 0))
            if "post_lock_rows" in strict_summary
            else len(clean.get("included_rows", []) or []) + len(clean.get("excluded_post_lock_rows", []) or []),
            "tasks": clean_tasks,
        },
        "proof_consultation_log_lines": proof_log_lines,
    }

    # --- memory ladder ------------------------------------------------------
    t5 = read_json(root, T5_SUMMARY_REL)
    pin = t5["pinned_baseline"]
    pin_expected = pin["expected_metrics"]
    pin_path = pin["path"]
    pin_actual_sha = sha256_file(root / pin_path)
    pinned = {
        "workload": pin.get("workload"),
        "path": pin_path,
        "pinned_sha256": pin.get("sha256"),
        "actual_sha256": pin_actual_sha,
        "sha256_verified": pin_actual_sha == pin.get("sha256"),
        "expected_metrics": pin_expected,
        "peak_cgroup_bytes": int(pin_expected["peak_cgroup_bytes"]),
        "source": T5_SUMMARY_REL,
    }
    source_entry(pin_path)

    t12 = read_json(root, T12_SUMMARY_REL)
    t12_cur = t12["after_fix_matched_pair"]["current_witness"]
    t12_old = t12["after_fix_matched_pair"]["old"]
    t14 = read_json(root, T14_SUMMARY_REL)
    completed_runs = [
        {
            "id": "t11_126_12_current_witness_fix",
            "source": T12_SUMMARY_REL + "#after_fix_matched_pair.current_witness",
            "checked": bool(t12_cur.get("checked")),
            "verdict_present": bool(t12_cur.get("verdict_line")),
            "whole_capture_cgroup_bytes": int(t12_cur["bytes_accounting"]["peak_cgroup_bytes"]),
            "runtime_stage_cgroup_bytes": int(
                t12_cur["rss_stage_attribution"]["runtime_stage_max_current_bytes"]
            ),
            "compile_memory_policy": ocaml_param(t12_cur),
            "answer_bytes": t12_cur.get("patched_answer", {}).get("bytes"),
            "answer_sha256": t12_cur.get("patched_answer", {}).get("sha256"),
        },
        {
            "id": "t11_126_14_dev_real_p384",
            "source": T14_SUMMARY_REL,
            "checked": bool(t14.get("checked")),
            "verdict_present": bool(t14.get("verdict_line")),
            "whole_capture_cgroup_bytes": int(t14["rss_summary"]["max_peak_bytes"]),
            "runtime_stage_cgroup_bytes": int(
                t14["rss_stage_attribution"]["runtime_stage_max_current_bytes"]
            ),
            "compile_memory_policy": ocaml_param(t14),
            "answer_bytes": t14.get("patched_answer", {}).get("bytes"),
            "answer_sha256": t14.get("patched_answer", {}).get("sha256"),
        },
    ]
    pin_bytes = pinned["peak_cgroup_bytes"]
    for run in completed_runs:
        run["raw_ratio_to_pinned"] = round6(pin_bytes / run["whole_capture_cgroup_bytes"])
        run["raw_reduction_fraction"] = round6(
            1.0 - run["whole_capture_cgroup_bytes"] / pin_bytes
        )
    checked_runs = [r for r in completed_runs if r["checked"]]
    if not checked_runs:
        raise DoctrineError("no completed checked witness run found")
    best_run = min(checked_runs, key=lambda r: r["whole_capture_cgroup_bytes"])
    best_whole = int(best_run["whole_capture_cgroup_bytes"])
    best_runtime = min(int(r["runtime_stage_cgroup_bytes"]) for r in checked_runs)
    ladder = []
    for multiple in LADDER_RUNGS:
        budget = pin_bytes // multiple
        ladder.append(
            {
                "multiple": multiple,
                "budget_bytes": budget,
                "best_completed_whole_capture_bytes": best_whole,
                "met": best_whole <= budget,
                "gap_bytes": best_whole - budget if best_whole > budget else 0,
            }
        )
    memory_ladder = {
        "anchor": pinned,
        "completed_runs": completed_runs,
        "best_completed_run": best_run["id"],
        "best_completed_whole_capture_bytes": best_whole,
        "best_completed_raw_ratio_to_pinned": round6(pin_bytes / best_whole),
        "best_completed_raw_reduction_fraction": round6(1.0 - best_whole / pin_bytes),
        "best_completed_runtime_stage_bytes": best_runtime,
        "best_completed_runtime_stage_raw_ratio_to_pinned": round6(pin_bytes / best_runtime),
        "ladder": ladder,
        "any_rung_met": any(rung["met"] for rung in ladder),
        "gate_verified_pinned_reduction": False,
        "honest_limits": [
            "Raw whole-capture ratios compare completed kernel-checked runs to the pinned baseline, which carries no recorded compile policy; the permanent-pin gate is not_comparable on compile policy, so these are not gate-verified reductions.",
            "The runtime-stage value is the supplemental sampled memory.current maximum after the build boundary; it is not a whole-capture or permanent-pin pass.",
            "No ladder rung (5x/10x/25x/50x/100x) is met by the completed checked witness runs.",
        ],
    }

    # --- failed-construction scaling and transactions -----------------------
    fcb = read_json(root, FCB_REPORT_REL)
    fc = fcb["scaling"]["failed_construction"]
    restore_case = fcb["cases"]["restore_100"]
    restoration = restore_case.get("restoration", {})
    mixed_retain_last = fcb["scaling"]["mixed_retain"]["points"][-1]
    abandoned_last = fcb["scaling"]["abandoned_vs_legitimate"][-1]
    failed_construction = {
        "source": FCB_REPORT_REL,
        "gate_passed": bool(fcb["gate"]["passed"]),
        "gate_failures": fcb["gate"]["failures"],
        "errors": int(fcb["done"]["errors"]),
        "kernel_fp_unchanged": bool(fcb["done"]["kernel_fp_unchanged"]),
        "kernel_fp": fcb["done"].get("kernel_fp"),
        "scaling": {
            "points": [
                {
                    "case": p["case"],
                    "n": int(p["n"]),
                    "live_delta_bytes": int(p["live_delta_bytes"]),
                    "peak_live_bytes": int(p["peak_live_bytes"]),
                    "max_rss_kb": int(p["max_rss_kb"]),
                    "elapsed_s": p["elapsed_s"],
                    "case_alloc_bytes": int(p["case_alloc_bytes"]),
                }
                for p in fc["points"]
            ],
            "min_live_delta_bytes": int(fc["min_delta_bytes"]),
            "max_live_delta_bytes": int(fc["max_delta_bytes"]),
            "slope_bytes_per_failure": fc["slope_bytes_per_failure"],
            "peak_live_slope": fc["peak_live_slope"],
            "max_rss_kb_slope": fc["max_rss_kb_slope"],
            "elapsed_slope": fc["elapsed_slope"],
        },
        "mixed_drop_control": {
            "max_delta_bytes": int(fcb["scaling"]["mixed_drop_control"]["max_delta_bytes"]),
            "slope_bytes_per_step": fcb["scaling"]["mixed_drop_control"]["slope_bytes_per_step"],
        },
        "mixed_retain_last": {
            "n": int(mixed_retain_last["n"]),
            "retained_thms": int(mixed_retain_last["retained_thms"]),
            "retained_tree_nodes": int(mixed_retain_last["retained_tree_nodes"]),
            "live_delta_bytes": int(mixed_retain_last["live_delta_bytes"]),
            "legit_bytes_per_retained_theorem": mixed_retain_last[
                "legit_bytes_per_retained_theorem"
            ],
        },
        "abandoned_vs_legitimate_last": {
            "n": int(abandoned_last["n"]),
            "abandoned_delta_bytes": int(abandoned_last["abandoned_delta_bytes"]),
            "abandoned_bytes_per_step": abandoned_last["abandoned_bytes_per_step"],
            "legit_growth_bytes": int(abandoned_last["legit_growth_bytes"]),
            "legit_bytes_per_retained_theorem": abandoned_last[
                "legit_bytes_per_retained_theorem"
            ],
        },
        "restore": {
            "case": "restore_100",
            "restore_count": int(restore_case["restore_count"]),
            "snapshot_verified": int(restore_case["snapshot_verified"]),
            "live_delta_bytes": int(restore_case["live_delta_bytes"]),
            "verified": int(fcb["restore_verified"]["restore_100"]["verified"]),
            "total": int(fcb["restore_verified"]["restore_100"]["total"]),
            "max_abs_delta_bytes": restoration.get("max_abs_delta_bytes"),
            "final_delta_bytes": restoration.get("final_delta_bytes"),
            "mean_restore_elapsed_s": restoration.get("mean_restore_elapsed_s"),
            "max_restore_elapsed_s": restoration.get("max_restore_elapsed_s"),
        },
    }

    bench = read_json(root, T4_BENCH_REL)
    ingest = read_json(root, T4_INGEST_REL)
    transactions = {
        "sources": [T4_BENCH_REL, T4_INGEST_REL],
        "failure_rollback": {
            "live_byte_slope": bench["failure_rollback"]["live_byte_slope"],
            "live_node_slope": bench["failure_rollback"]["live_node_slope"],
            "uniform_obstruction": {
                "occurrences": int(
                    bench["failure_rollback"]["uniform_obstruction"]["occurrences"]
                ),
                "ledger_records": int(
                    bench["failure_rollback"]["uniform_obstruction"]["ledger_records"]
                ),
                "ledger_bytes": int(
                    bench["failure_rollback"]["uniform_obstruction"]["ledger_bytes"]
                ),
                "max_obstruction_bytes": int(
                    bench["failure_rollback"]["uniform_obstruction"]["max_obstruction_bytes"]
                ),
                "ledger_max_bytes_bound": int(
                    bench["failure_rollback"]["uniform_obstruction"][
                        "ledger_max_bytes_bound"
                    ]
                ),
            },
        },
        "snapshot_isolation": {
            "committed_digest_unchanged": bool(
                bench["snapshot_isolation"]["committed_digest_unchanged"]
            ),
            "shared_base_nodes_snap0_tx1_snapshot": int(
                bench["snapshot_isolation"]["shared_base_nodes_snap0_tx1_snapshot"]
            ),
            "shared_base_nodes_snap0_tx2": int(
                bench["snapshot_isolation"]["shared_base_nodes_snap0_tx2"]
            ),
            "snapshot_survived_rollback": bool(
                bench["snapshot_isolation"]["snapshot_survived_rollback"]
            ),
            "tx1_sees_tx2": bool(bench["snapshot_isolation"]["tx1_sees_tx2"]),
            "tx2_sees_tx1": bool(bench["snapshot_isolation"]["tx2_sees_tx1"]),
            "tx1_snapshot_reachable_nodes": int(
                bench["snapshot_isolation"]["tx1_snapshot_reachable_nodes"]
            ),
            "tx2_reachable_nodes": int(
                bench["snapshot_isolation"]["tx2_reachable_nodes"]
            ),
        },
        "restore": {
            "verified": int(bench["restore"]["verified"]),
            "iterations": int(bench["restore"]["iterations"]),
            "snapshot_restore_verified": bool(
                bench["restore"]["snapshot_restore_verified"]
            ),
            "final_delta_nodes": int(bench["restore"]["final_delta_nodes"]),
            "max_abs_delta_nodes": int(bench["restore"]["max_abs_delta_nodes"]),
            "delta_nodes_slope": bench["restore"]["delta_nodes_slope"],
            "committed_entries_after_restore": int(
                bench["restore"]["committed_entries_after_restore"]
            ),
        },
        "commit_rejection": {
            "rejected_attempts": int(bench["commit_rejection"]["rejected_attempts"]),
            "expected_rejections": int(bench["commit_rejection"]["expected_rejections"]),
            "committed_unchanged": bool(bench["commit_rejection"]["committed_unchanged"]),
        },
        "verified_commit": {
            "commits": int(bench["verified_commit"]["commits"]),
            "committed_entries": int(bench["verified_commit"]["committed_entries"]),
            "committed_reachable_nodes": int(
                bench["verified_commit"]["committed_reachable_nodes"]
            ),
            "interner_live_nodes": int(bench["verified_commit"]["interner_live_nodes"]),
            "retained_node_growth": int(bench["verified_commit"]["retained_node_growth"]),
        },
        "bounded_cache": {
            "cache_entries": int(bench["cache_and_weak_interning"]["cache_entries"]),
            "cache_max_entries": int(
                bench["cache_and_weak_interning"]["cache_max_entries"]
            ),
            "cache_bytes": int(bench["cache_and_weak_interning"]["cache_bytes"]),
            "cache_max_bytes": int(bench["cache_and_weak_interning"]["cache_max_bytes"]),
            "evictions": int(bench["cache_and_weak_interning"]["evictions"]),
            "insertions": int(bench["cache_and_weak_interning"]["insertions"]),
            "interner_live_with_cache": int(
                bench["cache_and_weak_interning"]["interner_live_with_cache"]
            ),
            "interner_live_after_cache_clear": int(
                bench["cache_and_weak_interning"]["interner_live_after_cache_clear"]
            ),
            "too_large_refused": bool(
                bench["cache_and_weak_interning"]["too_large_refused"]
            ),
        },
        "admission": {
            "budget_bytes": int(bench["admission"]["budget_bytes"]),
            "peak_reserved_bytes": int(bench["admission"]["peak_reserved_bytes"]),
            "reservations": int(bench["admission"]["reservations"]),
            "refused_admissions": int(bench["admission"]["refused_admissions"]),
            "scheduler_refusals": int(bench["admission"]["scheduler_refusals"]),
            "live_cap_4g_legacy": bench["admission"]["live_cap_4g_legacy"],
            "live_cap_4g_reserve": bench["admission"]["live_cap_4g_reserve"],
        },
        "gc": {
            "disabled_during_measurement": bool(
                bench["gc"]["disabled_during_measurement"]
            ),
            "collections_delta": int(bench["gc"]["collections_delta"]),
            "forced_gc_calls": int(bench["gc"]["forced_gc_calls"]),
        },
        "real_report_ingest": {
            "cases_processed": int(ingest["cases_processed"]),
            "committed_cases": int(ingest["committed_cases"]),
            "rejected_cases": int(ingest["rejected_cases"]),
            "obstruction_cases": int(ingest["obstruction_cases"]),
            "failure_events_represented": int(ingest["failure_events_represented"]),
            "obstruction_ledger_bytes": int(ingest["obstruction_ledger_bytes"]),
            "obstruction_max_bytes": int(ingest["obstruction_max_bytes"]),
            "max_abandoned_live_delta_bytes": int(
                ingest["max_abandoned_live_delta_bytes"]
            ),
            "max_legitimate_live_delta_bytes": int(
                ingest["max_legitimate_live_delta_bytes"]
            ),
            "max_measured_fail_message_bytes": int(
                ingest["max_measured_fail_message_bytes"]
            ),
            "restore_verified": int(ingest["restore_verified"]),
            "restore_cycles": int(ingest["restore_cycles"]),
            "report_gate_passed": bool(ingest["report_gate_passed"]),
            "committed_entries": int(ingest["committed_entries"]),
            "committed_reachable_nodes": int(ingest["committed_reachable_nodes"]),
        },
    }

    # --- compact evidence storage ------------------------------------------
    sr = read_json(root, T7_RECEIPTS_REL)
    sh = read_json(root, T7_HUGE_REL)

    def evidence_row(rel: str, stats: dict[str, Any]) -> dict[str, Any]:
        selected = {
            "source": rel,
            "entries": int(stats["entries"]),
            "input_bytes": int(stats["input_bytes"]),
            "stored_object_bytes": int(stats["stored_object_bytes"]),
            "stored_total_bytes": int(stats["stored_total_bytes"]),
            "manifest_bytes": int(stats["manifest_bytes"]),
            "index_bytes": int(stats["index_bytes"]),
            "compression_ratio": stats["compression_ratio"],
            "overall_ratio": stats["overall_ratio"],
            "saved_bytes": int(stats["input_bytes"]) - int(stats["stored_total_bytes"]),
            "chunk_refs_total": int(stats["chunk_refs_total"]),
            "unique_chunks": int(stats["unique_chunks"]),
            "shared_chunks": int(stats["shared_chunks"]),
            "dedup_saved_raw_bytes": int(stats["dedup_saved_raw_bytes"]),
            "chunk_dedup_fraction": stats["chunk_dedup_fraction"],
            "largest_stored_file_bytes": int(stats["largest_stored_file_bytes"]),
            "max_store_file_bytes": int(stats["max_store_file_bytes"]),
            "within_commit_limit": bool(stats["within_commit_limit"]),
            "orphan_objects": int(stats["orphan_objects"]),
            "orphan_bytes": int(stats["orphan_bytes"]),
        }
        return selected

    compact_evidence = {
        "receipts": evidence_row(T7_RECEIPTS_REL, sr),
        "huge": evidence_row(T7_HUGE_REL, sh),
    }

    # --- gates and decision status -----------------------------------------
    t13 = read_json(root, T13_SUMMARY_REL)
    gate_rows: dict[str, Any] = {}
    for name, gate in t13.items():
        if not isinstance(gate, dict):
            continue
        metrics = {}
        for metric in gate.get("metrics", []):
            mname = metric.get("metric")
            if mname not in {
                "peak_cgroup_bytes",
                "runtime_stage_cgroup_peak_bytes",
                "peak_live_bytes",
                "peak_rss_kb",
                "peak_sharing_ratio",
            }:
                continue
            metrics[mname] = {
                "baseline": metric.get("baseline"),
                "candidate": metric.get("candidate"),
                "ratio": metric.get("ratio"),
                "status": metric.get("status"),
                "pass": metric.get("pass"),
                "scope": metric.get("scope"),
            }
        gate_rows[name] = {
            "overall": gate.get("overall"),
            "comparable": bool(gate.get("comparable")),
            "comparison_mode": gate.get("comparison_mode"),
            "gate_scope": gate.get("gate_scope"),
            "compile_policy_classification": gate.get("compile_policy_classification"),
            "matched_workload": bool(gate.get("matched_workload")),
            "matched_instrumentation": bool(gate.get("matched_instrumentation")),
            "permanent_pin_verified": bool(gate.get("permanent_pin_verified")),
            "sha256": gate.get("sha256"),
            "metrics": metrics,
        }

    decision_0029_text = read_text(root, DECISION_0029_REL)
    decision_0027_text = read_text(root, DECISION_0027_REL)
    gates_and_decisions = {
        "pinned_baseline": pinned,
        "gates": gate_rows,
        "compile_policy": {
            "matched_pair_old": ocaml_param(t12_old),
            "matched_pair_current": ocaml_param(t12_cur),
            "t11_126_14_current": ocaml_param(t14),
        },
        "decisions": [
            {
                "path": DECISION_0027_REL,
                "status": decision_status(decision_0027_text),
            },
            {
                "path": DECISION_0029_REL,
                "status": decision_status(decision_0029_text),
            },
        ],
        "runtime_stage_gate_scope": "the runtime-stage scope is supplemental and the overall permanent-pin gate remains authoritative",
    }

    # --- open blockers ------------------------------------------------------
    target = read_json(root, T10_SUMMARY_REL)
    refusal_text = read_text(root, T10_REFUSAL_REL)
    refusal_match = re.search(
        r"refusing to split (\d+) residual binary atoms \(limit (\d+)\)",
        refusal_text,
    )
    residual_binary_atoms = int(refusal_match.group(1)) if refusal_match else None
    split_limit = int(refusal_match.group(2)) if refusal_match else None
    refusal_line = next(
        (line.strip() for line in refusal_text.splitlines() if "FWD_SPLIT_LIMIT" in line),
        None,
    )
    peak_cgroup_bytes = int(target["rss_summary"]["max_peak_bytes"])
    for cap_line in target.get("cap_lines", []):
        line = cap_line.get("line", "")
        m = re.search(r"memory\.peak_bytes=(\d+)", line)
        if m:
            peak_cgroup_bytes = int(m.group(1))
            break
    open_blockers = [
        {
            "id": "fwd_mont_branch_19_residual_binary_atoms",
            "status": "open",
            "bridge_entry": int(target["bridge_entry"]),
            "bridge_done": int(target["bridge_done"]),
            "checked": bool(target["checked"]),
            "run_rc": int(target["run_rc"]),
            "residual_binary_atoms": residual_binary_atoms,
            "split_limit": split_limit,
            "refusal_line": refusal_line,
            "max_marker_gc_live_bytes": int(target["max_marker_gc_live_bytes"]),
            "peak_cgroup_bytes": peak_cgroup_bytes,
            "source": [T10_SUMMARY_REL, T10_REFUSAL_REL],
        },
        {
            "id": "sub_gigabyte_completed_proof_target",
            "status": "not_met",
            "threshold_bytes": SUB_GIGABYTE_BYTES,
            "observed_peak_cgroup_bytes": peak_cgroup_bytes,
            "met": peak_cgroup_bytes < SUB_GIGABYTE_BYTES,
            "completed_kernel_verdict": bool(target["checked"]),
            "source": [T10_SUMMARY_REL, T10_REFUSAL_REL],
        },
        {
            "id": "unsupported_coverage_rows",
            "status": "open",
            "remaining": unsupported,
            "total": total,
            "source": [COVERAGE_REL],
        },
        {
            "id": "strict_admission_pending_repair",
            "status": "open",
            "pending_repair_unbound": int(strict_summary["pending_repair_unbound"]),
            "self_contained_accepted": int(strict_summary["self_contained_accepted"]),
            "source": [STRICT_REL],
        },
    ]

    # --- strict admissions mapping -----------------------------------------
    strict_admissions = {
        "target_total": total,
        "official_accepted": accepted,
        "unsupported": unsupported,
        "accepted_fraction_percent": coverage["accepted_fraction_percent"],
        "strict_self_contained_accepted": int(
            strict_summary["self_contained_accepted"]
        ),
        "pending_repair_unbound": int(strict_summary["pending_repair_unbound"]),
        "clean_provenance_self_contained_accepted": clean_count,
        "proof_consultation_log_lines": proof_log_lines,
        "independently_constructed_claim": bool(
            clean.get("independently_constructed_claim", False)
        ),
        "non_negotiable_constraints": [
            "Coverage changes only through official-evaluator acceptance and the committed admission path.",
            "Every admitted answer remains bound to statement, artifact, dependency closure and provenance.",
            "Human proof consultation remains zero (proof-consultations log must stay 0 lines).",
            "Memory efficiency is not a substitute for a kernel-checked verdict and never weakens sealed noninterference.",
            "Generated coverage/admission ledgers and historical receipts are not edited by optimisation work.",
        ],
        "next_actions": [
            {
                "id": "N1",
                "action": "Close the open forward-Montgomery branch with a generic bounded certificate and evaluate only through the official/kernel path; no coverage credit before a checked verdict and admission.",
                "tracks": ["open_blockers.fwd_mont_branch_19_residual_binary_atoms"],
                "admission_effect": "Potential constructor capability; strict admission requires official evaluator OK plus provenance/self-containment.",
            },
            {
                "id": "N2",
                "action": "Promote incremental, transaction/snapshot, canonical-certificate and compact-evidence prototypes into the production construction path and report matched-policy measurements.",
                "tracks": ["memory_ladder", "transactions", "compact_evidence"],
                "admission_effect": "Improves construction cost/memory per obligation; can accelerate future admissions but adds zero accepted rows by itself.",
            },
            {
                "id": "N3",
                "action": "Repair the pending strict self-containment gaps through a sanctioned repair path without editing the 279-row historical ledger.",
                "tracks": ["coverage.strict_admission.pending_repair_unbound"],
                "admission_effect": "Can increase strict self-contained admission within the existing accepted count; no coverage cell is mutated.",
            },
            {
                "id": "N4",
                "action": "Grow the separate post-lock clean-provenance self-contained headline via clean constructions; keep it separate from historical acceptance and make no independent-construction claim.",
                "tracks": ["coverage.clean_provenance"],
                "admission_effect": "Strengthens provenance assurance for future rows; never substituted for the 279/898 historical headline.",
            },
            {
                "id": "N5",
                "action": "Meet the sub-gigabyte completed-proof target with a checked development verdict and matched-policy evidence before any sealed/reserve planning.",
                "tracks": ["open_blockers.sub_gigabyte_completed_proof_target", "memory_ladder"],
                "admission_effect": "Memory frontier progress only; admission still requires the full assurance path.",
            },
        ],
    }

    doc: dict[str, Any] = {
        "schema": SCHEMA,
        "task": TASK,
        "generated_by": "tools/doctrine_progress.py",
        "scope": (
            "Read-only deterministic derivation from committed reports and measurement "
            "receipts; no coverage, reserve, admission, kernel, soundness or memory-gate "
            "verdict is changed; no generated axis-a file or historical receipt is modified."
        ),
        "coverage": coverage,
        "memory_ladder": memory_ladder,
        "failed_construction": failed_construction,
        "transactions": transactions,
        "compact_evidence": compact_evidence,
        "gates_and_decisions": gates_and_decisions,
        "open_blockers": open_blockers,
        "strict_admissions": strict_admissions,
        "invariants": INVARIANTS,
        "multipliers": MULTIPLIERS,
        "sources": sorted(sources, key=lambda item: item["path"]),
    }
    return doc


def validate_document(doc: dict[str, Any], root: Path) -> None:
    required_top = {
        "schema",
        "task",
        "generated_by",
        "scope",
        "coverage",
        "memory_ladder",
        "failed_construction",
        "transactions",
        "compact_evidence",
        "gates_and_decisions",
        "open_blockers",
        "strict_admissions",
        "invariants",
        "multipliers",
        "sources",
    }
    missing = sorted(required_top - set(doc))
    if missing:
        raise DoctrineError(f"report missing required fields: {missing}")
    if doc["schema"] != SCHEMA or doc["task"] != TASK:
        raise DoctrineError("report schema/task mismatch")

    cov = doc["coverage"]
    total = int(cov["total"])
    accepted = int(cov["official_accepted"])
    unsupported = int(cov["unsupported"])
    if total <= 0:
        raise DoctrineError("coverage total must be positive")
    if accepted + unsupported + int(cov["official_failure"]) + int(cov["superseded"]) != total:
        raise DoctrineError("coverage components do not sum to total")
    if cov["proof_consultation_log_lines"] != 0:
        raise DoctrineError(
            "proof-consultations log is not zero lines; zero-proof-consultation constraint violated"
        )
    if doc["strict_admissions"]["official_accepted"] != accepted:
        raise DoctrineError("strict admissions accepted count disagrees with coverage")
    if doc["strict_admissions"]["unsupported"] != unsupported:
        raise DoctrineError("strict admissions unsupported count disagrees with coverage")

    anchor = doc["memory_ladder"]["anchor"]
    if not anchor["sha256_verified"]:
        raise DoctrineError("pinned witness baseline sha256 verification failed")
    pin_bytes = int(anchor["peak_cgroup_bytes"])
    ladder = doc["memory_ladder"]["ladder"]
    if [rung["multiple"] for rung in ladder] != list(LADDER_RUNGS):
        raise DoctrineError("memory ladder rungs are incomplete or out of order")
    best = int(doc["memory_ladder"]["best_completed_whole_capture_bytes"])
    for rung in ladder:
        expected_budget = pin_bytes // int(rung["multiple"])
        if int(rung["budget_bytes"]) != expected_budget:
            raise DoctrineError(f"ladder budget mismatch at {rung['multiple']}x")
        if bool(rung["met"]) != (best <= expected_budget):
            raise DoctrineError(f"ladder met flag mismatch at {rung['multiple']}x")
    if doc["memory_ladder"]["gate_verified_pinned_reduction"]:
        raise DoctrineError("gate-verified pinned reduction is not supported by the pinned gate")

    invariants = doc["invariants"]
    multipliers = doc["multipliers"]
    if not isinstance(invariants, list) or len(invariants) != 7:
        raise DoctrineError("exactly seven invariants are required")
    if not isinstance(multipliers, list) or len(multipliers) != 9:
        raise DoctrineError("exactly nine multipliers are required")
    if [item["id"] for item in invariants] != [f"I{i}" for i in range(1, 8)]:
        raise DoctrineError("invariant ids must be I1..I7")
    if [item["id"] for item in multipliers] != [f"M{i}" for i in range(1, 10)]:
        raise DoctrineError("multiplier ids must be M1..M9")
    for item in invariants + multipliers:
        if item.get("status") not in ALLOWED_STATUS:
            raise DoctrineError(f"invalid status for {item.get('id')}: {item.get('status')!r}")
        for key in ("mechanisms", "evidence"):
            paths = item.get(key)
            if not isinstance(paths, list) or not paths:
                raise DoctrineError(f"{item['id']} missing {key} paths")
            for rel in paths:
                if not (root / rel).is_file():
                    raise DoctrineError(f"{item['id']} referenced path is missing: {rel}")
        if not item.get("next_action") or not item.get("tracked_metric", item.get("observed_in")):
            raise DoctrineError(f"{item['id']} missing tracking/next-action field")

    blockers = {b["id"]: b for b in doc["open_blockers"]}
    branch = blockers.get("fwd_mont_branch_19_residual_binary_atoms")
    if branch is None or branch.get("residual_binary_atoms") is None:
        raise DoctrineError("missing 19th-branch residual blocker")
    sub = blockers.get("sub_gigabyte_completed_proof_target")
    if sub is None or bool(sub["met"]) != (
        int(sub["observed_peak_cgroup_bytes"]) < int(sub["threshold_bytes"])
    ):
        raise DoctrineError("sub-gigabyte blocker is inconsistent")

    for src in doc["sources"]:
        rel = src["path"]
        path = root / rel
        if not path.is_file():
            raise DoctrineError(f"source missing: {rel}")
        if sha256_file(path) != src["sha256"]:
            raise DoctrineError(f"source digest mismatch: {rel}")


def render_json(doc: dict[str, Any]) -> str:
    return json.dumps(doc, indent=2, sort_keys=True, ensure_ascii=False) + "\n"


def _fmt_int(value: int) -> str:
    return f"{int(value):,}"


def render_markdown(doc: dict[str, Any]) -> str:
    cov = doc["coverage"]
    strict = cov["strict_admission"]
    clean = cov["clean_provenance"]
    mem = doc["memory_ladder"]
    fc = doc["failed_construction"]
    tx = doc["transactions"]
    ce = doc["compact_evidence"]
    gates = doc["gates_and_decisions"]
    sa = doc["strict_admissions"]

    lines: list[str] = []
    lines.append("# Doctrine progress toward 898/898 (tracked, generated)")
    lines.append("")
    lines.append(
        "> Generated deterministically by `tools/doctrine_progress.py` from committed "
        "reports and measurement receipts. Do not hand-edit. Run "
        "`python3 tools/doctrine_progress.py` to regenerate and "
        "`python3 tools/doctrine_progress.py --check` to test freshness."
    )
    lines.append("")
    lines.append(f"**Scope:** {doc['scope']}")
    lines.append("")

    lines.append("## Strict coverage progress toward 898/898")
    lines.append("")
    lines.append("| metric | value | source |")
    lines.append("|---|---:|---|")
    lines.append(
        f"| Official accepted coverage | **{cov['official_accepted']} / {cov['total']}** "
        f"({cov['accepted_fraction_percent']:.2f}%) | `{COVERAGE_REL}` |"
    )
    lines.append(
        f"| Unsupported remaining | **{cov['unsupported']}** | `{COVERAGE_REL}` |"
    )
    lines.append(
        f"| Recorded official failures / superseded | {cov['official_failure']} / {cov['superseded']} | `{COVERAGE_REL}` |"
    )
    lines.append(
        f"| By architecture | arm {cov['by_arch']['arm']['accepted']}/{cov['by_arch']['arm']['accepted'] + cov['by_arch']['arm']['unsupported']}; "
        f"x86 {cov['by_arch']['x86']['accepted']}/{cov['by_arch']['x86']['accepted'] + cov['by_arch']['x86']['unsupported']} | `{COVERAGE_REL}` |"
    )
    lines.append(
        f"| Strict self-containment admission | {strict['headline']} "
        f"(eligible {strict['strict_admission_eligible_rows']}, "
        f"ineligible {strict['strict_admission_ineligible_rows']}, "
        f"distinct unbound identifiers {strict['distinct_unbound_identifiers']}, "
        f"occurrences {strict['unbound_identifier_occurrences']}) | `{STRICT_REL}` |"
    )
    lines.append(
        f"| Third headline: post-lock clean-provenance self-contained | "
        f"**{clean['count']}** ({', '.join(clean['tasks']) if clean['tasks'] else 'none'}); "
        f"separate from historical acceptance and strict self-containment; "
        f"independent-construction claim: {clean['independently_constructed_claim']} | `{CLEAN_REL}` |"
    )
    lines.append(
        f"| Zero-proof-consultation constraint | proof-consultations log lines: **{cov['proof_consultation_log_lines']}** | `{PROOF_LOG_REL}` |"
    )
    lines.append("")
    lines.append(
        "Coverage and strict admission are separate dimensions; this report adds no "
        "accepted row and changes no coverage cell. The non-negotiable objective is "
        f"{cov['total']}/{cov['total']}; current official acceptance is "
        f"{cov['official_accepted']}/{cov['total']}."
    )
    lines.append("")

    lines.append("## Memory-efficiency ladder (anchored to completed runs)")
    lines.append("")
    anchor = mem["anchor"]
    lines.append(
        f"Pinned pre-programme completed witness baseline: **{_fmt_int(anchor['peak_cgroup_bytes'])} B** "
        f"(`{anchor['path']}`, sha256 `{anchor['pinned_sha256']}`, "
        f"verified={anchor['sha256_verified']})."
    )
    lines.append("")
    lines.append("Completed kernel-checked witness runs recorded in the integration receipts:")
    lines.append("")
    lines.append(
        "| run | checked | whole-capture cgroup (B) | ratio to pinned | runtime-stage (B) | compile policy | source |"
    )
    lines.append("|---|---:|---:|---:|---:|---|---|")
    for run in mem["completed_runs"]:
        lines.append(
            f"| `{run['id']}` | {run['checked']} | {_fmt_int(run['whole_capture_cgroup_bytes'])} | "
            f"{run['raw_ratio_to_pinned']:.6f}x | {_fmt_int(run['runtime_stage_cgroup_bytes'])} | "
            f"`{run['compile_memory_policy']}` | `{run['source']}` |"
        )
    lines.append("")
    lines.append(
        f"Best completed whole-capture value: **{_fmt_int(mem['best_completed_whole_capture_bytes'])} B** "
        f"(`{mem['best_completed_run']}`), raw ratio "
        f"**{mem['best_completed_raw_ratio_to_pinned']:.6f}x** to the pinned baseline "
        f"(raw reduction fraction {mem['best_completed_raw_reduction_fraction']:.6f})."
    )
    lines.append("")
    lines.append("| ladder rung | required <= (B) | best completed (B) | met | gap (B) |")
    lines.append("|---:|---:|---:|---|---:|")
    for rung in mem["ladder"]:
        lines.append(
            f"| {rung['multiple']}x | {_fmt_int(rung['budget_bytes'])} | "
            f"{_fmt_int(rung['best_completed_whole_capture_bytes'])} | "
            f"{rung['met']} | {_fmt_int(rung['gap_bytes'])} |"
        )
    lines.append("")
    lines.append(f"Any ladder rung met: **{mem['any_rung_met']}**. "
                 f"Gate-verified pinned reduction: **{mem['gate_verified_pinned_reduction']}**.")
    lines.append("")
    for note in mem["honest_limits"]:
        lines.append(f"- {note}")
    lines.append("")

    lines.append("## Failed-construction scaling, restore and transactions")
    lines.append("")
    lines.append(
        f"Failed-construction benchmark (`{FCB_REPORT_REL}`): gate_passed={fc['gate_passed']}, "
        f"errors={fc['errors']}, kernel_fp_unchanged={fc['kernel_fp_unchanged']}."
    )
    lines.append("")
    lines.append("| N | live delta (B) | peak sampled live (B) | max RSS (kB) | elapsed (s) | case alloc (B) |")
    lines.append("|---:|---:|---:|---:|---:|---:|")
    for point in fc["scaling"]["points"]:
        lines.append(
            f"| {point['n']} | {_fmt_int(point['live_delta_bytes'])} | "
            f"{_fmt_int(point['peak_live_bytes'])} | {_fmt_int(point['max_rss_kb'])} | "
            f"{point['elapsed_s']:.6f} | {_fmt_int(point['case_alloc_bytes'])} |"
        )
    lines.append("")
    slopes = fc["scaling"]
    lines.append(
        f"- Post-full-GC live-delta slope: **{slopes['slope_bytes_per_failure']['slope']:.6f} B/failure** "
        f"(R² {slopes['slope_bytes_per_failure']['r2']:.6f}); min/max live delta "
        f"{slopes['min_live_delta_bytes']}/{slopes['max_live_delta_bytes']} B."
    )
    lines.append(
        f"- Mixed drop control: max delta {fc['mixed_drop_control']['max_delta_bytes']} B, "
        f"slope {fc['mixed_drop_control']['slope_bytes_per_step']['slope']:.6f} B/step."
    )
    lines.append(
        f"- Mixed retain at N={fc['mixed_retain_last']['n']}: retained {fc['mixed_retain_last']['retained_thms']} "
        f"theorems / {fc['mixed_retain_last']['retained_tree_nodes']} tree nodes, "
        f"legitimate growth {_fmt_int(fc['mixed_retain_last']['live_delta_bytes'])} B "
        f"({fc['mixed_retain_last']['legit_bytes_per_retained_theorem']:.4f} B/theorem)."
    )
    lines.append(
        f"- Restore: {fc['restore']['verified']}/{fc['restore']['total']} verified, "
        f"max abs delta {fc['restore']['max_abs_delta_bytes']} B, "
        f"mean restore {fc['restore']['mean_restore_elapsed_s']:.6f} s, "
        f"final snapshot verified {fc['restore']['snapshot_verified']}."
    )
    lines.append("")
    lines.append("Mathematical transaction prototype and real-report ingest:")
    lines.append("")
    lines.append("| transaction property | measured value |")
    lines.append("|---|---|")
    lines.append(
        f"| Rollback live slopes | bytes {tx['failure_rollback']['live_byte_slope']}, "
        f"nodes {tx['failure_rollback']['live_node_slope']} |"
    )
    uni = tx["failure_rollback"]["uniform_obstruction"]
    lines.append(
        f"| Deduplicated obstruction ledger | {uni['occurrences']} occurrences -> "
        f"{uni['ledger_records']} record(s), {uni['ledger_bytes']} B total, "
        f"max record {uni['max_obstruction_bytes']} B (bound {uni['ledger_max_bytes_bound']} B) |"
    )
    lines.append(
        f"| Snapshot isolation | committed unchanged={tx['snapshot_isolation']['committed_digest_unchanged']}, "
        f"survived rollback={tx['snapshot_isolation']['snapshot_survived_rollback']}, "
        f"tx1_sees_tx2={tx['snapshot_isolation']['tx1_sees_tx2']}, "
        f"tx2_sees_tx1={tx['snapshot_isolation']['tx2_sees_tx1']}, "
        f"shared base {tx['snapshot_isolation']['shared_base_nodes_snap0_tx1_snapshot']}/"
        f"{tx['snapshot_isolation']['shared_base_nodes_snap0_tx2']} |"
    )
    lines.append(
        f"| Snapshot restore | {tx['restore']['verified']}/{tx['restore']['iterations']} verified, "
        f"final_delta_nodes={tx['restore']['final_delta_nodes']}, "
        f"max_abs_delta_nodes={tx['restore']['max_abs_delta_nodes']}, "
        f"slope={tx['restore']['delta_nodes_slope']} |"
    )
    lines.append(
        f"| Verified commit rejection | {tx['commit_rejection']['rejected_attempts']}/"
        f"{tx['commit_rejection']['expected_rejections']} rejected, "
        f"committed unchanged={tx['commit_rejection']['committed_unchanged']} |"
    )
    cache = tx["bounded_cache"]
    lines.append(
        f"| Bounded cache / weak interning | entries {cache['cache_entries']}/{cache['cache_max_entries']}, "
        f"bytes {cache['cache_bytes']}/{cache['cache_max_bytes']}, evictions {cache['evictions']}, "
        f"interner live {cache['interner_live_with_cache']} -> "
        f"{cache['interner_live_after_cache_clear']} after clear |"
    )
    lines.append(
        f"| Real T11.126.6 report ingest | cases {tx['real_report_ingest']['cases_processed']}, "
        f"committed {tx['real_report_ingest']['committed_cases']}, "
        f"rejected {tx['real_report_ingest']['rejected_cases']}, "
        f"failure events {tx['real_report_ingest']['failure_events_represented']}, "
        f"max abandoned delta {tx['real_report_ingest']['max_abandoned_live_delta_bytes']} B, "
        f"restore {tx['real_report_ingest']['restore_verified']}/"
        f"{tx['real_report_ingest']['restore_cycles']} |"
    )
    lines.append("")

    lines.append("## Compact evidence storage savings")
    lines.append("")
    lines.append(
        "| corpus | entries | input (B) | stored total (B) | overall ratio | object compression | dedup saved raw (B) | within commit limit | source |"
    )
    lines.append("|---|---:|---:|---:|---:|---:|---:|---|---|")
    for key in ("receipts", "huge"):
        row = ce[key]
        lines.append(
            f"| {key} | {row['entries']} | {_fmt_int(row['input_bytes'])} | "
            f"{_fmt_int(row['stored_total_bytes'])} | {row['overall_ratio']:.6f}x | "
            f"{row['compression_ratio']:.6f}x | {_fmt_int(row['dedup_saved_raw_bytes'])} | "
            f"{row['within_commit_limit']} | `{row['source']}` |"
        )
    lines.append("")

    lines.append("## Gates and decision status")
    lines.append("")
    pb = gates["pinned_baseline"]
    lines.append(
        f"Pinned baseline: **{_fmt_int(pb['peak_cgroup_bytes'])} B**, sha256 "
        f"`{pb['pinned_sha256']}`, verified={pb['sha256_verified']}."
    )
    lines.append("")
    lines.append("| gate | scope | mode | overall | comparable | compile policy | key metric | source sha256 |")
    lines.append("|---|---|---|---|---|---|---|---|")
    for name, gate in gates["gates"].items():
        key_metric = "runtime_stage_cgroup_peak_bytes" if gate["gate_scope"] == "runtime_stage" else "peak_cgroup_bytes"
        metric = gate["metrics"].get(key_metric, {})
        lines.append(
            f"| `{name}` | {gate['gate_scope']} | {gate['comparison_mode']} | "
            f"**{gate['overall']}** | {gate['comparable']} | "
            f"{gate['compile_policy_classification']} | "
            f"{metric.get('baseline')} -> {metric.get('candidate')} "
            f"(ratio {metric.get('ratio')}, status {metric.get('status')}) | "
            f"`{gate['sha256']}` |"
        )
    lines.append("")
    lines.append(
        f"Matched-pair compile policy: old=`{gates['compile_policy']['matched_pair_old']}`; "
        f"current=`{gates['compile_policy']['matched_pair_current']}`; "
        f"T11.126.14 current=`{gates['compile_policy']['t11_126_14_current']}`."
    )
    lines.append("")
    for decision in gates["decisions"]:
        lines.append(f"- `{decision['path']}`: status = {decision['status']}")
    lines.append("")
    lines.append(f"Runtime-stage gate: {gates['runtime_stage_gate_scope']}.")
    lines.append("")

    lines.append("## Open blockers")
    lines.append("")
    for blocker in doc["open_blockers"]:
        if blocker["id"] == "fwd_mont_branch_19_residual_binary_atoms":
            lines.append(
                f"- **{blocker['id']}** (`open`): bridge entry {blocker['bridge_entry']}, "
                f"done {blocker['bridge_done']}, residual binary atoms "
                f"{blocker['residual_binary_atoms']} (split limit {blocker['split_limit']}); "
                f"peak cgroup {_fmt_int(blocker['peak_cgroup_bytes'])} B; checked={blocker['checked']}, "
                f"run_rc={blocker['run_rc']}. Sources: "
                + ", ".join(f"`{p}`" for p in blocker["source"])
            )
        elif blocker["id"] == "sub_gigabyte_completed_proof_target":
            lines.append(
                f"- **{blocker['id']}** (`{blocker['status']}`, met={blocker['met']}): "
                f"observed peak cgroup {_fmt_int(blocker['observed_peak_cgroup_bytes'])} B "
                f"vs threshold {_fmt_int(blocker['threshold_bytes'])} B; "
                f"completed kernel verdict={blocker['completed_kernel_verdict']}. Sources: "
                + ", ".join(f"`{p}`" for p in blocker["source"])
            )
        elif blocker["id"] == "unsupported_coverage_rows":
            lines.append(
                f"- **{blocker['id']}** (`open`): {blocker['remaining']} of "
                f"{blocker['total']} tasks remain unsupported. Source: `{blocker['source'][0]}`"
            )
        elif blocker["id"] == "strict_admission_pending_repair":
            lines.append(
                f"- **{blocker['id']}** (`open`): {blocker['pending_repair_unbound']} "
                f"accepted rows need unbound-identifier repair; strict self-contained "
                f"accepted={blocker['self_contained_accepted']}. Source: `{blocker['source'][0]}`"
            )
        else:
            lines.append(f"- **{blocker['id']}** (`{blocker['status']}`)")
    lines.append("")

    lines.append("## Doctrine invariants")
    lines.append("")
    lines.append("| id | invariant | status | tracked metric | next action |")
    lines.append("|---|---|---|---|---|")
    for inv in doc["invariants"]:
        lines.append(
            f"| {inv['id']} | {inv['statement']} | **{inv['status']}** | "
            f"`{inv['tracked_metric']}` | {inv['next_action']} |"
        )
    lines.append("")

    lines.append("## Nine architectural multipliers")
    lines.append("")
    lines.append("| id | multiplier | status | mechanisms | evidence | observed in | open requirement / next action |")
    lines.append("|---|---|---|---|---|---|---|")
    for mult in doc["multipliers"]:
        mech = ", ".join(f"`{p}`" for p in mult["mechanisms"])
        evid = ", ".join(f"`{p}`" for p in mult["evidence"])
        lines.append(
            f"| {mult['id']} | {mult['name']} | **{mult['status']}** | {mech} | "
            f"{evid} | `{mult['observed_in']}` | {mult['next_action']} |"
        )
    lines.append("")

    lines.append("## Strict admissions translation and next actions")
    lines.append("")
    lines.append(
        f"Target total {sa['target_total']}; official accepted {sa['official_accepted']} "
        f"({sa['accepted_fraction_percent']:.2f}%); unsupported {sa['unsupported']}; "
        f"strict self-contained accepted {sa['strict_self_contained_accepted']}; "
        f"pending repair {sa['pending_repair_unbound']}; clean-provenance headline "
        f"{sa['clean_provenance_self_contained_accepted']}; proof-consultations log lines "
        f"{sa['proof_consultation_log_lines']}; independent-construction claim "
        f"{sa['independently_constructed_claim']}."
    )
    lines.append("")
    lines.append("Non-negotiable constraints:")
    lines.append("")
    for constraint in sa["non_negotiable_constraints"]:
        lines.append(f"- {constraint}")
    lines.append("")
    lines.append("| id | next action | tracks | admission effect |")
    lines.append("|---|---|---|---|")
    for action in sa["next_actions"]:
        tracks = ", ".join(f"`{t}`" for t in action["tracks"])
        lines.append(
            f"| {action['id']} | {action['action']} | {tracks} | {action['admission_effect']} |"
        )
    lines.append("")

    lines.append("## Sources")
    lines.append("")
    for src in doc["sources"]:
        lines.append(
            f"- `{src['path']}` ({_fmt_int(src['bytes'])} B, `{src['sha256']}`)"
        )
    lines.append("")
    return "\n".join(lines) + "\n"


def write_atomic(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(path.name + ".tmp")
    tmp.write_text(text, encoding="utf-8")
    tmp.replace(path)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", default=str(ROOT_DEFAULT))
    parser.add_argument("--check", action="store_true", help="verify committed tracked reports")
    args = parser.parse_args(argv)
    root = Path(args.root).resolve()
    try:
        doc = build_document(root)
        validate_document(doc, root)
    except DoctrineError as exc:
        print(f"doctrine_progress: REFUSED: {exc}", file=sys.stderr)
        return 2
    json_text = render_json(doc)
    md_text = render_markdown(doc)
    cov = doc["coverage"]
    mem = doc["memory_ladder"]
    summary = (
        f"accepted={cov['official_accepted']}/{cov['total']} "
        f"unsupported={cov['unsupported']} "
        f"strict_self_contained={cov['strict_admission']['self_contained_accepted']} "
        f"pending_repair={cov['strict_admission']['pending_repair_unbound']} "
        f"clean_provenance={cov['clean_provenance']['count']} "
        f"best_completed_raw_ratio={mem['best_completed_raw_ratio_to_pinned']:.6f}x "
        f"ladder_any_met={mem['any_rung_met']}"
    )
    if args.check:
        ok = True
        for rel, expected in ((JSON_REL, json_text), (MD_REL, md_text)):
            path = root / rel
            if not path.is_file():
                print(f"doctrine_progress: missing report {rel}", file=sys.stderr)
                ok = False
                continue
            text = path.read_text(encoding="utf-8")
            if rel == JSON_REL:
                try:
                    committed = json.loads(text)
                    validate_document(committed, root)
                except (json.JSONDecodeError, DoctrineError) as exc:
                    print(f"doctrine_progress: invalid report {rel}: {exc}", file=sys.stderr)
                    ok = False
                    continue
            if text != expected:
                print(f"doctrine_progress: DRIFT: stale report {rel}", file=sys.stderr)
                ok = False
        if not ok:
            return 1
        print(f"doctrine_progress: OK {summary}")
        return 0

    write_atomic(root / JSON_REL, json_text)
    write_atomic(root / MD_REL, md_text)
    print(
        "doctrine_progress: wrote "
        f"{JSON_REL} ({len(json_text.encode('utf-8'))} bytes), "
        f"{MD_REL} ({len(md_text.encode('utf-8'))} bytes); {summary}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
