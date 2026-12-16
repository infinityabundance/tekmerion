#!/usr/bin/env python3
"""XCII.669 -- sequential sealed-kernel sweep over transferred and fresh madd schedules.

Part A (``--prepare-part-a`` then kernel sweep):
  The 27 XCII.464 schedule-reordering rows XCII.542 found labelled ``checked``
  only by answer-digest transfer.  Objects/queries are located from the committed
  manifests, objects are copied to
  ``.bench/s2n-bignum/x86/generic/bignum_madd_xcii669_<idx>.o`` (originals
  untouched), each variant is emitted once with the frozen release ``emit_x86``
  (capped), and each emitted answer is kernel-checked against the variant's own
  object through ``tools/sealed_capture.sh``.

Part B (fresh population):
  The 20 fresh-seed schedule-reordering variants from
  ``generator-manifest.json``, already emitted once by the generator, each
  kernel-checked sequentially.

Every kernel check runs one at a time through:

    tools/cap.sh --timeout 900 12G -- tools/sealed_capture.sh \\
      --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \\
      --statement <abs variant.query> --library-dir .bench/xcii34/gen \\
      --object <abs variant.object> --answer <abs variant.answer> \\
      --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 900 \\
      --workdir <abs .bench/xcii669/{transferred,fresh}_<idx>>

Never two HOL/kernel processes at once.  All capped commands receive an absolute
``TEKMERION_CAP_LEDGER``.  The live frozen binaries/lock are verified against
``research/sealed/frozen.json`` before and after each invocation.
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

DEFAULT_GENERATOR_MANIFEST = "research/experiments/xcii669/generator-manifest.json"
DEFAULT_PART_A_PLAN = ".bench/xcii669/part_a_plan.json"
DEFAULT_RESULTS = ".bench/xcii669/results.jsonl"
DEFAULT_VARIANT_MANIFEST = "research/experiments/xcii669/variant-manifest.json"
DEFAULT_LEDGER = ".bench/xcii669/sessions.jsonl"

TASK = "x86.bignum_madd.BIGNUM_MADD_CORRECT"
THEOREM = "BIGNUM_MADD_CORRECT"
ARCH = "x86"
LIBRARY = ".bench/xcii34/gen"
CAP = "12G"
TIMEOUT = "900"

STANDARD_ANSWER_SHA256 = (
    "ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927"
)
XCII542_TRANSFERRED = [
    1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 22, 23, 24, 25, 28,
    42, 43, 44, 45, 46, 47, 48, 49,
]
XCII464_VARIANT_MANIFEST = REPO / "research/experiments/xcii464/variant-manifest.json"
XCII533_VARIANT_MANIFEST = REPO / "research/experiments/xcii533/variant-manifest.json"
XCII542_RECEIPT = REPO / "research/receipts/xcii542-verdict-transfer.md"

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


def ledger_path(arg):
    path = Path(arg)
    return path.resolve() if path.is_absolute() else (REPO / path).resolve()


def count_ledger_lines(path):
    if not Path(path).is_file():
        return 0
    return sum(1 for line in Path(path).read_text().splitlines() if line.strip())


# ---------------------------------------------------------------------------
# Part A preparation: verify set, stage objects, emit once
# ---------------------------------------------------------------------------


def derive_xcii542_set():
    data = json.loads(XCII464_VARIANT_MANIFEST.read_text())
    rows = [v for v in data["variants"]
            if v.get("operator") == "schedule_reordering"]
    derived = sorted(v["index"] for v in rows
                     if v.get("answer_sha256") == STANDARD_ANSWER_SHA256)
    if derived != XCII542_TRANSFERRED:
        raise SystemExit(
            f"run_sweep: manifest-derived transferred set {derived} differs "
            f"from the brief/XCII.542 set {XCII542_TRANSFERRED}")
    return data, rows


def prepare_part_a(plan_path, ledger, generator_manifest):
    freeze_before = gen.verify_frozen()
    data464, rows464 = derive_xcii542_set()
    by_index = {v["index"]: v for v in rows464}
    data533 = json.loads(XCII533_VARIANT_MANIFEST.read_text())
    rows533 = [v for v in data533["variants"]
               if v.get("operator") == "schedule_reordering"]
    by_obj533 = {}
    for v in rows533:
        by_obj533.setdefault(v.get("object_sha256"), []).append(v)

    receipt_info = {
        "path": rel(XCII542_RECEIPT),
        "present": XCII542_RECEIPT.is_file(),
        "sha256": sha256_file(XCII542_RECEIPT) if XCII542_RECEIPT.is_file() else None,
    }
    if receipt_info["present"]:
        text = XCII542_RECEIPT.read_text()
        missing_tokens = [str(idx) for idx in XCII542_TRANSFERRED
                          if f"{idx:03d}" not in text and f"{idx:d}" not in text]
        receipt_info["all_listed_indices_token_present"] = not missing_tokens
        receipt_info["missing_index_tokens"] = missing_tokens

    answer_dir = REPO / ".bench/xcii669/answer"
    log_dir = REPO / ".bench/xcii669/transferred_logs"
    answer_dir.mkdir(parents=True, exist_ok=True)
    log_dir.mkdir(parents=True, exist_ok=True)
    s2n_dir = REPO / ".bench/s2n-bignum/x86/generic"
    s2n_dir.mkdir(parents=True, exist_ok=True)
    gen.LEDGER = ledger

    rows = []
    missing = []
    xcii533_overlap = {}
    for idx in XCII542_TRANSFERRED:
        row = by_index.get(idx)
        if row is None:
            missing.append({"index": idx, "reason": "manifest-row-missing"})
            continue
        obj_src = REPO / row["object_path"]
        query_src = REPO / row["query_path"]
        if not obj_src.is_file() or not query_src.is_file():
            # Fallback: look for a row in the XCII.533 manifest with the same
            # object digest and existing files.
            alt = by_obj533.get(row["object_sha256"], [])
            alt_found = None
            for cand in alt:
                co, cq = REPO / cand["object_path"], REPO / cand["query_path"]
                if co.is_file() and cq.is_file():
                    alt_found = cand
                    break
            if alt_found is not None:
                obj_src = REPO / alt_found["object_path"]
                query_src = REPO / alt_found["query_path"]
            else:
                missing.append({
                    "index": idx,
                    "reason": "object-or-query-missing",
                    "object": row.get("object_path"),
                    "query": row.get("query_path"),
                })
                continue
        if sha256_file(obj_src) != row["object_sha256"]:
            missing.append({
                "index": idx,
                "reason": "object-sha256-mismatch",
                "object": row["object_path"],
            })
            continue
        if sha256_file(query_src) != row["query_sha256"]:
            missing.append({
                "index": idx,
                "reason": "query-sha256-mismatch",
                "query": row["query_path"],
            })
            continue

        staged = s2n_dir / f"bignum_madd_xcii669_{idx:03d}.o"
        staged.write_bytes(obj_src.read_bytes())
        if sha256_file(staged) != row["object_sha256"]:
            raise SystemExit(f"run_sweep: staged object digest changed for {idx}")

        answer_path = answer_dir / f"transferred_schedule_reordering_{idx:03d}.answer"
        cmd, rc, out, err = gen.run_emitter_capped(
            staged.resolve(), query_src.resolve(), answer_path.resolve())
        out_path = log_dir / f"emit_{idx:03d}.out"
        err_path = log_dir / f"emit_{idx:03d}.err"
        out_path.write_text(out)
        err_path.write_text(err)
        answer_sha = answer_bytes = None
        if rc == 0 and answer_path.is_file():
            blob = answer_path.read_bytes()
            answer_sha = hashlib.sha256(blob).hexdigest()
            answer_bytes = len(blob)
        elif answer_path.exists():
            answer_path.unlink()
        cap_line = next((line for line in err.splitlines()
                         if line.startswith("cap.sh:")), None)
        xcii533_matches = [
            {
                "index": v["index"],
                "kernel_status": v.get("kernel_status"),
                "admission_class": v.get("admission_class"),
            }
            for v in by_obj533.get(row["object_sha256"], [])
        ]
        if xcii533_matches:
            xcii533_overlap[str(idx)] = xcii533_matches
        rows.append({
            "part": "transferred",
            "operator": "schedule_reordering",
            "index": idx,
            "source_index": idx,
            "seed": data464.get("seeds", {}).get("schedule_reordering"),
            "object": rel(staged),
            "object_sha256": row["object_sha256"],
            "object_bytes": staged.stat().st_size,
            "original_object_source": row["object_path"],
            "query": row["query_path"],
            "query_sha256": row["query_sha256"],
            "query_equals_frozen": row["query_sha256"] == gen.EXPECTED_FROZEN_QUERY_SHA256,
            "emitter_command": cmd,
            "emitter_rc": rc,
            "emitter_cap_line": cap_line,
            "emitter_stdout": rel(out_path),
            "emitter_stderr": rel(err_path),
            "answer": rel(answer_path) if rc == 0 else None,
            "answer_sha256": answer_sha,
            "answer_bytes": answer_bytes,
            "answer_equals_standard": answer_sha == STANDARD_ANSWER_SHA256,
            "old_manifest_answer_sha256": row.get("answer_sha256"),
            "old_manifest_answer_bytes": row.get("answer_bytes"),
            "answer_matches_old_manifest_answer": answer_sha == row.get("answer_sha256"),
            "metadata": {
                "xcii542_transferred": True,
                "old_xcii464_verdict_status": row.get("kernel_status"),
                "old_xcii533_versions": xcii533_matches,
            },
        })
        print(f"part-a emit {idx:03d}: rc={rc} answer={answer_sha[:12] if answer_sha else None} "
              f"standard_match={answer_sha == STANDARD_ANSWER_SHA256} "
              f"object={row['object_sha256'][:12]}", flush=True)

    freeze_after = gen.verify_frozen()
    freeze_unchanged = (
        [c["live_sha256"] for c in freeze_before["checks"]]
        == [c["live_sha256"] for c in freeze_after["checks"]]
        and freeze_before["git_revision"] == freeze_after["git_revision"])
    if not freeze_unchanged:
        raise SystemExit("run_sweep: freeze changed during Part A emission")

    emitted = [r for r in rows if r["emitter_rc"] == 0]
    matches_std = [r["index"] for r in rows if r["answer_equals_standard"]]
    differs_std = [r["index"] for r in rows if not r["answer_equals_standard"]]
    matches_old = [r["index"] for r in rows if r["answer_matches_old_manifest_answer"]]
    differs_old = [r["index"] for r in rows if not r["answer_matches_old_manifest_answer"]]
    plan = {
        "part": "transferred",
        "experiment": "XCII.669",
        "task": TASK,
        "standard_answer_sha256": STANDARD_ANSWER_SHA256,
        "xcII542_targets": XCII542_TRANSFERRED,
        "manifest_derived_targets": [
            v["index"] for v in rows464
            if v.get("answer_sha256") == STANDARD_ANSWER_SHA256],
        "source_manifests": {
            "xcii464_variant_manifest": {
                "path": rel(XCII464_VARIANT_MANIFEST),
                "sha256": sha256_file(XCII464_VARIANT_MANIFEST),
                "schedule_rows": len(rows464),
            },
            "xcii533_variant_manifest": {
                "path": rel(XCII533_VARIANT_MANIFEST),
                "sha256": sha256_file(XCII533_VARIANT_MANIFEST),
                "schedule_rows": len(rows533),
            },
            "xcii542_receipt": receipt_info,
        },
        "missing": missing,
        "rows_requested": len(XCII542_TRANSFERRED),
        "rows_available": len(rows),
        "emitted": len(emitted),
        "answer_matches_standard": matches_std,
        "answer_differs_standard": differs_std,
        "answer_matches_old_manifest": matches_old,
        "answer_differs_old_manifest": differs_old,
        "freeze_before": freeze_before,
        "freeze_after": freeze_after,
        "freeze_unchanged": freeze_unchanged,
        "variants": rows,
    }
    Path(plan_path).parent.mkdir(parents=True, exist_ok=True)
    Path(plan_path).write_text(json.dumps(plan, indent=2) + "\n")
    print(f"part-a plan: requested={len(XCII542_TRANSFERRED)} available={len(rows)} "
          f"missing={len(missing)} emitted={len(emitted)} "
          f"standard_match={len(matches_std)} standard_differs={len(differs_std)}",
          flush=True)
    return plan


# ---------------------------------------------------------------------------
# Plan assembly and kernel execution
# ---------------------------------------------------------------------------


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
    part = item["part"]
    idx = item["index"]
    short = "transferred" if part == "transferred" else "fresh"
    log_dir = REPO / f".bench/xcii669/{short}_logs"
    log_dir.mkdir(parents=True, exist_ok=True)
    log_path = log_dir / f"kernel_{idx:03d}.log"
    workdir = REPO / f".bench/xcii669/{short}_{idx:03d}"

    if item.get("emitter_rc") != 0 or not item.get("answer"):
        return {
            "kernel_status": "not-emitted",
            "note": ("emitter refused this variant; no answer to check"),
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


def write_manifest(path, generator_manifest, generator_data, part_a_plan_path,
                   part_a_plan, items, rows, stop, freeze_before, freeze_after,
                   freeze_unchanged, ledger_info):
    by_key = {(r["part"], r["index"]): r for r in rows}
    entries = []
    counts = {
        "transferred": empty_counts(),
        "fresh": empty_counts(),
        "overall": empty_counts(),
        "operator_schedule_reordering": empty_counts(),
        "transferred_schedule_reordering": empty_counts(),
        "fresh_schedule_reordering": empty_counts(),
    }
    admission_counts = {}
    admission_counts_by_part = {"transferred": {}, "fresh": {}}
    for item in items:
        part, op, idx = item["part"], item["operator"], item["index"]
        row = by_key.get((part, idx), {})
        status = row.get("kernel_status", "not-run")
        entry = {
            "part": part,
            "operator": op,
            "index": idx,
            "source_index": item.get("source_index"),
            "candidate_index": item.get("candidate_index"),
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
            "answer_equals_standard": item.get("answer_equals_standard"),
            "old_manifest_answer_sha256": item.get("old_manifest_answer_sha256"),
            "answer_matches_old_manifest_answer": item.get(
                "answer_matches_old_manifest_answer"),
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
            "note": row.get("note") if status == "not-run" else row.get("note"),
            "metadata": item.get("metadata"),
        }
        if status == "not-run" and not entry["note"]:
            entry["note"] = stop
        classify_count(entry, counts[part])
        classify_count(entry, counts["overall"])
        classify_count(entry, counts["operator_schedule_reordering"])
        classify_count(entry, counts[f"{part}_schedule_reordering"])
        if entry.get("admission_class"):
            admission_counts[entry["admission_class"]] = (
                admission_counts.get(entry["admission_class"], 0) + 1)
            d = admission_counts_by_part[part]
            d[entry["admission_class"]] = d.get(entry["admission_class"], 0) + 1
        entries.append(entry)

    manifest = {
        "manifest": rel(path),
        "experiment": "XCII.669",
        "task": ("XCII.669 x86 bignum_madd schedule robustness: sealed-kernel "
                 "verification of 27 transferred XCII.464 rows and a fresh-seed "
                 "schedule-reordering population under the frozen release engine"),
        "generator_manifest": rel(generator_manifest),
        "generator_manifest_sha256": sha256_file(generator_manifest),
        "part_a_plan": rel(part_a_plan_path),
        "part_a_plan_sha256": (sha256_file(part_a_plan_path)
                               if Path(part_a_plan_path).is_file() else None),
        "seeds": generator_data.get("seeds"),
        "operators_order": ["schedule_reordering"],
        "freeze_before": freeze_before,
        "freeze_after": freeze_after,
        "freeze_unchanged": freeze_unchanged,
        "ledger": ledger_info,
        "stop": stop,
        "part_a": {
            "standard_answer_sha256": STANDARD_ANSWER_SHA256,
            "xcII542_targets": XCII542_TRANSFERRED,
            "missing": part_a_plan.get("missing"),
            "rows_requested": part_a_plan.get("rows_requested"),
            "rows_available": part_a_plan.get("rows_available"),
            "answer_matches_standard": part_a_plan.get("answer_matches_standard"),
            "answer_differs_standard": part_a_plan.get("answer_differs_standard"),
            "answer_matches_old_manifest": part_a_plan.get(
                "answer_matches_old_manifest"),
            "answer_differs_old_manifest": part_a_plan.get(
                "answer_differs_old_manifest"),
            "source_manifests": part_a_plan.get("source_manifests"),
        },
        "part_b": {
            "target": generator_data.get("targets", {}).get("schedule_reordering"),
            "candidate_budget": generator_data.get("targets", {}).get(
                "schedule_reordering_candidate_budget"),
            "dedupe_prior_manifests": generator_data.get("dedupe", {}).get(
                "prior_manifests"),
            "dedupe_prior_digests_union_count": generator_data.get(
                "dedupe", {}).get("prior_digests_union_count"),
            "dedupe_all_distinct": generator_data.get("dedupe", {}).get(
                "all_distinct"),
            "dedupe_prior_overlap_selected": generator_data.get(
                "dedupe", {}).get("prior_overlap_selected"),
        },
        "counts": counts,
        "overall_counts": counts["overall"],
        "pass_rates": {
            "transferred": rate_table(counts["transferred"]),
            "fresh": rate_table(counts["fresh"]),
            "overall": rate_table(counts["overall"]),
            "operator:schedule_reordering": rate_table(
                counts["operator_schedule_reordering"]),
            "transferred/schedule_reordering": rate_table(
                counts["transferred_schedule_reordering"]),
            "fresh/schedule_reordering": rate_table(
                counts["fresh_schedule_reordering"]),
        },
        "admission_class_counts": admission_counts,
        "admission_class_counts_by_part": admission_counts_by_part,
        "variants": entries,
    }
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    Path(path).write_text(json.dumps(manifest, indent=2) + "\n")
    return manifest


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--generator-manifest", default=DEFAULT_GENERATOR_MANIFEST)
    parser.add_argument("--part-a-plan", default=DEFAULT_PART_A_PLAN)
    parser.add_argument("--results", default=DEFAULT_RESULTS)
    parser.add_argument("--write-manifest", default=DEFAULT_VARIANT_MANIFEST)
    parser.add_argument("--ledger", default=DEFAULT_LEDGER)
    parser.add_argument("--prepare-part-a", action="store_true",
                        help="verify/stage/emit the 27 transferred rows, then exit")
    parser.add_argument("--part", choices=["all", "transferred", "fresh"],
                        default="all")
    parser.add_argument("--max", type=int, default=0,
                        help="optional cap on new kernel runs (0 = all)")
    args = parser.parse_args(argv)

    generator_manifest = REPO / args.generator_manifest
    part_a_plan_path = REPO / args.part_a_plan
    ledger = ledger_path(args.ledger)
    ledger.parent.mkdir(parents=True, exist_ok=True)
    os.environ["TEKMERION_CAP_LEDGER"] = str(ledger)

    if args.prepare_part_a:
        prepare_part_a(part_a_plan_path, ledger, generator_manifest)
        return 0

    if not generator_manifest.is_file():
        print(f"run_sweep: missing generator manifest {generator_manifest}",
              file=sys.stderr)
        return 2
    if not part_a_plan_path.is_file():
        print(f"run_sweep: missing Part A plan {part_a_plan_path}; run "
              f"--prepare-part-a first", file=sys.stderr)
        return 2

    generator_data, fresh_items = load_fresh_plan(generator_manifest)
    part_a_plan = json.loads(part_a_plan_path.read_text())
    items = list(part_a_plan["variants"]) + fresh_items
    if args.part == "transferred":
        items = [i for i in items if i["part"] == "transferred"]
    elif args.part == "fresh":
        items = [i for i in items if i["part"] == "fresh"]

    ledger_before = count_ledger_lines(ledger)
    env = dict(os.environ)
    env["TEKMERION_CAP_LEDGER"] = str(ledger)
    print(f"sweep: ledger={rel(ledger)} records_before={ledger_before}", flush=True)

    freeze_before = gen.verify_frozen()
    print(f"sweep: freeze ok emit_x86={freeze_before['checks'][0]['live_sha256']} "
          f"Cargo.lock={freeze_before['checks'][2]['live_sha256']} "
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
    for item in items:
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
        print(f"[{len(done):3d}/{len(items)}] {item['part']:11s} "
              f"{item['operator']:24s} {item['index']:03d} "
              f"{full.get('kernel_status'):12s} hyp={full.get('hyp')} "
              f"frees={full.get('frees')} mask={full.get('axiom_mask')} "
              f"theorem={full.get('theorem')} bound={full.get('object_bound')} "
              f"adm={full.get('admission_class')} rc={full.get('sealed_rc')} "
              f"{elapsed:.1f}s", flush=True)
        write_manifest(
            REPO / args.write_manifest, generator_manifest, generator_data,
            part_a_plan_path, part_a_plan, items, rows, "in progress",
            freeze_before, freeze_before, True,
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
            part_a_plan_path, part_a_plan, items, rows,
            "freeze changed during run", freeze_before, freeze_after, False,
            {"path": rel(ledger), "records_before": ledger_before,
             "records_after": count_ledger_lines(ledger)})
        return 3
    print("sweep: freeze unchanged after run", flush=True)

    attempted = {(r["part"], r["index"]) for r in rows}
    if all((item["part"], item["index"]) in attempted for item in items):
        stop = f"completed all {len(items)} variants"
    else:
        stop = f"stopped after {len(attempted)}/{len(items)} variants"
    ledger_after = count_ledger_lines(ledger)
    ledger_info = {
        "path": rel(ledger),
        "records_before": ledger_before,
        "records_after": ledger_after,
        "records_added_by_invocation": ledger_after - ledger_before,
    }
    manifest = write_manifest(
        REPO / args.write_manifest, generator_manifest, generator_data,
        part_a_plan_path, part_a_plan, items, rows, stop, freeze_before,
        freeze_after, freeze_unchanged, ledger_info)
    print("counts:", json.dumps(manifest["counts"], sort_keys=True), flush=True)
    print("overall:", json.dumps(manifest["overall_counts"], sort_keys=True),
          flush=True)
    print("pass_rates:", json.dumps(manifest["pass_rates"], sort_keys=True),
          flush=True)
    print("admission_class_counts:", json.dumps(
        manifest["admission_class_counts"], sort_keys=True), flush=True)
    print("stop:", stop, flush=True)
    print("manifest:", args.write_manifest, flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
