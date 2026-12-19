#!/usr/bin/env python3
"""Bounded parallel batch driver for the sealed-clean fork server (T11.116.4).

The driver submits multiple independent obligations (or prebuilt sealed-clean
plugins) as one deterministic batch to a warm sealed-clean fork server.  The
server runs at most a computed worker-pool size of fresh copy-on-write children
concurrently, each child in its own 0700 scratch directory with its own hard
RLIMIT_AS per-worker cap; every response is emitted in submission order, never
in completion order.

Concurrency is bounded from an explicit aggregate memory budget and per-worker
memory reservation (default 16G budget / 4G per worker) and from the host's
available RAM (`free -g`) with the AGENTS para 7a 3x-cap safety rule.  The run
must itself be wrapped in `tools/cap.sh --timeout ... 16G --`.

The CLI supports:

* a JSON batch spec of full obligations (each job has `task`, `arch`,
  `statement`, `object`, `answer`, ...), built via `sealed_clean_capture.py
  --build-only` under the per-compile cap and then adjudicated; and
* prebuilt plugin jobs (`plugin`/`plugin_sha256` + id/arch), used for the
  measured decode/warm-child batch demo and deterministic tests.

It writes `batch-manifest.deterministic.json` (ordered, timing-free, with a
canonical `results_digest`) and `batch-manifest.json` (same ordered records plus
timings/PIDs).  No coverage, admission, soundness or reserve claim is made.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOOLS = ROOT / "tools"
sys.path.insert(0, str(TOOLS))
import attempt_ledger as al  # noqa: E402
import sealed_clean_capture as scc  # type: ignore

BATCH_PROTOCOL = "tekmerion-sealed-clean-batch/v1"
SAFE_ID_CHARS = set("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789._-")
JOB_KEYS = {
    "id", "arch", "plugin", "plugin_sha256",
    "out", "isolation", "workdir", "cleanup",
}
CAPTURE_JOB_OPTION_KEYS = {
    "statement": "--statement",
    "statement_from_problems": "--statement-from-problems",
    "object": "--object",
    "answer": "--answer",
    "library_dir": "--library-dir",
    "exec_ctor": "--exec-ctor",
    "mc_name": "--mc-name",
    "exec_name": "--exec-name",
    "expected_statements": "--expected-statements",
    "artifact_bindings": "--artifact-bindings",
    "sealed_manifest": "--sealed-manifest",
    "adjudicator": "--adjudicator",
}


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def canonical_json(obj: object) -> str:
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=True)


def safe_id(value: str) -> bool:
    return bool(value) and len(value) <= 128 and all(ch in SAFE_ID_CHARS for ch in value)


def fresh_dir(path: Path, mode: int = 0o700) -> None:
    if path.exists():
        shutil.rmtree(path)
    path.mkdir(parents=True)
    os.chmod(path, mode)


def deterministic_isolation(text: str) -> dict[str, str]:
    """Keep isolation witness fields that are independent of scheduling/PIDs."""
    exclude = {
        "isolation_pid",
        "isolation_ppid",
        "isolation_pgid",
        "isolation_sid",
        "isolation_cwd",
        "isolation_job_id",
        "isolation_batch_index",
    }
    out: dict[str, str] = {}
    for line in text.splitlines():
        if "=" not in line:
            continue
        key, value = line.split("=", 1)
        if key in exclude:
            continue
        out[key] = value
    return {k: out[k] for k in sorted(out)}


def normalize_transcript_for_digest(text: str) -> str:
    """Drop HOL tactic CPU-time lines so evidence digests are scheduling-free."""
    kept: list[str] = []
    for line in text.splitlines():
        if line.startswith("CPU time (user):"):
            continue
        kept.append(line)
    return "\n".join(kept) + ("\n" if text.endswith("\n") else "")


def deterministic_job_record(
    index: int,
    job_id: str,
    kind: str,
    response: dict[str, str],
    transcript_text: str,
    isolation_text: str,
    plugin_sha: str,
    extra: dict | None = None,
) -> dict:
    normalized = normalize_transcript_for_digest(transcript_text)
    rec: dict = {
        "index": index,
        "id": job_id,
        "kind": kind,
        "server_kind": response.get("_kind", "UNKNOWN"),
        "rc": response.get("rc", ""),
        "parent_unchanged": response.get("parent_unchanged", ""),
        "scratch_purged": response.get("scratch_purged", ""),
        "transcript_sha256": sha256_bytes(normalized.encode("utf-8")),
        "isolation_static": deterministic_isolation(isolation_text),
        "plugin_sha256": plugin_sha,
    }
    if response.get("_kind") == "REFUSED":
        rec["refusal_reason"] = response.get("reason", "")
    if extra:
        rec.update(extra)
    return rec


def deterministic_results_digest(records: list[dict]) -> str:
    return sha256_bytes(canonical_json(records).encode("utf-8"))


def validate_descriptors(descriptors: list[dict[str, str]]) -> None:
    if not descriptors:
        raise ValueError("empty-batch")
    seen_ids: set[str] = set()
    paths: list[tuple[int, str]] = []
    for idx, desc in enumerate(descriptors):
        if set(desc) != JOB_KEYS:
            raise ValueError(f"job-{idx}:bad-keys:{sorted(set(desc) ^ JOB_KEYS)}")
        job_id = desc["id"]
        if not safe_id(job_id):
            raise ValueError(f"job-{idx}:bad-id:{job_id!r}")
        if job_id in seen_ids:
            raise ValueError(f"batch-duplicate-id:{job_id}")
        seen_ids.add(job_id)
        for key in ("plugin", "out", "isolation", "workdir"):
            value = desc[key]
            if not value.startswith("/") or "/../" in value or value.endswith("/.."):
                raise ValueError(f"job-{idx}:bad-{key}-path:{value}")
            if key != "plugin":
                paths.append((idx, value))
        if desc["cleanup"] not in ("0", "1"):
            raise ValueError(f"job-{idx}:bad-cleanup")
    def conflict(a: str, b: str) -> bool:
        # Resolve symlinks so a worker path cannot alias another worker's path.
        ra = os.path.realpath(a)
        rb = os.path.realpath(b)
        if a == b or ra == rb:
            return True
        for left, right in ((a, b), (ra, rb)):
            left_dir = left if left.endswith("/") else left + "/"
            right_dir = right if right.endswith("/") else right + "/"
            if right.startswith(left_dir) or left.startswith(right_dir):
                return True
        return False
    for i in range(len(paths)):
        for j in range(i + 1, len(paths)):
            idx_a, pa = paths[i]
            idx_b, pb = paths[j]
            if idx_a != idx_b and conflict(pa, pb):
                raise ValueError("batch-path-overlap")
    for idx, desc in enumerate(descriptors):
        for key in ("plugin", "out", "isolation", "workdir"):
            if desc[key].startswith("/") and "/./" in desc[key]:
                raise ValueError(f"job-{idx}:bad-{key}-path")


def prepare_prebuilt_job(
    job: dict,
    spec: dict,
    batch_dir: Path,
    index: int,
) -> tuple[dict[str, str], dict]:
    job_id = str(job.get("id", ""))
    if not safe_id(job_id):
        raise SystemExit(f"sealed_clean_batch: job-{index}: bad id {job_id!r}")
    job_dir = batch_dir / "jobs" / job_id
    fresh_dir(job_dir)
    plugin = Path(str(job.get("plugin", "")))
    if not plugin.is_absolute():
        plugin = (ROOT / plugin).resolve()
    else:
        plugin = plugin.resolve()
    if not plugin.is_file():
        raise SystemExit(f"sealed_clean_batch: job-{index}: plugin not found: {plugin}")
    plugin_sha = str(job.get("plugin_sha256", "")).strip().lower()
    got_sha = sha256_file(plugin)
    if not plugin_sha:
        plugin_sha = got_sha
    if plugin_sha != got_sha:
        raise SystemExit(f"sealed_clean_batch: job-{index}: plugin sha256 mismatch")
    arch = str(job.get("arch", spec.get("arch", "arm")))
    child_work = job_dir / "child_work"
    fresh_dir(child_work, 0o700)
    transcript = job_dir / "verdict.transcript"
    isolation = job_dir / "isolation.txt"
    if "transcript" in job:
        transcript = Path(str(job["transcript"])).resolve()
        transcript.parent.mkdir(parents=True, exist_ok=True)
    if "isolation" in job:
        isolation = Path(str(job["isolation"])).resolve()
        isolation.parent.mkdir(parents=True, exist_ok=True)
    if "workdir" in job:
        child_work = Path(str(job["workdir"])).resolve()
        fresh_dir(child_work, 0o700)
    desc = {
        "id": job_id,
        "arch": arch,
        "plugin": str(plugin),
        "plugin_sha256": plugin_sha,
        "out": str(transcript),
        "isolation": str(isolation),
        "workdir": str(child_work),
        "cleanup": "1",
    }
    info = {
        "kind": "plugin",
        "job_dir": str(job_dir),
        "transcript": str(transcript),
        "isolation": str(isolation),
        "plugin_sha": plugin_sha,
        "arch": arch,
    }
    return desc, info


def prepare_obligation_job(
    job: dict,
    spec: dict,
    batch_dir: Path,
    index: int,
    args: argparse.Namespace,
    image_dir: Path,
) -> tuple[dict[str, str], dict]:
    task = str(job.get("task", ""))
    if not task or "id" not in job:
        raise SystemExit(f"sealed_clean_batch: job-{index}: obligation needs id and task")
    job_id = str(job["id"])
    if not safe_id(job_id):
        raise SystemExit(f"sealed_clean_batch: job-{index}: bad id {job_id!r}")
    job_dir = batch_dir / "jobs" / job_id
    fresh_dir(job_dir)
    plan_path = job_dir / "plan.json"
    arch = str(job.get("arch", spec.get("arch", "arm")))
    cmd = [
        sys.executable,
        str(TOOLS / "sealed_clean_capture.py"),
        "--task", task,
        "--arch", arch,
        "--image-dir", str(image_dir),
        "--workdir", str(job_dir / "capture"),
        "--cap", args.cap,
        "--timeout", str(args.timeout),
        "--build-only",
        "--plan-out", str(plan_path),
    ]
    for key, flag in CAPTURE_JOB_OPTION_KEYS.items():
        if key in job:
            cmd += [flag, str(job[key])]
    extra_modules = job.get("extra_module", [])
    if isinstance(extra_modules, str):
        extra_modules = [extra_modules]
    for module in extra_modules:
        cmd += ["--extra-module", str(module)]
    proc = subprocess.run(cmd, capture_output=True, text=True, check=False)
    if proc.returncode != 0:
        raise SystemExit(
            f"sealed_clean_batch: job-{index} ({job_id}) build failed rc={proc.returncode}: "
            + (proc.stderr or proc.stdout)[-2000:]
        )
    plan = json.loads(plan_path.read_text(encoding="utf-8"))
    plan["theorem"] = plan.get("theorem") or task.rsplit(".", 1)[-1]
    plan_path.write_text(json.dumps(plan, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    desc = {
        "id": job_id,
        "arch": plan["arch"],
        "plugin": plan["plugin"],
        "plugin_sha256": plan["plugin_sha"],
        "out": plan["transcript"],
        "isolation": plan["isolation"],
        "workdir": plan["child_work"],
        "cleanup": "1",
    }
    info = {
        "kind": "obligation",
        "job_dir": str(job_dir),
        "plan": plan,
        "transcript": plan["transcript"],
        "isolation": plan["isolation"],
        "plugin_sha": plan["plugin_sha"],
        "arch": plan["arch"],
    }
    return desc, info


def adjudicate_obligation(info: dict, response: dict) -> tuple[bool, dict]:
    plan = info["plan"]
    transcript = Path(info["transcript"])
    kernel_rc = int(response.get("rc", "255")) if response.get("_kind") == "RESULT" else 1
    expected = plan.get("expected", "")
    if plan.get("derive_inline") == 1:
        proc = subprocess.run(
            [str(TOOLS / "sealed_capture_binding.sh"), "extract", "--transcript", str(transcript)],
            capture_output=True, text=True, check=False,
        )
        if proc.returncode != 0:
            return False, {"adjudicator_rc": -4, "expected": expected, "error": "no-derivable-expected"}
        expected = proc.stdout.strip()
    adj_cmd = [
        plan["adjudicator"],
        "--theorem", plan["theorem"],
        "--conclusion-sha256", expected,
        "--object-sha256", plan["expected_object"],
        "--answer", plan["answer_fed"],
        "--answer-digest", plan["answer_fed_sha"],
        "--transcript", str(transcript),
        "--exit-code", str(kernel_rc),
        "--source", plan["task"],
    ]
    adj = subprocess.run(adj_cmd, capture_output=True, text=True, check=False)
    ok = adj.returncode == 0 and response.get("_kind") == "RESULT" and kernel_rc == 0
    return ok, {
        "adjudicator_rc": adj.returncode,
        "expected": expected,
        "adjudicator_stdout_sha256": sha256_bytes(adj.stdout.encode("utf-8")),
        "adjudicator_stderr_sha256": sha256_bytes(adj.stderr.encode("utf-8")),
    }


def server_ready_fields(log_path: Path) -> dict[str, str]:
    if not log_path.is_file():
        return {}
    for line in log_path.read_text(encoding="utf-8", errors="replace").splitlines():
        if "SEALED_CLEAN_SERVER_READY" in line:
            out: dict[str, str] = {}
            for token in line.split(" "):
                if "=" in token:
                    k, v = token.split("=", 1)
                    out[k] = v
            return out
    return {}


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--spec", required=True, help="JSON batch spec")
    parser.add_argument("--image-dir", required=True)
    parser.add_argument("--server-bin", default="")
    parser.add_argument("--server-socket", default="")
    parser.add_argument("--server-log", default="")
    parser.add_argument("--workdir", required=True)
    parser.add_argument("--batch-id", default="")
    parser.add_argument("--workers", type=int, default=0, help="0 = bound from memory budget/available RAM")
    parser.add_argument("--memory-budget-gb", type=int, default=16)
    parser.add_argument("--per-worker-memory-gb", type=int, default=4)
    parser.add_argument("--heavy-cap-gb", type=int, default=16)
    parser.add_argument("--cap", default=scc.CAP_DEFAULT, help="cap passed to per-job plugin compile/link")
    parser.add_argument("--timeout", type=int, default=300)
    parser.add_argument("--plan-only", action="store_true")
    parser.add_argument("--available-gb", type=int, default=0,
                        help="planning-only override for --plan-only")
    parser.add_argument("--keep-workdir", action="store_true")
    args = parser.parse_args(argv)

    image_dir = Path(args.image_dir).resolve()
    manifest_path = image_dir / "manifest.json"
    if not manifest_path.is_file():
        print("sealed_clean_batch: refused: image manifest missing", file=sys.stderr)
        return 3
    image_manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    spec = json.loads(Path(args.spec).read_text(encoding="utf-8"))
    jobs_spec = spec.get("jobs")
    if not isinstance(jobs_spec, list) or not jobs_spec:
        print("sealed_clean_batch: refused: spec has no jobs", file=sys.stderr)
        return 2
    batch_id = args.batch_id or str(spec.get("batch_id", ""))
    if not safe_id(batch_id):
        print(f"sealed_clean_batch: refused: bad batch_id {batch_id!r}", file=sys.stderr)
        return 2
    ids = [str(job.get("id", "")) for job in jobs_spec]
    if len(set(ids)) != len(ids) or any(not safe_id(i) for i in ids):
        print("sealed_clean_batch: refused: bad or duplicate job ids", file=sys.stderr)
        return 2

    available_gb = args.available_gb if args.plan_only and args.available_gb else scc.available_memory_gb()
    try:
        worker_plan = scc.compute_worker_plan(
            available_gb=available_gb,
            requested_workers=args.workers,
            memory_budget_gb=args.memory_budget_gb,
            per_worker_gb=args.per_worker_memory_gb,
            heavy_cap_gb=args.heavy_cap_gb,
        )
    except ValueError as exc:
        print(f"sealed_clean_batch: refused: {exc}", file=sys.stderr)
        return 3

    if args.plan_only:
        summary = {
            "protocol": "tekmerion-sealed-clean-batch-plan/v1",
            "batch_id": batch_id,
            "job_count": len(jobs_spec),
            "job_ids": ids,
            "worker_plan": worker_plan,
            "image_freeze_digest": image_manifest.get("freeze_digest"),
        }
        print(json.dumps(summary, indent=2, sort_keys=True))
        return 0

    workdir = Path(args.workdir).resolve()
    if workdir.exists() and not args.keep_workdir:
        shutil.rmtree(workdir)
    workdir.mkdir(parents=True, exist_ok=True)
    jobs_dir = workdir / "jobs"
    jobs_dir.mkdir(parents=True, exist_ok=True)

    descriptors: list[dict[str, str]] = []
    infos: list[dict] = []
    for index, job in enumerate(jobs_spec):
        if not isinstance(job, dict):
            print(f"sealed_clean_batch: job-{index} not an object", file=sys.stderr)
            return 2
        print(f"SEALED_CLEAN_BATCH_PROGRESS phase=prepare job={index + 1}/{len(jobs_spec)} id={ids[index]}")
        if "plugin" in job:
            desc, info = prepare_prebuilt_job(job, spec, workdir, index)
        else:
            desc, info = prepare_obligation_job(job, spec, workdir, index, args, image_dir)
        descriptors.append(desc)
        infos.append(info)
    try:
        validate_descriptors(descriptors)
    except ValueError as exc:
        print(f"sealed_clean_batch: refused: {exc}", file=sys.stderr)
        return 2

    server_bin = (
        Path(args.server_bin).resolve()
        if args.server_bin
        else (image_dir.parent / "bin/sealed_clean_server.exe").resolve()
    )
    proc = None
    socket_path = Path(args.server_socket).resolve() if args.server_socket else None
    server_log = Path(args.server_log).resolve() if args.server_log else None
    server_config: dict[str, int]
    if socket_path is not None:
        if not socket_path.exists():
            print(f"sealed_clean_batch: refused: server socket missing {socket_path}", file=sys.stderr)
            return 3
        ready = server_ready_fields(server_log) if server_log is not None else {}
        server_config = {
            "max_workers": int(ready.get("max_workers", str(worker_plan["max_workers"]))),
            "memory_budget_mb": int(ready.get("memory_budget_mb", str(worker_plan["memory_budget_mb"]))),
            "per_worker_memory_mb": int(
                ready.get("per_worker_memory_mb", str(worker_plan["per_worker_memory_mb"]))
            ),
        }
        ready_wall = None
    else:
        if not server_bin.is_file():
            print(f"sealed_clean_batch: refused: server missing {server_bin}", file=sys.stderr)
            return 3
        socket_path = workdir / "batch.sock"
        server_log = workdir / "server.log"
        try:
            proc = scc.start_server(
                image_dir,
                server_bin,
                socket_path,
                server_log,
                timeout_s=args.timeout,
                max_workers=worker_plan["max_workers"],
                memory_budget_mb=worker_plan["memory_budget_mb"],
                per_worker_memory_mb=worker_plan["per_worker_memory_mb"],
            )
        except RuntimeError as exc:
            print(f"sealed_clean_batch: refused: {exc}", file=sys.stderr)
            return 3
        ready = getattr(proc, "_ready_fields", {})
        ready_wall = getattr(proc, "_ready_wall", None)
        server_config = {
            "max_workers": int(ready.get("max_workers", str(worker_plan["max_workers"]))),
            "memory_budget_mb": int(ready.get("memory_budget_mb", str(worker_plan["memory_budget_mb"]))),
            "per_worker_memory_mb": int(
                ready.get("per_worker_memory_mb", str(worker_plan["per_worker_memory_mb"]))
            ),
        }
        if server_config["max_workers"] != worker_plan["max_workers"]:
            print(
                "sealed_clean_batch: refused: server clamped workers "
                f"{server_config['max_workers']} != planned {worker_plan['max_workers']}",
                file=sys.stderr,
            )
            try:
                proc.terminate(); proc.wait(timeout=10)
            except Exception:
                pass
            return 3

    t_batch0 = time.time()
    try:
        print(
            f"SEALED_CLEAN_BATCH_PROGRESS phase=submit batch_id={batch_id} "
            f"jobs={len(descriptors)} max_workers={server_config['max_workers']} "
            f"memory_budget_mb={server_config['memory_budget_mb']} "
            f"per_worker_memory_mb={server_config['per_worker_memory_mb']}"
        )
        response = scc.send_batch_request(socket_path, batch_id, descriptors, timeout_s=args.timeout)
    finally:
        if proc is not None:
            try:
                proc.terminate()
                proc.wait(timeout=10)
            except Exception:
                try:
                    proc.kill()
                except Exception:
                    pass
            try:
                proc._log_handle.close()  # type: ignore[attr-defined]
            except Exception:
                pass
    batch_wall = time.time() - t_batch0

    if response.get("_kind") != "BATCH":
        reason = response.get("reason", response.get("raw", "unknown"))
        print(f"sealed_clean_batch: REFUSED reason={reason}", file=sys.stderr)
        return 4
    results = response["results"]
    if len(results) != len(descriptors):
        print(
            f"sealed_clean_batch: refused: result count {len(results)} != {len(descriptors)}",
            file=sys.stderr,
        )
        return 5
    for idx, rec in enumerate(results):
        if rec.get("batch_index") != str(idx) or rec.get("id") != descriptors[idx]["id"]:
            print(
                f"sealed_clean_batch: refused: non-deterministic result order at index {idx}",
                file=sys.stderr,
            )
            return 5

    deterministic_records: list[dict] = []
    full_records: list[dict] = []
    all_ok = True
    for idx, (desc, info, response_row) in enumerate(zip(descriptors, infos, results)):
        transcript_path = Path(info["transcript"])
        isolation_path = Path(info["isolation"])
        transcript_text = (
            transcript_path.read_text(encoding="utf-8", errors="replace")
            if transcript_path.is_file()
            else ""
        )
        isolation_text = (
            isolation_path.read_text(encoding="utf-8", errors="replace")
            if isolation_path.is_file()
            else ""
        )
        extra: dict = {}
        status_ok = response_row.get("_kind") == "RESULT" and response_row.get("rc") == "0"
        ledger_path = None
        if info["kind"] == "obligation":
            adj_ok, adj_info = adjudicate_obligation(info, response_row)
            status_ok = status_ok and adj_ok
            plan = info["plan"]
            arch = str(plan.get("arch") or desc["arch"])
            default_ctor = str(
                plan.get("default_exec_ctor")
                or al.DEFAULT_CONSTRUCTORS.get(arch, "")
            )
            ctor = str(plan.get("exec_ctor") or default_ctor)
            explicit_flag = bool(plan.get("exec_ctor_explicit", False))
            switch_kind = str(plan.get("exec_ctor_switch_kind") or "")
            if not switch_kind:
                if ctor != default_ctor:
                    switch_kind = "manual_switch"
                    explicit_flag = True
                else:
                    switch_kind = "default"
            ledger_dir = Path(str(plan.get("workdir") or info["job_dir"]))
            ledger_dir.mkdir(parents=True, exist_ok=True)
            ledger_path = ledger_dir / "attempt-ledger.json"
            kernel_rc = (
                int(response_row.get("rc", "255"))
                if response_row.get("_kind") == "RESULT"
                else 1
            )
            try:
                al.record_attempt(
                    str(ledger_path),
                    task=str(plan["task"]),
                    arch=arch,
                    default_constructor=default_ctor,
                    constructor=ctor,
                    kernel_rc=kernel_rc,
                    transcript_path=str(transcript_path),
                    switch_kind=switch_kind,
                    explicit_constructor=explicit_flag,
                    adjudicator_rc=adj_info.get("adjudicator_rc"),
                )
                al.finalize_attempt(
                    str(ledger_path),
                    outcome="checked" if status_ok else "refused",
                    status="passing" if status_ok else "failed",
                    reason=(
                        "adjudicated-checked"
                        if status_ok
                        else f"batch-failed-kernel-rc-{kernel_rc}-adjudicator-rc-{adj_info.get('adjudicator_rc')}"
                    ),
                    adjudicator_rc=adj_info.get("adjudicator_rc"),
                )
                _, ledger_problems = al.validate_ledger_file(
                    str(ledger_path), require_transcripts=True
                )
                if ledger_problems:
                    raise ValueError(";".join(ledger_problems[:3]))
            except (OSError, ValueError) as exc:
                print(
                    f"sealed_clean_batch: refused: attempt ledger for {desc['id']}: {exc}",
                    file=sys.stderr,
                )
                return 7
            extra.update(
                {
                    "task": plan["task"],
                    "theorem": plan["theorem"],
                    "statement_sha256": sha256_file(Path(plan["statement_abs"])),
                    "object_sha256": sha256_file(Path(plan["object_path"])),
                    "answer_sha256": sha256_file(Path(plan["answer_path"])),
                    "expected_statement_sha256": adj_info.get("expected", ""),
                    "adjudicator_rc": adj_info.get("adjudicator_rc"),
                    "attempt_count": 1,
                    "exec_ctor_switch_kind": switch_kind,
                    "manual_switch": switch_kind == "manual_switch",
                    "hand_choice": switch_kind == "manual_switch",
                }
            )
        if not status_ok:
            all_ok = False
        det_rec = deterministic_job_record(
            index=idx,
            job_id=desc["id"],
            kind=info["kind"],
            response=response_row,
            transcript_text=transcript_text,
            isolation_text=isolation_text,
            plugin_sha=info["plugin_sha"],
            extra=extra,
        )
        det_rec["status"] = "checked" if status_ok else "failed"
        deterministic_records.append(det_rec)
        full_records.append(
            {
                **det_rec,
                "response": response_row,
                "transcript": str(transcript_path),
                "isolation": str(isolation_path),
                "plugin": desc["plugin"],
                "out": desc["out"],
                "workdir": desc["workdir"],
                **(
                    {
                        "attempt_ledger": str(ledger_path),
                        "attempt_ledger_sha256": sha256_file(ledger_path),
                    }
                    if ledger_path is not None and ledger_path.is_file()
                    else {}
                ),
            }
        )
        print(
            f"SEALED_CLEAN_BATCH_PROGRESS phase=result index={idx} id={desc['id']} "
            f"status={'checked' if status_ok else 'failed'} rc={response_row.get('rc', '')} "
            f"child_wall_s={response_row.get('child_wall_s', '')}"
        )

    digest = deterministic_results_digest(deterministic_records)
    manifest_base = {
        "protocol": BATCH_PROTOCOL,
        "batch_id": batch_id,
        "image_dir": str(image_dir),
        "image_manifest_sha256": sha256_file(manifest_path),
        "image_freeze_digest": image_manifest.get("freeze_digest"),
        "server_bin": str(server_bin),
        "server_bin_sha256": sha256_file(server_bin) if server_bin.is_file() else "",
        "max_workers": server_config["max_workers"],
        "memory_budget_mb": server_config["memory_budget_mb"],
        "per_worker_memory_mb": server_config["per_worker_memory_mb"],
        "job_count": len(descriptors),
        "deterministic_results_digest": digest,
    }
    deterministic_manifest = {
        **manifest_base,
        "jobs": deterministic_records,
    }
    full_manifest = {
        **manifest_base,
        "jobs": full_records,
        "timing": {
            "batch_wall_s": round(batch_wall, 6),
            "fork_ready_wall_s": round(ready_wall, 6) if ready_wall is not None else None,
            "batch_begin": response.get("begin", {}),
            "batch_end": response.get("end", {}),
        },
    }
    det_path = workdir / "batch-manifest.deterministic.json"
    full_path = workdir / "batch-manifest.json"
    det_path.write_text(
        json.dumps(deterministic_manifest, indent=2, sort_keys=True) + "\n",
        encoding="utf-8",
    )
    full_path.write_text(
        json.dumps(full_manifest, indent=2, sort_keys=True) + "\n",
        encoding="utf-8",
    )
    print(
        f"SEALED_CLEAN_BATCH_RESULT batch_id={batch_id} job_count={len(descriptors)} "
        f"status={'checked' if all_ok else 'failed'} results_digest={digest} "
        f"batch_wall_s={batch_wall:.6f} manifest={det_path}"
    )
    return 0 if all_ok else 1


if __name__ == "__main__":
    sys.exit(main())
