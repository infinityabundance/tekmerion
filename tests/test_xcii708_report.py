#!/usr/bin/env python3
"""Tests for the XCII.708 deterministic report (T11.112.9).

These tests are offline and structural: they check that the committed report
reproduces from committed inputs, that the measured XCII.695 values and the
XCII.706 preloaded timing are mapped honestly, and that no absolute RSA memory
prediction is stated as fact.  No HOL proof or proof tree is accessed.
"""

from __future__ import annotations

import json
import subprocess
import sys
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
REPORT_DIR = REPO / "research/experiments/xcii708"
REPORT_JSON = REPORT_DIR / "report.json"
REPORT_MD = REPORT_DIR / "report.md"
REPORT_PY = REPORT_DIR / "report.py"
SCALING = REPO / "research/experiments/xcii695/scaling.json"


class Xcii708ReportTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.report = json.loads(REPORT_JSON.read_text(encoding="utf-8"))
        cls.scaling = json.loads(SCALING.read_text(encoding="utf-8"))

    def test_report_reproduces_deterministically(self) -> None:
        result = subprocess.run(
            [sys.executable, str(REPORT_PY), "--check"],
            capture_output=True,
            text=True,
            cwd=str(REPO),
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("report: OK", result.stdout)
        self.assertTrue(REPORT_MD.is_file())

    def test_measured_scaling_values_match_xcii695(self) -> None:
        measured = self.report["scaling_measured"]
        self.assertEqual(
            [row["n"] for row in measured["widths"]], [4, 5, 6, 7, 8, 9]
        )
        scaling_rows = {row["n"]: row for row in self.scaling["widths"]}
        for row in measured["widths"]:
            source = scaling_rows[row["n"]]
            self.assertEqual(row["peak_rss_kb"], source["peak_rss_kb"])
            self.assertEqual(row["cap"], source["cap"])
            self.assertEqual(row["answer_bytes"], source["tactic"]["bytes"])
        local = next(
            item
            for item in self.scaling["consecutive_ratios"]
            if item["from"] == 8 and item["to"] == 9
        )
        self.assertEqual(measured["local_exponent_8_to_9"], local["local_exponent"])

    def test_no_invented_rsa_memory_claim(self) -> None:
        extrapolation = self.report["extrapolation_honesty"]
        self.assertIsNone(extrapolation["rsa_memory_claim"])
        self.assertIn("not made", extrapolation["rsa_memory_claim_status"])
        for item in extrapolation["illustrative_ratios_only"]:
            self.assertEqual(
                item["status"],
                "hypothetical_unmeasured_not_a_memory_prediction",
            )
        self.assertNotIn("predicted RSA memory", REPORT_MD.read_text(encoding="utf-8"))

    def test_preloaded_image_is_wall_time_only(self) -> None:
        pre = self.report["preloaded_image"]
        self.assertEqual(pre["baseline_commit_helper_load_elapsed_s"], 643.404)
        self.assertEqual(pre["preloaded_image_elapsed_s"], 47.366)
        self.assertEqual(pre["baseline_commit_helper_load_peak_rss_kb"], 40236)
        self.assertEqual(pre["preloaded_image_peak_rss_kb"], 40068)
        self.assertIn("wall time only", pre["interpretation"])

    def test_prototype_counts_and_scope(self) -> None:
        proto = self.report["compact_certificate_prototype"]
        self.assertEqual(proto["concrete_widths"], [4, 5, 6, 7, 8, 9])
        self.assertEqual(proto["structural_only_widths"], list(range(10, 17)))
        self.assertFalse(proto["kernel_proofs_run"])
        self.assertIsNone(proto["measured_rsa_memory"])
        widths = {row["width"]: row for row in proto["widths"]}
        for width in range(4, 17):
            row = widths[width]
            self.assertEqual(row["local_steps"], width * width)
            self.assertEqual(row["links"], width * (width - 1))
            self.assertEqual(row["max_live_boundaries"], 1)
            self.assertEqual(row["retained_derived_theorems"], 0)
            self.assertEqual(row["checked"], "yes")
        for key in (
            "refusal_missing_link",
            "refusal_overbroad_link",
            "refusal_carry_mismatch",
            "refusal_weight_mismatch",
            "refusal_modulus_mismatch",
        ):
            self.assertIn(key, proto["refusal_demonstrations"])

    def test_boundary_audit_is_clean(self) -> None:
        boundary = self.report["arith_boundary"]
        self.assertEqual(boundary["check"], "ok")
        self.assertEqual(boundary["refusals"], [])
        self.assertGreater(boundary["emit"]["proof_string_blocks"], 0)
        self.assertIn(
            "src/tools/arith_derive/compact_certificate.rs",
            boundary["dedicated_modules"],
        )


if __name__ == "__main__":
    unittest.main()
