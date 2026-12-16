#!/usr/bin/env python3
"""Deterministic report for the XCII.695 phase-local memory optimisation.

Reads the committed receipts (XCII.637/XCII.638), the stored run logs under
git-ignored ``.bench/xcii695`` (digests recorded), and regenerates the tracked
constructor variants ``opt`` / ``opt_profile`` to verify the answer bytes.

Usage:
    python3 research/experiments/xcii695/optimisation.py
    python3 research/experiments/xcii695/optimisation.py --check
"""

from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
JSON_OUT = HERE / "optimisation.json"
MD_OUT = HERE / "optimisation.md"
GEN_PATH = ROOT / "research/dev-corpus/mont/gen_tactics.py"
RECEIPTS = {
    "xcii637": ROOT / "research/receipts/xcii637-montmul-top-carry.md",
    "xcii638": ROOT / "research/receipts/xcii638-montmul-width9.md",
}
RUNS = {
    "base_profile_n4": {
        "n": 4, "variant": "profile", "kind": "fresh_committed_lib_profile",
        "path": ROOT / ".bench/xcii695/profile_n4.run.out",
    },
    "base_profile_n5": {
        "n": 5, "variant": "profile", "kind": "fresh_committed_lib_profile",
        "path": ROOT / ".bench/xcii695/profile_n5.run.out",
    },
    "opt_profile_n5": {
        "n": 5, "variant": "opt_profile", "kind": "opt_profile",
        "path": ROOT / ".bench/xcii695/opt_profile_n5.run.out",
    },
    "opt_n4": {
        "n": 4, "variant": "opt", "kind": "opt_unprofiled",
        "path": ROOT / ".bench/xcii695/opt_n4.run.out",
    },
    "opt_n5": {
        "n": 5, "variant": "opt", "kind": "opt_unprofiled",
        "path": ROOT / ".bench/xcii695/opt_n5.run.out",
    },
    "opt_n6": {
        "n": 6, "variant": "opt", "kind": "opt_unprofiled",
        "path": ROOT / ".bench/xcii695/opt_n6.run.out",
    },
}
ANSWER_FILES = {
    4: ROOT / ".bench/xcii695/opt/montmul_n4.tactic",
    5: ROOT / ".bench/xcii695/opt/montmul_n5.tactic",
    6: ROOT / ".bench/xcii695/opt/montmul_n6.tactic",
}
PHASE_TAGS = [
    "tactic_entry", "derive_start", "after_nths", "after_splits",
    "after_cells", "after_pins", "after_lows", "after_bnds",
    "before_rounds", "after_round_data", "after_rounds", "after_pcells",
    "after_rows", "after_prod", "after_final_prove", "correction_done",
]


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def sha256_text(text: str) -> str:
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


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
    spec = importlib.util.spec_from_file_location("xcii695_opt_gen", GEN_PATH)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


def historical_rows():
    row_re = re.compile(
        r"^\|\s*(\d+)\s*\|\s*`CheckedVerdict`\s*\|\s*(\d+)\s*/\s*(\d+)\s*\|"
        r"\s*`([0-9a-f]{64})`\s*\|\s*([\d,]+)\s*kB\s*\((\d+G)\)\s*\|$"
    )
    rows = {}
    for name in ("xcii637", "xcii638"):
        text = RECEIPTS[name].read_text(encoding="utf-8")
        for line in text.splitlines():
            m = row_re.match(line.strip())
            if not m:
                continue
            n = int(m.group(1))
            rows[n] = {
                "n": n,
                "peak_rss_kb": int(m.group(5).replace(",", "")),
                "cap": m.group(6),
                "answer_sha256": m.group(4),
                "source": f"research/receipts/{RECEIPTS[name].name}",
            }
    return rows


def parse_prof_log(path: Path):
    if not path.is_file():
        return None
    text = path.read_text(encoding="utf-8", errors="replace")
    phases = []
    cap_line = None
    verdict_line = None
    for line in text.splitlines():
        if line.startswith("PROF "):
            body = line[5:]
            m = re.match(
                r"(.*?) vmhwm_kb=(\d+) kB heap=(\d+) live=(\d+) top=(\d+) "
                r"minor=(\d+) major=(\d+)", body
            )
            if m:
                phases.append(
                    {
                        "tag": m.group(1),
                        "vmhwm_kb": int(m.group(2)),
                        "heap_words": int(m.group(3)),
                        "live_words": int(m.group(4)),
                        "top_heap_words": int(m.group(5)),
                        "minor_words": int(m.group(6)),
                        "major_words": int(m.group(7)),
                    }
                )
        elif line.startswith("cap.sh:"):
            cap_line = line
        elif line.startswith("CheckedVerdict "):
            verdict_line = line
    return {"phases": phases, "cap_line": cap_line, "verdict_line": verdict_line}


def parse_run(path: Path):
    if not path.is_file():
        return {"present": False, "path": rel(path)}
    text = path.read_text(encoding="utf-8", errors="replace")
    cap_line = None
    cap_fields = None
    verdict_line = None
    sealed_line = None
    markers = {}
    for line in text.splitlines():
        if line.startswith("cap.sh:"):
            cap_line = line
            m = re.search(
                r"group=(\d+) rc=(\d+) sampled_group_peak_rss_kb=(\d+) "
                r"max_process_vmhwm_kb=(\d+) elapsed_s=([0-9.]+)",
                line,
            )
            if m:
                cap_fields = {
                    "group": int(m.group(1)),
                    "rc": int(m.group(2)),
                    "sampled_group_peak_rss_kb": int(m.group(3)),
                    "max_process_vmhwm_kb": int(m.group(4)),
                    "elapsed_s": float(m.group(5)),
                }
        elif line.startswith("CheckedVerdict "):
            verdict_line = line
        elif line.startswith("sealed: CHECKED"):
            sealed_line = line
        else:
            for key in ("CELL_DERIVED", "PINS", "LOWS", "TOP_ZEROS",
                        "DERIVED_TOTAL", "FINAL_HYPS"):
                if line.startswith(key + " "):
                    try:
                        markers[key] = int(line.split(None, 1)[1])
                    except ValueError:
                        pass
            if line.startswith("BNDS "):
                m = re.match(r"BNDS (\d+) COMPS (\d+) WVBS (\d+)$", line)
                if m:
                    markers["BNDS"] = int(m.group(1))
                    markers["COMPS"] = int(m.group(2))
                    markers["WVBS"] = int(m.group(3))
    verdict = None
    if verdict_line:
        def field(name):
            m = re.search(name + r"=([^\s]+)", verdict_line)
            return m.group(1) if m else None
        verdict = {
            "theorem": field("theorem"),
            "conclusion_sha256": field("conclusion_sha256"),
            "answer_sha256": field("answer_sha256"),
            "hyp": field("hyp"),
            "frees": field("frees"),
            "mask": field("mask"),
            "source": field("source"),
            "line": verdict_line,
        }
    return {
        "present": True,
        "path": rel(path),
        "bytes": path.stat().st_size,
        "sha256": sha256_file(path),
        "cap_line": cap_line,
        "cap_fields": cap_fields,
        "verdict": verdict,
        "sealed_line": sealed_line,
        "markers": markers,
    }


def phase_table(base_log, opt_log):
    if base_log is None or opt_log is None:
        return []
    base_by_tag = {}
    for p in base_log["phases"]:
        base_by_tag.setdefault(p["tag"], p)
    opt_by_tag = {}
    for p in opt_log["phases"]:
        opt_by_tag.setdefault(p["tag"], p)
    rows = []
    for tag in PHASE_TAGS:
        b = base_by_tag.get(tag)
        o = opt_by_tag.get(tag)
        if b is None and o is None:
            continue
        row = {"tag": tag}
        for prefix, item in (("base", b), ("opt", o)):
            if item is None:
                row[prefix] = None
            else:
                row[prefix] = {
                    "vmhwm_kb": item["vmhwm_kb"],
                    "live_words": item["live_words"],
                    "heap_words": item["heap_words"],
                    "top_heap_words": item["top_heap_words"],
                }
        if row["base"] and row["opt"]:
            row["delta_live_words"] = row["opt"]["live_words"] - row["base"]["live_words"]
            row["delta_vmhwm_kb"] = row["opt"]["vmhwm_kb"] - row["base"]["vmhwm_kb"]
        rows.append(row)
    return rows


def build_report():
    gen = load_constructor()
    hist = historical_rows()
    runs = {}
    for name, spec in RUNS.items():
        rec = parse_run(spec["path"])
        rec.update({"n": spec["n"], "variant": spec["variant"], "kind": spec["kind"]})
        runs[name] = rec

    variants = {}
    for n in (4, 5, 6):
        opt_text = gen.generate_tactic(n, variant="opt")
        opt_bytes = opt_text.encode("utf-8")
        stored = ANSWER_FILES[n]
        stored_bytes = stored.read_bytes() if stored.is_file() else b""
        if stored_bytes != opt_bytes:
            raise SystemExit(
                f"stored opt answer {rel(stored)} does not match tracked generator"
            )
        prof_text = gen.generate_tactic(n, variant="opt_profile")
        variants[str(n)] = {
            "n": n,
            "opt_bytes": len(opt_bytes),
            "opt_sha256": hashlib.sha256(opt_bytes).hexdigest(),
            "opt_profile_bytes": len(prof_text.encode("utf-8")),
            "opt_profile_sha256": sha256_text(prof_text),
            "matches_generator": True,
        }

    base_profile_n5 = parse_prof_log(RUNS["base_profile_n5"]["path"])
    opt_profile_n5 = parse_prof_log(RUNS["opt_profile_n5"]["path"])

    comparisons = []
    for n in (4, 5, 6):
        h = hist[n]
        opt = runs[f"opt_n{n}"]
        item = {
            "n": n,
            "historical_baseline_peak_rss_kb": h["peak_rss_kb"],
            "historical_baseline_cap": h["cap"],
            "historical_baseline_source": h["source"],
            "opt_peak_rss_kb": opt["cap_fields"]["sampled_group_peak_rss_kb"]
            if opt.get("present") and opt.get("cap_fields") else None,
            "opt_rc": opt["cap_fields"]["rc"] if opt.get("present") and opt.get("cap_fields") else None,
            "opt_elapsed_s": opt["cap_fields"]["elapsed_s"] if opt.get("present") and opt.get("cap_fields") else None,
            "opt_answer_sha256": opt["verdict"]["answer_sha256"] if opt.get("verdict") else None,
            "opt_conclusion_sha256": opt["verdict"]["conclusion_sha256"] if opt.get("verdict") else None,
            "opt_hyp": opt["verdict"]["hyp"] if opt.get("verdict") else None,
            "opt_frees": opt["verdict"]["frees"] if opt.get("verdict") else None,
            "historical_delta_kb": None,
            "historical_delta_pct": None,
            "fresh_committed_lib_baseline_peak_rss_kb": None,
            "fresh_delta_kb": None,
            "fresh_delta_pct": None,
        }
        if item["opt_peak_rss_kb"] is not None:
            item["historical_delta_kb"] = item["opt_peak_rss_kb"] - h["peak_rss_kb"]
            item["historical_delta_pct"] = round(
                100.0 * item["historical_delta_kb"] / h["peak_rss_kb"], 2
            )
        fresh_key = f"base_profile_n{n}"
        if fresh_key in runs and runs[fresh_key].get("present") and runs[fresh_key].get("cap_fields"):
            fresh_kb = runs[fresh_key]["cap_fields"]["sampled_group_peak_rss_kb"]
            item["fresh_committed_lib_baseline_peak_rss_kb"] = fresh_kb
            item["fresh_delta_kb"] = item["opt_peak_rss_kb"] - fresh_kb
            item["fresh_delta_pct"] = round(
                100.0 * item["fresh_delta_kb"] / fresh_kb, 2
            )
        comparisons.append(item)

    # Width-5 phase comparison uses the two fresh profile logs (both with probes).
    phase_rows = phase_table(base_profile_n5, opt_profile_n5)
    base_n5 = runs["base_profile_n5"]
    optprof_n5 = runs["opt_profile_n5"]
    phase_summary = {
        "base_profile_peak_rss_kb": base_n5["cap_fields"]["sampled_group_peak_rss_kb"]
        if base_n5.get("present") and base_n5.get("cap_fields") else None,
        "opt_profile_peak_rss_kb": optprof_n5["cap_fields"]["sampled_group_peak_rss_kb"]
        if optprof_n5.get("present") and optprof_n5.get("cap_fields") else None,
        "base_top_heap_words": base_profile_n5["phases"][-1]["top_heap_words"]
        if base_profile_n5 and base_profile_n5["phases"] else None,
        "opt_top_heap_words": opt_profile_n5["phases"][-1]["top_heap_words"]
        if opt_profile_n5 and opt_profile_n5["phases"] else None,
    }
    if phase_summary["base_profile_peak_rss_kb"] and phase_summary["opt_profile_peak_rss_kb"]:
        phase_summary["delta_kb"] = (
            phase_summary["opt_profile_peak_rss_kb"]
            - phase_summary["base_profile_peak_rss_kb"]
        )
        phase_summary["delta_pct"] = round(
            100.0
            * phase_summary["delta_kb"]
            / phase_summary["base_profile_peak_rss_kb"],
            2,
        )

    sources = []
    for name, path in RECEIPTS.items():
        sources.append(source_record(path, f"committed receipt {name}"))
    sources.append(source_record(GEN_PATH, "tracked constructor (opt/profile variants)"))
    for n, path in ANSWER_FILES.items():
        sources.append(source_record(path, f"stored opt answer n={n}"))
    for name, spec in RUNS.items():
        sources.append(source_record(spec["path"], f"{name} run log"))
    for name in ("profile_n5", "diag_n5"):
        sources.append(source_record(ROOT / f".bench/xcii695/{name}.run.out", f"{name} diagnostic log"))
    sources.append(source_record(ROOT / ".bench/xcii695/build_mont_help.out", "committed helper build/load-test log"))

    limits = [
        "Kernel checks were run for the opt variant at widths 4, 5 and 6 only; widths 7, 8 and 9 were not run (no memory/time budget), so the width-9 3.27 GB point is not yet shown improved.",
        "Historical baseline peaks for widths 4..6 come from committed receipts XCII.637/XCII.638 (scratch helper build); the fresh committed-library baseline profile logs exist only for widths 4 and 5. Width 4 is near the ~350-362 MB helper-module load floor, so its delta is small and the historical 330,388 kB figure used an earlier scratch helper build.",
        "Instrumented `profile`/`opt_profile` logs add /proc polling and heap probes; peak differences between instrumented and unprofiled runs are a few MB (width 4: fresh base profile 361,844 kB vs unprofiled opt 350,876 kB).",
        "Each sealed capture spends ~623 s just evaluating the committed mont_help module (load-test peak 362,000 kB); the actual proof phase is ~25-70 s of the ~650-695 s elapsed time. Peak RSS still includes the helper-load major-heap high-water in both baseline and opt.",
        "The diagnostic at width 5 measured only 26,092 term nodes across the 397 hypothesis theorems, while live words jumped from 27.1M at tactic_entry to 51.4M at derive_start; the dominant retained proof state is therefore the outer symbolic-execution proof state/continuation and its goal/heap high-water, not the hypothesis equation terms themselves. The opt variant prunes what it can inside derive_tac and forces major collection at phase boundaries.",
        "The opt variant is a deterministic generator variant behind `--variant opt`; the committed base answers (widths 4..9, including the n=4 template) are unchanged and their sha256 tests still pass.",
    ]
    return {
        "experiment": "XCII.695",
        "task": "T11.109.8",
        "optimisation": "phase-local proof-state pruning + lazy boundary scan + early split_ths/count-only checklist + POP_ASSUM_LIST + Gc.full_major at phase boundaries",
        "variants": variants,
        "runs": runs,
        "historical_baseline": {str(n): hist[n] for n in (4, 5, 6)},
        "comparisons": comparisons,
        "width5_phase_profile": {
            "summary": phase_summary,
            "phases": phase_rows,
        },
        "sources": sources,
        "limits": limits,
    }


def render_md(report) -> str:
    lines = []
    lines.append("# XCII.695 — Montgomery constructor memory optimisation")
    lines.append("")
    lines.append("Deterministic report from `research/experiments/xcii695/optimisation.py`.")
    lines.append("The tracked generator variant `--variant opt` applies generic phase-local")
    lines.append("proof-state pruning; the committed base answers remain unchanged.")
    lines.append("")
    lines.append("## Optimisation applied (`--variant opt`)")
    lines.append("")
    lines.append("- lazy boundary/complement/word-bitval scan for every width (previously n=9 only);")
    lines.append("- compute `split_ths` immediately after round construction so heavy round records die after the top-carry loop;")
    lines.append("- keep only integer counts for `cell_derived`, `pins`, `bnds`, `comps`, `wvbs`, `top_zeros` instead of retaining theorem lists for the unused `base_derived`;")
    lines.append("- use `POP_ASSUM_LIST` instead of `ASSUM_LIST` so the goal assumption list is emptied before `derive_tac`;")
    lines.append("- force `Gc.full_major ()` after the dead-list phase and after the top-carry loop.")
    lines.append("")
    lines.append("## Before / after kernel checks")
    lines.append("")
    lines.append("| n | historical baseline kB | opt kB | Δ vs historical | fresh committed-lib baseline kB | Δ vs fresh | opt verdict | answer sha256 (12) |")
    lines.append("|---:|---:|---:|---:|---:|---:|---|---|")
    for c in report["comparisons"]:
        hist = f"{c['historical_baseline_peak_rss_kb']:,}"
        opt = f"{c['opt_peak_rss_kb']:,}" if c["opt_peak_rss_kb"] is not None else "—"
        dhist = (
            f"{c['historical_delta_kb']:+,} kB ({c['historical_delta_pct']:+.2f}%)"
            if c["historical_delta_kb"] is not None
            else "—"
        )
        fresh = (
            f"{c['fresh_committed_lib_baseline_peak_rss_kb']:,}"
            if c["fresh_committed_lib_baseline_peak_rss_kb"] is not None
            else "—"
        )
        dfresh = (
            f"{c['fresh_delta_kb']:+,} kB ({c['fresh_delta_pct']:+.2f}%)"
            if c["fresh_delta_kb"] is not None
            else "—"
        )
        verdict = "CheckedVerdict" if c["opt_hyp"] == "0" else "?"
        sha = (c["opt_answer_sha256"] or "—")[:12]
        lines.append(
            f"| {c['n']} | {hist} | {opt} | {dhist} | {fresh} | {dfresh} | {verdict} (hyp={c['opt_hyp']}, frees={c['opt_frees']}) | `{sha}` |"
        )
    lines.append("")
    lines.append("Width-5 instrumented profile comparison (both fresh, committed helper library):")
    lines.append("")
    s = report["width5_phase_profile"]["summary"]
    if s["base_profile_peak_rss_kb"] and s["opt_profile_peak_rss_kb"]:
        lines.append(
            f"- peak RSS: {s['base_profile_peak_rss_kb']:,} kB -> {s['opt_profile_peak_rss_kb']:,} kB ({s['delta_kb']:+,} kB, {s['delta_pct']:+.2f}%)"
        )
    if s["base_top_heap_words"] and s["opt_top_heap_words"]:
        lines.append(
            f"- top_heap_words: {s['base_top_heap_words']:,} -> {s['opt_top_heap_words']:,} words"
        )
    lines.append("")
    lines.append("Selected width-5 phase probes (`live_words`):")
    lines.append("")
    lines.append("| phase | base live | opt live | Δ live | base VmHWM kB | opt VmHWM kB |")
    lines.append("|---|---:|---:|---:|---:|---:|")
    for row in report["width5_phase_profile"]["phases"]:
        b, o = row.get("base"), row.get("opt")
        if not b and not o:
            continue
        bl = f"{b['live_words']:,}" if b else "—"
        ol = f"{o['live_words']:,}" if o else "—"
        dl = f"{row['delta_live_words']:+,}" if "delta_live_words" in row else "—"
        bh = f"{b['vmhwm_kb']:,}" if b else "—"
        oh = f"{o['vmhwm_kb']:,}" if o else "—"
        lines.append(f"| {row['tag']} | {bl} | {ol} | {dl} | {bh} | {oh} |")
    lines.append("")
    lines.append("## Variant answer bytes (tracked generator, deterministic)")
    lines.append("")
    lines.append("| n | opt bytes | opt sha256 | opt_profile sha256 |")
    lines.append("|---:|---:|---|---|")
    for n in ("4", "5", "6"):
        v = report["variants"][n]
        lines.append(
            f"| {n} | {v['opt_bytes']} | `{v['opt_sha256']}` | `{v['opt_profile_sha256']}` |"
        )
    lines.append("")
    lines.append("## Verdict lines (verbatim)")
    lines.append("")
    for name in ("opt_n4", "opt_n5", "opt_n6", "opt_profile_n5"):
        run = report["runs"][name]
        if run.get("present") and run.get("verdict"):
            lines.append(f"- `{name}` (`{run['path']}`):")
            lines.append("")
            lines.append("```text")
            lines.append(run["cap_line"] or "")
            lines.append(run["verdict"]["line"])
            lines.append(run["sealed_line"] or "")
            lines.append("```")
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
    lines.append("## Limits")
    lines.append("")
    for item in report["limits"]:
        lines.append(f"- {item}")
    lines.append("")
    return "\n".join(lines)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args(argv)
    report = build_report()
    json_text = json.dumps(report, indent=2, sort_keys=True) + "\n"
    md_text = render_md(report)
    if args.check:
        ok = True
        if not JSON_OUT.is_file() or JSON_OUT.read_text() != json_text:
            print(f"optimisation: OUT OF DATE {JSON_OUT}", file=sys.stderr)
            ok = False
        if not MD_OUT.is_file() or MD_OUT.read_text() != md_text:
            print(f"optimisation: OUT OF DATE {MD_OUT}", file=sys.stderr)
            ok = False
        if not ok:
            return 1
        print(f"optimisation: OK {JSON_OUT} {MD_OUT}")
        return 0
    JSON_OUT.write_text(json_text)
    MD_OUT.write_text(md_text)
    print(f"wrote {JSON_OUT} ({len(json_text)} bytes)")
    print(f"wrote {MD_OUT} ({len(md_text)} bytes)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
