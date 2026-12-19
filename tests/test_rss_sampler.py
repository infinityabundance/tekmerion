#!/usr/bin/env python3
"""Tests for tools/rss_sampler.py -- 1-second cgroup RSS sampler."""

from __future__ import annotations

import json
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SAMPLER = ROOT / "tools" / "rss_sampler.py"


class RssSamplerTests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = Path(tempfile.mkdtemp(prefix="rss-sampler-test-"))

    def tearDown(self) -> None:
        import shutil

        shutil.rmtree(self.tmp, ignore_errors=True)

    def test_samples_cgroup_and_summarizes_curve(self) -> None:
        cg = self.tmp / "cg"
        cg.mkdir()
        (cg / "memory.current").write_text("100000\n", encoding="utf-8")
        (cg / "memory.peak").write_text("150000\n", encoding="utf-8")
        log = self.tmp / "rss.jsonl"
        ready = self.tmp / "ready"
        stop = self.tmp / "stop"
        proc = subprocess.Popen(
            [
                sys.executable,
                str(SAMPLER),
                "sample",
                "--cgroup-dir",
                str(cg),
                "--output",
                str(log),
                "--interval",
                "0.15",
                "--ready-file",
                str(ready),
                "--stop-file",
                str(stop),
            ],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        try:
            deadline = time.time() + 5
            while not ready.exists() and time.time() < deadline:
                if proc.poll() is not None:
                    break
                time.sleep(0.02)
            self.assertTrue(ready.exists(), "sampler did not become ready")
            for value, peak in ((200000, 200000), (300000, 300000), (400000, 400000)):
                (cg / "memory.current").write_text(f"{value}\n", encoding="utf-8")
                (cg / "memory.peak").write_text(f"{peak}\n", encoding="utf-8")
                time.sleep(0.17)
            stop.write_text("stop\n", encoding="utf-8")
            out, err = proc.communicate(timeout=10)
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.communicate(timeout=5)
        self.assertEqual(proc.returncode, 0, err)
        self.assertEqual(out, "")
        records = [
            json.loads(line)
            for line in log.read_text(encoding="utf-8").splitlines()
            if line.strip()
        ]
        self.assertGreaterEqual(len(records), 3, records)
        self.assertEqual(records[0]["elapsed_s"], 0.0)
        self.assertEqual(records[0]["memory_current_bytes"], 100000)
        elapsed = [r["elapsed_s"] for r in records]
        self.assertEqual(elapsed, sorted(elapsed))
        self.assertEqual(records[-1]["memory_current_bytes"], 400000)
        self.assertEqual(records[-1]["memory_peak_bytes"], 400000)
        # At least one sample was taken while the value was changing.
        values = {r["memory_current_bytes"] for r in records}
        self.assertTrue(values.issuperset({100000, 400000}), values)

        summary_proc = subprocess.run(
            [
                sys.executable,
                str(SAMPLER),
                "summarize",
                "--input",
                str(log),
            ],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(summary_proc.returncode, 0, summary_proc.stderr)
        summary = json.loads(summary_proc.stdout)
        self.assertEqual(summary["n_samples"], len(records))
        self.assertEqual(summary["first_bytes"], 100000)
        self.assertEqual(summary["last_bytes"], 400000)
        self.assertEqual(summary["max_bytes"], 400000)
        self.assertGreater(summary["overall_slope_bytes_per_s"], 0)
        self.assertIn("tail_slope_bytes_per_s", summary)

    def test_missing_cgroup_refused_without_output(self) -> None:
        log = self.tmp / "rss.jsonl"
        ready = self.tmp / "ready"
        result = subprocess.run(
            [
                sys.executable,
                str(SAMPLER),
                "sample",
                "--cgroup-dir",
                str(self.tmp / "missing"),
                "--output",
                str(log),
                "--interval",
                "0.1",
                "--ready-file",
                str(ready),
                "--stop-file",
                str(self.tmp / "stop"),
            ],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertIn("REFUSE", result.stderr)
        self.assertFalse(log.exists())
        self.assertFalse(ready.exists())

    def test_summarize_rejects_empty_or_malformed(self) -> None:
        empty = self.tmp / "empty.jsonl"
        empty.write_text("", encoding="utf-8")
        proc = subprocess.run(
            [sys.executable, str(SAMPLER), "summarize", "--input", str(empty)],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(proc.returncode, 2)
        bad = self.tmp / "bad.jsonl"
        bad.write_text('{"elapsed_s": 0}\n', encoding="utf-8")
        proc2 = subprocess.run(
            [sys.executable, str(SAMPLER), "summarize", "--input", str(bad)],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(proc2.returncode, 2)
        self.assertIn("missing", proc2.stderr)


if __name__ == "__main__":
    unittest.main(verbosity=2)
