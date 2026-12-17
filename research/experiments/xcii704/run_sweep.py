#!/usr/bin/env python3
"""XCII.704 -- sequential sealed-kernel sweep over the fresh seed-6923 register
variants emitted by ``generate_cmadd_variants.py``.

One variant at a time.  Before the first kernel (and before each variant) the
host memory guard (``tools/mem_guard.sh --cap 8G``) and ``free -g`` are
recorded and must allow.  Each variant runs exactly one capped
``tools/sealed_capture.sh`` command with an 8G cap and 900 s timeout; no cap is
raised and a cap that fires is recorded as ``capped`` and stops the sweep.
``research/experiments/xcii704/sweep-freeze.json`` is written before any
kernel check with the base commit, frozen digests, Cargo.lock, baseline answer,
memory check, caps and variant list.  The live frozen binaries/lock are
verified against ``research/sealed/frozen.json`` before the first variant and
again after the last.  Every capped command receives an absolute
``TEKMERION_CAP_LEDGER`` pointing at ``.bench/xcii704/sessions.jsonl``.

Results are written to ``.bench/xcii704/results.jsonl`` and the combined
manifest to ``research/experiments/xcii704/variant-manifest.json``.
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
import generate_cmadd_variants as gen  # noqa: E402

EXPERIMENT = "XCII.704"
TASK = "x86.bignum_cmadd.BIGNUM_CMADD_CORRECT"
ARCH = "x86"
LIBRARY = ".bench/xcii34/gen"
CAP = "8G"
TIMEOUT = "900"
GENERATOR_MANIFEST = HERE.parent / "generator-manifest.json"
SWEEP_FREEZE = HERE.parent / "sweep-freeze.json"
VARIANT_MANIFEST = HERE.parent / "variant-manifest.json"
OUT_ROOT = REPO / ".bench/xcii704"
RESULTS_JSONL = OUT_ROOT / "results.jsonl"
LEDGER = OUT_ROOT / "sessions.jsonl"
LOG_DIR = OUT_ROOT / "logs"
OPERATORS = ["register_permutation"]
ABBREV = {"register_permutation": "reg"}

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


def load_plan(generator_manifest):
    data = json.loads(Path(generator_manifest).read_text())
    plan = []
    for op in OPERATORS:
        block = data["operators"][op]
        for variant in block["variants"]:
            emitted = variant["emitter_rc"] == 0
            meta = variant.get("metadata") or {}
            plan.append({
                "operator": op,
                "index": variant["index"],
                "candidate_index": variant.get("candidate_index"),
                "seed": data["seeds"][op],
                "role_map": meta.get("role_map"),
                "save_slot": meta.get("save_slot"),
                "object": variant["object"],
                "object_sha256": variant["object_sha256"],
                "object_bytes": variant["object_bytes"],
                "query": variant["generated_query"],
                "query_sha256": variant["generated_query_sha256"],
                "query_equals_frozen": variant["generated_query_equals_frozen"],
                "derived_code_span": variant["derived_code_span"],
                "derived_entry_label": variant.get("derived_entry_label", "0x1"),
                "derived_exit_label": variant["derived_exit_label"],
                "maychange_added_regs": variant.get("maychange_added_regs", []),
                "statement_adaptation": variant.get("statement_adaptation"),
                "ret_full_offset": variant["ret_full_offset"],
                "ret_stripped_offset": variant["ret_stripped_offset"],
                "emitter_rc": variant["emitter_rc"],
                "emitted": emitted,
                "emitter_refusal_class": variant.get("refusal_class"),
                "emitter_refusal_text": variant.get("refusal_text"),
                "answer": variant.get("answer"),
                "answer_sha256": variant.get("answer_sha256"),
                "answer_bytes": variant.get("answer_bytes"),
                "metadata": meta,
            })
    return data, plan


def count_ledger_lines(path):
    if not path.is_file():
        return 0
    return sum(1 for line in path.read_text().splitlines() if line.strip())


def memory_check():
    mem_guard = subprocess.run(
        ["tools/mem_guard.sh", "--cap", CAP],
        cwd=str(REPO), capture_output=True, text=True)
    free = subprocess.run(
        ["free", "-g"], cwd=str(REPO), capture_output=True, text=True)
    guard_text = (mem_guard.stdout + mem_guard.stderr).strip()
    free_text = free.stdout.strip()
    allow = mem_guard.returncode == 0 and "verdict=allow" in guard_text
    return {
        "mem_guard_rc": mem_guard.returncode,
        "mem_guard": guard_text,
        "free_g": free_text,
        "allow": allow,
    }


def verify_baseline(generator_data):
    baseline = generator_data.get("baseline_original") or {}
    answer = REPO / baseline.get("answer", "")
    live_sha = sha256_file(answer) if answer.is_file() else None
    live_bytes = answer.stat().st_size if answer.is_file() else None
    ok = (
        live_sha == gen.EXPECTED_BASELINE_ANSWER_SHA256
        and live_bytes == gen.EXPECTED_BASELINE_ANSWER_BYTES
        and baseline.get("answer_sha256") == gen.EXPECTED_BASELINE_ANSWER_SHA256
        and baseline.get("answer_bytes") == gen.EXPECTED_BASELINE_ANSWER_BYTES
    )
    return {
        "path": baseline.get("answer"),
        "sha256": live_sha,
        "bytes": live_bytes,
        "expected_sha256": gen.EXPECTED_BASELINE_ANSWER_SHA256,
        "expected_bytes": gen.EXPECTED_BASELINE_ANSWER_BYTES,
        "match": ok,
    }


def freeze_variants(plan):
    keys = (
        "operator", "index", "candidate_index", "seed", "role_map",
        "save_slot", "object", "object_sha256", "object_bytes", "query",
        "query_sha256", "answer", "answer_sha256", "answer_bytes", "emitted",
        "statement_adaptation",
    )
    return [{k: item.get(k) for k in keys} for item in plan]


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
    if "sealed: ADMITTED" in text:
        admission = "Admitted"
    elif reject_match:
        admission = reject_match.group(1)
    elif "sealed: REFUSED" in text:
        admission = "refused-other"
    else:
        admission = "not-adjudicated"

    return {
        "verdict_line": verdict_line,
        "status": fields.get("status"),
        "hyp": fields.get("hyp"),
        "frees": fields.get("frees"),
        "axiom_mask": fields.get("axiom_mask"),
        "conclusion_sha256": fields.get("conclusion_sha256"),
        "verdict_object_sha256": fields.get("object_sha256"),
        "axiom_mask_ok": fields.get("axiom_mask") == "1,2,3",
        "closed": "===CLOSED===" in kernel_part,
        "residual_marker": "===RESIDUAL===" in kernel_part,
        "tactic_exception": "===TACTIC EXCEPTION===" in kernel_part,
        "kernel_cap_line": kernel_cap,
        "outer_cap_line": outer_cap,
        "kernel_rc": kernel_rc,
        "admission_class": admission,
        "rejection_line": rejection_line_match.group(0) if rejection_line_match else None,
        "cap_lines": CAP_RE.findall(text),
    }


def run_one(item, memory):
    op = item["operator"]
    idx = item["index"]
    short = ABBREV[op]
    log_path = LOG_DIR / f"kernel_{short}_{idx:03d}.log"
    workdir = OUT_ROOT / f"sealed_{short}_{idx:03d}"

    base = {
        "operator": op,
        "index": idx,
        "candidate_index": item.get("candidate_index"),
        "seed": item["seed"],
        "role_map": item.get("role_map"),
        "save_slot": item.get("save_slot"),
        "object": item["object"],
        "object_sha256": item["object_sha256"],
        "object_bytes": item["object_bytes"],
        "query": item["query"],
        "query_sha256": item["query_sha256"],
        "answer": item.get("answer"),
        "answer_sha256": item.get("answer_sha256"),
        "answer_bytes": item.get("answer_bytes"),
        "emitted": item["emitted"],
        "statement_adaptation": item.get("statement_adaptation"),
        "memory_before": memory,
    }
    if not item["emitted"]:
        base.update({
            "kernel_status": "not-emitted",
            "note": ("generator refused the generated-query emission; "
                     "no answer to check"),
            "checked": False,
            "object_bound": False,
            "sealed_rc": None,
            "elapsed_s": 0.0,
            "log": None,
            "workdir": None,
        })
        return base, 0.0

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
    env = dict(os.environ)
    env["TEKMERION_CAP_LEDGER"] = str(LEDGER.resolve())
    started = time.time()
    proc = subprocess.run(command, cwd=str(REPO), capture_output=True,
                          text=True, env=env)
    elapsed = time.time() - started
    combined = proc.stdout + proc.stderr
    LOG_DIR.mkdir(parents=True, exist_ok=True)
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
        and parsed["hyp"] == "0"
        and parsed["frees"] == "0"
        and parsed["axiom_mask"] == "1,2,3"
        and parsed["object_bound"]
    )
    base.update(parsed)
    return base, elapsed


def empty_counts():
    return {
        "total": 0,
        "emitted": 0,
        "not_emitted": 0,
        "kernel_checked": 0,
        "kernel_not_checked": 0,
        "tactic_failed": 0,
        "residual_goals": 0,
        "capped": 0,
        "no_verdict": 0,
        "compile_or_link_failed": 0,
        "not_run": 0,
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


def write_manifest(path, generator_manifest, generator_data, plan, rows, stop,
                   freeze_before, freeze_after, freeze_unchanged, ledger_info,
                   sweep_freeze_path):
    by_key = {(r["operator"], r["index"]): r for r in rows}
    entries = []
    counts = {op: empty_counts() for op in OPERATORS}
    overall = empty_counts()
    admission_counts = {}
    answer_groups = {op: {} for op in OPERATORS}
    for item in plan:
        op, idx = item["operator"], item["index"]
        row = by_key.get((op, idx), {})
        status = row.get("kernel_status", "not-run")
        entry = {
            "operator": op,
            "index": idx,
            "candidate_index": item.get("candidate_index"),
            "seed": item["seed"],
            "role_map": item.get("role_map"),
            "save_slot": item.get("save_slot"),
            "object": item["object"],
            "object_sha256": item["object_sha256"],
            "object_bytes": item["object_bytes"],
            "query": item["query"],
            "query_sha256": item["query_sha256"],
            "query_equals_frozen": item["query_equals_frozen"],
            "ret_full_offset": item["ret_full_offset"],
            "ret_stripped_offset": item["ret_stripped_offset"],
            "derived_code_span": item["derived_code_span"],
            "derived_entry_label": item["derived_entry_label"],
            "derived_exit_label": item["derived_exit_label"],
            "maychange_added_regs": item.get("maychange_added_regs", []),
            "statement_adaptation": item.get("statement_adaptation"),
            "emitter_rc": item["emitter_rc"],
            "emitted": item["emitted"],
            "emitter_refusal_class": item["emitter_refusal_class"],
            "emitter_refusal_text": item["emitter_refusal_text"],
            "answer": item["answer"],
            "answer_sha256": item["answer_sha256"],
            "answer_bytes": item["answer_bytes"],
            "kernel_status": status,
            "verdict_line": row.get("verdict_line"),
            "status": row.get("status"),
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
            "sealed_rc": row.get("sealed_rc"),
            "kernel_rc": row.get("kernel_rc"),
            "kernel_cap_line": row.get("kernel_cap_line"),
            "outer_cap_line": row.get("outer_cap_line"),
            "cap_lines": row.get("cap_lines"),
            "elapsed_s": row.get("elapsed_s"),
            "log": row.get("log"),
            "transcript_sha256": (sha256_file(REPO / row["log"])
                                  if row.get("log") else None),
            "workdir": row.get("workdir"),
            "memory_before": row.get("memory_before"),
            "note": row.get("note"),
        }
        if status == "not-run":
            entry["note"] = stop
        classify_count(entry, counts[op])
        classify_count(entry, overall)
        if entry.get("emitted"):
            counts[op]["emitted"] += 1
            overall["emitted"] += 1
            if entry.get("answer_sha256"):
                answer_groups[op].setdefault(entry["answer_sha256"], []).append(idx)
        if entry.get("admission_class"):
            admission_counts[entry["admission_class"]] = (
                admission_counts.get(entry["admission_class"], 0) + 1)
        entries.append(entry)

    normalisation_groups = {
        op: {
            "distinct_answer_hashes": len(groups),
            "groups": {
                sha: {"indices": indices, "size": len(indices)}
                for sha, indices in sorted(groups.items())
            },
        }
        for op, groups in answer_groups.items()
    }

    manifest = {
        "manifest": rel(path),
        "experiment": generator_data.get("experiment"),
        "source_generator_manifest": rel(generator_manifest),
        "source_generator_manifest_sha256": sha256_file(generator_manifest),
        "sweep_freeze": rel(sweep_freeze_path),
        "sweep_freeze_sha256": sha256_file(sweep_freeze_path),
        "seeds": generator_data.get("seeds"),
        "operators_order": OPERATORS,
        "freeze_before": freeze_before,
        "freeze_after": freeze_after,
        "freeze_unchanged": freeze_unchanged,
        "ledger": ledger_info,
        "stop": stop,
        "counts": counts,
        "overall_counts": overall,
        "pass_rates": {
            op: rate_table(counts[op]) for op in OPERATORS
        } | {"overall": rate_table(overall)},
        "admission_class_counts": admission_counts,
        "normalisation_groups": normalisation_groups,
        "variants": entries,
    }
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    Path(path).write_text(json.dumps(manifest, indent=2) + "\n")
    return manifest


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--max", type=int, default=0,
                        help="optional cap on new kernel runs (0 = all)")
    args = parser.parse_args(argv)

    OUTPUT_ROOT_FOR_RESULTS = RESULTS_JSONL
    OUTPUT_ROOT_FOR_RESULTS.parent.mkdir(parents=True, exist_ok=True)
    LOG_DIR.mkdir(parents=True, exist_ok=True)

    if not GENERATOR_MANIFEST.is_file():
        print(f"sweep: missing {rel(GENERATOR_MANIFEST)}", file=sys.stderr)
        return 2
    generator_data, plan = load_plan(GENERATOR_MANIFEST)
    ordered = sorted(plan, key=lambda p: (
        OPERATORS.index(p["operator"]), p["index"]))
    ledger_before = count_ledger_lines(LEDGER)
    print(f"sweep: ledger={rel(LEDGER)} records_before={ledger_before}",
          flush=True)

    freeze_before = gen.verify_frozen()
    if not freeze_before["match"]:
        print("sweep: frozen engine does not match research/sealed/frozen.json",
              file=sys.stderr)
        return 2
    print(f"sweep: freeze ok emit_x86={freeze_before['checks'][0]['live_sha256']} "
          f"Cargo.lock={freeze_before['checks'][2]['live_sha256']} "
          f"rev={(freeze_before['git_revision'] or '')[:12]}", flush=True)

    baseline = verify_baseline(generator_data)
    if not baseline["match"]:
        print("sweep: baseline answer does not match the sealed original",
              file=sys.stderr)
        return 2
    print(f"sweep: baseline ok sha256={baseline['sha256']} "
          f"bytes={baseline['bytes']}", flush=True)

    results_path = OUTPUT_ROOT_FOR_RESULTS
    rows = []
    done = set()
    if results_path.is_file():
        for line in results_path.read_text().splitlines():
            if line.strip():
                row = json.loads(line)
                if (row.get("kernel_status") == "no-verdict"
                        and row.get("residual_marker")
                        and not row.get("closed")
                        and not row.get("tactic_exception")
                        and not row.get("verdict_line")):
                    row["kernel_status"] = "residual-goals"
                rows.append(row)
                done.add((row["operator"], row["index"]))

    # Write the pre-run freeze record before any kernel check.
    existing = None
    if SWEEP_FREEZE.is_file():
        try:
            loaded = json.loads(SWEEP_FREEZE.read_text())
            if loaded.get("experiment") == EXPERIMENT:
                existing = loaded
        except json.JSONDecodeError:
            existing = None
    if existing is None:
        memory = memory_check()
        if not memory["allow"]:
            print(f"sweep: memory guard refused before any kernel: "
                  f"{memory['mem_guard']}", file=sys.stderr)
            return 2
        freeze_pre = {
            "experiment": EXPERIMENT,
            "task": TASK,
            "base_commit": freeze_before["git_revision"],
            "frozen_json": {
                "path": freeze_before["frozen_json"],
                "sha256": freeze_before["frozen_json_sha256"],
            },
            "engine_binaries": freeze_before["checks"],
            "freeze_check_map": {
                c["label"]: {
                    "path": c["path"],
                    "sha256": c["live_sha256"],
                    "bytes": c["live_bytes"],
                }
                for c in freeze_before["checks"]
            },
            "cargo_lock": {
                "path": "Cargo.lock",
                "sha256": next(c["live_sha256"] for c in freeze_before["checks"]
                               if c["label"] == "Cargo.lock"),
                "bytes": next(c["live_bytes"] for c in freeze_before["checks"]
                              if c["label"] == "Cargo.lock"),
            },
            "baseline_answer": baseline,
            "mem_guard": memory,
            "caps": {"cap": CAP, "timeout_s": int(TIMEOUT)},
            "library_dir": LIBRARY,
            "ledger": rel(LEDGER),
            "ledger_records_before": ledger_before,
            "generator_manifest": {
                "path": rel(GENERATOR_MANIFEST),
                "sha256": sha256_file(GENERATOR_MANIFEST),
            },
            "variants": freeze_variants(ordered),
            "written_before_any_kernel_check": True,
        }
        SWEEP_FREEZE.write_text(json.dumps(freeze_pre, indent=2) + "\n")
    else:
        freeze_pre = existing
    print(f"sweep: sweep-freeze={rel(SWEEP_FREEZE)} "
          f"variants={len(freeze_pre['variants'])}", flush=True)

    new_runs = 0
    stop_reason = None
    for position, item in enumerate(ordered, start=1):
        key = (item["operator"], item["index"])
        if key in done:
            continue
        if args.max and new_runs >= args.max:
            break
        memory = memory_check()
        if not memory["allow"]:
            stop_reason = (f"memory guard refused before "
                           f"{item['operator']} {item['index']:03d}: "
                           f"{memory['mem_guard']}")
            print(f"sweep: {stop_reason}", file=sys.stderr, flush=True)
            break
        op, idx = item["operator"], item["index"]
        row, elapsed = run_one(item, memory)
        rows.append(row)
        done.add(key)
        new_runs += 1
        with results_path.open("a") as handle:
            handle.write(json.dumps(row) + "\n")
        print(f"[{position:02d}/{len(ordered):02d}] {op} {idx:03d} "
              f"{row.get('kernel_status'):12s} hyp={row.get('hyp')} "
              f"frees={row.get('frees')} mask={row.get('axiom_mask')} "
              f"bound={row.get('object_bound')} adm={row.get('admission_class')} "
              f"{row.get('elapsed_s', elapsed):.1f}s", flush=True)
        if row.get("kernel_status") == "capped":
            stop_reason = (
                f"cap fired on {op} {idx:03d}; recorded as capped and stopped "
                f"without rerun")
            break

    freeze_after = gen.verify_frozen()
    freeze_unchanged = (
        freeze_before["frozen_json_sha256"] == freeze_after["frozen_json_sha256"]
        and [c["live_sha256"] for c in freeze_before["checks"]]
        == [c["live_sha256"] for c in freeze_after["checks"]]
        and freeze_before["git_revision"] == freeze_after["git_revision"]
    )
    if not freeze_unchanged:
        print("sweep: FREEZE CHANGED DURING RUN", file=sys.stderr)
        stop_reason = stop_reason or "freeze changed during run"

    attempted = {(r["operator"], r["index"]) for r in rows}
    complete = all((item["operator"], item["index"]) in attempted for item in ordered)
    if stop_reason is None:
        stop = (f"completed all {len(ordered)} variants" if complete
                else f"in progress: {len(attempted)}/{len(ordered)} variants")
    else:
        stop = stop_reason

    ledger_after = count_ledger_lines(LEDGER)
    ledger_info = {
        "path": rel(LEDGER),
        "records_before": freeze_pre.get("ledger_records_before", ledger_before),
        "records_after": ledger_after,
        "records_added_by_sweep": (
            ledger_after - freeze_pre.get("ledger_records_before", ledger_before)),
    }

    # Update the freeze record with post-run freeze state and stop/counts.
    freeze_pre["freeze_after"] = freeze_after
    freeze_pre["freeze_unchanged"] = freeze_unchanged
    freeze_pre["ledger_records_after"] = ledger_after
    freeze_pre["stop"] = stop
    freeze_pre["capped"] = any(r.get("kernel_status") == "capped" for r in rows)
    SWEEP_FREEZE.write_text(json.dumps(freeze_pre, indent=2) + "\n")

    manifest = write_manifest(
        VARIANT_MANIFEST, GENERATOR_MANIFEST, generator_data, ordered, rows,
        stop, freeze_before, freeze_after, freeze_unchanged, ledger_info,
        SWEEP_FREEZE)
    print("counts:", json.dumps(manifest["counts"], sort_keys=True), flush=True)
    print("overall:", json.dumps(manifest["overall_counts"], sort_keys=True),
          flush=True)
    print("pass_rates:", json.dumps(manifest["pass_rates"], sort_keys=True),
          flush=True)
    print("admission_class_counts:", json.dumps(
        manifest["admission_class_counts"], sort_keys=True), flush=True)
    print("normalisation_groups:", json.dumps(
        manifest["normalisation_groups"], sort_keys=True), flush=True)
    print("stop:", stop, flush=True)
    print("manifest:", rel(VARIANT_MANIFEST), flush=True)
    if not freeze_unchanged:
        return 3
    if any(r.get("kernel_status") == "capped" for r in rows):
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
