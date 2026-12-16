#!/usr/bin/env python3
"""XCII.672 Part C -- sequential sealed-kernel sweep over the fresh-seed madd population.

Loads the 20 fresh-seed schedule-reordering variants from
``research/experiments/xcii672/generator-manifest.json`` (already emitted once
by ``generate_madd_variants.py``) and kernel-checks each emitted answer
sequentially against the variant's own object through:

    tools/cap.sh --timeout 900 8G -- tools/sealed_capture.sh \\
      --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \\
      --statement <abs variant.query> --library-dir .bench/xcii34/gen \\
      --object <abs variant.object> --answer <abs variant.answer> \\
      --exec-ctor X86_MK_CORE_EXEC_RULE --cap 8G --timeout 900 \\
      --workdir <abs .bench/xcii672/fresh_<idx>>

Never two HOL/kernel sessions at once.  Every capped command receives the
absolute ``TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii672/sessions.jsonl``.
Live frozen binaries/lock are verified against ``research/sealed/frozen.json``
before and after the sweep.  Resumable via ``.bench/xcii672/results.jsonl``.
"""

import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve()
REPO = HERE.parents[3]
sys.path.insert(0, str(HERE.parent))
import generate_madd_variants as gen  # noqa: E402

DEFAULT_GENERATOR_MANIFEST = "research/experiments/xcii672/generator-manifest.json"
DEFAULT_RESULTS = ".bench/xcii672/results.jsonl"
DEFAULT_VARIANT_MANIFEST = "research/experiments/xcii672/variant-manifest.json"
DEFAULT_SWEEP_FREEZE = "research/experiments/xcii672/sweep-freeze.json"
DEFAULT_LEDGER = ".bench/xcii672/sessions.jsonl"

TASK = "x86.bignum_madd.BIGNUM_MADD_CORRECT"
THEOREM = "BIGNUM_MADD_CORRECT"
ARCH = "x86"
LIBRARY = ".bench/xcii34/gen"
CAP = "8G"
TIMEOUT = "900"

VERDICT_RE = re.compile(r"^===VERDICT===\s+(.*)$", re.MULTILINE)
FIELD_RE = re.compile(r"(\w+)=([^\s]+)")
CAP_RE = re.compile(r"^cap\.sh:.*$", re.MULTILINE)
REJECT_RE = re.compile(r"^Rejection:\s*(\w+)", re.MULTILINE)
REJECTION_LINE_RE = re.compile(r"^Rejection:.*$", re.MULTILINE)


def sha256_file(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def rel(path):
    try:
        return str(Path(path).resolve().relative_to(REPO))
    except ValueError:
        return str(path)


def count_ledger_lines(path):
    if not Path(path).is_file():
        return 0
    return sum(1 for line in Path(path).read_text().splitlines() if line.strip())


def load_fresh_plan(generator_manifest):
    data = json.loads(Path(generator_manifest).read_text())
    block = data["operators"]["schedule_reordering"]
    items = []
    for v in block["variants"]:
        items.append({
            "part": "fresh",
            "operator": "schedule_reordering",
            "index": v["index"],
            "candidate_index": v.get("candidate_index"),
            "attempt": v.get("attempt"),
            "seed": data["seeds"]["schedule_reordering"],
            "object": v["object"],
            "object_sha256": v["object_sha256"],
            "object_bytes": v["object_bytes"],
            "query": v["generated_query"],
            "query_sha256": v["generated_query_sha256"],
            "query_equals_frozen": v["generated_query_equals_frozen"],
            "emitter_command": v.get("emitter_command"),
            "emitter_rc": v["emitter_rc"],
            "emitter_cap_line": v.get("emitter_cap_line"),
            "emitter_stdout": v.get("emitter_stdout"),
            "emitter_stderr": v.get("emitter_stderr"),
            "answer": v.get("answer"),
            "answer_sha256": v.get("answer_sha256"),
            "answer_bytes": v.get("answer_bytes"),
            "emitter_refusal_class": v.get("refusal_class"),
            "emitter_refusal_text": v.get("refusal_text"),
            "metadata": v.get("metadata"),
            "layout": {
                "text_size": v.get("text_size"),
                "ret_full_offset": v.get("ret_full_offset"),
                "ret_stripped_offset": v.get("ret_stripped_offset"),
                "derived_code_span": v.get("derived_code_span"),
                "derived_exit_label": v.get("derived_exit_label"),
                "layout_changed": v.get("layout_changed"),
            },
            "labels_and_targets_preserved": v.get("labels_and_targets_preserved"),
            "object_control_flow_preserved": v.get("object_control_flow_preserved"),
        })
    return data, items


def parse_output(text):
    split = text.split("===EXEC CTOR===", 1)
    kernel_part = split[0]
    adjudication_part = split[1] if len(split) > 1 else ""

    verdict_match = VERDICT_RE.search(kernel_part)
    verdict_line = verdict_match.group(0).strip() if verdict_match else None
    fields = dict(FIELD_RE.findall(verdict_match.group(1))) if verdict_match else {}

    kernel_caps = CAP_RE.findall(kernel_part)
    outer_caps = CAP_RE.findall(adjudication_part)
    kernel_cap = kernel_caps[-1] if kernel_caps else None
    outer_cap = outer_caps[-1] if outer_caps else None
    kernel_rc = None
    if kernel_cap:
        m = re.search(r"rc=(\d+)", kernel_cap)
        if m:
            kernel_rc = int(m.group(1))

    reject_match = REJECT_RE.search(adjudication_part or text)
    rejection_line_match = REJECTION_LINE_RE.search(adjudication_part or text)
    if reject_match:
        admission = reject_match.group(1)
    elif "sealed: CHECKED" in text or "sealed: ADMITTED" in text:
        admission = "Admitted"
    elif "sealed: REFUSED" in text:
        admission = "refused-other"
    else:
        admission = "not-adjudicated"

    tactic_exception_text = None
    if "===TACTIC EXCEPTION===" in kernel_part:
        after = kernel_part.split("===TACTIC EXCEPTION===", 1)[1]
        for marker in ("===RESIDUAL===", "===END==="):
            if marker in after:
                after = after.split(marker, 1)[0]
        tactic_exception_text = after.strip()

    residual_text = None
    if "===RESIDUAL===" in kernel_part and "===END===" in kernel_part:
        residual_text = kernel_part.split("===RESIDUAL===", 1)[1].split(
            "===END===", 1)[0].strip()

    return {
        "verdict_line": verdict_line,
        "status": fields.get("status"),
        "theorem": fields.get("theorem"),
        "hyp": fields.get("hyp"),
        "frees": fields.get("frees"),
        "axiom_mask": fields.get("axiom_mask"),
        "conclusion_sha256": fields.get("conclusion_sha256"),
        "verdict_object_sha256": fields.get("object_sha256"),
        "axiom_mask_ok": fields.get("axiom_mask") == "1,2,3",
        "closed": "===CLOSED===" in kernel_part,
        "residual_marker": "===RESIDUAL===" in kernel_part,
        "tactic_exception": "===TACTIC EXCEPTION===" in kernel_part,
        "residual_text": residual_text,
        "tactic_exception_text": tactic_exception_text,
        "kernel_cap_line": kernel_cap,
        "outer_cap_line": outer_cap,
        "kernel_rc": kernel_rc,
        "admission_class": admission,
        "rejection_line": rejection_line_match.group(0) if rejection_line_match else None,
        "cap_lines": CAP_RE.findall(text),
    }


def run_one(item, env, ledger):
    idx = item["index"]
    log_dir = REPO / ".bench/xcii672/fresh_logs"
    log_dir.mkdir(parents=True, exist_ok=True)
    log_path = log_dir / f"kernel_{idx:03d}.log"
    workdir = REPO / f".bench/xcii672/fresh_{idx:03d}"

    if item.get("emitter_rc") != 0 or not item.get("answer"):
        return {
            "kernel_status": "not-emitted",
            "note": "emitter refused this variant; no answer to check",
            "checked": False,
            "object_bound": False,
            "sealed_rc": None,
            "elapsed_s": 0.0,
            "log": None,
            "workdir": None,
        }, 0.0

    workdir.mkdir(parents=True, exist_ok=True)
    statement = str((REPO / item["query"]).resolve())
    obj = str((REPO / item["object"]).resolve())
    answer = str((REPO / item["answer"]).resolve())
    command = [
        "tools/cap.sh", "--timeout", TIMEOUT, CAP, "--",
        "tools/sealed_capture.sh",
        "--task", TASK, "--arch", ARCH,
        "--statement", statement,
        "--library-dir", LIBRARY,
        "--object", obj,
        "--answer", answer,
        "--exec-ctor", "X86_MK_CORE_EXEC_RULE",
        "--cap", CAP, "--timeout", TIMEOUT,
        "--workdir", str(workdir.resolve()),
    ]
    env = dict(env)
    env["TEKMERION_CAP_LEDGER"] = str(ledger)
    started = time.time()
    proc = subprocess.run(command, cwd=str(REPO), capture_output=True, text=True,
                          env=env)
    elapsed = time.time() - started
    combined = proc.stdout + proc.stderr
    log_path.write_text(combined)

    parsed = parse_output(combined)
    parsed["sealed_rc"] = proc.returncode
    parsed["elapsed_s"] = round(elapsed, 3)
    parsed["log"] = rel(log_path)
    parsed["workdir"] = rel(workdir)
    parsed["command"] = command
    parsed["object_bound"] = (
        parsed["verdict_object_sha256"] == item["object_sha256"])

    if parsed["verdict_line"]:
        parsed["kernel_status"] = parsed["status"] or "verdict-no-status"
    elif "cap.sh: TIMEOUT" in combined or proc.returncode == 124:
        parsed["kernel_status"] = "capped"
    elif parsed["tactic_exception"]:
        parsed["kernel_status"] = "tactic-failed"
    elif "COMPILE FAILED" in combined:
        parsed["kernel_status"] = "compile-failed"
    elif "LINK FAILED" in combined:
        parsed["kernel_status"] = "link-failed"
    elif parsed["residual_marker"] and not parsed["closed"]:
        parsed["kernel_status"] = "residual-goals"
    else:
        parsed["kernel_status"] = "no-verdict"

    parsed["checked"] = (
        parsed["kernel_status"] == "checked"
        and parsed["theorem"] == THEOREM
        and parsed["hyp"] == "0"
        and parsed["frees"] == "0"
        and parsed["axiom_mask"] == "1,2,3"
        and parsed["object_bound"]
    )
    return parsed, elapsed


def empty_counts():
    return {
        "total": 0, "emitted": 0, "not_emitted": 0,
        "kernel_checked": 0, "kernel_not_checked": 0,
        "tactic_failed": 0, "residual_goals": 0, "capped": 0,
        "no_verdict": 0, "compile_or_link_failed": 0, "not_run": 0,
    }


def classify_count(entry, counts):
    counts["total"] += 1
    status = entry.get("kernel_status")
    if status == "not-emitted":
        counts["not_emitted"] += 1
        return
    if status == "not-run":
        counts["not_run"] += 1
        return
    if entry.get("emitted"):
        counts["emitted"] += 1
    if entry.get("checked"):
        counts["kernel_checked"] += 1
        return
    counts["kernel_not_checked"] += 1
    if status == "tactic-failed":
        counts["tactic_failed"] += 1
    elif status == "residual-goals":
        counts["residual_goals"] += 1
    elif status == "capped":
        counts["capped"] += 1
    elif status in {"compile-failed", "link-failed"}:
        counts["compile_or_link_failed"] += 1
    else:
        counts["no_verdict"] += 1


def rate_table(c):
    total = c["total"]
    emitted = c["emitted"]
    checked = c["kernel_checked"]
    return {
        "emitted_over_total": f"{emitted}/{total}",
        "emitted_percent": round(100.0 * emitted / total, 2) if total else 0.0,
        "kernel_checked_over_total": f"{checked}/{total}",
        "kernel_checked_over_total_percent": (
            round(100.0 * checked / total, 2) if total else 0.0),
        "kernel_checked_over_emitted": f"{checked}/{emitted}" if emitted else "0/0",
        "kernel_checked_over_emitted_percent": (
            round(100.0 * checked / emitted, 2) if emitted else 0.0),
    }


def build_entries(items, rows):
    by_key = {(r["part"], r["index"]): r for r in rows}
    entries = []
    counts = empty_counts()
    admission_counts = {}
    for item in items:
        part, op, idx = item["part"], item["operator"], item["index"]
        row = by_key.get((part, idx), {})
        status = row.get("kernel_status", "not-run")
        entry = {
            "part": part,
            "operator": op,
            "index": idx,
            "candidate_index": item.get("candidate_index"),
            "attempt": item.get("attempt"),
            "seed": item.get("seed"),
            "object": item["object"],
            "object_sha256": item["object_sha256"],
            "object_bytes": item.get("object_bytes"),
            "query": item["query"],
            "query_sha256": item["query_sha256"],
            "query_equals_frozen": item.get("query_equals_frozen"),
            "emitter_rc": item.get("emitter_rc"),
            "emitted": item.get("emitter_rc") == 0 and bool(item.get("answer")),
            "emitter_command": item.get("emitter_command"),
            "emitter_cap_line": item.get("emitter_cap_line"),
            "emitter_stdout": item.get("emitter_stdout"),
            "emitter_stderr": item.get("emitter_stderr"),
            "emitter_refusal_class": item.get("emitter_refusal_class"),
            "emitter_refusal_text": item.get("emitter_refusal_text"),
            "answer": item.get("answer"),
            "answer_sha256": item.get("answer_sha256"),
            "answer_bytes": item.get("answer_bytes"),
            "answer_equals_standard": (
                item.get("answer_sha256") == gen.EXPECTED_BASELINE_ANSWER_SHA256),
            "kernel_status": status,
            "verdict_line": row.get("verdict_line"),
            "status": row.get("status"),
            "theorem": row.get("theorem"),
            "hyp": row.get("hyp"),
            "frees": row.get("frees"),
            "axiom_mask": row.get("axiom_mask"),
            "axiom_mask_ok": row.get("axiom_mask_ok"),
            "conclusion_sha256": row.get("conclusion_sha256"),
            "verdict_object_sha256": row.get("verdict_object_sha256"),
            "object_bound": row.get("object_bound", False),
            "checked": row.get("checked", False),
            "admission_class": row.get("admission_class"),
            "rejection_line": row.get("rejection_line"),
            "closed": row.get("closed"),
            "residual_marker": row.get("residual_marker"),
            "tactic_exception": row.get("tactic_exception"),
            "residual_text": row.get("residual_text"),
            "tactic_exception_text": row.get("tactic_exception_text"),
            "sealed_rc": row.get("sealed_rc"),
            "kernel_rc": row.get("kernel_rc"),
            "kernel_cap_line": row.get("kernel_cap_line"),
            "outer_cap_line": row.get("outer_cap_line"),
            "elapsed_s": row.get("elapsed_s"),
            "log": row.get("log"),
            "transcript_sha256": (sha256_file(REPO / row["log"])
                                  if row.get("log") else None),
            "workdir": row.get("workdir"),
            "note": row.get("note"),
            "layout": item.get("layout"),
            "labels_and_targets_preserved": item.get("labels_and_targets_preserved"),
            "object_control_flow_preserved": item.get("object_control_flow_preserved"),
            "mutations": item.get("metadata"),
        }
        classify_count(entry, counts)
        adm = entry.get("admission_class")
        if adm:
            admission_counts[adm] = admission_counts.get(adm, 0) + 1
        entries.append(entry)
    return entries, counts, admission_counts


def write_manifest(path, generator_manifest, generator_data, items, rows, stop,
                   freeze_before, freeze_after, freeze_unchanged, ledger_info):
    entries, counts, admission_counts = build_entries(items, rows)
    manifest = {
        "manifest": rel(path),
        "experiment": "XCII.672",
        "task": ("XCII.672 fresh-seed x86 bignum_madd schedule-reordering "
                 "population sealed-kernel verification under the refrozen "
                 "release engine (seed 6721, 8G cap)"),
        "generator_manifest": rel(generator_manifest),
        "generator_manifest_sha256": sha256_file(generator_manifest),
        "seeds": generator_data.get("seeds"),
        "operators_order": ["schedule_reordering"],
        "freeze_before": freeze_before,
        "freeze_after": freeze_after,
        "freeze_unchanged": freeze_unchanged,
        "ledger": ledger_info,
        "stop": stop,
        "part_c": {
            "target": generator_data.get("targets", {}).get("schedule_reordering"),
            "candidate_budget": generator_data.get("targets", {}).get(
                "schedule_reordering_candidate_budget"),
            "dedupe_prior_manifests": generator_data.get("dedupe", {}).get(
                "prior_manifests"),
            "dedupe_prior_digests_union_count": generator_data.get("dedupe", {}).get(
                "prior_digests_union_count"),
            "dedupe_all_distinct": generator_data.get("dedupe", {}).get("all_distinct"),
            "dedupe_prior_overlap_selected": generator_data.get("dedupe", {}).get(
                "prior_overlap_selected"),
            "dedupe_duplicates_skipped_by_kind": generator_data.get("dedupe", {}).get(
                "duplicates_skipped_by_kind"),
        },
        "counts": {"fresh": counts, "overall": counts},
        "overall_counts": counts,
        "pass_rates": {"fresh": rate_table(counts), "overall": rate_table(counts)},
        "admission_class_counts": admission_counts,
        "variants": entries,
    }
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    Path(path).write_text(json.dumps(manifest, indent=2) + "\n")
    return manifest


def write_sweep_freeze(path, generator_manifest, generator_data, freeze_before,
                       freeze_after, freeze_unchanged, ledger, stop):
    frozen = json.loads((REPO / "research/sealed/frozen.json").read_text())
    bins = {b["name"]: b for b in frozen["engine_binaries"]}
    frozen_json_sha = sha256_file(REPO / "research/sealed/frozen.json")
    config = {
        k: os.environ.get(k)
        for k in sorted(os.environ)
        if k.startswith("TEKMERION_")
    }
    config.pop("TEKMERION_CAP_LEDGER", None)
    data = {
        "schema": "tekmerion-sweep-freeze/2",
        "experiment": "XCII.672",
        "task": "T11.108.11",
        "generator_path": rel(HERE.parent / "generate_madd_variants.py"),
        "generator_sha256": sha256_file(HERE.parent / "generate_madd_variants.py"),
        "population_manifest_path": rel(generator_manifest),
        "population_manifest_sha256": sha256_file(generator_manifest),
        "variant_manifest_path": rel(REPO / DEFAULT_VARIANT_MANIFEST),
        "frozen_json_path": "research/sealed/frozen.json",
        "frozen_json_sha256": frozen_json_sha,
        "engine_profile": frozen.get("engine_profile"),
        "emitter_sha256": bins["emit_x86"]["sha256"],
        "emitter_bytes": bins["emit_x86"]["bytes"],
        "emit_sha256": bins["emit"]["sha256"],
        "emit_bytes": bins["emit"]["bytes"],
        "cargo_lock_sha256": frozen["cargo_lock"]["sha256"],
        "cargo_lock_bytes": frozen["cargo_lock"]["bytes"],
        "git_revision": freeze_before.get("git_revision"),
        "seeds": generator_data.get("seeds"),
        "identity": {
            "emitter_sha256": bins["emit_x86"]["sha256"],
            "emit_sha256": bins["emit"]["sha256"],
            "cargo_lock_sha256": frozen["cargo_lock"]["sha256"],
            "frozen_json_sha256": frozen_json_sha,
            "git_revision": freeze_before.get("git_revision"),
            "generator_sha256": sha256_file(
                HERE.parent / "generate_madd_variants.py"),
            "population_manifest_sha256": sha256_file(generator_manifest),
            "seeds": generator_data.get("seeds"),
            "kernel": {
                "hol_entry": {
                    item["path"]: item["sha256"]
                    for item in [frozen["hol"]["entry_point"]]
                },
                "library_digests": {
                    item["path"]: item["sha256"]
                    for item in frozen["hol"]["library"]
                },
                "kernel_library_digests": {
                    item["path"]: item["sha256"]
                    for item in frozen["kernel_library"]
                },
            },
            "configuration": config,
            "budgets": {"cap": CAP, "timeout": TIMEOUT, "emit_timeout": gen.EMIT_TIMEOUT},
        },
        "live_freeze_before": freeze_before,
        "live_freeze_after": freeze_after,
        "freeze_unchanged": freeze_unchanged,
        "ledger": ledger,
        "records_in_ledger": count_ledger_lines(REPO / ledger["path"]),
        "stop": stop,
    }
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    Path(path).write_text(json.dumps(data, indent=2) + "\n")
    return data


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--generator-manifest", default=DEFAULT_GENERATOR_MANIFEST)
    parser.add_argument("--results", default=DEFAULT_RESULTS)
    parser.add_argument("--write-manifest", default=DEFAULT_VARIANT_MANIFEST)
    parser.add_argument("--sweep-freeze", default=DEFAULT_SWEEP_FREEZE)
    parser.add_argument("--ledger", default=DEFAULT_LEDGER)
    parser.add_argument("--max", type=int, default=0)
    args = parser.parse_args(argv)

    generator_manifest = REPO / args.generator_manifest
    ledger = (REPO / args.ledger).resolve()
    ledger.parent.mkdir(parents=True, exist_ok=True)
    os.environ["TEKMERION_CAP_LEDGER"] = str(ledger)
    env = dict(os.environ)

    if not generator_manifest.is_file():
        print(f"run_sweep: missing generator manifest {generator_manifest}",
              file=sys.stderr)
        return 2
    generator_data, fresh_items = load_fresh_plan(generator_manifest)
    if len(fresh_items) != 20:
        print(f"run_sweep: expected 20 fresh variants, got {len(fresh_items)}",
              file=sys.stderr)
        return 2

    ledger_before = count_ledger_lines(ledger)
    print(f"sweep: ledger={rel(ledger)} records_before={ledger_before}", flush=True)
    freeze_before = gen.verify_frozen()
    print(f"sweep: freeze ok emit_x86={freeze_before['checks'][0]['live_sha256']} "
          f"emit={freeze_before['checks'][1]['live_sha256']} "
          f"Cargo.lock={freeze_before['checks'][2]['live_sha256']} "
          f"frozen_json={freeze_before['frozen_json_sha256']} "
          f"rev={(freeze_before['git_revision'] or '')[:12]}", flush=True)

    results_path = REPO / args.results
    results_path.parent.mkdir(parents=True, exist_ok=True)
    rows = []
    done = set()
    if results_path.is_file():
        for line in results_path.read_text().splitlines():
            if line.strip():
                row = json.loads(line)
                rows.append(row)
                done.add((row["part"], row["index"]))

    new_runs = 0
    for item in fresh_items:
        key = (item["part"], item["index"])
        if key in done:
            continue
        if args.max and new_runs >= args.max:
            break
        row, elapsed = run_one(item, env, ledger)
        full = {
            "part": item["part"],
            "operator": item["operator"],
            "index": item["index"],
            "seed": item.get("seed"),
            **row,
        }
        with results_path.open("a") as handle:
            handle.write(json.dumps(full) + "\n")
        rows.append(full)
        done.add(key)
        new_runs += 1
        print(f"[{len(done):2d}/{len(fresh_items)}] {item['part']:5s} "
              f"{item['operator']:20s} {item['index']:03d} "
              f"{full.get('kernel_status'):12s} hyp={full.get('hyp')} "
              f"frees={full.get('frees')} mask={full.get('axiom_mask')} "
              f"theorem={full.get('theorem')} bound={full.get('object_bound')} "
              f"adm={full.get('admission_class')} rc={full.get('sealed_rc')} "
              f"{elapsed:.1f}s", flush=True)
        write_manifest(
            REPO / args.write_manifest, generator_manifest, generator_data,
            fresh_items, rows, "in progress", freeze_before, freeze_before, True,
            {"path": rel(ledger), "records_before": ledger_before,
             "records_after": count_ledger_lines(ledger)})

    freeze_after = gen.verify_frozen()
    freeze_unchanged = (
        [c["live_sha256"] for c in freeze_before["checks"]]
        == [c["live_sha256"] for c in freeze_after["checks"]]
        and freeze_before["git_revision"] == freeze_after["git_revision"])
    if not freeze_unchanged:
        print("sweep: FREEZE CHANGED DURING RUN", file=sys.stderr)
        write_manifest(
            REPO / args.write_manifest, generator_manifest, generator_data,
            fresh_items, rows, "freeze changed during run", freeze_before,
            freeze_after, False,
            {"path": rel(ledger), "records_before": ledger_before,
             "records_after": count_ledger_lines(ledger)})
        return 3
    print("sweep: freeze unchanged after run", flush=True)

    attempted = {(r["part"], r["index"]) for r in rows}
    if all((item["part"], item["index"]) in attempted for item in fresh_items):
        stop = f"completed all {len(fresh_items)} variants"
    else:
        stop = f"stopped after {len(attempted)}/{len(fresh_items)} variants"
    ledger_after = count_ledger_lines(ledger)
    ledger_info = {
        "path": rel(ledger),
        "records_before": ledger_before,
        "records_after": ledger_after,
        "records_added_by_invocation": ledger_after - ledger_before,
    }
    manifest = write_manifest(
        REPO / args.write_manifest, generator_manifest, generator_data,
        fresh_items, rows, stop, freeze_before, freeze_after, freeze_unchanged,
        ledger_info)
    write_sweep_freeze(
        REPO / args.sweep_freeze, generator_manifest, generator_data,
        freeze_before, freeze_after, freeze_unchanged, ledger_info, stop)
    print("counts:", json.dumps(manifest["counts"], sort_keys=True), flush=True)
    print("pass_rates:", json.dumps(manifest["pass_rates"], sort_keys=True), flush=True)
    print("admission_class_counts:", json.dumps(
        manifest["admission_class_counts"], sort_keys=True), flush=True)
    print("stop:", stop, flush=True)
    print("manifest:", args.write_manifest, flush=True)
    print("sweep-freeze:", args.sweep_freeze, flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
