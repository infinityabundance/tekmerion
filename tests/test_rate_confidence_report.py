#!/usr/bin/env python3
"""Tests for tools/rate_confidence_report.py (T11.117.11).

Standard library only.  Verifies the committed rate report is reproducible and
byte-identical (``--check``), that every entry's Wilson interval matches
tools/rate_stats.py, that every committed source path/line exists, and that the
required named rates and explicit not-converted entries are present.

Run:
    python3 -m pytest tests/test_rate_confidence_report.py -q
"""

from __future__ import annotations

import importlib.util
import json
import subprocess
import sys
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TOOL = REPO / "tools" / "rate_confidence_report.py"
JSON_REPORT = REPO / "research" / "axis-a" / "rate-confidence-intervals.json"
MD_REPORT = REPO / "research" / "axis-a" / "rate-confidence-intervals.md"


def load_tool(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    assert spec is not None and spec.loader is not None
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


rs = load_tool("rate_stats_for_report_test", REPO / "tools" / "rate_stats.py")


class RateConfidenceReportTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.doc = json.loads(JSON_REPORT.read_text(encoding="utf-8"))
        cls.by_id = {r["id"]: r for r in cls.doc["rates"]}

    def test_check_mode_passes(self):
        r = subprocess.run(
            [sys.executable, str(TOOL), "--check"],
            cwd=str(REPO),
            text=True,
            capture_output=True,
            check=False,
        )
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("check=ok", r.stdout)

    def test_report_files_exist_and_are_byte_stable_json(self):
        self.assertTrue(JSON_REPORT.exists())
        self.assertTrue(MD_REPORT.exists())
        recomputed = json.dumps(self.doc, sort_keys=True, indent=2, ensure_ascii=True, allow_nan=False) + "\n"
        if JSON_REPORT.read_text(encoding="utf-8") != recomputed:
            # The generator's own --check is authoritative; this only verifies
            # the committed file is canonical JSON.
            self.fail("committed JSON is not canonical sorted/indented JSON")

    def test_every_rate_has_matching_wilson_interval_and_valid_sources(self):
        self.assertGreaterEqual(len(self.doc["rates"]), 20)
        for r in self.doc["rates"]:
            w = rs.wilson_interval(r["k"], r["n"], self.doc["confidence_level"])
            self.assertTrue(w["defined"], r["id"])
            for key in ("estimate", "low", "high"):
                self.assertAlmostEqual(r["wilson_95"][key], w[key], places=12, msg=f"{r['id']}:{key}")
            self.assertLessEqual(0.0, w["low"])
            self.assertLessEqual(w["low"], w["estimate"])
            self.assertLessEqual(w["estimate"], w["high"])
            self.assertLessEqual(w["high"], 1.0)
            self.assertTrue(r["source"], r["id"])
            for s in r["source"]:
                path = REPO / s["path"]
                self.assertTrue(path.exists(), f"{r['id']} missing source {s['path']}")
                if "lines" in s:
                    line_count = len(path.read_text(encoding="utf-8").splitlines())
                    for ln in s["lines"]:
                        self.assertGreaterEqual(ln, 1, f"{r['id']} bad line {ln}")
                        self.assertLessEqual(ln, line_count, f"{r['id']} line {ln} > {line_count}")

    def test_required_named_rates_present(self):
        expected = {
            "mutation_fast_killed": (91, 100),
            "mutation_fast_survivors": (9, 100),
            "mutation_kernel_subset_killed": (5, 5),
            "mutation_statement_refusal": (2, 2),
            "paired_perf_wins": (11, 11),
            "tomont_real_private_witnesses_checked": (3, 3),
            "cmul_real_private_witnesses_checked": (2, 2),
            "answer_self_containment": (246, 279),
            "evidence_record_completeness": (246, 279),
            "self_containment_replay_overall": (246, 279),
            "coverage_official_accepted": (279, 898),
            "reserve1_proved": (0, 4),
            "reserve2_emitted": (3, 3),
            "refusal_site_mutation_killed": (16, 16),
            "lifecycle_mutation_killed": (5, 5),
        }
        for id_, pair in expected.items():
            self.assertIn(id_, self.by_id)
            self.assertEqual((self.by_id[id_]["k"], self.by_id[id_]["n"]), pair, id_)

    def test_scope_kinds_and_not_converted_listed(self):
        kinds = {r["kind"] for r in self.doc["rates"]}
        self.assertIn("census", kinds)
        self.assertIn("protected-reserve-attempt", kinds)
        self.assertIn("paired-sample", kinds)
        not_paths = {x["path"] for x in self.doc["not_converted"]}
        self.assertIn("research/axis-a/performance-ambitions.json", not_paths)
        self.assertIn("research/axis-a/lifecycle-perf-receipt.json", not_paths)
        self.assertIn("research/axis-a/route-census.json", not_paths)
        self.assertIn("research/sealed/reserve3/run-result.json", not_paths)
        # 246/279 and 279/898 appear with non-degenerate intervals.
        for id_ in ("answer_self_containment", "coverage_official_accepted"):
            w = self.by_id[id_]["wilson_95"]
            self.assertGreater(w["low"], 0.0)
            self.assertLess(w["high"], 1.0)

    def test_markdown_mentions_every_rate_and_interval(self):
        md = MD_REPORT.read_text(encoding="utf-8")
        for r in self.doc["rates"]:
            self.assertIn(f"`{r['id']}`", md)
            self.assertIn(f"{r['k']}/{r['n']}", md)
        self.assertIn("## Explicitly not converted", md)


if __name__ == "__main__":  # pragma: no cover
    unittest.main()
