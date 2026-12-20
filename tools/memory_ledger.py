#!/usr/bin/env python3
"""Deterministic mathematical memory ledger, phase accounting and regression gates.

T11.123.2 (extends T11.122.2 / T11.123.1 / T11.121.3).

This tool consumes measurement JSON produced by
``tools/tomont_memory_diagnosis.py`` (the ``TEK_MEM`` / ``TEK_OBJ`` probe
output plus the 1 s cgroup RSS summary) and derives, byte-deterministically:

* per-marker accounting: unique vs total expression nodes, tree bytes without
  sharing, unique bytes with sharing, sharing ratios, max depth, goal /
  assumption / hypothesis / theorem sizes, GC live heap (quick and full major
  GC), major heap capacity, cumulative allocation, RSS/PSS/virtual memory,
  cgroup current/peak/events, and per-marker deltas;
* mathematical object lifecycle from ``TEK_OBJ`` records: structurally keyed
  identity, role, provenance, size, dependency edges, creation marker,
  final-use marker, retention interval and inferred reclamation;
* phase accounting: symbolic simulation, post-simulation finalisation,
  forward-Montgomery bridge arithmetic normalisation, bridge final
  justification, and setup/rewrite;
* bytes accounting: allocated, retained growth, released, peak live state,
  peak RSS/PSS/cgroup;
* amplification: representation (A_i = memory_after / memory_before),
  allocation and live-state amplification, memory per relationship and
  non-root retained live bytes;
* hotspot classification: smooth retained growth vs sharing-ratio explosion
  vs one arithmetic call allocating gigabytes (including growth after the last
  probe marker visible in the 1 s cgroup samples);
* matched-workload baselines and scaling hooks (limb width, instruction
  count, relationship count, per-instruction/per-relationship metrics);
* independently adjudicated regression gates that recompute from raw
  measurements rather than trusting a stored ledger.

The tool follows the deterministic build/check/validate pattern of
``tools/lifecycle_perf_receipt.py`` and references the existing lifecycle
performance receipt read-only.  It never reads answer text or protected proof
paths; it consumes aggregate measurement JSON only.  No timestamps are
embedded, so a fixed input state produces byte-identical output.

Usage:
    python3 tools/memory_ledger.py build \\
        --measurement research/receipts/t11_123_1-dev-measurements.json \\
        --measurement research/receipts/t11_123_1-target-measurements.json \\
        --out-json research/axis-a/mathematical-memory-ledger.json \\
        --out-md research/axis-a/mathematical-memory-ledger.md
    python3 tools/memory_ledger.py check --ledger research/axis-a/mathematical-memory-ledger.json ...
    python3 tools/memory_ledger.py validate --ledger research/axis-a/mathematical-memory-ledger.json
    python3 tools/memory_ledger.py adjudicate --ledger ... --measurement ...
    python3 tools/memory_ledger.py gate --baseline-measurement A --candidate-measurement B \\
        --out-json gate.json

    For workloads with a pinned pre-programme matched baseline in
    ``PINNED_BASELINES`` (currently ``dev_real_p384``), ``--baseline-measurement``
    may be omitted to resolve the pinned receipt, and any explicit baseline
    whose content or measured metrics do not match the pin is refused.  The
    pin is permanent: a later measurement must not re-baseline the gate.

    Gate cgroup scope (decision 0029):
    ``--gate-scope overall`` (default) compares the whole-capture cgroup
    high-water mark (``peak_cgroup_bytes``, including harness compile setup)
    against the permanent pin.  ``--gate-scope runtime_stage`` is an explicit
    supplemental scope that compares only the sampled runtime-stage cgroup
    maximum (``runtime_stage_cgroup_peak_bytes``) after the capture build
    boundary; it fails closed as ``not_comparable`` when either measurement
    lacks valid ``rss_stage_attribution``.  It never replaces or waives the
    permanent overall-cgroup pin.

    Measurement taxonomy (T11.126.5):
    python3 tools/memory_ledger.py taxonomy --measurement A --out-json TAX.json
        [--out-md TAX.md] [--failure-probe PROBE.out]
    The taxonomy report defines and extracts peak RSS/PSS, cgroup memory peak,
    live/reserved OCaml heap, cumulative allocations, post-failure live heap
    and RSS, and mathematical node count, with honest unavailable/null fields.
    The instrumentation signature includes the recorded compile-memory policy
    (``compile_memory_policy`` effective OCAMLPARAM) when present, so a legacy
    default-flags baseline and a ``_,linscan=1`` candidate are not matched.
    ``gate --matched-policy-comparison`` is an explicit supplemental mode for
    comparing two measurements that record the same policy; it never replaces
    the permanent ``PINNED_BASELINES`` pin.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import re
import sys
from pathlib import Path

ROOT_DEFAULT = Path(__file__).resolve().parents[1]
SCHEMA = "tekmerion.mathematical-memory-ledger/v1"
GATE_SCHEMA = "tekmerion.memory-regression-gate/v1"
TAXONOMY_SCHEMA = "tekmerion.measurement-taxonomy/v1"
TASK = "T11.123.2"
GENERATED_BY = "tools/memory_ledger.py"
DEFAULT_LIFECYCLE_RECEIPT = "research/axis-a/lifecycle-perf-receipt.json"

# T11.126.5: permanent measurement taxonomy.  Every performance claim names
# the measured quantity, its unit, how it was sampled and whether it is
# comparable across runs.  Values that were not measured are recorded as
# unavailable/null with an explicit reason; nothing is inferred from a
# different quantity (in particular mathematical node counts are never
# inferred from RSS, and GC heap reclaim is never reported as OS memory
# return).
TAXONOMY_PRINCIPLES = [
    "Mathematical complexity (term/DAG node counts, sharing ratios) is measured from the term walk at probe markers and is never inferred from RSS, PSS, cgroup or heap bytes.",
    "GC reclaim (live_words dropping after a major/full GC) is a heap-liveness observation and is not OS memory return; reserved OCaml heap, process RSS/PSS and cgroup memory peak are tracked separately.",
    "All performance claims require matched workload (task, arch, op, limb width, instruction count), matched instrumentation (probe source, marker patch profile, options) and matched compile-memory policy (effective OCAMLPARAM register-allocator/flags).",
    "Unavailable fields are represented as value=null with status=unavailable and a reason; they are never fabricated, zero-filled or silently substituted from another metric.",
    "OS/cgroup high-water marks include compile-stage and wrapper processes as well as the measured runtime; phase attribution requires the compile/runtime logs and is not inferred from a single total.",
    "Runtime-stage cgroup memory is a separate sampled metric (maximum memory.current after the capture build/link boundary), is never inferred from the whole-run cgroup peak, and is compared only through the explicit supplemental runtime-stage gate scope; missing or stale stage attribution fails closed as not_comparable.",
]

# Ordered field specifications.  ``source_kind`` classifies the measurement
# mechanism (marker, aggregate, sampler, cgroup, failure probe).  A field is
# comparable across runs only when the matching requirements hold.
TAXONOMY_FIELDS = {
    "peak_rss_kb": {
        "unit": "kB",
        "definition": "Maximum process resident set size (VmRSS) observed at TEK_MEM probe markers.",
        "semantics": "Marker aggregate of /proc/self/status VmRSS at probe instants for the measured process only. It is not a continuous sampler, does not include child/compiler processes, and can miss a transient peak between markers.",
        "source_kind": "marker",
        "source_detail": "max TEK_MEM rss_kb",
        "comparable_across_runs": True,
        "comparability_requirements": "same workload, probe source, marker patch profile, instrumentation options and compile-memory policy",
        "cautions": [
            "Never infer mathematical complexity or retained live heap from RSS.",
            "The cgroup high-water mark includes compile/wrapper processes and is tracked separately as cgroup_memory_peak_bytes.",
        ],
    },
    "peak_pss_kb": {
        "unit": "kB",
        "definition": "Maximum proportional set size (Pss) observed at TEK_MEM probe markers.",
        "semantics": "Marker aggregate of /proc/self/smaps_rollup Pss at probe instants; shared pages are divided proportionally among sharers. It measures current process residency attribution, not retained heap ownership and not cgroup peak.",
        "source_kind": "marker",
        "source_detail": "max TEK_MEM pss_kb",
        "comparable_across_runs": True,
        "comparability_requirements": "same workload, probe source, marker patch profile, instrumentation options and compile-memory policy",
        "cautions": [
            "smaps_rollup may be unavailable; a zero/absent probe value is reported as unavailable, not measured.",
            "PSS is not a mathematical complexity measure.",
        ],
    },
    "cgroup_memory_peak_bytes": {
        "unit": "bytes",
        "definition": "Cgroup v2 memory high-water mark (memory.peak) for the wrapper cgroup scope.",
        "semantics": "Whole-scope high-water mark reported by the cgroup memory controller and/or the 1 s rss_summary max_peak_bytes; includes page cache charged to the cgroup and all processes in the scope (compiler, wrapper, proof runtime). It is not process RSS and its time attribution requires the compile/runtime logs.",
        "source_kind": "cgroup",
        "source_detail": "max(rss_summary.max_peak_bytes, cap_rss.sh memory.peak_bytes)",
        "comparable_across_runs": True,
        "comparability_requirements": "same cgroup cap/scope/policy, same compile-memory policy and matched workload/instrumentation",
        "cautions": [
            "OS/cgroup memory return is separate from GC reclaim; a GC live-heap drop does not imply cgroup or RSS return.",
            "Compile-stage memory of the measurement harness is included in the high-water mark.",
        ],
    },
    "runtime_stage_cgroup_peak_bytes": {
        "unit": "bytes",
        "definition": "Maximum sampled cgroup v2 memory.current strictly after the capture build/link boundary (runtime stage).",
        "semantics": "Maximum of rss_sampler cgroup memory.current samples whose epoch_s is greater than the capture/sealed.exe link-completion mtime, as recorded in parsed.rss_stage_attribution.runtime_stage_max_current_bytes. It excludes the harness compile stage by construction but is sampled at the 1 s interval and can miss sub-second peaks; it is not the cumulative whole-run memory.peak_bytes high-water mark. It is unavailable for measurements that do not carry valid stage attribution; no value is inferred from the overall cgroup peak or marker data.",
        "source_kind": "cgroup",
        "source_detail": "parsed.rss_stage_attribution.runtime_stage_max_current_bytes (max sampled cgroup memory.current after build boundary)",
        "comparable_across_runs": True,
        "comparability_requirements": "same cgroup cap/scope/policy, same compile-memory policy, matched workload/instrumentation and valid rss_stage_attribution on both sides",
        "cautions": [
            "Sampled at 1 s; sub-second runtime peaks between samples are not captured.",
            "Excludes the harness compile stage; it is not a whole-capture cgroup peak and does not replace the permanent overall-cgroup pin or gate.",
            "Missing, malformed or stale stage attribution is unavailable and fails closed as not_comparable; it is never fabricated or inferred.",
        ],
    },
    "live_ocaml_heap_bytes": {
        "unit": "bytes",
        "definition": "Maximum live OCaml heap (Gc live words * word bytes) observed at TEK_MEM probe markers.",
        "semantics": "Marker aggregate. When a full major GC live measurement is present (gc_full_live_bytes from Gc.stat().live_words) that peak is preferred; otherwise the quick Gc.quick_stat().live_words peak is reported and labelled. This is the reachable OCaml heap at the marker, not reserved heap capacity and not OS RSS.",
        "source_kind": "marker",
        "source_detail": "max gc_full_live_bytes preferred, else max gc_live_bytes",
        "comparable_across_runs": True,
        "comparability_requirements": "same workload, probe source, marker patch profile, full_gc/options and compile-memory policy",
        "cautions": [
            "Full-GC reachable live words dropping is GC reclaim, not proof that the OS returned pages.",
            "Quick live words include uncollected garbage; never compare quick against full-GC as if identical.",
        ],
    },
    "reserved_ocaml_heap_bytes": {
        "unit": "bytes",
        "definition": "Maximum reserved OCaml major heap size (Gc heap_words * word bytes) observed at TEK_MEM probe markers.",
        "semantics": "Marker aggregate of Gc.quick_stat().heap_words * word bytes, i.e. the major heap capacity reserved by the OCaml runtime including free/fragmented words. It is larger than the live set and is separate from process RSS/PSS and OS page return.",
        "source_kind": "marker",
        "source_detail": "max TEK_MEM gc_heap_bytes (gc_heap_words * word bytes)",
        "comparable_across_runs": True,
        "comparability_requirements": "same workload, probe source, marker patch profile, GC options and compile-memory policy",
        "cautions": [
            "Reserved heap retention is not a live-object leak by itself and does not measure OS return.",
        ],
    },
    "cumulative_allocations_bytes": {
        "unit": "bytes",
        "definition": "Cumulative OCaml mutator allocation bytes over the measured marker span (last gc_alloc_bytes minus first gc_alloc_bytes).",
        "semantics": "Aggregate delta of the monotonic GC allocation counter between the first and last TEK_MEM markers. It includes transient garbage that was reclaimed during the run; it is not live heap and not OS memory. Process-start cumulative counter values are recorded as details.",
        "source_kind": "aggregate",
        "source_detail": "last marker gc_alloc_bytes - first marker gc_alloc_bytes",
        "comparable_across_runs": True,
        "comparability_requirements": "same workload, probe source, marker patch profile, step_stride/options and compile-memory policy",
        "cautions": [
            "High cumulative allocations do not imply high retained live state or mathematical complexity.",
        ],
    },
    "post_failure_live_heap_bytes": {
        "unit": "bytes",
        "definition": "Live OCaml heap measured by a dedicated probe after a failed construction/proof attempt.",
        "semantics": "Post-failure probe field (immediate quick live heap and/or full-GC live heap after failure). The standard TEK_MEM marker stream does not emit a post-failure probe, so the field is unavailable/null for normal workload measurements unless a structured post_failure record is present.",
        "source_kind": "failure_probe",
        "source_detail": "structured meta/parsed post_failure record from a dedicated failure probe",
        "comparable_across_runs": True,
        "comparability_requirements": "same failure probe workload, probe source and failure policy",
        "cautions": [
            "A full-GC drop after failure is GC reclaim; OS return must be read separately as post_failure_rss_kb.",
            "A synthetic failed-proof probe is not comparable to a different workload marker run.",
        ],
    },
    "post_failure_rss_kb": {
        "unit": "kB",
        "definition": "Process RSS (VmRSS) measured by a dedicated probe after a failed construction/proof attempt.",
        "semantics": "Post-failure probe process RSS. It is separate from GC live-heap reclaim and from cgroup peak; unavailable/null when the failure probe does not read /proc/self/status.",
        "source_kind": "failure_probe",
        "source_detail": "structured meta/parsed post_failure record rss_kb from a dedicated failure probe",
        "comparable_across_runs": True,
        "comparability_requirements": "same failure probe workload, probe source and failure policy",
        "cautions": [
            "Do not infer OS RSS return from a GC live-heap drop.",
        ],
    },
    "mathematical_node_count": {
        "unit": "nodes_and_ratio",
        "definition": "Term-DAG node counts and sharing ratios reachable from probe roots at the peak-unique-nodes TEK_MEM marker.",
        "semantics": "Value object {unique_nodes, total_nodes, sharing_ratio, byte_sharing_ratio}: unique physical DAG nodes, tree-expansion nodes without sharing, total_nodes/unique_nodes and tree_bytes/shared_bytes. Measured by the probe term walk, not by memory accounting.",
        "source_kind": "marker",
        "source_detail": "TEK_MEM unique_nodes/total_nodes/sharing_ratio/byte_sharing_ratio at peak unique_nodes marker",
        "comparable_across_runs": True,
        "comparability_requirements": "same workload, probe roots, probe source, marker patch profile, step_stride/options and compile-memory policy",
        "cautions": [
            "Never infer mathematical complexity from RSS, PSS, cgroup memory or OCaml heap bytes.",
            "Node counts cover roots presented to the probe; loaded HOL Light kernel/library state is not included.",
        ],
    },
}

TAXONOMY_FIELD_ORDER = list(TAXONOMY_FIELDS)

# T11.126.3: permanent pre-programme matched baselines.  The witness gate must
# compare every candidate against the honest pre-change baseline, never against
# a post-programme measurement (such as the 454,541,312 B / 458,412,032 B
# witnesses that were taken after the memory programme started).  The pin
# records both the receipt identity (path + sha256) and the measured baseline
# metrics, so a receipt change or metric drift fails closed.
PINNED_BASELINES = {
    "dev_real_p384": {
        "workload": "dev_real_p384",
        "task": "arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT",
        "path": "research/receipts/t11_124_3-measurements/dev_real_p384_old_matched.json",
        "sha256": "bcb203564e959445e0d87353e164e11502a53bdc07cc9ecf8d9ad27ea531875a",
        "source": "pre-programme matched baseline (old code, same probe and marker patch; T11.124.3)",
        "expected_metrics": {
            "peak_live_bytes": 105262376,
            "peak_rss_kb": 237560,
            "allocated_in_run_bytes": 23175948472,
            "peak_cgroup_bytes": 404275200,
            "peak_sharing_ratio": 3.816796,
        },
    },
}

PHASE_ORDER = [
    "setup_rewrite",
    "symbolic_simulation",
    "post_simulation_finalisation",
    "bridge_arithmetic_normalisation",
    "bridge_final_justification",
    "answer_end",
    "other_phase",
]

PHASE_DEFINITIONS = {
    "setup_rewrite": "Emitter pre-simulation rewrite/finalisation blocks (phase:answer_start, 00..04, init_finalisation).",
    "symbolic_simulation": "Per-instruction symbolic simulation (sim_step:* and phase:05_play).",
    "post_simulation_finalisation": "Post-simulation state/finalisation rewrites (phase:06..09).",
    "bridge_arithmetic_normalisation": "Forward-Montgomery decoded-goal normalisation (phase:10_bridge and bridge:decoded:*).",
    "bridge_final_justification": "Forward-Montgomery final justification / linear certificate close (other bridge:*).",
    "answer_end": "Tactic-completion probe (phase:answer_end).",
    "other_phase": "Any marker outside the defined classes.",
}

SIM_RE = re.compile(r"^sim_step:(\d+)")

# Fields copied from TEK_MEM markers into the accounting records.  Kept explicit
# so the ledger schema is stable across probe revisions.
MARKER_FIELDS = [
    "seq", "label", "phase",
    "wall_s", "cpu_s",
    "gc_live_words", "gc_live_bytes", "gc_live_blocks",
    "gc_full", "gc_full_live_words", "gc_full_live_bytes", "gc_full_live_blocks",
    "gc_full_ms", "gc_full_calls",
    "gc_heap_words", "gc_heap_bytes", "gc_top_heap_words", "gc_free_words",
    "gc_compactions", "gc_minor_collections", "gc_major_collections",
    "gc_forced_major", "gc_alloc_bytes",
    "rss_kb", "vmhwm_kb", "vmsize_kb", "vmpeak_kb",
    "pss_kb", "pss_anon_kb", "pss_file_kb",
    "cg_current_bytes", "cg_peak_bytes", "cg_max_bytes",
    "cg_events_max", "cg_events_oom", "cg_events_oom_kill",
    "unique_nodes", "total_nodes", "unique_node_bytes", "tree_node_bytes",
    "sharing_ratio", "byte_sharing_ratio", "sharing_savings", "byte_sharing_savings",
    "max_term_depth", "truncated", "amp",
    "goal_total_nodes", "goal_unique_nodes", "goal_unique_bytes",
    "goal_tree_bytes", "goal_sharing_ratio", "goal_depth", "goal_hash",
    "asl_count", "hyp_count", "thm_count", "goals_count",
    "asl_total_tree_nodes", "asl_total_tree_bytes",
    "asl_max_tree_nodes", "asl_max_tree_bytes", "asl_max_unique_nodes",
    "asl_max_unique_bytes", "asl_max_depth", "asl_max_hash",
    "largest_asl_term_tree_nodes", "largest_asl_term_tree_bytes",
    "largest_asl_term_unique_nodes", "largest_asl_term_unique_bytes",
    "largest_asl_term_depth",
    "thm_max_tree_bytes", "thm_max_unique_bytes",
    "thm_max_concl_tree_bytes", "thm_max_concl_unique_bytes",
    "hyps_total_tree_nodes", "hyps_total_tree_bytes",
    "hyps_max_tree_nodes", "hyps_max_tree_bytes",
    "unaccounted_live_bytes", "term_live_ratio",
    "mp_samples", "mp_words", "mp_minor", "mp_major", "mp_promote",
    "mp_normal", "mp_other",
]

DERIVED_MARKER_FIELDS = [
    "alloc_delta_bytes", "live_delta_bytes", "full_live_delta_bytes",
    "rss_delta_kb", "cg_delta_bytes",
    "retained_growth_bytes", "released_bytes",
    "representation_amplification", "sharing_ratio_delta",
    "tracked_object_count", "tracked_unique_bytes", "tracked_tree_bytes",
]

OBJECT_FIELDS = [
    "seq", "label", "role", "idx", "hash", "tree_nodes", "tree_bytes",
    "unique_nodes", "unique_bytes", "depth", "dep_edges",
]


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def rel_or_str(path: Path, root: Path) -> str:
    try:
        return str(path.resolve().relative_to(root.resolve()))
    except ValueError:
        return str(path)


class PinnedBaselineError(ValueError):
    """A candidate workload's baseline differs from its pinned pre-programme receipt."""


class ComparisonRefusalError(ValueError):
    """An explicitly requested comparison does not satisfy matched methodology."""


def pinned_baseline(workload) -> dict | None:
    if not workload:
        return None
    return PINNED_BASELINES.get(str(workload))


def pinned_baseline_path(entry: dict, root: Path) -> Path:
    path = Path(entry["path"])
    return path if path.is_absolute() else root / path


def baseline_metric_value(analysis: dict, metric: str):
    if metric in analysis.get("bytes_accounting", {}):
        return analysis["bytes_accounting"].get(metric)
    return analysis.get("scaling_hooks", {}).get(metric)


def verify_pinned_baseline(
    workload,
    baseline_path: Path,
    root: Path,
    *,
    document: dict | None = None,
    analysis: dict | None = None,
) -> dict | None:
    """Fail closed unless *baseline_path* is the pinned baseline for *workload*.

    Returns the pin entry when the workload is pinned, or ``None`` for an
    unpinned workload (whose explicit baseline is left untouched for backward
    compatibility).
    """
    entry = pinned_baseline(workload)
    if entry is None:
        return None
    expected_path = pinned_baseline_path(entry, root)
    if not baseline_path.is_file():
        raise PinnedBaselineError(
            f"workload {workload!r}: missing pinned baseline {expected_path} "
            f"(candidate baseline path was {baseline_path})"
        )
    problems = []
    actual_sha = sha256_file(baseline_path)
    if actual_sha != entry["sha256"]:
        problems.append(f"sha256={actual_sha} != pinned {entry['sha256']}")
    if analysis is None:
        if document is None:
            document = load_measurement(baseline_path, root)["document"]
        analysis = analyze_measurement(document, rel_or_str(baseline_path, root))
    if analysis.get("workload") != entry.get("workload"):
        problems.append(
            f"workload={analysis.get('workload')!r} != pinned {entry.get('workload')!r}"
        )
    if entry.get("task") and analysis.get("task") != entry["task"]:
        problems.append(f"task={analysis.get('task')!r} != pinned {entry['task']!r}")
    for metric, expected in sorted(entry.get("expected_metrics", {}).items()):
        actual = baseline_metric_value(analysis, metric)
        if actual != expected:
            problems.append(f"{metric}={actual} != pinned {expected}")
    if problems:
        raise PinnedBaselineError(
            f"workload {workload!r}: baseline {rel_or_str(baseline_path, root)} "
            f"is not the pinned pre-programme baseline {entry['path']}: "
            + "; ".join(problems)
        )
    return entry


def num(value, default=0):
    if value is None:
        return default
    if isinstance(value, bool):
        return int(value)
    if isinstance(value, (int, float)):
        if isinstance(value, float) and (math.isnan(value) or math.isinf(value)):
            return default
        return value
    try:
        return int(value)
    except (TypeError, ValueError):
        try:
            return float(value)
        except (TypeError, ValueError):
            return default


def ratio(a, b):
    a = num(a, 0)
    b = num(b, 0)
    if b == 0 or (isinstance(b, float) and not math.isfinite(b)):
        return None
    return round(float(a) / float(b), 6)


RUNTIME_STAGE_ATTRIBUTION_SCHEMA = "tekmerion.rss-stage-summary/v1"
RUNTIME_STAGE_METRIC = "runtime_stage_cgroup_peak_bytes"
RUNTIME_STAGE_SOURCE_FIELD = "parsed.rss_stage_attribution.runtime_stage_max_current_bytes"
GATE_SCOPES = ("overall", "runtime_stage")
GATE_SCOPE_DECISION = "research/decisions/0029-runtime-stage-cgroup-gate.md"


def runtime_stage_attribution_info(doc: dict, analysis: dict | None = None) -> dict:
    """Validate and expose the runtime-stage sampled cgroup maximum.

    Decision 0029: this is a supplemental, sampled metric from
    ``parsed.rss_stage_attribution.runtime_stage_max_current_bytes``.  It is
    fail-closed: missing, malformed, stale or inconsistent stage attribution is
    reported unavailable with explicit reasons and no value is inferred from
    the overall cgroup peak or marker data.
    """
    parsed = doc.get("parsed", {}) if isinstance(doc, dict) else {}
    stage = parsed.get("rss_stage_attribution") if isinstance(parsed, dict) else None
    rss_summary = parsed.get("rss_summary") if isinstance(parsed, dict) else None
    reasons: list[str] = []
    caveats = [
        "Sampled at the 1 s rss_sampler interval; can miss sub-second peaks.",
        "Maximum sampled cgroup memory.current strictly after the capture/sealed.exe link-completion boundary; excludes the harness compile stage by construction.",
        "Not the cumulative whole-run memory.peak_bytes high-water mark and never inferred from it.",
    ]
    if not isinstance(stage, dict):
        reasons.append("missing parsed.rss_stage_attribution")
        stage = {}
    else:
        if stage.get("error"):
            reasons.append(f"rss_stage_attribution error: {stage.get('error')}")
        schema = stage.get("schema")
        if schema != RUNTIME_STAGE_ATTRIBUTION_SCHEMA:
            reasons.append(
                f"rss_stage_attribution schema {schema!r} != {RUNTIME_STAGE_ATTRIBUTION_SCHEMA!r}"
            )
        boundary = stage.get("boundary_epoch_s")
        if (
            isinstance(boundary, bool)
            or not isinstance(boundary, (int, float))
            or not math.isfinite(float(boundary))
            or float(boundary) <= 0
        ):
            reasons.append("boundary_epoch_s missing or invalid")
        boundary_source = stage.get("boundary_source")
        if not isinstance(boundary_source, str) or not boundary_source.strip():
            reasons.append("boundary_source missing or empty")
        compile_samples = stage.get("compile_stage_samples")
        runtime_samples = stage.get("runtime_stage_samples")
        compile_ok = (
            isinstance(compile_samples, int)
            and not isinstance(compile_samples, bool)
            and compile_samples >= 0
        )
        runtime_ok = (
            isinstance(runtime_samples, int)
            and not isinstance(runtime_samples, bool)
            and runtime_samples > 0
        )
        if not compile_ok:
            reasons.append("compile_stage_samples missing or invalid")
        if not runtime_ok:
            reasons.append("runtime_stage_samples missing or non-positive")
        value = stage.get("runtime_stage_max_current_bytes")
        value_ok = (
            isinstance(value, int)
            and not isinstance(value, bool)
            and value > 0
        )
        if not value_ok:
            reasons.append("runtime_stage_max_current_bytes missing or non-positive")
        if isinstance(rss_summary, dict):
            n_samples = rss_summary.get("n_samples")
            if (
                isinstance(n_samples, int)
                and not isinstance(n_samples, bool)
                and compile_ok
                and runtime_ok
                and compile_samples + runtime_samples != n_samples
            ):
                reasons.append(
                    f"stage sample count {compile_samples}+{runtime_samples} != "
                    f"rss_summary.n_samples={n_samples}"
                )
            stage_input = stage.get("input")
            summary_path = rss_summary.get("path") or rss_summary.get("input")
            if (
                isinstance(stage_input, str)
                and stage_input
                and isinstance(summary_path, str)
                and summary_path
                and stage_input != summary_path
            ):
                reasons.append(
                    f"stage attribution input {stage_input!r} != "
                    f"rss_summary path {summary_path!r}"
                )
        overall_peak = None
        if isinstance(analysis, dict):
            overall_peak = analysis.get("bytes_accounting", {}).get("cgroup_peak_bytes")
        if (
            value_ok
            and isinstance(overall_peak, (int, float))
            and not isinstance(overall_peak, bool)
            and value > int(overall_peak)
        ):
            reasons.append(
                f"runtime_stage_max_current_bytes {value} exceeds "
                f"overall cgroup_peak_bytes {overall_peak}"
            )
    available = not reasons
    value = stage.get("runtime_stage_max_current_bytes") if available else None
    overall_peak_value = (
        analysis.get("bytes_accounting", {}).get("cgroup_peak_bytes")
        if isinstance(analysis, dict) else None
    )
    provenance = {
        "schema": stage.get("schema"),
        "source_field": RUNTIME_STAGE_SOURCE_FIELD,
        "boundary_epoch_s": stage.get("boundary_epoch_s"),
        "boundary_source": stage.get("boundary_source"),
        "compile_stage_samples": stage.get("compile_stage_samples"),
        "runtime_stage_samples": stage.get("runtime_stage_samples"),
        "compile_stage_peak_bytes": stage.get("compile_stage_peak_bytes"),
        "compile_stage_max_current_bytes": stage.get("compile_stage_max_current_bytes"),
        "first_runtime_sample_peak_bytes": stage.get("first_runtime_sample_peak_bytes"),
        "runtime_stage_cumulative_peak_bytes": stage.get("runtime_stage_cumulative_peak_bytes"),
        "peak_stage": stage.get("peak_stage"),
        "stage_attribution_input": stage.get("input"),
        "overall_cgroup_peak_bytes": overall_peak_value,
    }
    return {
        "metric": RUNTIME_STAGE_METRIC,
        "value": value if available else None,
        "available": available,
        "status": "measured" if available else "unavailable",
        "source_field": RUNTIME_STAGE_SOURCE_FIELD,
        "reasons": reasons,
        "provenance": provenance,
        "caveats": caveats,
    }


def classify_phase(label: str) -> str:
    if label.startswith("sim_step:") or label == "phase:05_play":
        return "symbolic_simulation"
    if label == "phase:answer_start" or label == "phase:init_finalisation":
        return "setup_rewrite"
    if label.startswith("phase:"):
        m = re.match(r"phase:(\d+)_", label)
        if m:
            n = int(m.group(1))
            if n <= 4:
                return "setup_rewrite"
            if 6 <= n <= 9:
                return "post_simulation_finalisation"
            if n == 10:
                return "bridge_arithmetic_normalisation"
        if label == "phase:answer_end":
            return "answer_end"
        return "other_phase"
    if label.startswith("bridge:decoded:"):
        return "bridge_arithmetic_normalisation"
    if label.startswith("bridge:"):
        return "bridge_final_justification"
    return "other_phase"


def instruction_count(meta: dict, markers: list[dict]) -> int | None:
    patch = meta.get("patched_answer", {}).get("patch", {})
    for rec in patch.get("replacements", []):
        if rec.get("what") == "simulation_step_wrapper" and "last" in rec:
            return int(rec["last"])
    nums = []
    for marker in markers:
        m = SIM_RE.match(str(marker.get("label", "")))
        if m:
            nums.append(int(m.group(1)))
    if nums:
        return max(nums)
    for key in ("instruction_count", "executed"):
        if isinstance(meta.get(key), int):
            return meta[key]
    opts = meta.get("options", {})
    if isinstance(opts.get("instruction_count"), int):
        return opts["instruction_count"]
    return None


def parse_cap_summary(cap_lines: list[dict]) -> dict:
    out: dict = {}
    for entry in cap_lines or []:
        line = str(entry.get("line", ""))
        if line.startswith("cap_rss.sh:"):
            for key in (
                "rss_cap", "rss_cap_bytes", "memory.max", "memory.swap.max",
                "memory.peak_bytes", "memory.peak_kb", "memory.events.max",
                "memory.events.oom", "memory.events.oom_kill",
                "memory.events.oom_group_kill", "rss_samples", "rss_sampler_rc",
                "decision", "rlimit_as",
            ):
                m = re.search(rf"(?:^| ){re.escape(key)}=([^ ]+)", line)
                if m:
                    val = m.group(1)
                    out[key] = int(val) if re.fullmatch(r"-?\d+", val) else val
            out["line"] = line
            out["source"] = entry.get("source")
    return out


def normalize_signature_options(options: dict) -> dict:
    """Canonical instrumentation options with explicit defaults.

    Older measurements may omit a key whose value was the default (for
    example `skip_decoded` before it was always written).  Missing keys are
    normalized to their documented defaults so absence is not confused with
    a different instrumentation choice.
    """
    opts = options if isinstance(options, dict) else {}

    def pick(key, default):
        val = opts.get(key)
        return default if val is None else val

    def as_bool(key, default=False):
        return bool(pick(key, default))

    def as_int(key, default):
        val = pick(key, default)
        try:
            return int(val)
        except (TypeError, ValueError):
            return default

    return {
        "full_gc": str(pick("full_gc", "auto")),
        "objects": as_int("objects", 0),
        "trace": as_bool("trace"),
        "skip_decoded": as_bool("skip_decoded"),
        "step_stride": as_int("step_stride", 1),
        "memprof": as_bool("memprof"),
        "memprof_sites": as_bool("memprof_sites"),
        "force_gc": as_bool("force_gc"),
        "policy": str(pick("policy", "legacy")),
        "cap": pick("cap", None),
    }


def patch_profile(meta: dict) -> list[dict]:
    patch = meta.get("patched_answer", {}).get("patch", {}) if isinstance(meta, dict) else {}
    repls = patch.get("replacements", []) if isinstance(patch, dict) else []
    profile = []
    for rec in repls if isinstance(repls, list) else []:
        if not isinstance(rec, dict):
            continue
        what = rec.get("what")
        if not isinstance(what, str):
            continue
        try:
            count = int(rec.get("count", 1))
        except (TypeError, ValueError):
            count = 0
        profile.append({"what": what, "count": count})
    profile.sort(key=lambda r: (r["what"], r["count"]))
    return profile


def compile_memory_policy_signature(meta: dict) -> dict | None:
    """Canonical compile-memory policy from measurement metadata.

    Returns ``None`` when the legacy measurement carries no
    ``compile_memory_policy`` key (pre-T11.126.3 default compiler flags,
    recorded as unrecorded).  The key is added to the instrumentation signature
    only when recorded so legacy ledger bytes are unchanged while an unrecorded
    default-flags baseline and an explicit ``_,linscan=1`` candidate do not
    compare as matched instrumentation.
    """
    if not isinstance(meta, dict) or "compile_memory_policy" not in meta:
        return None
    raw = meta.get("compile_memory_policy")
    if raw is None:
        return None
    if isinstance(raw, dict):
        val = raw.get("effective_ocamlparam")
        if val is None:
            val = raw.get("ocamlparam")
        if val is None:
            val = raw.get("OCAMLPARAM")
        if val is None:
            return {"ocamlparam": None, "malformed": True}
        return {"ocamlparam": str(val)}
    return {"ocamlparam": str(raw)}


def compile_memory_policy_info(meta: dict) -> dict:
    """Human/machine-readable classification of the recorded compile policy."""
    if not isinstance(meta, dict) or "compile_memory_policy" not in meta:
        return {
            "recorded": False,
            "ocamlparam": None,
            "normalized": None,
            "interpretation": "unrecorded_legacy_default_flags",
        }
    raw = meta.get("compile_memory_policy")
    if raw is None:
        return {
            "recorded": False,
            "ocamlparam": None,
            "normalized": None,
            "interpretation": "unrecorded_legacy_default_flags",
        }
    sig = compile_memory_policy_signature(meta)
    ocamlparam = sig.get("ocamlparam") if isinstance(sig, dict) else None
    scope = raw.get("scope") if isinstance(raw, dict) else None
    info = {
        "recorded": True,
        "ocamlparam": ocamlparam,
        "normalized": sig,
        "interpretation": (
            f"explicit_ocamlparam:{ocamlparam}" if ocamlparam is not None else "recorded_malformed_policy"
        ),
    }
    if isinstance(raw, dict) and raw.get("effective_ocamlparam") is not None:
        info["effective_ocamlparam"] = str(raw.get("effective_ocamlparam"))
    if scope is not None:
        info["scope"] = scope
    return info


def instrumentation_signature(meta: dict) -> dict:
    probe = meta.get("probe") if isinstance(meta, dict) else None
    probe_sha = probe.get("source_sha256") if isinstance(probe, dict) else None
    sig = {
        "options": normalize_signature_options(
            meta.get("options", {}) if isinstance(meta, dict) else {}
        ),
        "probe_source_sha256": probe_sha,
        "patch_profile": patch_profile(meta),
    }
    policy = compile_memory_policy_signature(meta)
    if policy is not None:
        sig["compile_memory_policy"] = policy
    return sig


def normalize_objects(objects: list[dict]) -> list[dict]:
    out = []
    for rec in objects or []:
        cleaned = {}
        for key in OBJECT_FIELDS:
            if key in rec:
                cleaned[key] = rec[key]
        if not all(k in cleaned for k in ("seq", "role", "hash")):
            continue
        cleaned["seq"] = int(num(cleaned.get("seq"), 0))
        cleaned["idx"] = int(num(cleaned.get("idx"), -1))
        cleaned["tree_nodes"] = int(num(cleaned.get("tree_nodes"), 0))
        cleaned["tree_bytes"] = int(num(cleaned.get("tree_bytes"), 0))
        cleaned["unique_nodes"] = int(num(cleaned.get("unique_nodes"), 0))
        cleaned["unique_bytes"] = int(num(cleaned.get("unique_bytes"), 0))
        cleaned["depth"] = int(num(cleaned.get("depth"), 0))
        cleaned["dep_edges"] = int(num(cleaned.get("dep_edges"), 0))
        cleaned["label"] = str(cleaned.get("label", ""))
        cleaned["role"] = str(cleaned["role"])
        cleaned["hash"] = str(cleaned["hash"])
        out.append(cleaned)
    out.sort(key=lambda r: (r["seq"], r["role"], r["idx"], r["hash"]))
    return out


def analyze_measurement(doc: dict, source_path: str | None = None) -> dict:
    meta = doc.get("meta", {}) if isinstance(doc, dict) else {}
    parsed = doc.get("parsed", {}) if isinstance(doc, dict) else {}
    raw_markers = parsed.get("markers", []) if isinstance(parsed, dict) else []
    raw_objects = parsed.get("objects", []) if isinstance(parsed, dict) else []
    markers = [m for m in raw_markers if isinstance(m, dict)]
    markers.sort(key=lambda m: int(num(m.get("seq"), 0)))
    objects = normalize_objects(raw_objects)
    rss_summary = parsed.get("rss_summary") if isinstance(parsed, dict) else None
    cap_summary = parse_cap_summary(parsed.get("cap_lines", []) if isinstance(parsed, dict) else [])

    # Per-sequence object aggregates (top-N tracked objects emitted at a marker).
    obj_by_seq: dict[int, list[dict]] = {}
    for rec in objects:
        obj_by_seq.setdefault(rec["seq"], []).append(rec)

    accounting = []
    prev = None
    for raw in markers:
        phase = classify_phase(str(raw.get("label", "")))
        rec = {}
        for key in MARKER_FIELDS:
            if key == "phase":
                rec["phase"] = phase
            elif key in raw:
                rec[key] = raw[key]
        rec["seq"] = int(num(raw.get("seq"), 0))
        rec["label"] = str(raw.get("label", ""))
        if "gc_live_bytes" not in rec and "gc_live_words" in rec:
            rec["gc_live_bytes"] = int(num(rec["gc_live_words"], 0)) * 8
        if "gc_heap_bytes" not in rec and "gc_heap_words" in rec:
            rec["gc_heap_bytes"] = int(num(rec["gc_heap_words"], 0)) * 8
        seq_objs = obj_by_seq.get(rec["seq"], [])
        rec["tracked_object_count"] = len(seq_objs)
        rec["tracked_unique_bytes"] = sum(int(o["unique_bytes"]) for o in seq_objs)
        rec["tracked_tree_bytes"] = sum(int(o["tree_bytes"]) for o in seq_objs)

        alloc = num(rec.get("gc_alloc_bytes"), 0)
        live = num(rec.get("gc_live_bytes"), 0)
        full = num(rec.get("gc_full_live_bytes"), -1)
        rss = num(rec.get("rss_kb"), 0)
        cg = num(rec.get("cg_current_bytes"), 0)
        if prev is None:
            rec["alloc_delta_bytes"] = 0
            rec["live_delta_bytes"] = 0
            rec["full_live_delta_bytes"] = None
            rec["rss_delta_kb"] = 0
            rec["cg_delta_bytes"] = 0
            rec["retained_growth_bytes"] = 0
            rec["released_bytes"] = 0
            rec["representation_amplification"] = None
            rec["sharing_ratio_delta"] = None
        else:
            pa = num(prev.get("gc_alloc_bytes"), 0)
            pl = num(prev.get("gc_live_bytes"), 0)
            pf = num(prev.get("gc_full_live_bytes"), -1)
            pr = num(prev.get("rss_kb"), 0)
            pc = num(prev.get("cg_current_bytes"), 0)
            rec["alloc_delta_bytes"] = alloc - pa
            rec["live_delta_bytes"] = live - pl
            if full >= 0 and pf >= 0:
                rec["full_live_delta_bytes"] = full - pf
            else:
                rec["full_live_delta_bytes"] = None
            rec["rss_delta_kb"] = rss - pr
            rec["cg_delta_bytes"] = cg - pc
            rec["retained_growth_bytes"] = max(0, live - pl)
            rec["released_bytes"] = max(0, pl - live)
            rec["representation_amplification"] = ratio(live, pl) if pl > 0 else None
            rec["sharing_ratio_delta"] = (
                round(float(num(rec.get("sharing_ratio"), 0)) - float(num(prev.get("sharing_ratio"), 0)), 6)
                if "sharing_ratio" in rec and "sharing_ratio" in prev
                else None
            )
        accounting.append(rec)
        prev = rec

    # Phase aggregation.
    by_phase: dict[str, list[dict]] = {p: [] for p in PHASE_ORDER}
    for rec in accounting:
        by_phase.setdefault(rec["phase"], []).append(rec)
    phases = []
    for phase in PHASE_ORDER + sorted(k for k in by_phase if k not in PHASE_ORDER):
        recs = by_phase.get(phase, [])
        if not recs:
            continue
        first, last = recs[0], recs[-1]
        def max_field(name, default=0):
            vals = [num(r.get(name), default) for r in recs if name in r]
            return max(vals) if vals else default
        def peak_marker(name):
            best = None
            for r in recs:
                if name not in r:
                    continue
                if best is None or num(r[name], 0) > num(best[name], 0):
                    best = r
            if best is None:
                return None
            return {"seq": best["seq"], "label": best["label"]}
        full_vals = [num(r.get("gc_full_live_bytes"), -1) for r in recs if num(r.get("gc_full_live_bytes"), -1) >= 0]
        start_full = next((num(r.get("gc_full_live_bytes"), -1) for r in recs if num(r.get("gc_full_live_bytes"), -1) >= 0), None)
        end_full = next((num(r.get("gc_full_live_bytes"), -1) for r in reversed(recs) if num(r.get("gc_full_live_bytes"), -1) >= 0), None)
        alloc_delta = num(last.get("gc_alloc_bytes"), 0) - num(first.get("gc_alloc_bytes"), 0)
        start_live = num(first.get("gc_live_bytes"), 0)
        end_live = num(last.get("gc_live_bytes"), 0)
        phases.append({
            "phase": phase,
            "marker_count": len(recs),
            "first_seq": first["seq"],
            "last_seq": last["seq"],
            "first_label": first["label"],
            "last_label": last["label"],
            "start_wall_s": num(first.get("wall_s"), 0),
            "end_wall_s": num(last.get("wall_s"), 0),
            "wall_delta_s": round(num(last.get("wall_s"), 0) - num(first.get("wall_s"), 0), 6),
            "alloc_delta_bytes": alloc_delta,
            "start_live_bytes": start_live,
            "end_live_bytes": end_live,
            "peak_live_bytes": max((num(r.get("gc_live_bytes"), 0) for r in recs), default=0),
            "peak_live_marker": peak_marker("gc_live_bytes"),
            "start_full_live_bytes": start_full,
            "end_full_live_bytes": end_full,
            "peak_full_live_bytes": max(full_vals) if full_vals else None,
            "peak_full_live_marker": peak_marker("gc_full_live_bytes"),
            "live_state_amplification": ratio(end_live, start_live) if start_live > 0 else None,
            "peak_rss_kb": max((num(r.get("rss_kb"), 0) for r in recs), default=0),
            "peak_cgroup_current_bytes": max((num(r.get("cg_current_bytes"), 0) for r in recs), default=0),
            "max_unique_nodes": max_field("unique_nodes"),
            "max_total_nodes": max_field("total_nodes"),
            "max_unique_node_bytes": max_field("unique_node_bytes"),
            "max_tree_node_bytes": max_field("tree_node_bytes"),
            "max_sharing_ratio": max_field("sharing_ratio"),
            "max_byte_sharing_ratio": max_field("byte_sharing_ratio"),
            "max_term_depth": max_field("max_term_depth"),
            "max_asl_count": max_field("asl_count"),
            "max_goal_tree_bytes": max_field("goal_tree_bytes"),
            "max_asl_total_tree_bytes": max_field("asl_total_tree_bytes"),
            "max_asl_max_tree_bytes": max_field("asl_max_tree_bytes"),
            "max_largest_asl_term_tree_bytes": max_field("largest_asl_term_tree_bytes"),
            "max_thm_max_tree_bytes": max_field("thm_max_tree_bytes"),
        })

    # Bytes / peak accounting.
    def max_marker(field):
        best = None
        for r in accounting:
            if field not in r:
                continue
            if best is None or num(r[field], 0) > num(best[field], 0):
                best = r
        return best

    peak_live_marker = max_marker("gc_live_bytes")
    peak_full_marker = max_marker("gc_full_live_bytes")
    peak_rss_marker = max_marker("rss_kb")
    peak_cg_marker = max_marker("cg_current_bytes")
    peak_unique_marker = max_marker("unique_node_bytes")
    peak_tree_marker = max_marker("tree_node_bytes")
    peak_asl_marker = max_marker("asl_max_tree_bytes")
    first, last = (accounting[0], accounting[-1]) if accounting else (None, None)
    full_live_vals = [num(r.get("gc_full_live_bytes"), -1) for r in accounting if num(r.get("gc_full_live_bytes"), -1) >= 0]
    peak_live_val = max([num(r.get("gc_live_bytes"), 0) for r in accounting], default=0)
    peak_full_val = max(full_live_vals) if full_live_vals else None
    # Prefer true post-full-GC live heap when measured; keep quick_stat too.
    peak_live_effective = peak_full_val if peak_full_val is not None else peak_live_val
    alloc_start = num(first.get("gc_alloc_bytes"), 0) if first else 0
    alloc_end = num(last.get("gc_alloc_bytes"), 0) if last else 0
    retained_growth = sum(num(r.get("retained_growth_bytes"), 0) for r in accounting)
    released = sum(num(r.get("released_bytes"), 0) for r in accounting)

    # Amplification boundaries: top transitions by live-state ratio and alloc delta.
    boundaries = []
    prev_rec = None
    for r in accounting:
        if prev_rec is not None:
            amp = num(r.get("representation_amplification"), 0) or 0
            if amp > 0 or num(r.get("alloc_delta_bytes"), 0) > 0:
                boundaries.append({
                    "from_seq": prev_rec["seq"],
                    "from_label": prev_rec["label"],
                    "to_seq": r["seq"],
                    "to_label": r["label"],
                    "phase": r["phase"],
                    "live_before_bytes": num(prev_rec.get("gc_live_bytes"), 0),
                    "live_after_bytes": num(r.get("gc_live_bytes"), 0),
                    "representation_amplification": r.get("representation_amplification"),
                    "alloc_delta_bytes": num(r.get("alloc_delta_bytes"), 0),
                    "sharing_ratio_delta": r.get("sharing_ratio_delta"),
                    "tree_bytes_before": num(prev_rec.get("tree_node_bytes"), 0),
                    "tree_bytes_after": num(r.get("tree_node_bytes"), 0),
                    "tree_amplification": ratio(num(r.get("tree_node_bytes"), 0), num(prev_rec.get("tree_node_bytes"), 0))
                    if num(prev_rec.get("tree_node_bytes"), 0) > 0 else None,
                })
        prev_rec = r
    top_amp = sorted(
        [b for b in boundaries if b["representation_amplification"] is not None],
        key=lambda b: (b["representation_amplification"], b["alloc_delta_bytes"]),
        reverse=True,
    )[:8]
    top_alloc = sorted(boundaries, key=lambda b: b["alloc_delta_bytes"], reverse=True)[:8]
    top_share = sorted(
        [b for b in boundaries if b["sharing_ratio_delta"] is not None],
        key=lambda b: abs(b["sharing_ratio_delta"]),
        reverse=True,
    )[:8]

    # Object lifecycle.
    obj_life: dict[tuple, dict] = {}
    seqs_present: dict[tuple, list[int]] = {}
    for rec in objects:
        key = (rec["role"], rec["idx"], rec["hash"])
        entry = obj_life.get(key)
        if entry is None:
            entry = {
                "object_id": f"{rec['role']}:{rec['idx']}:{rec['hash']}",
                "role": rec["role"],
                "idx": rec["idx"],
                "hash": rec["hash"],
                "provenance": {
                    "first_label": rec["label"],
                    "first_seq": rec["seq"],
                    "role": rec["role"],
                },
                "creation_seq": rec["seq"],
                "creation_label": rec["label"],
                "last_seen_seq": rec["seq"],
                "last_seen_label": rec["label"],
                "seen_markers": 0,
                "peak_tree_nodes": rec["tree_nodes"],
                "peak_tree_bytes": rec["tree_bytes"],
                "peak_unique_nodes": rec["unique_nodes"],
                "peak_unique_bytes": rec["unique_bytes"],
                "peak_depth": rec["depth"],
                "peak_dep_edges": rec["dep_edges"],
                "dependencies": {
                    "dep_edges_peak": rec["dep_edges"],
                    "unique_nodes_peak": rec["unique_nodes"],
                },
            }
            obj_life[key] = entry
            seqs_present[key] = []
        entry["last_seen_seq"] = rec["seq"]
        entry["last_seen_label"] = rec["label"]
        entry["seen_markers"] += 1
        seqs_present[key].append(rec["seq"])
        entry["peak_tree_nodes"] = max(entry["peak_tree_nodes"], rec["tree_nodes"])
        entry["peak_tree_bytes"] = max(entry["peak_tree_bytes"], rec["tree_bytes"])
        entry["peak_unique_nodes"] = max(entry["peak_unique_nodes"], rec["unique_nodes"])
        entry["peak_unique_bytes"] = max(entry["peak_unique_bytes"], rec["unique_bytes"])
        entry["peak_depth"] = max(entry["peak_depth"], rec["depth"])
        entry["peak_dep_edges"] = max(entry["peak_dep_edges"], rec["dep_edges"])
        entry["dependencies"]["dep_edges_peak"] = entry["peak_dep_edges"]
        entry["dependencies"]["unique_nodes_peak"] = entry["peak_unique_nodes"]
    final_seq = accounting[-1]["seq"] if accounting else None
    for key, entry in obj_life.items():
        seqs = sorted(set(seqs_present[key]))
        gaps = 0
        for a, b in zip(seqs, seqs[1:]):
            if b - a > 1:
                gaps += 1
        entry["seen_seq_min"] = seqs[0] if seqs else entry["creation_seq"]
        entry["seen_seq_max"] = seqs[-1] if seqs else entry["last_seen_seq"]
        entry["retention"] = {
            "first_seen_seq": entry["creation_seq"],
            "final_use_seq": entry["last_seen_seq"],
            "retained_at_end": bool(final_seq is not None and entry["last_seen_seq"] == final_seq),
            "reclaimed_before_end": bool(final_seq is not None and entry["last_seen_seq"] < final_seq),
            "reappearance_gaps": gaps,
        }
    object_list = sorted(
        obj_life.values(),
        key=lambda o: (o["creation_seq"], o["role"], o["idx"], o["hash"]),
    )
    retained_objects = [o for o in object_list if o["retention"]["retained_at_end"]]
    reclaimed_objects = [o for o in object_list if o["retention"]["reclaimed_before_end"]]
    top_objects = sorted(
        object_list, key=lambda o: (o["peak_unique_bytes"], o["peak_tree_bytes"]), reverse=True
    )[:12]

    # Memory per relationship.
    memory_per_relationship = []
    for r in accounting:
        asl = max(1, int(num(r.get("asl_count"), 0)))
        tracked_n = max(1, int(num(r.get("tracked_object_count"), 0)))
        memory_per_relationship.append({
            "seq": r["seq"],
            "label": r["label"],
            "phase": r["phase"],
            "asl_count": int(num(r.get("asl_count"), 0)),
            "live_bytes": num(r.get("gc_live_bytes"), 0),
            "live_bytes_per_assumption": int(num(r.get("gc_live_bytes"), 0) / asl),
            "term_unique_bytes_per_assumption": int(num(r.get("unique_node_bytes"), 0) / asl),
            "asl_tree_bytes_per_assumption": int(num(r.get("asl_total_tree_bytes"), 0) / asl),
            "tracked_unique_bytes_per_object": int(num(r.get("tracked_unique_bytes"), 0) / tracked_n),
            "largest_asl_term_unique_bytes": num(r.get("largest_asl_term_unique_bytes"), 0),
            "thm_max_unique_bytes": num(r.get("thm_max_unique_bytes"), 0),
        })
    peak_rel = max(
        memory_per_relationship,
        key=lambda r: (r["live_bytes_per_assumption"], r["largest_asl_term_unique_bytes"]),
        default=None,
    )

    # Hotspot detection.
    max_jump_live = max(
        accounting, key=lambda r: num(r.get("live_delta_bytes"), 0), default=None
    )
    max_jump_alloc = max(
        accounting, key=lambda r: num(r.get("alloc_delta_bytes"), 0), default=None
    )
    max_jump_full = max(
        [r for r in accounting if r.get("full_live_delta_bytes") is not None],
        key=lambda r: num(r.get("full_live_delta_bytes"), 0),
        default=None,
    )
    max_share_jump = max(
        [r for r in accounting if r.get("sharing_ratio_delta") is not None],
        key=lambda r: abs(num(r.get("sharing_ratio_delta"), 0)),
        default=None,
    )
    max_share_increase = max(
        [r for r in accounting if r.get("sharing_ratio_delta") is not None],
        key=lambda r: num(r.get("sharing_ratio_delta"), 0),
        default=None,
    )
    rss_max_bytes = None
    rss_max_peak_bytes = None
    if isinstance(rss_summary, dict):
        rss_max_bytes = rss_summary.get("max_bytes")
        rss_max_peak_bytes = rss_summary.get("max_peak_bytes")
    last_marker_cg = num(last.get("cg_current_bytes"), 0) if last else 0
    last_marker_rss_kb = num(last.get("rss_kb"), 0) if last else 0
    cgroup_peak = None
    if isinstance(rss_max_peak_bytes, (int, float)):
        cgroup_peak = int(rss_max_peak_bytes)
    if "memory.peak_bytes" in cap_summary:
        val = cap_summary["memory.peak_bytes"]
        if isinstance(val, int):
            cgroup_peak = max(cgroup_peak or 0, val)
    unmeasured_growth_bytes = None
    if rss_max_bytes is not None:
        unmeasured_growth_bytes = max(0, int(rss_max_bytes) - int(num(last.get("cg_current_bytes"), 0)))
    after_last_growth = 0
    if rss_max_bytes is not None and last is not None:
        after_last_growth = max(0, int(rss_max_bytes) - int(num(last.get("cg_current_bytes"), 0)))

    labels = [str(r["label"]) for r in accounting]
    has_force_atom_prove = any("force_atom:prove" in lab for lab in labels)
    last_label = str(last["label"]) if last else ""
    arithmetic_hotspot = (
        has_force_atom_prove
        or any(k in last_label for k in ("prove", "cert", "arith", "force_atom", "solve_residual"))
    )
    max_alloc_jump_bytes = num(max_jump_alloc.get("alloc_delta_bytes"), 0) if max_jump_alloc else 0
    if (after_last_growth >= 1_000_000_000 or max_alloc_jump_bytes >= 1_000_000_000) and arithmetic_hotspot:
        mechanism = "one_arithmetic_call_allocates_gigabytes"
        mechanism_detail = (
            "Growth after the last marker (or between markers) is >= 1 GB in the bridge "
            "final-justification / arithmetic decision-procedure region; the trace markers "
            "localise it to prove(mk_imps ths goal, INT_ARITH_TAC) inside fwd_try_force_atom."
        )
    elif max_share_increase is not None and num(max_share_increase.get("sharing_ratio_delta"), 0) >= 2.0:
        mechanism = "sharing_ratio_explosion_at_rewrite"
        mechanism_detail = "A single rewrite/normalisation boundary changes sharing ratio by >= 2.0."
    elif max_jump_full is not None and num(max_jump_full.get("full_live_delta_bytes"), 0) > 0:
        mechanism = "smooth_live_growth_from_retained_state"
        mechanism_detail = "Full-GC live heap grows smoothly across instruction/tactic prefixes without a single gigabyte arithmetic call."
    else:
        mechanism = "mixed_or_insufficient_evidence"
        mechanism_detail = "Measurements do not satisfy a single dominant mechanism threshold."

    # Rust / boundary representation metrics available in meta.
    phase_answer = meta.get("phase_answer") if isinstance(meta, dict) else None
    pinned = meta.get("pinned_answer") if isinstance(meta, dict) else None
    rust_boundary = {
        "emitter_sha256": meta.get("emitter_sha256"),
        "emitter_wall_s": num(phase_answer.get("wall_s"), 0) if isinstance(phase_answer, dict) else None,
        "emitter_peak_rss_kb": num(phase_answer.get("child_peak_rss_kb"), 0) if isinstance(phase_answer, dict) else None,
        "phase_answer_bytes": num(phase_answer.get("bytes"), 0) if isinstance(phase_answer, dict) else None,
        "phase_answer_sha256": phase_answer.get("sha256") if isinstance(phase_answer, dict) else None,
        "pinned_answer_bytes": num(pinned.get("bytes"), 0) if isinstance(pinned, dict) else None,
        "pinned_answer_sha256": pinned.get("sha256") if isinstance(pinned, dict) else None,
        "phase_minus_pinned_bytes": (
            num(phase_answer.get("bytes"), 0) - num(pinned.get("bytes"), 0)
            if isinstance(phase_answer, dict) and isinstance(pinned, dict) else None
        ),
        "object_bytes": num(meta.get("object_bytes"), 0) if isinstance(meta, dict) and "object_bytes" in meta else None,
        "query_bytes": num(meta.get("query_bytes"), 0) if isinstance(meta, dict) and "query_bytes" in meta else None,
        "allocation_profiler": meta.get("rust_allocation_profiler", "unavailable-not-probed"),
    }
    if rust_boundary["phase_answer_bytes"] and rust_boundary["object_bytes"]:
        rust_boundary["phase_answer_to_object_ratio"] = ratio(rust_boundary["phase_answer_bytes"], rust_boundary["object_bytes"])
    if rust_boundary["phase_answer_bytes"] and rust_boundary["query_bytes"]:
        rust_boundary["phase_answer_to_query_ratio"] = ratio(rust_boundary["phase_answer_bytes"], rust_boundary["query_bytes"])

    # Scaling hooks.
    limbs = meta.get("options", {}).get("limb_width") if isinstance(meta, dict) else None
    instr = instruction_count(meta, markers)
    peak_rels = max((int(num(r.get("asl_count"), 0)) for r in accounting), default=0)
    scaling = {
        "limb_width": limbs,
        "instruction_count": instr,
        "max_relationships": peak_rels,
        "peak_live_bytes": peak_live_effective,
        "peak_rss_kb": num(peak_rss_marker.get("rss_kb"), 0) if peak_rss_marker else 0,
        "peak_cgroup_bytes": cgroup_peak,
        "peak_unique_nodes": num(peak_unique_marker.get("unique_nodes"), 0) if peak_unique_marker else 0,
        "peak_total_nodes": num(peak_unique_marker.get("total_nodes"), 0) if peak_unique_marker else 0,
        "peak_sharing_ratio": num(peak_unique_marker.get("sharing_ratio"), 0) if peak_unique_marker else 0,
        "peak_live_bytes_per_instruction": ratio(peak_live_effective, instr) if instr else None,
        "peak_live_bytes_per_limb": ratio(peak_live_effective, limbs) if limbs else None,
        "allocated_bytes_per_instruction": ratio(alloc_end - alloc_start, instr) if instr else None,
        "peak_live_bytes_per_relationship": ratio(peak_live_effective, peak_rels) if peak_rels else None,
    }

    workload = {
        "source": source_path,
        "workload": meta.get("workload"),
        "task": meta.get("task"),
        "kind": meta.get("kind"),
        "arch": meta.get("arch"),
        "op": meta.get("op"),
        "schema": meta.get("schema"),
        "marker_count": len(accounting),
        "object_record_count": len(objects),
        "checked": bool(parsed.get("checked", False)),
        "verdict_line": parsed.get("verdict_line"),
        "run": {
            "rc": meta.get("run", {}).get("rc") if isinstance(meta.get("run"), dict) else None,
            "wall_s": num(meta.get("run", {}).get("wall_s"), 0) if isinstance(meta.get("run"), dict) else None,
        },
        "options": meta.get("options", {}) if isinstance(meta.get("options"), dict) else {},
        "provenance": {
            "emitter_sha256": meta.get("emitter_sha256"),
            "object_sha256": meta.get("object_sha256"),
            "query_sha256": meta.get("query_sha256"),
            "statement_sha256": meta.get("statement_sha256"),
            "manifest_sha256": meta.get("manifest_sha256"),
            "pinned_answer": pinned,
            "phase_answer": {
                k: phase_answer.get(k) for k in ("sha256", "bytes", "wall_s", "child_peak_rss_kb")
            } if isinstance(phase_answer, dict) else None,
            "probe_source_sha256": meta.get("probe", {}).get("source_sha256") if isinstance(meta.get("probe"), dict) else None,
            "patch_profile": patch_profile(meta),
        },
        "instrumentation_signature": instrumentation_signature(meta),
        "bytes_accounting": {
            "cumulative_alloc_bytes_start": alloc_start,
            "cumulative_alloc_bytes_end": alloc_end,
            "allocated_in_run_bytes": max(0, alloc_end - alloc_start),
            "retained_growth_bytes_sum": retained_growth,
            "released_bytes_sum": released,
            "peak_live_bytes_quick": peak_live_val,
            "peak_live_bytes_full_gc": peak_full_val,
            "peak_live_bytes": peak_live_effective,
            "peak_live_marker": {"seq": peak_live_marker["seq"], "label": peak_live_marker["label"]} if peak_live_marker else None,
            "peak_full_gc_marker": {"seq": peak_full_marker["seq"], "label": peak_full_marker["label"]} if peak_full_marker else None,
            "peak_rss_kb": num(peak_rss_marker.get("rss_kb"), 0) if peak_rss_marker else 0,
            "peak_rss_marker": {"seq": peak_rss_marker["seq"], "label": peak_rss_marker["label"]} if peak_rss_marker else None,
            "peak_pss_kb": max((num(r.get("pss_kb"), 0) for r in accounting), default=0),
            "peak_vmsize_kb": max((num(r.get("vmsize_kb"), 0) for r in accounting), default=0),
            "peak_cgroup_current_bytes": num(peak_cg_marker.get("cg_current_bytes"), 0) if peak_cg_marker else 0,
            "peak_cgroup_marker": {"seq": peak_cg_marker["seq"], "label": peak_cg_marker["label"]} if peak_cg_marker else None,
            "cgroup_peak_bytes": cgroup_peak,
            "cgroup_cap": cap_summary,
            "rss_log_summary": rss_summary,
            "last_marker_gc_live_bytes": num(last.get("gc_live_bytes"), 0) if last else 0,
            "last_marker_cgroup_bytes": last_marker_cg,
            "last_marker_rss_kb": last_marker_rss_kb,
            "post_last_marker_unmeasured_growth_bytes": after_last_growth,
            "post_last_marker_unmeasured_growth_ratio": ratio(rss_max_bytes, last_marker_cg) if last_marker_cg > 0 and rss_max_bytes is not None else None,
            "non_root_retained_live_bytes_peak": max(
                (num(r.get("unaccounted_live_bytes"), 0) for r in accounting), default=0
            ),
            "term_live_ratio_peak": max((num(r.get("term_live_ratio"), 0) for r in accounting), default=0),
            "term_live_ratio_at_peak_live": peak_live_marker.get("term_live_ratio") if peak_live_marker else None,
        },
        "phase_accounting": phases,
        "hotspot": {
            "mechanism": mechanism,
            "detail": mechanism_detail,
            "last_marker": {"seq": last["seq"], "label": last["label"]} if last else None,
            "max_live_jump_marker": {"seq": max_jump_live["seq"], "label": max_jump_live["label"], "delta_bytes": max_jump_live.get("live_delta_bytes")} if max_jump_live else None,
            "max_full_live_jump_marker": {"seq": max_jump_full["seq"], "label": max_jump_full["label"], "delta_bytes": max_jump_full.get("full_live_delta_bytes")} if max_jump_full else None,
            "max_alloc_jump_marker": {"seq": max_jump_alloc["seq"], "label": max_jump_alloc["label"], "delta_bytes": max_jump_alloc.get("alloc_delta_bytes")} if max_jump_alloc else None,
            "max_sharing_jump_marker": {"seq": max_share_jump["seq"], "label": max_share_jump["label"], "delta": max_share_jump.get("sharing_ratio_delta")} if max_share_jump else None,
                        "max_sharing_increase_marker": {"seq": max_share_increase["seq"], "label": max_share_increase["label"], "delta": max_share_increase.get("sharing_ratio_delta")} if max_share_increase else None,
            "has_force_atom_prove_marker": has_force_atom_prove,
            "rss_max_bytes": rss_max_bytes,
            "rss_max_peak_bytes": rss_max_peak_bytes,
            "cgroup_peak_bytes": cgroup_peak,
            "cgroup_events_oom": cap_summary.get("memory.events.oom"),
            "cgroup_events_oom_kill": cap_summary.get("memory.events.oom_kill"),
            "post_last_marker_unmeasured_growth_bytes": after_last_growth,
            "rss_tail_slope_mib_per_s": rss_summary.get("tail_slope_mib_per_s") if isinstance(rss_summary, dict) else None,
            "trace_tail_labels": labels[-12:],
        },
        "amplification": {
            "top_live_amplification_boundaries": top_amp,
            "top_allocation_boundaries": top_alloc,
            "top_sharing_ratio_boundaries": top_share,
            "allocation_to_peak_unique_ratio": ratio(alloc_end - alloc_start, peak_live_effective),
            "allocation_to_peak_term_unique_bytes_ratio": ratio(
                alloc_end - alloc_start,
                num(peak_unique_marker.get("unique_node_bytes"), 0) if peak_unique_marker else 0,
            ),
            "peak_live_to_startup_live_ratio": ratio(peak_live_effective, num(first.get("gc_live_bytes"), 0) if first else 0),
            "peak_unique_bytes": num(peak_unique_marker.get("unique_node_bytes"), 0) if peak_unique_marker else 0,
            "peak_tree_bytes": num(peak_tree_marker.get("tree_node_bytes"), 0) if peak_tree_marker else 0,
            "least_sharing_ratio_at_high_depth": {
                "seq": peak_tree_marker["seq"] if peak_tree_marker else None,
                "label": peak_tree_marker["label"] if peak_tree_marker else None,
                "sharing_ratio": peak_tree_marker.get("sharing_ratio") if peak_tree_marker else None,
                "byte_sharing_ratio": peak_tree_marker.get("byte_sharing_ratio") if peak_tree_marker else None,
                "max_term_depth": peak_tree_marker.get("max_term_depth") if peak_tree_marker else None,
            },
        },
        "memory_per_relationship": {
            "peak_relationship_marker": peak_rel,
            "max_asl_max_tree_bytes": num(peak_asl_marker.get("asl_max_tree_bytes"), 0) if peak_asl_marker else 0,
            "max_largest_asl_term_unique_bytes": max(
                (num(r.get("largest_asl_term_unique_bytes"), 0) for r in accounting), default=0
            ),
            "max_thm_max_unique_bytes": max(
                (num(r.get("thm_max_unique_bytes"), 0) for r in accounting), default=0
            ),
        },
        "object_ledger": {
            "tracked_object_count": len(object_list),
            "retained_at_end_count": len(retained_objects),
            "reclaimed_before_end_count": len(reclaimed_objects),
            "top_by_peak_unique_bytes": top_objects,
            "objects": object_list,
            "note": (
                "Object identity is (role, relationship index, structural term hash) from "
                "aggregate TEK_OBJ probes; no term text is recorded.  Lifecycle is inferred "
                "only for objects emitted by the bounded top-N object probe, not for every "
                "internal kernel/OCaml object."
            ),
        },
        "scaling_hooks": scaling,
        "rust_boundary": rust_boundary,
        "accounting": accounting,
    }
    return workload


def _max_accounting_marker(accounting: list[dict], field: str, *, positive: bool = False):
    best = None
    for rec in accounting:
        if field not in rec:
            continue
        val = num(rec.get(field), 0)
        if positive and val <= 0:
            continue
        if best is None or val > num(best.get(field), 0):
            best = rec
    return best


def _marker_ref(rec: dict | None) -> dict | None:
    if not isinstance(rec, dict):
        return None
    label = str(rec.get("label", ""))
    return {
        "seq": int(num(rec.get("seq"), 0)),
        "label": label,
        "phase": rec.get("phase") or classify_phase(label),
    }


def _taxonomy_entry(
    field_name: str,
    value,
    *,
    available: bool,
    status: str,
    source: str,
    phase,
    provenance,
    reason: str | None = None,
    details: dict | None = None,
    source_kind: str | None = None,
) -> dict:
    spec = TAXONOMY_FIELDS[field_name]
    entry = {
        "field": field_name,
        "value": value if available else None,
        "unit": spec["unit"],
        "available": bool(available),
        "status": status,
        "source_kind": source_kind or spec["source_kind"],
        "source": source,
        "phase": phase,
        "provenance": provenance if provenance is not None else {},
        "comparable_across_runs": bool(spec["comparable_across_runs"]),
        "comparability_requirements": spec["comparability_requirements"],
        "reason": None if available else reason,
    }
    if details:
        entry["details"] = details
    return entry


def _post_failure_record(meta: dict, parsed: dict) -> tuple[dict | None, str | None]:
    for label, container in (("meta", meta), ("parsed", parsed)):
        if not isinstance(container, dict):
            continue
        for key in ("post_failure", "post_failure_measurement"):
            rec = container.get(key)
            if isinstance(rec, dict):
                return rec, f"{label}.{key}"
    return None, None


def extract_measurement_taxonomy(
    doc: dict,
    analysis: dict | None = None,
    source_path: str | None = None,
) -> dict:
    """Extract the explicit T11.126.5 measurement taxonomy from one measurement.

    Every taxonomy field is present.  Unmeasured quantities are recorded as
    value=null, status=unavailable with an explicit reason; nothing is inferred
    from a different quantity.
    """
    meta = doc.get("meta", {}) if isinstance(doc, dict) else {}
    parsed = doc.get("parsed", {}) if isinstance(doc, dict) else {}
    if analysis is None:
        analysis = analyze_measurement(doc, source_path)
    ba = analysis.get("bytes_accounting", {})
    accounting = analysis.get("accounting", [])
    fields: dict[str, dict] = {}

    rss_marker = _max_accounting_marker(accounting, "rss_kb", positive=True)
    if rss_marker is not None:
        fields["peak_rss_kb"] = _taxonomy_entry(
            "peak_rss_kb",
            int(num(rss_marker.get("rss_kb"), 0)),
            available=True,
            status="measured",
            source="max TEK_MEM rss_kb (/proc/self/status VmRSS at markers)",
            phase=rss_marker.get("phase"),
            provenance=_marker_ref(rss_marker),
            details={
                "marker_rss_kb": int(num(rss_marker.get("rss_kb"), 0)),
                "sampling_scope": "process marker only; excludes compiler/child processes and cgroup total",
            },
        )
    else:
        fields["peak_rss_kb"] = _taxonomy_entry(
            "peak_rss_kb",
            None,
            available=False,
            status="unavailable",
            source="TEK_MEM rss_kb not available",
            phase=None,
            provenance={},
            reason="no TEK_MEM marker reported a positive rss_kb",
        )

    pss_marker = _max_accounting_marker(accounting, "pss_kb", positive=True)
    if pss_marker is not None:
        fields["peak_pss_kb"] = _taxonomy_entry(
            "peak_pss_kb",
            int(num(pss_marker.get("pss_kb"), 0)),
            available=True,
            status="measured",
            source="max TEK_MEM pss_kb (/proc/self/smaps_rollup Pss at markers)",
            phase=pss_marker.get("phase"),
            provenance=_marker_ref(pss_marker),
            details={
                "marker_pss_kb": int(num(pss_marker.get("pss_kb"), 0)),
                "pss_anon_kb": int(num(pss_marker.get("pss_anon_kb"), 0)) if "pss_anon_kb" in pss_marker else None,
                "pss_file_kb": int(num(pss_marker.get("pss_file_kb"), 0)) if "pss_file_kb" in pss_marker else None,
            },
        )
    else:
        fields["peak_pss_kb"] = _taxonomy_entry(
            "peak_pss_kb",
            None,
            available=False,
            status="unavailable",
            source="TEK_MEM pss_kb not available",
            phase=None,
            provenance={},
            reason="no TEK_MEM marker reported a positive pss_kb (smaps_rollup may be unavailable)",
        )

    cg_val = ba.get("cgroup_peak_bytes")
    rss_summary = ba.get("rss_log_summary") if isinstance(ba.get("rss_log_summary"), dict) else {}
    cap_summary = ba.get("cgroup_cap") if isinstance(ba.get("cgroup_cap"), dict) else {}
    if isinstance(cg_val, (int, float)) and not isinstance(cg_val, bool):
        fields["cgroup_memory_peak_bytes"] = _taxonomy_entry(
            "cgroup_memory_peak_bytes",
            int(cg_val),
            available=True,
            status="measured",
            source="cgroup memory.peak / rss_summary.max_peak_bytes",
            phase="whole_run_cgroup_high_water",
            provenance={
                "rss_log_path": rss_summary.get("input") or rss_summary.get("path"),
                "rss_log_sha256": rss_summary.get("sha256"),
                "rss_samples": rss_summary.get("n_samples"),
                "cgroup_cap_source": cap_summary.get("source"),
                "cgroup_cap_line": cap_summary.get("line"),
            },
            details={
                "rss_summary_max_peak_bytes": rss_summary.get("max_peak_bytes"),
                "rss_summary_max_current_bytes": rss_summary.get("max_bytes"),
                "cap_memory_peak_bytes": cap_summary.get("memory.peak_bytes"),
                "cap_memory_max_bytes": cap_summary.get("memory.max"),
                "cap_decision": cap_summary.get("decision"),
                "includes_page_cache": True,
                "includes_compile_stage": True,
            },
        )
    else:
        fields["cgroup_memory_peak_bytes"] = _taxonomy_entry(
            "cgroup_memory_peak_bytes",
            None,
            available=False,
            status="unavailable",
            source="cgroup memory.peak / rss summary not available",
            phase="whole_run_cgroup_high_water",
            provenance={},
            reason="no cgroup memory.peak_bytes or rss_summary.max_peak_bytes recorded",
        )

    stage_info = runtime_stage_attribution_info(doc, analysis)
    if stage_info["available"]:
        fields["runtime_stage_cgroup_peak_bytes"] = _taxonomy_entry(
            "runtime_stage_cgroup_peak_bytes",
            int(stage_info["value"]),
            available=True,
            status="measured",
            source="max sampled cgroup memory.current after capture/sealed.exe link boundary (rss_stage_attribution.runtime_stage_max_current_bytes)",
            phase="runtime_stage_after_compile_boundary",
            provenance=stage_info["provenance"],
            details={
                "metric": stage_info["metric"],
                "source_field": stage_info["source_field"],
                "excludes_compile_stage": True,
                "sampled_interval_note": stage_info["caveats"][0],
                "not_whole_run_peak": True,
            },
        )
    else:
        fields["runtime_stage_cgroup_peak_bytes"] = _taxonomy_entry(
            "runtime_stage_cgroup_peak_bytes",
            None,
            available=False,
            status="unavailable",
            source="parsed.rss_stage_attribution.runtime_stage_max_current_bytes not available",
            phase="runtime_stage_after_compile_boundary",
            provenance=stage_info["provenance"],
            reason="; ".join(stage_info["reasons"])
            or "runtime-stage cgroup attribution unavailable",
        )

    quick_live = ba.get("peak_live_bytes_quick")
    full_live = ba.get("peak_live_bytes_full_gc")
    effective_live = ba.get("peak_live_bytes")
    has_live = any(
        ("gc_live_bytes" in r or "gc_full_live_bytes" in r) for r in accounting
    )
    if has_live and effective_live is not None:
        preferred = "full_gc" if (
            isinstance(full_live, (int, float)) and not isinstance(full_live, bool) and full_live >= 0
        ) else "quick_gc"
        ref = ba.get("peak_full_gc_marker") if preferred == "full_gc" else ba.get("peak_live_marker")
        if isinstance(ref, dict):
            label = str(ref.get("label", ""))
            ref = {
                "seq": int(num(ref.get("seq"), 0)),
                "label": label,
                "phase": classify_phase(label),
            }
        fields["live_ocaml_heap_bytes"] = _taxonomy_entry(
            "live_ocaml_heap_bytes",
            int(num(effective_live, 0)),
            available=True,
            status="measured",
            source="max TEK_MEM full-GC live heap (Gc.stat live_words) preferred, else quick_stat live_words",
            phase=ref.get("phase") if isinstance(ref, dict) else None,
            provenance=ref if isinstance(ref, dict) else {},
            details={
                "preferred_live_source": preferred,
                "peak_live_bytes_quick": int(num(quick_live, 0)) if isinstance(quick_live, (int, float)) else None,
                "peak_live_bytes_full_gc": int(full_live) if isinstance(full_live, (int, float)) and full_live >= 0 else None,
                "gc_reclaim_is_not_os_return": "a full-GC live drop is GC reclaim; RSS/cgroup/OS return is tracked separately",
            },
        )
    else:
        fields["live_ocaml_heap_bytes"] = _taxonomy_entry(
            "live_ocaml_heap_bytes",
            None,
            available=False,
            status="unavailable",
            source="TEK_MEM live heap not available",
            phase=None,
            provenance={},
            reason="no TEK_MEM marker reported gc live heap",
        )

    reserved_marker = _max_accounting_marker(accounting, "gc_heap_bytes", positive=True)
    if reserved_marker is not None:
        top_words = None
        if "gc_top_heap_words" in reserved_marker and num(reserved_marker.get("gc_top_heap_words"), None) is not None:
            top_words = num(reserved_marker.get("gc_top_heap_words"), None)
        fields["reserved_ocaml_heap_bytes"] = _taxonomy_entry(
            "reserved_ocaml_heap_bytes",
            int(num(reserved_marker.get("gc_heap_bytes"), 0)),
            available=True,
            status="measured",
            source="max TEK_MEM gc_heap_bytes (Gc.quick_stat().heap_words * word bytes)",
            phase=reserved_marker.get("phase"),
            provenance=_marker_ref(reserved_marker),
            details={
                "gc_top_heap_bytes_at_marker": int(top_words * 8) if top_words is not None else None,
                "gc_free_words_at_marker": (
                    int(num(reserved_marker.get("gc_free_words"), 0))
                    if "gc_free_words" in reserved_marker else None
                ),
                "note": "reserved major-heap capacity including free/fragmented words; separate from live heap and OS RSS/PSS",
            },
        )
    else:
        fields["reserved_ocaml_heap_bytes"] = _taxonomy_entry(
            "reserved_ocaml_heap_bytes",
            None,
            available=False,
            status="unavailable",
            source="TEK_MEM gc_heap_bytes not available",
            phase=None,
            provenance={},
            reason="no TEK_MEM marker reported gc_heap_bytes/heap_words",
        )

    has_alloc = any("gc_alloc_bytes" in r for r in accounting)
    if has_alloc:
        alloc_val = int(num(ba.get("allocated_in_run_bytes"), 0))
        first_rec = accounting[0] if accounting else None
        last_rec = accounting[-1] if accounting else None
        fields["cumulative_allocations_bytes"] = _taxonomy_entry(
            "cumulative_allocations_bytes",
            alloc_val,
            available=True,
            status="measured",
            source="last-first marker gc_alloc_bytes delta (cumulative GC allocation counter)",
            phase="span_first_to_last_marker",
            provenance={
                "first_marker": _marker_ref(first_rec),
                "last_marker": _marker_ref(last_rec),
            },
            details={
                "cumulative_alloc_bytes_start": int(num(ba.get("cumulative_alloc_bytes_start"), 0)),
                "cumulative_alloc_bytes_end": int(num(ba.get("cumulative_alloc_bytes_end"), 0)),
                "scope": "marker-span delta; includes transient garbage; not live heap or OS memory",
            },
        )
    else:
        fields["cumulative_allocations_bytes"] = _taxonomy_entry(
            "cumulative_allocations_bytes",
            None,
            available=False,
            status="unavailable",
            source="TEK_MEM gc_alloc_bytes not available",
            phase="span_first_to_last_marker",
            provenance={},
            reason="no TEK_MEM marker reported gc_alloc_bytes",
        )

    pf, pf_loc = _post_failure_record(meta, parsed)

    def pf_int(*keys):
        if not isinstance(pf, dict):
            return None, None
        for key in keys:
            if key in pf and pf.get(key) is not None:
                return int(num(pf.get(key), 0)), key
        return None, None

    pf_live, pf_live_key = pf_int(
        "live_heap_bytes", "live_heap_after_full_gc_bytes",
        "live_heap_quick_bytes", "post_failure_live_heap_bytes",
    )
    pf_reserved, pf_reserved_key = pf_int("reserved_heap_bytes", "heap_bytes")
    if pf_live is not None and pf_live >= 0:
        fields["post_failure_live_heap_bytes"] = _taxonomy_entry(
            "post_failure_live_heap_bytes",
            pf_live,
            available=True,
            status="measured",
            source=f"{pf_loc}.{pf_live_key} (dedicated post-failure probe)",
            phase=(pf.get("phase") if isinstance(pf, dict) and pf.get("phase") else "post_failure"),
            provenance={
                "record_location": pf_loc,
                "field": pf_live_key,
                "probe_source": pf.get("source") if isinstance(pf, dict) else None,
                "provenance": pf.get("provenance") if isinstance(pf, dict) else None,
            },
            details={
                "reserved_heap_bytes": pf_reserved,
                "reserved_heap_field": pf_reserved_key,
                "note": "GC live-heap measurement after failure; OS RSS return is post_failure_rss_kb when separately measured",
            },
        )
    else:
        reason = (
            f"{pf_loc} present but has no live-heap field"
            if isinstance(pf, dict)
            else "standard TEK_MEM marker stream does not emit a post-failure probe; no structured post_failure record present"
        )
        fields["post_failure_live_heap_bytes"] = _taxonomy_entry(
            "post_failure_live_heap_bytes",
            None,
            available=False,
            status="unavailable",
            source="no structured post_failure record in measurement",
            phase="post_failure",
            provenance={"record_location": pf_loc} if pf_loc else {},
            reason=reason,
        )

    pf_rss, pf_rss_key = pf_int("rss_kb", "post_failure_rss_kb")
    if pf_rss is not None and pf_rss > 0:
        fields["post_failure_rss_kb"] = _taxonomy_entry(
            "post_failure_rss_kb",
            pf_rss,
            available=True,
            status="measured",
            source=f"{pf_loc}.{pf_rss_key} (dedicated post-failure probe)",
            phase=(pf.get("phase") if isinstance(pf, dict) and pf.get("phase") else "post_failure"),
            provenance={
                "record_location": pf_loc,
                "field": pf_rss_key,
                "probe_source": pf.get("source") if isinstance(pf, dict) else None,
                "provenance": pf.get("provenance") if isinstance(pf, dict) else None,
            },
            details={
                "note": "process RSS after failure; separate from GC live-heap reclaim and from cgroup high-water",
            },
        )
    else:
        fields["post_failure_rss_kb"] = _taxonomy_entry(
            "post_failure_rss_kb",
            None,
            available=False,
            status="unavailable",
            source="no structured post_failure RSS record in measurement",
            phase="post_failure",
            provenance={"record_location": pf_loc} if pf_loc else {},
            reason="no post-failure RSS reading in this measurement record (the standard marker stream and failed_proof_heap_probe do not read /proc/self/status RSS)",
        )

    node_markers = [r for r in accounting if num(r.get("unique_nodes"), 0) > 0]
    if node_markers:
        best = max(
            node_markers,
            key=lambda r: (
                num(r.get("unique_nodes"), 0),
                num(r.get("unique_node_bytes"), 0),
                int(num(r.get("seq"), 0)),
            ),
        )
        unique = int(num(best.get("unique_nodes"), 0))
        total = int(num(best.get("total_nodes"), 0))
        fields["mathematical_node_count"] = _taxonomy_entry(
            "mathematical_node_count",
            {
                "unique_nodes": unique,
                "total_nodes": total,
                "sharing_ratio": best.get("sharing_ratio"),
                "byte_sharing_ratio": best.get("byte_sharing_ratio"),
            },
            available=True,
            status="measured",
            source="TEK_MEM term-DAG walk at peak unique_nodes marker",
            phase=best.get("phase"),
            provenance=_marker_ref(best),
            details={
                "max_sharing_ratio_across_markers": max(
                    (num(r.get("sharing_ratio"), 0) for r in accounting if "sharing_ratio" in r),
                    default=None,
                ),
                "max_total_nodes_across_markers": max(
                    (int(num(r.get("total_nodes"), 0)) for r in accounting), default=0
                ),
                "not_inferred_from_rss": True,
            },
        )
    else:
        fields["mathematical_node_count"] = _taxonomy_entry(
            "mathematical_node_count",
            None,
            available=False,
            status="unavailable",
            source="TEK_MEM term-DAG walk not available",
            phase=None,
            provenance={},
            reason="no TEK_MEM marker reported positive unique_nodes (term-DAG walk unavailable or roots empty)",
        )

    entry = {
        "workload": analysis.get("workload"),
        "task": analysis.get("task"),
        "source": source_path or analysis.get("source"),
        "compile_memory_policy": compile_memory_policy_info(meta),
        "instrumentation_signature": (
            analysis.get("instrumentation_signature") or instrumentation_signature(meta)
        ),
        "fields": fields,
    }
    problems = validate_taxonomy_workload(entry)
    entry["validation"] = {"ok": not problems, "problems": problems}
    return entry


def validate_taxonomy_workload(entry: dict) -> list[str]:
    problems: list[str] = []
    if not isinstance(entry, dict):
        return ["taxonomy workload entry is not an object"]
    fields = entry.get("fields")
    if not isinstance(fields, dict):
        return ["taxonomy workload entry missing fields object"]
    for name in TAXONOMY_FIELD_ORDER:
        spec = TAXONOMY_FIELDS[name]
        f = fields.get(name)
        if not isinstance(f, dict):
            problems.append(f"missing taxonomy field {name}")
            continue
        if f.get("field") != name:
            problems.append(f"{name}: field name mismatch {f.get('field')!r}")
        if f.get("unit") != spec["unit"]:
            problems.append(f"{name}: unit {f.get('unit')!r} != {spec['unit']!r}")
        if not isinstance(f.get("source_kind"), str) or not f.get("source_kind"):
            problems.append(f"{name}: missing source_kind")
        if not isinstance(f.get("comparable_across_runs"), bool):
            problems.append(f"{name}: comparable_across_runs must be bool")
        if not isinstance(f.get("available"), bool):
            problems.append(f"{name}: available must be bool")
        status = f.get("status")
        if status not in ("measured", "unavailable"):
            problems.append(f"{name}: invalid status {status!r}")
        if f.get("available"):
            if status != "measured":
                problems.append(f"{name}: available field must have status=measured")
            if f.get("value") is None:
                problems.append(f"{name}: available field has null value")
            if name == "mathematical_node_count":
                if not isinstance(f.get("value"), dict):
                    problems.append(f"{name}: value must be an object")
                else:
                    for sub in ("unique_nodes", "total_nodes", "sharing_ratio"):
                        if sub not in f["value"]:
                            problems.append(f"{name}: value missing {sub}")
        else:
            if status != "unavailable":
                problems.append(f"{name}: unavailable field must have status=unavailable")
            if f.get("value") is not None:
                problems.append(f"{name}: unavailable field has non-null value")
            if not isinstance(f.get("reason"), str) or not f.get("reason"):
                problems.append(f"{name}: unavailable field missing reason")
    for name in sorted(set(fields) - set(TAXONOMY_FIELD_ORDER)):
        problems.append(f"unexpected taxonomy field {name}")
    return problems


def summarize_failure_probe(path: Path, root: Path) -> dict:
    if not path.is_file():
        raise ValueError(f"failure probe evidence not found: {path}")
    cases = []
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        m = re.match(r"^(?:#\s*)?CASE\s+(.*)$", line.strip())
        if not m:
            continue
        rec: dict = {}
        tag = None
        for tok in m.group(1).split():
            if "=" not in tok:
                if tag is None:
                    tag = tok
                continue
            k, v = tok.split("=", 1)
            if re.fullmatch(r"-?[0-9]+", v):
                rec[k] = int(v)
            else:
                try:
                    rec[k] = float(v)
                except ValueError:
                    rec[k] = v
        if tag is not None:
            rec["tag"] = tag
        if "outcome" not in rec:
            continue
        derived = {}
        for k, v in rec.items():
            if k.endswith("_gb") and isinstance(v, (int, float)):
                derived[k[:-3] + "_gb_bytes_approx"] = int(round(float(v) * (1024 ** 3)))
        cases.append({"raw": rec, "derived_bytes_approx": derived})
    return {
        "schema": "tekmerion.failure-probe-summary/v1",
        "path": rel_or_str(path, root),
        "sha256": sha256_file(path),
        "bytes": path.stat().st_size,
        "cases": cases,
        "parser_note": (
            "CASE lines parsed read-only from the existing failure probe receipt; "
            "*_gb values are printed by the probe to 3 decimals and bytes are approximate "
            "(GiB * 1073741824). The probe records OCaml heap/live words but not "
            "post-failure RSS, so post_failure_rss_kb is unavailable there."
        ),
    }


def build_taxonomy_report(
    measurements: list[Path],
    root: Path,
    failure_probe: Path | None = None,
) -> dict:
    inputs = []
    workloads = []
    for path in sorted((Path(p) for p in measurements), key=lambda p: str(p.resolve())):
        loaded = load_measurement(path, root)
        analysis = analyze_measurement(loaded["document"], loaded["path"])
        tax = extract_measurement_taxonomy(loaded["document"], analysis, loaded["path"])
        tax["measurement"] = {
            "path": loaded["path"],
            "sha256": loaded["sha256"],
            "bytes": loaded["bytes"],
            "role": "raw_measurement",
        }
        inputs.append({
            "path": loaded["path"],
            "sha256": loaded["sha256"],
            "bytes": loaded["bytes"],
            "role": "raw_measurement",
        })
        workloads.append(tax)
    auxiliary = None
    if failure_probe is not None:
        fp = Path(failure_probe)
        if not fp.is_absolute():
            fp = root / fp
        auxiliary = summarize_failure_probe(fp, root)
    return {
        "schema": TAXONOMY_SCHEMA,
        "generated_by": GENERATED_BY,
        "task": TASK,
        "principles": TAXONOMY_PRINCIPLES,
        "definitions": TAXONOMY_FIELDS,
        "workloads": workloads,
        "auxiliary_failure_probe": auxiliary,
        "provenance": {
            "inputs": inputs,
            "protected_paths_read": False,
            "answer_text_read": False,
            "proof_consultations_log": "research/axis-a/proof-consultations.jsonl",
        },
        "limits": [
            "Taxonomy values are extracted from aggregate measurement JSON only; answer text and protected proof paths are never read.",
            "Unavailable fields are honest nulls with explicit reasons and are not inferred from RSS/cgroup/heap numbers.",
            "Post-failure live heap and RSS require a dedicated failure probe record; normal TEK_MEM marker streams do not emit one.",
            "Matched performance claims require the same workload, instrumentation signature (including compile-memory policy) and valuation methodology.",
        ],
    }


def validate_taxonomy_report(doc: dict) -> list[str]:
    problems: list[str] = []
    if not isinstance(doc, dict):
        return ["taxonomy report is not an object"]
    for key in (
        "schema", "generated_by", "task", "principles", "definitions",
        "workloads", "provenance", "limits",
    ):
        if key not in doc:
            problems.append(f"missing key: {key}")
    if doc.get("schema") != TAXONOMY_SCHEMA:
        problems.append("wrong schema")
    if doc.get("generated_by") != GENERATED_BY:
        problems.append("wrong generated_by")
    defs = doc.get("definitions")
    if not isinstance(defs, dict):
        problems.append("definitions must be an object")
    else:
        for name in TAXONOMY_FIELD_ORDER:
            spec = TAXONOMY_FIELDS[name]
            d = defs.get(name)
            if not isinstance(d, dict):
                problems.append(f"definitions missing {name}")
                continue
            for key in ("unit", "definition", "semantics", "source_kind", "comparable_across_runs"):
                if key not in d:
                    problems.append(f"definition {name} missing {key}")
            if d.get("unit") != spec["unit"]:
                problems.append(f"definition {name} unit mismatch")
    wls = doc.get("workloads")
    if not isinstance(wls, list) or not wls:
        problems.append("workloads must be a non-empty list")
        return problems
    for i, w in enumerate(wls):
        for p in validate_taxonomy_workload(w):
            problems.append(f"workload {i}: {p}")
    prov = doc.get("provenance")
    if isinstance(prov, dict):
        if prov.get("protected_paths_read") is not False:
            problems.append("provenance.protected_paths_read must be false")
        if prov.get("answer_text_read") is not False:
            problems.append("provenance.answer_text_read must be false")
    return problems


def taxonomy_comparability(baseline_tax: dict, candidate_tax: dict) -> dict:
    fields = {}
    for name in TAXONOMY_FIELD_ORDER:
        bf = baseline_tax.get("fields", {}).get(name, {}) if isinstance(baseline_tax, dict) else {}
        cf = candidate_tax.get("fields", {}).get(name, {}) if isinstance(candidate_tax, dict) else {}
        b_avail = bool(bf.get("available"))
        c_avail = bool(cf.get("available"))
        fields[name] = {
            "baseline_status": bf.get("status"),
            "candidate_status": cf.get("status"),
            "baseline_available": b_avail,
            "candidate_available": c_avail,
            "both_measured": b_avail and c_avail,
            "both_unavailable": (not b_avail) and (not c_avail),
            "baseline_value": bf.get("value") if b_avail else None,
            "candidate_value": cf.get("value") if c_avail else None,
            "unit": TAXONOMY_FIELDS[name]["unit"],
            "comparable_across_runs": TAXONOMY_FIELDS[name]["comparable_across_runs"],
        }
    problems: list[str] = []
    for label, tax in (("baseline", baseline_tax), ("candidate", candidate_tax)):
        for p in validate_taxonomy_workload(tax):
            problems.append(f"{label}: {p}")
    return {
        "schema": TAXONOMY_SCHEMA,
        "schema_problems": problems,
        "schema_ok": not problems,
        "fields": fields,
        "both_unavailable_fields": [n for n in TAXONOMY_FIELD_ORDER if fields[n]["both_unavailable"]],
        "measured_in_both_fields": [n for n in TAXONOMY_FIELD_ORDER if fields[n]["both_measured"]],
        "baseline_only_measured_fields": [
            n for n in TAXONOMY_FIELD_ORDER
            if fields[n]["baseline_available"] and not fields[n]["candidate_available"]
        ],
        "candidate_only_measured_fields": [
            n for n in TAXONOMY_FIELD_ORDER
            if fields[n]["candidate_available"] and not fields[n]["baseline_available"]
        ],
        "note": (
            "Fields unavailable in both are honest nulls, not matched measurements; "
            "they do not silently contribute a gate value."
        ),
    }


def load_measurement(path: Path, root: Path) -> dict:
    data = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(data, dict):
        raise ValueError(f"measurement is not a JSON object: {path}")
    return {
        "path": rel_or_str(path, root),
        "sha256": sha256_file(path),
        "bytes": path.stat().st_size,
        "document": data,
    }


def lifecycle_reference(root: Path, path: Path | None) -> dict:
    if path is None:
        default = root / DEFAULT_LIFECYCLE_RECEIPT
        path = default if default.is_file() else None
    elif not Path(path).is_absolute():
        path = root / Path(path)
    if path is None or not Path(path).is_file():
        return {"present": False, "expected_path": DEFAULT_LIFECYCLE_RECEIPT}
    p = Path(path)
    try:
        doc = json.loads(p.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        doc = {}
    return {
        "present": True,
        "path": rel_or_str(p, root),
        "sha256": sha256_file(p),
        "bytes": p.stat().st_size,
        "schema": doc.get("schema") if isinstance(doc, dict) else None,
        "task": doc.get("task") if isinstance(doc, dict) else None,
        "integration": {
            "pattern": "deterministic build/validate/check mirroring tools/lifecycle_perf_receipt.py",
            "measurement_transport": "tools/rss_sampler.py summarize + TEK_MEM/TEK_OBJ probe lines",
            "gate_adjudication": "tools/memory_ledger.py gate/adjudicate recompute from raw measurements",
            "modified_existing_receipt": False,
        },
    }


def build_ledger(
    measurements: list[Path],
    root: Path,
    lifecycle_receipt: Path | None = None,
) -> dict:
    inputs = []
    workloads = []
    measurements = sorted((Path(p) for p in measurements), key=lambda p: str(p.resolve()))
    for path in measurements:
        loaded = load_measurement(Path(path), root)
        inputs.append({
            "path": loaded["path"],
            "sha256": loaded["sha256"],
            "bytes": loaded["bytes"],
            "role": "raw_measurement",
        })
        wl = analyze_measurement(loaded["document"], loaded["path"])
        workloads.append(wl)

    # Deterministic ordering of workloads: by (task, workload, source).
    workloads.sort(key=lambda w: (str(w.get("task")), str(w.get("workload")), str(w.get("source"))))

    # Matched-workload grouping and scaling hooks.
    scaling_groups: dict[str, dict] = {}
    for w in workloads:
        meta_key = (
            w.get("task"), w.get("arch"), w.get("op"),
            w["scaling_hooks"].get("limb_width"),
            w["scaling_hooks"].get("instruction_count"),
        )
        key = json.dumps(meta_key, sort_keys=True, default=str)
        grp = scaling_groups.setdefault(key, {
            "group_key": {
                "task": w.get("task"),
                "arch": w.get("arch"),
                "op": w.get("op"),
                "limb_width": w["scaling_hooks"].get("limb_width"),
                "instruction_count": w["scaling_hooks"].get("instruction_count"),
            },
            "runs": [],
            "matched_instrumentation": True,
        })
        signature = w.get("instrumentation_signature") or instrumentation_signature(
            {"options": w.get("options", {})}
        )
        grp["runs"].append({
            "workload": w.get("workload"),
            "source": w.get("source"),
            "instrumentation_signature": signature,
            "peak_live_bytes": w["scaling_hooks"].get("peak_live_bytes"),
            "peak_rss_kb": w["scaling_hooks"].get("peak_rss_kb"),
            "peak_cgroup_bytes": w["scaling_hooks"].get("peak_cgroup_bytes"),
            "peak_unique_nodes": w["scaling_hooks"].get("peak_unique_nodes"),
            "peak_total_nodes": w["scaling_hooks"].get("peak_total_nodes"),
            "peak_sharing_ratio": w["scaling_hooks"].get("peak_sharing_ratio"),
            "allocated_in_run_bytes": w["bytes_accounting"].get("allocated_in_run_bytes"),
        })
    scaling_groups_list = sorted(scaling_groups.values(), key=lambda g: json.dumps(g["group_key"], sort_keys=True, default=str))
    for grp in scaling_groups_list:
        # runs are matched as a workload only if their instrumentation signature
        # is the same (a skipped/traced run is not an equivalent baseline).
        sigs = {json.dumps(r["instrumentation_signature"], sort_keys=True) for r in grp["runs"]}
        grp["matched_instrumentation"] = len(sigs) == 1
        grp["comparable"] = len(grp["runs"]) > 1 and grp["matched_instrumentation"]

    # Integration and provenance.
    measurement_inputs = [i for i in inputs]
    doc = {
        "schema": SCHEMA,
        "generated_by": GENERATED_BY,
        "task": TASK,
        "phase_order": PHASE_ORDER,
        "phase_definitions": PHASE_DEFINITIONS,
        "definitions": {
            "unique_nodes": "Unique term nodes reachable from the measured roots (physical DAG nodes).",
            "total_nodes": "Tree expansion node count without sharing (each occurrence counted).",
            "shared_bytes": "Sum of block words * word size over unique term nodes.",
            "tree_bytes": "Tree expansion bytes without sharing (unique node block words counted per occurrence).",
            "sharing_ratio": "total_nodes / unique_nodes.",
            "byte_sharing_ratio": "tree_bytes / shared_bytes.",
            "representation_amplification": "memory_after / memory_before at a boundary (GC live bytes).",
            "live_state_amplification": "phase end live bytes / phase start live bytes.",
            "allocation_amplification": "allocated bytes / peak live or peak unique term bytes (see ratios).",
            "non_root_retained_live_bytes_peak": (
                "max(gc_live_bytes - unique_node_bytes) over markers; includes HOL kernel/loaded "
                "library state, proof/validation state and retained terms not in the measured roots. "
                "It is an upper-bound retention hook, not a claim that all of it is unnecessary."
            ),
            "object_retention": (
                "Inferred for tracked top-N object probe records: retained_at_end means the same "
                "(role, idx, structural hash) object was emitted at the final marker; "
                "reclaimed_before_end means its last emission preceded the final marker. "
                "This is not a kernel reference-count or heap-liveness proof."
            ),
        },
        "provenance": {
            "inputs": measurement_inputs,
            "lifecycle_perf_receipt": lifecycle_reference(root, lifecycle_receipt),
            "tools": {
                "memory_ledger": "tools/memory_ledger.py",
                "diagnosis_harness": "tools/tomont_memory_diagnosis.py",
                "ocaml_probe": "tools/tomont_memory_probe.ml",
                "rss_sampler": "tools/rss_sampler.py",
                "cap_rss": "tools/cap_rss.sh",
                "mem_policy": "tools/mem_policy.py",
            },
            "protected_paths_read": False,
            "answer_text_read": False,
            "proof_consultations_log": "research/axis-a/proof-consultations.jsonl",
        },
        "workloads": workloads,
        "matched_workloads": scaling_groups_list,
        "scaling_hooks": {
            "dimensions": ["limb_width", "instruction_count", "max_relationships", "marker_count"],
            "metrics": [
                "peak_live_bytes", "peak_rss_kb", "peak_cgroup_bytes",
                "allocated_in_run_bytes", "peak_unique_nodes", "peak_total_nodes",
                "peak_sharing_ratio", "peak_live_bytes_per_instruction",
                "peak_live_bytes_per_limb", "peak_live_bytes_per_relationship",
            ],
            "groups": scaling_groups_list,
        },
        "gates": build_default_gates(workloads),
        "limits": [
            "Term statistics cover roots presented to the probe (goal, assumption conclusions, hypotheses); "
            "loaded HOL Light kernel/library state is represented only through GC/RSS/cgroup metrics.",
            "Term block size is estimated as 1 + Obj.size(Obj.repr term) words and excludes type nodes, "
            "theorem/validation closures and OCaml runtime headers beyond the term block.",
            "Cumulative allocated bytes are GC counters since process start; deltas after the first marker isolate the run.",
            "Cgroup memory.current includes page cache charged to the cgroup and is not identical to process RSS.",
            "Cumulative GC time is not exposed by the OCaml Gc API; GC counts/word counters, process CPU time and "
            "explicit full-GC timing are reported instead.",
            "Rust allocation profiling (e.g. DHAT/heaptrack) is not installed; emitter peak RSS via wait4 and "
            "emitted/phase-answer byte ratios are reported, with the exact profiler blocker recorded.",
            "No matched equivalent baseline exists among the Stage-0 runs; scaling hooks and gate machinery are "
            "provided for future matched workloads, and cross-workload comparisons are labelled not comparable.",
        ],
    }
    return doc


def build_default_gates(workloads: list[dict]) -> dict:
    """Deterministic default gate definitions with honest not-applicable status."""
    gates = []
    for w in workloads:
        wl_name = str(w.get("workload") or w.get("task"))
        ba = w.get("bytes_accounting", {})
        sh = w.get("scaling_hooks", {})
        gates.append({
            "gate_id": f"peak_live:{wl_name}",
            "metric": "peak_live_bytes",
            "current": ba.get("peak_live_bytes"),
            "status": "baseline_recorded",
            "threshold": "candidate <= 1.10 * baseline (matched workload required)",
        })
        gates.append({
            "gate_id": f"peak_rss:{wl_name}",
            "metric": "peak_rss_kb",
            "current": ba.get("peak_rss_kb"),
            "status": "baseline_recorded",
            "threshold": "candidate <= 1.10 * baseline (matched workload required)",
        })
        gates.append({
            "gate_id": f"allocated:{wl_name}",
            "metric": "allocated_in_run_bytes",
            "current": ba.get("allocated_in_run_bytes"),
            "status": "baseline_recorded",
            "threshold": "candidate <= 1.10 * baseline (matched workload required)",
        })
        gates.append({
            "gate_id": f"sharing_ratio:{wl_name}",
            "metric": "peak_sharing_ratio",
            "current": sh.get("peak_sharing_ratio"),
            "status": "baseline_recorded",
            "threshold": "candidate >= 0.90 * baseline (matched workload required)",
        })
        gates.append({
            "gate_id": f"peak_cgroup:{wl_name}",
            "metric": "peak_cgroup_bytes",
            "current": ba.get("cgroup_peak_bytes"),
            "status": "baseline_recorded",
            "threshold": "candidate <= 1.10 * baseline (matched workload required)",
        })
    return {
        "schema": GATE_SCHEMA,
        "summary": {
            "gate_count": len(gates),
            "adjudicated_runs": 0,
            "note": "Default gates are baseline records; run `python3 tools/memory_ledger.py gate` on two matched measurements for an adjudicated regression verdict.",
        },
        "gates": gates,
    }


def gate_measurements(
    baseline_path: Path,
    candidate_path: Path,
    root: Path,
    *,
    peak_rss_factor: float = 1.10,
    peak_live_factor: float = 1.10,
    alloc_factor: float = 1.10,
    min_sharing_factor: float = 0.90,
    peak_cgroup_factor: float = 1.10,
    allow_cross_workload: bool = False,
    comparison_mode: str = "permanent_pin",
    gate_scope: str = "overall",
) -> dict:
    if comparison_mode not in ("permanent_pin", "matched_policy_pair"):
        raise ComparisonRefusalError(f"unknown comparison_mode {comparison_mode!r}")
    if gate_scope not in GATE_SCOPES:
        raise ComparisonRefusalError(f"unknown gate_scope {gate_scope!r}")
    baseline_doc = load_measurement(baseline_path, root)["document"]
    baseline = analyze_measurement(baseline_doc, rel_or_str(baseline_path, root))
    candidate_doc = load_measurement(candidate_path, root)["document"]
    candidate = analyze_measurement(candidate_doc, rel_or_str(candidate_path, root))
    baseline_meta = baseline_doc.get("meta", {}) if isinstance(baseline_doc, dict) else {}
    candidate_meta = candidate_doc.get("meta", {}) if isinstance(candidate_doc, dict) else {}
    policy_b_sig = compile_memory_policy_signature(baseline_meta)
    policy_c_sig = compile_memory_policy_signature(candidate_meta)
    policy_b = compile_memory_policy_info(baseline_meta)
    policy_c = compile_memory_policy_info(candidate_meta)

    pin_entry = pinned_baseline(candidate.get("workload"))
    if comparison_mode == "permanent_pin":
        pin_entry = verify_pinned_baseline(
            candidate.get("workload"),
            baseline_path,
            root,
            document=baseline_doc,
            analysis=baseline,
        )
    else:
        # Supplemental matched-policy comparison: never replaces the permanent
        # pin, but verify the pin itself still matches its receipt so the pin
        # module cannot drift silently.
        if pin_entry is not None:
            verify_pinned_baseline(
                candidate.get("workload"),
                pinned_baseline_path(pin_entry, root),
                root,
            )
        if policy_b_sig is None or policy_c_sig is None:
            raise ComparisonRefusalError(
                "matched_policy_pair requires both measurements to record an identical "
                f"compile_memory_policy; baseline={policy_b['interpretation']} "
                f"candidate={policy_c['interpretation']}"
            )
        if policy_b_sig != policy_c_sig:
            raise ComparisonRefusalError(
                "matched_policy_pair requires identical compile_memory_policy: "
                f"baseline={policy_b_sig} candidate={policy_c_sig}"
            )

    def compare_key(w):
        return (
            w.get("task"), w.get("arch"), w.get("op"),
            w["scaling_hooks"].get("limb_width"),
            w["scaling_hooks"].get("instruction_count"),
        )

    matched = compare_key(baseline) == compare_key(candidate)
    sig_b = baseline.get("instrumentation_signature") or instrumentation_signature(
        {"options": baseline.get("options", {})}
    )
    sig_c = candidate.get("instrumentation_signature") or instrumentation_signature(
        {"options": candidate.get("options", {})}
    )
    matched_instrumentation = sig_b == sig_c
    compile_policy_matched = sig_b.get("compile_memory_policy") == sig_c.get("compile_memory_policy")
    if policy_b["recorded"] and policy_c["recorded"]:
        compile_policy_classification = "matched" if compile_policy_matched else "mismatch"
    elif not policy_b["recorded"] and not policy_c["recorded"]:
        compile_policy_classification = "both_unrecorded_legacy_default_assumed"
    else:
        compile_policy_classification = "mismatch_recorded_vs_unrecorded"

    tax_b = extract_measurement_taxonomy(
        baseline_doc, baseline, rel_or_str(baseline_path, root)
    )
    tax_c = extract_measurement_taxonomy(
        candidate_doc, candidate, rel_or_str(candidate_path, root)
    )
    methodology = taxonomy_comparability(tax_b, tax_c)
    taxonomy_ok = bool(methodology.get("schema_ok"))
    stage_b = runtime_stage_attribution_info(baseline_doc, baseline)
    stage_c = runtime_stage_attribution_info(candidate_doc, candidate)
    stage_ok = stage_b["available"] and stage_c["available"]

    comparability_reasons: list[str] = []
    if not matched:
        comparability_reasons.append("workload_or_scaling_key_mismatch")
    if not matched_instrumentation:
        if not compile_policy_matched:
            comparability_reasons.append(
                "compile_memory_policy_mismatch: "
                f"baseline={policy_b['interpretation']} candidate={policy_c['interpretation']}"
            )
        if sig_b.get("probe_source_sha256") != sig_c.get("probe_source_sha256"):
            comparability_reasons.append("probe_source_mismatch")
        if sig_b.get("patch_profile") != sig_c.get("patch_profile"):
            comparability_reasons.append("patch_profile_mismatch")
        if sig_b.get("options") != sig_c.get("options"):
            comparability_reasons.append("instrumentation_options_mismatch")
    if not taxonomy_ok:
        comparability_reasons.append("taxonomy_schema_invalid")
    if gate_scope == "runtime_stage":
        if not stage_b["available"]:
            comparability_reasons.append(
                "runtime_stage_attribution_unavailable: baseline: "
                + ("; ".join(stage_b["reasons"]) or "unavailable")
            )
        if not stage_c["available"]:
            comparability_reasons.append(
                "runtime_stage_attribution_unavailable: candidate: "
                + ("; ".join(stage_c["reasons"]) or "unavailable")
            )
    base_comparable = matched and matched_instrumentation and taxonomy_ok
    comparable = (base_comparable or (allow_cross_workload and taxonomy_ok)) and (
        stage_ok if gate_scope == "runtime_stage" else True
    )
    if comparison_mode == "matched_policy_pair" and not base_comparable:
        raise ComparisonRefusalError(
            "matched_policy_pair requires matched workload, instrumentation and taxonomy; "
            + ("; ".join(comparability_reasons) or "not matched")
        )

    def metric_pair(name, bval, cval, direction, threshold_text):
        ok = None
        if bval is None or cval is None or bval == 0:
            status = "not_applicable_missing_metric"
        else:
            if direction == "le":
                ok = float(cval) <= float(bval) * (peak_rss_factor if name == "peak_rss_kb" else
                                                   peak_live_factor if name == "peak_live_bytes" else
                                                   alloc_factor if name == "allocated_in_run_bytes" else
                                                   peak_cgroup_factor)
            else:
                ok = float(cval) >= float(bval) * min_sharing_factor
            status = "pass" if ok else "fail"
        return {
            "metric": name,
            "baseline": bval,
            "candidate": cval,
            "direction": direction,
            "threshold": threshold_text,
            "status": status,
            "pass": ok,
        }

    if gate_scope == "runtime_stage":
        stage_b_val = stage_b["value"] if stage_b["available"] else None
        stage_c_val = stage_c["value"] if stage_c["available"] else None
        cgroup_metric = metric_pair(
            RUNTIME_STAGE_METRIC,
            stage_b_val,
            stage_c_val,
            "le",
            f"candidate <= {peak_cgroup_factor:.4f} * baseline (supplemental runtime-stage sampled cgroup; excludes harness compile stage)",
        )
        cgroup_metric["source_field"] = RUNTIME_STAGE_SOURCE_FIELD
        cgroup_metric["scope"] = "runtime_stage_sampled_max_current_after_build_boundary"
        cgroup_metric["baseline_available"] = stage_b["available"]
        cgroup_metric["candidate_available"] = stage_c["available"]
        cgroup_metric["baseline_status"] = stage_b["status"]
        cgroup_metric["candidate_status"] = stage_c["status"]
        if stage_b["available"] and stage_c["available"]:
            cgroup_metric["ratio"] = ratio(stage_c_val, stage_b_val)
        else:
            cgroup_metric["status"] = "not_comparable"
            cgroup_metric["pass"] = None
            cgroup_metric["reason"] = "; ".join(
                [f"baseline: {r}" for r in stage_b["reasons"]]
                + [f"candidate: {r}" for r in stage_c["reasons"]]
            ) or "runtime-stage cgroup attribution unavailable"
    else:
        cgroup_metric = metric_pair(
            "peak_cgroup_bytes",
            baseline["bytes_accounting"].get("cgroup_peak_bytes"),
            candidate["bytes_accounting"].get("cgroup_peak_bytes"),
            "le",
            f"candidate <= {peak_cgroup_factor:.4f} * baseline",
        )
        cgroup_metric["scope"] = "whole_capture_including_compile_stage"
        cgroup_metric["ratio"] = ratio(
            candidate["bytes_accounting"].get("cgroup_peak_bytes"),
            baseline["bytes_accounting"].get("cgroup_peak_bytes"),
        )
    metrics = [
        metric_pair(
            "peak_live_bytes",
            baseline["bytes_accounting"].get("peak_live_bytes"),
            candidate["bytes_accounting"].get("peak_live_bytes"),
            "le",
            f"candidate <= {peak_live_factor:.4f} * baseline",
        ),
        metric_pair(
            "peak_rss_kb",
            baseline["bytes_accounting"].get("peak_rss_kb"),
            candidate["bytes_accounting"].get("peak_rss_kb"),
            "le",
            f"candidate <= {peak_rss_factor:.4f} * baseline",
        ),
        metric_pair(
            "allocated_in_run_bytes",
            baseline["bytes_accounting"].get("allocated_in_run_bytes"),
            candidate["bytes_accounting"].get("allocated_in_run_bytes"),
            "le",
            f"candidate <= {alloc_factor:.4f} * baseline",
        ),
        cgroup_metric,
        metric_pair(
            "peak_sharing_ratio",
            baseline["scaling_hooks"].get("peak_sharing_ratio"),
            candidate["scaling_hooks"].get("peak_sharing_ratio"),
            "ge",
            f"candidate >= {min_sharing_factor:.4f} * baseline",
        ),
    ]
    if not comparable:
        for m in metrics:
            m["status"] = "not_comparable"
            m["pass"] = None
    overall = "not_comparable" if not comparable else ("pass" if all(m["pass"] for m in metrics) else "fail")
    reference_metrics = []
    if gate_scope == "runtime_stage":
        overall_b = baseline["bytes_accounting"].get("cgroup_peak_bytes")
        overall_c = candidate["bytes_accounting"].get("cgroup_peak_bytes")
        reference_metrics.append({
            "metric": "peak_cgroup_bytes",
            "baseline": overall_b,
            "candidate": overall_c,
            "ratio": ratio(overall_c, overall_b),
            "scope": "whole_capture_including_compile_stage",
            "status": "informational_excluded_from_runtime_stage_scope",
            "pass": None,
            "gating": False,
            "threshold": "not applied in runtime_stage scope; overall gate scope remains authoritative",
        })
    gate_scope_info = {
        "gate_scope": gate_scope,
        "supplemental": gate_scope == "runtime_stage",
        "cgroup_metric": RUNTIME_STAGE_METRIC if gate_scope == "runtime_stage" else "peak_cgroup_bytes",
        "cgroup_scope": (
            "runtime_stage_sampled_max_current_after_build_boundary_excluding_compile_stage"
            if gate_scope == "runtime_stage"
            else "whole_capture_including_compile_stage"
        ),
        "permanent_pin_scope": "overall",
        "decision_record": GATE_SCOPE_DECISION,
        "fail_closed_policy": "runtime-stage metric is not_comparable when stage attribution is missing, malformed, stale or inconsistent; never inferred",
    }
    pin_summary = {
        "workload": pin_entry["workload"],
        "path": pin_entry["path"],
        "sha256": pin_entry["sha256"],
        "source": pin_entry["source"],
        "expected_metrics": pin_entry["expected_metrics"],
    } if pin_entry is not None else None
    return {
        "schema": GATE_SCHEMA,
        "generated_by": GENERATED_BY,
        "task": TASK,
        "comparison_mode": comparison_mode,
        "gate_scope": gate_scope,
        "gate_scope_info": gate_scope_info,
        "inputs": {
            "baseline": {
                "path": rel_or_str(baseline_path, root),
                "sha256": sha256_file(baseline_path),
                "workload": baseline.get("workload"),
                "task": baseline.get("task"),
            },
            "candidate": {
                "path": rel_or_str(candidate_path, root),
                "sha256": sha256_file(candidate_path),
                "workload": candidate.get("workload"),
                "task": candidate.get("task"),
            },
        },
        "matched_workload": matched,
        "matched_instrumentation": matched_instrumentation,
        "comparable": comparable,
        "comparability_reasons": comparability_reasons,
        "allow_cross_workload": allow_cross_workload,
        "baseline_pin": pin_summary if comparison_mode == "permanent_pin" else None,
        "permanent_pin": pin_summary,
        "permanent_pin_verified": pin_entry is not None,
        "baseline_is_permanent_pin": bool(comparison_mode == "permanent_pin" and pin_entry is not None),
        "instrumentation": {
            "baseline": sig_b,
            "candidate": sig_c,
            "compile_memory_policy": {
                "baseline": policy_b,
                "candidate": policy_c,
                "matched": compile_policy_matched,
                "classification": compile_policy_classification,
            },
        },
        "taxonomy": methodology,
        "cgroup_stage_attribution": {
            "baseline": stage_b,
            "candidate": stage_c,
            "metric": RUNTIME_STAGE_METRIC,
            "source_field": RUNTIME_STAGE_SOURCE_FIELD,
            "fail_closed": True,
        },
        "thresholds": {
            "peak_rss_factor": peak_rss_factor,
            "peak_live_factor": peak_live_factor,
            "alloc_factor": alloc_factor,
            "min_sharing_factor": min_sharing_factor,
            "peak_cgroup_factor": peak_cgroup_factor,
        },
        "metrics": metrics,
        "reference_metrics": reference_metrics,
        "overall": overall,
        "adjudication": {
            "method": "recomputed from raw measurement files by tools/memory_ledger.py gate; no stored ledger trusted",
            "independent_of_ledger": True,
        },
    }


def validate_ledger(doc: dict) -> list[str]:
    problems = []
    if not isinstance(doc, dict):
        return ["ledger is not an object"]
    for key in ("schema", "generated_by", "task", "phase_order", "phase_definitions",
                "definitions", "provenance", "workloads", "matched_workloads",
                "scaling_hooks", "gates", "limits"):
        if key not in doc:
            problems.append(f"missing key: {key}")
    if doc.get("schema") != SCHEMA:
        problems.append("wrong schema")
    if doc.get("generated_by") != GENERATED_BY:
        problems.append("wrong generated_by")
    if doc.get("task") != TASK:
        problems.append("wrong task")
    wls = doc.get("workloads")
    if not isinstance(wls, list) or not wls:
        problems.append("workloads must be a non-empty list")
        return problems
    for idx, w in enumerate(wls):
        if not isinstance(w, dict):
            problems.append(f"workload {idx} is not an object")
            continue
        if "measurement_taxonomy" in w:
            for p in validate_taxonomy_workload(w["measurement_taxonomy"]):
                problems.append(f"workload {idx} taxonomy: {p}")
        for key in ("workload", "task", "bytes_accounting", "phase_accounting",
                    "hotspot", "amplification", "memory_per_relationship",
                    "object_ledger", "accounting", "scaling_hooks"):
            if key not in w:
                problems.append(f"workload {idx} missing {key}")
        acct = w.get("accounting", [])
        if acct:
            seqs = [int(a.get("seq", 0)) for a in acct]
            if seqs != sorted(seqs):
                problems.append(f"workload {idx} markers not sorted by seq")
            peak = max(int(a.get("gc_live_bytes", 0) or 0) for a in acct)
            recorded = w.get("bytes_accounting", {}).get("peak_live_bytes_quick")
            if recorded is not None and int(recorded) != peak:
                problems.append(f"workload {idx} peak_live_bytes_quick mismatch")
            full_vals = [int(a.get("gc_full_live_bytes", -1) or -1) for a in acct if int(a.get("gc_full_live_bytes", -1) or -1) >= 0]
            if full_vals:
                rec_full = w.get("bytes_accounting", {}).get("peak_live_bytes_full_gc")
                if rec_full is not None and int(rec_full) != max(full_vals):
                    problems.append(f"workload {idx} peak_live_bytes_full_gc mismatch")
        obj_ledger = w.get("object_ledger", {})
        if obj_ledger.get("tracked_object_count") != len(obj_ledger.get("objects", [])):
            problems.append(f"workload {idx} object count mismatch")
        for o in obj_ledger.get("objects", []):
            for key in ("object_id", "role", "creation_seq", "last_seen_seq", "retention"):
                if key not in o:
                    problems.append(f"workload {idx} object missing {key}")
                    break
    return problems


def render_markdown(doc: dict) -> str:
    lines = []
    lines.append("# Mathematical memory ledger (T11.123.2)")
    lines.append("")
    lines.append(f"- schema: `{doc['schema']}`")
    lines.append(f"- generated_by: `{doc['generated_by']}`")
    lines.append(f"- task: `{doc['task']}`")
    lines.append("- calibration: aggregate probe measurements only; no answer text, no protected proof paths")
    lines.append("")
    lines.append("## Inputs")
    lines.append("")
    lines.append("| path | sha256 | bytes | role |")
    lines.append("|---|---|---:|---|")
    for inp in doc.get("provenance", {}).get("inputs", []):
        lines.append(f"| `{inp['path']}` | `{inp['sha256']}` | {inp['bytes']} | {inp['role']} |")
    lpr = doc.get("provenance", {}).get("lifecycle_perf_receipt", {})
    lines.append("")
    lines.append("Lifecycle performance infrastructure: " + (
        f"`{lpr.get('path')}` schema={lpr.get('schema')} sha256=`{lpr.get('sha256')}` (read-only reference)"
        if lpr.get("present") else "not present"
    ))
    lines.append("")
    lines.append("## Workload peaks")
    lines.append("")
    lines.append("| workload | task | markers | peak live (MiB) | peak full-GC live (MiB) | peak RSS (MiB) | peak cgroup (MiB) | peak sharing | alloc (GiB) | hotspot |")
    lines.append("|---|---|---:|---:|---:|---:|---:|---:|---:|---|")
    for w in doc.get("workloads", []):
        ba = w["bytes_accounting"]
        sh = w["scaling_hooks"]
        def mib(v):
            return "-" if v is None else f"{v / (1024*1024):.3f}"
        lines.append(
            f"| {w.get('workload')} | `{w.get('task')}` | {w.get('marker_count')} | "
            f"{mib(ba.get('peak_live_bytes_quick'))} | {mib(ba.get('peak_live_bytes_full_gc'))} | "
            f"{mib((ba.get('peak_rss_kb') or 0) * 1024) if ba.get('peak_rss_kb') is not None else '-'} | "
            f"{mib(ba.get('cgroup_peak_bytes'))} | {sh.get('peak_sharing_ratio')} | "
            f"{(ba.get('allocated_in_run_bytes') or 0) / (1024**3):.3f} | "
            f"{w['hotspot']['mechanism']} |"
        )
    lines.append("")
    lines.append("## Phase accounting")
    for w in doc.get("workloads", []):
        lines.append("")
        lines.append(f"### {w.get('workload')} (`{w.get('task')}`)")
        lines.append("")
        lines.append("| phase | markers | wall delta (s) | alloc delta (MiB) | live start (MiB) | live end (MiB) | peak live (MiB) | peak full-GC live (MiB) | peak RSS (MiB) | peak cgroup (MiB) | max unique/total nodes | max sharing | amp live |")
        lines.append("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|")
        def m(v):
            return "-" if v is None else f"{v / (1024*1024):.3f}"
        for p in w.get("phase_accounting", []):
            lines.append(
                f"| {p['phase']} | {p['marker_count']} | {p['wall_delta_s']} | "
                f"{p['alloc_delta_bytes'] / (1024*1024):.3f} | "
                f"{m(p['start_live_bytes'])} | {m(p['end_live_bytes'])} | {m(p['peak_live_bytes'])} | "
                f"{m(p.get('peak_full_live_bytes'))} | {m((p.get('peak_rss_kb') or 0)*1024)} | "
                f"{m(p.get('peak_cgroup_current_bytes'))} | "
                f"{p.get('max_unique_nodes')}/{p.get('max_total_nodes')} | "
                f"{p.get('max_sharing_ratio')} | {p.get('live_state_amplification')} |"
            )
    lines.append("")
    lines.append("## Hotspot and mechanism")
    lines.append("")
    for w in doc.get("workloads", []):
        h = w["hotspot"]
        lines.append(f"### {w.get('workload')}")
        lines.append("")
        lines.append(f"- mechanism: **{h['mechanism']}**")
        lines.append(f"- detail: {h['detail']}")
        lines.append(f"- last marker: `{h.get('last_marker')}`")
        lines.append(f"- max live jump: `{h.get('max_live_jump_marker')}`")
        lines.append(f"- max full-GC live jump: `{h.get('max_full_live_jump_marker')}`")
        lines.append(f"- max allocation jump: `{h.get('max_alloc_jump_marker')}`")
        lines.append(f"- max sharing-ratio jump: `{h.get('max_sharing_jump_marker')}`")
        lines.append(f"- has force-atom prove marker: `{h.get('has_force_atom_prove_marker')}`")
        lines.append(f"- RSS max bytes: `{h.get('rss_max_bytes')}`; cgroup peak bytes: `{h.get('cgroup_peak_bytes')}`; oom_kill: `{h.get('cgroup_events_oom_kill')}`")
        lines.append(f"- post-last-marker growth bytes: `{h.get('post_last_marker_unmeasured_growth_bytes')}`; tail slope MiB/s: `{h.get('rss_tail_slope_mib_per_s')}`")
        lines.append(f"- trace tail labels: `{h.get('trace_tail_labels')}`")
        lines.append("")
    lines.append("## Object lifecycle summary")
    lines.append("")
    for w in doc.get("workloads", []):
        ol = w["object_ledger"]
        lines.append(f"### {w.get('workload')}")
        lines.append("")
        lines.append(f"- tracked objects: {ol['tracked_object_count']}; retained at end: {ol['retained_at_end_count']}; reclaimed before end: {ol['reclaimed_before_end_count']}")
        lines.append(f"- note: {ol['note']}")
        lines.append("")
        lines.append("| object_id | role | idx | creation seq | final-use seq | retained at end | peak unique bytes | peak tree bytes | peak depth | dependency edges |")
        lines.append("|---|---|---:|---:|---:|---|---:|---:|---:|---:|")
        for o in ol.get("top_by_peak_unique_bytes", []):
            lines.append(
                f"| `{o['object_id']}` | {o['role']} | {o['idx']} | {o['creation_seq']} | "
                f"{o['last_seen_seq']} | {o['retention']['retained_at_end']} | "
                f"{o['peak_unique_bytes']} | {o['peak_tree_bytes']} | {o['peak_depth']} | "
                f"{o['peak_dep_edges']} |"
            )
    lines.append("")
    lines.append("## Amplification and memory per relationship")
    lines.append("")
    for w in doc.get("workloads", []):
        amp = w["amplification"]
        mpr = w["memory_per_relationship"]
        lines.append(f"### {w.get('workload')}")
        lines.append("")
        lines.append(f"- allocation to peak live ratio: `{amp.get('allocation_to_peak_unique_ratio')}`")
        lines.append(f"- peak live to startup live ratio: `{amp.get('peak_live_to_startup_live_ratio')}`")
        lines.append(f"- peak unique term bytes: `{amp.get('peak_unique_bytes')}`; peak tree bytes: `{amp.get('peak_tree_bytes')}`")
        lines.append(f"- least sharing item: `{amp.get('least_sharing_ratio_at_high_depth')}`")
        lines.append(f"- peak relationship marker: `{mpr.get('peak_relationship_marker')}`")
        lines.append(f"- max assumption-term unique bytes: `{mpr.get('max_largest_asl_term_unique_bytes')}`; max theorem unique bytes: `{mpr.get('max_thm_max_unique_bytes')}`")
        lines.append(f"- top live amplification boundaries: `{amp.get('top_live_amplification_boundaries')}`")
        lines.append("")
    lines.append("## Matched workloads and scaling hooks")
    lines.append("")
    for grp in doc.get("matched_workloads", []):
        lines.append(f"- key `{grp['group_key']}` comparable={grp.get('comparable')} matched_instrumentation={grp.get('matched_instrumentation')} runs={len(grp.get('runs', []))}")
    lines.append("")
    lines.append("## Lifetimes / limits")
    lines.append("")
    for limit in doc.get("limits", []):
        lines.append(f"- {limit}")
    lines.append("")
    return "\n".join(lines)


def render_taxonomy_markdown(doc: dict) -> str:
    lines = []
    lines.append("# Measurement taxonomy and matched methodology (T11.126.5)")
    lines.append("")
    lines.append(f"- schema: `{doc['schema']}`")
    lines.append(f"- generated_by: `{doc['generated_by']}`")
    lines.append(f"- task: `{doc['task']}`")
    lines.append("- calibration: aggregate probe/cgroup/failure-probe evidence only; no answer text, no protected proof paths")
    lines.append("")
    lines.append("## Principles")
    lines.append("")
    for principle in doc.get("principles", []):
        lines.append(f"- {principle}")
    lines.append("")
    lines.append("## Field definitions")
    lines.append("")
    lines.append("| field | unit | source kind | definition | semantics | comparable across runs |")
    lines.append("|---|---|---|---|---|---|")
    for name in TAXONOMY_FIELD_ORDER:
        spec = doc.get("definitions", {}).get(name, {})
        lines.append(
            f"| `{name}` | {spec.get('unit')} | {spec.get('source_kind')} | "
            f"{spec.get('definition')} | {spec.get('semantics')} | "
            f"{spec.get('comparable_across_runs')} |"
        )
    lines.append("")
    lines.append("## Measured values")
    for w in doc.get("workloads", []):
        lines.append("")
        lines.append(f"### {w.get('workload')} (`{w.get('task')}`)")
        lines.append("")
        meas = w.get("measurement", {})
        if meas:
            lines.append(f"- measurement: `{meas.get('path')}` sha256=`{meas.get('sha256')}` bytes={meas.get('bytes')}")
        pol = w.get("compile_memory_policy", {})
        lines.append(
            f"- compile_memory_policy: recorded={pol.get('recorded')} "
            f"ocamlparam=`{pol.get('ocamlparam')}` interpretation=`{pol.get('interpretation')}`"
        )
        val = w.get("validation", {})
        lines.append(f"- taxonomy validation: ok={val.get('ok')} problems={val.get('problems')}")
        lines.append("")
        lines.append("| field | value | unit | status | source kind | phase | source | provenance / details |")
        lines.append("|---|---|---|---|---|---|---|---|")
        for name in TAXONOMY_FIELD_ORDER:
            f = w.get("fields", {}).get(name, {})
            value = f.get("value")
            if isinstance(value, dict):
                value_text = json.dumps(value, sort_keys=True)
            else:
                value_text = "-" if value is None else str(value)
            if not f.get("available"):
                value_text = f"unavailable: {f.get('reason')}"
            prov = f.get("provenance")
            details = f.get("details")
            note = json.dumps(
                {"provenance": prov, "details": details}, sort_keys=True
            )
            lines.append(
                f"| `{name}` | {value_text} | {f.get('unit')} | {f.get('status')} | "
                f"{f.get('source_kind')} | {f.get('phase')} | {f.get('source')} | `{note}` |"
            )
    aux = doc.get("auxiliary_failure_probe")
    if isinstance(aux, dict):
        lines.append("")
        lines.append("## Auxiliary failure-probe evidence")
        lines.append("")
        lines.append(f"- path: `{aux.get('path')}` sha256=`{aux.get('sha256')}` bytes={aux.get('bytes')}")
        lines.append(f"- note: {aux.get('parser_note')}")
        lines.append("")
        lines.append("| case | raw fields | derived bytes (approx) |")
        lines.append("|---|---|---|")
        for case in aux.get("cases", []):
            raw = case.get("raw", {})
            tag = raw.get("tag")
            if tag is None:
                tag = f"nvars={raw.get('nvars')},nassms={raw.get('nassms')}"
            lines.append(
                f"| `{tag}` | `{json.dumps(raw, sort_keys=True)}` | "
                f"`{json.dumps(case.get('derived_bytes_approx', {}), sort_keys=True)}` |"
            )
    lines.append("")
    lines.append("## Limits")
    lines.append("")
    for limit in doc.get("limits", []):
        lines.append(f"- {limit}")
    lines.append("")
    return "\n".join(lines)


def canonical_bytes(doc: dict) -> bytes:
    return (json.dumps(doc, separators=(",", ":"), sort_keys=True) + "\n").encode("utf-8")


def read_measurement_args(parser, args) -> list[Path]:
    paths = [Path(p) for p in (args.measurement or [])]
    if not paths:
        parser.error("at least one --measurement is required")
    return paths


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_build = sub.add_parser("build", help="build deterministic ledger from raw measurements")
    p_build.add_argument("--measurement", action="append", default=[])
    p_build.add_argument("--out-json", type=Path, required=True)
    p_build.add_argument("--out-md", type=Path)
    p_build.add_argument("--lifecycle-receipt", type=Path, default=None)
    p_build.add_argument("--root", type=Path, default=ROOT_DEFAULT)

    p_val = sub.add_parser("validate", help="validate a ledger document")
    p_val.add_argument("--ledger", type=Path, required=True)

    p_check = sub.add_parser("check", help="rebuild a ledger and compare byte-identically")
    p_check.add_argument("--ledger", type=Path, required=True)
    p_check.add_argument("--measurement", action="append", default=[])
    p_check.add_argument("--lifecycle-receipt", type=Path, default=None)
    p_check.add_argument("--root", type=Path, default=ROOT_DEFAULT)

    p_adj = sub.add_parser("adjudicate", help="independently recompute a ledger (and optional gate) from raw measurements")
    p_adj.add_argument("--ledger", type=Path)
    p_adj.add_argument("--gate", type=Path)
    p_adj.add_argument("--measurement", action="append", default=[])
    p_adj.add_argument("--lifecycle-receipt", type=Path, default=None)
    p_adj.add_argument("--root", type=Path, default=ROOT_DEFAULT)

    p_gate = sub.add_parser("gate", help="independently adjudicated regression gate between two raw measurements")
    p_gate.add_argument(
        "--baseline-measurement",
        type=Path,
        default=None,
        help="baseline measurement; optional for pinned workloads (uses PINNED_BASELINES)",
    )
    p_gate.add_argument("--candidate-measurement", type=Path, required=True)
    p_gate.add_argument("--out-json", type=Path, required=True)
    p_gate.add_argument("--peak-rss-factor", type=float, default=1.10)
    p_gate.add_argument("--peak-live-factor", type=float, default=1.10)
    p_gate.add_argument("--alloc-factor", type=float, default=1.10)
    p_gate.add_argument("--min-sharing-factor", type=float, default=0.90)
    p_gate.add_argument("--peak-cgroup-factor", type=float, default=1.10)
    p_gate.add_argument("--allow-cross-workload", action="store_true")
    p_gate.add_argument(
        "--matched-policy-comparison",
        action="store_true",
        help=(
            "explicit supplemental comparison of two measurements that record the same "
            "compile_memory_policy; never replaces the permanent PINNED_BASELINES pin"
        ),
    )
    p_gate.add_argument(
        "--gate-scope",
        choices=list(GATE_SCOPES),
        default="overall",
        help=(
            "cgroup gate scope: 'overall' (default; whole-capture cgroup peak including "
            "harness compile setup, used by the permanent pin) or 'runtime_stage' "
            "(explicit supplemental sampled runtime-stage cgroup maximum after the build "
            "boundary; fails closed as not_comparable when stage attribution is missing/stale)"
        ),
    )
    p_gate.add_argument("--root", type=Path, default=ROOT_DEFAULT)

    p_tax = sub.add_parser(
        "taxonomy",
        help="build an explicit measurement-taxonomy report from raw measurements",
    )
    p_tax.add_argument("--measurement", action="append", default=[])
    p_tax.add_argument("--out-json", type=Path, required=True)
    p_tax.add_argument("--out-md", type=Path)
    p_tax.add_argument("--failure-probe", type=Path, default=None)
    p_tax.add_argument("--root", type=Path, default=ROOT_DEFAULT)

    args = parser.parse_args(argv)
    root = Path(getattr(args, "root", ROOT_DEFAULT)).resolve()

    if args.cmd == "build":
        paths = read_measurement_args(parser, args)
        doc = build_ledger(paths, root, args.lifecycle_receipt)
        problems = validate_ledger(doc)
        if problems:
            print("memory_ledger: REFUSED " + "; ".join(problems), file=sys.stderr)
            return 2
        data = canonical_bytes(doc)
        args.out_json.parent.mkdir(parents=True, exist_ok=True)
        args.out_json.write_bytes(data)
        if args.out_md:
            args.out_md.parent.mkdir(parents=True, exist_ok=True)
            args.out_md.write_text(render_markdown(doc), encoding="utf-8")
        print(
            f"memory_ledger: build=ok workloads={len(doc['workloads'])} "
            f"inputs={len(doc['provenance']['inputs'])} bytes={len(data)} "
            f"sha256={sha256_bytes(data)}"
        )
        return 0

    if args.cmd == "taxonomy":
        paths = read_measurement_args(parser, args)
        try:
            doc = build_taxonomy_report(paths, root, args.failure_probe)
        except (OSError, ValueError, json.JSONDecodeError) as exc:
            print(f"memory_ledger: REFUSED {exc}", file=sys.stderr)
            return 2
        problems = validate_taxonomy_report(doc)
        if problems:
            print("memory_ledger: taxonomy=FAIL " + "; ".join(problems), file=sys.stderr)
            return 1
        data = canonical_bytes(doc)
        args.out_json.parent.mkdir(parents=True, exist_ok=True)
        args.out_json.write_bytes(data)
        if args.out_md:
            args.out_md.parent.mkdir(parents=True, exist_ok=True)
            args.out_md.write_text(render_taxonomy_markdown(doc), encoding="utf-8")
        print(
            f"memory_ledger: taxonomy=ok workloads={len(doc['workloads'])} "
            f"fields={len(TAXONOMY_FIELD_ORDER)} bytes={len(data)} sha256={sha256_bytes(data)}"
        )
        return 0

    if args.cmd == "validate":
        try:
            doc = json.loads(args.ledger.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as exc:
            print(f"memory_ledger: REFUSED {exc}", file=sys.stderr)
            return 2
        problems = validate_ledger(doc)
        if problems:
            print("memory_ledger: validate=FAIL " + "; ".join(problems), file=sys.stderr)
            return 1
        print(f"memory_ledger: validate=ok schema={doc['schema']} workloads={len(doc['workloads'])}")
        return 0

    if args.cmd == "check":
        paths = read_measurement_args(parser, args)
        fresh = build_ledger(paths, root, args.lifecycle_receipt)
        fresh_bytes = canonical_bytes(fresh)
        try:
            stored = args.ledger.read_bytes()
        except OSError as exc:
            print(f"memory_ledger: REFUSED {exc}", file=sys.stderr)
            return 2
        problems = validate_ledger(json.loads(stored.decode("utf-8"))) if stored else ["empty ledger"]
        if problems:
            print("memory_ledger: check=FAIL " + "; ".join(problems), file=sys.stderr)
            return 1
        if stored != fresh_bytes:
            print(
                f"memory_ledger: check=FAIL stale-or-tampered ledger stored_sha256={sha256_bytes(stored)} "
                f"fresh_sha256={sha256_bytes(fresh_bytes)}",
                file=sys.stderr,
            )
            return 1
        print(
            f"memory_ledger: check=ok sha256={sha256_bytes(fresh_bytes)} bytes={len(fresh_bytes)}"
        )
        return 0

    if args.cmd == "adjudicate":
        ok_any = False
        if args.ledger:
            if args.measurement:
                paths = [Path(p) for p in args.measurement]
            else:
                try:
                    stored = json.loads(args.ledger.read_text(encoding="utf-8"))
                except (OSError, json.JSONDecodeError) as exc:
                    print(f"memory_ledger: REFUSED {exc}", file=sys.stderr)
                    return 2
                paths = []
                for inp in stored.get("provenance", {}).get("inputs", []):
                    p = Path(inp.get("path", ""))
                    if not p.is_absolute():
                        p = root / p
                    if not p.is_file():
                        print(f"memory_ledger: REFUSED missing ledger input {p}", file=sys.stderr)
                        return 2
                    paths.append(p)
            fresh = build_ledger(paths, root, args.lifecycle_receipt)
            fresh_bytes = canonical_bytes(fresh)
            stored_bytes = args.ledger.read_bytes()
            if stored_bytes != fresh_bytes:
                print(
                    f"memory_ledger: adjudicate=FAIL ledger mismatch stored_sha256={sha256_bytes(stored_bytes)} "
                    f"recomputed_sha256={sha256_bytes(fresh_bytes)}",
                    file=sys.stderr,
                )
                return 1
            problems = validate_ledger(fresh)
            if problems:
                print("memory_ledger: adjudicate=FAIL " + "; ".join(problems), file=sys.stderr)
                return 1
            print(
                f"memory_ledger: adjudicate=ok ledger_sha256={sha256_bytes(stored_bytes)} "
                f"workloads={len(fresh['workloads'])}"
            )
            ok_any = True
        if args.gate:
            try:
                gate_doc = json.loads(args.gate.read_text(encoding="utf-8"))
            except (OSError, json.JSONDecodeError) as exc:
                print(f"memory_ledger: REFUSED {exc}", file=sys.stderr)
                return 2
            if gate_doc.get("schema") != GATE_SCHEMA:
                print("memory_ledger: adjudicate=FAIL wrong gate schema", file=sys.stderr)
                return 1
            inputs = gate_doc.get("inputs", {})
            bpath = Path(inputs.get("baseline", {}).get("path", ""))
            cpath = Path(inputs.get("candidate", {}).get("path", ""))
            if not bpath.is_absolute():
                bpath = root / bpath
            if not cpath.is_absolute():
                cpath = root / cpath
            if not bpath.is_file() or not cpath.is_file():
                print("memory_ledger: adjudicate=FAIL missing gate input measurement", file=sys.stderr)
                return 1
            try:
                fresh_gate = gate_measurements(
                    bpath, cpath, root,
                    peak_rss_factor=float(gate_doc.get("thresholds", {}).get("peak_rss_factor", 1.10)),
                    peak_live_factor=float(gate_doc.get("thresholds", {}).get("peak_live_factor", 1.10)),
                    alloc_factor=float(gate_doc.get("thresholds", {}).get("alloc_factor", 1.10)),
                    min_sharing_factor=float(gate_doc.get("thresholds", {}).get("min_sharing_factor", 0.90)),
                    peak_cgroup_factor=float(gate_doc.get("thresholds", {}).get("peak_cgroup_factor", 1.10)),
                    allow_cross_workload=bool(gate_doc.get("allow_cross_workload", False)),
                    comparison_mode=str(gate_doc.get("comparison_mode", "permanent_pin")),
                    gate_scope=str(gate_doc.get("gate_scope", "overall")),
                )
            except PinnedBaselineError as exc:
                print(f"memory_ledger: adjudicate=FAIL pinned baseline: {exc}", file=sys.stderr)
                return 1
            except ComparisonRefusalError as exc:
                print(f"memory_ledger: adjudicate=FAIL comparison refusal: {exc}", file=sys.stderr)
                return 1
            if canonical_bytes(fresh_gate) != canonical_bytes(gate_doc):
                print("memory_ledger: adjudicate=FAIL gate mismatch after recomputation", file=sys.stderr)
                return 1
            print(
                f"memory_ledger: adjudicate=ok gate_overall={fresh_gate['overall']} "
                f"matched={fresh_gate['matched_workload']} inspector={fresh_gate['adjudication']['independent_of_ledger']}"
            )
            ok_any = True
        if not ok_any:
            print("memory_ledger: REFUSED nothing to adjudicate", file=sys.stderr)
            return 2
        return 0

    if args.cmd == "gate":
        baseline_path = args.baseline_measurement
        comparison_mode = "matched_policy_pair" if args.matched_policy_comparison else "permanent_pin"
        if baseline_path is None:
            if comparison_mode == "matched_policy_pair":
                print(
                    "memory_ledger: REFUSED --matched-policy-comparison requires an explicit "
                    "--baseline-measurement (it never replaces the permanent pin)",
                    file=sys.stderr,
                )
                return 2
            try:
                candidate_doc = load_measurement(args.candidate_measurement, root)["document"]
            except (OSError, ValueError, json.JSONDecodeError) as exc:
                print(f"memory_ledger: REFUSED {exc}", file=sys.stderr)
                return 2
            workload = candidate_doc.get("meta", {}).get("workload") \
                if isinstance(candidate_doc, dict) else None
            entry = pinned_baseline(workload)
            if entry is None:
                print(
                    "memory_ledger: REFUSED --baseline-measurement is required for "
                    f"unpinned workload {workload!r}",
                    file=sys.stderr,
                )
                return 2
            baseline_path = pinned_baseline_path(entry, root)
        try:
            gate_doc = gate_measurements(
                baseline_path,
                args.candidate_measurement,
                root,
                peak_rss_factor=args.peak_rss_factor,
                peak_live_factor=args.peak_live_factor,
                alloc_factor=args.alloc_factor,
                min_sharing_factor=args.min_sharing_factor,
                peak_cgroup_factor=args.peak_cgroup_factor,
                allow_cross_workload=args.allow_cross_workload,
                comparison_mode=comparison_mode,
                gate_scope=args.gate_scope,
            )
        except PinnedBaselineError as exc:
            print(f"memory_ledger: REFUSED pinned baseline: {exc}", file=sys.stderr)
            return 2
        except ComparisonRefusalError as exc:
            print(f"memory_ledger: REFUSED matched policy comparison: {exc}", file=sys.stderr)
            return 2
        data = canonical_bytes(gate_doc)
        args.out_json.parent.mkdir(parents=True, exist_ok=True)
        args.out_json.write_bytes(data)
        compile_class = gate_doc["instrumentation"]["compile_memory_policy"]["classification"]
        print(
            f"memory_ledger: gate={gate_doc['overall']} comparable={gate_doc['comparable']} "
            f"matched_workload={gate_doc['matched_workload']} "
            f"matched_instrumentation={gate_doc['matched_instrumentation']} "
            f"comparison_mode={gate_doc['comparison_mode']} "
            f"gate_scope={gate_doc['gate_scope']} compile_policy={compile_class} "
            f"sha256={sha256_bytes(data)}"
        )
        if gate_doc["overall"] == "pass":
            return 0
        if gate_doc["overall"] == "fail":
            return 1
        return 3

    return 2


if __name__ == "__main__":
    sys.exit(main())
