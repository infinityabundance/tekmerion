#!/usr/bin/env python3
"""Tests for the parameterised sealed-target selector (T11.86.1.3 / T11.86.1.6).

These pin the two things the fresh-population work depends on:

1. the **default** run (6 + 6, no exclusions) still reproduces the frozen
   manifest byte for byte, sha256 ``4437f90f…``; and
2. a **parameterised** run (``--per-arch``, ``--exclude-task``) is deterministic
   and never selects an exposed target or an exposed op.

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
FROZEN = os.path.join(ROOT, "research", "sealed", "targets.json")
FROZEN_SHA256 = "4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605"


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


def exposed() -> tuple[list[str], set[str]]:
    with open(FROZEN, encoding="utf-8") as handle:
        document = json.load(handle)
    tasks = [target["task"] for target in document["targets"]]
    ops = {target["op"] for target in document["targets"]}
    return tasks, ops


class DefaultSelectionTest(unittest.TestCase):
    def test_default_run_reproduces_the_frozen_manifest(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            first = os.path.join(tmp, "first.json")
            second = os.path.join(tmp, "second.json")
            for out in (first, second):
                completed = run_selector("--out", out)
                self.assertEqual(
                    completed.returncode,
                    0,
                    f"selector failed:\n{completed.stdout}\n{completed.stderr}",
                )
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
    def test_parameterised_run_excludes_exposed_and_is_deterministic(self) -> None:
        tasks, ops = exposed()
        with tempfile.TemporaryDirectory() as tmp:
            outs = [os.path.join(tmp, "a.json"), os.path.join(tmp, "b.json")]
            for out in outs:
                argv = [
                    "--live-touched",
                    "--allow-partial",
                    "--per-arch",
                    "25",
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
            with open(outs[0], "rb") as a, open(outs[1], "rb") as b:
                self.assertEqual(a.read(), b.read(), "two parameterised runs differ")

            with open(outs[0], encoding="utf-8") as handle:
                document = json.load(handle)
            selected = document["targets"]
            # The live-receipt touched set leaves 35 unique (op, family)
            # groups, so the 25+25 cap is an upper bound, not a quota.
            self.assertEqual(len(selected), 35)
            self.assertEqual(sum(1 for t in selected if t["arch"] == "arm"), 18)
            self.assertEqual(sum(1 for t in selected if t["arch"] == "x86"), 17)
            selected_tasks = {t["task"] for t in selected}
            selected_ops = {t["op"] for t in selected}
            self.assertFalse(selected_tasks & set(tasks), "an exposed task was selected")
            self.assertFalse(selected_ops & ops, "an exposed op was selected")
            # Development-exposed ops named by live receipts must be excluded.
            touched = set(document["touched_ops"])
            for op in ("aes", "cmadd", "mldsa", "mlkem", "sha3"):
                self.assertIn(op, touched)
                self.assertNotIn(op, selected_ops)
            self.assertEqual(document["excluded_tasks"], sorted(tasks))
            self.assertEqual(document["excluded_ops"], sorted(ops))
            self.assertEqual(document["selection_rule"]["per_arch"], {"arm": 25, "x86": 25})
            self.assertEqual(document["touched_source"], "live-receipts")
            self.assertTrue(document["partial"])

    def test_the_fresh_pool_is_deterministic_at_a_second_count(self) -> None:
        tasks, ops = exposed()
        with tempfile.TemporaryDirectory() as tmp:
            outs = [os.path.join(tmp, "a.json"), os.path.join(tmp, "b.json")]
            for out in outs:
                argv = [
                    "--live-touched",
                    "--allow-partial",
                    "--per-arch",
                    "17",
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
            with open(outs[0], "rb") as a, open(outs[1], "rb") as b:
                self.assertEqual(a.read(), b.read(), "two runs differ at 17+17")
            with open(outs[0], encoding="utf-8") as handle:
                document = json.load(handle)
            self.assertEqual(len(document["targets"]), 34)
            self.assertFalse({t["op"] for t in document["targets"]} & ops)


if __name__ == "__main__":
    unittest.main()
