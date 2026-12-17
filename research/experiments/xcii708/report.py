#!/usr/bin/env python3
"""Deterministic XCII.708 report for T11.112.9.

This report combines three committed, deterministic sources:

1. the XCII.695 measured scaling analysis (``research/experiments/xcii695/
   scaling.json``): measured widths 4..9 peak RSS/caps and the rising local
   exponent (3.904718 at 8->9);
2. the XCII.706 preloaded-image receipt timing table (wall time only; proof
   peak memory is not changed by the image);
3. the compact-certificate prototype report (``prototype-report.txt``, emitted
   by ``examples/xcii708_compact_certificate.rs``) and the arithmetic boundary
   audit (``tools/arith_boundary.py``).

It records the measured values, explains why a fixed extrapolation is not a
measurement, labels every illustrative extrapolation explicitly as
hypothetical/unmeasured, and maps the prototype counts.  No RSA memory claim is
made and no coverage/synthesis/kernel-proof claim is made.

Usage:
    python3 research/experiments/xcii708/report.py
    python3 research/experiments/xcii708/report.py --check
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
SCALING_JSON = ROOT / "research/experiments/xcii695/scaling.json"
XCI706_RECEIPT = ROOT / "research/receipts/xcii706-montmul-preloaded-image.md"
PROTOTYPE_REPORT = HERE / "prototype-report.txt"
BOUNDARY_BASELINE = ROOT / "tools/arith_boundary_baseline.json"
JSON_OUT = HERE / "report.json"
MD_OUT = HERE / "report.md"

if str(ROOT / "tools") not in sys.path:
    sys.path.insert(0, str(ROOT / "tools"))
import arith_boundary  # noqa: E402

SCHEMA = "tekmerion.xcii708-rsa-compact-certificate-plan/1"
TASK = "T11.112.9"


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def rel(path: Path) -> str:
    try:
        return path.resolve().relative_to(ROOT.resolve()).as_posix()
    except ValueError:
        return str(path)


def source_record(path: Path, role: str) -> dict:
    return {
        "path": rel(path),
        "role": role,
        "present": path.is_file(),
        "bytes": path.stat().st_size if path.is_file() else None,
        "sha256": sha256_file(path) if path.is_file() else None,
    }


def parse_preloaded_timing(text: str) -> dict:
    baseline_match = re.search(
        r"\|\s*baseline committed helper load\s*\|\s*([0-9.]+)\s*\|\s*([0-9,]+)\s*\|",
        text,
    )
    preloaded_match = re.search(
        r"\|\s*preloaded image\s*\|\s*([0-9.]+)\s*\|\s*([0-9,]+)\s*\|",
        text,
    )
    if baseline_match is None or preloaded_match is None:
        raise SystemExit(
            "xcii708 report: preloaded timing table not found in "
            f"{rel(XCI706_RECEIPT)}"
        )
    baseline_elapsed = float(baseline_match.group(1))
    baseline_peak = int(baseline_match.group(2).replace(",", ""))
    preloaded_elapsed = float(preloaded_match.group(1))
    preloaded_peak = int(preloaded_match.group(2).replace(",", ""))
    return {
        "source": rel(XCI706_RECEIPT),
        "baseline_commit_helper_load_elapsed_s": baseline_elapsed,
        "baseline_commit_helper_load_peak_rss_kb": baseline_peak,
        "preloaded_image_elapsed_s": preloaded_elapsed,
        "preloaded_image_peak_rss_kb": preloaded_peak,
        "elapsed_ratio_baseline_over_preloaded": round(
            baseline_elapsed / preloaded_elapsed, 6
        ),
        "elapsed_saved_s": round(baseline_elapsed - preloaded_elapsed, 3),
        "peak_rss_difference_kb": preloaded_peak - baseline_peak,
        "interpretation": (
            "Preloaded image removes helper-module load wall time only; the "
            "measured peak RSS is essentially unchanged (not a proof-memory "
            "reduction)"
        ),
        "measurement_status": "measured_in_receipt_xcii706_width4_capture",
        "scope_note": (
            "XCII.706 compared one width-4 capture; only the ~620 s Mont_help "
            "helper evaluation is removed, the base prelude/defs startup remains"
        ),
    }


def parse_prototype_report(text: str) -> dict:
    lines = text.splitlines()
    if not lines or lines[0] != "COMPACT_CERTIFICATE_PROTOTYPE_V1":
        raise SystemExit("xcii708 report: unexpected prototype report header")
    widths = []
    refusals = {}
    summary = {}
    scope = None
    for line in lines[1:]:
        if line.startswith("scope="):
            scope = line.split("=", 1)[1]
        elif line.startswith("width="):
            fields = dict(token.split("=", 1) for token in line.split())
            widths.append(
                {
                    "width": int(fields["width"]),
                    "modulus": int(fields["modulus"]),
                    "inverse": int(fields["inverse"]),
                    "chains": int(fields["chains"]),
                    "local_steps": int(fields["local_steps"]),
                    "links": int(fields["links"]),
                    "serialized_bytes": int(fields["serialized_bytes"]),
                    "serialized_lines": int(fields["serialized_lines"]),
                    "header_bytes": int(fields["header_bytes"]),
                    "local_step_bytes": int(fields["local_step_bytes"]),
                    "link_bytes": int(fields["link_bytes"]),
                    "boundary_records": int(fields["boundary_records"]),
                    "unique_boundary_records": int(
                        fields["unique_boundary_records"]
                    ),
                    "max_live_boundaries": int(fields["max_live_boundaries"]),
                    "max_live_local_steps": int(fields["max_live_local_steps"]),
                    "max_live_links": int(fields["max_live_links"]),
                    "retained_derived_theorems": int(
                        fields["retained_derived_theorems"]
                    ),
                    "checked": fields["checked"],
                }
            )
        elif line.startswith("summary_"):
            key, rest = line.split(" ", 1)
            summary[key] = dict(token.split("=", 1) for token in rest.split())
        elif line.startswith("refusal_"):
            key, value = line.split("=", 1)
            refusals[key] = value
    widths.sort(key=lambda item: item["width"])
    if [item["width"] for item in widths] != list(range(4, 17)):
        raise SystemExit("xcii708 report: prototype report must cover widths 4..16")
    for item in widths:
        width = item["width"]
        if item["local_steps"] != width * width:
            raise SystemExit(f"xcii708 report: width {width} local_steps mismatch")
        if item["links"] != width * (width - 1):
            raise SystemExit(f"xcii708 report: width {width} link mismatch")
        if item["max_live_boundaries"] != 1:
            raise SystemExit(f"xcii708 report: width {width} footprint mismatch")
        if item["retained_derived_theorems"] != 0:
            raise SystemExit(f"xcii708 report: width {width} retained theorems")
        if item["checked"] != "yes":
            raise SystemExit(f"xcii708 report: width {width} not checked")
    return {
        "source": rel(PROTOTYPE_REPORT),
        "scope": scope,
        "concrete_widths": [4, 5, 6, 7, 8, 9],
        "structural_only_widths": [10, 11, 12, 13, 14, 15, 16],
        "widths": widths,
        "summary": summary,
        "refusal_demonstrations": refusals,
        "classification": (
            "structural/prototype certificate-data check; not a HOL Light "
            "kernel proof and not a measured RSA memory prediction"
        ),
        "kernel_proofs_run": False,
        "measured_rsa_memory": None,
    }


def build_scaling_section(scaling: dict) -> dict:
    widths = []
    for row in scaling.get("widths", []):
        widths.append(
            {
                "n": row["n"],
                "verdict": row.get("verdict"),
                "cap": row.get("cap"),
                "peak_rss_kb": row.get("peak_rss_kb"),
                "answer_bytes": row.get("answer_bytes")
                if row.get("answer_bytes") is not None
                else row.get("tactic", {}).get("bytes"),
                "answer_sha256": row.get("answer_sha256"),
                "tactic_lines": row.get("tactic", {}).get("lines"),
                "derived_terms": row.get("constructor_counts", {}).get(
                    "derived_total_expected"
                ),
                "product_cells": row.get("constructor_counts", {}).get(
                    "product_cells"
                ),
            }
        )
    widths.sort(key=lambda item: item["n"])
    fits = scaling.get("fits", {})
    ratios = scaling.get("consecutive_ratios", [])
    local_8_9 = next(
        (
            item
            for item in ratios
            if item.get("from") == 8 and item.get("to") == 9
        ),
        None,
    )
    if local_8_9 is None:
        raise SystemExit("xcii708 report: missing 8->9 consecutive ratio")
    rss_fit = fits.get("rss_vs_n_widths_4_9", {})
    return {
        "source": rel(SCALING_JSON),
        "widths": widths,
        "fitted_slope_rss_4_9": rss_fit.get("slope"),
        "fitted_r2_rss_4_9": rss_fit.get("r2"),
        "local_exponent_8_to_9": local_8_9.get("local_exponent"),
        "rss_ratio_8_to_9": local_8_9.get("rss_ratio"),
        "consecutive_ratios": ratios,
        "missing_data_limits": scaling.get("missing_data_limits", []),
        "fits_are_empirical_for": (
            "synthetic constant family C = 2^32 + (2n+1), widths 4..9 only"
        ),
    }


def build_extrapolation_section(scaling_section: dict) -> dict:
    slope = scaling_section["fitted_slope_rss_4_9"]
    local_exponent = scaling_section["local_exponent_8_to_9"]
    illustrative = []
    for width in (10, 12, 16):
        illustrative.append(
            {
                "width": width,
                "ratio_vs_width_9_using_fitted_slope_2_828396": round(
                    (width / 9.0) ** slope, 6
                ),
                "ratio_vs_width_9_using_local_exponent_3_904718": round(
                    (width / 9.0) ** local_exponent, 6
                ),
                "status": "hypothetical_unmeasured_not_a_memory_prediction",
            }
        )
    return {
        "explanation": (
            "A fixed extrapolation is arithmetic from an empirical fit, not a "
            "measurement. The local exponent itself rises monotonically across "
            "the observed steps (1.976785, 2.651121, 3.014735, 3.328788, "
            "3.904718), so the curve is not a fixed power law; there is only "
            "one closed run per width (no repeats/variance), the peak is a "
            "0.5 s sampled group peak, width 9 used a 6G cap while widths 4..8 "
            "used 3G, and the family is synthetic only. Extrapolating to larger "
            "widths (including RSA-sized widths) would therefore be unmeasured."
        ),
        "measured_local_exponent_rising": True,
        "local_exponent_8_to_9": local_exponent,
        "illustrative_ratios_only": illustrative,
        "rsa_memory_claim": None,
        "rsa_memory_claim_status": "not made; no measured RSA memory data exists",
    }


def build_report() -> dict:
    scaling = json.loads(SCALING_JSON.read_text(encoding="utf-8"))
    scaling_section = build_scaling_section(scaling)
    preloaded = parse_preloaded_timing(
        XCI706_RECEIPT.read_text(encoding="utf-8")
    )
    prototype = parse_prototype_report(
        PROTOTYPE_REPORT.read_text(encoding="utf-8")
    )
    baseline = (
        json.loads(BOUNDARY_BASELINE.read_text(encoding="utf-8"))
        if BOUNDARY_BASELINE.is_file()
        else None
    )
    boundary_report, boundary_refusals = arith_boundary.evaluate(ROOT, baseline)
    boundary = {
        "source": "tools/arith_boundary.py",
        "baseline_source": rel(BOUNDARY_BASELINE),
        "check": "ok" if not boundary_refusals else "failed",
        "refusals": boundary_refusals,
        "emit": {
            key: boundary_report["emit"].get(key)
            for key in (
                "path",
                "bytes",
                "lines",
                "raw_string_blocks",
                "raw_string_bytes",
                "proof_string_blocks",
                "proof_string_bytes",
                "pub_const_str",
                "macro_rules",
            )
        },
        "dedicated_modules": {
            path: {
                key: item.get(key)
                for key in (
                    "bytes",
                    "lines",
                    "raw_string_blocks",
                    "proof_string_blocks",
                    "proof_string_bytes",
                    "pub_const_str",
                    "macro_rules",
                )
            }
            for path, item in boundary_report["dedicated_modules"].items()
            if item.get("present")
        },
        "arith_derive_all": boundary_report["arith_derive_all"],
    }
    return {
        "schema": SCHEMA,
        "task": TASK,
        "scope": (
            "Honest scaling record, sparse per-limb compact-certificate "
            "prototype/interface record, and arithmetic-boundary audit. No "
            "coverage, synthesis, kernel-proof or RSA-memory claim is made."
        ),
        "scaling_measured": scaling_section,
        "preloaded_image": preloaded,
        "extrapolation_honesty": build_extrapolation_section(scaling_section),
        "compact_certificate_prototype": prototype,
        "arith_boundary": boundary,
        "sources": [
            source_record(SCALING_JSON, "XCII.695 measured scaling"),
            source_record(XCI706_RECEIPT, "XCII.706 preloaded image timing"),
            source_record(PROTOTYPE_REPORT, "XCII.708 prototype output"),
            source_record(BOUNDARY_BASELINE, "arithmetic boundary baseline"),
        ],
    }


def render_md(report: dict) -> str:
    lines = []
    add = lines.append
    add("# XCII.708 — RSA-sized width compact-certificate plan and compiler boundary")
    add("")
    add(f"Task **{report['task']}**, receipt **XCII.708**. Deterministic output of")
    add("`research/experiments/xcii708/report.py`. No coverage, synthesis,")
    add("kernel-proof or RSA-memory claim is made.")
    add("")
    add("## Measured scaling (XCII.695, widths 4..9)")
    add("")
    add("| n | verdict | cap | peak RSS (kB) | answer bytes | tactic lines | derived terms |")
    add("|---:|---|---|---:|---:|---:|---:|")
    for row in report["scaling_measured"]["widths"]:
        add(
            f"| {row['n']} | {row['verdict']} | {row['cap']} | "
            f"{row['peak_rss_kb']:,} | {row['answer_bytes']} | "
            f"{row['tactic_lines']} | {row['derived_terms']} |"
        )
    add("")
    add(
        f"Empirical log-log fit over widths 4..9: slope "
        f"`{report['scaling_measured']['fitted_slope_rss_4_9']}` "
        f"(R^2 `{report['scaling_measured']['fitted_r2_rss_4_9']}`). "
        f"The 8->9 local exponent is "
        f"`{report['scaling_measured']['local_exponent_8_to_9']}` "
        f"(RSS ratio `{report['scaling_measured']['rss_ratio_8_to_9']}`)."
    )
    add("")
    add("| step | RSS ratio | local exponent |")
    add("|---|---:|---:|")
    for item in report["scaling_measured"]["consecutive_ratios"]:
        add(
            f"| {item['from']} -> {item['to']} | {item['rss_ratio']} | "
            f"{item['local_exponent']} |"
        )
    add("")
    add("### Why a fixed extrapolation is not a measurement")
    add("")
    add(report["extrapolation_honesty"]["explanation"])
    add("")
    add("Illustrative ratios only (explicitly **hypothetical, unmeasured**; not an")
    add("RSA memory prediction and not an absolute memory value):")
    add("")
    add("| width | ratio vs n=9 (fitted slope) | ratio vs n=9 (local exponent 8->9) | status |")
    add("|---:|---:|---:|---|")
    for item in report["extrapolation_honesty"]["illustrative_ratios_only"]:
        add(
            f"| {item['width']} | "
            f"{item['ratio_vs_width_9_using_fitted_slope_2_828396']} | "
            f"{item['ratio_vs_width_9_using_local_exponent_3_904718']} | "
            f"{item['status']} |"
        )
    add("")
    add(
        f"**RSA memory claim:** `{report['extrapolation_honesty']['rsa_memory_claim']}` "
        f"({report['extrapolation_honesty']['rsa_memory_claim_status']})."
    )
    add("")
    pre = report["preloaded_image"]
    add("## Preloaded HOL image (XCII.706): load wall time only")
    add("")
    add("| path | elapsed (s) | peak RSS (kB) |")
    add("|---|---:|---:|")
    add(
        f"| baseline committed helper load | {pre['baseline_commit_helper_load_elapsed_s']} | "
        f"{pre['baseline_commit_helper_load_peak_rss_kb']:,} |"
    )
    add(
        f"| preloaded image | {pre['preloaded_image_elapsed_s']} | "
        f"{pre['preloaded_image_peak_rss_kb']:,} |"
    )
    add("")
    add(
        f"Elapsed ratio `{pre['elapsed_ratio_baseline_over_preloaded']}` "
        f"(`{pre['elapsed_saved_s']}` s saved). Peak RSS difference "
        f"`{pre['peak_rss_difference_kb']}` kB. {pre['interpretation']}. "
        f"{pre['scope_note']}."
    )
    add("")
    proto = report["compact_certificate_prototype"]
    add("## Compact per-limb certificate prototype (structural, not kernel proof)")
    add("")
    add(f"Scope: {proto['classification']}.")
    add("")
    add("| width | local steps | links | serialized bytes | lines | max live boundaries | retained derived theorems |")
    add("|---:|---:|---:|---:|---:|---:|---:|")
    for row in proto["widths"]:
        tag = "concrete" if row["width"] <= 9 else "structural"
        add(
            f"| {row['width']} ({tag}) | {row['local_steps']} | {row['links']} | "
            f"{row['serialized_bytes']} | {row['serialized_lines']} | "
            f"{row['max_live_boundaries']} | {row['retained_derived_theorems']} |"
        )
    add("")
    add("Refusal demonstrations:")
    add("")
    for key in sorted(proto["refusal_demonstrations"]):
        add(f"- `{key}`: `{proto['refusal_demonstrations'][key]}`")
    add("")
    boundary = report["arith_boundary"]
    add("## Arithmetic boundary audit (`tools/arith_boundary.py`)")
    add("")
    add(
        f"Check: `{boundary['check']}`; refusals: `{len(boundary['refusals'])}`."
    )
    add("")
    add(
        f"`src/tools/emit.rs`: lines `{boundary['emit']['lines']}`, bytes "
        f"`{boundary['emit']['bytes']}`, raw string blocks "
        f"`{boundary['emit']['raw_string_blocks']}` "
        f"(`{boundary['emit']['raw_string_bytes']}` B), opaque proof-string blocks "
        f"`{boundary['emit']['proof_string_blocks']}` "
        f"(`{boundary['emit']['proof_string_bytes']}` B), `macro_rules!` "
        f"`{boundary['emit']['macro_rules']}`."
    )
    add("")
    add("| dedicated module | lines | bytes | raw blocks | proof blocks | proof bytes | pub const &str | macro_rules |")
    add("|---|---:|---:|---:|---:|---:|---:|---:|")
    for path, item in boundary["dedicated_modules"].items():
        add(
            f"| `{path}` | {item['lines']} | {item['bytes']} | "
            f"{item['raw_string_blocks']} | {item['proof_string_blocks']} | "
            f"{item['proof_string_bytes']} | {item['pub_const_str']} | "
            f"{item['macro_rules']} |"
        )
    add("")
    add(
        f"All `arith_derive` files: `{boundary['arith_derive_all']['files']}` files, "
        f"`{boundary['arith_derive_all']['lines']}` lines, "
        f"`{boundary['arith_derive_all']['bytes']}` bytes, proof-string blocks "
        f"`{boundary['arith_derive_all']['proof_string_blocks']}`."
    )
    add("")
    add("## Sources and digests")
    add("")
    add("| path | role | bytes | sha256 |")
    add("|---|---|---:|---|")
    for src in report["sources"]:
        add(
            f"| `{src['path']}` | {src['role']} | {src['bytes']} | `{src['sha256']}` |"
        )
    add("")
    return "\n".join(lines)


def render_json(report: dict) -> str:
    return json.dumps(report, indent=2, sort_keys=True) + "\n"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--check",
        action="store_true",
        help="verify committed outputs match a fresh deterministic render",
    )
    args = parser.parse_args(argv)
    report = build_report()
    json_text = render_json(report)
    md_text = render_md(report)
    if args.check:
        ok = True
        for path, expected in ((JSON_OUT, json_text), (MD_OUT, md_text)):
            if not path.is_file() or path.read_text(encoding="utf-8") != expected:
                print(f"xcii708 report: MISMATCH {rel(path)}", file=sys.stderr)
                ok = False
        if not ok:
            return 1
        print(f"report: OK {JSON_OUT} {MD_OUT}")
        return 0
    JSON_OUT.write_text(json_text, encoding="utf-8")
    MD_OUT.write_text(md_text, encoding="utf-8")
    print(f"report: wrote {JSON_OUT} {MD_OUT}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
