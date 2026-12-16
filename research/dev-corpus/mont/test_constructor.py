#!/usr/bin/env python3
"""Deterministic tests for the committed width-general montmul constructor.

Run:
    python3 research/dev-corpus/mont/test_constructor.py -v
"""

from __future__ import annotations

import hashlib
import importlib.util
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
GENERATOR = HERE / "gen_tactics.py"
BASE = HERE / "montmul_n4_base.tactic"

# Kernel-checked answer sha256s from receipts XCII.637 and XCII.638
# (research/receipts/xcii637-montmul-top-carry.md and
#  research/receipts/xcii638-montmul-width9.md).
EXPECTED = {
    4: (
        "47158978e8d43c4b64b499605a3fc8b2ae6193f9885d3b41279d655b1c2c81ef",
        54416,
    ),
    5: (
        "29f9cefe0ef3f7494a3b62765334c8e6eeeaa2250eb3b4af81cbcabdd2704211",
        56618,
    ),
    6: (
        "a3952b4b15f83e20dd285a156b984e62a452cb5da48c0c215f7f30f249bac9d4",
        58749,
    ),
    7: (
        "82e00d007e6472ba0daf106ff83573e041cd59f7e7917a28a177a36d0739cb09",
        61130,
    ),
    8: (
        "4fb57ed21f673312517a5cdb4d332baa50202e7d2e6d412bd8152a3000e79517",
        63761,
    ),
    9: (
        "801fb26c31feb5942ddd5baa562379cb5e83e60a619c21feaa4c46bf19cf9200",
        66809,
    ),
}


def load_generator():
    spec = importlib.util.spec_from_file_location("mont_gen_tactics", GENERATOR)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


class MontConstructorTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.gen = load_generator()

    def test_base_template_is_exact_committed_n4_answer(self):
        expected_sha, expected_bytes = EXPECTED[4]
        data = BASE.read_bytes()
        self.assertEqual(len(data), expected_bytes)
        self.assertEqual(hashlib.sha256(data).hexdigest(), expected_sha)
        self.assertEqual(self.gen.generate_tactic(4), data.decode("utf-8"))

    def test_widths_4_to_9_match_kernel_checked_sha256s(self):
        for n, (expected_sha, expected_bytes) in EXPECTED.items():
            with self.subTest(width=n):
                text = self.gen.generate_tactic(n)
                data = text.encode("utf-8")
                self.assertEqual(len(data), expected_bytes)
                self.assertEqual(hashlib.sha256(data).hexdigest(), expected_sha)

    def test_generation_is_deterministic_across_runs(self):
        for n in EXPECTED:
            with self.subTest(width=n):
                first = self.gen.generate_tactic(n)
                second = self.gen.generate_tactic(n)
                self.assertEqual(first, second)

    def test_cli_writes_identical_bytes(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "answers"
            proc = subprocess.run(
                [sys.executable, str(GENERATOR), "--out-dir", str(out)],
                capture_output=True,
                text=True,
                check=True,
            )
            self.assertEqual(proc.returncode, 0)
            for n, (expected_sha, expected_bytes) in EXPECTED.items():
                path = out / f"montmul_n{n}.tactic"
                self.assertTrue(path.is_file(), path)
                data = path.read_bytes()
                self.assertEqual(len(data), expected_bytes)
                self.assertEqual(hashlib.sha256(data).hexdigest(), expected_sha)

    def test_opt_and_profile_variants_are_deterministic(self):
        for n in EXPECTED:
            for variant in ("profile", "opt", "opt_profile"):
                with self.subTest(width=n, variant=variant):
                    first = self.gen.generate_tactic(n, variant=variant)
                    second = self.gen.generate_tactic(n, variant=variant)
                    self.assertEqual(first, second)
        opt5 = self.gen.generate_tactic(5, variant="opt")
        self.assertIn("POP_ASSUM_LIST derive_tac", opt5)
        self.assertIn("Gc.full_major", opt5)
        self.assertIn("cell_derived_count", opt5)
        self.assertNotEqual(opt5, self.gen.generate_tactic(5))

    def test_widths_outside_range_rejected(self):
        for n in (3, 10):
            with self.assertRaises(ValueError):
                self.gen.generate_tactic(n)

    def test_no_scratch_or_human_proof_dependency(self):
        # Run in a subprocess so the irreversible audit hook cannot affect the
        # test runner's own file accesses.
        script = f'''
import importlib.util, sys

def hook(event, args):
    if event in {{"open", "os.listdir", "os.scandir"}} and args:
        target = args[0]
        if isinstance(target, (str, bytes)):
            text = target.decode() if isinstance(target, bytes) else target
            if "/.bench/" in text or "/proofs/" in text or "/.bench/ml_files" in text:
                raise AssertionError(f"constructor touched forbidden path: {{text}}")

sys.addaudithook(hook)
spec = importlib.util.spec_from_file_location("guard_gen", {str(GENERATOR)!r})
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)
for n in range(4, 10):
    module.generate_tactic(n)
    module.generate_tactic(n, variant="opt")
print("NO_SCRATCH_DEP_OK")
'''
        proc = subprocess.run(
            [sys.executable, "-c", script],
            capture_output=True,
            text=True,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("NO_SCRATCH_DEP_OK", proc.stdout)


if __name__ == "__main__":
    unittest.main()
