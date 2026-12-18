#!/usr/bin/env python3
"""Tests for tools/concrete_counterexample.py (T11.116.9).

Standard library only.  No network, cargo, HOL or proof tree is read.
Run with:
    python3 -m unittest tests.test_concrete_counterexample -v
"""

from __future__ import annotations

import contextlib
import copy
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPO_ROOT / "tools"))

import concrete_counterexample as cc  # noqa: E402


def strip_timing(result: dict) -> dict:
    out = copy.deepcopy(result)
    for key in ("elapsed_ms", "detection_ms", "minimization_ms", "total_ms"):
        out.pop(key, None)
    return out


class ConcreteCounterexampleTest(unittest.TestCase):
    def test_correct_routine_finds_no_counterexample_with_coverage(self) -> None:
        task = cc.AddModMersenneTask(width=2, variant="correct", reference_kind="true")
        result = cc.search_counterexample(task, cc.SearchConfig(seed=11609, random_cases=16))
        self.assertEqual(result["schema"], cc.SCHEMA)
        self.assertEqual(result["status"], "no_counterexample_found")
        self.assertFalse(result["rejected"])
        self.assertFalse(result["proves_correct"])
        self.assertTrue(result["bounded"])
        self.assertTrue(result["coverage_limited"])
        self.assertFalse(result["budget_exhausted"])
        self.assertIsNone(result["counterexample"])
        self.assertEqual(result["cases_run"], result["cases_planned"])
        coverage = result["coverage"]
        self.assertGreater(coverage["by_input_kind"]["boundary"], 0)
        self.assertGreater(coverage["by_input_kind"]["carry"], 0)
        self.assertGreater(coverage["by_input_kind"]["random"], 0)
        self.assertGreater(coverage["non_disjoint_alias_cases"], 0)
        self.assertIn("disjoint", coverage["alias_modes"])
        self.assertIn("forward_a", coverage["alias_modes"])
        self.assertEqual(set(coverage["by_input_kind"]), {"boundary", "carry", "random"})
        self.assertGreaterEqual(result["total_ms"], 0.0)
        self.assertEqual(len(result["routine_sha256"]), 64)

    def test_known_false_mutant_rejected_quickly(self) -> None:
        task = cc.AddModMersenneTask(width=2, variant="missing_carry", reference_kind="true")
        result = cc.search_counterexample(task, cc.SearchConfig(seed=11609, random_cases=32))
        self.assertEqual(result["status"], "counterexample")
        self.assertTrue(result["rejected"])
        self.assertIsNotNone(result["detection_ms"])
        self.assertLess(result["detection_ms"], 1000.0)
        # Never claim acceptance: proves_correct is false even on a rejection.
        self.assertFalse(result["proves_correct"])
        cex = result["counterexample"]
        self.assertIsNotNone(cex)
        self.assertTrue(cex["minimized"])
        self.assertFalse(cex["minimization"]["global_minimum_claimed"])
        self.assertGreater(cex["minimization"]["trials"], 0)
        # Reproduce the reported minimised failure from the recorded values.
        case, observed, expected, execution = cc._invoke(
            task, tuple(cex["values_u64"]), cex["alias_mode"], cex["input_kind"]
        )
        self.assertEqual(list(observed), cex["observed_u64"])
        self.assertEqual(list(expected), cex["expected_u64"])
        self.assertNotEqual(observed, expected)
        self.assertGreater(execution.steps, 0)
        # The original boundary case was larger than (or equal to) the minimised one.
        self.assertGreaterEqual(
            sum(cex["values_u64"]), 1, "a none-zero values list is expected"
        )
        self.assertNotEqual(cex["original"]["values_u64"], [])

    def test_alias_mutant_rejected_and_correct_routine_agrees_on_same_case(self) -> None:
        mutant = cc.AddModMersenneTask(width=2, variant="interleaved", reference_kind="true")
        result = cc.search_counterexample(mutant, cc.SearchConfig(seed=11609, random_cases=8))
        self.assertEqual(result["status"], "counterexample")
        cex = result["counterexample"]
        self.assertTrue(cex["alias_mode"].startswith("forward"))
        self.assertEqual(cex["original"]["alias_mode"], "forward_a")
        self.assertGreater(result["coverage"]["non_disjoint_alias_cases"], 0)
        case, observed, expected, _ = cc._invoke(
            mutant, tuple(cex["values_u64"]), cex["alias_mode"], cex["input_kind"]
        )
        self.assertNotEqual(observed, expected)
        # The correct routine is alias-safe on exactly the same input and mode.
        correct = cc.AddModMersenneTask(width=2, variant="correct", reference_kind="true")
        _, good_observed, good_expected, _ = cc._invoke(
            correct, tuple(cex["values_u64"]), cex["alias_mode"], "constructed"
        )
        self.assertEqual(good_observed, good_expected)

    def test_false_lemma_rejected(self) -> None:
        task = cc.AddModMersenneTask(width=2, variant="correct", reference_kind="no_reduction")
        result = cc.search_counterexample(task, cc.SearchConfig(seed=11609, random_cases=8))
        self.assertEqual(result["status"], "counterexample")
        self.assertTrue(result["rejected"])
        self.assertIsNotNone(result["detection_ms"])
        self.assertLess(result["detection_ms"], 1000.0)
        cex = result["counterexample"]
        self.assertNotEqual(cex["expected_u64"], cex["observed_u64"])
        self.assertEqual(cex["spec"]["reference_kind"], "no_reduction")

    def test_malformed_and_unsupported_refused(self) -> None:
        cases = [
            ("arm", [], "empty-routine"),
            ("arm", ["mov x0, #1"], "missing-ret"),
            ("arm", ["sdiv x0, x1, x2", "ret"], "unsupported-instruction"),
            ("arm", ["b.eq somewhere", "ret"], "unsupported-instruction"),
            ("x86", ["mov x0, #1", "ret"], "unsupported-arch"),
            ("arm", ["ldr x0", "ret"], "malformed-operand-count"),
            ("arm", ["mov x99, #1", "ret"], "malformed-register"),
            ("arm", ["mov w0, #1", "ret"], "unsupported-register-width"),
            ("arm", ["ldr x0, [x1, #4]", "ret"], "malformed-memory"),
            ("arm", ["csel x0, x1, x2, al", "ret"], "unsupported-condition"),
            ("arm", ["mov x0, #1", "ret", "nop", "ret"], "instruction-after-ret"),
            ("arm", ["movz x0, #0x10000", "ret"], "malformed-immediate"),
        ]
        for arch, lines, reason in cases:
            with self.subTest(reason=reason, lines=lines):
                with self.assertRaises(cc.Refusal) as captured:
                    cc.compile_routine("bad", arch, lines)
                self.assertEqual(captured.exception.reason, reason)
        with self.assertRaises(cc.MalformedRoutine):
            cc.AddModMersenneTask(width=5)
        with self.assertRaises(cc.MalformedRoutine):
            cc.AddModMersenneTask(width=2, variant="unknown")
        task = cc.AddModMersenneTask(width=2)
        with self.assertRaises(cc.MalformedInput) as captured:
            cc.search_counterexample(task, cc.SearchConfig(alias_modes=("not_a_mode",)))
        self.assertEqual(captured.exception.reason, "bad-alias-mode")

    def test_determinism_and_budget_limit_never_accept(self) -> None:
        task = cc.AddModMersenneTask(width=2, variant="missing_carry")
        config = cc.SearchConfig(seed=77, random_cases=8)
        first = cc.search_counterexample(task, config)
        second = cc.search_counterexample(task, config)
        self.assertEqual(strip_timing(first), strip_timing(second))

        correct = cc.AddModMersenneTask(width=2, variant="correct")
        limited = cc.search_counterexample(correct, cc.SearchConfig(seed=77, random_cases=8, max_cases=5))
        self.assertEqual(limited["status"], "no_counterexample_found")
        self.assertTrue(limited["budget_exhausted"])
        self.assertTrue(limited["bounded"])
        self.assertTrue(limited["coverage_limited"])
        self.assertFalse(limited["proves_correct"])
        self.assertEqual(limited["cases_run"], 5)

    def test_width_parameterisation(self) -> None:
        for width in (2, 3):
            with self.subTest(width=width):
                correct = cc.AddModMersenneTask(width=width, variant="correct")
                good = cc.search_counterexample(correct, cc.SearchConfig(seed=5, random_cases=6))
                self.assertEqual(good["status"], "no_counterexample_found")
                mutant = cc.AddModMersenneTask(width=width, variant="missing_carry")
                bad = cc.search_counterexample(mutant, cc.SearchConfig(seed=5, random_cases=6))
                self.assertEqual(bad["status"], "counterexample")
                self.assertLess(bad["detection_ms"], 1000.0)

    def test_cli_demo_search_and_refusal_exit_codes(self) -> None:
        buffer = io.StringIO()
        with contextlib.redirect_stdout(buffer):
            rc = cc.main(["demo", "--width", "2", "--random-cases", "4"])
        self.assertEqual(rc, 0)
        demo = json.loads(buffer.getvalue())
        self.assertTrue(demo["all_expectations_met"])
        statuses = {row["scenario"]: row["result"]["status"] for row in demo["scenarios"]}
        self.assertEqual(statuses["correct"], "no_counterexample_found")
        self.assertEqual(statuses["missing_carry"], "counterexample")
        self.assertEqual(statuses["interleaved_alias"], "counterexample")
        self.assertEqual(statuses["false_lemma_no_reduction"], "counterexample")
        self.assertTrue(all(row["refused"] for row in demo["refusals"]))

        buffer = io.StringIO()
        with contextlib.redirect_stdout(buffer):
            rc = cc.main(["search", "--width", "2", "--variant", "missing_carry", "--random-cases", "4"])
        self.assertEqual(rc, 1)
        self.assertEqual(json.loads(buffer.getvalue())["status"], "counterexample")

        buffer = io.StringIO()
        with contextlib.redirect_stdout(buffer):
            rc = cc.main(["search", "--width", "2", "--variant", "correct", "--random-cases", "4"])
        self.assertEqual(rc, 0)
        self.assertEqual(json.loads(buffer.getvalue())["status"], "no_counterexample_found")

        buffer = io.StringIO()
        with contextlib.redirect_stdout(buffer):
            rc = cc.main(["search", "--width", "1", "--variant", "missing_carry"])
        self.assertEqual(rc, 2)
        refused = json.loads(buffer.getvalue())
        self.assertTrue(refused["refused"])
        self.assertEqual(refused["reason"], "bad-variant")

        buffer = io.StringIO()
        with contextlib.redirect_stdout(buffer):
            rc = cc.main(["benchmark", "--width", "2", "--repeats", "3", "--random-cases", "4"])
        self.assertEqual(rc, 0)
        benchmark = json.loads(buffer.getvalue())
        self.assertEqual(len(benchmark["scenarios"]), 4)
        for row in benchmark["scenarios"]:
            self.assertGreaterEqual(row["first_failure_or_full_search"]["n"], 1)
            self.assertLess(row["total_including_minimisation"]["max_ms"], 1000.0)


if __name__ == "__main__":
    unittest.main()
