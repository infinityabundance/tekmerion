#!/usr/bin/env python3
"""Tests for the XCII.678 static reserve classifier.

Run from the repository root:
    python3 -m unittest research.experiments.xcii678.test_classify_reserve
or:
    python3 research/experiments/xcii678/test_classify_reserve.py
"""

from __future__ import annotations

import hashlib
import importlib.util
import json
import subprocess
import sys
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
SCRIPT = HERE / "classify_reserve.py"
OUTPUT = HERE / "reserve-classification.json"


def load_module():
    spec = importlib.util.spec_from_file_location("classify_reserve", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


class ClassifyReserveTest(unittest.TestCase):
    def test_deterministic_and_complete(self) -> None:
        document = json.loads(OUTPUT.read_text(encoding="utf-8"))
        self.assertEqual(document["counts"]["total"], 36)
        self.assertEqual(len(document["rows"]), 36)
        self.assertEqual(document["counts"]["in_scope"], 3)
        self.assertEqual(document["counts"]["out_of_scope"], 33)
        expected = [
            "x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT",
            "x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT",
            "x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT",
        ]
        self.assertEqual(document["in_scope_ids_sorted"], expected)
        self.assertEqual(document["selected_ids"], expected)
        self.assertEqual(sum(document["counts"]["by_class"].values()), 36)
        self.assertTrue(
            set(document["counts"]["by_class"]).issubset(set(document["classes"]))
        )
        # Reconstruct from the archived 36-task pre-spend reserve snapshot without
        # writing and require byte-identical output.
        module = load_module()
        regenerated = (
            json.dumps(
                module.build_classification(
                    reserve_path=ROOT / "research/axis-a/sealed-reserve-v2.json",
                    reserve_record_path="research/axis-a/sealed-reserve.json",
                ),
                indent=2,
                sort_keys=True,
            )
            + "\n"
        )
        self.assertEqual(
            hashlib.sha256(regenerated.encode("utf-8")).hexdigest(),
            hashlib.sha256(OUTPUT.read_bytes()).hexdigest(),
        )

    def test_proof_open_guard_fails_closed(self) -> None:
        code = (
            "import importlib.util;"
            f"spec=importlib.util.spec_from_file_location('c', {str(SCRIPT)!r});"
            "m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);"
            "m.install_proof_open_guard();"
            "open('.bench/s2n-bignum/x86/proofs/bignum_deamont_p384.ml','rb')"
        )
        result = subprocess.run(
            [sys.executable, "-c", code], cwd=str(ROOT), capture_output=True, text=True
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("forbidden path open", result.stderr)

    def test_no_emission_or_census_commands(self) -> None:
        text = SCRIPT.read_text(encoding="utf-8")
        for forbidden in (
            "sealed_refusal_census",
            "subprocess",
            "os.system",
            "target/release",
            "--sealed-eval",
        ):
            self.assertNotIn(forbidden, text)


if __name__ == "__main__":
    unittest.main()
