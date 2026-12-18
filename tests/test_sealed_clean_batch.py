#!/usr/bin/env python3
"""Deterministic tests for bounded parallel batch sealed-clean server (T11.116.4).

These tests do not run HOL Light and do not start the fork server.  They exercise
worker-pool budgeting, deterministic ordered evidence digests, batch reply
parsing, descriptor validation, the batch CLI planning path, and server/image
source policy.  The live concurrency/isolation/adversarial selftest is
tools/sealed_clean_parallel_selftest.py, recorded in the receipt.
"""

from __future__ import annotations

import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TOOLS = REPO / "tools"
sys.path.insert(0, str(TOOLS))
import sealed_clean_capture as scc  # type: ignore
import sealed_clean_batch as batch  # type: ignore

SERVER = TOOLS / "sealed_clean_fork_server.ml"
IMAGE_TOOL = TOOLS / "sealed_clean_image.py"
BUILD = TOOLS / "build_sealed_clean_image.sh"
BATCH = TOOLS / "sealed_clean_batch.py"


def cat(path: Path) -> str:
    return subprocess.run(["cat", str(path)], capture_output=True, text=True, check=True).stdout


class SealedCleanBatchTests(unittest.TestCase):
    def test_worker_plan_is_bounded_by_budget_memory_and_cap(self) -> None:
        p = scc.compute_worker_plan(70, 0, 16, 4, 16)
        self.assertEqual(p["max_workers"], 4)
        self.assertEqual(p["memory_budget_mb"], 16384)
        self.assertEqual(p["per_worker_memory_mb"], 4096)
        self.assertEqual(scc.compute_worker_plan(70, 2, 16, 4, 16)["max_workers"], 2)
        self.assertEqual(scc.compute_worker_plan(70, 99, 16, 4, 16)["max_workers"], 4)
        self.assertEqual(scc.compute_worker_plan(70, 0, 8, 4, 16)["max_workers"], 2)
        self.assertEqual(scc.compute_worker_plan(70, 0, 16, 16, 16)["max_workers"], 1)
        self.assertEqual(
            scc.compute_worker_plan(70, 0, 16, 4, 16, hard_max_workers=2)["max_workers"], 2
        )
        with self.assertRaises(ValueError):
            scc.compute_worker_plan(47, 0, 16, 4, 16)
        with self.assertRaises(ValueError):
            scc.compute_worker_plan(70, 0, 8, 16, 16)
        with self.assertRaises(ValueError):
            scc.compute_worker_plan(70, -1, 16, 4, 16)

    def test_deterministic_digest_stable_across_timing_and_pids(self) -> None:
        resp_a = {
            "_kind": "RESULT", "batch_index": "0", "id": "j0", "rc": "0",
            "child_pid": "100", "child_wall_s": "0.450000",
            "parent_unchanged": "yes", "scratch_purged": "yes",
        }
        resp_b = {
            "_kind": "RESULT", "batch_index": "0", "id": "j0", "rc": "0",
            "child_pid": "999", "child_wall_s": "0.123000",
            "parent_unchanged": "yes", "scratch_purged": "yes",
        }
        iso_a = (
            "isolation_pid=100\nisolation_ppid=50\nisolation_cwd=/tmp/a\n"
            "isolation_open_fds_after_close=0,1,2\nisolation_open_fds_at_work=0,1,2\n"
            "isolation_sentinel_seen=0\nisolation_plugin_sha256=" + "a" * 64 + "\n"
            "isolation_rlimit_as_bytes=4294967296\nisolation_batch_index=0\n"
        )
        iso_b = (
            "isolation_pid=999\nisolation_ppid=50\nisolation_cwd=/tmp/b\n"
            "isolation_open_fds_after_close=0,1,2\nisolation_open_fds_at_work=0,1,2\n"
            "isolation_sentinel_seen=0\nisolation_plugin_sha256=" + "a" * 64 + "\n"
            "isolation_rlimit_as_bytes=4294967296\nisolation_batch_index=1\n"
        )
        rec_a = batch.deterministic_job_record(0, "j0", "plugin", resp_a, "SAME\n", iso_a, "a" * 64)
        rec_b = batch.deterministic_job_record(0, "j0", "plugin", resp_b, "SAME\n", iso_b, "a" * 64)
        self.assertEqual(rec_a, rec_b)
        self.assertEqual(
            batch.deterministic_results_digest([rec_a]),
            batch.deterministic_results_digest([rec_b]),
        )
        rec_changed = dict(rec_a, transcript_sha256="0" * 64)
        self.assertNotEqual(
            batch.deterministic_results_digest([rec_a]),
            batch.deterministic_results_digest([rec_changed]),
        )
        t_a = "A\nCPU time (user): 0.001\nB\n"
        t_b = "A\nCPU time (user): 0.999\nB\n"
        self.assertEqual(
            batch.normalize_transcript_for_digest(t_a),
            batch.normalize_transcript_for_digest(t_b),
        )
        self.assertEqual(
            batch.deterministic_job_record(0, "j0", "plugin", resp_a, t_a, iso_a, "a" * 64),
            batch.deterministic_job_record(0, "j0", "plugin", resp_b, t_b, iso_b, "a" * 64),
        )
        rec1 = batch.deterministic_job_record(1, "j1", "plugin", resp_a, "SAME\n", iso_a, "a" * 64)
        d_ab = batch.deterministic_results_digest([rec_a, rec1])
        d_ba = batch.deterministic_results_digest([rec1, rec_a])
        self.assertNotEqual(d_ab, d_ba)
        self.assertEqual(
            batch.deterministic_isolation(iso_a),
            batch.deterministic_isolation(iso_b),
        )

    def test_parse_reply_lines_and_request_encoding(self) -> None:
        text = (
            "BATCH_BEGIN batch_id=b1 job_count=2 max_workers=4 memory_budget_mb=16384 per_worker_memory_mb=4096\n"
            "RESULT batch_index=0 id=a rc=0 child_pid=1 child_wall_s=0.1 parent_unchanged=yes scratch_purged=yes\n"
            "RESULT batch_index=1 id=b rc=0 child_pid=2 child_wall_s=0.2 parent_unchanged=yes scratch_purged=yes\n"
            "BATCH_END batch_id=b1 job_count=2 completed=2 max_active=2 max_workers=4\n"
        )
        recs = scc.parse_reply_lines(text)
        self.assertEqual([r["_kind"] for r in recs],
                         ["BATCH_BEGIN", "RESULT", "RESULT", "BATCH_END"])
        self.assertEqual(recs[1]["batch_index"], "0")
        self.assertEqual(recs[2]["id"], "b")
        self.assertEqual(recs[3]["max_active"], "2")
        refusal = scc.parse_reply_lines("REFUSED reason=batch-job-1:plugin-sha256-mismatch")
        self.assertEqual(refusal[0]["_kind"], "REFUSED")
        self.assertEqual(refusal[0]["reason"], "batch-job-1:plugin-sha256-mismatch")
        with self.assertRaises(ValueError):
            scc._encode_request_fields({"id": "x\nmalformed=1"})

    def test_descriptor_validation_and_path_overlap(self) -> None:
        base = {
            "id": "j0", "arch": "arm", "plugin": "/tmp/p.cmxs",
            "plugin_sha256": "0" * 64, "out": "/tmp/j0/out",
            "isolation": "/tmp/j0/iso", "workdir": "/tmp/j0/work",
            "cleanup": "1",
        }
        other = dict(base, id="j1", out="/tmp/j1/out", isolation="/tmp/j1/iso",
                     workdir="/tmp/j1/work")
        batch.validate_descriptors([base, other])
        batch.validate_descriptors([base, dict(other)])  # same plugin allowed
        with self.assertRaises(ValueError):
            batch.validate_descriptors([base, dict(other, id="j0")])
        with self.assertRaises(ValueError):
            batch.validate_descriptors([base, dict(other, out="/tmp/j0/out")])
        with self.assertRaises(ValueError):
            batch.validate_descriptors([base, dict(other, workdir="/tmp/j0/work")])
        with self.assertRaises(ValueError):
            batch.validate_descriptors([dict(base, out="relative/out")])

    def test_batch_cli_plan_only_uses_bounded_worker_plan(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            t = Path(tmp)
            image = t / "image"
            image.mkdir()
            (image / "manifest.json").write_text(
                json.dumps({"arch": "arm", "freeze_digest": "f" * 64}), encoding="utf-8"
            )
            spec = t / "spec.json"
            spec.write_text(
                json.dumps({
                    "batch_id": "plan-test",
                    "arch": "arm",
                    "jobs": [
                        {"id": "a", "task": "arm.x.X_CORRECT"},
                        {"id": "b", "task": "arm.y.Y_CORRECT"},
                    ],
                }),
                encoding="utf-8",
            )
            res = subprocess.run(
                [
                    sys.executable, str(BATCH), "--spec", str(spec),
                    "--image-dir", str(image), "--workdir", str(t / "w"),
                    "--plan-only", "--available-gb", "70",
                ],
                capture_output=True, text=True, check=False,
            )
            self.assertEqual(res.returncode, 0, res.stderr)
            summary = json.loads(res.stdout)
            self.assertEqual(summary["worker_plan"]["max_workers"], 4)
            self.assertEqual(summary["job_ids"], ["a", "b"])
            low = subprocess.run(
                [
                    sys.executable, str(BATCH), "--spec", str(spec),
                    "--image-dir", str(image), "--workdir", str(t / "w"),
                    "--plan-only", "--available-gb", "40",
                ],
                capture_output=True, text=True, check=False,
            )
            self.assertEqual(low.returncode, 3)
            self.assertIn("insufficient-available-memory", low.stderr)

    def test_server_and_image_sources_have_batch_and_bounds(self) -> None:
        server = cat(SERVER)
        for needle in (
            "max_batch_jobs", "max_workers_hard_limit", "--max-workers",
            "--memory-budget-mb", "--per-worker-memory-mb", "set_rlimit_as_mb",
            "handle_batch", "BATCH_BEGIN", "BATCH_END", "batch_index",
            "paths_conflict", "batch-path-overlap", "job-count-out-of-range",
            "invalid-max-workers", "worker-budget-zero",
            "SEALED_CLEAN_BATCH_PROGRESS", "isolation_rlimit_as_bytes",
        ):
            self.assertIn(needle, server)
        self.assertNotIn("Unix.setsid", server)
        self.assertNotIn("Marshal.from_string", server)
        image_py = cat(IMAGE_TOOL)
        self.assertIn("RLIMIT_SOURCE", image_py)
        self.assertIn("sealed_clean_rlimit.c", image_py)
        build = cat(BUILD)
        self.assertIn("sealed_clean_rlimit.c", build)
        self.assertIn("sealed_clean_rlimit.o", build)
        for arch in ("arm", "x86"):
            manifest = json.loads(
                (REPO / f"research/sealed/sealed-clean/manifest.{arch}.json").read_text(encoding="utf-8")
            )
            paths = {rec["path"] for rec in manifest["image_files"]}
            self.assertIn("src/sealed_clean_rlimit.c", paths)
            self.assertIn("src/sealed_clean_server.ml", paths)
            self.assertFalse(any("mont_help" in p.lower() for p in paths))


if __name__ == "__main__":
    unittest.main()
