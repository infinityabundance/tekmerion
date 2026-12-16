#!/usr/bin/env python3
"""Deterministic scaling analysis for the width-general montmul constructor.

Receipt XCII.695 (T11.109.8).  All numbers come from committed receipts
(XCII.637, XCII.638), the stored XCII.637/XCII.638 run logs (git-ignored
``.bench`` scratch, digests recorded here), and the tracked constructor
``research/dev-corpus/mont/gen_tactics.py``.  No number is hand-typed.

Outputs (deterministic, no timestamps):
    research/experiments/xcii695/scaling.json
    research/experiments/xcii695/scaling.md

Timing is measured separately (``--timing``) because wall-clock values are not
deterministic; size metrics are deterministic and included in scaling.json.

Usage:
    python3 research/experiments/xcii695/scaling.py
    python3 research/experiments/xcii695/scaling.py --check
    python3 research/experiments/xcii695/scaling.py --timing
"""

from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import math
import re
import statistics
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
MONT = ROOT / "research/dev-corpus/mont"
JSON_OUT = HERE / "scaling.json"
MD_OUT = HERE / "scaling.md"
TIMING_OUT = HERE / "constructor-timing.json"

RECEIPTS = {
    "xcii637": ROOT / "research/receipts/xcii637-montmul-top-carry.md",
    "xcii638": ROOT / "research/receipts/xcii638-montmul-width9.md",
}
LOGS = {
    4: ROOT / ".bench/xcii637/recur_n4_full.run.out",
    5: ROOT / ".bench/xcii637/recur_n5_full.run.out",
    6: ROOT / ".bench/xcii637/recur_n6_full.run.out",
    7: ROOT / ".bench/xcii637/recur_n7_full.run.out",
    8: ROOT / ".bench/xcii637/recur_n8_full.run.out",
    9: ROOT / ".bench/xcii638/recur_n9_full.run.out",
}
FAILED_LOGS = [
    {
        "n": 9,
        "cap": "3G",
        "label": "xcii637 lazy-scan variant capped",
        "path": ROOT / ".bench/xcii637/recur_n9_full.run.out",
    },
    {
        "n": 9,
        "cap": "3G",
        "label": "xcii637 original variant capped",
        "path": ROOT / ".bench/xcii637/recur_n9_full.capped.run.out",
    },
]
CONSTRUCTOR_INPUTS = [
    ROOT / "research/dev-corpus/mont/gen_tactics.py",
    ROOT / "research/dev-corpus/mont/gen_layout.py",
    ROOT / "research/dev-corpus/mont/montmul_n4_base.tactic",
    ROOT / "research/dev-corpus/mont/gen_mont_help_widths.py",
    ROOT / "research/dev-corpus/mont/mont_help_widths.ml",
    ROOT / "research/dev-corpus/mont/mont_help_extra.ml",
    ROOT / "tools/dev_corpus_mont.py",
]
WIDTHS = tuple(range(4, 10))


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def rel(path: Path) -> str:
    try:
        return str(path.resolve().relative_to(ROOT.resolve()))
    except ValueError:
        return str(path)


def source_record(path: Path, role: str) -> dict:
    if not path.is_file():
        return {"path": rel(path), "role": role, "present": False}
    return {
        "path": rel(path),
        "role": role,
        "present": True,
        "bytes": path.stat().st_size,
        "sha256": sha256_file(path),
    }


def load_constructor():
    path = MONT / "gen_tactics.py"
    spec = importlib.util.spec_from_file_location("xcii695_gen_tactics", path)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


def parse_receipt_tables():
    """Extract per-width checked rows and failed width-9 row from receipts."""
    text638 = RECEIPTS["xcii638"].read_text(encoding="utf-8")
    text637 = RECEIPTS["xcii637"].read_text(encoding="utf-8")
    checked_row = re.compile(
        r"^\|\s*(\d+)\s*\|\s*`CheckedVerdict`\s*\|\s*(\d+)\s*/\s*(\d+)\s*\|"
        r"\s*`([0-9a-f]{64})`\s*\|\s*([\d,]+)\s*kB\s*\((\d+G)\)\s*\|$"
    )
    rows = {}
    for source_name, text in (("xcii637", text637), ("xcii638", text638)):
        for line in text.splitlines():
            m = checked_row.match(line.strip())
            if not m:
                continue
            n = int(m.group(1))
            row = {
                "n": n,
                "verdict": "CheckedVerdict",
                "top_zeros": int(m.group(2)),
                "top_zeros_expected": int(m.group(3)),
                "answer_sha256": m.group(4),
                "peak_rss_kb": int(m.group(5).replace(",", "")),
                "cap": m.group(6),
                "source": f"research/receipts/{RECEIPTS[source_name].name}",
            }
            # XCII.638 is the latest receipt (width 9 closed) and its table
            # covers 4..9; keep it as the primary row and cross-check XCII.637.
            if n in rows:
                old = rows[n]
                for key in (
                    "answer_sha256",
                    "peak_rss_kb",
                    "cap",
                    "top_zeros",
                    "top_zeros_expected",
                ):
                    if old[key] != row[key]:
                        raise SystemExit(
                            f"receipt disagreement for n={n} field {key}: "
                            f"{old[key]!r} vs {row[key]!r}"
                        )
                old["cross_checked_by"].append(row["source"])
            else:
                row["cross_checked_by"] = []
                rows[n] = row
    # The failed width-9 3G row in XCII.637 section 5.
    failed_row = re.compile(
        r"^\|\s*9\s*\|\s*\*\*capped \(3G\), not checked\*\*\s*\|.*\|\s*"
        r"`([0-9a-f]{64})`\s*\(failed variant\)\s*\|\s*([\d,]+)\s*kB\s*\(rc=(\d+)\)\s*\|$"
    )
    failed = []
    for line in text637.splitlines():
        m = failed_row.match(line.strip())
        if m:
            failed.append(
                {
                    "n": 9,
                    "cap": "3G",
                    "verdict": "capped",
                    "answer_sha256": m.group(1),
                    "peak_rss_kb": int(m.group(2).replace(",", "")),
                    "rc": int(m.group(3)),
                    "source": f"research/receipts/{RECEIPTS['xcii637'].name}",
                    "top_zeros": 0,
                    "top_zeros_expected": 26,
                }
            )
    if sorted(rows) != list(WIDTHS):
        raise SystemExit(f"receipt table missing widths: got {sorted(rows)}")
    return rows, failed


def parse_log(path: Path):
    if not path.is_file():
        return None
    text = path.read_text(encoding="utf-8", errors="replace")
    lines = text.splitlines()
    markers = {}
    round_derived = []
    verdict_line = None
    cap_line = None
    cap_fields = None
    answer_line_sha = None
    for line in lines:
        if line.startswith("CheckedVerdict "):
            verdict_line = line
        elif line.startswith("cap.sh:"):
            cap_line = line
            m = re.search(
                r"group=(\d+) rc=(\d+) sampled_group_peak_rss_kb=(\d+) "
                r"max_process_vmhwm_kb=(\d+)",
                line,
            )
            if m:
                cap_fields = {
                    "group": int(m.group(1)),
                    "rc": int(m.group(2)),
                    "sampled_group_peak_rss_kb": int(m.group(3)),
                    "max_process_vmhwm_kb": int(m.group(4)),
                }
        elif line.startswith("ROUND_DERIVED "):
            round_derived.append(line)
        elif line.startswith("BNDS "):
            m = re.match(r"BNDS (\d+) COMPS (\d+) WVBS (\d+)$", line)
            if m:
                markers["BNDS"] = int(m.group(1))
                markers["COMPS"] = int(m.group(2))
                markers["WVBS"] = int(m.group(3))
        elif line.startswith("TOP_SPLITS "):
            m = re.match(
                r"TOP_SPLITS (\d+) FIRST (\d+) MID (\d+) TOPSUB (\d+) "
                r"ADDFIRST (\d+) ADDNEXT (\d+) COMB (\d+)$",
                line,
            )
            if m:
                for key, value in zip(
                    ["TOP_SPLITS", "FIRST", "MID", "TOPSUB", "ADDFIRST", "ADDNEXT", "COMB"],
                    [int(x) for x in m.groups()],
                ):
                    markers[key] = value
        elif line.startswith("SPLITS "):
            m = re.match(r"SPLITS (\d+) POS (\d+)$", line)
            if m:
                markers["SPLITS"] = int(m.group(1))
                markers["POS"] = int(m.group(2))
        elif line.startswith("PROD_STATE_MATCH "):
            markers["PROD_STATE_MATCH"] = line.split()[1]
        elif line.startswith("answer="):
            m = re.search(r"sha256=([0-9a-f]{64})", line)
            if m:
                answer_line_sha = m.group(1)
        else:
            for key in (
                "CELL_DERIVED",
                "PINS",
                "LOWS",
                "TOP_ZEROS",
                "DERIVED_TOTAL",
                "FINAL_HYPS",
            ):
                prefix = key + " "
                if line.startswith(prefix):
                    try:
                        markers[key] = int(line[len(prefix):].strip())
                    except ValueError:
                        pass
    verdict = None
    answer_sha = None
    if verdict_line:
        m = re.search(r"answer_sha256=([0-9a-f]{64})", verdict_line)
        if m:
            answer_sha = m.group(1)
        m = re.search(r"source=(\S+)", verdict_line)
        verdict = {
            "theorem": re.search(r"theorem=(\S+)", verdict_line).group(1)
            if re.search(r"theorem=(\S+)", verdict_line)
            else None,
            "conclusion_sha256": re.search(
                r"conclusion_sha256=([0-9a-f]{64})", verdict_line
            ).group(1)
            if re.search(r"conclusion_sha256=([0-9a-f]{64})", verdict_line)
            else None,
            "answer_sha256": answer_sha,
            "source_line": verdict_line,
        }
    return {
        "present": True,
        "path": rel(path),
        "bytes": path.stat().st_size,
        "sha256": sha256_file(path),
        "cap_line": cap_line,
        "cap_fields": cap_fields,
        "verdict": verdict,
        "answer_line_sha": answer_line_sha,
        "round_derived_count": len(round_derived),
        "markers": markers,
    }


def loglog_fit(xs, ys):
    lx = [math.log(x) for x in xs]
    ly = [math.log(y) for y in ys]
    mx = sum(lx) / len(lx)
    my = sum(ly) / len(ly)
    sxx = sum((x - mx) ** 2 for x in lx)
    sxy = sum((x - mx) * (y - my) for x, y in zip(lx, ly))
    slope = sxy / sxx
    intercept = my - slope * mx
    ss_res = sum((y - (intercept + slope * x)) ** 2 for x, y in zip(lx, ly))
    ss_tot = sum((y - my) ** 2 for y in ly)
    r2 = 1.0 - ss_res / ss_tot if ss_tot else 1.0
    return {
        "slope": round(slope, 6),
        "intercept": round(intercept, 6),
        "r2": round(r2, 6),
        "points": len(xs),
        "x_range": [min(xs), max(xs)],
    }


def block_info(gen, n):
    def entry(text):
        data = text.encode("utf-8")
        return {
            "bytes": len(data),
            "lines": len(text.splitlines()),
            "sha256": hashlib.sha256(data).hexdigest(),
        }

    return {
        "power_block": entry(gen.power_block(n)),
        "digit_block": entry(gen.digit_block(n)),
        "prod_block": entry(gen.prod_block(n)),
        "power_equations": n,
        "digit_terms": n,
        "prod_columns": 2 * n - 1,
        "prod_monomials": n * n,
    }


def build_report():
    gen = load_constructor()
    layout = gen.layout
    rows, failed_receipt = parse_receipt_tables()

    source_records = []
    for name, path in RECEIPTS.items():
        source_records.append(source_record(path, f"committed receipt {name}"))
    for path in CONSTRUCTOR_INPUTS:
        source_records.append(source_record(path, "constructor input"))
    for n, path in LOGS.items():
        source_records.append(source_record(path, f"stored run log n={n}"))
    for spec in FAILED_LOGS:
        source_records.append(source_record(spec["path"], spec["label"]))

    widths = []
    for n in WIDTHS:
        row = rows[n]
        B = 2**64
        C = 0x100000000 + 2 * n + 1
        m = pow(C, -1, B)
        ins, cells, _row_start, last_top, rounds = layout(n, m, C)
        steps = len(ins) - 1
        layout_counts = {
            "instructions_executed": steps,
            "last_top_instruction": last_top,
            "product_cells": len(cells),
            "rounds": len(rounds),
            "pin_terms": n,
            "pin_specs": n,
            "low_specs": n,
            "low_terms": 2 * n,
            "cell_derived_terms": 2 * n * n,
            "top_carry_terms": 3 * n - 1,
            "top_zeros_expected": 3 * n - 1,
            "derived_total_expected": 2 * n * n + 9 * n - 1,
        }
        text = gen.generate_tactic(n)
        data = text.encode("utf-8")
        log = parse_log(LOGS[n])
        if log is not None:
            if log["cap_fields"] is not None:
                peak = log["cap_fields"]["sampled_group_peak_rss_kb"]
                peak_proc = log["cap_fields"]["max_process_vmhwm_kb"]
                if peak != row["peak_rss_kb"] or peak_proc != row["peak_rss_kb"]:
                    raise SystemExit(
                        f"peak RSS disagreement n={n}: receipt {row['peak_rss_kb']} "
                        f"log {peak}/{peak_proc}"
                    )
                if log["cap_fields"]["rc"] != 0:
                    raise SystemExit(f"checked run n={n} has rc != 0")
            if log["verdict"] is not None:
                if log["verdict"]["answer_sha256"] != row["answer_sha256"]:
                    raise SystemExit(f"answer sha disagreement n={n}")
            markers = log["markers"]
            for key, layout_key in (
                ("PINS", "pin_terms"),
                ("CELL_DERIVED", "cell_derived_terms"),
                ("LOWS", "low_terms"),
                ("TOP_ZEROS", "top_carry_terms"),
                ("DERIVED_TOTAL", "derived_total_expected"),
            ):
                if key in markers and markers[key] != layout_counts[layout_key]:
                    raise SystemExit(
                        f"constructor/layout vs log disagreement n={n} {key}: "
                        f"{markers[key]} vs {layout_counts[layout_key]}"
                    )
        widths.append(
            {
                "n": n,
                "verdict": row["verdict"],
                "top_zeros": row["top_zeros"],
                "top_zeros_expected": row["top_zeros_expected"],
                "answer_sha256": row["answer_sha256"],
                "peak_rss_kb": row["peak_rss_kb"],
                "cap": row["cap"],
                "verdict_source": row["source"],
                "verdict_cross_checked_by": row["cross_checked_by"],
                "tactic": {
                    "bytes": len(data),
                    "lines": len(text.splitlines()),
                    "sha256": hashlib.sha256(data).hexdigest(),
                    "blocks": block_info(gen, n),
                },
                "constructor_counts": layout_counts,
                "log": log,
            }
        )
    if any(w["tactic"]["sha256"] != w["answer_sha256"] for w in widths):
        raise SystemExit("constructor output does not match kernel-checked answer sha256")

    failed_from_logs = []
    for spec in FAILED_LOGS:
        log = parse_log(spec["path"])
        if log is None:
            failed_from_logs.append({**spec, "path": rel(spec["path"]), "present": False})
            continue
        failed_from_logs.append(
            {
                "n": spec["n"],
                "cap": spec["cap"],
                "label": spec["label"],
                "path": rel(spec["path"]),
                "present": True,
                "bytes": log["bytes"],
                "sha256": log["sha256"],
                "cap_line": log["cap_line"],
                "cap_fields": log["cap_fields"],
                "answer_line_sha": log["answer_line_sha"],
                "markers": log["markers"],
            }
        )

    ns = [w["n"] for w in widths]
    rss = [w["peak_rss_kb"] for w in widths]
    bytes_ = [w["tactic"]["bytes"] for w in widths]
    lines_ = [w["tactic"]["lines"] for w in widths]
    derived = [w["constructor_counts"]["derived_total_expected"] for w in widths]
    cells = [w["constructor_counts"]["product_cells"] for w in widths]
    ratios = []
    for prev, cur in zip(widths, widths[1:]):
        ratios.append(
            {
                "from": prev["n"],
                "to": cur["n"],
                "rss_ratio": round(cur["peak_rss_kb"] / prev["peak_rss_kb"], 6),
                "local_exponent": round(
                    math.log(cur["peak_rss_kb"] / prev["peak_rss_kb"])
                    / math.log(cur["n"] / prev["n"]),
                    6,
                ),
                "bytes_ratio": round(
                    cur["tactic"]["bytes"] / prev["tactic"]["bytes"], 6
                ),
            }
        )
    fits = {
        "rss_vs_n_widths_4_9": loglog_fit(ns, rss),
        "rss_vs_n_widths_4_8": loglog_fit(ns[:5], rss[:5]),
        "rss_vs_n_widths_5_9": loglog_fit(ns[1:], rss[1:]),
        "answer_bytes_vs_n_widths_4_9": loglog_fit(ns, bytes_),
        "tactic_lines_vs_n_widths_4_9": loglog_fit(ns, lines_),
        "derived_terms_vs_n_widths_4_9": loglog_fit(ns, derived),
        "product_cells_vs_n_widths_4_9": loglog_fit(ns, cells),
        "rss_per_derived_term_kb": {
            str(w["n"]): round(
                w["peak_rss_kb"] / w["constructor_counts"]["derived_total_expected"], 6
            )
            for w in widths
        },
    }

    limits = [
        "Only six widths (n=4..9) exist and each width has a single historical closed run; no repeats, variance, or confidence interval is available.",
        "Peak RSS is cap.sh sampled_group_peak_rss_kb (0.5 s sample) and equals max_process_vmhwm_kb in every stored log; the sample can miss a shorter peak.",
        "Widths 4..8 closed under the recorded 3G cap; width 9 closed only under the recorded 6G cap (its 3G run capped at rc=134, peak 2,879,128 kB), so the width-9 peak is measured under a different cap.",
        "Stored .bench run logs are git-ignored scratch; their paths and digests are recorded, and committed receipts XCII.637/XCII.638 supply the table values and cross-checks.",
        "Width-9 capped runs printed CELL_DERIVED, PINS, LOWS and then aborted before BNDS/TOP_SPLITS/ROUND_DERIVED/TOP_ZEROS/DERIVED_TOTAL/FINAL_HYPS; those fields are absent in the failed-run records.",
        "Historical logs contain no wall-clock timing and no phase-resolved memory profile; constructor generation timing is measured separately (constructor-timing.json) and is host-dependent.",
        "The fitted exponent is empirical over the synthetic constant family C = 2^32 + (2n+1) and widths 4..9 only; it is not a prediction for other widths, moduli, or assembly shapes.",
    ]
    return {
        "experiment": "XCII.695",
        "task": "T11.109.8",
        "scope": "Development-corpus Montgomery multiplication constructor widths 4..9 (no coverage or synthesis claim).",
        "sources": source_records,
        "widths": widths,
        "failed_runs": failed_from_logs,
        "failed_receipt_row": failed_receipt,
        "fits": fits,
        "consecutive_ratios": ratios,
        "missing_data_limits": limits,
    }


def render_md(report) -> str:
    lines = []
    lines.append("# XCII.695 — Montgomery proof-construction scaling curve")
    lines.append("")
    lines.append("Task **T11.109.8**, receipt **XCII.695**.  Deterministic output of")
    lines.append("`research/experiments/xcii695/scaling.py` from committed receipts,")
    lines.append("stored run logs and the tracked constructor.  No coverage, synthesis or")
    lines.append("official-evaluator claim is made.")
    lines.append("")
    lines.append("## Per-width measurements and constructor sizes")
    lines.append("")
    lines.append(
        "| n | verdict | cap | peak RSS (kB) | answer sha256 (12) | answer bytes | tactic lines | p block B | digit B | prod B | pins | rounds | cells | derived terms |"
    )
    lines.append("|---:|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for w in report["widths"]:
        t = w["tactic"]
        b = t["blocks"]
        c = w["constructor_counts"]
        lines.append(
            "| {n} | {verdict} | {cap} | {rss:,} | `{sha}` | {by} | {ln} | {p} | {d} | {pr} | {pins} | {rounds} | {cells} | {der} |".format(
                n=w["n"],
                verdict=w["verdict"],
                cap=w["cap"],
                rss=w["peak_rss_kb"],
                sha=w["answer_sha256"][:12],
                by=t["bytes"],
                ln=t["lines"],
                p=b["power_block"]["bytes"],
                d=b["digit_block"]["bytes"],
                pr=b["prod_block"]["bytes"],
                pins=c["pin_terms"],
                rounds=c["rounds"],
                cells=c["product_cells"],
                der=c["derived_total_expected"],
            )
        )
    lines.append("")
    lines.append("Block sizes are the UTF-8 byte lengths of the constructor's generated")
    lines.append("`power_block(n)`, `digit_block(n)` and `prod_block(n)` strings; the")
    lines.append("line-count and sha256 details are in `scaling.json`.  `pins` = number")
    lines.append("of `pin_specs` terms (= n), `rounds` = number of Montgomery reduction")
    lines.append("rounds (= n), `cells` = n^2 product cells, `derived terms` =")
    lines.append("2n^2 + 9n - 1 (matches the stored `DERIVED_TOTAL` marker at every")
    lines.append("closed width).")
    lines.append("")
    lines.append("## Empirical scaling fits (log-log least squares)")
    lines.append("")
    lines.append("| series | width range | points | slope (exponent) | R^2 |")
    lines.append("|---|---|---:|---:|---:|")
    for key, fit in report["fits"].items():
        if isinstance(fit, dict) and "slope" in fit:
            lines.append(
                f"| `{key}` | {fit['x_range'][0]}..{fit['x_range'][1]} | {fit['points']} | {fit['slope']:.6f} | {fit['r2']:.6f} |"
            )
    lines.append("")
    lines.append("Consecutive-width ratios and local exponents:")
    lines.append("")
    lines.append("| step | RSS ratio | local exponent | answer bytes ratio |")
    lines.append("|---|---:|---:|---:|")
    for r in report["consecutive_ratios"]:
        lines.append(
            f"| {r['from']} -> {r['to']} | {r['rss_ratio']:.6f} | {r['local_exponent']:.6f} | {r['bytes_ratio']:.6f} |"
        )
    lines.append("")
    lines.append("Peak RSS per derived term (kB/term):")
    lines.append("")
    lines.append("| n | RSS kB / derived term |")
    lines.append("|---:|---:|")
    for n, value in report["fits"]["rss_per_derived_term_kb"].items():
        lines.append(f"| {n} | {value:.6f} |")
    lines.append("")
    lines.append("## Failed width-9 3G runs")
    lines.append("")
    for fr in report["failed_runs"]:
        if not fr.get("present"):
            lines.append(
                f"- n={fr['n']} cap={fr['cap']} `{fr['path']}`: missing"
            )
            continue
        fields = fr.get("cap_fields") or {}
        lines.append(
            "- {label}: `{path}` (sha256 `{sha}`, {bytes} B), cap line `{line}`, markers `{markers}`".format(
                label=fr["label"],
                path=fr["path"],
                sha=fr["sha256"],
                bytes=fr["bytes"],
                line=fr.get("cap_line"),
                markers=json.dumps(fr.get("markers", {}), sort_keys=True),
            )
        )
    lines.append("")
    lines.append("## Constructor generation time")
    lines.append("")
    lines.append("Sizes above are deterministic.  Wall-clock generation timing is measured")
    lines.append("separately because it is host-dependent:")
    lines.append("")
    lines.append("```sh")
    lines.append("python3 research/experiments/xcii695/scaling.py --timing")
    lines.append("```")
    lines.append("")
    lines.append("The measured result is written to `constructor-timing.json`.")
    lines.append("")
    lines.append("## Sources and digests")
    lines.append("")
    lines.append("| path | role | bytes | sha256 |")
    lines.append("|---|---|---:|---|")
    for src in report["sources"]:
        if not src.get("present"):
            lines.append(f"| `{src['path']}` | {src['role']} | — | missing |")
        else:
            lines.append(
                f"| `{src['path']}` | {src['role']} | {src['bytes']} | `{src['sha256']}` |"
            )
    lines.append("")
    lines.append("## Missing-data limits")
    lines.append("")
    for item in report["missing_data_limits"]:
        lines.append(f"- {item}")
    lines.append("")
    return "\n".join(lines)


def measure_timing(repeats=201):
    gen = load_constructor()
    result = {
        "experiment": "XCII.695",
        "method": "time.perf_counter_ns around generate_tactic(n); timing is host-dependent",
        "repeats_per_width": repeats,
        "widths": {},
    }
    for n in WIDTHS:
        samples = []
        for _ in range(repeats):
            start = time.perf_counter_ns()
            text = gen.generate_tactic(n)
            end = time.perf_counter_ns()
            samples.append(end - start)
            assert len(text) > 0
        result["widths"][str(n)] = {
            "min_ns": min(samples),
            "median_ns": int(statistics.median(samples)),
            "mean_ns": round(statistics.fmean(samples), 1),
            "max_ns": max(samples),
            "bytes": len(text.encode("utf-8")),
        }
    return result


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true",
                        help="verify scaling.json/scaling.md match the generated outputs")
    parser.add_argument("--timing", action="store_true",
                        help="measure constructor generation timing into constructor-timing.json")
    args = parser.parse_args(argv)

    if args.timing:
        timing = measure_timing()
        TIMING_OUT.write_text(json.dumps(timing, indent=2, sort_keys=True) + "\n")
        print(f"wrote {TIMING_OUT}")
        for n, row in timing["widths"].items():
            print(
                f"n={n} bytes={row['bytes']} median_ns={row['median_ns']} "
                f"min_ns={row['min_ns']} mean_ns={row['mean_ns']}"
            )
        return 0

    report = build_report()
    json_text = json.dumps(report, indent=2, sort_keys=True) + "\n"
    md_text = render_md(report)
    if args.check:
        ok = True
        if not JSON_OUT.is_file() or JSON_OUT.read_text() != json_text:
            print(f"scaling: OUT OF DATE {JSON_OUT}", file=sys.stderr)
            ok = False
        if not MD_OUT.is_file() or MD_OUT.read_text() != md_text:
            print(f"scaling: OUT OF DATE {MD_OUT}", file=sys.stderr)
            ok = False
        if not ok:
            return 1
        print(f"scaling: OK {JSON_OUT} {MD_OUT}")
        return 0
    JSON_OUT.write_text(json_text)
    MD_OUT.write_text(md_text)
    print(f"wrote {JSON_OUT} ({len(json_text)} bytes)")
    print(f"wrote {MD_OUT} ({len(md_text)} bytes)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
