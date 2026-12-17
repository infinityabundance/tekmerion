#!/usr/bin/env python3
"""Tests for T11.110.4 default-deny proof access with logged unlock."""

from __future__ import annotations

import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOOL = ROOT / "tools/proof_access.py"


class ProofAccessTests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.repo = Path(self.tmp.name)
        self.proofs = self.repo / ".bench/s2n-bignum/arm/proofs"
        self.proofs.mkdir(parents=True)
        self.proof_file = self.proofs / "fixture_proof.ml"
        self.proof_file.write_text("TEMP_FIXTURE_SECRET\n", encoding="utf-8")
        (self.proofs / "base.ml").write_text("TEMP_BASE_SECRET\n", encoding="utf-8")
        self.ml_files = self.repo / ".bench/ml_files/arm"
        self.ml_files.mkdir(parents=True)
        self.ml_file = self.ml_files / "fixture.ml"
        self.ml_file.write_text("TEMP_ML_FILES_SECRET\n", encoding="utf-8")
        self.log = self.repo / "research/axis-a/proof-consultations.jsonl"
        self.log.parent.mkdir(parents=True)
        self.state = self.repo / ".bench/proof-access-state.json"

    def tearDown(self) -> None:
        # Restore modes so TemporaryDirectory can remove the fixture tree.
        for root in (self.proofs, self.repo / ".bench/ml_files"):
            if root.exists():
                try:
                    os.chmod(root, 0o755)
                except OSError:
                    pass
        if self.repo.exists():
            for current, dirnames, filenames in os.walk(self.repo):
                for name in dirnames:
                    try:
                        os.chmod(Path(current) / name, 0o755)
                    except OSError:
                        pass
                for name in filenames:
                    try:
                        os.chmod(Path(current) / name, 0o644)
                    except OSError:
                        pass
        self.tmp.cleanup()

    def run_tool(self, *args: str) -> subprocess.CompletedProcess:
        return subprocess.run(
            [
                sys.executable,
                str(TOOL),
                "--repo",
                str(self.repo),
                "--state",
                str(self.state),
                "--log",
                str(self.log),
                *args,
            ],
            capture_output=True,
            text=True,
            cwd=str(ROOT),
        )

    def assert_locked_open_denied(self, path: Path) -> None:
        with self.assertRaises(PermissionError):
            with path.open("rb"):
                pass
        with self.assertRaises(PermissionError):
            os.stat(path)

    def read_log(self) -> list[dict]:
        if not self.log.exists():
            return []
        return [
            json.loads(line)
            for line in self.log.read_text(encoding="utf-8").splitlines()
            if line.strip()
        ]

    def test_lock_is_default_denied_and_status_works(self) -> None:
        first = self.run_tool("lock")
        self.assertEqual(first.returncode, 0, first.stderr)
        second = self.run_tool("lock")
        self.assertEqual(second.returncode, 0, second.stderr)
        self.assert_locked_open_denied(self.proof_file)
        self.assert_locked_open_denied(self.ml_file)
        status = self.run_tool("status")
        self.assertEqual(status.returncode, 0, status.stderr)
        document = json.loads(status.stdout)
        self.assertTrue(document["locked"])
        self.assertFalse(document["content_read"])
        self.assertEqual(document["counts"]["files"], 3)
        self.assertEqual(document["counts"]["dirs"], 3)
        for root in document["roots"]:
            self.assertTrue(root["locked"])
            self.assertEqual(root["mode"], "0000")
            self.assertEqual(root["counts_source"], "state-manifest-hint")
        self.assertFalse(document["state_manifest_used_for_locked"])

    def test_status_without_state_manifest_uses_actual_metadata(self) -> None:
        # A fresh checkout carries no .bench/proof-access-state.json (it is
        # git-ignored).  With the roots actually mode 000, status must still
        # report locked=true from lstat, and counts must be unknown rather than
        # guessed from a manifest.
        self.assertEqual(self.run_tool("lock").returncode, 0)
        self.assertTrue(self.state.exists())
        self.state.unlink()
        status = self.run_tool("status")
        self.assertEqual(status.returncode, 0, status.stderr)
        document = json.loads(status.stdout)
        self.assertTrue(document["locked"])
        self.assertFalse(document["state_manifest_used_for_locked"])
        self.assertIsNone(document["counts"]["files"])
        self.assertIsNone(document["counts"]["dirs"])
        for root in document["roots"]:
            self.assertTrue(root["locked"])
            self.assertEqual(root["mode"], "0000")
            self.assertIsNone(root["files"])
            self.assertIsNone(root["dirs"])
            self.assertEqual(root["counts_source"], "unknown-locked")

        # An empty fresh checkout with no .bench at all has no reachable proof
        # tree: default-denied (locked=true), no roots to traverse.
        with tempfile.TemporaryDirectory() as empty:
            completed = subprocess.run(
                [
                    sys.executable,
                    str(TOOL),
                    "--repo",
                    empty,
                    "--state",
                    os.path.join(empty, ".bench/proof-access-state.json"),
                    "status",
                ],
                capture_output=True,
                text=True,
                cwd=str(ROOT),
            )
            self.assertEqual(completed.returncode, 0, completed.stderr)
            empty_doc = json.loads(completed.stdout)
            self.assertTrue(empty_doc["locked"])
            self.assertEqual(empty_doc["roots"], [])

    def test_status_does_not_trust_manifest_when_actual_mode_changes(self) -> None:
        self.assertEqual(self.run_tool("lock").returncode, 0)
        self.assertTrue(self.state.is_file())
        locked = json.loads(self.run_tool("status").stdout)
        self.assertTrue(locked["locked"])
        # Flip one root back to 0755 while the (git-ignored) manifest still
        # records the locked modes.  status must not claim locked.
        os.chmod(self.proofs, 0o755)
        try:
            changed = self.run_tool("status")
            self.assertNotEqual(changed.returncode, 0)
            document = json.loads(changed.stdout)
            self.assertFalse(document["locked"])
            proof_root = next(
                root
                for root in document["roots"]
                if root["path"] == ".bench/s2n-bignum/arm/proofs"
            )
            self.assertFalse(proof_root["locked"])
            self.assertEqual(proof_root["mode"], "0755")
            self.assertEqual(proof_root["counts_source"], "metadata-walk")
            self.assertFalse(proof_root["entries_all_locked"])
        finally:
            os.chmod(self.proofs, 0)
        restored = json.loads(self.run_tool("status").stdout)
        self.assertTrue(restored["locked"])

    def test_unlock_run_logs_record_then_relocks(self) -> None:
        self.assertEqual(self.run_tool("lock").returncode, 0)
        command = [
            sys.executable,
            "-c",
            (
                "from pathlib import Path; "
                f"print(Path({str(self.proof_file)!r}).read_text().strip())"
            ),
        ]
        completed = self.run_tool(
            "unlock-run",
            "--reason",
            "unit test temp fixture access",
            "--operator",
            "tester",
            "--",
            *command,
        )
        self.assertEqual(completed.returncode, 0, completed.stderr)
        self.assertIn("TEMP_FIXTURE_SECRET", completed.stdout)
        records = self.read_log()
        self.assertEqual(len(records), 1)
        record = records[0]
        self.assertTrue(record["human_proof_access"])
        self.assertEqual(record["reason"], "unit test temp fixture access")
        self.assertEqual(record["operator"], "tester")
        self.assertTrue(record["timestamp_utc"].endswith("Z"))
        self.assertIn("git_head", record)
        self.assertEqual(record["root"], str(self.repo.resolve()))
        self.assertIn(".bench/s2n-bignum/arm/proofs", record["paths_opened"])
        self.assertIn(".bench/ml_files", record["paths_opened"])
        self.assertEqual(record["command"], command)
        self.assertNotIn("TEMP_FIXTURE_SECRET", self.log.read_text(encoding="utf-8"))
        self.assertNotIn("TEMP_ML_FILES_SECRET", self.log.read_text(encoding="utf-8"))
        # Relocked after the run.
        self.assert_locked_open_denied(self.proof_file)
        self.assert_locked_open_denied(self.ml_file)
        status = json.loads(self.run_tool("status").stdout)
        self.assertTrue(status["locked"])

    def test_unlock_run_missing_reason_refuses_without_unlock_or_record(self) -> None:
        self.assertEqual(self.run_tool("lock").returncode, 0)
        command = [sys.executable, "-c", "print('should not see fixture')"]
        missing_reason = self.run_tool(
            "unlock-run",
            "--operator",
            "tester",
            "--",
            *command,
        )
        self.assertNotEqual(missing_reason.returncode, 0)
        self.assertIn("--reason", missing_reason.stderr)
        self.assertEqual(self.read_log(), [])
        self.assert_locked_open_denied(self.proof_file)
        # The command must not have run.
        self.assertNotIn("should not see fixture", missing_reason.stdout)
        missing_operator = self.run_tool(
            "unlock-run",
            "--reason",
            "no operator",
            "--",
            *command,
        )
        self.assertNotEqual(missing_operator.returncode, 0)
        self.assertEqual(self.read_log(), [])
        self.assert_locked_open_denied(self.proof_file)

    def test_failure_command_still_relocks_and_logs(self) -> None:
        self.assertEqual(self.run_tool("lock").returncode, 0)
        failed = self.run_tool(
            "unlock-run",
            "--reason",
            "failure path test",
            "--operator",
            "tester",
            "--",
            sys.executable,
            "-c",
            "import sys; sys.exit(7)",
        )
        self.assertEqual(failed.returncode, 7)
        self.assertEqual(len(self.read_log()), 1)
        self.assert_locked_open_denied(self.proof_file)
        status = json.loads(self.run_tool("status").stdout)
        self.assertTrue(status["locked"])

    def test_unwritable_record_fails_closed(self) -> None:
        self.assertEqual(self.run_tool("lock").returncode, 0)
        missing_log = self.repo / "research/axis-a/does-not-exist/consultations.jsonl"
        completed = subprocess.run(
            [
                sys.executable,
                str(TOOL),
                "--repo",
                str(self.repo),
                "--state",
                str(self.state),
                "--log",
                str(missing_log),
                "unlock-run",
                "--reason",
                "unwritable log test",
                "--operator",
                "tester",
                "--",
                sys.executable,
                "-c",
                "print('must not run')",
            ],
            capture_output=True,
            text=True,
            cwd=str(ROOT),
        )
        self.assertNotEqual(completed.returncode, 0)
        self.assertNotIn("must not run", completed.stdout)
        self.assert_locked_open_denied(self.proof_file)

    def test_persistent_unlock_logs_and_relock_restores_lock(self) -> None:
        self.assertEqual(self.run_tool("lock").returncode, 0)
        unlocked = self.run_tool(
            "unlock",
            "--reason",
            "persistent unlock test",
            "--operator",
            "tester",
        )
        self.assertEqual(unlocked.returncode, 0, unlocked.stderr)
        self.assertEqual(len(self.read_log()), 1)
        self.assertTrue(self.read_log()[0]["human_proof_access"])
        status = json.loads(self.run_tool("status").stdout)
        self.assertFalse(status["locked"])
        self.assertEqual(status["roots"][0]["mode"], "0755")
        relocked = self.run_tool("relock")
        self.assertEqual(relocked.returncode, 0, relocked.stderr)
        self.assert_locked_open_denied(self.proof_file)
        self.assertTrue(json.loads(self.run_tool("status").stdout)["locked"])


if __name__ == "__main__":
    unittest.main()
