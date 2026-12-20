#!/usr/bin/env python3
"""Permanent failed-construction scaling benchmark (T11.126.6).

Runs bounded failed bridge-certificate constructions in the pinned HOL Light
kernel at N in {1, 10, 100, 1000, 10000}, mixed successful/failed
constructions (retained and dropped controls), and repeated immutable
snapshot restoration.  Every failed construction goes through the shipped
`fwd_prove_imps` dispatcher in the verbatim `FWD_CERT_STANDALONE` block of
`tools/bridge_fwd_mont.ml` and fails closed with a bounded `FWD_CERT_NOMATCH`
message; every success is a real kernel-checked theorem (no hypotheses,
stacked-implication conclusion, axiom stamps in [1;2;3], MP reaches the goal).

Measurements come from two sources:
  * the compact per-step FCB_STEP lines emitted by
    tests/failed_construction_benchmark_driver.ml (live/reserved heap, RSS,
    cumulative allocations, elapsed, construction node count, failure prefix),
  * the existing `tools/tomont_memory_probe.ml` TEK_MEM checkpoints (GC
    live/full-live, reserved heap, RSS, unique/total term node counts and
    bytes for retained mathematical knowledge).

The benchmark distinguishes legitimate knowledge growth (retained successful
theorems) from abandoned-construction growth using a matched drop control at
the same N, and reports a linear slope/boundedness gate with declared
tolerances.  It never reads answer text or protected proof paths, and never
touches the network or pinned/frozen evidence.

Usage:
    python3 tools/failed_construction_benchmark.py --out .bench/t11_126_6/report.json

The HOL Light session is launched through `tools/cap.sh` (default 4G) unless
`--parse-only` is used.  The tool prints a compact table and exits 0 on a
passing gate, 3 on a gate failure, 2 on a runner/parse error.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import re
import subprocess
import sys
import time
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parent.parent
HOL = ROOT / ".bench" / "hol-light-stamp3"
CAP = ROOT / "tools" / "cap.sh"
PROBE = ROOT / "tools" / "tomont_memory_probe.ml"
BRIDGE_FWD = ROOT / "tools" / "bridge_fwd_mont.ml"
SHIM = ROOT / "tests" / "bridge_fwd_cert_shim.ml"
DRIVER = ROOT / "tests" / "failed_construction_benchmark_driver.ml"

SCHEMA = "tekmerion.failed-construction-benchmark/v1"
DEFAULT_NS = [1, 10, 100, 1000, 10000]
DEFAULT_MIXED_NS = [10, 100, 1000, 10000]
DEFAULT_RESTORE_ITERATIONS = 100
EXPECTED_FAIL_PREFIX = "FWD_CERT_NOMATCH"

# Declared tolerances (bytes).  The gate fails closed if abandoned
# construction state (post-full-GC live heap growth after all failures are
# unreachable, or after restoration) exceeds these bounds.  Legitimate
# retained knowledge in the mixed-retain control is expected to grow and is
# checked separately against its retained theorem count/node bytes.
TOLERANCES = {
    "max_live_bytes_per_failure": 512,
    "max_total_live_bytes": 2 * 1024 * 1024,
    "max_fail_message_bytes": 1024,
    "max_restore_slope_bytes_per_cycle": 512,
    "max_restore_abs_delta_bytes": 2 * 1024 * 1024,
    "max_legit_bytes_per_retained_theorem": 4 * 1024 * 1024,
}

ALLOWED_FAIL_PREFIXES = {
    "FWD_CERT_NOMATCH",
    "FWD_ARITH_GUARD",
    "FWD_UNCERTIFIABLE_ATOM",
    "FWD_WORD_OP_REFUSED",
    "FWD_SPLIT_LIMIT",
    "FWD_CERT",
    "FWD_REAL",
    "BRIDGE_FWD_MONT_REF_TAC",
}


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    return sha256_bytes(path.read_bytes())


def extract_named_block(text: str, name: str) -> str:
    begin = f"(* BEGIN {name} *)"
    end = f"(* END {name} *)"
    if text.count(begin) != 1 or text.count(end) != 1:
        raise ValueError(f"block markers not unique: {name}")
    a = text.index(begin) + len(begin)
    b = text.index(end)
    if b <= a:
        raise ValueError(f"block markers out of order: {name}")
    return text[a:b]


def parse_kv_line(line: str, prefix: str = "") -> dict[str, Any]:
    body = line[len(prefix):] if prefix and line.startswith(prefix) else line
    rec: dict[str, Any] = {}
    for token in body.split():
        if "=" not in token:
            continue
        key, value = token.split("=", 1)
        if re.fullmatch(r"-?[0-9]+", value):
            rec[key] = int(value)
        else:
            try:
                rec[key] = float(value)
            except ValueError:
                rec[key] = value
    return rec


MARKERS = (
    "TEK_MEM ",
    "FCB_BEGIN ",
    "FCB_CASE_BEGIN ",
    "FCB_STEP ",
    "FCB_CASE_END ",
    "FCB_RESTORE_VERIFIED ",
    "FCB_DONE ",
    "FCB_ERROR ",
    "cap.sh: preflight ",
    "cap.sh: group=",
)


def marker_tail(line: str, marker: str) -> str | None:
    """Return text after marker even if the HOL toplevel prompt precedes it."""
    idx = line.find(marker)
    if idx < 0:
        return None
    prefix = line[:idx]
    if prefix.strip() not in ("", "#"):
        # The HOL prompt and preceding output can both appear on one line.
        if not prefix.rstrip().endswith("#"):
            return None
    return line[idx:]


def parse_log_text(text: str) -> dict[str, Any]:
    """Parse FCB protocol lines and TEK_MEM probe checkpoints."""
    begin: dict[str, Any] | None = None
    done: dict[str, Any] | None = None
    errors: list[str] = []
    case_begins: dict[str, dict[str, Any]] = {}
    case_ends: dict[str, dict[str, Any]] = {}
    steps: list[dict[str, Any]] = []
    probe: dict[str, dict[str, Any]] = {}
    restore_verified: dict[str, dict[str, Any]] = {}
    cap_preflight: dict[str, Any] = {}
    cap_summary: dict[str, Any] | None = None
    for line in text.splitlines():
        for marker in MARKERS:
            tail = marker_tail(line, marker)
            if tail is None:
                continue
            if marker == "TEK_MEM ":
                rec = parse_kv_line(tail, marker)
                label = rec.get("label")
                if isinstance(label, str):
                    probe[label] = rec
            elif marker == "FCB_BEGIN ":
                begin = parse_kv_line(tail, marker)
            elif marker == "FCB_CASE_BEGIN ":
                rec = parse_kv_line(tail, marker)
                case_begins[str(rec.get("case"))] = rec
            elif marker == "FCB_STEP ":
                steps.append(parse_kv_line(tail, marker))
            elif marker == "FCB_CASE_END ":
                rec = parse_kv_line(tail, marker)
                case_ends[str(rec.get("case"))] = rec
            elif marker == "FCB_RESTORE_VERIFIED ":
                rec = parse_kv_line(tail, marker)
                restore_verified[str(rec.get("case"))] = rec
            elif marker == "FCB_DONE ":
                done = parse_kv_line(tail, marker)
            elif marker == "FCB_ERROR ":
                errors.append(tail[len("FCB_ERROR "):].strip())
            elif marker == "cap.sh: preflight ":
                cap_preflight = parse_kv_line(tail, marker)
            elif marker == "cap.sh: group=":
                cap_summary = parse_kv_line(tail[7:], "")
            break
    return {
        "begin": begin,
        "done": done,
        "errors": errors,
        "case_begins": case_begins,
        "case_ends": case_ends,
        "steps": steps,
        "probe": probe,
        "restore_verified": restore_verified,
        "cap_preflight": cap_preflight,
        "cap_summary": cap_summary,
    }


def linear_regression(xs: list[float], ys: list[float]) -> dict[str, float]:
    n = len(xs)
    if n != len(ys):
        raise ValueError("regression length mismatch")
    if n == 0:
        return {"n": 0, "slope": 0.0, "intercept": 0.0, "r2": 0.0}
    if n == 1:
        return {"n": 1, "slope": 0.0, "intercept": float(ys[0]), "r2": 0.0}
    mx = sum(xs) / n
    my = sum(ys) / n
    sxx = sum((x - mx) ** 2 for x in xs)
    sxy = sum((x - mx) * (y - my) for x, y in zip(xs, ys))
    syy = sum((y - my) ** 2 for y in ys)
    if sxx == 0:
        slope = 0.0
        intercept = my
        r2 = 1.0 if syy == 0 else 0.0
    else:
        slope = sxy / sxx
        intercept = my - slope * mx
        r2 = (sxy * sxy / (sxx * syy)) if syy > 0 else 1.0
    return {
        "n": n,
        "slope": float(slope),
        "intercept": float(intercept),
        "r2": float(r2),
    }


def _int(rec: dict[str, Any], key: str, default: int = 0) -> int:
    value = rec.get(key, default)
    if isinstance(value, bool) or not isinstance(value, int):
        return default
    return value


def _float(rec: dict[str, Any], key: str, default: float = 0.0) -> float:
    value = rec.get(key, default)
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        return default
    v = float(value)
    return v if math.isfinite(v) else default


def _probe_subset(rec: dict[str, Any] | None) -> dict[str, Any] | None:
    if not rec:
        return None
    keys = (
        "label",
        "seq",
        "wall_s",
        "gc_live_bytes",
        "gc_full_live_bytes",
        "gc_heap_words",
        "gc_top_heap_words",
        "gc_alloc_bytes",
        "gc_major_collections",
        "rss_kb",
        "vmhwm_kb",
        "roots",
        "unique_nodes",
        "total_nodes",
        "unique_node_bytes",
        "tree_node_bytes",
        "sharing_ratio",
        "max_term_depth",
        "truncated",
    )
    return {k: rec[k] for k in keys if k in rec}


def analyze_log(parsed: dict[str, Any]) -> dict[str, Any]:
    begin = parsed.get("begin") or {}
    done = parsed.get("done") or {}
    steps = parsed.get("steps") or []
    case_begins = parsed.get("case_begins") or {}
    case_ends = parsed.get("case_ends") or {}
    probe = parsed.get("probe") or {}

    by_case: dict[str, list[dict[str, Any]]] = {}
    for step in steps:
        case = str(step.get("case", ""))
        by_case.setdefault(case, []).append(step)

    cases: dict[str, Any] = {}
    for case, end in case_ends.items():
        csteps = by_case.get(case, [])
        cb = case_begins.get(case, {})
        kind = str(end.get("kind", cb.get("kind", "")))
        begin_live = _int(cb, "baseline_live_bytes")
        end_live = _int(end, "end_live_bytes")
        fail_prefix_counts: dict[str, int] = {}
        max_fail_len = 0
        success_checked = 0
        success_total = 0
        restore_steps: list[dict[str, Any]] = []
        fail_total = 0
        failure_steps_ok = True
        for step in csteps:
            feature = str(step.get("feature", ""))
            prefix = str(step.get("fail_prefix", ""))
            if feature == "failed_construction":
                fail_total += 1
                fail_prefix_counts[prefix] = fail_prefix_counts.get(prefix, 0) + 1
                max_fail_len = max(max_fail_len, _int(step, "fail_msg_len"))
                if prefix not in ALLOWED_FAIL_PREFIXES or _int(step, "fail_msg_len") > TOLERANCES["max_fail_message_bytes"]:
                    failure_steps_ok = False
            elif feature == "success":
                success_total += 1
                success_checked += _int(step, "success_checked")
            elif feature == "snapshot_restore":
                restore_steps.append(step)
        probe_begin = _probe_subset(probe.get(f"fcb:{case}:begin"))
        probe_end = _probe_subset(probe.get(f"fcb:{case}:end"))
        summary = {
            "case": case,
            "kind": kind,
            "n": _int(end, "n"),
            "steps": _int(end, "steps"),
            "fail_count": _int(end, "fail_count"),
            "success_count": _int(end, "success_count"),
            "restore_count": _int(end, "restore_count"),
            "fail_prefix_counts": fail_prefix_counts,
            "max_fail_msg_len": max_fail_len,
            "failure_steps_classified": failure_steps_ok,
            "success_checked": success_checked,
            "success_total": success_total,
            "fail_class_bad": _int(end, "fail_class_bad"),
            "success_bad": _int(end, "success_bad"),
            "begin_live_bytes": begin_live,
            "end_live_bytes": end_live,
            "live_delta_bytes": end_live - begin_live,
            "begin_heap_bytes": _int(cb, "baseline_heap_bytes"),
            "end_heap_bytes": _int(end, "end_heap_bytes"),
            "begin_top_heap_bytes": _int(cb, "baseline_top_heap_bytes"),
            "end_top_heap_bytes": _int(end, "end_top_heap_bytes"),
            "begin_rss_kb": _int(cb, "baseline_rss_kb"),
            "end_rss_kb": _int(end, "end_rss_kb"),
            "end_hwm_kb": _int(end, "end_hwm_kb"),
            "peak_live_bytes": max(
                (_int(s, "peak_live_bytes") for s in csteps), default=begin_live
            ),
            "max_post_live_bytes": max(
                (_int(s, "post_live_bytes") for s in csteps), default=begin_live
            ),
            "max_post_full_live_bytes": max(
                (_int(s, "post_full_live_bytes") for s in csteps if _int(s, "post_full_live_bytes") >= 0),
                default=begin_live,
            ),
            "max_rss_kb": max(
                (_int(s, "post_rss_kb") for s in csteps), default=_int(cb, "baseline_rss_kb")
            ),
            "max_hwm_kb": max(
                (_int(s, "post_hwm_kb") for s in csteps), default=_int(cb, "baseline_hwm_kb")
            ),
            "max_heap_bytes": max(
                (_int(s, "heap_bytes") for s in csteps), default=_int(cb, "baseline_heap_bytes")
            ),
            "max_top_heap_bytes": max(
                (_int(s, "top_heap_bytes") for s in csteps),
                default=_int(cb, "baseline_top_heap_bytes"),
            ),
            "end_alloc_bytes": _int(end, "end_alloc_bytes"),
            "case_alloc_bytes": _int(end, "case_alloc_bytes"),
            "elapsed_s": _float(end, "elapsed_s"),
            "reclaim_count": _int(end, "reclaim_count"),
            "retained_thms": _int(end, "retained_thms"),
            "retained_tree_nodes": _int(end, "retained_tree_nodes"),
            "snapshot_verified": _int(end, "snapshot_verified"),
            "probe_begin": probe_begin,
            "probe_end": probe_end,
            "probe_begin_roots": (probe_begin or {}).get("roots"),
            "probe_end_roots": (probe_end or {}).get("roots"),
        }
        if kind == "restore":
            restores = [s for s in restore_steps]
            post_live = [
                _int(s, "post_full_live_bytes")
                if _int(s, "post_full_live_bytes") >= 0
                else _int(s, "post_live_bytes")
                for s in restores
            ]
            deltas = [v - begin_live for v in post_live]
            restore_cycles = [float(_int(s, "step")) for s in restores]
            summary["restoration"] = {
                "restore_count": len(restores),
                "verified_count": sum(_int(s, "verified") for s in restores),
                "post_restore_live_bytes_min": min(post_live) if post_live else begin_live,
                "post_restore_live_bytes_max": max(post_live) if post_live else begin_live,
                "max_abs_delta_bytes": max((abs(d) for d in deltas), default=0),
                "max_delta_bytes": max(deltas, default=0),
                "min_delta_bytes": min(deltas, default=0),
                "slope_bytes_per_cycle": linear_regression(restore_cycles, post_live)["slope"],
                "r2": linear_regression(restore_cycles, post_live)["r2"],
                "mean_restore_elapsed_s": (
                    sum(_float(s, "elapsed_s") for s in restores) / len(restores)
                    if restores
                    else 0.0
                ),
                "max_restore_elapsed_s": max(
                    (_float(s, "elapsed_s") for s in restores), default=0.0
                ),
                "final_delta_bytes": deltas[-1] if deltas else 0,
                "post_restore_series": [
                    {
                        "cycle": _int(s, "step"),
                        "post_live_bytes": _int(s, "post_live_bytes"),
                        "delta_bytes": _int(s, "post_live_bytes") - begin_live,
                        "rss_kb": _int(s, "post_rss_kb"),
                        "elapsed_s": _float(s, "elapsed_s"),
                        "verified": _int(s, "verified"),
                    }
                    for s in restores
                ],
            }
        cases[case] = summary

    # Scaling for failed-only cases.
    fail_points = []
    for case, summary in cases.items():
        if summary["kind"] == "fail":
            fail_points.append(
                {
                    "case": case,
                    "n": summary["n"],
                    "live_delta_bytes": summary["live_delta_bytes"],
                    "peak_live_bytes": summary["peak_live_bytes"],
                    "max_rss_kb": summary["max_rss_kb"],
                    "max_top_heap_bytes": summary["max_top_heap_bytes"],
                    "case_alloc_bytes": summary["case_alloc_bytes"],
                    "elapsed_s": summary["elapsed_s"],
                }
            )
    fail_points.sort(key=lambda p: p["n"])
    fail_slope = linear_regression(
        [float(p["n"]) for p in fail_points],
        [float(p["live_delta_bytes"]) for p in fail_points],
    )
    fail_peak_slope = linear_regression(
        [float(p["n"]) for p in fail_points],
        [float(p["peak_live_bytes"]) for p in fail_points],
    )
    fail_elapsed_slope = linear_regression(
        [float(p["n"]) for p in fail_points],
        [float(p["elapsed_s"]) for p in fail_points],
    )
    fail_rss_slope = linear_regression(
        [float(p["n"]) for p in fail_points],
        [float(p["max_rss_kb"]) for p in fail_points],
    )

    mixed_pairs = []
    mixed_ns = sorted(
        {
            summary["n"]
            for summary in cases.values()
            if summary["kind"] in ("mixed_retain", "mixed_drop")
        }
    )
    for n in mixed_ns:
        retain = next(
            (s for s in cases.values() if s["kind"] == "mixed_retain" and s["n"] == n),
            None,
        )
        drop = next(
            (s for s in cases.values() if s["kind"] == "mixed_drop" and s["n"] == n),
            None,
        )
        if retain is None:
            continue
        entry: dict[str, Any] = {
            "n": n,
            "retained_thms": retain["retained_thms"],
            "retained_tree_nodes": retain["retained_tree_nodes"],
            "retain_live_delta_bytes": retain["live_delta_bytes"],
            "retain_peak_live_bytes": retain["peak_live_bytes"],
            "retain_elapsed_s": retain["elapsed_s"],
            "retain_probe_end": retain["probe_end"],
            "retain_probe_begin": retain["probe_begin"],
            "retain_probe_end_roots": retain.get("probe_end_roots"),
            "retain_probe_begin_roots": retain.get("probe_begin_roots"),
        }
        if retain["probe_end"] and retain["probe_begin"]:
            entry["probe_unique_nodes_delta"] = (
                _int(retain["probe_end"], "unique_nodes")
                - _int(retain["probe_begin"], "unique_nodes")
            )
            entry["probe_unique_node_bytes_delta"] = (
                _int(retain["probe_end"], "unique_node_bytes")
                - _int(retain["probe_begin"], "unique_node_bytes")
            )
        if drop is not None:
            delta = retain["live_delta_bytes"] - drop["live_delta_bytes"]
            entry["drop_live_delta_bytes"] = drop["live_delta_bytes"]
            entry["legit_growth_bytes"] = delta
            entry["abandoned_delta_bytes"] = drop["live_delta_bytes"]
            entry["legit_bytes_per_retained_theorem"] = (
                delta / retain["retained_thms"] if retain["retained_thms"] > 0 else None
            )
            entry["abandoned_bytes_per_step"] = (
                drop["live_delta_bytes"] / n if n > 0 else None
            )
        mixed_pairs.append(entry)

    mixed_drop_points = []
    for case, summary in cases.items():
        if summary["kind"] == "mixed_drop":
            mixed_drop_points.append(
                {
                    "case": case,
                    "n": summary["n"],
                    "steps": summary["steps"],
                    "live_delta_bytes": summary["live_delta_bytes"],
                    "peak_live_bytes": summary["peak_live_bytes"],
                    "max_rss_kb": summary["max_rss_kb"],
                    "elapsed_s": summary["elapsed_s"],
                }
            )
    mixed_drop_points.sort(key=lambda p: p["n"])
    mixed_drop_slope = linear_regression(
        [float(p["n"]) for p in mixed_drop_points],
        [float(p["live_delta_bytes"]) for p in mixed_drop_points],
    )

    mixed_retain_points = []
    for case, summary in cases.items():
        if summary["kind"] == "mixed_retain":
            mixed_retain_points.append(
                {
                    "case": case,
                    "n": summary["n"],
                    "retained_thms": summary["retained_thms"],
                    "retained_tree_nodes": summary["retained_tree_nodes"],
                    "live_delta_bytes": summary["live_delta_bytes"],
                    "probe_end_roots": summary.get("probe_end_roots"),
                    "legit_bytes_per_retained_theorem": (
                        summary["live_delta_bytes"] / summary["retained_thms"]
                        if summary["retained_thms"] > 0
                        else None
                    ),
                }
            )
    mixed_retain_points.sort(key=lambda p: p["n"])

    report = {
        "schema": SCHEMA,
        "begin": begin,
        "done": done,
        "errors": parsed.get("errors", []),
        "cap_preflight": parsed.get("cap_preflight", {}),
        "cap_summary": parsed.get("cap_summary"),
        "restore_verified": parsed.get("restore_verified", {}),
        "cases": cases,
        "scaling": {
            "failed_construction": {
                "points": fail_points,
                "slope_bytes_per_failure": fail_slope,
                "peak_live_slope": fail_peak_slope,
                "max_rss_kb_slope": fail_rss_slope,
                "elapsed_slope": fail_elapsed_slope,
                "max_delta_bytes": max(
                    (p["live_delta_bytes"] for p in fail_points), default=0
                ),
                "min_delta_bytes": min(
                    (p["live_delta_bytes"] for p in fail_points), default=0
                ),
            },
            "mixed_drop_control": {
                "points": mixed_drop_points,
                "slope_bytes_per_step": mixed_drop_slope,
                "max_delta_bytes": max(
                    (p["live_delta_bytes"] for p in mixed_drop_points), default=0
                ),
            },
            "mixed_retain": {
                "points": mixed_retain_points,
            },
            "abandoned_vs_legitimate": mixed_pairs,
        },
        "tolerances": dict(TOLERANCES),
        "expected_fail_prefix": EXPECTED_FAIL_PREFIX,
    }
    report["gate"] = evaluate_gate(report, TOLERANCES)
    return report


def evaluate_gate(report: dict[str, Any], tolerances: dict[str, float]) -> dict[str, Any]:
    failures: list[str] = []
    cfg = report.get("begin") or {}
    done = report.get("done") or {}
    if not cfg:
        failures.append("missing FCB_BEGIN (runner did not start)")
    if not done:
        failures.append("missing FCB_DONE (runner did not complete)")
    if done:
        if _int(done, "errors") != 0:
            failures.append(f"runner reported errors={done.get('errors')}")
        if _int(done, "kernel_fp_unchanged") != 1:
            failures.append("kernel fingerprint changed during benchmark")
    if report.get("errors"):
        failures.append(f"FCB_ERROR lines present ({len(report['errors'])})")

    cases = report.get("cases") or {}
    expected_ns = []
    if isinstance(cfg.get("n_list"), str):
        expected_ns = [int(x) for x in cfg["n_list"].split(",") if x.strip()]
    expected_mixed = []
    if isinstance(cfg.get("mixed_n_list"), str):
        expected_mixed = [int(x) for x in cfg["mixed_n_list"].split(",") if x.strip()]

    for n in expected_ns:
        case = f"fail_{n}"
        if case not in cases:
            failures.append(f"missing case {case}")
    for n in expected_mixed:
        for kind in ("mixed_retain", "mixed_drop"):
            matches = [s for s in cases.values() if s["kind"] == kind and s["n"] == n]
            if not matches:
                failures.append(f"missing {kind} case n={n}")

    tol_per = float(tolerances["max_live_bytes_per_failure"])
    tol_total = float(tolerances["max_total_live_bytes"])
    max_msg = int(tolerances["max_fail_message_bytes"])
    max_legit_per = float(tolerances["max_legit_bytes_per_retained_theorem"])

    for name, summary in cases.items():
        if summary["kind"] == "fail":
            n = max(1, summary["n"])
            allowed_delta = tol_total + tol_per * n
            if summary["live_delta_bytes"] > allowed_delta:
                failures.append(
                    f"{name}: retained live delta {summary['live_delta_bytes']} B > {allowed_delta:.0f} B"
                )
            if summary["fail_class_bad"] != 0 or not summary["failure_steps_classified"]:
                failures.append(f"{name}: failure classification/bound failed")
            if summary["fail_prefix_counts"].get(EXPECTED_FAIL_PREFIX, 0) != summary["fail_count"]:
                failures.append(
                    f"{name}: not all failures used {EXPECTED_FAIL_PREFIX}: {summary['fail_prefix_counts']}"
                )
            if summary["max_fail_msg_len"] > max_msg:
                failures.append(
                    f"{name}: failure message length {summary['max_fail_msg_len']} > {max_msg}"
                )
            if summary["success_bad"] != 0:
                failures.append(f"{name}: unexpected success_bad={summary['success_bad']}")
        elif summary["kind"] == "mixed_drop":
            n = max(1, summary["steps"])
            allowed_delta = tol_total + tol_per * n
            if summary["live_delta_bytes"] > allowed_delta:
                failures.append(
                    f"{name}: abandoned mixed-drop delta {summary['live_delta_bytes']} B > {allowed_delta:.0f} B"
                )
            if summary["fail_class_bad"] != 0 or not summary["failure_steps_classified"]:
                failures.append(f"{name}: failure classification/bound failed")
            if summary["success_bad"] != 0:
                failures.append(f"{name}: success verification failed")
            if summary["success_checked"] != summary["success_total"]:
                failures.append(
                    f"{name}: checked {summary['success_checked']}/{summary['success_total']} successes"
                )
        elif summary["kind"] == "mixed_retain":
            if summary["fail_class_bad"] != 0 or not summary["failure_steps_classified"]:
                failures.append(f"{name}: failure classification/bound failed")
            if summary["success_bad"] != 0:
                failures.append(f"{name}: success verification failed")
            if summary["success_checked"] != summary["success_total"]:
                failures.append(
                    f"{name}: checked {summary['success_checked']}/{summary['success_total']} successes"
                )
            if summary["retained_thms"] != summary["success_total"]:
                failures.append(
                    f"{name}: retained {summary['retained_thms']} != verified successes {summary['success_total']}"
                )
            if summary["retained_thms"] > 0:
                per = summary["live_delta_bytes"] / summary["retained_thms"]
                if per > max_legit_per:
                    failures.append(
                        f"{name}: legitimate growth {per:.0f} B/theorem > {max_legit_per:.0f} B/theorem"
                    )
        elif summary["kind"] == "restore":
            if summary["fail_class_bad"] != 0 or not summary["failure_steps_classified"]:
                failures.append(f"{name}: failure classification/bound failed")
            if summary["success_bad"] != 0:
                failures.append(f"{name}: success verification failed")
            if summary["success_checked"] != summary["success_total"]:
                failures.append(
                    f"{name}: checked {summary['success_checked']}/{summary['success_total']} successes"
                )
            rest = summary.get("restoration") or {}
            if summary["snapshot_verified"] != 1:
                failures.append(f"{name}: final snapshot verification failed")
            if rest.get("verified_count", 0) != rest.get("restore_count", 0):
                failures.append(
                    f"{name}: verified {rest.get('verified_count')}/{rest.get('restore_count')} restores"
                )
            if rest.get("max_abs_delta_bytes", 0) > tolerances["max_restore_abs_delta_bytes"]:
                failures.append(
                    f"{name}: post-restore |delta| {rest.get('max_abs_delta_bytes')} B > {tolerances['max_restore_abs_delta_bytes']:.0f} B"
                )
            if abs(rest.get("slope_bytes_per_cycle", 0.0)) > tolerances["max_restore_slope_bytes_per_cycle"]:
                failures.append(
                    f"{name}: post-restore slope {rest.get('slope_bytes_per_cycle'):.2f} B/cycle exceeds tolerance"
                )

    scaling = report.get("scaling") or {}
    fail_s = scaling.get("failed_construction") or {}
    slope = _float(fail_s.get("slope_bytes_per_failure") or {}, "slope", 0.0)
    if slope > tol_per:
        failures.append(
            f"failed-construction live slope {slope:.2f} B/failure > {tol_per:.0f} B/failure"
        )
    drop_s = scaling.get("mixed_drop_control") or {}
    drop_slope = _float(drop_s.get("slope_bytes_per_step") or {}, "slope", 0.0)
    if drop_slope > tol_per:
        failures.append(
            f"mixed-drop abandoned slope {drop_slope:.2f} B/step > {tol_per:.0f} B/step"
        )
    for pair in scaling.get("abandoned_vs_legitimate") or []:
        if pair.get("legit_bytes_per_retained_theorem") is not None:
            if pair["legit_bytes_per_retained_theorem"] > max_legit_per:
                failures.append(
                    f"mixed n={pair['n']}: legitimate bytes/theorem "
                    f"{pair['legit_bytes_per_retained_theorem']:.0f} > {max_legit_per:.0f}"
                )
        if pair.get("retain_probe_end") is None or pair.get("retain_probe_begin") is None:
            failures.append(f"mixed n={pair['n']}: missing probe checkpoint rows")
    return {"passed": not failures, "failures": failures, "tolerances": dict(tolerances)}


def build_script(
    *,
    n_list: list[int],
    mixed_n_list: list[int],
    mixed_include_drop: bool,
    restore_iterations: int,
    restore_seed_successes: int,
    restore_fail_per_cycle: int,
    restore_success_per_cycle: int,
    restore_full_gc: bool,
    fail_hyps: int,
    success_hyps: int,
    vars_: int,
) -> str:
    ocaml_list = lambda xs: "[" + "; ".join(str(int(x)) for x in xs) + "]"
    config = "\n".join(
        [
            "let fcb_schema = 1;;",
            f"let fcb_n_list = {ocaml_list(n_list)};;",
            f"let fcb_mixed_n_list = {ocaml_list(mixed_n_list)};;",
            f"let fcb_mixed_include_drop = {'true' if mixed_include_drop else 'false'};;",
            f"let fcb_restore_iterations = {int(restore_iterations)};;",
            f"let fcb_restore_seed_successes = {int(restore_seed_successes)};;",
            f"let fcb_restore_fail_per_cycle = {int(restore_fail_per_cycle)};;",
            f"let fcb_restore_success_per_cycle = {int(restore_success_per_cycle)};;",
            f"let fcb_restore_full_gc = {'true' if restore_full_gc else 'false'};;",
            f"let fcb_fail_hyps = {int(fail_hyps)};;",
            f"let fcb_success_hyps = {int(success_hyps)};;",
            f"let fcb_vars = {int(vars_)};;",
            "",
        ]
    )
    bridge_text = BRIDGE_FWD.read_text(encoding="utf-8")
    block = extract_named_block(bridge_text, "FWD_CERT_STANDALONE")
    probe_text = PROBE.read_text(encoding="utf-8")
    shim_text = SHIM.read_text(encoding="utf-8")
    driver_text = DRIVER.read_text(encoding="utf-8")
    for token in (
        "fwd_prove_imps",
        "fwd_reclaim_after_failure",
        "fwd_truncate_failure_message",
        "fwd_reclaim_count",
    ):
        if token not in block:
            raise ValueError(f"FWD_CERT_STANDALONE missing required token {token}")
    for token in (
        "FCB_STEP",
        "FCB_CASE_BEGIN",
        "FCB_CASE_END",
        "FCB_DONE",
        "fwd_prove_imps",
        "fcb_restore_snapshot",
        "Tek_mem_probe.stage_terms",
    ):
        if token not in driver_text:
            raise ValueError(f"benchmark driver missing required token {token}")
    return "\n".join(
        [
            '#load "unix.cma";;',
            "module Tek_mem_probe = struct",
            "open Hol_lib",
            probe_text,
            "end;;",
            config,
            shim_text,
            block,
            driver_text,
        ]
    )


def run_hol_benchmark(
    *,
    script: str,
    workdir: Path,
    cap: str,
    timeout: int,
) -> dict[str, Any]:
    if not (HOL / "hol.sh").is_file():
        raise RuntimeError(f"HOL Light kernel missing: {HOL / 'hol.sh'}")
    workdir.mkdir(parents=True, exist_ok=True)
    script_path = workdir / "failed_construction_benchmark.ml"
    log_path = workdir / "failed_construction_benchmark.log"
    script_path.write_text(script, encoding="utf-8")
    env = os.environ.copy()
    env["LINE_EDITOR"] = "env"
    env["TEK_MEM_PROBE_FULL_GC"] = "all"
    env["TEK_MEM_PROBE_MAX_NODES"] = "2000000"
    env["TEK_MEM_PROBE_TOP_RELATIONS"] = "1"
    env["TEK_MEM_PROBE_OBJECTS"] = "0"
    env["TEK_MEM_PROBE_SKIP_DECODED"] = "1"
    env["TEK_MEM_PROBE_STEP_STRIDE"] = "1"
    cmd = [str(CAP), "--timeout", str(int(timeout)), cap, "--", str(HOL / "hol.sh")]
    started = time.time()
    with script_path.open("rb") as stdin, log_path.open("wb") as stdout:
        proc = subprocess.run(cmd, cwd=ROOT, env=env, stdin=stdin, stdout=stdout, stderr=subprocess.STDOUT)
    finished = time.time()
    return {
        "command": cmd,
        "cap": cap,
        "timeout": int(timeout),
        "rc": proc.returncode,
        "wall_s": finished - started,
        "script_path": str(script_path),
        "script_sha256": sha256_file(script_path),
        "log_path": str(log_path),
        "log_sha256": sha256_file(log_path),
        "log_bytes": log_path.stat().st_size,
    }


def summarize_report(report: dict[str, Any]) -> str:
    lines = []
    lines.append(
        "case                       n      fail/succ  retained  "
        "base_MB  end_MB  delta_KB  peak_MB  rss_MB  top_MB  alloc_MB  sec     probe_nodes"
    )
    for case, s in sorted(report["cases"].items(), key=lambda kv: (kv[1]["kind"], kv[1]["n"], kv[0])):
        end_probe = s.get("probe_end") or {}
        nodes = f"{end_probe.get('unique_nodes', '-')}/{end_probe.get('total_nodes', '-')}"
        fail_drop = f"{s['fail_count']}/{s['success_count']}"
        lines.append(
            f"{case:<26} {s['n']:>5}  {fail_drop:<9}  "
            f"{s['retained_thms']:>8}  "
            f"{s['begin_live_bytes']/1048576:>7.2f}  "
            f"{s['end_live_bytes']/1048576:>6.2f}  "
            f"{s['live_delta_bytes']/1024:>8.1f}  "
            f"{s['peak_live_bytes']/1048576:>7.2f}  "
            f"{s['max_rss_kb']/1024:>6.1f}  "
            f"{s['max_top_heap_bytes']/1048576:>6.2f}  "
            f"{s['case_alloc_bytes']/1048576:>8.1f}  "
            f"{s['elapsed_s']:>6.2f}  {nodes}"
        )
    lines.append("")
    fs = report["scaling"]["failed_construction"]
    slope = fs["slope_bytes_per_failure"]
    peak_slope = fs["peak_live_slope"]
    el_slope = fs["elapsed_slope"]
    lines.append(
        "scaling failed construction: "
        f"live_slope={slope['slope']:.2f} B/failure (r2={slope['r2']:.4f}), "
        f"peak_slope={peak_slope['slope']:.2f} B/failure, "
        f"elapsed_slope={el_slope['slope']:.6f} s/failure, "
        f"max_delta={fs['max_delta_bytes']} B"
    )
    dsc = report["scaling"]["mixed_drop_control"]
    lines.append(
        "scaling mixed-drop control: "
        f"slope={dsc['slope_bytes_per_step']['slope']:.2f} B/step "
        f"(r2={dsc['slope_bytes_per_step']['r2']:.4f}), "
        f"max_delta={dsc['max_delta_bytes']} B"
    )
    for pair in report["scaling"]["abandoned_vs_legitimate"]:
        lines.append(
            f"mixed n={pair['n']}: retained_thms={pair['retained_thms']} "
            f"retained_tree_nodes={pair.get('retained_tree_nodes')} "
            f"probe_sample_roots={pair.get('retain_probe_end_roots')} "
            f"legit_growth={pair.get('legit_growth_bytes')} B "
            f"({pair.get('legit_bytes_per_retained_theorem')} B/theorem), "
            f"abandoned_delta={pair.get('abandoned_delta_bytes')} B"
        )
    for case, s in sorted(report["cases"].items()):
        if s["kind"] == "restore":
            r = s["restoration"]
            lines.append(
                f"restoration {case}: cycles={r['restore_count']} verified={r['verified_count']} "
                f"max_abs_delta={r['max_abs_delta_bytes']} B "
                f"slope={r['slope_bytes_per_cycle']:.2f} B/cycle "
                f"mean_restore={r['mean_restore_elapsed_s']*1000:.3f} ms "
                f"final_delta={r['final_delta_bytes']} B"
            )
    gate = report["gate"]
    lines.append(
        f"gate: {'PASS' if gate['passed'] else 'FAIL'} "
        f"(tolerances: {json.dumps(gate['tolerances'], sort_keys=True)})"
    )
    for failure in gate["failures"]:
        lines.append(f"  GATE FAIL: {failure}")
    return "\n".join(lines)


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--n-list", default=",".join(str(n) for n in DEFAULT_NS))
    parser.add_argument("--mixed-n-list", default=",".join(str(n) for n in DEFAULT_MIXED_NS))
    parser.add_argument("--restore-iterations", type=int, default=DEFAULT_RESTORE_ITERATIONS)
    parser.add_argument("--restore-seed", type=int, default=1)
    parser.add_argument("--restore-fail-per-cycle", type=int, default=1)
    parser.add_argument("--restore-success-per-cycle", type=int, default=1)
    parser.add_argument("--restore-no-full-gc", action="store_true")
    parser.add_argument("--no-mixed-drop", action="store_true")
    parser.add_argument("--fail-hyps", type=int, default=9)
    parser.add_argument("--success-hyps", type=int, default=9)
    parser.add_argument("--vars", type=int, default=1)
    parser.add_argument("--cap", default="4G")
    parser.add_argument("--timeout", type=int, default=900)
    parser.add_argument("--workdir", default=".bench/t11_126_6/run")
    parser.add_argument("--out", default=".bench/t11_126_6/failed_construction_benchmark.json")
    parser.add_argument("--parse-only", default=None)
    parser.add_argument("--no-gate", action="store_true")
    return parser.parse_args(argv)


def _parse_int_list(value: str) -> list[int]:
    out = [int(x.strip()) for x in value.split(",") if x.strip()]
    if any(x <= 0 for x in out):
        raise ValueError("N values must be positive")
    return out


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    try:
        if args.parse_only:
            log_path = Path(args.parse_only)
            parsed = parse_log_text(log_path.read_text(encoding="utf-8", errors="replace"))
            report = analyze_log(parsed)
            report["parse_only"] = {
                "path": str(log_path),
                "sha256": sha256_file(log_path),
                "bytes": log_path.stat().st_size,
            }
        else:
            n_list = _parse_int_list(args.n_list)
            mixed_n_list = _parse_int_list(args.mixed_n_list) if args.mixed_n_list.strip() else []
            script = build_script(
                n_list=n_list,
                mixed_n_list=mixed_n_list,
                mixed_include_drop=not args.no_mixed_drop,
                restore_iterations=args.restore_iterations,
                restore_seed_successes=args.restore_seed,
                restore_fail_per_cycle=args.restore_fail_per_cycle,
                restore_success_per_cycle=args.restore_success_per_cycle,
                restore_full_gc=not args.restore_no_full_gc,
                fail_hyps=args.fail_hyps,
                success_hyps=args.success_hyps,
                vars_=args.vars,
            )
            run_record = run_hol_benchmark(
                script=script,
                workdir=Path(args.workdir),
                cap=args.cap,
                timeout=args.timeout,
            )
            log_text = Path(run_record["log_path"]).read_text(encoding="utf-8", errors="replace")
            parsed = parse_log_text(log_text)
            report = analyze_log(parsed)
            report["run"] = run_record
            report["input_config"] = {
                "n_list": n_list,
                "mixed_n_list": mixed_n_list,
                "mixed_include_drop": not args.no_mixed_drop,
                "restore_iterations": args.restore_iterations,
                "restore_seed_successes": args.restore_seed,
                "restore_fail_per_cycle": args.restore_fail_per_cycle,
                "restore_success_per_cycle": args.restore_success_per_cycle,
                "restore_full_gc": not args.restore_no_full_gc,
                "fail_hyps": args.fail_hyps,
                "success_hyps": args.success_hyps,
                "vars": args.vars,
                "cap": args.cap,
                "timeout": args.timeout,
            }
            report["source_hashes"] = {
                "bridge_fwd_mont.ml": sha256_file(BRIDGE_FWD),
                "tomont_memory_probe.ml": sha256_file(PROBE),
                "bridge_fwd_cert_shim.ml": sha256_file(SHIM),
                "failed_construction_benchmark_driver.ml": sha256_file(DRIVER),
                "failed_construction_benchmark.py": sha256_file(Path(__file__)),
            }
            if run_record["rc"] != 0:
                report["gate"]["passed"] = False
                report["gate"]["failures"].append(
                    f"HOL/cap process rc={run_record['rc']}"
                )
    except Exception as exc:
        print(f"failed_construction_benchmark: error: {type(exc).__name__}: {exc}", file=sys.stderr)
        return 2

    out_path = Path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    # Keep the durable report compact: restoration series is kept, full
    # per-step rows stay in the raw log referenced by path/sha256/size.
    out_path.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(summarize_report(report))
    if args.no_gate:
        return 0
    return 0 if report["gate"]["passed"] else 3


if __name__ == "__main__":
    sys.exit(main())
