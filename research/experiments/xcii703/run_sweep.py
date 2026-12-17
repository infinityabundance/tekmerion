#!/usr/bin/env python3
"""XCII.703 -- sequential capped sealed-kernel sweep over the 8 cmadd
instruction-substitution variants re-emitted in ``reemit-manifest.json``.

One variant at a time.  Before every variant the host memory guard
(``tools/mem_guard.sh --cap 8G``) and ``free -g`` are recorded and must allow.
Each variant runs exactly one capped ``tools/sealed_capture.sh`` command with
an 8G cap and 900 s timeout; no cap is raised and a cap that fires is recorded
as ``capped`` and stops the sweep.  The frozen engine/binaries/Cargo.lock are
verified against ``research/sealed/frozen.json`` before and after the sweep.
"""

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
EXPERIMENT = "XCII.703"
TASK = "x86.bignum_cmadd.BIGNUM_CMADD_CORRECT"
ARCH = "x86"
LIBRARY = ".bench/xcii34/gen"
CAP = "8G"
TIMEOUT = "900"
OUT_ROOT = REPO / ".bench/xcii703"
REEMIT_MANIFEST = HERE.parent / "reemit-manifest.json"
VARIANT_MANIFEST = HERE.parent / "variant-manifest.json"
SWEEP_FREEZE = HERE.parent / "sweep-freeze.json"
RESULTS_JSONL = OUT_ROOT / "results.jsonl"
LEDGER = OUT_ROOT / "sessions.jsonl"
FROZEN_JSON = REPO / "research/sealed/frozen.json"
CARGO_LOCK = REPO / "Cargo.lock"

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


def freeze_state():
    frozen_sha = sha256_file(FROZEN_JSON)
    frozen = json.loads(FROZEN_JSON.read_text())
    bins = {b["name"]: b for b in frozen["engine_binaries"]}
    checks = []
    for name in ("emit", "emit_x86"):
        expected = bins[name]
        path = REPO / expected["path"]
        live_sha = sha256_file(path)
        live_bytes = path.stat().st_size
        checks.append({
            "label": name,
            "path": expected["path"],
            "expected_sha256": expected["sha256"],
            "live_sha256": live_sha,
            "expected_bytes": expected["bytes"],
            "live_bytes": live_bytes,
            "match": (live_sha == expected["sha256"]
                      and live_bytes == expected["bytes"]),
        })
    lock_sha = sha256_file(CARGO_LOCK)
    lock_expected = frozen.get("cargo_lock", {}).get("sha256")
    checks.append({
        "label": "Cargo.lock",
        "path": "Cargo.lock",
        "expected_sha256": lock_expected,
        "live_sha256": lock_sha,
        "expected_bytes": frozen.get("cargo_lock", {}).get("bytes"),
        "live_bytes": CARGO_LOCK.stat().st_size,
        "match": lock_sha == lock_expected,
    })
    return {
        "frozen_json": rel(FROZEN_JSON),
        "frozen_json_sha256": frozen_sha,
        "git_revision": subprocess.run(
            ["git", "--no-pager", "rev-parse", "HEAD"],
            cwd=str(REPO), capture_output=True, text=True, check=True
        ).stdout.strip(),
        "checks": checks,
        "match": all(c["match"] for c in checks),
    }


def memory_check():
    mem_guard = subprocess.run(
        ["tools/mem_guard.sh", "--cap", CAP],
        cwd=str(REPO), capture_output=True, text=True
    )
    free = subprocess.run(
        ["free", "-g"], cwd=str(REPO), capture_output=True, text=True
    )
    guard_text = (mem_guard.stdout + mem_guard.stderr).strip()
    free_text = free.stdout.strip()
    allow = mem_guard.returncode == 0 and "verdict=allow" in guard_text
    return {
        "mem_guard_rc": mem_guard.returncode,
        "mem_guard": guard_text,
        "free_g": free_text,
        "allow": allow,
    }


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


def count_ledger_lines(path):
    if not path.is_file():
        return 0
    return sum(1 for line in path.read_text().splitlines() if line.strip())


def main():
    reemit = json.loads(REEMIT_MANIFEST.read_text())
    variants = sorted(reemit["variants"], key=lambda v: v["index"])

    before = freeze_state()
    freeze = {
        "experiment": EXPERIMENT,
        "task": TASK,
        "manifest": rel(REEMIT_MANIFEST),
        "manifest_sha256": sha256_file(REEMIT_MANIFEST),
        "freeze_before": before,
        "ledger": rel(LEDGER),
        "ledger_records_before": count_ledger_lines(LEDGER),
        "cap": CAP,
        "timeout_s": int(TIMEOUT),
        "library_dir": LIBRARY,
    }
    SWEEP_FREEZE.write_text(json.dumps(freeze, indent=2) + "\n")
    if not before["match"]:
        print("sweep: frozen engine does not match research/sealed/frozen.json")
        return 2

    print(f"sweep: ledger={rel(LEDGER)} "
          f"records_before={freeze['ledger_records_before']}")
    print(f"sweep: freeze ok rev={before['git_revision'][:12]} "
          f"frozen={before['frozen_json_sha256'][:12]}")

    log_dir = OUT_ROOT / "logs"
    log_dir.mkdir(parents=True, exist_ok=True)
    results = []
    stop_reason = "completed all 8 variants"
    capped_any = False

    for position, variant in enumerate(variants, start=1):
        index = variant["index"]
        name = variant["name"]
        memory = memory_check()
        workdir = OUT_ROOT / f"sealed_instruction_substitution_{index:03d}"
        log_path = log_dir / f"kernel_subst_{index:03d}.log"

        if not memory["allow"]:
            stop_reason = (f"memory guard refused before {name}: "
                           f"{memory['mem_guard']}")
            print(f"[{position:02d}/08] {name} memory-refused: "
                  f"{memory['mem_guard']}")
            break

        if not variant["emitted"]:
            result = {
                "operator": "instruction_substitution",
                "index": index,
                "name": name,
                "object": variant["object"],
                "object_sha256": variant["object_sha256"],
                "query": variant["query"],
                "query_sha256": variant["query_sha256"],
                "answer": None,
                "answer_sha256": None,
                "emitted": False,
                "kernel_status": "not-emitted",
                "checked": False,
                "object_bound": False,
                "sealed_rc": None,
                "elapsed_s": 0.0,
                "memory_before": memory,
            }
            results.append(result)
            print(f"[{position:02d}/08] {name} not-emitted")
            continue

        workdir.mkdir(parents=True, exist_ok=True)
        statement = str((REPO / variant["query"]).resolve())
        obj = str((REPO / variant["object"]).resolve())
        answer = str((REPO / variant["answer"]).resolve())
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
        log_path.write_text(combined)

        parsed = parse_output(combined)
        parsed["operator"] = "instruction_substitution"
        parsed["index"] = index
        parsed["name"] = name
        parsed["object"] = variant["object"]
        parsed["object_sha256"] = variant["object_sha256"]
        parsed["query"] = variant["query"]
        parsed["query_sha256"] = variant["query_sha256"]
        parsed["answer"] = variant["answer"]
        parsed["answer_sha256"] = variant["answer_sha256"]
        parsed["answer_bytes"] = variant["answer_bytes"]
        parsed["emitted"] = True
        parsed["sealed_rc"] = proc.returncode
        parsed["elapsed_s"] = round(elapsed, 3)
        parsed["log"] = rel(log_path)
        parsed["workdir"] = rel(workdir)
        parsed["command"] = command
        parsed["memory_before"] = memory
        parsed["object_bound"] = (
            parsed["verdict_object_sha256"] == variant["object_sha256"])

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
        results.append(parsed)
        print(f"[{position:02d}/08] {name} {parsed['kernel_status']} "
              f"hyp={parsed['hyp']} frees={parsed['frees']} "
              f"mask={parsed['axiom_mask']} bound={parsed['object_bound']} "
              f"adm={parsed['admission_class']} {parsed['elapsed_s']:.1f}s")
        with RESULTS_JSONL.open("a") as handle:
            handle.write(json.dumps(parsed) + "\n")

        if parsed["kernel_status"] == "capped":
            capped_any = True
            stop_reason = f"cap fired on {name}; recorded and stopped without rerun"
            break

    after = freeze_state()
    freeze["freeze_after"] = after
    freeze["freeze_unchanged"] = (
        before["frozen_json_sha256"] == after["frozen_json_sha256"]
        and [c["live_sha256"] for c in before["checks"]]
        == [c["live_sha256"] for c in after["checks"]]
    )
    freeze["ledger_records_after"] = count_ledger_lines(LEDGER)
    freeze["stop"] = stop_reason
    freeze["capped"] = capped_any
    freeze["counts"] = {
        "total": len(variants),
        "run": len(results),
        "emitted": sum(1 for r in results if r.get("emitted")),
        "kernel_checked": sum(1 for r in results if r.get("checked")),
        "residual_goals": sum(
            1 for r in results if r.get("kernel_status") == "residual-goals"),
        "tactic_failed": sum(
            1 for r in results if r.get("kernel_status") == "tactic-failed"),
        "capped": sum(
            1 for r in results if r.get("kernel_status") == "capped"),
        "not_run": len(variants) - len(results),
    }
    SWEEP_FREEZE.write_text(json.dumps(freeze, indent=2) + "\n")

    manifest = {
        "manifest": rel(VARIANT_MANIFEST),
        "experiment": EXPERIMENT,
        "task": TASK,
        "reemit_manifest": rel(REEMIT_MANIFEST),
        "reemit_manifest_sha256": sha256_file(REEMIT_MANIFEST),
        "sweep_freeze": rel(SWEEP_FREEZE),
        "sweep_freeze_sha256": sha256_file(SWEEP_FREEZE),
        "dev_exposed": True,
        "held_out_claim": False,
        "freeze_before": before,
        "freeze_after": after,
        "freeze_unchanged": freeze["freeze_unchanged"],
        "stop": stop_reason,
        "counts": freeze["counts"],
        "variants": results,
    }
    VARIANT_MANIFEST.write_text(json.dumps(manifest, indent=2) + "\n")
    print(f"sweep: freeze unchanged after run: {freeze['freeze_unchanged']}")
    print("counts:", json.dumps(freeze["counts"], sort_keys=True))
    print("stop:", stop_reason)
    return 1 if capped_any else 0


if __name__ == "__main__":
    raise SystemExit(main())
