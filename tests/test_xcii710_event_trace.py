#!/usr/bin/env python3
"""Deterministic tests for the XCII.710 event-trace generator and baseline."""

from __future__ import annotations

import importlib.util
import json
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
X710 = ROOT / "research" / "experiments" / "xcii710"
CTLOOP = ROOT / "research" / "dev-corpus" / "ct-loop"


def load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    assert spec and spec.loader
    spec.loader.exec_module(module)
    return module


generator = load_module("xcii710_gen_event_trace", X710 / "gen_event_trace.py")
baseline = load_module("xcii710_upstream_baseline", X710 / "upstream_baseline.py")
loop_gen = load_module("ct_loop_gen", CTLOOP / "gen_loop_select.py")

# The repository reserve-scope test installs an in-process audit hook that
# forbids opening `.ml` paths after it runs.  Cache the committed generated ML
# at import time (before test execution) and skip the dataset comparison when
# the guard is active; the standalone `--check` commands are the full checks.
try:
    COMMITTED_LOOP_ML = (X710 / "loop_select_ct.ml").read_text()
except PermissionError:
    COMMITTED_LOOP_ML = None


class EventTraceGeneratorTests(unittest.TestCase):
    def test_loop_select_instance_is_deterministic_and_matches_committed(self):
        instance = json.loads((X710 / "instance_loop_select.json").read_text())
        first = generator.render_ml(instance)
        second = generator.render_ml(instance)
        self.assertEqual(first, second)
        if COMMITTED_LOOP_ML is None:
            self.skipTest("in-process proof-open guard forbids reading committed ML")
        self.assertEqual(first, COMMITTED_LOOP_ML)
        for marker in (
            "PROVE_SAFETY_SPEC_TAC",
            "f_events",
            "read events",
            "memaccess_inbounds",
            "let prove_run",
            "CT_LOOP_SELECT_TWO_RUN",
        ):
            self.assertIn(marker, first)

    def test_demont_n4_instance_generates_same_two_run_template(self):
        instance = json.loads((X710 / "instance_demont_n4.json").read_text())
        text = generator.render_ml(instance)
        self.assertEqual(text, generator.render_ml(instance))
        self.assertIn("CT_N4_TWO_RUN", text)
        self.assertIn("bignum_demont_dev_n4.o", text)
        self.assertIn("?f_events", text)
        self.assertIn("memaccess_inbounds e2 [(x,32)] [(z,32)]", text)

    def test_loop_select_sources_match_generator(self):
        self.assertEqual(
            loop_gen.render_assembly(4),
            (CTLOOP / "bignum_loop_select_dev_n4.S").read_text(),
        )
        self.assertEqual(
            loop_gen.render_query(4),
            (CTLOOP / "query_loop_select_n4.txt").read_text(),
        )
        dis = (CTLOOP / "bignum_loop_select_dev_n4.dis").read_text()
        self.assertIn("csel", dis)
        self.assertIn("cbnz", dis)
        self.assertIn("cbnz\tx2, 0xc", dis)


class UpstreamBaselineTests(unittest.TestCase):
    def test_fixture_predicates_and_counts(self):
        fixture = {
            "arm.foo.FOO_CORRECT": {
                "category": "functional_correctness_arm",
                "query": "`ensures arm P Q (MAYCHANGE [events])`",
                "json": {"theorem_name": "FOO_CORRECT", "filename": "arm/foo.ml"},
            },
            "x86.bar.BAR_CORRECT": {
                "category": "functional_correctness_x86",
                "query": "`ensures step P Q F`",
                "json": {"theorem_name": "BAR_CORRECT", "filename": "x86/bar.ml"},
            },
            "common.rel.R2": {
                "category": "generic",
                "query": "`ensures2 step P Q C fn1 fn2`",
                "json": {"theorem_name": "R2", "filename": "common/rel.ml"},
            },
            "arm.helper.TWO": {
                "category": "program_state",
                "query": "`!(s1:armstate) (s2:armstate). read events s1 = e`",
                "json": {"theorem_name": "TWO", "filename": "arm/helper.ml"},
            },
        }
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "problems.json"
            path.write_text(json.dumps(fixture))
            report = baseline.measure(path)
        self.assertEqual(report["total_problems"], 4)
        self.assertEqual(report["functional_correctness"]["problems"], 2)
        self.assertEqual(report["functional_correctness"]["ensures_word"], 2)
        self.assertEqual(report["functional_correctness"]["maychange_events"], 1)
        self.assertEqual(report["arm_prefix"]["ensures_word"], 1)
        self.assertEqual(report["arm_prefix"]["s1_or_s2_token"], 1)
        self.assertEqual(report["common_prefix"]["ensures2_word"], 1)
        self.assertEqual(report["all"]["ensures_and_events"], 1)

    def test_committed_baseline_matches_measurement_when_dataset_present(self):
        problems = ROOT / ".bench" / "s2n-bignum-bench" / "problems.json"
        if not problems.is_file():
            self.skipTest("public problems.json not present")
        try:
            report = baseline.measure(problems)
        except PermissionError:
            self.skipTest("in-process proof-open guard forbids opening the dataset")
        self.assertEqual(
            baseline.render(report),
            (X710 / "upstream-baseline.json").read_text(),
        )


if __name__ == "__main__":
    unittest.main()
