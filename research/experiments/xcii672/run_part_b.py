#!/usr/bin/env python3
"""XCII.672 Part B -- re-check the 16 XCII.669 passing variants XCII.670 did not rerun.

The 16 are derived from the committed manifests:

* previously passing in ``research/experiments/xcii669/variant-manifest.json``
  (``checked == true``, 26 rows), minus
* the variants rerun in ``research/experiments/xcii670/variant-manifest.json``
  (``kernel_rerun.variants``, 31 rows; 21 previously failing + 10 previously
  passing).

Each variant is emitted once with the frozen release ``emit_x86`` through
``tools/cap.sh --timeout 300 8G`` and sealed-kernel-checked sequentially through
``tools/cap.sh --timeout 900 8G -- tools/sealed_capture.sh`` with an absolute
``TEKMERION_CAP_LEDGER`` and absolute statement/object/answer/workdir paths.
Emission results are cached per tag so a resumed run never emits twice.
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

TASK = "x86.bignum_madd.BIGNUM_MADD_CORRECT"
THEOREM = "BIGNUM_MADD_CORRECT"
ARCH = "x86"
LIBRARY = ".bench/xcii34/gen"
CAP = "8G"
TIMEOUT = "900"
EMIT_TIMEOUT = "300"

XCII669_VARIANT_MANIFEST = "research/experiments/xcii669/variant-manifest.json"
XCII670_VARIANT_MANIFEST = "research/experiments/xcii670/variant-manifest.json"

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


def derive_part_b_rows():
    d669 = json.loads((REPO / XCII669_VARIANT_MANIFEST).read_text())
    d670 = json.loads((REPO / XCII670_VARIANT_MANIFEST).read_text())
    rerun = {(v["part"], v["index"]) for v in d670["kernel_rerun"]["variants"]}
    passing = [v for v in d669["variants"] if v.get("checked")]
    rows = [v for v in passing if (v["part"], v["index"]) not in rerun]
    if len(passing) != 26 or len(rerun) != 31 or len(rows) != 16:
        raise SystemExit(
            f"run_part_b: unexpected set sizes passing={len(passing)} "
            f"rerun={len(rerun)} to_recheck={len(rows)}")
    rows.sort(key=lambda v: (v["part"], v["index"]))
    return rows, d669, d670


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


def emit_once(row, answer_path, out_log, err_log, ledger):
    cache_path = REPO / f".bench/xcii672/part_b/emit/{row['part']}_{row['index']:03d}.json"
    if cache_path.is_file():
        cached = json.loads(cache_path.read_text())
        cached_ok = (
            (REPO / cached["answer"]).is_file()
            if cached.get("answer") else cached.get("rc") != 0)
        if cached_ok:
            return cached, "cached"
    query = (REPO / row["query"]).resolve()
    obj = (REPO / row["object"]).resolve()
    gen.LEDGER = ledger
    cmd = gen.capped_emitter_command(obj, query, answer_path.resolve())
    env = dict(os.environ)
    env["TEKMERION_CAP_LEDGER"] = str(ledger)
    proc = subprocess.run(cmd, cwd=str(REPO), capture_output=True, env=env)
    out = proc.stdout.decode(errors="replace")
    err = proc.stderr.decode(errors="replace")
    out_log.write_text(out)
    err_log.write_text(err)
    answer_sha = answer_bytes = None
    if proc.returncode == 0 and answer_path.is_file():
        blob = answer_path.read_bytes()
        answer_sha = hashlib.sha256(blob).hexdigest()
        answer_bytes = len(blob)
    elif answer_path.exists():
        answer_path.unlink()
    cap_line = next((line for line in err.splitlines()
                     if line.startswith("cap.sh:")), None)
    cached = {
        "command": cmd,
        "rc": proc.returncode,
        "answer": rel(answer_path) if proc.returncode == 0 else None,
        "answer_sha256": answer_sha,
        "answer_bytes": answer_bytes,
        "cap_line": cap_line,
        "stdout": rel(out_log),
        "stderr": rel(err_log),
        "wrote": next((line for line in out.splitlines()
                       if line.startswith("wrote ")), None),
    }
    cache_path.parent.mkdir(parents=True, exist_ok=True)
    cache_path.write_text(json.dumps(cached, indent=2) + "\n")
    return cached, "emitted"


def run_one(row, ledger, env):
    part = row["part"]
    idx = row["index"]
    tag = f"{part}_{idx:03d}"
    query = (REPO / row["query"]).resolve()
    obj = (REPO / row["object"]).resolve()
    if sha256_file(query) != row["query_sha256"]:
        raise SystemExit(f"run_part_b: query digest mismatch for {tag}")
    if sha256_file(obj) != row["object_sha256"]:
        raise SystemExit(f"run_part_b: object digest mismatch for {tag}")

    base = REPO / ".bench/xcii672/part_b"
    answer_path = base / "answer" / f"{tag}.answer"
    emit_out = base / "logs" / f"emit_{tag}.out"
    emit_err = base / "logs" / f"emit_{tag}.err"
    for d in (answer_path.parent, emit_out.parent, base / "kernel_logs"):
        d.mkdir(parents=True, exist_ok=True)
    emit, emit_state = emit_once(row, answer_path, emit_out, emit_err, ledger)

    if emit["rc"] != 0 or not emit.get("answer"):
        return {
            "tag": tag,
            "part": part,
            "index": idx,
            "emit_state": emit_state,
            "emission": emit,
            "answer_matches_xcii669": False,
            "answer_bytes_match_xcii669": False,
            "checked": False,
            "object_bound": False,
            "kernel_status": "not-emitted",
        }, 0.0

    workdir = REPO / f".bench/xcii672/b_{part}_{idx:03d}"
    workdir.mkdir(parents=True, exist_ok=True)
    answer_abs = (REPO / emit["answer"]).resolve()
    command = [
        "tools/cap.sh", "--timeout", TIMEOUT, CAP, "--",
        "tools/sealed_capture.sh",
        "--task", TASK, "--arch", ARCH,
        "--statement", str(query),
        "--library-dir", LIBRARY,
        "--object", str(obj),
        "--answer", str(answer_abs),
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
    log_path = base / "kernel_logs" / f"kernel_{tag}.log"
    log_path.write_text(combined)
    parsed = parse_output(combined)
    parsed["sealed_rc"] = proc.returncode
    parsed["elapsed_s"] = round(elapsed, 3)
    parsed["log"] = rel(log_path)
    parsed["workdir"] = rel(workdir)
    parsed["command"] = command
    parsed["object_bound"] = (
        parsed["verdict_object_sha256"] == row["object_sha256"])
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
    return {
        "tag": tag,
        "part": part,
        "index": idx,
        "source_index": row.get("source_index"),
        "seed": row.get("seed"),
        "query": row["query"],
        "query_sha256": row["query_sha256"],
        "object": row["object"],
        "object_sha256": row["object_sha256"],
        "object_bytes": row.get("object_bytes"),
        "emit_state": emit_state,
        "emission": emit,
        "answer": emit["answer"],
        "answer_sha256": emit["answer_sha256"],
        "answer_bytes": emit["answer_bytes"],
        "old_answer_sha256": row.get("answer_sha256"),
        "old_answer_bytes": row.get("answer_bytes"),
        "answer_matches_xcii669": emit["answer_sha256"] == row.get("answer_sha256"),
        "answer_bytes_match_xcii669": emit["answer_bytes"] == row.get("answer_bytes"),
        "answer_equals_standard": emit["answer_sha256"] == gen.EXPECTED_BASELINE_ANSWER_SHA256,
        "old_kernel_status": row.get("kernel_status"),
        "old_checked": row.get("checked"),
        **parsed,
    }, elapsed


def write_manifest(path, rows, results, freeze_before, freeze_after,
                   freeze_unchanged, ledger):
    by_tag = {r["tag"]: r for r in results}
    entries = []
    counts = {"total": 0, "checked": 0, "not_checked": 0,
              "answer_matches_xcii669": 0, "answer_differs_xcii669": 0,
              "admission_classes": {}}
    for row in rows:
        tag = f"{row['part']}_{row['index']:03d}"
        res = by_tag.get(tag)
        if res is None:
            entry = {
                "tag": tag,
                "part": row["part"],
                "index": row["index"],
                "object": row["object"],
                "object_sha256": row["object_sha256"],
                "query": row["query"],
                "query_sha256": row["query_sha256"],
                "old_answer_sha256": row.get("answer_sha256"),
                "old_answer_bytes": row.get("answer_bytes"),
                "kernel_status": "not-run",
                "checked": False,
                "residual_text": None,
                "tactic_exception_text": None,
                "admission_class": None,
            }
        else:
            entry = dict(res)
        entries.append(entry)
        counts["total"] += 1
        if entry.get("checked"):
            counts["checked"] += 1
        elif entry.get("kernel_status") == "not-run":
            pass
        else:
            counts["not_checked"] += 1
        if entry.get("answer_matches_xcii669") is True:
            counts["answer_matches_xcii669"] += 1
        elif entry.get("answer_sha256") is not None:
            counts["answer_differs_xcii669"] += 1
        adm = entry.get("admission_class")
        if adm:
            counts["admission_classes"][adm] = counts["admission_classes"].get(adm, 0) + 1
    manifest = {
        "manifest": rel(path),
        "experiment": "XCII.672",
        "task": ("XCII.672 Part B -- re-check the 16 XCII.669 passing variants "
                 "not rerun by XCII.670 against the new frozen release engine"),
        "source_manifests": {
            "xcii669_variant_manifest": {
                "path": XCII669_VARIANT_MANIFEST,
                "sha256": sha256_file(REPO / XCII669_VARIANT_MANIFEST),
            },
            "xcii670_variant_manifest": {
                "path": XCII670_VARIANT_MANIFEST,
                "sha256": sha256_file(REPO / XCII670_VARIANT_MANIFEST),
            },
        },
        "freeze_before": freeze_before,
        "freeze_after": freeze_after,
        "freeze_unchanged": freeze_unchanged,
        "ledger": ledger,
        "counts": counts,
        "variants": entries,
    }
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(manifest, indent=2) + "\n")
    return manifest


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--results", default=".bench/xcii672/part_b_results.jsonl")
    parser.add_argument("--manifest",
                        default="research/experiments/xcii672/part_b-manifest.json")
    parser.add_argument("--ledger", default=".bench/xcii672/sessions.jsonl")
    parser.add_argument("--max", type=int, default=0)
    args = parser.parse_args(argv)

    rows, _d669, _d670 = derive_part_b_rows()
    ledger = (REPO / args.ledger).resolve()
    ledger.parent.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ)
    env["TEKMERION_CAP_LEDGER"] = str(ledger)

    results_path = REPO / args.results
    results_path.parent.mkdir(parents=True, exist_ok=True)
    results = []
    done = set()
    if results_path.is_file():
        for line in results_path.read_text().splitlines():
            if line.strip():
                r = json.loads(line)
                results.append(r)
                done.add(r["tag"])

    freeze_before = gen.verify_frozen()
    print("part-b freeze before:", freeze_before["frozen_json_sha256"],
          freeze_before["checks"][0]["live_sha256"],
          freeze_before["checks"][1]["live_sha256"],
          freeze_before["checks"][2]["live_sha256"], flush=True)

    new_runs = 0
    for row in rows:
        tag = f"{row['part']}_{row['index']:03d}"
        if tag in done:
            continue
        if args.max and new_runs >= args.max:
            break
        res, elapsed = run_one(row, ledger, env)
        with results_path.open("a") as handle:
            handle.write(json.dumps(res) + "\n")
        results.append(res)
        done.add(tag)
        new_runs += 1
        print(f"[{len(done):2d}/16] {tag:18s} status={res.get('kernel_status')} "
              f"checked={res.get('checked')} hyp={res.get('hyp')} "
              f"frees={res.get('frees')} mask={res.get('axiom_mask')} "
              f"bound={res.get('object_bound')} adm={res.get('admission_class')} "
              f"ans_eq_669={res.get('answer_matches_xcii669')} "
              f"rc={res.get('sealed_rc')} {elapsed:.1f}s", flush=True)
        write_manifest(REPO / args.manifest, rows, results, freeze_before,
                       freeze_before, True,
                       {"path": rel(ledger)})

    freeze_after = gen.verify_frozen()
    freeze_unchanged = (
        [c["live_sha256"] for c in freeze_before["checks"]]
        == [c["live_sha256"] for c in freeze_after["checks"]]
        and freeze_before["git_revision"] == freeze_after["git_revision"])
    manifest = write_manifest(
        REPO / args.manifest, rows, results, freeze_before, freeze_after,
        freeze_unchanged, {"path": rel(ledger)})
    print("part-b counts:", json.dumps(manifest["counts"], sort_keys=True), flush=True)
    print("part-b freeze unchanged:", freeze_unchanged, flush=True)
    print("part-b manifest:", args.manifest, flush=True)
    return 0 if freeze_unchanged else 3


if __name__ == "__main__":
    sys.exit(main())
