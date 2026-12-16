#!/usr/bin/env python3
"""Tests for the parameterised sealed-target selector (T11.86.1.3 / T11.86.1.6).

These pin the two things the fresh-population work depends on:

1. the **default** run (6 + 6, no exclusions) still reproduces the frozen
   manifest byte for byte, sha256 ``4437f90f…``; and
2. a **parameterised** run (``--per-arch``, ``--exclude-task``) is deterministic
   and never selects an exposed target or an exposed op.

The fresh-selection tests pass ``--receipts`` with a fixed fixture instead of
reading the live receipt tree, so adding a receipt that names an op cannot
silently change what the test asserts.  The number of selected targets is a
property of that fixture, not of today's ``research/receipts/``.

Run directly::

    python3 tests/test_select_sealed_targets.py

or with the stdlib runner::

    python3 -m unittest tests.test_select_sealed_targets
"""

from __future__ import annotations

import hashlib
import json
import os
import subprocess
import sys
import tempfile
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SCRIPT = os.path.join(ROOT, "tools", "select_sealed_targets.py")
PROOF_ACCESS = os.path.join(ROOT, "tools", "proof_access.py")
FROZEN = os.path.join(ROOT, "research", "sealed", "targets.json")
FROZEN_SHA256 = "4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605"

# A fixed receipt fixture: one file naming one op, so the touched set is a
# property of the fixture rather than of the live repository.
FIXTURE_RECEIPT = "fixture-receipt-naming-add.md"


def sha256(path: str) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def run_selector(*args: str) -> subprocess.CompletedProcess:
    return subprocess.run(
        [sys.executable, SCRIPT, *args],
        cwd=ROOT,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )


def run_selector_unlocked(
    log_path: str, *args: str
) -> subprocess.CompletedProcess:
    """Run the selector through the logged proof-access unlock.

    The default selector hashes the upstream proof-spec files to reproduce the
    frozen manifest.  Those trees are locked by default (T11.110.4), so the
    test uses the sanctioned ``unlock-run`` path with a temporary exposure log
    and asserts the record was written; the tree is re-locked before return.
    """
    return subprocess.run(
        [
            sys.executable,
            PROOF_ACCESS,
            "--log",
            log_path,
            "unlock-run",
            "--reason",
            "unit test: default selector reproduces the frozen manifest",
            "--operator",
            "test-suite",
            "--",
            sys.executable,
            SCRIPT,
            *args,
        ],
        cwd=ROOT,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )


def exposed() -> tuple[list[str], set[str]]:
    with open(FROZEN, encoding="utf-8") as handle:
        document = json.load(handle)
    tasks = [target["task"] for target in document["targets"]]
    ops = {target["op"] for target in document["targets"]}
    return tasks, ops


def fixture_receipts(tmp: str) -> str:
    receipts = os.path.join(tmp, "receipts")
    os.makedirs(receipts, exist_ok=True)
    with open(os.path.join(receipts, FIXTURE_RECEIPT), "w", encoding="utf-8") as handle:
        handle.write("# fixture\n\nThe op `add` was exercised here.\n")
    return receipts


class DefaultSelectionTest(unittest.TestCase):
    def test_default_run_reproduces_the_frozen_manifest(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            first = os.path.join(tmp, "first.json")
            second = os.path.join(tmp, "second.json")
            log_path = os.path.join(tmp, "proof-consultations.jsonl")
            for out in (first, second):
                completed = run_selector_unlocked(log_path, "--out", out)
                self.assertEqual(
                    completed.returncode,
                    0,
                    f"selector failed:\n{completed.stdout}\n{completed.stderr}",
                )
            with open(log_path, encoding="utf-8") as handle:
                records = [json.loads(line) for line in handle if line.strip()]
            self.assertEqual(len(records), 2)
            for record in records:
                self.assertTrue(record["human_proof_access"])
                self.assertEqual(record["operator"], "test-suite")
            status = subprocess.run(
                [sys.executable, PROOF_ACCESS, "status"],
                cwd=ROOT,
                capture_output=True,
                text=True,
            )
            self.assertEqual(status.returncode, 0, status.stderr)
            self.assertTrue(json.loads(status.stdout)["locked"])
            self.assertEqual(sha256(first), FROZEN_SHA256)
            self.assertEqual(sha256(second), FROZEN_SHA256)
            with open(first, "rb") as a, open(second, "rb") as b:
                self.assertEqual(a.read(), b.read(), "two runs differ")
            with open(first, "rb") as a, open(FROZEN, "rb") as b:
                self.assertEqual(a.read(), b.read(), "frozen manifest changed")

    def test_recheck_passes_on_the_frozen_manifest(self) -> None:
        completed = run_selector("--recheck", "--manifest", FROZEN)
        self.assertEqual(
            completed.returncode,
            0,
            f"recheck failed:\n{completed.stdout}\n{completed.stderr}",
        )


class FreshSelectionTest(unittest.TestCase):
    def _run_fresh(self, tmp: str, per_arch: int) -> str:
        receipts = fixture_receipts(tmp)
        tasks, _ops = exposed()
        out = os.path.join(tmp, f"fresh-{per_arch}-{len(os.listdir(tmp))}.json")
        argv = [
            "--live-touched",
            "--allow-partial",
            "--receipts",
            receipts,
            "--per-arch",
            str(per_arch),
            "--out",
            out,
        ]
        for task in tasks:
            argv += ["--exclude-task", task]
        completed = run_selector(*argv)
        self.assertEqual(
            completed.returncode,
            0,
            f"selector failed:\n{completed.stdout}\n{completed.stderr}",
        )
        return out

    def test_parameterised_run_excludes_exposed_and_is_deterministic(self) -> None:
        tasks, ops = exposed()
        with tempfile.TemporaryDirectory() as tmp:
            first = self._run_fresh(tmp, 25)
            second = self._run_fresh(tmp, 25)
            with open(first, "rb") as a, open(second, "rb") as b:
                self.assertEqual(a.read(), b.read(), "two parameterised runs differ")

            with open(first, encoding="utf-8") as handle:
                document = json.load(handle)
            selected = document["targets"]
            selected_tasks = {t["task"] for t in selected}
            selected_ops = {t["op"] for t in selected}

            self.assertFalse(selected_tasks & set(tasks), "an exposed task was selected")
            self.assertFalse(selected_ops & ops, "an exposed op was selected")
            # The fixture names `add`, so that op must be in the touched set and
            # must never be selected.
            touched = set(document["touched_ops"])
            self.assertIn("add", touched)
            self.assertNotIn("add", selected_ops)
            self.assertEqual(document["excluded_tasks"], sorted(tasks))
            self.assertEqual(document["excluded_ops"], sorted(ops))
            self.assertEqual(document["selection_rule"]["per_arch"], {"arm": 25, "x86": 25})
            self.assertEqual(document["touched_source"], "live-receipts")
            # `--allow-partial` makes `--per-arch` a cap, so the selection is at
            # most the cap on each architecture and at most the pool.
            self.assertLessEqual(len(selected), 50)
            self.assertLessEqual(
                sum(1 for t in selected if t["arch"] == "arm"), 25
            )
            self.assertLessEqual(
                sum(1 for t in selected if t["arch"] == "x86"), 25
            )
            pairs = [(t["op"], t["family"]) for t in selected]
            self.assertEqual(len(pairs), len(set(pairs)), "a (op, family) pair repeats")

    def test_the_fresh_pool_is_deterministic_at_a_second_count(self) -> None:
        tasks, ops = exposed()
        with tempfile.TemporaryDirectory() as tmp:
            first = self._run_fresh(tmp, 17)
            second = self._run_fresh(tmp, 17)
            with open(first, "rb") as a, open(second, "rb") as b:
                self.assertEqual(a.read(), b.read(), "two runs differ at 17+17")
            with open(first, encoding="utf-8") as handle:
                document = json.load(handle)
            selected = document["targets"]
            self.assertFalse({t["op"] for t in selected} & ops)
            self.assertLessEqual(len(selected), 34)
            self.assertLessEqual(
                sum(1 for t in selected if t["arch"] == "arm"), 17
            )
            self.assertLessEqual(
                sum(1 for t in selected if t["arch"] == "x86"), 17
            )


if __name__ == "__main__":
    unittest.main()
