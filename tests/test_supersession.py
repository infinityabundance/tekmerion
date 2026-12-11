#!/usr/bin/env python3
"""Tests for tools/supersession.py and its API wiring (T11.89.18).

The tests exercise the shipped tools exactly as a consumer would:

* the registry validates and recomputes every digest;
* ``--status`` names the superseding record as current and the historical
  refusal as superseded;
* a missing, mismatched, duplicate or cyclic entry is refused;
* ``evidence.status`` and the failure listing expose the supersession and never
  report the historical refusal as current.

Standard library only.  No network, no cargo, no HOL.

Run with:
    python3 -m unittest tests.test_supersession -v
"""

from __future__ import annotations

import hashlib
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
TOOL = REPO_ROOT / "tools" / "supersession.py"
API = REPO_ROOT / "tools" / "tekmerion_api.py"

TASK = "x86.bignum_madd.BIGNUM_MADD_CORRECT"
BASE = "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT"
REFUSAL = f"{BASE}/refusal.json"
OBSERVATION = f"{BASE}/observation.json"
BOUND = f"{BASE}/bound-observation.json"
REFUSAL_EVENT = "05e23172d22c97c7dd80b77ca32215b71aea42b096b0d861392385db9a87edbc"


def sha256_path(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run_tool(*args: str, repo: Path = REPO_ROOT, registry: Path | None = None):
    command = [sys.executable, str(TOOL), "--repo", str(repo)]
    if registry is not None:
        command.extend(["--registry", str(registry)])
    command.extend(args)
    return subprocess.run(command, capture_output=True, text=True, check=False)


def run_api(*args: str):
    return subprocess.run(
        [sys.executable, str(API), "--repo", str(REPO_ROOT), *args],
        capture_output=True,
        text=True,
        check=False,
    )


def entry(
    entry_id: str,
    src: str,
    dst: str,
    src_sha: str | None,
    dst_sha: str | None,
    *,
    task: str = "test.task.THEOREM",
    include_src_digest: bool = True,
    include_dst_digest: bool = True,
) -> dict:
    superseded = {"path": src, "kind": "refusal"}
    superseding = {"path": dst, "kind": "observation"}
    if include_src_digest:
        superseded["sha256"] = src_sha
    if include_dst_digest:
        superseding["sha256"] = dst_sha
    return {
        "id": entry_id,
        "task": task,
        "superseded": superseded,
        "superseding": superseding,
        "reason": "the observation path now admits",
        "claim": "test-claim",
        "recorded_at": "2026-12-11",
    }


def write_registry(path: Path, entries: list[dict]) -> None:
    path.write_text(
        json.dumps(
            {"schema": "tekmerion.supersessions/1", "supersessions": entries},
            sort_keys=True,
            indent=2,
        ),
        encoding="utf-8",
    )


class TempRegistryCase(unittest.TestCase):
    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory(prefix="tekmerion-supersession-")
        self.repo = Path(self._tmp.name)
        (self.repo / "src.txt").write_text("historical refusal\n", encoding="utf-8")
        (self.repo / "dst.txt").write_text("current observation\n", encoding="utf-8")
        self.src_sha = sha256_path(self.repo / "src.txt")
        self.dst_sha = sha256_path(self.repo / "dst.txt")
        self.registry = self.repo / "supersessions.json"

    def tearDown(self) -> None:
        self._tmp.cleanup()

    def validate(self):
        return run_tool("--validate", repo=self.repo, registry=self.registry)


class RegistryValidationTest(TempRegistryCase):
    def test_a_valid_entry_passes(self) -> None:
        write_registry(
            self.registry,
            [entry("e1", "src.txt", "dst.txt", self.src_sha, self.dst_sha)],
        )
        proc = self.validate()
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        self.assertIn("ok: 1 supersession(s) valid", proc.stdout)

    def test_a_missing_digest_is_refused(self) -> None:
        write_registry(
            self.registry,
            [
                entry(
                    "e1",
                    "src.txt",
                    "dst.txt",
                    self.src_sha,
                    self.dst_sha,
                    include_src_digest=False,
                )
            ],
        )
        proc = self.validate()
        self.assertEqual(proc.returncode, 1, proc.stdout + proc.stderr)
        self.assertIn("sha256", proc.stderr)
        self.assertIn("missing", proc.stderr)

    def test_a_missing_file_is_refused(self) -> None:
        write_registry(
            self.registry,
            [entry("e1", "absent.txt", "dst.txt", self.src_sha, self.dst_sha)],
        )
        proc = self.validate()
        self.assertEqual(proc.returncode, 1, proc.stdout + proc.stderr)
        self.assertIn("missing record", proc.stderr)

    def test_a_mismatched_digest_is_refused(self) -> None:
        write_registry(
            self.registry,
            [entry("e1", "src.txt", "dst.txt", "0" * 64, self.dst_sha)],
        )
        proc = self.validate()
        self.assertEqual(proc.returncode, 1, proc.stdout + proc.stderr)
        self.assertIn("digest mismatch", proc.stderr)

    def test_a_duplicate_entry_is_refused(self) -> None:
        duplicate = entry("e1", "src.txt", "dst.txt", self.src_sha, self.dst_sha)
        write_registry(self.registry, [duplicate, duplicate])
        proc = self.validate()
        self.assertEqual(proc.returncode, 1, proc.stdout + proc.stderr)
        self.assertIn("duplicate", proc.stderr)

    def test_a_cycle_is_refused(self) -> None:
        forward = entry("e1", "src.txt", "dst.txt", self.src_sha, self.dst_sha)
        back = entry("e2", "dst.txt", "src.txt", self.dst_sha, self.src_sha)
        write_registry(self.registry, [forward, back])
        proc = self.validate()
        self.assertEqual(proc.returncode, 1, proc.stdout + proc.stderr)
        self.assertIn("cyclic supersession", proc.stderr)


class RealRegistryStatusTest(unittest.TestCase):
    def test_the_shipped_registry_validates(self) -> None:
        proc = run_tool("--validate")
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        self.assertIn("ok:", proc.stdout)
        self.assertIn("digests recomputed", proc.stdout)

    def test_status_names_the_current_and_superseded_records(self) -> None:
        proc = run_tool("--status", TASK, "--json")
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        status = json.loads(proc.stdout)
        self.assertEqual(status["task"], TASK)

        current = {row["path"]: row for row in status["current_effective"]}
        self.assertIn(OBSERVATION, current)
        self.assertIn(BOUND, current)
        self.assertNotIn(REFUSAL, current)
        for row in current.values():
            self.assertTrue(row["supersession_ids"])

        superseded = {row["path"]: row for row in status["superseded"]}
        self.assertIn(REFUSAL, superseded)
        reasons = " ".join(superseded[REFUSAL]["reasons"])
        self.assertIn("the observation path now admits", reasons)
        self.assertIn("construction-record evidence retirement", reasons)
        self.assertEqual(
            {item["path"] for item in superseded[REFUSAL]["superseded_by"]},
            {OBSERVATION, BOUND},
        )


class ApiConsumerTest(unittest.TestCase):
    def test_evidence_status_reports_the_refusal_as_superseded(self) -> None:
        proc = run_api("evidence.status", "--task", TASK)
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        body = json.loads(proc.stdout)
        self.assertIs(body["ok"], True)
        result = body["result"]

        superseded = {row["path"]: row for row in result["superseded"]}
        self.assertIn(REFUSAL, superseded)
        self.assertIn(
            "the observation path now admits",
            " ".join(superseded[REFUSAL]["reasons"]),
        )

        current = {row["path"] for row in result["current_effective"]}
        self.assertIn(OBSERVATION, current)
        self.assertIn(BOUND, current)
        self.assertNotIn(REFUSAL, current)

        failures = {row["id"]: row for row in result["failures"]}
        self.assertIn(REFUSAL_EVENT, failures)
        self.assertEqual(failures[REFUSAL_EVENT]["effective_status"], "superseded")
        self.assertEqual(
            set(failures[REFUSAL_EVENT]["superseded_by"]),
            {
                "x86-madd-refusal-to-current-observation",
                "x86-madd-refusal-to-bound-observation",
            },
        )
        # No failure row exposes the historical refusal as current.
        for row in result["failures"]:
            if row["id"] == REFUSAL_EVENT:
                self.assertNotEqual(row["effective_status"], "current")

    def test_failure_list_exposes_superseded_by(self) -> None:
        proc = run_api("failure.list")
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        result = json.loads(proc.stdout)["result"]
        row = next(item for item in result["events"] if item["id"] == REFUSAL_EVENT)
        self.assertEqual(row["effective_status"], "superseded")
        self.assertIn(
            "x86-madd-refusal-to-current-observation", row["superseded_by"]
        )

    def test_failure_show_annotates_provenance(self) -> None:
        proc = run_api("failure.show", "--id", REFUSAL_EVENT)
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        event = json.loads(proc.stdout)["result"]["event"]
        self.assertEqual(event["effective_status"], "superseded")
        self.assertTrue(event["superseded_by"])
        provenance = event["provenance"][0]
        self.assertEqual(provenance["path"], REFUSAL)
        self.assertEqual(
            set(provenance["superseded_by"]), set(event["superseded_by"])
        )

    def test_the_refusal_is_not_the_current_effective_status(self) -> None:
        proc = run_api("evidence.status", "--task", TASK)
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        result = json.loads(proc.stdout)["result"]
        # A consumer that asks for the current record never receives the refusal.
        self.assertNotIn(
            REFUSAL, {row["path"] for row in result["current_effective"]}
        )
        self.assertIn(
            OBSERVATION, {row["path"] for row in result["current_effective"]}
        )


if __name__ == "__main__":
    unittest.main()
