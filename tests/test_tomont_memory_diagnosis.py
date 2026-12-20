#!/usr/bin/env python3
"""Tests for tools/tomont_memory_diagnosis.py stage attribution."""

from __future__ import annotations

import importlib.util
import json
import os
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DIAGNOSIS = ROOT / "tools" / "tomont_memory_diagnosis.py"


def load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


TMD = load_module("tomont_memory_diagnosis_t11_126_12", DIAGNOSIS)


class StageAttributionTests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = Path(tempfile.mkdtemp(prefix="tomont-diag-test-"))

    def tearDown(self) -> None:
        import shutil

        shutil.rmtree(self.tmp, ignore_errors=True)

    def _write_log(self, path: Path, rows: list[dict]) -> None:
        path.write_text(
            "\n".join(json.dumps(r, sort_keys=True) for r in rows) + "\n",
            encoding="utf-8",
        )

    def test_summarize_rss_stages_splits_compile_and_runtime(self) -> None:
        log = self.tmp / "rss.jsonl"
        rows = [
            {"elapsed_s": 0.0, "epoch_s": 100.0, "memory_current_bytes": 2_000_000, "memory_peak_bytes": 2_000_000},
            {"elapsed_s": 5.0, "epoch_s": 105.0, "memory_current_bytes": 200_000_000, "memory_peak_bytes": 200_000_000},
            {"elapsed_s": 7.0, "epoch_s": 107.0, "memory_current_bytes": 340_000_000, "memory_peak_bytes": 345_000_000},
            {"elapsed_s": 8.0, "epoch_s": 108.0, "memory_current_bytes": 40_000_000, "memory_peak_bytes": 345_000_000},
            {"elapsed_s": 20.0, "epoch_s": 120.0, "memory_current_bytes": 270_000_000, "memory_peak_bytes": 345_000_000},
        ]
        self._write_log(log, rows)
        stage = TMD.summarize_rss_stages(log, 107.5)
        self.assertIsNotNone(stage)
        self.assertEqual(stage["schema"], "tekmerion.rss-stage-summary/v1")
        self.assertEqual(stage["compile_stage_samples"], 3)
        self.assertEqual(stage["runtime_stage_samples"], 2)
        self.assertEqual(stage["compile_stage_max_current_bytes"], 340_000_000)
        self.assertEqual(stage["compile_stage_peak_bytes"], 345_000_000)
        self.assertEqual(stage["runtime_stage_max_current_bytes"], 270_000_000)
        self.assertEqual(stage["runtime_stage_cumulative_peak_bytes"], 345_000_000)
        self.assertEqual(stage["first_runtime_sample_peak_bytes"], 345_000_000)
        self.assertEqual(stage["peak_through_first_runtime_sample_bytes"], 345_000_000)
        self.assertEqual(stage["peak_stage"], "compile")
        self.assertEqual(stage["boundary_epoch_s"], 107.5)

    def test_summarize_rss_stages_runtime_dominated(self) -> None:
        log = self.tmp / "rss.jsonl"
        rows = [
            {"elapsed_s": 0.0, "epoch_s": 100.0, "memory_current_bytes": 200_000_000, "memory_peak_bytes": 200_000_000},
            {"elapsed_s": 6.0, "epoch_s": 106.0, "memory_current_bytes": 250_000_000, "memory_peak_bytes": 250_000_000},
            {"elapsed_s": 20.0, "epoch_s": 120.0, "memory_current_bytes": 280_000_000, "memory_peak_bytes": 280_000_000},
        ]
        self._write_log(log, rows)
        stage = TMD.summarize_rss_stages(log, 107.0)
        self.assertEqual(stage["compile_stage_peak_bytes"], 250_000_000)
        self.assertEqual(stage["first_runtime_sample_peak_bytes"], 280_000_000)
        self.assertEqual(stage["peak_through_first_runtime_sample_bytes"], 280_000_000)
        self.assertEqual(stage["runtime_stage_max_current_bytes"], 280_000_000)
        self.assertEqual(stage["peak_stage"], "runtime_or_unobserved")

    def test_summarize_rss_stages_first_runtime_sample_carries_compile_burst(self) -> None:
        log = self.tmp / "rss_burst.jsonl"
        rows = [
            {"elapsed_s": 0.0, "epoch_s": 100.0, "memory_current_bytes": 2_000_000, "memory_peak_bytes": 2_000_000},
            {"elapsed_s": 5.0, "epoch_s": 105.0, "memory_current_bytes": 216_000_000, "memory_peak_bytes": 216_000_000},
            {"elapsed_s": 6.0, "epoch_s": 106.0, "memory_current_bytes": 60_000_000, "memory_peak_bytes": 255_000_000},
            {"elapsed_s": 20.0, "epoch_s": 120.0, "memory_current_bytes": 267_000_000, "memory_peak_bytes": 268_000_000},
        ]
        self._write_log(log, rows)
        stage = TMD.summarize_rss_stages(log, 105.5)
        self.assertEqual(stage["compile_stage_peak_bytes"], 216_000_000)
        self.assertEqual(stage["first_runtime_sample_peak_bytes"], 255_000_000)
        self.assertEqual(stage["peak_through_first_runtime_sample_bytes"], 255_000_000)
        self.assertEqual(stage["runtime_stage_max_current_bytes"], 267_000_000)
        self.assertEqual(stage["peak_stage"], "runtime_or_unobserved")

    def test_summarize_rss_stages_honest_absence(self) -> None:
        self.assertIsNone(TMD.summarize_rss_stages(None, 100.0))
        self.assertIsNone(TMD.summarize_rss_stages(Path("/nonexistent/rss.jsonl"), 100.0))
        self.assertIsNone(TMD.summarize_rss_stages(self.tmp / "missing.jsonl", None))
        bad = self.tmp / "bad.jsonl"
        bad.write_text("{not json}\n", encoding="utf-8")
        out = TMD.summarize_rss_stages(bad, 100.0)
        self.assertIn("error", out)

    def test_parse_capture_records_stage_attribution_from_exe_mtime(self) -> None:
        workdir = self.tmp / "work"
        capture = workdir / "capture"
        capture.mkdir(parents=True)
        rss_log = workdir / "rss.jsonl"
        rows = [
            {"elapsed_s": 0.0, "epoch_s": 1000.0, "memory_current_bytes": 2_000_000, "memory_peak_bytes": 2_000_000},
            {"elapsed_s": 7.0, "epoch_s": 1000.0 + 7.0, "memory_current_bytes": 330_000_000, "memory_peak_bytes": 349_000_000},
            {"elapsed_s": 20.0, "epoch_s": 1000.0 + 20.0, "memory_current_bytes": 270_000_000, "memory_peak_bytes": 349_000_000},
        ]
        self._write_log(rss_log, rows)
        (capture / "verdict.transcript").write_text(
            "sealed: CHECKED: ok\n===VERDICT=== status=checked\n", encoding="utf-8"
        )
        exe = capture / "sealed.exe"
        exe.write_bytes(b"exe")
        os.utime(exe, (1000.0 + 8.0, 1000.0 + 8.0))
        (workdir / "meta.json").write_text(
            json.dumps({"run": {"rss_log": str(rss_log)}}), encoding="utf-8"
        )
        parsed = TMD.parse_capture(workdir, capture)
        stage = parsed["rss_stage_attribution"]
        self.assertIsNotNone(stage)
        self.assertEqual(stage["compile_stage_peak_bytes"], 349_000_000)
        self.assertEqual(stage["runtime_stage_max_current_bytes"], 270_000_000)
        self.assertEqual(stage["peak_stage"], "compile")
        self.assertTrue(parsed["checked"])

    def test_parse_capture_absent_exe_yields_no_stage_attribution(self) -> None:
        workdir = self.tmp / "work2"
        capture = workdir / "capture"
        capture.mkdir(parents=True)
        rss_log = workdir / "rss.jsonl"
        self._write_log(
            rss_log,
            [{"elapsed_s": 0.0, "epoch_s": 1.0, "memory_current_bytes": 1, "memory_peak_bytes": 1}],
        )
        (workdir / "meta.json").write_text(
            json.dumps({"run": {"rss_log": str(rss_log)}}), encoding="utf-8"
        )
        parsed = TMD.parse_capture(workdir, capture)
        self.assertIsNone(parsed["rss_stage_attribution"])

    def test_compile_policy_flags_are_known_safe_ocaml_compiler_options(self) -> None:
        self.assertEqual(
            TMD.COMPILE_OCAMLPARAM,
            "_,linscan=1,nodynlink=1,compact=1",
        )
        tokens = TMD.COMPILE_OCAMLPARAM.split(",")
        self.assertEqual(tokens[0], "_")
        self.assertEqual(set(tokens[1:]), {"linscan=1", "nodynlink=1", "compact=1"})
        env = {"OCAMLPARAM": "_,verbose=1"}
        merged = TMD.apply_compile_memory_policy(env)["OCAMLPARAM"]
        self.assertEqual(merged, "_,verbose=1,_,linscan=1,nodynlink=1,compact=1")


if __name__ == "__main__":
    unittest.main()
