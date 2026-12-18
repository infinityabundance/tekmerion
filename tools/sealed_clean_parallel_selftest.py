#!/usr/bin/env python3
"""Live bounded-parallel/isolation selftest for sealed-clean batch server (T11.116.4).

Run under `tools/cap.sh --timeout 900 16G -- python3 tools/sealed_clean_parallel_selftest.py`
after building the sealed-clean image with tools/build_sealed_clean_image.sh.

The test starts ONE warm sealed-clean fork server configured with an explicit
bounded worker pool, then:

* runs a serial reference through single requests and a concurrent batch
  through the batch endpoint, verifying identical deterministic content/order;
* runs the concurrent batch a second time and verifies the same digest;
* verifies fresh COW children (distinct PIDs, closed inherited FDs, parent
  unchanged, scratch purged), no cross-worker HOL definition/sentinel/scratch
  leakage, explicit per-worker RLIMIT_AS cap bites, max_active <= max_workers,
  and actual overlap >= 2;
* exercises adversarial/poisoned batch requests (wrong sha, prohibited token,
  wrong arch, duplicate id, path overlap, bad job count) with no spawn on
  refusal;
* exercises the batch CLI path against the same warm server with prebuilt
  decode plugins and compares its deterministic manifest digest;
* re-checks image audit, capture-driver Mont_help refusal, the preloaded-image
  trust fence, and that the proof-exposure log stays 0 lines.

This demo uses sealed-clean decode/warm children, not full kernel obligations;
no coverage/admission claim is made.
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import socket
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOOLS = ROOT / "tools"
sys.path.insert(0, str(TOOLS))
import sealed_clean_capture as scc  # type: ignore
import sealed_clean_fork_selftest as fst  # type: ignore
import sealed_clean_batch as batch  # type: ignore

DEFAULT_IMAGE_DIR = ROOT / ".bench/sealed-clean/arm/image"


def raw_request(socket_path: Path, fields: dict[str, str], timeout_s: int) -> str:
    sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    sock.settimeout(timeout_s)
    try:
        sock.connect(str(socket_path))
        sock.sendall(scc._encode_request_fields(fields))
        return scc._read_until_eof(sock)
    finally:
        sock.close()


def make_descriptors(
    work_root: Path,
    job_defs: list[tuple[str, str]],
    plugins: dict[str, tuple[Path, str]],
    arch: str,
) -> list[dict[str, str]]:
    fst.fresh_dir(work_root)
    descs: list[dict[str, str]] = []
    for job_id, plugin_name in job_defs:
        plugin, plugin_sha = plugins[plugin_name]
        job_dir = work_root / job_id
        fst.fresh_dir(job_dir)
        child_work = job_dir / "child_work"
        fst.fresh_dir(child_work, 0o700)
        descs.append(
            {
                "id": job_id,
                "arch": arch,
                "plugin": str(plugin),
                "plugin_sha256": plugin_sha,
                "out": str(job_dir / "verdict.transcript"),
                "isolation": str(job_dir / "isolation.txt"),
                "workdir": str(child_work),
                "cleanup": "1",
            }
        )
    return descs


def read_sidecar(desc: dict[str, str]) -> tuple[str, str]:
    out = Path(desc["out"])
    iso = Path(desc["isolation"])
    transcript = out.read_text(encoding="utf-8", errors="replace") if out.is_file() else ""
    isolation = iso.read_text(encoding="utf-8", errors="replace") if iso.is_file() else ""
    return transcript, isolation


def parse_iso(text: str) -> dict[str, str]:
    out: dict[str, str] = {}
    for line in text.splitlines():
        if "=" in line:
            k, v = line.split("=", 1)
            out[k] = v
    return out


def max_overlap(intervals: list[tuple[float, float]]) -> int:
    events: list[tuple[float, int]] = []
    for start, end in intervals:
        events.append((start, 1))
        events.append((end, -1))
    events.sort(key=lambda item: (item[0], -item[1]))
    cur = 0
    best = 0
    for _t, delta in events:
        cur += delta
        best = max(best, cur)
    return best


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--image-dir", default=str(DEFAULT_IMAGE_DIR))
    parser.add_argument("--workdir", default=str(ROOT / ".bench/t1111164/parallel_selftest"))
    parser.add_argument("--cap", default="16G")
    parser.add_argument("--timeout", type=int, default=300)
    parser.add_argument("--workers", type=int, default=0)
    parser.add_argument("--memory-budget-gb", type=int, default=16)
    parser.add_argument("--per-worker-memory-gb", type=int, default=4)
    parser.add_argument("--heavy-cap-gb", type=int, default=16)
    args = parser.parse_args(argv)

    image_dir = Path(args.image_dir).resolve()
    work = Path(args.workdir).resolve()
    if work.exists():
        shutil.rmtree(work)
    work.mkdir(parents=True)
    server_bin = image_dir.parent / "bin/sealed_clean_server.exe"
    if not server_bin.is_file():
        raise SystemExit(f"parallel selftest: missing server binary {server_bin}")
    image_manifest = json.loads((image_dir / "manifest.json").read_text(encoding="utf-8"))
    available_gb = scc.available_memory_gb()
    try:
        worker_plan = scc.compute_worker_plan(
            available_gb,
            requested_workers=args.workers,
            memory_budget_gb=args.memory_budget_gb,
            per_worker_gb=args.per_worker_memory_gb,
            heavy_cap_gb=args.heavy_cap_gb,
        )
    except ValueError as exc:
        raise SystemExit(f"parallel selftest: refused: {exc}")
    max_workers = worker_plan["max_workers"]
    per_worker_bytes = args.per_worker_memory_gb * 1024 * 1024 * 1024
    alloc_target = per_worker_bytes + 512 * 1024 * 1024
    if alloc_target > 6 * 1024 * 1024 * 1024:
        raise SystemExit("parallel selftest: per-worker allocation probe would be too large")
    checks: list[dict] = []
    failures: list[str] = []

    def check(name: str, ok: bool, detail: dict | None = None) -> None:
        checks.append({"name": name, "ok": bool(ok), "detail": detail or {}})
        if not ok:
            failures.append(name)
        print(f"SELFTEST_CHECK name={name} ok={'yes' if ok else 'no'} {json.dumps(detail, sort_keys=True)}")

    # --- compile deterministic test plugins before heavy parent startup ---
    object_abs = str((ROOT / ".bench/s2n-bignum/arm/generic/bignum_add.o").resolve())
    decode_src = (
        "open Hol_lib;;\nopen Hol_loader;;\nopen X25_prelude_arm;;\nopen X25_defs;;\n"
        "let () =\n"
        f"  let mc = define_from_elf \"selftest_decode_mc\" {scc.ocaml_string(object_abs)} in\n"
        "  let th0 = ARM_MK_EXEC_RULE mc in\n"
        "  ignore th0;\n"
        "  Printf.printf \"PLUGIN_DECODE_OK constants=%d axioms=%d definitions=%d\\n%!\"\n"
        "    (List.length (constants ())) (List.length (axioms ()))\n"
        "    (List.length (definitions ()))\n"
    )
    mutate_src = (
        "open Hol_lib;;\n"
        "let () =\n"
        "  let _ = new_definition `sealed_clean_child_probe = 42` in\n"
        "  let present = List.mem_assoc \"sealed_clean_child_probe\" (constants ()) in\n"
        "  Sealed_clean_meta.sentinel := 12345;\n"
        "  Printf.printf \"PLUGIN_MUTATE present=%b sentinel=%d\\n%!\" present !Sealed_clean_meta.sentinel\n"
    )
    clean_src = (
        "open Hol_lib;;\n"
        "let () =\n"
        "  let present = List.mem_assoc \"sealed_clean_child_probe\" (constants ()) in\n"
        "  Printf.printf \"PLUGIN_CLEAN present=%b sentinel=%d\\n%!\" present !Sealed_clean_meta.sentinel\n"
    )
    scratch_write_src = (
        "let () =\n"
        "  let oc = open_out \"task_secret.txt\" in\n"
        "  output_string oc \"worker-secret\"; close_out oc;\n"
        "  let files = Sys.readdir \".\" |> Array.to_list |> List.sort compare in\n"
        "  Printf.printf \"PLUGIN_SCRATCH_WRITE files=%s\\n%!\" (String.concat \",\" files)\n"
    )
    scratch_probe_src = (
        "let () =\n"
        "  let files = Sys.readdir \".\" |> Array.to_list |> List.sort compare in\n"
        "  Printf.printf \"PLUGIN_SCRATCH_PROBE empty=%b files=%s\\n%!\"\n"
        "    (files = []) (String.concat \",\" files)\n"
    )
    alloc_probe_src = (
        "let () =\n"
        "  try\n"
        f"    let b = Bytes.create {alloc_target} in\n"
        "    Bytes.set b 0 'x';\n"
        "    Printf.printf \"PLUGIN_ALLOC_SUCCEEDED len=%d\\n%!\" (Bytes.length b)\n"
        "  with exn ->\n"
        "    Printf.printf \"PLUGIN_ALLOC_BLOCKED exn=%s\\n%!\" (Printexc.to_string exn)\n"
    )
    bad_token_src = "let () = Printf.printf \"PLUGIN_BAD %s\\n%!\" \"Marshal.from_string\"\n"
    trivial_src = "let () = Printf.printf \"PLUGIN_TRIVIAL_OK\\n%!\"\n"
    plugin_sources = {
        "decode": decode_src,
        "mutate": mutate_src,
        "clean": clean_src,
        "scratch_write": scratch_write_src,
        "scratch_probe": scratch_probe_src,
        "alloc_probe": alloc_probe_src,
        "bad_token": bad_token_src,
        "trivial": trivial_src,
    }
    plugins: dict[str, tuple[Path, str]] = {}
    for name, source in plugin_sources.items():
        plugins[name] = fst.compile_plugin(
            image_dir, work / "plugins" / name, name, source, args.cap, args.timeout
        )

    socket_path = work / "batch.sock"
    server_log = work / "server.log"
    t0 = time.time()
    proc = scc.start_server(
        image_dir,
        server_bin,
        socket_path,
        server_log,
        timeout_s=args.timeout,
        max_workers=max_workers,
        memory_budget_mb=worker_plan["memory_budget_mb"],
        per_worker_memory_mb=worker_plan["per_worker_memory_mb"],
    )
    parent_init_wall = time.time() - t0
    ready_fields = getattr(proc, "_ready_fields", {})
    server_pid = ready_fields.get("pid", str(proc.pid))
    log_text = server_log.read_text(encoding="utf-8", errors="replace")
    check(
        "server_ready_bounded_worker_config",
        "SEALED_CLEAN_SERVER_READY" in log_text
        and int(ready_fields.get("max_workers", "-1")) == max_workers
        and int(ready_fields.get("memory_budget_mb", "-1")) == worker_plan["memory_budget_mb"]
        and int(ready_fields.get("per_worker_memory_mb", "-1")) == worker_plan["per_worker_memory_mb"],
        {
            "worker_plan": worker_plan,
            "ready": ready_fields,
            "parent_init_wall_s": round(parent_init_wall, 6),
        },
    )

    job_defs: list[tuple[str, str]] = [
        ("j0-mutate", "mutate"),
        ("j1-clean", "clean"),
        ("j2-scratch-write", "scratch_write"),
        ("j3-scratch-probe", "scratch_probe"),
        ("j4-decode-a", "decode"),
        ("j5-decode-b", "decode"),
        ("j6-decode-c", "decode"),
        ("j7-decode-d", "decode"),
    ]

    # --- serial reference: single requests, sequential ---
    serial_descs = make_descriptors(work / "serial", job_defs, plugins, "arm")
    serial_records: list[dict] = []
    serial_responses: list[dict[str, str]] = []
    t_serial0 = time.time()
    for idx, desc in enumerate(serial_descs):
        resp = scc.send_request(socket_path, desc, timeout_s=args.timeout)
        transcript, isolation = read_sidecar(desc)
        serial_records.append(
            batch.deterministic_job_record(
                idx, desc["id"], "plugin", resp, transcript, isolation, desc["plugin_sha256"]
            )
        )
        serial_responses.append(resp)
    serial_wall = time.time() - t_serial0
    serial_digest = batch.deterministic_results_digest(serial_records)
    serial_sum = sum(float(r.get("child_wall_s", "0")) for r in serial_responses)
    check(
        "serial_reference_checked",
        all(r.get("_kind") == "RESULT" and r.get("rc") == "0" for r in serial_responses)
        and all(r.get("parent_unchanged") == "yes" for r in serial_responses)
        and "PLUGIN_MUTATE present=true sentinel=12345" in
            Path(serial_descs[0]["out"]).read_text(encoding="utf-8", errors="replace")
        and "PLUGIN_CLEAN present=false sentinel=0" in
            Path(serial_descs[1]["out"]).read_text(encoding="utf-8", errors="replace")
        and "PLUGIN_SCRATCH_WRITE files=task_secret.txt" in
            Path(serial_descs[2]["out"]).read_text(encoding="utf-8", errors="replace")
        and "PLUGIN_SCRATCH_PROBE empty=true files=" in
            Path(serial_descs[3]["out"]).read_text(encoding="utf-8", errors="replace"),
        {"serial_wall_s": round(serial_wall, 6), "serial_digest": serial_digest,
         "sum_child_wall_s": round(serial_sum, 6)},
    )

    # --- parallel batch run 1 (same job order) ---
    parallel_descs = make_descriptors(work / "parallel1", job_defs, plugins, "arm")
    t_par0 = time.time()
    batch_resp = scc.send_batch_request(socket_path, "selftest-par1", parallel_descs, timeout_s=args.timeout)
    parallel_wall = time.time() - t_par0
    results = batch_resp.get("results", [])
    end_rec = batch_resp.get("end", {})
    parallel_records: list[dict] = []
    intervals: list[tuple[float, float]] = []
    parallel_ok = batch_resp.get("_kind") == "BATCH" and len(results) == len(job_defs)
    if parallel_ok:
        for idx, (desc, res) in enumerate(zip(parallel_descs, results)):
            if res.get("batch_index") != str(idx) or res.get("id") != desc["id"]:
                parallel_ok = False
            transcript, isolation = read_sidecar(desc)
            parallel_records.append(
                batch.deterministic_job_record(
                    idx, desc["id"], "plugin", res, transcript, isolation, desc["plugin_sha256"]
                )
            )
            if res.get("child_start_epoch") and res.get("child_end_epoch"):
                intervals.append((float(res["child_start_epoch"]), float(res["child_end_epoch"])))
    parallel_digest = batch.deterministic_results_digest(parallel_records)
    overlap = max_overlap(intervals)
    max_active = int(end_rec.get("max_active", "-1")) if end_rec else -1
    check(
        "parallel_batch_matches_serial_content_and_order",
        parallel_ok and parallel_digest == serial_digest
        and [r["id"] for r in parallel_records] == [d["id"] for d in parallel_descs],
        {
            "serial_digest": serial_digest,
            "parallel_digest": parallel_digest,
            "parallel_wall_s": round(parallel_wall, 6),
            "serial_wall_s": round(serial_wall, 6),
            "speedup_serial_over_parallel": round(serial_wall / parallel_wall, 3)
            if parallel_wall > 0 else None,
        },
    )
    check(
        "parallel_batch_was_actually_concurrent_and_bounded",
        end_rec.get("_kind") == "BATCH_END"
        and 2 <= max_active <= max_workers
        and 2 <= overlap <= max_workers,
        {"max_workers": max_workers, "max_active": max_active, "interval_overlap": overlap,
         "end": end_rec, "parallel_wall_s": round(parallel_wall, 6)},
    )
    check(
        "parallel_results_parent_unchanged_and_scratch_purged",
        all(r.get("parent_unchanged") == "yes" and r.get("scratch_purged") == "yes" for r in results)
        and all(
            not (Path(d["workdir"]) / "task_secret.txt").exists()
            and sorted(os.listdir(d["workdir"])) == []
            for d in parallel_descs
        ),
        {"job_count": len(results),
         "workdir_entries_after": {d["id"]: sorted(os.listdir(d["workdir"])) for d in parallel_descs}},
    )
    iso_checks: list[dict] = []
    child_pids = [r.get("child_pid") for r in results]
    for idx, (desc, res) in enumerate(zip(parallel_descs, results)):
        _tr, iso_text = read_sidecar(desc)
        iso = parse_iso(iso_text)
        iso_ok = (
            iso.get("isolation_open_fds_after_close") == "0,1,2"
            and iso.get("isolation_open_fds_at_work") == "0,1,2"
            and iso.get("isolation_ppid") == server_pid
            and iso.get("isolation_pid") != server_pid
            and iso.get("isolation_pgid") == iso.get("isolation_sid")
            and iso.get("isolation_rlimit_as_bytes") == str(per_worker_bytes)
            and iso.get("isolation_job_id") == desc["id"]
            and iso.get("isolation_batch_index") == str(idx)
            and iso.get("isolation_sentinel_seen") == "0"
            and iso.get("isolation_plugin_sha256") == desc["plugin_sha256"]
        )
        iso_checks.append({"id": desc["id"], "ok": iso_ok, "rlimit": iso.get("isolation_rlimit_as_bytes")})
    check(
        "parallel_isolation_fds_group_rlimit_and_distinct_pids",
        all(item["ok"] for item in iso_checks)
        and len(set(child_pids)) == len(child_pids),
        {"isolations": iso_checks, "child_pids": child_pids, "server_pid": server_pid,
         "expected_rlimit_as_bytes": per_worker_bytes},
    )
    # Cross-worker COW / sentinel / scratch isolation assertions.
    def transcript_for(descs: list[dict[str, str]], job_id: str) -> str:
        for d in descs:
            if d["id"] == job_id:
                return Path(d["out"]).read_text(encoding="utf-8", errors="replace")
        return ""
    check(
        "no_cross_worker_definition_sentinel_or_scratch_leak",
        "PLUGIN_MUTATE present=true sentinel=12345" in transcript_for(parallel_descs, "j0-mutate")
        and "PLUGIN_CLEAN present=false sentinel=0" in transcript_for(parallel_descs, "j1-clean")
        and "PLUGIN_SCRATCH_WRITE files=task_secret.txt" in transcript_for(parallel_descs, "j2-scratch-write")
        and "PLUGIN_SCRATCH_PROBE empty=true files=" in transcript_for(parallel_descs, "j3-scratch-probe"),
        {
            "mutate": transcript_for(parallel_descs, "j0-mutate").strip(),
            "clean": transcript_for(parallel_descs, "j1-clean").strip(),
            "scratch_write": transcript_for(parallel_descs, "j2-scratch-write").strip(),
            "scratch_probe": transcript_for(parallel_descs, "j3-scratch-probe").strip(),
        },
    )

    # --- second parallel batch: deterministic repeat ---
    parallel2_descs = make_descriptors(work / "parallel2", job_defs, plugins, "arm")
    t_par2 = time.time()
    batch_resp2 = scc.send_batch_request(socket_path, "selftest-par2", parallel2_descs, timeout_s=args.timeout)
    parallel2_wall = time.time() - t_par2
    records2: list[dict] = []
    if batch_resp2.get("_kind") == "BATCH" and len(batch_resp2.get("results", [])) == len(job_defs):
        for idx, (desc, res) in enumerate(zip(parallel2_descs, batch_resp2["results"])):
            transcript, isolation = read_sidecar(desc)
            records2.append(
                batch.deterministic_job_record(
                    idx, desc["id"], "plugin", res, transcript, isolation, desc["plugin_sha256"]
                )
            )
    digest2 = batch.deterministic_results_digest(records2)
    check(
        "parallel_batch_repeat_digest_identical",
        batch_resp2.get("_kind") == "BATCH" and digest2 == parallel_digest,
        {"parallel1_digest": parallel_digest, "parallel2_digest": digest2,
         "parallel2_wall_s": round(parallel2_wall, 6)},
    )

    # --- per-worker cap bites (4.5 GiB allocation under 4 GiB worker cap) ---
    alloc_dir = make_descriptors(work / "alloc", [("alloc", "alloc_probe")], plugins, "arm")
    alloc_resp = scc.send_request(socket_path, alloc_dir[0], timeout_s=args.timeout)
    alloc_tr, alloc_iso = read_sidecar(alloc_dir[0])
    alloc_iso_d = parse_iso(alloc_iso)
    check(
        "per_worker_memory_cap_enforced_in_child",
        alloc_resp.get("_kind") == "RESULT" and alloc_resp.get("rc") == "0"
        and "PLUGIN_ALLOC_BLOCKED" in alloc_tr
        and "PLUGIN_ALLOC_SUCCEEDED" not in alloc_tr
        and alloc_iso_d.get("isolation_rlimit_as_bytes") == str(per_worker_bytes),
        {"response": {k: v for k, v in alloc_resp.items() if k != "raw"},
         "transcript": alloc_tr.strip(),
         "rlimit_as_bytes": alloc_iso_d.get("isolation_rlimit_as_bytes"),
         "alloc_target_bytes": alloc_target},
    )

    # --- adversarial / poisoned batch requests (no spawn on refusal) ---
    def adversarial_batch(label: str, descs: list[dict[str, str]]) -> dict:
        resp = scc.send_batch_request(socket_path, f"adv-{label}", descs, timeout_s=args.timeout)
        return resp

    fresh = make_descriptors(work / "adv_bad_sha", [("ok", "trivial"), ("bad", "trivial")], plugins, "arm")
    fresh[1]["plugin_sha256"] = "0" * 64
    r_bad_sha = adversarial_batch("badsha", fresh)
    check(
        "batch_refuses_wrong_sha_before_spawn",
        r_bad_sha.get("_kind") == "REFUSED"
        and str(r_bad_sha.get("reason", "")).startswith("job-1:plugin-sha256-mismatch")
        and not Path(fresh[0]["out"]).exists() and not Path(fresh[1]["out"]).exists(),
        {"response": {k: v for k, v in r_bad_sha.items() if k != "raw"}},
    )

    fresh = make_descriptors(work / "adv_bad_token", [("bad", "bad_token")], plugins, "arm")
    r_bad_tok = adversarial_batch("badtok", fresh)
    check(
        "batch_refuses_prohibited_plugin_token",
        r_bad_tok.get("_kind") == "REFUSED"
        and str(r_bad_tok.get("reason", "")).startswith("job-0:prohibited-plugin-token:"),
        {"response": {k: v for k, v in r_bad_tok.items() if k != "raw"}},
    )

    fresh = make_descriptors(work / "adv_wrong_arch", [("wrongarch", "trivial")], plugins, "arm")
    fresh[0]["arch"] = "x86"
    r_wrong_arch = adversarial_batch("wrongarch", fresh)
    check(
        "batch_refuses_wrong_arch",
        r_wrong_arch.get("_kind") == "REFUSED" and r_wrong_arch.get("reason") == "job-0:arch-mismatch",
        {"response": {k: v for k, v in r_wrong_arch.items() if k != "raw"}},
    )

    fresh = make_descriptors(work / "adv_dup_id", [("same", "trivial"), ("x", "trivial")], plugins, "arm")
    fresh[1]["id"] = fresh[0]["id"]
    r_dup = adversarial_batch("dupid", fresh)
    check(
        "batch_refuses_duplicate_id",
        r_dup.get("_kind") == "REFUSED"
        and str(r_dup.get("reason", "")).startswith("batch-duplicate-id:"),
        {"response": {k: v for k, v in r_dup.items() if k != "raw"}},
    )

    fresh = make_descriptors(work / "adv_overlap", [("a", "trivial"), ("b", "trivial")], plugins, "arm")
    fresh[1]["out"] = fresh[0]["out"]
    r_overlap = adversarial_batch("overlap", fresh)
    check(
        "batch_refuses_path_overlap",
        r_overlap.get("_kind") == "REFUSED" and r_overlap.get("reason") == "batch-path-overlap",
        {"response": {k: v for k, v in r_overlap.items() if k != "raw"}},
    )

    raw_text = raw_request(
        socket_path,
        {"batch": "1", "batch_id": "badcount", "job_count": "0"},
        args.timeout,
    )
    check(
        "batch_refuses_bad_job_count",
        "REFUSED reason=job-count-out-of-range" in raw_text,
        {"reply": raw_text.strip()},
    )

    fresh = make_descriptors(work / "adv_missing_job", [("only", "trivial")], plugins, "arm")
    raw_fields = {
        "batch": "1",
        "batch_id": "missingjob",
        "job_count": "2",
    }
    for k, v in fresh[0].items():
        raw_fields[f"job.0.{k}"] = v
    raw_text2 = raw_request(socket_path, raw_fields, args.timeout)
    check(
        "batch_refuses_missing_job_index",
        "REFUSED reason=job-1:missing-key:" in raw_text2,
        {"reply": raw_text2.strip()},
    )

    # After adversarial refusals the warm parent is still clean and serves a clean child.
    clean_dir = make_descriptors(work / "post_adv_clean", [("clean-after", "clean")], plugins, "arm")
    clean_resp = scc.send_request(socket_path, clean_dir[0], timeout_s=args.timeout)
    clean_tr, _ = read_sidecar(clean_dir[0])
    check(
        "parent_clean_after_adversarial_refusals",
        clean_resp.get("_kind") == "RESULT" and clean_resp.get("rc") == "0"
        and clean_resp.get("parent_unchanged") == "yes"
        and "PLUGIN_CLEAN present=false sentinel=0" in clean_tr,
        {"response": {k: v for k, v in clean_resp.items() if k != "raw"},
         "transcript": clean_tr.strip()},
    )

    # --- batch CLI path against the same warm server (prebuilt decode jobs) ---
    cli_jobs = []
    for i in range(2):
        plugin, plugin_sha = plugins["decode"]
        cli_jobs.append({"id": f"cli-decode-{i}", "arch": "arm", "plugin": str(plugin),
                         "plugin_sha256": plugin_sha})
    cli_spec = work / "cli_spec.json"
    cli_spec.write_text(
        json.dumps({"batch_id": "cli-demo", "arch": "arm", "jobs": cli_jobs}, indent=2, sort_keys=True) + "\n",
        encoding="utf-8",
    )
    cli_work = work / "cli_batch"
    cli = subprocess.run(
        [
            sys.executable, str(TOOLS / "sealed_clean_batch.py"),
            "--spec", str(cli_spec),
            "--image-dir", str(image_dir),
            "--server-socket", str(socket_path),
            "--server-log", str(server_log),
            "--workdir", str(cli_work),
            "--batch-id", "cli-demo",
            "--timeout", str(args.timeout),
        ],
        capture_output=True, text=True, check=False,
    )
    cli_manifest_path = cli_work / "batch-manifest.deterministic.json"
    cli_manifest = (
        json.loads(cli_manifest_path.read_text(encoding="utf-8"))
        if cli_manifest_path.is_file() else {}
    )
    check(
        "batch_cli_prebuilt_decode_manifest_ordered",
        cli.returncode == 0
        and cli_manifest.get("protocol") == batch.BATCH_PROTOCOL
        and [j["id"] for j in cli_manifest.get("jobs", [])] == ["cli-decode-0", "cli-decode-1"]
        and [j["index"] for j in cli_manifest.get("jobs", [])] == [0, 1]
        and cli_manifest.get("deterministic_results_digest") == batch.deterministic_results_digest(
            cli_manifest.get("jobs", [])
        ),
        {"rc": cli.returncode, "stdout_tail": cli.stdout.splitlines()[-3:],
         "stderr_tail": cli.stderr.splitlines()[-3:],
         "manifest_digest": cli_manifest.get("deterministic_results_digest")},
    )

    # --- fast policy / adversarial checks (no second HOL init) ---
    meta_path = image_dir.parent / "build/sealed_clean_meta.ml"
    audit_cmd = [sys.executable, str(TOOLS / "sealed_clean_image.py"), "audit", "--image", str(image_dir)]
    if meta_path.is_file():
        audit_cmd += ["--meta", str(meta_path)]
    audit = subprocess.run(audit_cmd, capture_output=True, text=True, check=False)
    check(
        "image_audit_clean_with_batch_server",
        audit.returncode == 0 and "SEALED_CLEAN_IMAGE_AUDIT_OK" in audit.stdout,
        {"stdout": audit.stdout.strip(), "stderr_tail": audit.stderr.strip().splitlines()[-2:]},
    )
    driver_cmd = [
        sys.executable, str(TOOLS / "sealed_clean_capture.py"),
        "--task", "arm.bignum_add.BIGNUM_ADD_CORRECT",
        "--arch", "arm",
        "--statement", str(ROOT / "research/axis-a/observations/arm__bignum_add__BIGNUM_ADD_CORRECT/statement.txt"),
        "--object", str(ROOT / ".bench/s2n-bignum/arm/generic/bignum_add.o"),
        "--answer", str(ROOT / "research/axis-a/observations/arm__bignum_add__BIGNUM_ADD_CORRECT/emitted.answer"),
        "--image-dir", str(image_dir),
        "--workdir", str(work / "capture_refusal"),
        "--cap", args.cap, "--timeout", str(args.timeout),
    ]
    d_extra = subprocess.run(
        driver_cmd + ["--extra-module", "mont_help"],
        capture_output=True, text=True, check=False,
    )
    check(
        "capture_driver_still_refuses_mont_help",
        d_extra.returncode == 3 and "not in the sealed-clean allowlist" in d_extra.stderr,
        {"rc": d_extra.returncode, "stderr_tail": d_extra.stderr.strip().splitlines()[-2:]},
    )
    preloaded = work / "preloaded_fixture"
    preloaded.mkdir()
    shutil.copyfile(image_dir / "lib/x25_prelude_arm.ml", preloaded / "x25_prelude_arm.ml")
    (preloaded / "x25_prelude_arm.cmx").write_bytes(b"")
    (preloaded / "x25_defs.cmx").write_bytes(b"")
    (preloaded / "TEKMERION_PRELOADED_IMAGE_MARKER").write_text(
        "format=tekmerion-preloaded-image-marker/v1\n"
        "marker=TEKMERION_PRELOADED_IMAGE_MARKER_V1\nkernel_replay=no\n",
        encoding="utf-8",
    )
    (preloaded / "mont_help.ml").write_text(
        'let tekmerion_preloaded_image_marker = "TEKMERION_PRELOADED_IMAGE_MARKER_V1";;\n'
        'let entries = Marshal.from_string "x" 0;;\n',
        encoding="utf-8",
    )
    (preloaded / "mont_help.cmx").write_bytes(b"")
    (preloaded / "mont_help.cmi").write_bytes(b"")
    g_pre = subprocess.run(
        [
            sys.executable, str(TOOLS / "library_trust_guard.py"),
            "--task", "arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT",
            "--arch", "arm",
            "--object", str(ROOT / "research/dev-corpus/mont/bignum_montmul_dev_n4.o"),
            "--statement", str(ROOT / "research/dev-corpus/mont/query_montmul_n4.txt"),
            "--manifest", str(ROOT / "research/dev-corpus/mont/sealed-manifest.json"),
            "--extra-module", "mont_help",
            "--library-dir", str(preloaded),
        ],
        capture_output=True, text=True, check=False,
    )
    check(
        "trust_guard_still_refuses_preloaded_mont_help_library",
        g_pre.returncode == 3 and "preloaded-image-forbidden" in g_pre.stderr,
        {"rc": g_pre.returncode, "stderr_tail": g_pre.stderr.strip().splitlines()[-1:]},
    )
    proof_log = ROOT / "research/axis-a/proof-consultations.jsonl"
    proof_lines = len(proof_log.read_text(encoding="utf-8").splitlines()) if proof_log.is_file() else 0
    check(
        "proof_exposure_log_zero",
        proof_log.is_file() and proof_lines == 0,
        {"path": str(proof_log), "lines": proof_lines},
    )

    # Shut the warm server down cleanly.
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
    server_log_text = server_log.read_text(encoding="utf-8", errors="replace")
    check(
        "warm_server_log_all_parent_unchanged",
        server_log_text.count("SEALED_CLEAN_PARENT") >= len(job_defs) * 2 + 4
        and server_log_text.count("parent_unchanged=yes") == server_log_text.count("SEALED_CLEAN_PARENT")
        and "SEALED_CLEAN_BATCH_PROGRESS" in server_log_text,
        {
            "parent_lines": server_log_text.count("SEALED_CLEAN_PARENT"),
            "parent_unchanged_yes": server_log_text.count("parent_unchanged=yes"),
            "progress_lines": server_log_text.count("SEALED_CLEAN_BATCH_PROGRESS"),
        },
    )

    report = {
        "protocol": "tekmerion-sealed-clean-parallel-selftest/v1",
        "image_dir": str(image_dir),
        "freeze_digest": image_manifest.get("freeze_digest"),
        "manifest_sha256": image_manifest.get("manifest_sha256")
        or batch.sha256_file(image_dir / "manifest.json"),
        "worker_plan": worker_plan,
        "parent_init_wall_s": round(parent_init_wall, 6),
        "serial_wall_s": round(serial_wall, 6),
        "parallel_wall_s": round(parallel_wall, 6),
        "parallel2_wall_s": round(parallel2_wall, 6),
        "serial_digest": serial_digest,
        "parallel_digest": parallel_digest,
        "parallel2_digest": digest2,
        "checks": checks,
        "failures": failures,
        "ok": not failures,
    }
    report_path = work / "report.json"
    report_path.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(f"sealed_clean_parallel_selftest: checks={len(checks)} failures={len(failures)} report={report_path}")
    if failures:
        print("sealed_clean_parallel_selftest: FAIL " + ",".join(failures), file=sys.stderr)
        return 1
    print("SEALED_CLEAN_PARALLEL_SELFTEST_OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
