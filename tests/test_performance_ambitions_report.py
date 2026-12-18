#!/usr/bin/env python3
"""Tests for tools/performance_ambitions_report.py (T11.116.17 / XCII.736).

Standard library only.  No network, no HOL, no proof file access and no new
benchmark run: the tests verify that the committed report regenerates exactly
from the committed receipts/JSON and that the mapping and honesty fields hold.

Run with:
    python3 -m unittest tests.test_performance_ambitions_report -v
"""

from __future__ import annotations

import hashlib
import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
TOOL = REPO_ROOT / "tools" / "performance_ambitions_report.py"
COMMITTED_JSON = REPO_ROOT / "research/axis-a/performance-ambitions.json"
COMMITTED_MD = REPO_ROOT / "research/axis-a/performance-ambitions.md"

EXPECTED_TARGETS = {
    "kernel_startup": ("speedup", 10.0, 100.0),
    "exact_certificate": ("speedup", 3.0, 30.0),
    "relationship_discovery": ("speedup", 3.0, 20.0),
    "peak_memory": ("memory_reduction", 50.0, 90.0),
    "end_to_end_sealed": ("speedup", 5.0, 20.0),
    "multi_task_throughput": ("speedup", 4.0, 32.0),
}

REQUIRED_FAMILIES = (
    "Markowitz",
    "Bareiss",
    "Dixon p-adic",
    "Wiedemann",
    "LinBox / FLINT / GMP / M4RI",
    "equality saturation",
    "Verified computation",
)


def load_tool():
    spec = importlib.util.spec_from_file_location("performance_ambitions_report", TOOL)
    module = importlib.util.module_from_spec(spec)
    assert spec is not None and spec.loader is not None
    spec.loader.exec_module(module)
    return module


class PerformanceAmbitionsReportTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.tool = load_tool()
        cls.document, cls.markdown = cls.tool.build_document(REPO_ROOT)
        cls.metrics = {metric["metric"]: metric for metric in cls.document["metrics"]}

    def test_report_regenerates_byte_for_byte(self) -> None:
        self.assertEqual(
            COMMITTED_JSON.read_text(encoding="utf-8"),
            json.dumps(self.document, indent=2, sort_keys=True) + "\n",
        )
        self.assertEqual(COMMITTED_MD.read_text(encoding="utf-8"), self.markdown)

    def test_check_cli_passes_on_committed_outputs(self) -> None:
        completed = subprocess.run(
            [sys.executable, str(TOOL), "--check"],
            cwd=str(REPO_ROOT),
            capture_output=True,
            text=True,
        )
        self.assertEqual(completed.returncode, 0, completed.stderr)
        self.assertIn("check=ok", completed.stdout)

    def test_check_cli_fails_on_drift(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            bad_json = Path(tmpdir) / "bad.json"
            bad_md = Path(tmpdir) / "bad.md"
            bad_json.write_text("{}\n", encoding="utf-8")
            bad_md.write_text("drift\n", encoding="utf-8")
            completed = subprocess.run(
                [
                    sys.executable,
                    str(TOOL),
                    "--check",
                    "--out-json",
                    str(bad_json),
                    "--out-md",
                    str(bad_md),
                ],
                cwd=str(REPO_ROOT),
                capture_output=True,
                text=True,
            )
            self.assertEqual(completed.returncode, 1)
            self.assertIn("drift", completed.stderr)

    def test_targets_match_todo_line(self) -> None:
        targets = self.document["targets_source"]["targets"]
        self.assertEqual(set(targets), set(EXPECTED_TARGETS))
        for key, (kind, initial, stretch) in EXPECTED_TARGETS.items():
            entry = targets[key]
            self.assertEqual(entry["kind"], kind)
            if kind == "speedup":
                self.assertEqual(entry["initial"], initial)
                self.assertEqual(entry["stretch"], stretch)
            else:
                self.assertEqual(entry["initial_percent"], initial)
                self.assertEqual(entry["stretch_percent"], stretch)
                self.assertAlmostEqual(entry["initial_fraction"], initial / 100.0)
                self.assertAlmostEqual(entry["stretch_fraction"], stretch / 100.0)

    def test_all_six_metrics_present_with_status_and_scope(self) -> None:
        self.assertEqual(set(self.metrics), set(EXPECTED_TARGETS))
        allowed = {
            "achieved_stretch",
            "achieved_initial",
            "gap",
            "null",
            "unmeasured",
            "blocked",
        }
        for metric_name, metric in self.metrics.items():
            self.assertTrue(metric["observations"], metric_name)
            summary = metric["summary"]
            for field in (
                "status_best_like_for_like",
                "status_best_any_scope",
                "initial_met_like_for_like",
                "stretch_met_like_for_like",
                "initial_met_any_scope",
                "stretch_met_any_scope",
                "status_by_workload_class",
            ):
                self.assertIn(field, summary)
            for observation in metric["observations"]:
                self.assertIn(observation["status"], allowed)
                self.assertIn("like_for_like", observation["scope"])
                self.assertIn("qualifier", observation["scope"])
                self.assertTrue(observation["workload_class"])
                for side in ("baseline", "current"):
                    point = observation[side]
                    if point is None:
                        continue
                    self.assertTrue(point["source"])
                    source_path = point["source"].split("#", 1)[0]
                    self.assertTrue((REPO_ROOT / source_path).is_file(), source_path)
                    self.assertTrue(isinstance(point["value"], (int, float)))
                    self.assertTrue(point["value"] > 0)

    def test_provenance_matches_committed_files(self) -> None:
        paths = set()
        for item in self.document["provenance"]:
            path = REPO_ROOT / item["path"]
            self.assertTrue(path.is_file(), item["path"])
            digest = hashlib.sha256(path.read_bytes()).hexdigest()
            self.assertEqual(item["sha256"], digest, item["path"])
            self.assertEqual(item["bytes"], path.stat().st_size, item["path"])
            paths.add(item["path"])
        for required in (
            "TODO.md",
            "research/receipts/xcii721-sealed-check-profile.json",
            "research/receipts/xcii722-sealed-clean-image-fork-server.md",
            "research/receipts/xcii723-bounded-parallel-sealed-batch.md",
            "research/receipts/xcii729-width-generic-instantiation.json",
            "research/receipts/xcii730-native-arith-certificate-check.md",
            "research/receipts/xcii733-sparse-linear-benchmark.json",
            "research/receipts/xcii734-incremental-dsfb-benchmark.json",
            "research/receipts/xcii735-sealed-performance-gate-report.json",
            "research/axis-a/proof-consultations.jsonl",
        ):
            self.assertIn(required, paths)

    def test_kernel_startup_honesty(self) -> None:
        metric = self.metrics["kernel_startup"]
        summary = metric["summary"]
        self.assertFalse(summary["initial_met_like_for_like"])
        self.assertFalse(summary["stretch_met_any_scope"])
        observations = {obs["id"]: obs for obs in metric["observations"]}
        arm = observations["xcii721_dev_vs_xcii722_sealed_clean_arm_parent_init"]
        self.assertFalse(arm["scope"]["like_for_like"])
        self.assertEqual(arm["status"], "achieved_initial")
        self.assertAlmostEqual(arm["speedup_ratio"], 639.5797739028931 / 32.33155, places=4)
        single = observations["xcii722_single_cold_vs_warm_capture_arm"]
        self.assertTrue(single["scope"]["like_for_like"])
        self.assertEqual(single["status"], "gap")
        self.assertTrue(single["extra"]["honest_null_single_obligation"])

    def test_exact_certificate_scope_split(self) -> None:
        metric = self.metrics["exact_certificate"]
        summary = metric["summary"]
        self.assertTrue(summary["initial_met_like_for_like"])
        self.assertTrue(summary["stretch_met_like_for_like"])
        self.assertEqual(summary["status_by_workload_class"]["committed_fixture"], "achieved_initial")
        self.assertEqual(summary["status_by_workload_class"]["synthetic_stress"], "achieved_stretch")
        observations = {obs["id"]: obs for obs in metric["observations"]}
        mont = observations["xcii733_montmul_n4_auto_vs_legacy"]
        self.assertEqual(mont["status"], "achieved_initial")
        self.assertAlmostEqual(mont["baseline"]["value"], 18.674557)
        self.assertAlmostEqual(mont["current"]["value"], 1.073297)
        self.assertAlmostEqual(mont["speedup_ratio"], 18.674557 / 1.073297, places=4)
        fold_markowitz = observations["xcii733_fold4_markowitz_vs_legacy"]
        self.assertEqual(fold_markowitz["status"], "achieved_initial")
        self.assertLess(fold_markowitz["speedup_ratio"], 30.0)
        checker = observations["xcii730_native_verify_vs_existing_reconstruction_check"]
        self.assertFalse(checker["scope"]["like_for_like"])
        self.assertEqual(checker["status"], "gap")
        self.assertLess(checker["speedup_ratio"], 1.0)

    def test_relationship_discovery_gap_and_initial(self) -> None:
        metric = self.metrics["relationship_discovery"]
        summary = metric["summary"]
        self.assertTrue(summary["initial_met_like_for_like"])
        self.assertFalse(summary["stretch_met_like_for_like"])
        observations = {obs["id"]: obs for obs in metric["observations"]}
        self.assertEqual(
            observations["xcii734_fold4_missing_terminal_incremental_vs_full_recompute"]["status"],
            "gap",
        )
        self.assertEqual(
            observations["xcii734_montmul_n4_missing_net_top12_incremental_vs_full_recompute"]["status"],
            "achieved_initial",
        )
        self.assertAlmostEqual(
            observations["xcii735_warm_median_incremental_vs_full_recompute"]["speedup_ratio"],
            9.798035,
        )
        self.assertEqual(observations["xcii735_paired_fresh_process_median_speedup"]["baseline"]["samples"], 11)

    def test_peak_memory_no_target_met(self) -> None:
        metric = self.metrics["peak_memory"]
        summary = metric["summary"]
        self.assertFalse(summary["initial_met_any_scope"])
        self.assertFalse(summary["stretch_met_any_scope"])
        self.assertEqual(summary["status_best_like_for_like"], "gap")
        observations = {obs["id"]: obs for obs in metric["observations"]}
        cold = observations["xcii735_cold_incremental_vs_full_recompute_rss"]
        self.assertTrue(cold["scope"]["like_for_like"])
        self.assertEqual(cold["status"], "gap")
        self.assertAlmostEqual(cold["reduction_fraction"], (4768 - 4292) / 4768, places=6)
        self.assertEqual(cold["baseline"]["value"], 4768)
        self.assertEqual(cold["current"]["value"], 4292)

    def test_end_to_end_sealed_and_multi_task(self) -> None:
        e2e = self.metrics["end_to_end_sealed"]
        self.assertFalse(e2e["summary"]["initial_met_like_for_like"])
        self.assertFalse(e2e["summary"]["stretch_met_any_scope"])
        e2e_obs = {obs["id"]: obs for obs in e2e["observations"]}
        cross = e2e_obs["xcii721_dev_outer_capture_vs_xcii722_sealed_clean_cold_capture"]
        self.assertFalse(cross["scope"]["like_for_like"])
        self.assertEqual(cross["status"], "achieved_initial")
        self.assertAlmostEqual(cross["speedup_ratio"], 656.391 / 36.044, places=4)
        matched = e2e_obs["xcii722_single_obligation_warm_vs_cold_total"]
        self.assertTrue(matched["scope"]["like_for_like"])
        self.assertEqual(matched["status"], "gap")
        self.assertTrue(matched["extra"]["honest_null_single_obligation"])

        multi = self.metrics["multi_task_throughput"]
        self.assertFalse(multi["summary"]["initial_met_like_for_like"])
        self.assertFalse(multi["summary"]["stretch_met_any_scope"])
        multi_obs = {obs["id"]: obs for obs in multi["observations"]}
        demo = multi_obs["xcii723_decode_batch_serial_vs_parallel"]
        self.assertEqual(demo["status"], "gap")
        self.assertAlmostEqual(demo["speedup_ratio"], 3.837)
        self.assertLess(demo["speedup_ratio"], 4.0)
        self.assertEqual(demo["extra"]["job_count"], 8)
        self.assertEqual(demo["extra"]["max_workers"], 4)

    def test_literature_baselines_never_claim_import_or_external_performance(self) -> None:
        families = [row["family"] for row in self.document["algorithm_and_literature_baselines"]]
        for required in REQUIRED_FAMILIES:
            self.assertTrue(any(required.lower() in family.lower() for family in families), required)
        for row in self.document["algorithm_and_literature_baselines"]:
            self.assertFalse(row["external_code_imported"], row["family"])
            self.assertFalse(row["external_performance_claimed"], row["family"])
            for evidence in row["measured_evidence"]:
                self.assertTrue((REPO_ROOT / evidence).is_file(), evidence)

    def test_no_untraceable_measurement_values(self) -> None:
        for metric in self.document["metrics"]:
            for observation in metric["observations"]:
                for side in ("baseline", "current"):
                    point = observation[side]
                    if point is None:
                        continue
                    source = point["source"].split("#", 1)[0]
                    self.assertTrue(source.startswith("research/"), point["source"])
                    self.assertTrue((REPO_ROOT / source).is_file(), source)
        self.assertTrue(
            self.document["limits"][0].startswith(
                "Aggregates existing committed measurements only"
            )
        )


if __name__ == "__main__":
    unittest.main()
