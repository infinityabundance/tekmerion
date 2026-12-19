#!/usr/bin/env python3
"""Reproducible performance-ambitions report for T11.116.17 / XCII.736.

Aggregates only existing committed measurements from XCII.721 profiling,
XCII.722-735 receipts/reports and committed benchmark JSON files, and maps
them to the six initial/stretch targets stated in ``TODO.md`` T11.116.17:

* kernel startup 10x/100x
* exact certificate 3x/30x
* relationship discovery 3x/20x
* peak memory -50%/-90%
* end-to-end sealed 5x/20x
* multi-task throughput 4x/32x

Every number in the generated JSON/Markdown is read or derived from a committed
file; provenance records the sha256 of each input.  No network, no HOL process,
no external code import and no external performance claim is made.  The report
labels each comparison by cold/warm/isolated scope, sample size, like-for-like
status and honest null/blocker.  It makes no coverage, reserve, admission,
soundness, kernel-speedup or trusted-base claim.

Usage:
    python3 tools/performance_ambitions_report.py            # write outputs
    python3 tools/performance_ambitions_report.py --check    # verify outputs

Outputs default to ``research/axis-a/performance-ambitions.json`` and
``research/axis-a/performance-ambitions.md``.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_JSON_REL = "research/axis-a/performance-ambitions.json"
DEFAULT_MD_REL = "research/axis-a/performance-ambitions.md"

SCHEMA = "tekmerion.performance-ambitions/1"

INPUT_PATHS = [
    ("TODO.md", "targets-and-task-definition"),
    ("research/todo-archive/T11.116.md", "targets-and-task-definition-archive"),
    ("research/receipts/xcii721-sealed-check-profile.json", "profile-json"),
    ("research/receipts/xcii721-sealed-check-profiling.md", "profile-receipt"),
    ("research/receipts/xcii722-sealed-clean-image-fork-server.md", "sealed-clean-fork-receipt"),
    ("research/receipts/xcii723-bounded-parallel-sealed-batch.md", "bounded-parallel-batch-receipt"),
    ("research/receipts/xcii724-instruction-sim-cache-report.json", "instruction-cache-report"),
    ("research/receipts/xcii725-lemma-cache-demo-report.json", "lemma-cache-demo-report"),
    ("research/receipts/xcii727-sealed-clean-tomont-reclose.md", "sealed-clean-cold-receipt"),
    ("research/receipts/xcii729-width-generic-instantiation.json", "width-generic-report"),
    ("research/receipts/xcii729-width-generic-instantiation.md", "width-generic-receipt"),
    ("research/receipts/xcii730-native-arith-certificate-check.md", "native-arith-receipt"),
    ("research/receipts/xcii731-concrete-counterexample-failure-memory.md", "counterexample-receipt"),
    ("research/receipts/xcii732-sealed-safe-acceleration-firing-control.json", "firing-control-report"),
    ("research/receipts/xcii733-sparse-linear-benchmark.json", "sparse-linear-benchmark"),
    ("research/receipts/xcii734-incremental-dsfb-benchmark.json", "incremental-dsfb-benchmark"),
    ("research/receipts/xcii735-sealed-performance-gate-report.json", "sealed-performance-gate-report"),
    ("research/axis-a/lifecycle-perf-receipt.json", "lifecycle-perf-receipt"),
    ("research/axis-a/proof-consultations.jsonl", "proof-exposure-log"),
]


class ReportError(RuntimeError):
    pass


def sha256_text(data: str) -> str:
    return hashlib.sha256(data.encode("utf-8")).hexdigest()


def read_text(root: Path, rel: str) -> str:
    path = root / rel
    if not path.is_file():
        raise ReportError(f"missing required input: {rel}")
    return path.read_text(encoding="utf-8")


def read_json(root: Path, rel: str) -> dict:
    return json.loads(read_text(root, rel))


def require(pattern: str, text: str, label: str, group: int = 1, cast: type = float):
    match = re.search(pattern, text)
    if not match:
        raise ReportError(f"pattern not found for {label}: {pattern}")
    value = match.group(group)
    if cast is int:
        return int(value.replace(",", ""))
    if cast is float:
        return float(value.replace(",", ""))
    return value


def get_path(document: dict, keys: list[str], label: str):
    current = document
    for key in keys:
        if not isinstance(current, dict) or key not in current:
            raise ReportError(f"missing path {keys} for {label}")
        current = current[key]
    return current


def parse_targets(todo_text: str) -> dict:
    match = re.search(r"initial/stretch targets\s*\(([^)]+)\)", todo_text)
    if not match:
        raise ReportError("TODO.md T11.116.17 targets line not found")
    body = match.group(1)
    patterns = {
        "kernel_startup": (
            r"kernel\s+startup\s+(\d+(?:\.\d+)?)x/(\d+(?:\.\d+)?)x",
            "speedup",
        ),
        "exact_certificate": (
            r"exact\s+certificate\s+(\d+(?:\.\d+)?)x/(\d+(?:\.\d+)?)x",
            "speedup",
        ),
        "relationship_discovery": (
            r"discovery\s+(\d+(?:\.\d+)?)x/(\d+(?:\.\d+)?)x",
            "speedup",
        ),
        "peak_memory": (
            r"peak\s+memory\s+-(\d+(?:\.\d+)?)%/-(\d+(?:\.\d+)?)%",
            "memory_reduction",
        ),
        "end_to_end_sealed": (
            r"end-to-end\s+sealed\s+(\d+(?:\.\d+)?)x/(\d+(?:\.\d+)?)x",
            "speedup",
        ),
        "multi_task_throughput": (
            r"multi-task\s+throughput\s+(\d+(?:\.\d+)?)x/(\d+(?:\.\d+)?)x",
            "speedup",
        ),
    }
    targets = {}
    for key, (pattern, kind) in patterns.items():
        found = re.search(pattern, body)
        if not found:
            raise ReportError(f"target {key} not found in TODO.md targets line: {body}")
        initial = float(found.group(1))
        stretch = float(found.group(2))
        if kind == "memory_reduction":
            targets[key] = {
                "kind": kind,
                "initial_percent": initial,
                "stretch_percent": stretch,
                "initial_fraction": initial / 100.0,
                "stretch_fraction": stretch / 100.0,
            }
        else:
            targets[key] = {
                "kind": kind,
                "initial": initial,
                "stretch": stretch,
            }
    return targets


def classify_speedup(ratio: float | None, targets: dict) -> str:
    if ratio is None:
        return "unmeasured"
    if ratio >= targets["stretch"]:
        return "achieved_stretch"
    if ratio >= targets["initial"]:
        return "achieved_initial"
    return "gap"


def classify_reduction(fraction: float | None, targets: dict) -> str:
    if fraction is None:
        return "unmeasured"
    if fraction >= targets["stretch_fraction"]:
        return "achieved_stretch"
    if fraction >= targets["initial_fraction"]:
        return "achieved_initial"
    return "gap"


STATUS_RANK = {
    "achieved_stretch": 5,
    "achieved_initial": 4,
    "gap": 3,
    "null": 2,
    "unmeasured": 1,
    "blocked": 1,
}


def best_status(observations: list[dict]) -> str:
    if not observations:
        return "unmeasured"
    return max(
        (obs["status"] for obs in observations),
        key=lambda status: STATUS_RANK.get(status, 0),
    )


def make_observation(
    *,
    obs_id: str,
    description: str,
    workload_class: str,
    scope: str,
    scope_qualifier: str,
    like_for_like: bool,
    baseline: dict | None,
    current: dict | None,
    targets: dict,
    notes: list[str] | None = None,
    status_override: str | None = None,
    derived_ratio: float | None = None,
    derived_reduction: float | None = None,
    extra: dict | None = None,
) -> dict:
    observation = {
        "id": obs_id,
        "description": description,
        "workload_class": workload_class,
        "scope": {
            "kind": scope,
            "like_for_like": like_for_like,
            "qualifier": scope_qualifier,
        },
        "baseline": baseline,
        "current": current,
        "notes": notes or [],
    }
    if extra:
        observation["extra"] = extra

    if derived_ratio is not None:
        observation["speedup_ratio"] = round(derived_ratio, 6)
    if derived_reduction is not None:
        observation["reduction_fraction"] = round(derived_reduction, 6)
        observation["reduction_percent"] = round(derived_reduction * 100.0, 6)

    if status_override is not None:
        observation["status"] = status_override
    elif targets["kind"] == "speedup":
        ratio = derived_ratio
        if ratio is None and baseline and current:
            ratio = baseline["value"] / current["value"]
            observation["speedup_ratio"] = round(ratio, 6)
        observation["status"] = classify_speedup(ratio, targets)
    else:
        fraction = derived_reduction
        if fraction is None and baseline and current and baseline["value"]:
            fraction = (baseline["value"] - current["value"]) / baseline["value"]
            observation["reduction_fraction"] = round(fraction, 6)
            observation["reduction_percent"] = round(fraction * 100.0, 6)
        observation["status"] = classify_reduction(fraction, targets)
    return observation


def point(*, value: float, unit: str, samples: int | None, source: str, label: str | None = None) -> dict:
    result = {"value": value, "unit": unit, "samples": samples, "source": source}
    if label:
        result["label"] = label
    return result


def build_document(root: Path) -> tuple[dict, str]:
    texts: dict[str, str] = {}
    provenance = []
    for rel, role in INPUT_PATHS:
        text = read_text(root, rel)
        texts[rel] = text
        provenance.append(
            {
                "path": rel,
                "role": role,
                "sha256": sha256_text(text),
                "bytes": len(text.encode("utf-8")),
            }
        )

    todo_text = (
        texts["TODO.md"] + "\n" + texts["research/todo-archive/T11.116.md"]
    )
    if "T11.116.17" not in todo_text:
        raise ReportError("T11.116.17 not found in TODO.md or archive")
    targets = parse_targets(todo_text)

    # --- XCII.721 profiling (structured JSON + outer wrapper from receipt) ---
    p721 = json.loads(texts["research/receipts/xcii721-sealed-check-profile.json"])
    m721 = texts["research/receipts/xcii721-sealed-check-profiling.md"]
    x721 = {
        "environment_startup_s": get_path(
            p721, ["buckets", "environment_startup_and_helper_loading"], "xcii721 env startup"
        ),
        "kernel_xtrace_wall_s": get_path(p721, ["buckets", "kernel_xtrace_wall"], "xcii721 kernel wall"),
        "kernel_cap_elapsed_s": get_path(p721, ["cap_summaries", "kernel", "elapsed_s"], "xcii721 kernel cap"),
        "kernel_peak_rss_kb": get_path(
            p721, ["cap_summaries", "kernel", "max_process_vmhwm_kb"], "xcii721 kernel rss"
        ),
        "compile_peak_rss_kb": get_path(
            p721, ["cap_summaries", "compile_ml", "max_process_vmhwm_kb"], "xcii721 compile rss"
        ),
        "hol_tactic_total_s": get_path(p721, ["buckets", "hol_tactic_total"], "xcii721 tactic total"),
        "hol_symbolic_simulation_s": get_path(
            p721, ["buckets", "hol_symbolic_simulation_instruction_effects"], "xcii721 sim"
        ),
        "hol_final_justification_s": get_path(
            p721, ["buckets", "hol_final_kernel_justification_reconstruction"], "xcii721 final just"
        ),
        "outer_cap_elapsed_s": require(
            r"cap\.sh: group=\d+ rc=0 sampled_group_peak_rss_kb=\d+ max_process_vmhwm_kb=\d+ elapsed_s=([0-9.]+)",
            m721,
            "xcii721 outer cap elapsed",
        ),
        "tactic_gc_probes": get_path(p721, ["gc_stats", "probes"], "xcii721 gc probes"),
        "minor_words_delta": get_path(p721, ["gc_stats", "last_minor_words"], "xcii721 minor words")
        - get_path(p721, ["gc_stats", "first_minor_words"], "xcii721 minor words first"),
        "major_words_delta": get_path(p721, ["gc_stats", "last_major_words"], "xcii721 major words")
        - get_path(p721, ["gc_stats", "first_major_words"], "xcii721 major words first"),
    }

    # --- XCII.722 sealed-clean fork server ---
    m722 = texts["research/receipts/xcii722-sealed-clean-image-fork-server.md"]
    x722 = {
        "arm_parent_init_selftest_s": require(
            r"parent init ([0-9.]+) s on arm", m722, "xcii722 arm parent init"
        ),
        "arm_parent_init_ready_capture_s": require(
            r"sealed-clean arm parent init \(cold once\) \| [0-9.]+ s \(selftest\) / ([0-9.]+) s ready wall",
            m722,
            "xcii722 arm ready wall",
        ),
        "x86_parent_init_ready_s": require(
            r"sealed-clean x86 parent init \(cold once\) \| ([0-9.]+) s ready wall",
            m722,
            "xcii722 x86 ready wall",
        ),
        "warm_trivial_child_s": require(
            r"warm trivial child \(arm\) \| ([0-9.]+) s / [0-9.]+ s",
            m722,
            "xcii722 warm trivial child",
        ),
        "warm_decode_child_s": require(
            r"warm decode child \(arm\) \| ([0-9.]+) s / [0-9.]+ s",
            m722,
            "xcii722 warm decode child",
        ),
        "warm_real_obligation_child_s": require(
            r"warm real obligation child \(arm\.bignum_add\) \| ([0-9.]+) s",
            m722,
            "xcii722 warm real obligation child",
        ),
        "single_warm_capture_s": require(
            r"single-obligation real capture, warm vs cold \| ([0-9.]+) s vs [0-9.]+ s",
            m722,
            "xcii722 warm single capture",
        ),
        "single_cold_capture_s": require(
            r"single-obligation real capture, warm vs cold \| [0-9.]+ s vs ([0-9.]+) s",
            m722,
            "xcii722 cold single capture",
        ),
        "x86_warm_capture_s": require(
            r"x86 warm \(outer cap ([0-9.]+) s", m722, "xcii722 x86 warm capture"
        ),
        "selftest_checks": require(
            r"sealed_clean_fork_selftest: checks=(\d+) failures=0", m722, "xcii722 selftest checks", cast=int
        ),
    }

    # --- XCII.723 bounded parallel batch ---
    m723 = texts["research/receipts/xcii723-bounded-parallel-sealed-batch.md"]
    x723 = {
        "parent_init_s": require(r"parent init ([0-9.]+) s", m723, "xcii723 parent init"),
        "serial_wall_s": require(r'"serial_wall_s": ([0-9.]+)', m723, "xcii723 serial wall"),
        "parallel_wall_s": require(r'"parallel_wall_s": ([0-9.]+)', m723, "xcii723 parallel wall"),
        "speedup_serial_over_parallel": require(
            r'"speedup_serial_over_parallel": ([0-9.]+)', m723, "xcii723 speedup"
        ),
        "parallel2_wall_s": require(r'"parallel2_wall_s": ([0-9.]+)', m723, "xcii723 parallel2 wall"),
        "job_count": require(
            r'parallel_results_parent_unchanged_and_scratch_purged[^\n]*"job_count": (\d+)',
            m723,
            "xcii723 job count",
            cast=int,
        ),
        "max_workers": require(
            r'parallel_batch_was_actually_concurrent_and_bounded[^\n]*"max_workers": (\d+)',
            m723,
            "xcii723 max workers",
            cast=int,
        ),
        "max_active": require(
            r'parallel_batch_was_actually_concurrent_and_bounded[^\n]*"max_active": (\d+)',
            m723,
            "xcii723 max active",
            cast=int,
        ),
        "interval_overlap": require(
            r'parallel_batch_was_actually_concurrent_and_bounded[^\n]*"interval_overlap": (\d+)',
            m723,
            "xcii723 interval overlap",
            cast=int,
        ),
        "real_batch_wall_s": require(
            r"SEALED_CLEAN_BATCH_RESULT[^\n]*batch_wall_s=([0-9.]+)", m723, "xcii723 batch wall"
        ),
        "real_batch_child_walls_s": [
            float(value)
            for value in re.findall(
                r"SEALED_CLEAN_BATCH_PROGRESS phase=result[^\n]*child_wall_s=([0-9.]+)", m723
            )
        ],
        "real_batch_max_workers": require(
            r"SEALED_CLEAN_BATCH_PROGRESS phase=submit[^\n]*max_workers=(\d+)",
            m723,
            "xcii723 real batch max workers",
            cast=int,
        ),
        "hard_max_workers": require(
            r"max_workers_hard_limit=(\d+)", m723, "xcii723 hard max workers", cast=int
        ),
        "memory_budget_gb": require(
            r'"memory_budget_mb": "(\d+)"', m723, "xcii723 memory budget", cast=int
        )
        / 1024.0,
        "per_worker_memory_gb": require(
            r'"per_worker_memory_mb": "(\d+)"', m723, "xcii723 per worker memory", cast=int
        )
        / 1024.0,
        "parallel_selftest_checks": require(
            r"sealed_clean_parallel_selftest: checks=(\d+) failures=0",
            m723,
            "xcii723 parallel selftest checks",
            cast=int,
        ),
    }
    if len(x723["real_batch_child_walls_s"]) != 2:
        raise ReportError("expected two real-batch child wall times in XCII.723 template")

    # --- XCII.724 instruction simulation cache ---
    x724 = json.loads(texts["research/receipts/xcii724-instruction-sim-cache-report.json"])
    x724_pass1 = x724["passes"][0]
    x724_pass2 = x724["passes"][1]

    # --- XCII.725 lemma cache ---
    x725 = json.loads(texts["research/receipts/xcii725-lemma-cache-demo-report.json"])

    # --- XCII.727 cold sealed-clean tomont re-close ---
    m727 = texts["research/receipts/xcii727-sealed-clean-tomont-reclose.md"]
    blocks = re.split(r"\n### ", m727)
    x727_points = []
    for block in blocks:
        wall = re.search(r"cold_wall_s=([0-9.]+)", block)
        theorem = re.search(r"theorem=([A-Z0-9_]+)_CORRECT", block)
        if wall and theorem:
            x727_points.append(
                {
                    "theorem": theorem.group(1) + "_CORRECT",
                    "cold_wall_s": float(wall.group(1)),
                }
            )
    if len(x727_points) != 3:
        raise ReportError(f"expected 3 XCII.727 cold points, found {len(x727_points)}")

    # --- XCII.729 width-generic instantiation ---
    x729 = json.loads(texts["research/receipts/xcii729-width-generic-instantiation.json"])
    m729 = texts["research/receipts/xcii729-width-generic-instantiation.md"]
    x729_dev_capture_peak_rss_kb = require(
        r"peak RSS of the dev-corpus capture was ([0-9,]+) kB",
        m729,
        "xcii729 dev-corpus peak RSS",
        cast=int,
    )

    # --- XCII.730 native arithmetic checker ---
    m730 = texts["research/receipts/xcii730-native-arith-certificate-check.md"]

    def md_table_row(text: str, label: str) -> dict:
        for line in text.splitlines():
            if label in line and line.strip().startswith("|"):
                cells = [cell.strip() for cell in line.strip().strip("|").split("|")]
                if len(cells) != 7:
                    raise ReportError(f"unexpected XCII.730 table row for {label}: {line}")
                return {
                    "label": cells[0],
                    "n": int(cells[1].replace(",", "")),
                    "min_ms": float(cells[2]),
                    "median_ms": float(cells[3]),
                    "mean_ms": float(cells[4]),
                    "p95_ms": float(cells[5]),
                    "max_ms": float(cells[6]),
                }
        raise ReportError(f"XCII.730 table row not found: {label}")

    x730 = {
        "native_verify": md_table_row(m730, "native checker CLI `verify` subprocess"),
        "existing_find": md_table_row(m730, "existing `find_certificate` in process"),
        "existing_reconstruction": md_table_row(m730, "existing exact reconstruction check in process"),
        "canonical_certificate_bytes": require(
            r"canonical certificate \(([0-9,]+) B; payload ([0-9,]+) B\)",
            m730,
            "xcii730 canonical cert bytes",
            cast=int,
        ),
        "certificate_payload_bytes": require(
            r"canonical certificate \([0-9,]+ B; payload ([0-9,]+) B\)",
            m730,
            "xcii730 payload bytes",
            cast=int,
        ),
        "rendered_ring_term_bytes": require(
            r"rendered ring term \(([0-9,]+) B\)",
            m730,
            "xcii730 rendered term bytes",
            cast=int,
        ),
    }

    # --- XCII.731 counterexample search ---
    m731 = texts["research/receipts/xcii731-concrete-counterexample-failure-memory.md"]
    x731 = {
        "reject_detection_median_ms_min": require(
            r"in \*\*([0-9.]+)–[0-9.]+ ms median\*\*", m731, "xcii731 detection min"
        ),
        "reject_detection_median_ms_max": require(
            r"in \*\*[0-9.]+–([0-9.]+) ms median\*\*", m731, "xcii731 detection max"
        ),
        "reject_total_median_ms_min": require(
            r"minimisation raises total to ([0-9.]+)–[0-9.]+ ms median", m731, "xcii731 total min"
        ),
        "reject_total_median_ms_max": require(
            r"minimisation raises total to [0-9.]+–([0-9.]+) ms median", m731, "xcii731 total max"
        ),
        "repeat_runs": require(r"\((\d+) in-process", m731, "xcii731 repeats", cast=int),
        "correct_cases": require(r"routine \((\d+) cases,", m731, "xcii731 cases", cast=int),
        "correct_median_ms": require(
            r"routine \(\d+ cases, ([0-9.]+) ms median\)", m731, "xcii731 correct median"
        ),
    }

    # --- XCII.732 firing control ---
    x732 = json.loads(texts["research/receipts/xcii732-sealed-safe-acceleration-firing-control.json"])

    # --- XCII.733 sparse linear benchmark ---
    x733 = json.loads(texts["research/receipts/xcii733-sparse-linear-benchmark.json"])
    x733_systems = {}
    for system in x733["systems"]:
        name = Path(system["system"]).stem
        results = {row["algorithm"]: row for row in system["in_process_bench"]["results"]}
        x733_systems[name] = {
            "rows": system["rows"],
            "cols": system["cols"],
            "nnz": system["nnz"],
            "results": results,
            "isolated": system["isolated_cli_solve"],
            "honest_nulls": system.get("honest_nulls", []),
        }

    # --- XCII.734 incremental DSFB benchmark ---
    x734 = json.loads(texts["research/receipts/xcii734-incremental-dsfb-benchmark.json"])
    x734_systems = {}
    for system in x734["systems"]:
        name = Path(system["system"]).stem
        bench = system["in_process_bench"]
        x734_systems[name] = {
            "rows": system["base_rows"],
            "accepted_count": len(system["accepted"]),
            "rejected_irrelevant": system["rejected_irrelevant"],
            "cols": system["cols"],
            "steps": system["steps"],
            "incremental_ms": bench["incremental"]["ms"]["median"],
            "full_ms": bench["full_recompute"]["ms"]["median"],
            "speedup_median": bench["speedup_median"],
            "ops_reduction_factor": bench["ops_reduction_factor"],
            "iterations": bench["iterations"],
            "warmup": bench["warmup"],
            "isolated_rss_kb": system["isolated_cli_peak_rss_kb"],
            "certificate_digests_equal": bench["certificate_digests_equal"],
        }

    # --- XCII.735 sealed performance gate report ---
    p735 = json.loads(texts["research/receipts/xcii735-sealed-performance-gate-report.json"])
    f735 = p735["fields"]
    cold735 = f735["cold_and_warm_benchmarks_reported"]["evidence"]["cold"]
    warm735 = f735["cold_and_warm_benchmarks_reported"]["evidence"]["warm"]
    peak735 = f735["peak_memory_measured"]["evidence"]
    stat735 = f735["improvement_statistically_supported"]["evidence"]
    x735 = {
        "cold_optimized_s": cold735["optimized"]["elapsed_s"],
        "cold_baseline_s": cold735["baseline"]["elapsed_s"],
        "cold_optimized_rss_kb": cold735["optimized"]["peak_rss_kb"],
        "cold_baseline_rss_kb": cold735["baseline"]["peak_rss_kb"],
        "warm_optimized_median_ms": warm735["incremental"]["ms"]["median"],
        "warm_baseline_median_ms": warm735["full_recompute"]["ms"]["median"],
        "warm_speedup_median": warm735["speedup_median"],
        "warm_ops_reduction": warm735["ops_reduction_factor"],
        "warm_warmup": warm735["warmup"],
        "warm_iterations": warm735["iterations"],
        "warm_process_peak_rss_kb": warm735["process_peak_rss_kb"],
        "max_peak_rss_kb": peak735["max_kb"],
        "paired_samples": stat735["samples"],
        "paired_median_speedup": stat735["median_speedup"],
        "paired_median_optimized_ms": stat735["median_optimized_ms"],
        "paired_median_baseline_ms": stat735["median_baseline_ms"],
        "paired_min_speedup": stat735["min_speedup"],
        "paired_max_speedup": stat735["max_speedup"],
        "sign_test_p": stat735["sign_test_two_sided_p"],
        "positive_pairs": stat735["positive_pairs"],
        "negative_pairs": stat735["negative_pairs"],
        "ties": stat735["ties"],
        "ops_terms_optimized": stat735["ops_total_terms_optimized"],
        "ops_terms_baseline": stat735["ops_total_terms_baseline"],
        "ops_reduction_factor": stat735["ops_reduction_factor"],
        "samples_optimized": len(p735["benchmarks"]["samples"]["optimized"]),
        "samples_baseline": len(p735["benchmarks"]["samples"]["baseline"]),
        "gate_ok": p735["ok"],
        "gate_passed": len(p735["decision"]["passed"]),
        "gate_no_claim": len(p735["decision"]["no_claim"]),
        "gate_failed": len(p735["decision"]["failed"]),
    }
    exposure_log_lines = len(texts["research/axis-a/proof-consultations.jsonl"].splitlines())

    metrics = []

    # =====================================================================
    # 1. Kernel startup
    # =====================================================================
    t = targets["kernel_startup"]
    obs_startup = [
        make_observation(
            obs_id="xcii721_dev_vs_xcii722_sealed_clean_arm_parent_init",
            description="Development width-4 environment startup vs sealed-clean ARM parent init",
            workload_class="different_workload_component",
            scope="cold",
            scope_qualifier=(
                "XCII.721 dev-corpus width-4 ARM capture includes the development target-family "
                "Mont_help helper replay; sealed-clean parent init is allowlisted "
                "foundational kernel+prelude initialization only; component-wise, not like-for-like"
            ),
            like_for_like=False,
            baseline=point(
                value=x721["environment_startup_s"],
                unit="s",
                samples=1,
                source="research/receipts/xcii721-sealed-check-profile.json#buckets.environment_startup_and_helper_loading",
                label="dev-corpus environment startup/helper loading",
            ),
            current=point(
                value=x722["arm_parent_init_selftest_s"],
                unit="s",
                samples=1,
                source="research/receipts/xcii722-sealed-clean-image-fork-server.md#parent init on arm",
                label="sealed-clean ARM parent init (selftest)",
            ),
            targets=t,
            notes=[
                "Receipt XCII.722 explicitly says this comparison is component-wise, not like-for-like, and that the development Mont_help helper replay is excluded by sealed policy.",
            ],
        ),
        make_observation(
            obs_id="xcii721_dev_vs_xcii722_sealed_clean_x86_parent_init",
            description="Development width-4 environment startup vs sealed-clean x86 parent init",
            workload_class="different_workload_component",
            scope="cold",
            scope_qualifier="Component-wise non-like-for-like comparison; x86 parent init from XCII.722 ready wall",
            like_for_like=False,
            baseline=point(
                value=x721["environment_startup_s"],
                unit="s",
                samples=1,
                source="research/receipts/xcii721-sealed-check-profile.json#buckets.environment_startup_and_helper_loading",
            ),
            current=point(
                value=x722["x86_parent_init_ready_s"],
                unit="s",
                samples=1,
                source="research/receipts/xcii722-sealed-clean-image-fork-server.md#sealed-clean x86 parent init",
            ),
            targets=t,
            notes=["Cross-architecture and cross-workload component comparison; not a matched same-task speedup."],
        ),
        make_observation(
            obs_id="xcii722_single_cold_vs_warm_capture_arm",
            description="Single arm.bignum_add sealed-clean capture: cold vs warm server (single obligation)",
            workload_class="single_obligation_capture",
            scope="cold_vs_warm_total",
            scope_qualifier=(
                "Same task/answer/object; one cold capture vs one warm server capture; "
                "parent init is still paid once for a single obligation"
            ),
            like_for_like=True,
            baseline=point(
                value=x722["single_cold_capture_s"],
                unit="s",
                samples=1,
                source="research/receipts/xcii722-sealed-clean-image-fork-server.md#single-obligation real capture warm vs cold",
                label="cold single-obligation outer cap",
            ),
            current=point(
                value=x722["single_warm_capture_s"],
                unit="s",
                samples=1,
                source="research/receipts/xcii722-sealed-clean-image-fork-server.md#single-obligation real capture warm vs cold",
                label="warm single-obligation outer cap",
            ),
            targets=t,
            notes=[
                f"Receipt XCII.722 calls this an honest null for a single obligation: warm is {round(x722['single_warm_capture_s'] - x722['single_cold_capture_s'], 6)} s slower; parent init is paid once.",
            ],
            extra={"honest_null_single_obligation": True},
        ),
        make_observation(
            obs_id="xcii722_warm_additional_obligation_child_vs_cold_capture",
            description="Warm second-or-later obligation child wall vs cold single-obligation capture",
            workload_class="amortized_additional_obligation",
            scope="warm_child",
            scope_qualifier=(
                "Warm child wall excludes the once-per-session parent init; compared to a cold "
                "single-obligation capture that includes init. Amortized additional-obligation view, "
                "not a single-obligation total."
            ),
            like_for_like=False,
            baseline=point(
                value=x722["single_cold_capture_s"],
                unit="s",
                samples=1,
                source="research/receipts/xcii722-sealed-clean-image-fork-server.md#single-obligation real capture warm vs cold",
                label="cold arm.bignum_add capture",
            ),
            current=point(
                value=x722["warm_real_obligation_child_s"],
                unit="s",
                samples=1,
                source="research/receipts/xcii722-sealed-clean-image-fork-server.md#warm real obligation child",
                label="warm arm.bignum_add child (no parent init)",
            ),
            targets=t,
            notes=[
                "Realized only when one warm parent serves multiple obligations; a single obligation shows the honest null above.",
            ],
        ),
        make_observation(
            obs_id="xcii729_timed_library_load_before_after",
            description="Instrumented native library/proof load before vs after width-generic instantiation",
            workload_class="library_proof_load",
            scope="cold_load",
            scope_qualifier="Same scratch instrumentation and committed sources before/after; measures proof-library load, not full process/sealed capture startup",
            like_for_like=False,
            baseline=point(
                value=x729["baseline"]["timed_load_cap_elapsed_s"],
                unit="s",
                samples=1,
                source="research/receipts/xcii729-width-generic-instantiation.json#baseline.timed_load_cap_elapsed_s",
            ),
            current=point(
                value=x729["after"]["timed_load_cap_elapsed_s"],
                unit="s",
                samples=1,
                source="research/receipts/xcii729-width-generic-instantiation.json#after.timed_load_cap_elapsed_s",
            ),
            targets=t,
            notes=[
                "Supporting proof-library-load measurement; the report counts it as non-like-for-like for kernel startup. Receipt XCII.729 also records total proof time and family proof time speedups in related_measurements.",
            ],
            extra={"reported_speedup": x729["speedups"]["timed_load_x"]},
        ),
    ]
    metrics.append(
        {
            "metric": "kernel_startup",
            "label": "Kernel startup",
            "targets": t,
            "observations": obs_startup,
            "additional_measurements": [
                {
                    "id": "xcii722_warm_trivial_child",
                    "description": "ARM warm trivial child (fork + FD close + chdir + Dynlink load + exit)",
                    "value": x722["warm_trivial_child_s"],
                    "unit": "s",
                    "samples": 1,
                    "scope": "warm_child",
                    "source": "research/receipts/xcii722-sealed-clean-image-fork-server.md#warm trivial child",
                    "status": "informational",
                },
                {
                    "id": "xcii722_warm_decode_child",
                    "description": "ARM warm decode child (includes define_from_elf + ARM_MK_EXEC_RULE)",
                    "value": x722["warm_decode_child_s"],
                    "unit": "s",
                    "samples": 1,
                    "scope": "warm_child",
                    "source": "research/receipts/xcii722-sealed-clean-image-fork-server.md#warm decode child",
                    "status": "informational",
                },
                {
                    "id": "xcii723_parent_init_arm",
                    "description": "ARM warm server parent init in XCII.723 bounded-batch run",
                    "value": x723["parent_init_s"],
                    "unit": "s",
                    "samples": 1,
                    "scope": "cold_parent_init",
                    "source": "research/receipts/xcii723-bounded-parallel-sealed-batch.md#parent init",
                    "status": "informational",
                },
                {
                    "id": "xcii729_family_proof",
                    "description": "MONT_SELECT_MOD/MONT_CORRECTION family proof time before vs after generic instantiation",
                    "baseline_s": x729["baseline"]["family_sum_s"],
                    "current_s": x729["after"]["generic_family_sum_s"],
                    "reported_speedup": x729["speedups"]["family_proof_x"],
                    "unit": "s",
                    "scope": "cold_before_after",
                    "source": "research/receipts/xcii729-width-generic-instantiation.json#baseline/after/speedups",
                    "status": "informational",
                },
            ],
            "blockers": [
                f"The XCII.721 {round(x721['environment_startup_s'], 3)} s development startup includes development target-family Mont_help/Dev_moduli helper replay that sealed-clean mode refuses by policy; it is not a like-for-like sealed baseline.",
                f"Single-obligation warm capture pays parent initialization once and is {round(x722['single_warm_capture_s'] - x722['single_cold_capture_s'], 6)} s slower than cold (honest null for a single obligation); no stretch-target measurement exists.",
            ],
            "unmeasured": [
                "No per-module split of sealed-clean parent initialization.",
                "No x86 real-obligation warm child measurement equivalent to ARM arm.bignum_add child.",
            ],
            "honest_nulls": [
                "XCII.722: single-obligation warm vs cold is a null for a single obligation (parent init paid once).",
                "No like-for-like same-task kernel-startup speedup reaches the initial or stretch target; only non-like-for-like component/proof-load/amortized comparisons reach the initial target (see observation rows).",
            ],
        }
    )

    # =====================================================================
    # 2. Exact certificate
    # =====================================================================
    t = targets["exact_certificate"]
    obs_cert = []
    for system_name, system in x733_systems.items():
        legacy = system["results"]["legacy"]
        auto = system["results"]["auto"]
        workload_class = "committed_fixture" if system_name in ("montmul_n4", "fold4") else "synthetic_stress"
        for algo in ("auto", "markowitz", "bareiss", "modular", "dense"):
            row = system["results"][algo]
            is_auto = algo == "auto"
            description = (
                f"{system_name} ({system['rows']}x{system['cols']}, nnz {system['nnz']}): "
                f"{algo} vs committed legacy finder"
            )
            obs_cert.append(
                make_observation(
                    obs_id=f"xcii733_{system_name}_{algo}_vs_legacy",
                    description=description,
                    workload_class=workload_class,
                    scope="in_process_median",
                    scope_qualifier=(
                        f"In-process median of {row['iterations']} iteration(s); "
                        "isolated Rust tool, not HOL/kernel"
                    ),
                    like_for_like=True,
                    baseline=point(
                        value=legacy["median_ms"],
                        unit="ms",
                        samples=legacy["iterations"],
                        source="research/receipts/xcii733-sparse-linear-benchmark.json#systems[].in_process_bench.results[legacy].median_ms",
                        label="legacy_current_path committed finder",
                    ),
                    current=point(
                        value=row["median_ms"],
                        unit="ms",
                        samples=row["iterations"],
                        source=f"research/receipts/xcii733-sparse-linear-benchmark.json#systems[{system_name}].results[{algo}].median_ms",
                        label=f"{algo} ({row['solver']})",
                    ),
                    targets=t,
                    notes=[
                        "Same committed fixture and in-process harness; legacy isolated RSS is explicitly null.",
                    ],
                )
            )
            # Keep the observation compact: attach a few derived facts.
            obs_cert[-1]["extra"] = {
                "solver": row["solver"],
                "eliminations": row["eliminations"],
                "fill_ins": row["fill_ins"],
                "primes": row["primes"],
                "markowitz_estimate": row["markowitz_estimate"],
                "verified": row["verified"],
                "is_primary_auto": is_auto,
            }

    obs_cert.append(
        make_observation(
            obs_id="xcii730_native_verify_vs_existing_find",
            description="Native certificate checker CLI verify vs existing find_certificate search (same committed fixture)",
            workload_class="checker_vs_search",
            scope="mixed_in_process_and_subprocess",
            scope_qualifier=(
                "Native verify is a CLI subprocess that skips search; existing find_certificate "
                "performs the search in process. Not like-for-like."
            ),
            like_for_like=False,
            baseline=point(
                value=x730["existing_find"]["median_ms"],
                unit="ms",
                samples=x730["existing_find"]["n"],
                source="research/receipts/xcii730-native-arith-certificate-check.md#existing find_certificate in process median",
                label="existing find_certificate in process",
            ),
            current=point(
                value=x730["native_verify"]["median_ms"],
                unit="ms",
                samples=x730["native_verify"]["n"],
                source="research/receipts/xcii730-native-arith-certificate-check.md#native checker CLI verify median",
                label="native checker CLI verify subprocess",
            ),
            targets=t,
            notes=[
                "Compared operation differs: verify checks a supplied certificate; find_certificate searches for one.",
                f"Certificate size cost: canonical {x730['canonical_certificate_bytes']} B (payload {x730['certificate_payload_bytes']} B) vs rendered ring term {x730['rendered_ring_term_bytes']} B.",
            ],
            extra={
                "existing_find_p95_ms": x730["existing_find"]["p95_ms"],
                "native_verify_p95_ms": x730["native_verify"]["p95_ms"],
            },
        )
    )
    obs_cert.append(
        make_observation(
            obs_id="xcii730_native_verify_vs_existing_reconstruction_check",
            description="Native checker CLI verify vs existing exact reconstruction check (same committed fixture)",
            workload_class="checker_vs_checker",
            scope="mixed_in_process_and_subprocess",
            scope_qualifier=(
                "Native verify includes CLI process launch; existing reconstruction check is in process. "
                "Different process scope, so not like-for-like."
            ),
            like_for_like=False,
            baseline=point(
                value=x730["existing_reconstruction"]["median_ms"],
                unit="ms",
                samples=x730["existing_reconstruction"]["n"],
                source="research/receipts/xcii730-native-arith-certificate-check.md#existing exact reconstruction check in process median",
                label="existing exact reconstruction check in process",
            ),
            current=point(
                value=x730["native_verify"]["median_ms"],
                unit="ms",
                samples=x730["native_verify"]["n"],
                source="research/receipts/xcii730-native-arith-certificate-check.md#native checker CLI verify median",
                label="native checker CLI verify subprocess",
            ),
            targets=t,
            notes=[
                "No like-for-like process-matched checker speedup is measured; the CLI verify is slower than the in-process reconstruction check at this scope.",
            ],
        )
    )
    metrics.append(
        {
            "metric": "exact_certificate",
            "label": "Exact certificate",
            "targets": t,
            "observations": obs_cert,
            "additional_measurements": [
                {
                    "id": "xcii733_isolated_rss_by_solver",
                    "description": "Isolated CLI peak RSS per solver and fixture (VmHWM, includes process start/parsing)",
                    "unit": "KiB",
                    "values": {
                        system_name: {
                            algo: system["isolated"][algo].get("peak_rss_kb")
                            for algo in ("auto", "markowitz", "bareiss", "modular", "dense", "legacy")
                        }
                        for system_name, system in x733_systems.items()
                    },
                    "source": "research/receipts/xcii733-sparse-linear-benchmark.json#systems[].isolated_cli_solve",
                    "status": "informational",
                },
                {
                    "id": "xcii730_certificate_size",
                    "description": "Canonical certificate size vs rendered ring term",
                    "canonical_certificate_bytes": x730["canonical_certificate_bytes"],
                    "payload_bytes": x730["certificate_payload_bytes"],
                    "rendered_ring_term_bytes": x730["rendered_ring_term_bytes"],
                    "source": "research/receipts/xcii730-native-arith-certificate-check.md#certificate size",
                    "status": "informational",
                },
            ],
            "blockers": [
                "Stretch target is not reached on the committed fixtures for the adaptive auto path or for Markowitz (see observation rows): both remain at `achieved_initial`.",
                "No like-for-like native checker vs in-process reconstruction speedup is shown at mixed scope (see observation row).",
                "All XCII.730/733 timings are isolated Rust tool measurements, not HOL/kernel proof time.",
            ],
            "unmeasured": [
                "Legacy finder isolated peak RSS is explicitly null (in-process only).",
                "Dixon p-adic, Wiedemann/block Wiedemann, LinBox/FLINT/GMP/M4RI are not implemented/benchmarked here.",
            ],
            "honest_nulls": [
                "Legacy isolated RSS is null in XCII.733; no memory comparison against legacy is claimed.",
                "Synthetic stress systems use fewer iterations than the committed fixtures (see sample column); their speedups are scoped accordingly.",
            ],
        }
    )

    # =====================================================================
    # 3. Relationship discovery
    # =====================================================================
    t = targets["relationship_discovery"]
    obs_disc = []
    for system_name, system in x734_systems.items():
        obs_disc.append(
            make_observation(
                obs_id=f"xcii734_{system_name}_incremental_vs_full_recompute",
                description=(
                    f"{system_name} ({system['rows']}x{system['cols']}, {system['steps']} step(s)): "
                    "incremental DSFB vs prototype full_recompute baseline"
                ),
                workload_class="committed_logical_fixture",
                scope="in_process_median",
                scope_qualifier=(
                    f"In-process median of {system['iterations']} iteration(s), warmup {system['warmup']}; "
                    "baseline is the prototype's own full_recompute mode, not a historical solver"
                ),
                like_for_like=True,
                baseline=point(
                    value=system["full_ms"],
                    unit="ms",
                    samples=system["iterations"],
                    source="research/receipts/xcii734-incremental-dsfb-benchmark.json#systems[].in_process_bench.full_recompute.ms.median",
                    label="full_recompute median",
                ),
                current=point(
                    value=system["incremental_ms"],
                    unit="ms",
                    samples=system["iterations"],
                    source="research/receipts/xcii734-incremental-dsfb-benchmark.json#systems[].in_process_bench.incremental.ms.median",
                    label="incremental median",
                ),
                targets=t,
                derived_ratio=system["speedup_median"],
                notes=[
                    f"Operation-count reduction factor {system['ops_reduction_factor']}x; certificate digests equal = {str(system['certificate_digests_equal']).lower()}.",
                ],
                extra={
                    "accepted_count": system["accepted_count"],
                    "rejected_irrelevant": system["rejected_irrelevant"],
                    "ops_reduction_factor": system["ops_reduction_factor"],
                    "isolated_cli_peak_rss_kb": system["isolated_rss_kb"],
                    "certificate_digests_equal": system["certificate_digests_equal"],
                },
            )
        )
    obs_disc.append(
        make_observation(
            obs_id="xcii735_warm_median_incremental_vs_full_recompute",
            description="montmul_n4_missing_net_top12: warm bench incremental vs full_recompute (gate report)",
            workload_class="committed_logical_fixture",
            scope="warm_in_process",
            scope_qualifier=(
                f"In-process tool bench with warmup {x735['warm_warmup']} and {x735['warm_iterations']} iterations; "
                "baseline is prototype full_recompute mode"
            ),
            like_for_like=True,
            baseline=point(
                value=x735["warm_baseline_median_ms"],
                unit="ms",
                samples=x735["warm_iterations"],
                source="research/receipts/xcii735-sealed-performance-gate-report.json#fields.cold_and_warm_benchmarks_reported.evidence.warm.full_recompute.ms.median",
                label="full_recompute warm median",
            ),
            current=point(
                value=x735["warm_optimized_median_ms"],
                unit="ms",
                samples=x735["warm_iterations"],
                source="research/receipts/xcii735-sealed-performance-gate-report.json#fields.cold_and_warm_benchmarks_reported.evidence.warm.incremental.ms.median",
                label="incremental warm median",
            ),
            targets=t,
            derived_ratio=x735["warm_speedup_median"],
            notes=[
                f"Gate reports operation-count reduction {x735['warm_ops_reduction']}x and certificate digests equal.",
            ],
        )
    )
    obs_disc.append(
        make_observation(
            obs_id="xcii735_cold_fresh_process_incremental_vs_full_recompute",
            description="montmul_n4_missing_net_top12: cold first fresh process per mode",
            workload_class="committed_logical_fixture",
            scope="cold",
            scope_qualifier="Cold first fresh process invocation per mode; single cold run per mode in gate evidence",
            like_for_like=True,
            baseline=point(
                value=x735["cold_baseline_s"],
                unit="s",
                samples=1,
                source="research/receipts/xcii735-sealed-performance-gate-report.json#fields.cold_and_warm_benchmarks_reported.evidence.cold.baseline.elapsed_s",
                label="full_recompute cold",
            ),
            current=point(
                value=x735["cold_optimized_s"],
                unit="s",
                samples=1,
                source="research/receipts/xcii735-sealed-performance-gate-report.json#fields.cold_and_warm_benchmarks_reported.evidence.cold.optimized.elapsed_s",
                label="incremental cold",
            ),
            targets=t,
            notes=[
                f"Cold single fresh-process measurement; see the {x735['paired_samples']}-pair paired fresh-process statistic below.",
            ],
        )
    )
    obs_disc.append(
        make_observation(
            obs_id="xcii735_paired_fresh_process_median_speedup",
            description=f"montmul_n4_missing_net_top12: paired fresh-process speedup ({x735['paired_samples']} pairs, exact sign test)",
            workload_class="committed_logical_fixture",
            scope="cold_paired",
            scope_qualifier=(
                f"{x735['paired_samples']} paired fresh-process runs with deterministic alternating order; "
                "median paired speedup with exact two-sided sign test"
            ),
            like_for_like=True,
            baseline=point(
                value=x735["paired_median_baseline_ms"],
                unit="ms",
                samples=x735["paired_samples"],
                source="research/receipts/xcii735-sealed-performance-gate-report.json#fields.improvement_statistically_supported.evidence.median_baseline_ms",
                label="paired baseline median",
            ),
            current=point(
                value=x735["paired_median_optimized_ms"],
                unit="ms",
                samples=x735["paired_samples"],
                source="research/receipts/xcii735-sealed-performance-gate-report.json#fields.improvement_statistically_supported.evidence.median_optimized_ms",
                label="paired optimized median",
            ),
            targets=t,
            derived_ratio=x735["paired_median_speedup"],
            notes=[
                f"Paired median speedup {x735['paired_median_speedup']}x (ratio of paired medians is not necessarily the reported paired statistic); min {x735['paired_min_speedup']}x, max {x735['paired_max_speedup']}x; positive {x735['positive_pairs']}, negative {x735['negative_pairs']}, ties {x735['ties']}; sign-test p={x735['sign_test_p']}; ops reduction {x735['ops_reduction_factor']}x.",
            ],
            extra={"sign_test_two_sided_p": x735["sign_test_p"]},
        )
    )
    metrics.append(
        {
            "metric": "relationship_discovery",
            "label": "Relationship discovery",
            "targets": t,
            "observations": obs_disc,
            "additional_measurements": [
                {
                    "id": "xcii724_instruction_sim_cache",
                    "description": f"Instruction-effect and unchanged-prefix simulation cache hit/reuse rates (isolated decoder/effect model, {len(x724['objects'])} real committed objects)",
                    "effect_hit_rate_total": x724["totals"]["rates"]["effect_hit_rate"],
                    "prefix_step_reuse_rate_pass2": x724_pass2["rates"]["prefix_step_reuse_rate"],
                    "prefix_routine_hit_rate_total": x724["totals"]["rates"]["prefix_routine_hit_rate"],
                    "equivalence_ok": x724["equivalence_ok"],
                    "effect_lookups": x724["totals"]["stats"]["effect_lookups"],
                    "effect_hits": x724["totals"]["stats"]["effect_hits"],
                    "effect_decoder_calls": x724["totals"]["stats"]["effect_decoder_calls"],
                    "source": "research/receipts/xcii724-instruction-sim-cache-report.json#totals/passes/equivalence_ok",
                    "status": "informational_not_wired_to_kernel",
                },
                {
                    "id": "xcii725_lemma_cache_reuse",
                    "description": f"Lemma/obligation incremental re-check reuse counts (isolated demo, {x725['graph']['cached_obligations_and_lemmas']} cached obligations+lemmas)",
                    "reuse_savings": x725["reuse_savings"],
                    "source": "research/receipts/xcii725-lemma-cache-demo-report.json#reuse_savings",
                    "status": "informational_not_relationship_discovery",
                },
            ],
            "blockers": [
                "Stretch target is not reached on any measured fixture (see observation rows).",
                "fold4_missing_terminal is below the initial target (see observation row).",
                "Baseline is the prototype's own full_recompute mode, not a historical committed solver; no HOL/kernel discovery timing is measured.",
            ],
            "unmeasured": [
                "No relationship-discovery measurement on real kernel captures or wider/real systems beyond the three committed logical fixtures.",
                "No parallel or cross-task relationship transfer measurement.",
            ],
            "honest_nulls": [
                "Zero-addition base fixtures are not speed-benchmarked; full_recompute is an internal prototype baseline.",
                "XCII.725 lemma-cache reuse is re-checking reuse, not relationship discovery, and is reported separately.",
            ],
        }
    )

    # =====================================================================
    # 4. Peak memory
    # =====================================================================
    t = targets["peak_memory"]
    obs_mem = [
        make_observation(
            obs_id="xcii735_cold_incremental_vs_full_recompute_rss",
            description="montmul_n4_missing_net_top12 cold fresh-process peak RSS (VmHWM)",
            workload_class="isolated_tool_cold",
            scope="cold",
            scope_qualifier="Per-process VmHWM from fresh cold process per mode; not aggregate tree accounting",
            like_for_like=True,
            baseline=point(
                value=x735["cold_baseline_rss_kb"],
                unit="KiB",
                samples=1,
                source="research/receipts/xcii735-sealed-performance-gate-report.json#fields.peak_memory_measured.evidence.values.cold_baseline_kb",
                label="full_recompute cold peak RSS",
            ),
            current=point(
                value=x735["cold_optimized_rss_kb"],
                unit="KiB",
                samples=1,
                source="research/receipts/xcii735-sealed-performance-gate-report.json#fields.peak_memory_measured.evidence.values.cold_optimized_kb",
                label="incremental cold peak RSS",
            ),
            targets=t,
            notes=[
                f"Matched same-fixture cold pair; only reduction found in the measured set, below the initial -{t['initial_percent']:g}% target.",
            ],
        )
    ]
    for system_name, system in x733_systems.items():
        dense = system["isolated"]["dense"]["peak_rss_kb"]
        auto = system["isolated"]["auto"]["peak_rss_kb"]
        legacy = system["isolated"]["legacy"].get("peak_rss_kb")
        if dense and auto:
            obs_mem.append(
                make_observation(
                    obs_id=f"xcii733_{system_name}_auto_vs_dense_isolated_rss",
                    description=f"{system_name}: adaptive auto isolated CLI peak RSS vs internal dense rational baseline",
                    workload_class="isolated_tool_solver_variant",
                    scope="isolated_cli",
                    scope_qualifier="One isolated solve subprocess per solver (VmHWM includes process start/parsing); baseline is the tool's own dense variant, not legacy",
                    like_for_like=True,
                    baseline=point(
                        value=dense,
                        unit="KiB",
                        samples=1,
                        source="research/receipts/xcii733-sparse-linear-benchmark.json#systems[].isolated_cli_solve.dense.peak_rss_kb",
                        label="dense isolated RSS",
                    ),
                    current=point(
                        value=auto,
                        unit="KiB",
                        samples=1,
                        source="research/receipts/xcii733-sparse-linear-benchmark.json#systems[].isolated_cli_solve.auto.peak_rss_kb",
                        label="auto isolated RSS",
                    ),
                    targets=t,
                    notes=[
                        f"Legacy isolated RSS for this fixture is {legacy!r} (explicit null in XCII.733).",
                    ],
                )
            )
    obs_mem.append(
        make_observation(
            obs_id="xcii721_dev_profile_vs_xcii729_dev_capture_peak_rss",
            description="Dev width-4 capture peak process RSS: XCII.721 profiling answer vs XCII.729 real capture",
            workload_class="cross_receipt_dev_capture",
            scope="cold",
            scope_qualifier="Different receipt runs/answers/instrumentation; both dev width-4 captures but not a controlled matched pair",
            like_for_like=False,
            baseline=point(
                value=x721["kernel_peak_rss_kb"],
                unit="KiB",
                samples=1,
                source="research/receipts/xcii721-sealed-check-profile.json#cap_summaries.kernel.max_process_vmhwm_kb",
                label="XCII.721 profiling capture peak RSS",
            ),
            current=point(
                value=x729_dev_capture_peak_rss_kb,
                unit="KiB",
                samples=1,
                source="research/receipts/xcii729-width-generic-instantiation.md#peak RSS of the dev-corpus capture",
                label="XCII.729 real capture peak RSS",
            ),
            targets=t,
            notes=["Non-like-for-like cross-receipt observation; shown for completeness, not counted as a matched gain."],
        )
    )
    metrics.append(
        {
            "metric": "peak_memory",
            "label": "Peak memory",
            "targets": t,
            "observations": obs_mem,
            "additional_measurements": [
                {
                    "id": "xcii735_warm_process_peak_rss",
                    "description": "Warm bench process peak RSS in XCII.735 gate",
                    "value": x735["warm_process_peak_rss_kb"],
                    "unit": "KiB",
                    "source": "research/receipts/xcii735-sealed-performance-gate-report.json#fields.peak_memory_measured.evidence.values.warm_bench_process_kb",
                    "status": "informational",
                },
                {
                    "id": "xcii735_max_peak_rss",
                    "description": "Maximum peak RSS across XCII.735 gate values",
                    "value": x735["max_peak_rss_kb"],
                    "unit": "KiB",
                    "source": "research/receipts/xcii735-sealed-performance-gate-report.json#fields.peak_memory_measured.evidence.max_kb",
                    "status": "informational",
                },
                {
                    "id": "xcii729_image_size_reduction",
                    "description": "Committed Mont_help image bytes before vs after generic instantiation (artifact size, not peak RSS)",
                    "baseline_bytes": x729["identity"]["image_bytes_before"],
                    "current_bytes": x729["identity"]["image_bytes_after"],
                    "reduction_percent": round(
                        (
                            float(x729["identity"]["image_bytes_before"])
                            - float(x729["identity"]["image_bytes_after"])
                        )
                        / float(x729["identity"]["image_bytes_before"])
                        * 100.0,
                        6,
                    ),
                    "source": "research/receipts/xcii729-width-generic-instantiation.json#identity.image_bytes_before/after",
                    "status": "informational_artifact_size_not_peak_memory",
                },
            ],
            "blockers": [
                "No matched measured pair reaches the initial or stretch reduction target (see observation rows for the measured gaps).",
                "Legacy finder isolated RSS is explicitly null in XCII.733; no matched legacy memory reduction is measured.",
                "Cross-scope dev/sealed-clean process peaks include different workloads/helper scopes and are not matched reductions.",
            ],
            "unmeasured": [
                "No aggregate process-tree memory measurement (VmHWM is per process; cap.sh caps one process).",
                "No matched sealed-clean same-task cold/warm peak-memory pair.",
            ],
            "honest_nulls": [
                "XCII.733 legacy isolated peak RSS is null; nothing is imputed.",
                "XCII.729 image byte reduction is artifact size (see additional measurement), not runtime peak memory.",
            ],
        }
    )

    # =====================================================================
    # 5. End-to-end sealed
    # =====================================================================
    t = targets["end_to_end_sealed"]
    obs_e2e = [
        make_observation(
            obs_id="xcii721_dev_outer_capture_vs_xcii722_sealed_clean_cold_capture",
            description="XCII.721 dev width-4 outer capture wall vs XCII.722 sealed-clean cold arm.bignum_add capture",
            workload_class="different_workload_component",
            scope="cold_outer",
            scope_qualifier=(
                "Different task (dev width-4 montmul with Mont_help vs sealed-clean arm.bignum_add), "
                "different helper/image scope; component-level cross-scope comparison, not like-for-like"
            ),
            like_for_like=False,
            baseline=point(
                value=x721["outer_cap_elapsed_s"],
                unit="s",
                samples=1,
                source="research/receipts/xcii721-sealed-check-profiling.md#outer cap.sh elapsed_s",
                label="dev width-4 outer capture",
            ),
            current=point(
                value=x722["single_cold_capture_s"],
                unit="s",
                samples=1,
                source="research/receipts/xcii722-sealed-clean-image-fork-server.md#single-obligation real capture warm vs cold",
                label="sealed-clean cold arm.bignum_add capture",
            ),
            targets=t,
            notes=[
                "Receipt XCII.722 explicitly forbids loading the dev Mont_help helper in sealed-clean mode; the two endpoints are not the same workload.",
            ],
        ),
        make_observation(
            obs_id="xcii722_single_obligation_warm_vs_cold_total",
            description="arm.bignum_add sealed-clean end-to-end capture: warm server vs cold (single obligation)",
            workload_class="single_obligation_capture",
            scope="cold_vs_warm_total",
            scope_qualifier="Same task/answer/object; parent init paid once; single obligation",
            like_for_like=True,
            baseline=point(
                value=x722["single_cold_capture_s"],
                unit="s",
                samples=1,
                source="research/receipts/xcii722-sealed-clean-image-fork-server.md#single-obligation real capture warm vs cold",
                label="cold end-to-end outer cap",
            ),
            current=point(
                value=x722["single_warm_capture_s"],
                unit="s",
                samples=1,
                source="research/receipts/xcii722-sealed-clean-image-fork-server.md#single-obligation real capture warm vs cold",
                label="warm end-to-end outer cap",
            ),
            targets=t,
            notes=[
                f"Honest null for a single obligation; warm is {round(x722['single_warm_capture_s'] - x722['single_cold_capture_s'], 6)} s slower.",
            ],
            extra={"honest_null_single_obligation": True},
        ),
    ]
    metrics.append(
        {
            "metric": "end_to_end_sealed",
            "label": "End-to-end sealed",
            "targets": t,
            "observations": obs_e2e,
            "additional_measurements": [
                {
                    "id": "xcii722_x86_warm_capture",
                    "description": "x86 sealed-clean warm capture outer cap (no x86 cold capture in receipt)",
                    "value": x722["x86_warm_capture_s"],
                    "unit": "s",
                    "samples": 1,
                    "scope": "warm",
                    "source": "research/receipts/xcii722-sealed-clean-image-fork-server.md#x86 warm outer cap",
                    "status": "informational_no_baseline",
                },
                {
                    "id": "xcii727_cold_real_obligations",
                    "description": "Sealed-clean cold real-obligation captures (single run each, no development baseline in receipt)",
                    "points": x727_points,
                    "unit": "s",
                    "scope": "cold",
                    "source": "research/receipts/xcii727-sealed-clean-tomont-reclose.md#cold_wall_s",
                    "status": "informational_no_baseline",
                },
                {
                    "id": "xcii723_real_two_obligation_batch",
                    "description": f"Real {len(x723['real_batch_child_walls_s'])}-obligation arm.bignum_add batch: parent init, batch wall and child walls",
                    "parent_init_s": x723["parent_init_s"],
                    "batch_wall_s": x723["real_batch_wall_s"],
                    "child_walls_s": x723["real_batch_child_walls_s"],
                    "sum_child_walls_s": round(sum(x723["real_batch_child_walls_s"]), 6),
                    "derived_concurrency_ratio": round(
                        sum(x723["real_batch_child_walls_s"]) / x723["real_batch_wall_s"], 6
                    ),
                    "source": "research/receipts/xcii723-bounded-parallel-sealed-batch.md#SEALED_CLEAN_BATCH_RESULT",
                    "status": "informational_derived_child_overlap",
                },
                {
                    "id": "xcii721_dev_capture_stage_breakdown",
                    "description": "XCII.721 dev capture stages: total tactic, symbolic simulation, final justification, kernel peak RSS",
                    "hol_tactic_total_s": x721["hol_tactic_total_s"],
                    "hol_symbolic_simulation_s": x721["hol_symbolic_simulation_s"],
                    "hol_final_justification_s": x721["hol_final_justification_s"],
                    "kernel_peak_rss_kb": x721["kernel_peak_rss_kb"],
                    "tactic_gc_probes": x721["tactic_gc_probes"],
                    "minor_words_delta": x721["minor_words_delta"],
                    "major_words_delta": x721["major_words_delta"],
                    "source": "research/receipts/xcii721-sealed-check-profile.json#buckets/gc_stats",
                    "status": "informational",
                },
            ],
            "blockers": [
                "No same-workload like-for-like end-to-end sealed acceleration reaches the initial or stretch target; only the cross-scope component comparison reaches the initial target and it is below stretch (see observation rows).",
                "Matched single-obligation warm vs cold is slower (honest null for a single obligation).",
                "No large-scale sealed end-to-end benchmark exists.",
            ],
            "unmeasured": [
                "No x86 cold baseline paired with x86 warm capture.",
                "No development baseline paired with XCII.727 private tomont cold captures.",
            ],
            "honest_nulls": [
                "XCII.722 single-obligation warm vs cold is a null for a single obligation.",
                f"XCII.723 real {len(x723['real_batch_child_walls_s'])}-obligation batch has no measured serial batch baseline; only child overlap is reported.",
            ],
        }
    )

    # =====================================================================
    # 6. Multi-task throughput
    # =====================================================================
    t = targets["multi_task_throughput"]
    obs_multi = [
        make_observation(
            obs_id="xcii723_decode_batch_serial_vs_parallel",
            description=f"{x723['job_count']}-job sealed-clean decode/warm-child demo: serial vs bounded parallel batch",
            workload_class="decode_warm_child_demo",
            scope="warm_child_batch",
            scope_qualifier=(
                f"{x723['max_workers']} worker budget, max_active {x723['max_active']}, "
                f"{x723['job_count']}-job deterministic decode/warm/mutate/scratch/alloc suite; repeated parallel digest identical"
            ),
            like_for_like=True,
            baseline=point(
                value=x723["serial_wall_s"],
                unit="s",
                samples=1,
                source="research/receipts/xcii723-bounded-parallel-sealed-batch.md#serial_wall_s",
                label=f"serial {x723['job_count']}-job batch",
            ),
            current=point(
                value=x723["parallel_wall_s"],
                unit="s",
                samples=1,
                source="research/receipts/xcii723-bounded-parallel-sealed-batch.md#parallel_wall_s",
                label=f"parallel {x723['job_count']}-job batch",
            ),
            targets=t,
            derived_ratio=x723["speedup_serial_over_parallel"],
            notes=[
                f"Reported speedup_serial_over_parallel={x723['speedup_serial_over_parallel']}x; second parallel repeat wall {x723['parallel2_wall_s']} s; max_active={x723['max_active']}, interval_overlap={x723['interval_overlap']}.",
                "Demo children are decode/warm-child jobs, not full kernel obligations.",
            ],
            extra={
                "job_count": x723["job_count"],
                "max_workers": x723["max_workers"],
                "max_active": x723["max_active"],
                "interval_overlap": x723["interval_overlap"],
                "parallel2_wall_s": x723["parallel2_wall_s"],
            },
        )
    ]
    metrics.append(
        {
            "metric": "multi_task_throughput",
            "label": "Multi-task throughput",
            "targets": t,
            "observations": obs_multi,
            "additional_measurements": [
                {
                    "id": "xcii723_real_two_obligation_batch_overlap",
                    "description": f"Real {len(x723['real_batch_child_walls_s'])}-obligation arm.bignum_add batch: sum(child walls)/batch wall derived overlap",
                    "child_walls_s": x723["real_batch_child_walls_s"],
                    "sum_child_walls_s": round(sum(x723["real_batch_child_walls_s"]), 6),
                    "batch_wall_s": x723["real_batch_wall_s"],
                    "derived_overlap_ratio": round(
                        sum(x723["real_batch_child_walls_s"]) / x723["real_batch_wall_s"], 6
                    ),
                    "max_workers": x723["real_batch_max_workers"],
                    "source": "research/receipts/xcii723-bounded-parallel-sealed-batch.md#real two-obligation batch demo",
                    "status": "informational_no_serial_batch_baseline",
                },
            ],
            "blockers": [
                f"Initial {t['initial']:g}x target is not reached by the measured {x723['job_count']}-job decode demo: {x723['speedup_serial_over_parallel']}x (gap {round(t['initial'] - x723['speedup_serial_over_parallel'], 6)}x).",
                f"Stretch {t['stretch']:g}x is not attempted; worker pool is bounded to {x723['max_workers']} on this host by the stated {x723['memory_budget_gb']:g} GiB budget and {x723['per_worker_memory_gb']:g} GiB per-worker limit, with hard max {x723['hard_max_workers']}.",
                f"No x86 batch throughput timing is measured; real {len(x723['real_batch_child_walls_s'])}-obligation batch has no serial batch baseline.",
            ],
            "unmeasured": [
                f"No full-kernel-obligation parallel throughput benchmark (the {x723['job_count']}-job serial/parallel demo uses decode/warm children).",
                f"No measurement above {x723['max_workers']} workers or at the {t['stretch']:g}x target scale.",
            ],
            "honest_nulls": [
                f"Real {len(x723['real_batch_child_walls_s'])}-obligation batch concurrency is only derived from child walls vs batch wall, not a measured serial-vs-parallel ratio.",
                f"No claim is made that {x723['max_workers']} workers is a hardware limit; it is the configured memory-budget limit on this host.",
            ],
        }
    )

    # Summaries for each metric.
    for metric in metrics:
        observations = metric["observations"]
        targets_m = metric["targets"]
        like = [obs for obs in observations if obs["scope"]["like_for_like"]]
        by_class: dict[str, list[dict]] = {}
        for obs in observations:
            by_class.setdefault(obs["workload_class"], []).append(obs)
        metric["summary"] = {
            "status_best_like_for_like": best_status(like),
            "status_best_any_scope": best_status(observations),
            "initial_met_like_for_like": any(
                obs["status"] in ("achieved_initial", "achieved_stretch") for obs in like
            ),
            "stretch_met_like_for_like": any(obs["status"] == "achieved_stretch" for obs in like),
            "initial_met_any_scope": any(
                obs["status"] in ("achieved_initial", "achieved_stretch") for obs in observations
            ),
            "stretch_met_any_scope": any(obs["status"] == "achieved_stretch" for obs in observations),
            "status_counts": {
                status: sum(1 for obs in observations if obs["status"] == status)
                for status in sorted(STATUS_RANK)
            },
            "status_by_workload_class": {
                cls: best_status(items) for cls, items in sorted(by_class.items())
            },
        }

    # =====================================================================
    # Algorithm / literature baselines (no external code import or perf claim)
    # =====================================================================
    algorithm_baselines = [
        {
            "family": "Markowitz sparse rational elimination",
            "implementation_status": "implemented_in_repo_and_measured",
            "implementation": "tools/sparse_linear_cert.rs",
            "measured_evidence": [
                "research/receipts/xcii733-sparse-linear-benchmark.json",
                "research/receipts/xcii733-adaptive-sparse-linear-certificate.md",
            ],
            "external_code_imported": False,
            "external_performance_claimed": False,
            "notes": "Measured against committed legacy finder and internal variants in XCII.733; isolated tool medians, no HOL/kernel claim.",
        },
        {
            "family": "Bareiss fraction-free elimination",
            "implementation_status": "implemented_in_repo_and_measured",
            "implementation": "tools/sparse_linear_cert.rs",
            "measured_evidence": [
                "research/receipts/xcii733-sparse-linear-benchmark.json",
                "research/receipts/xcii733-adaptive-sparse-linear-certificate.md",
            ],
            "external_code_imported": False,
            "external_performance_claimed": False,
            "notes": "Measured in XCII.733; slower than legacy on the committed montmul_n4 fixture and faster than legacy on the synthetic stress fixtures. No external Bareiss library used.",
        },
        {
            "family": "Dense exact rational Gaussian elimination (internal naive baseline)",
            "implementation_status": "implemented_in_repo_and_measured_internal_baseline",
            "implementation": "tools/sparse_linear_cert.rs",
            "measured_evidence": [
                "research/receipts/xcii733-sparse-linear-benchmark.json",
            ],
            "external_code_imported": False,
            "external_performance_claimed": False,
            "notes": "Internal naive baseline, not a historical committed dense implementation (stated in XCII.733).",
        },
        {
            "family": "Modular elimination + CRT/rational reconstruction",
            "implementation_status": "implemented_in_repo_and_measured",
            "implementation": "tools/sparse_linear_cert.rs",
            "measured_evidence": [
                "research/receipts/xcii733-sparse-linear-benchmark.json",
                "research/receipts/xcii733-adaptive-sparse-linear-certificate.md",
            ],
            "external_code_imported": False,
            "external_performance_claimed": False,
            "notes": "Speculative modular path is always checked by exact rational residual verification. Distinct from Dixon p-adic lifting; no p-adic lifting is implemented or benchmarked.",
        },
        {
            "family": "Dixon p-adic lifting",
            "implementation_status": "reference_only_not_implemented_or_measured",
            "implementation": None,
            "measured_evidence": [],
            "external_code_imported": False,
            "external_performance_claimed": False,
            "notes": "No implementation, imported code, or measured comparison in this repository; listed only as a literature/algorithm reference.",
        },
        {
            "family": "Wiedemann / block Wiedemann black-box linear algebra",
            "implementation_status": "reference_only_not_implemented_or_measured",
            "implementation": None,
            "measured_evidence": [],
            "external_code_imported": False,
            "external_performance_claimed": False,
            "notes": "No implementation, imported code, or measured comparison; listed only as a literature/algorithm reference.",
        },
        {
            "family": "LinBox / FLINT / GMP / M4RI",
            "implementation_status": "reference_only_not_imported_or_benchmarked",
            "implementation": None,
            "measured_evidence": [],
            "external_code_imported": False,
            "external_performance_claimed": False,
            "notes": "Not imported, not inspected, and not benchmarked here; no external performance is claimed.",
        },
        {
            "family": "Equality saturation / egg",
            "implementation_status": "reference_only_not_benchmarked_in_this_report",
            "implementation": None,
            "measured_evidence": [],
            "external_code_imported": False,
            "external_performance_claimed": False,
            "notes": "No e-graph/equality-saturation performance benchmark is included; listed only as a literature reference without external performance claims.",
        },
        {
            "family": "Verified computation (exact native/certificate checking)",
            "implementation_status": "implemented_in_repo_and_measured_internal",
            "implementation": "tools/native_arith_check.rs; tools/sparse_linear_cert.rs exact residual verifier",
            "measured_evidence": [
                "research/receipts/xcii730-native-arith-certificate-check.md",
                "research/receipts/xcii733-sparse-linear-benchmark.json",
                "research/receipts/xcii735-sealed-performance-gate-report.json",
            ],
            "external_code_imported": False,
            "external_performance_claimed": False,
            "notes": f"Internal exact verification measured (XCII.730 median {x730['native_verify']['median_ms']} ms per CLI verify; XCII.733 exact replay; XCII.735 independent gate verification). No external verified-computation system imported or benchmarked.",
        },
    ]

    p739 = json.loads(texts["research/axis-a/lifecycle-perf-receipt.json"])
    runs739 = {run["id"]: run for run in p739["runs"]}
    sparse739 = {
        metric["metric"]: metric
        for metric in runs739["fold4_sparse_linear_cert"]["metrics"]
    }
    incremental739 = {
        metric["metric"]: metric
        for metric in runs739["fold4_missing_terminal_incremental_dsfb"]["metrics"]
    }
    x739 = {
        "sparse_measured_stages": sum(
            1
            for stage in runs739["fold4_sparse_linear_cert"]["stages"]
            if stage["status"] == "measured"
        ),
        "incremental_measured_stages": sum(
            1
            for stage in runs739["fold4_missing_terminal_incremental_dsfb"]["stages"]
            if stage["status"] == "measured"
        ),
        "xcii721_partial_stages": sum(
            1
            for stage in runs739["xcii721_sealed_check_profile_reuse"]["stages"]
            if stage["status"] == "partial"
        ),
        "matrix_density_fold4": sparse739["matrix_density"]["value"],
        "fill_ins_fold4": sparse739["fill_ins"]["value"],
        "certificate_coefficient_bit_length_max": sparse739[
            "certificate_coefficient_bit_length_max"
        ]["value"],
        "certificate_bytes": sparse739["certificate_bytes"]["value"],
        "incremental_ops_total_terms": incremental739["ops_total_terms"]["value"],
        "cache_misses_status": sparse739["cache_misses"]["status"],
        "tool_availability_recorded": len(p739["tool_availability"]),
    }

    related_measurements = [
        {
            "id": "xcii724_instruction_effect_cache",
            "receipt": "XCII.724",
            "summary": f"instruction-effect hit rate and unchanged-prefix reuse on {len(x724['objects'])} real committed objects",
            "values": {
                "effect_hit_rate_total": x724["totals"]["rates"]["effect_hit_rate"],
                "prefix_routine_hit_rate_total": x724["totals"]["rates"]["prefix_routine_hit_rate"],
                "prefix_step_reuse_rate_total": x724["totals"]["rates"]["prefix_step_reuse_rate"],
                "pass2_prefix_step_reuse_rate": x724_pass2["rates"]["prefix_step_reuse_rate"],
                "effect_lookups": x724["totals"]["stats"]["effect_lookups"],
                "effect_hits": x724["totals"]["stats"]["effect_hits"],
                "effect_decoder_calls": x724["totals"]["stats"]["effect_decoder_calls"],
                "equivalence_ok": x724["equivalence_ok"],
            },
            "source": "research/receipts/xcii724-instruction-sim-cache-report.json",
            "scope": "isolated cache layer; not wired into kernel replay",
        },
        {
            "id": "xcii725_lemma_cache",
            "receipt": "XCII.725",
            "summary": "isolated lemma/obligation re-check reuse and incremental affected counts",
            "values": x725["reuse_savings"],
            "source": "research/receipts/xcii725-lemma-cache-demo-report.json",
            "scope": "isolated deterministic local re-checker; not relationship discovery or kernel proof",
        },
        {
            "id": "xcii729_width_generic",
            "receipt": "XCII.729",
            "summary": "width-generic instantiation proof-cost and timed-load speedups",
            "values": {
                "family_proof_x": x729["speedups"]["family_proof_x"],
                "total_proof_x": x729["speedups"]["total_proof_x"],
                "timed_load_x": x729["speedups"]["timed_load_x"],
                "family_before_s": x729["baseline"]["family_sum_s"],
                "family_after_s": x729["after"]["generic_family_sum_s"],
                "total_before_s": x729["baseline"]["proof_time_sum_s"],
                "total_after_s": x729["after"]["proof_time_sum_s"],
                "load_before_s": x729["baseline"]["timed_load_cap_elapsed_s"],
                "load_after_s": x729["after"]["timed_load_cap_elapsed_s"],
            },
            "source": "research/receipts/xcii729-width-generic-instantiation.json",
            "scope": "before/after proof-library instrumentation, not full sealed capture startup",
        },
        {
            "id": "xcii731_counterexample_search",
            "receipt": "XCII.731",
            "summary": "pre-kernel concrete counterexample detection/search timing",
            "values": x731,
            "source": "research/receipts/xcii731-concrete-counterexample-failure-memory.md",
            "scope": "ARM64 subset concrete model, bounded search; not a kernel speedup claim",
        },
        {
            "id": "xcii732_firing_control",
            "receipt": "XCII.732",
            "summary": "cached vs uncached firing control identical verdict rows",
            "values": x732["summary"],
            "source": "research/receipts/xcii732-sealed-safe-acceleration-firing-control.json",
            "scope": "equivalence control, not performance speedup",
        },
        {
            "id": "xcii739_lifecycle_instrumentation",
            "receipt": "XCII.739",
            "summary": (
                "stage-level lifecycle performance receipt: XCII.721 profile reuse plus two "
                "measured standalone-tool probe runs with allocation counts, matrix density, "
                "elimination fill-in, exact coefficient bit lengths, certificate sizes and "
                "honest tool-availability/cache-miss unmeasured labels"
            ),
            "values": x739,
            "source": "research/axis-a/lifecycle-perf-receipt.json",
            "scope": "isolated standalone-tool instrumentation (sparse_linear_cert + incremental_dsfb on committed fixtures) and reused XCII.721 profile; not HOL/kernel timing",
        },
        {
            "id": "xcii735_gate_statistics",
            "receipt": "XCII.735",
            "summary": f"gate {len(p735['fields'])}-field result and paired improvement statistics",
            "values": {
                "gate_ok": x735["gate_ok"],
                "gate_passed": x735["gate_passed"],
                "gate_no_claim": x735["gate_no_claim"],
                "gate_failed": x735["gate_failed"],
                "paired_samples": x735["paired_samples"],
                "paired_median_speedup": x735["paired_median_speedup"],
                "paired_min_speedup": x735["paired_min_speedup"],
                "paired_max_speedup": x735["paired_max_speedup"],
                "sign_test_p": x735["sign_test_p"],
                "ops_terms_optimized": x735["ops_terms_optimized"],
                "ops_terms_baseline": x735["ops_terms_baseline"],
                "ops_reduction_factor": x735["ops_reduction_factor"],
            },
            "source": "research/receipts/xcii735-sealed-performance-gate-report.json",
            "scope": "isolated incremental-DSFB tool on committed logical fixture",
        },
    ]

    document = {
        "schema": SCHEMA,
        "task": "T11.116.17",
        "receipt": "XCII.736",
        "generated_by": "tools/performance_ambitions_report.py",
        "definitions": {
            "speedup": "baseline_measurement / current_measurement (higher is better)",
            "memory_reduction_fraction": "(baseline - current) / baseline (higher is better)",
            "like_for_like": (
                "same workload, same measurement scope and same component; non-like-for-like "
                "comparisons are reported with explicit scope qualifiers and do not establish a matched target"
            ),
            "status": [
                "achieved_stretch",
                "achieved_initial",
                "gap",
                "null",
                "unmeasured",
                "blocked",
            ],
        },
        "targets_source": {
            "path": "TODO.md",
            "task": "T11.116.17",
            "sha256": sha256_text(todo_text),
            "targets": targets,
        },
        "provenance": provenance,
        "metrics": metrics,
        "algorithm_and_literature_baselines": algorithm_baselines,
        "related_measurements": related_measurements,
        "limits": [
            "Aggregates existing committed measurements only; no new performance run was executed and no unmeasured number is imputed.",
            "Isolated Rust/Python/tool timings are not HOL Light or kernel timings; no HOL/kernel speedup is claimed.",
            "Non-like-for-like cross-scope comparisons (different task, helper set, process scope or receipt run) are labelled and do not establish matched targets.",
            "Internal prototype baselines (full_recompute, dense rational, own fixed vectors) are not historical committed solvers or external libraries.",
            "No external code (LinBox/FLINT/GMP/M4RI/egg, Wiedemann, Dixon p-adic, etc.) was imported, inspected or benchmarked; no external performance is claimed.",
            "Peak memory values are per-process VmHWM where stated, not aggregate tree memory; cap.sh remains the process-tree safety control.",
            f"No coverage, reserve, admission, soundness, trusted-base or G3-closure claim is made; proof exposure log remains {exposure_log_lines} lines.",
            "Bibliographic literature names are references only; no network lookup was performed and no external citation verification is claimed here.",
        ],
    }

    markdown = render_markdown(document)
    return document, markdown


def render_markdown(document: dict) -> str:
    lines: list[str] = []
    add = lines.append
    add("# Performance ambitions against measured baselines")
    add("")
    add(
        f"Task `{document['task']}` / receipt `{document['receipt']}`. Generated by "
        f"`{document['generated_by']}` from committed repository files only; no timestamps, "
        "no hand-entered values, no network, no new benchmark run."
    )
    add("")
    add(
        "Maps existing actual measurements (XCII.721 profiling, XCII.722-735 receipts/tools and "
        "committed benchmarks) to the six initial/stretch targets stated in `TODO.md` T11.116.17. "
        "No coverage, reserve, admission, soundness, trusted-base, HOL/kernel-speedup or external-code "
        "performance claim is made."
    )
    add("")
    add("## Targets and provenance")
    add("")
    add(
        f"Targets parsed from `{document['targets_source']['path']}` "
        f"(sha256 `{document['targets_source']['sha256']}`)."
    )
    add("")
    add("| metric | initial | stretch |")
    add("|---|---:|---:|")
    for key in (
        "kernel_startup",
        "exact_certificate",
        "relationship_discovery",
        "peak_memory",
        "end_to_end_sealed",
        "multi_task_throughput",
    ):
        t = document["targets_source"]["targets"][key]
        if t["kind"] == "memory_reduction":
            init = f"-{t['initial_percent']:g}%"
            stretch = f"-{t['stretch_percent']:g}%"
        else:
            init = f"{t['initial']:g}x"
            stretch = f"{t['stretch']:g}x"
        add(f"| `{key}` | {init} | {stretch} |")
    add("")
    add("## Metric summary")
    add("")
    add(
        "Status is computed from the measured observations; `like-for-like` means same workload, "
        "scope and component. `best like-for-like` and `best any scope` are the highest status "
        "among the respective observation sets."
    )
    add("")
    add(
        "| metric | initial/stretch | best like-for-like | best any scope | initial met (like/any) | stretch met (like/any) | status by workload class |"
    )
    add("|---|---|---|---|---|---|---|")
    for metric in document["metrics"]:
        t = metric["targets"]
        if t["kind"] == "memory_reduction":
            target_text = f"-{t['initial_percent']:g}%/-{t['stretch_percent']:g}%"
        else:
            target_text = f"{t['initial']:g}x/{t['stretch']:g}x"
        s = metric["summary"]
        classes = "; ".join(
            f"{key}={value}" for key, value in s["status_by_workload_class"].items()
        )
        add(
            "| `{}` | {} | {} | {} | {}/{} | {}/{} | {} |".format(
                metric["metric"],
                target_text,
                s["status_best_like_for_like"],
                s["status_best_any_scope"],
                str(s["initial_met_like_for_like"]).lower(),
                str(s["initial_met_any_scope"]).lower(),
                str(s["stretch_met_like_for_like"]).lower(),
                str(s["stretch_met_any_scope"]).lower(),
                classes,
            )
        )
    add("")
    add("## Per-metric measurements")
    add("")
    for metric in document["metrics"]:
        add(f"### `{metric['metric']}` — {metric['label']}")
        add("")
        t = metric["targets"]
        if t["kind"] == "memory_reduction":
            add(
                f"Target: initial `-{t['initial_percent']:g}%`, stretch `-{t['stretch_percent']:g}%` "
                "reduction in peak memory."
            )
        else:
            add(f"Target: initial `{t['initial']:g}x`, stretch `{t['stretch']:g}x` speedup.")
        add("")
        add("| id | workload class | scope | like-for-like | baseline | current | measured ratio / reduction | samples | status | source |")
        add("|---|---|---|---|---:|---:|---:|---:|---|---|")
        for obs in metric["observations"]:
            b = obs["baseline"]
            c = obs["current"]
            b_text = f"{b['value']} {b['unit']}" if b else "—"
            c_text = f"{c['value']} {c['unit']}" if c else "—"
            if "speedup_ratio" in obs:
                ratio_text = f"{obs['speedup_ratio']}x"
            elif "reduction_percent" in obs:
                ratio_text = f"-{obs['reduction_percent']}% ({obs['reduction_fraction']})"
            else:
                ratio_text = "—"
            sample_bits = []
            if b and b.get("samples") is not None:
                sample_bits.append(f"base {b['samples']}")
            if c and c.get("samples") is not None:
                sample_bits.append(f"curr {c['samples']}")
            samples_text = ", ".join(sample_bits) if sample_bits else "—"
            source_paths = sorted(
                {
                    part.split("#", 1)[0]
                    for part in ([b["source"]] if b else []) + ([c["source"]] if c else [])
                }
            )
            add(
                "| `{}` | {} | {} | {} | {} | {} | {} | {} | `{}` | {} |".format(
                    obs["id"],
                    obs["workload_class"],
                    obs["scope"]["kind"],
                    str(obs["scope"]["like_for_like"]).lower(),
                    b_text,
                    c_text,
                    ratio_text,
                    samples_text,
                    obs["status"],
                    ", ".join(f"`{p}`" for p in source_paths),
                )
            )
        add("")
        add("Scope notes:")
        add("")
        for obs in metric["observations"]:
            add(f"- `{obs['id']}`: {obs['scope']['qualifier']}")
            for note in obs["notes"]:
                add(f"  - {note}")
        add("")
        if metric.get("additional_measurements"):
            add("Additional measured/informational items:")
            add("")
            for item in metric["additional_measurements"]:
                add(f"- `{item['id']}`: {item.get('description', '')} — `{item.get('status', 'informational')}` (source `{item.get('source', '')}`)")
            add("")
        if metric.get("blockers"):
            add("Gaps/blockers:")
            add("")
            for blocker in metric["blockers"]:
                add(f"- {blocker}")
            add("")
        if metric.get("unmeasured"):
            add("Unmeasured:")
            add("")
            for item in metric["unmeasured"]:
                add(f"- {item}")
            add("")
        if metric.get("honest_nulls"):
            add("Honest nulls:")
            add("")
            for item in metric["honest_nulls"]:
                add(f"- {item}")
            add("")

    add("## Algorithm and literature baselines")
    add("")
    add(
        "Comparative references only: no external code is imported, inspected or benchmarked, "
        "and no external performance is claimed. Internal implementations are measured only where "
        "cited."
    )
    add("")
    add("| family | implementation | measured evidence | external code imported | external performance claimed | notes |")
    add("|---|---|---|---|---|---|")
    for row in document["algorithm_and_literature_baselines"]:
        evidence = ", ".join(f"`{p}`" for p in row["measured_evidence"]) or "—"
        add(
            "| {} | {} | {} | {} | {} | {} |".format(
                row["family"],
                f"`{row['implementation']}`" if row["implementation"] else "reference only",
                evidence,
                str(row["external_code_imported"]).lower(),
                str(row["external_performance_claimed"]).lower(),
                row["notes"],
            )
        )
    add("")
    add("## Related measurements (not target metrics)")
    add("")
    add("| id | receipt | summary | values | source | scope |")
    add("|---|---|---|---|---|---|")
    for item in document["related_measurements"]:
        values = json.dumps(item["values"], sort_keys=True)
        add(
            "| `{}` | {} | {} | `{}` | `{}` | {} |".format(
                item["id"], item["receipt"], item["summary"], values, item["source"], item["scope"]
            )
        )
    add("")
    add("## Provenance")
    add("")
    add("| path | role | bytes | sha256 |")
    add("|---|---|---:|---|")
    for item in document["provenance"]:
        add(
            f"| `{item['path']}` | {item['role']} | {item['bytes']} | `{item['sha256']}` |"
        )
    add("")
    add("## Limits")
    add("")
    for item in document["limits"]:
        add(f"- {item}")
    add("")
    add("## Reproduce")
    add("")
    add("```text")
    add("$ python3 tools/performance_ambitions_report.py --check")
    add("$ python3 -m unittest tests.test_performance_ambitions_report -v")
    add("```")
    add("")
    return "\n".join(lines)


def write_atomic(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_name(path.name + ".tmp")
    temporary.write_text(text, encoding="utf-8")
    temporary.replace(path)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument("--out-json", type=Path, default=None)
    parser.add_argument("--out-md", type=Path, default=None)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args(argv)

    root = args.root.resolve()
    out_json = args.out_json.resolve() if args.out_json else root / DEFAULT_JSON_REL
    out_md = args.out_md.resolve() if args.out_md else root / DEFAULT_MD_REL
    try:
        document, markdown = build_document(root)
    except ReportError as error:
        print(f"performance_ambitions_report: {error}", file=sys.stderr)
        return 2
    json_text = json.dumps(document, indent=2, sort_keys=True) + "\n"
    if args.check:
        problems = []
        for path, expected, kind in ((out_json, json_text, "json"), (out_md, markdown, "md")):
            if not path.is_file():
                problems.append(f"missing {kind} output: {path}")
                continue
            if path.read_text(encoding="utf-8") != expected:
                problems.append(f"drift in {kind} output: {path}")
        if problems:
            for problem in problems:
                print(f"performance_ambitions_report: {problem}", file=sys.stderr)
            return 1
        statuses = ", ".join(
            f"{metric['metric']}={metric['summary']['status_best_like_for_like']}"
            for metric in document["metrics"]
        )
        print(f"performance_ambitions_report: check=ok metrics={len(document['metrics'])} {statuses}")
        return 0
    write_atomic(out_json, json_text)
    write_atomic(out_md, markdown)
    print(
        f"performance_ambitions_report: wrote {out_json.relative_to(root)} "
        f"({len(json_text.encode('utf-8'))} bytes)"
    )
    print(
        f"performance_ambitions_report: wrote {out_md.relative_to(root)} "
        f"({len(markdown.encode('utf-8'))} bytes)"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
