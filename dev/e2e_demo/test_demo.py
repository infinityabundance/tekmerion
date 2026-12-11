#!/usr/bin/env python3
"""Tests for the end-to-end evidence lifecycle demo (P1.4 / T11.86.8).

Standard library only.  By default the suite runs the fast path (no kernel).
Set ``TEKMERION_E2E_KERNEL=1`` to include the real ``sealed_capture`` re-check,
which is slow and needs the ``.bench`` HOL Light kernel.

Run with:
    python3 -m unittest discover -s dev/e2e_demo -p 'test_*.py' -v
"""

from __future__ import annotations

import contextlib
import hashlib
import io
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

import demo  # noqa: E402


class E2EDemoTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls._tmp = tempfile.TemporaryDirectory(prefix="e2e-demo-test-")
        cls.root = Path(cls._tmp.name)
        cls.ws = cls.root / "run1"
        cls.ws.mkdir(parents=True, exist_ok=True)
        cls.log = demo.run_demo(cls.ws)

    @classmethod
    def tearDownClass(cls) -> None:
        cls._tmp.cleanup()

    # -- helpers ---------------------------------------------------------

    def step(self, step_id: str) -> dict:
        candidates = list(self.log["run"]["steps"])
        candidates.extend(self.log.get("restoration", {}).get("steps", []))
        for step in candidates:
            if step["id"] == step_id:
                return step
        raise AssertionError(f"no step {step_id!r} in the run log")

    @property
    def defect(self) -> dict:
        return self.log["run"]["controlled_defect"]

    # 1. the pristine copy passes the real bundle check -------------------

    def test_bundle_passes_before_defect(self) -> None:
        step = self.step("check-bundle-pristine")
        self.assertTrue(step["ok"])
        self.assertEqual(step["exit_code"], 0)
        self.assertIn("admitted 1", step["output"])

    # 2. the real record admits before the defect -------------------------

    def test_observation_admits_before_defect(self) -> None:
        step = self.step("admit-observation-real")
        self.assertTrue(step["ok"])
        self.assertEqual(step["exit_code"], 0)
        self.assertIn("admitted 1", step["output"])
        self.assertIn("K_proof", step["output"])

    # 3. the defect is detected by the real bundle check ------------------

    def test_defect_is_detected_by_bundle_check(self) -> None:
        step = self.step("check-bundle-modified")
        self.assertEqual(step["exit_code"], 1)
        self.assertIn("evidence-bundle-file-sha256-mismatch:object.o", step["output"])
        self.assertIn(self.defect["modified_sha256"], step["output"])

    # 4. the modified copy is refused by real admission -------------------

    def test_modified_copy_is_refused_by_admission(self) -> None:
        step = self.step("admit-observation-probe-modified")
        self.assertEqual(step["exit_code"], 1)
        self.assertIn("artifact:sha256-mismatch", step["output"])
        self.assertIn(self.defect["original_sha256"], step["output"])
        self.assertIn(self.defect["modified_sha256"], step["output"])
        # The byte change is real: the two digests differ.
        self.assertNotEqual(
            self.defect["original_sha256"], self.defect["modified_sha256"]
        )

    # 5. the failure event is recorded with the modified digest -----------

    def test_failure_event_recorded_with_modified_digest(self) -> None:
        event = self.log["failure_event"]
        body = event["body"]
        derived = demo.failure_store.classify(body["outcome"])
        self.assertEqual(body["outcome"]["type"], "representation_mismatch")
        self.assertEqual(derived["category"], "typed-residual")
        self.assertFalse(derived["logical_invalidity"])
        self.assertEqual(body["outcome"]["expected"], self.defect["original_sha256"])
        self.assertEqual(body["outcome"]["actual"], self.defect["modified_sha256"])
        self.assertEqual(
            body["observation"]["modified_object_sha256"],
            self.defect["modified_sha256"],
        )
        self.assertEqual(body["observation"]["byte_offset"], self.defect["offset"])
        # The id is the content address of the canonical body.
        expected_id = hashlib.sha256(
            demo.failure_store.canonical_bytes(body)
        ).hexdigest()
        self.assertEqual(event["id"], expected_id)
        # Provenance binds the demo log, the pristine bytes and the modified bytes.
        roles = {entry["role"]: entry for entry in body["provenance"]}
        self.assertIn("demo-log", roles)
        self.assertEqual(
            roles["artifact-modified"]["sha256"], self.defect["modified_sha256"]
        )
        self.assertEqual(
            roles["artifact-pristine"]["sha256"], self.defect["original_sha256"]
        )
        # The record file exists in the temp store, named by its address.
        record_path = self.ws / "failures" / "events" / f"{event['id']}.json"
        self.assertTrue(record_path.is_file())
        self.assertEqual(
            hashlib.sha256(record_path.read_bytes()).hexdigest(), event["id"]
        )
        # The real store verifies its own records and provenance.
        store = demo.failure_store.FailureStore(
            self.ws / "failures", repo_root=self.ws
        )
        self.assertEqual(store.verify(), [])

    # 6. restoration passes the real tools again --------------------------

    def test_restoration_passes_again(self) -> None:
        bundle_step = self.step("check-bundle-restored")
        admit_step = self.step("admit-observation-probe-restored")
        self.assertTrue(bundle_step["ok"])
        self.assertTrue(admit_step["ok"])
        self.assertIn("admitted 1", bundle_step["output"])
        self.assertIn("admitted 1", admit_step["output"])
        restoration = self.log["restoration"]
        self.assertTrue(restoration["restored"])
        self.assertEqual(
            restoration["restored_sha256"], self.defect["original_sha256"]
        )
        # The restored file on disk hashes to the original bytes.
        self.assertEqual(
            demo.sha256_file(self.ws / "bundle" / "object.o"),
            self.defect["original_sha256"],
        )

    # 7. a stale / forged digest is refused by the real tool --------------

    def test_stale_or_forged_digest_is_refused(self) -> None:
        forged = "f" * 64
        pristine = self.ws / "pristine" / "object.o"
        probe = self.ws / "forged-probe.json"
        demo.build_probe_record(
            demo.OBSERVATION,
            pristine,
            probe,
            artifact_sha256=forged,
            artifact_bytes=pristine.stat().st_size,
        )
        result = demo.run_command(
            [
                "python3",
                "tools/evidence_dimensions.py",
                "--admit-observation",
                str(probe),
            ],
            [
                sys.executable or "python3",
                str(demo.EVIDENCE_TOOL),
                "--admit-observation",
                str(probe),
            ],
        )
        self.assertNotEqual(result["exit_code"], 0)
        self.assertIn("artifact:sha256-mismatch", result["output"])
        self.assertIn(forged, result["output"])
        self.assertIn(demo.sha256_file(pristine), result["output"])

    # 8. the written log is deterministic apart from the temp path --------

    def test_log_is_deterministic_apart_from_temp_path(self) -> None:
        ws2 = self.root / "run2"
        ws2.mkdir(parents=True, exist_ok=True)
        other = demo.run_demo(ws2)
        left = json.loads(json.dumps(self.log))
        right = json.loads(json.dumps(other))
        left_ws = left.pop("workspace")
        right_ws = right.pop("workspace")
        self.assertNotEqual(left_ws, right_ws)
        # Everything except the workspace path is byte-identical, including the
        # content-addressed failure event id.
        self.assertEqual(left, right)
        self.assertEqual(
            left["failure_event"]["id"], right["failure_event"]["id"]
        )

    # 9. the CLI exits 0 and writes the log on the default path -----------

    def test_main_exits_zero_and_writes_log(self) -> None:
        ws3 = self.root / "run3"
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = demo.main(["--workspace", str(ws3)])
        self.assertEqual(code, 0)
        log_path = ws3 / "demo-log.json"
        self.assertTrue(log_path.is_file())
        written = json.loads(log_path.read_text(encoding="utf-8"))
        self.assertEqual(written["outcome"], "PASS")
        self.assertIn("OUTCOME: PASS", out.getvalue())

    # 10. optional: the real kernel re-check refuses the modified object --

    @unittest.skipUnless(
        os.environ.get("TEKMERION_E2E_KERNEL") == "1",
        "set TEKMERION_E2E_KERNEL=1 to run the real sealed_capture re-check",
    )
    def test_kernel_refuses_modified_object(self) -> None:
        ws4 = self.root / "run-kernel"
        ws4.mkdir(parents=True, exist_ok=True)
        log = demo.run_demo(ws4, with_kernel=True)
        step = next(s for s in log["run"]["steps"] if s["id"] == "kernel-recheck")
        self.assertTrue(step["ok"])
        self.assertNotEqual(step["exit_code"], 0)


if __name__ == "__main__":
    unittest.main()
