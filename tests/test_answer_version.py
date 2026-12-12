#!/usr/bin/env python3
"""Tests for tools/answer_version.py (T11.94.1)."""

from __future__ import annotations

import json
import os
import subprocess
import sys
import tempfile
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TOOL = os.path.join(ROOT, "tools", "answer_version.py")
OLD = "a" * 64
OBJECT = "b" * 64


def make_manifest(path: str, checked: bool = True, bound: bool = True) -> None:
    row = {
        "operator": "register_permutation",
        "index": 0,
        "kernel_status": "checked" if checked else "tactic-failed",
        "hyp": "0",
        "frees": "0",
        "axiom_mask": "1,2,3",
        "object_sha256": OBJECT,
        "verdict_object_sha256": OBJECT if bound else "c" * 64,
    }
    json.dump({"variants": [row]}, open(path, "w"))


def make_transcript(path: str, status: str = "checked") -> None:
    open(path, "w").write(
        f"===VERDICT=== status={status} theorem=X conclusion_sha256={'d' * 64} "
        "hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=" + OBJECT + "\n"
    )


def run(args: list[str]) -> subprocess.CompletedProcess:
    return subprocess.run(
        [sys.executable, TOOL, *args], cwd=ROOT, capture_output=True, text=True
    )


class AnswerVersionTest(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.answer = os.path.join(self.tmp.name, "answer.txt")
        open(self.answer, "w").write("the new certificate\n")
        self.transcript = os.path.join(self.tmp.name, "verdict.txt")
        make_transcript(self.transcript)
        self.manifest = os.path.join(self.tmp.name, "variants.json")
        make_manifest(self.manifest)
        self.out = os.path.join(self.tmp.name, "versions.json")

    def base(self) -> list[str]:
        return [
            "--task", "x86.bignum_madd.BIGNUM_MADD_CORRECT",
            "--old-digest", OLD,
            "--new-answer", self.answer,
            "--transcript", self.transcript,
            "--variants", self.manifest,
            "--out", self.out,
        ]

    def test_a_checked_version_is_recorded_with_both_digests(self) -> None:
        result = run(self.base())
        self.assertEqual(result.returncode, 0, result.stderr)
        registry = json.load(open(self.out))
        record = registry["versions"][0]
        self.assertEqual(record["supersedes"], OLD)
        self.assertNotEqual(record["certificate"], OLD)
        self.assertEqual(record["verdict"]["status"], "checked")
        self.assertEqual(record["variants_checked"], 1)

    def test_a_transcript_without_a_verdict_is_refused(self) -> None:
        open(self.transcript, "w").write("no verdict here\n")
        result = run(self.base())
        self.assertEqual(result.returncode, 2)
        self.assertIn("no ===VERDICT===", result.stderr)

    def test_a_non_checked_verdict_is_refused(self) -> None:
        make_transcript(self.transcript, status="unchecked")
        result = run(self.base())
        self.assertEqual(result.returncode, 2)
        self.assertIn("not 'checked'", result.stderr)

    def test_a_variant_without_a_bound_verdict_is_refused(self) -> None:
        make_manifest(self.manifest, checked=False)
        result = run(self.base())
        self.assertEqual(result.returncode, 2)
        self.assertIn("not individually checked", result.stderr)

    def test_a_verdict_bound_to_another_object_is_refused(self) -> None:
        make_manifest(self.manifest, bound=False)
        result = run(self.base())
        self.assertEqual(result.returncode, 2)
        self.assertIn("not bound to object", result.stderr)

    def test_a_byte_identical_answer_is_refused(self) -> None:
        import hashlib

        digest = hashlib.sha256(open(self.answer, "rb").read()).hexdigest()
        args = self.base()
        args[args.index("--old-digest") + 1] = digest
        result = run(args)
        self.assertEqual(result.returncode, 2)
        self.assertIn("nothing to version", result.stderr)

    def test_the_same_version_twice_is_refused(self) -> None:
        self.assertEqual(run(self.base()).returncode, 0)
        result = run(self.base())
        self.assertEqual(result.returncode, 2)
        self.assertIn("already recorded", result.stderr)


if __name__ == "__main__":
    unittest.main()
