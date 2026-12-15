#!/usr/bin/env python3
"""Tests for tools/sealed_preflight.py and the sealed_bench preflight gate.

Run from the repository root:

    python3 -m unittest tests.test_sealed_preflight
"""

from __future__ import annotations

import hashlib
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
PREFLIGHT = REPO / "tools" / "sealed_preflight.py"
BENCH = REPO / "tools" / "sealed_bench.py"

TASK = "arm.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT"
OP = "demont"


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def git(root: Path, *args: str) -> str:
    result = subprocess.run(
        ["git", "--no-optional-locks", "-C", str(root), *args],
        capture_output=True,
        text=True,
        check=True,
    )
    return result.stdout.strip()


class Fixture:
    """A minimal, self-contained repository for the preflight tests."""

    def __init__(
        self,
        root: Path,
        *,
        relaxation: bool = True,
        freeze_tag: str | None = None,
        receipts_text: str = "",
    ) -> None:
        self.root = root
        receipts = root / "research/receipts"
        receipts.mkdir(parents=True, exist_ok=True)
        (receipts / "note.md").write_text(receipts_text, encoding="utf-8")

        # T11.101.3: the preflight now refuses a run that leaks a blind-reserve
        # id.  The fixture carries a valid one-id reserve (not in the selected
        # population) and an empty disclosed allow-list so the existing gates
        # keep their meaning.
        axis_a = root / "research/axis-a"
        axis_a.mkdir(parents=True, exist_ok=True)
        self.reserve_task = (
            "arm.bignum_reserve_fixture.BIGNUM_RESERVE_FIXTURE_CORRECT"
        )
        self.reserve_path = axis_a / "sealed-reserve.json"
        self._write_reserve([self.reserve_task])
        self.allowlist_path = axis_a / "disclosed-development-allowlist.json"
        self._write_allowlist({})

        # A real commit, so the SHA and tag identity checks are exercised.
        git(root, "init", "-q")
        (root / "README").write_text("fixture\n", encoding="utf-8")
        git(root, "add", "README")
        git(
            root,
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "user.name=Test",
            "commit",
            "--no-verify",
            "-q",
            "-m",
            "init",
        )
        self.commit = git(root, "rev-parse", "HEAD")
        git(root, "branch", "staging")
        git(root, "tag", "sealed-test")
        self.tag = freeze_tag if freeze_tag is not None else self.commit

        self.freeze = root / "frozen.json"
        self.freeze.write_text(json.dumps({"schema": "test-freeze"}), encoding="utf-8")

        self.object = root / "object.o"
        self.object.write_bytes(b"\x00object")
        self.statement = root / "query.txt"
        self.statement.write_text("forall z x a pc. ensures arm ...\n", encoding="utf-8")

        self.manifest = root / "harness-manifest.json"
        self.manifest_data = {
            "protocol": "tekmerion-sealed",
            "version": 1,
            "synthetic": False,
            "tasks": [
                {
                    "task": TASK,
                    "arch": "arm",
                    "object_path": "object.o",
                    "object_sha256": sha256(self.object),
                    "statement_path": "query.txt",
                    "statement_sha256": sha256(self.statement),
                    "status": "invalid_spec",
                }
            ],
            "sealed_guard": {
                "manifest": "guard-manifest.json",
                "freeze_tag": self.tag,
                "freeze_attestation": "freeze-attestation.json",
            },
        }
        self._write_manifest()

        self.guard = root / "guard-manifest.json"
        self.guard_data = {
            "freeze_commit": self.commit,
            "freeze_tag": self.tag,
            "sealed_ids": [TASK],
            "note": "test fixture",
        }
        self._write_guard()

        self.attestation = root / "freeze-attestation.json"
        self.attestation_data = {
            "protocol": "tekmerion-freeze-attestation",
            "version": 2,
            "manifest_path": "guard-manifest.json",
            "manifest_sha256": sha256(self.guard),
            "freeze_tag": self.tag,
            "freeze_commit": self.commit,
            "source_commit": self.commit,
            "tools_tree_digest": "0" * 64,
            "population_manifest_path": "harness-manifest.json",
            "population_manifest_sha256": sha256(self.manifest),
            "emitters": {"arm": {"path": "emit", "sha256": "1" * 64}},
            "note": "test fixture",
        }
        self._write_attestation()

        self.prereg = root / "preregistration.json"
        self.prereg_data = {
            "schema": "tekmerion-sealed-population3-preregistration/v2",
            "digests": {
                "frozen_json_sha256": sha256(self.freeze),
                "guard_manifest_sha256": sha256(self.guard),
                "freeze_attestation_sha256": sha256(self.attestation),
                "harness_manifest_sha256": sha256(self.manifest),
            },
            "blindness_check": {"selected_ops_named": [OP]},
        }
        if relaxation:
            self.prereg_data["relaxations"] = [
                {"kind": "op-level-exclusion", "ops": [OP]}
            ]
        self._write_prereg()

    def _write_manifest(self) -> None:
        self.manifest.write_text(
            json.dumps(self.manifest_data, indent=2) + "\n", encoding="utf-8"
        )

    def _write_reserve(self, tasks: list[str], *, size: int | None = None) -> None:
        material = "".join(task + "\n" for task in sorted(tasks))
        digest = hashlib.sha256(material.encode("utf-8")).hexdigest()
        document = {
            "schema": "tekmerion.sealed-reserve.v1",
            "seed": "fixture seed",
            "size": len(tasks) if size is None else size,
            "tasks": sorted(tasks),
            "sha256": digest,
        }
        self.reserve_path.write_text(
            json.dumps(document, indent=2) + "\n", encoding="utf-8"
        )

    def _write_allowlist(self, spent: dict[str, str]) -> None:
        document = {
            "decision": "fixture under research/receipts/",
            "spent": spent,
        }
        self.allowlist_path.write_text(
            json.dumps(document, indent=2) + "\n", encoding="utf-8"
        )

    def _write_guard(self) -> None:
        self.guard.write_text(
            json.dumps(self.guard_data, indent=2) + "\n", encoding="utf-8"
        )

    def _write_attestation(self) -> None:
        self.attestation.write_text(
            json.dumps(self.attestation_data, indent=2) + "\n", encoding="utf-8"
        )

    def _write_prereg(self) -> None:
        self.prereg.write_text(
            json.dumps(self.prereg_data, indent=2) + "\n", encoding="utf-8"
        )

    def run_preflight(self, *extra: str, stamp: Path | None = None):
        argv = [
            sys.executable,
            str(PREFLIGHT),
            "--preregistration",
            str(self.prereg),
            "--manifest",
            str(self.manifest),
            "--guards",
            str(self.guard),
            "--freeze",
            str(self.freeze),
            "--repo-root",
            str(self.root),
            "--receipts",
            str(self.root / "research/receipts"),
            "--jail-selftest",
            "/bin/true",
            "--no-cap-selftest",
        ]
        if stamp is not None:
            argv += ["--stamp", str(stamp)]
        argv += list(extra)
        return subprocess.run(argv, capture_output=True, text=True)

    def run_bench(self, *extra: str):
        argv = [
            sys.executable,
            str(BENCH),
            "--manifest",
            str(self.manifest),
            "--compiler",
            "true",
            "--out",
            str(self.root / "results.csv"),
            "--workdir",
            str(self.root / "wd"),
        ]
        argv += list(extra)
        return subprocess.run(argv, capture_output=True, text=True)


class PreflightTests(unittest.TestCase):
    def test_relaxation_permits_op_token(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            fixture = Fixture(Path(td), relaxation=True, receipts_text=f"notes on {OP}\n")
            result = fixture.run_preflight()
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("PREFLIGHT OK", result.stdout)
            self.assertIn("blindness OK", result.stdout)
            self.assertIn("relaxation_recorded=true", result.stdout)

    def test_relaxation_still_fails_on_named_selected_task_id(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            fixture = Fixture(Path(td), relaxation=True, receipts_text=f"ran {TASK}\n")
            result = fixture.run_preflight()
            self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
            self.assertIn("PREFLIGHT FAIL", result.stdout)
            self.assertIn("selected task id", result.stdout)
            self.assertIn(TASK, result.stdout)

    def test_task_id_relaxation_permits_named_selected_task_id(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            fixture = Fixture(Path(td), relaxation=True, receipts_text=f"ran {TASK}\n")
            fixture.prereg_data["relaxations"].append(
                {"kind": "publicly-enumerated-reserve", "tasks": [TASK]}
            )
            fixture._write_prereg()
            result = fixture.run_preflight()
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("PREFLIGHT OK", result.stdout)
            self.assertIn("blindness OK", result.stdout)
            self.assertIn("relaxed_task_ids=[" + TASK + "]", result.stdout)
            self.assertIn("relaxation_kinds=[publicly-enumerated-reserve]", result.stdout)

    def test_task_ids_key_relaxation_permits_named_selected_task_id(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            fixture = Fixture(Path(td), relaxation=True, receipts_text=f"ran {TASK}\n")
            fixture.prereg_data["relaxations"].append(
                {"kind": "publicly-enumerated-reserve", "task_ids": [TASK]}
            )
            fixture._write_prereg()
            result = fixture.run_preflight()
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("PREFLIGHT OK", result.stdout)
            self.assertIn("relaxed_task_ids=[" + TASK + "]", result.stdout)

    def test_task_id_relaxation_for_other_id_does_not_cover_named_task(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            fixture = Fixture(Path(td), relaxation=True, receipts_text=f"ran {TASK}\n")
            fixture.prereg_data["relaxations"].append(
                {
                    "kind": "publicly-enumerated-reserve",
                    "tasks": ["arm.bignum_other.BIGNUM_OTHER_CORRECT"],
                }
            )
            fixture._write_prereg()
            result = fixture.run_preflight()
            self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
            self.assertIn("PREFLIGHT FAIL", result.stdout)
            self.assertIn("selected task id", result.stdout)
            self.assertIn(TASK, result.stdout)

    def test_malformed_task_id_relaxation_is_ignored(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            fixture = Fixture(Path(td), relaxation=True, receipts_text=f"ran {TASK}\n")
            fixture.prereg_data["relaxations"].extend(
                [
                    "not-an-object",
                    {"kind": "publicly-enumerated-reserve", "tasks": "not-a-list"},
                    {"kind": "", "tasks": [TASK]},
                    {"kind": "publicly-enumerated-reserve", "tasks": [TASK, 123]},
                    {"kind": "publicly-enumerated-reserve", "tasks": []},
                ]
            )
            fixture._write_prereg()
            result = fixture.run_preflight()
            self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
            self.assertIn("PREFLIGHT FAIL", result.stdout)
            self.assertIn("selected task id", result.stdout)
            self.assertIn(TASK, result.stdout)
            self.assertIn("relaxed_task_ids=[]", result.stdout)

    def test_unrecorded_relaxation_fails_on_op_token(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            fixture = Fixture(Path(td), relaxation=False, receipts_text=f"notes on {OP}\n")
            result = fixture.run_preflight()
            self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
            self.assertIn("PREFLIGHT FAIL", result.stdout)
            self.assertIn("without a recorded relaxation", result.stdout)

    def test_branch_freeze_tag_fails(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            fixture = Fixture(
                Path(td),
                relaxation=True,
                freeze_tag="staging",
                receipts_text=f"notes on {OP}\n",
            )
            result = fixture.run_preflight()
            self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
            self.assertIn("freeze_identity FAIL", result.stdout)
            self.assertIn("branch name", result.stdout)

    def test_commit_sha_freeze_tag_passes(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            fixture = Fixture(root, relaxation=True, receipts_text=f"notes on {OP}\n")
            result = fixture.run_preflight()
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("freeze_identity OK", result.stdout)
            self.assertIn(fixture.commit, result.stdout)

    def test_resolvable_tag_freeze_tag_passes(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            fixture = Fixture(
                Path(td),
                relaxation=True,
                freeze_tag="sealed-test",
                receipts_text=f"notes on {OP}\n",
            )
            result = fixture.run_preflight()
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("freeze_identity OK", result.stdout)
            self.assertIn("resolved=" + fixture.commit, result.stdout)

    def test_reserve_leak_in_disclosed_allowlist_fails(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            fixture = Fixture(Path(td), relaxation=True, receipts_text=f"notes on {OP}\n")
            fixture._write_allowlist({fixture.reserve_task: "leaked"})
            result = fixture.run_preflight()
            self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
            self.assertIn("reserve FAIL", result.stdout)
            self.assertIn("reserve id in", result.stdout)
            self.assertIn(fixture.reserve_task, result.stdout)

    def test_reserve_leak_in_selected_population_fails(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            fixture = Fixture(Path(td), relaxation=True, receipts_text=f"notes on {OP}\n")
            fixture._write_reserve([TASK])
            result = fixture.run_preflight()
            self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
            self.assertIn("reserve FAIL", result.stdout)
            self.assertIn("selected_population", result.stdout)

    def test_reserve_leak_in_extra_spent_manifest_fails(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            fixture = Fixture(Path(td), relaxation=True, receipts_text=f"notes on {OP}\n")
            spent = fixture.root / "spent.json"
            spent.write_text(
                json.dumps(
                    {
                        "decision": "fixture under research/receipts/",
                        "spent": {fixture.reserve_task: "leaked"},
                    }
                ),
                encoding="utf-8",
            )
            result = fixture.run_preflight("--spent-manifest", str(spent))
            self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
            self.assertIn("reserve FAIL", result.stdout)
            self.assertIn("reserve id in", result.stdout)

    def test_malformed_reserve_fails(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            fixture = Fixture(Path(td), relaxation=True, receipts_text=f"notes on {OP}\n")
            fixture.reserve_path.write_text(
                json.dumps({"schema": "wrong"}) + "\n", encoding="utf-8"
            )
            result = fixture.run_preflight()
            self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
            self.assertIn("reserve FAIL", result.stdout)


class SealedBenchGateTests(unittest.TestCase):
    def test_refuses_without_a_stamp(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            fixture = Fixture(Path(td), relaxation=True, receipts_text=f"notes on {OP}\n")
            for extra in (
                ("--preflight", str(fixture.root / "does-not-exist.json")),
                ("--require-preflight",),
            ):
                result = fixture.run_bench(*extra)
                self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
                self.assertIn("SEALED_REFUSED", result.stderr)
                self.assertIn("preflight stamp not found", result.stderr)

    def test_refuses_a_stale_stamp(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            fixture = Fixture(root, relaxation=True, receipts_text=f"notes on {OP}\n")
            stamp = root / "stamp.json"
            pre = fixture.run_preflight(stamp=stamp)
            self.assertEqual(pre.returncode, 0, pre.stdout + pre.stderr)
            self.assertIn("PREFLIGHT OK", pre.stdout)

            # Move the manifest under the recorded digest.
            with fixture.manifest.open("a", encoding="utf-8") as handle:
                handle.write("\n")
            result = fixture.run_bench("--preflight", str(stamp))
            self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
            self.assertIn("SEALED_REFUSED", result.stderr)
            self.assertIn("stale", result.stderr)

    def test_accepts_a_matching_stamp(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            fixture = Fixture(root, relaxation=True, receipts_text=f"notes on {OP}\n")
            stamp = root / "stamp.json"
            pre = fixture.run_preflight(stamp=stamp)
            self.assertEqual(pre.returncode, 0, pre.stdout + pre.stderr)
            result = fixture.run_bench("--preflight", str(stamp))
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("SEALED_PREFLIGHT", result.stdout)
            self.assertIn("ok=true", result.stdout)

    def test_warns_loudly_without_the_flag(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            fixture = Fixture(Path(td), relaxation=True, receipts_text=f"notes on {OP}\n")
            result = fixture.run_bench()
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("UNGATED", result.stderr)


if __name__ == "__main__":
    unittest.main()
