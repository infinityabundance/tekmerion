#!/usr/bin/env python3
"""Tests for the sealed_bench outcome schema (T11.110.2).

Run from the repository root:

    python3 -m unittest tests.test_sealed_bench_schema
"""

from __future__ import annotations

import importlib.util
import json
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TOOL = REPO / "tools" / "sealed_bench.py"

_SPEC = importlib.util.spec_from_file_location("sealed_bench_under_test", TOOL)
sealed_bench = importlib.util.module_from_spec(_SPEC)
_SPEC.loader.exec_module(sealed_bench)


class SealedBenchSchemaTests(unittest.TestCase):
    def test_emitted_is_the_success_outcome_and_proved_is_not(self) -> None:
        self.assertEqual(sealed_bench.EXPECTED_OUTCOME["valid"], "emitted")
        self.assertIn("emitted", sealed_bench.OBSERVED_OUTCOMES)
        self.assertNotIn("proved", sealed_bench.OBSERVED_OUTCOMES)
        self.assertNotIn("proved", sealed_bench.EXPECTED_OUTCOME.values())

    def test_classify_success_is_emitted_and_kernel_verdict_is_separate(self) -> None:
        outcome, detail = sealed_bench.classify(0, False, Path("/nonexistent/out"))
        self.assertEqual(outcome, "emitted")
        self.assertEqual(detail, "")
        self.assertIn("kernel_verdict", sealed_bench.CSV_FIELDS)
        self.assertEqual(sealed_bench.DEFAULT_KERNEL_VERDICT, "not-run")
        self.assertEqual(
            set(sealed_bench.KERNEL_VERDICTS),
            {"not-run", "checked", "residual", "refused"},
        )

    def test_kernel_verdict_mapping_is_validated(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            path = Path(td) / "verdicts.json"
            path.write_text(
                json.dumps(
                    {
                        "x86.task.A": "residual",
                        "x86.task.B": "checked",
                    }
                ),
                encoding="utf-8",
            )
            self.assertEqual(
                sealed_bench.load_kernel_verdicts(path),
                {"x86.task.A": "residual", "x86.task.B": "checked"},
            )

            path.write_text(json.dumps({"x86.task.A": "proved"}), encoding="utf-8")
            with self.assertRaises(sealed_bench.HarnessError):
                sealed_bench.load_kernel_verdicts(path)

            path.write_text(json.dumps(["not-an-object"]), encoding="utf-8")
            with self.assertRaises(sealed_bench.HarnessError):
                sealed_bench.load_kernel_verdicts(path)


if __name__ == "__main__":
    unittest.main()
