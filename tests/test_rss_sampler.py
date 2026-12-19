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
        done = self.tmp / "done"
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
                "--done-file",
                str(done),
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
        self.assertTrue(done.is_file(), "done handshake file was not written")
        self.assertEqual(done.read_text(encoding="utf-8").strip(), "done rc=0")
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

    def test_large_rss_and_long_span_preserved(self) -> None:
        cg = self.tmp / "cg_large"
        cg.mkdir()
        big = 24_696_061_952  # 23 GiB, above 2^34
        (cg / "memory.current").write_text(f"{big}\n", encoding="utf-8")
        (cg / "memory.peak").write_text(f"{big}\n", encoding="utf-8")
        log = self.tmp / "large.jsonl"
        ready = self.tmp / "large.ready"
        stop = self.tmp / "large.stop"
        done = self.tmp / "large.done"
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
                "0.05",
                "--ready-file",
                str(ready),
                "--stop-file",
                str(stop),
                "--done-file",
                str(done),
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
                time.sleep(0.01)
            self.assertTrue(ready.exists(), "sampler did not become ready")
            time.sleep(0.12)
            stop.write_text("stop\n", encoding="utf-8")
            out, err = proc.communicate(timeout=10)
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.communicate(timeout=5)
        self.assertEqual(proc.returncode, 0, err)
        records = [json.loads(l) for l in log.read_text(encoding="utf-8").splitlines() if l.strip()]
        self.assertGreaterEqual(len(records), 2, records)
        self.assertTrue(all(r["memory_current_bytes"] == big for r in records))
        self.assertTrue(all(r["memory_peak_bytes"] == big for r in records))
        # Long-run summary (8 hours, >23 GiB values) keeps exact integer peaks
        # and finite slopes without overflow or truncation.
        long_log = self.tmp / "long.jsonl"
        lines = []
        for i in range(5):
            lines.append(
                json.dumps(
                    {
                        "elapsed_s": float(i * 7200),
                        "epoch_s": 1_800_000_000.0 + i * 7200,
                        "memory_current_bytes": big + i * 1024 * 1024,
                        "memory_peak_bytes": big + i * 1024 * 1024,
                        "sample_index": i,
                    },
                    sort_keys=True,
                )
            )
        long_log.write_text("\n".join(lines) + "\n", encoding="utf-8")
        summary_proc = subprocess.run(
            [sys.executable, str(SAMPLER), "summarize", "--input", str(long_log)],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(summary_proc.returncode, 0, summary_proc.stderr)
        summary = json.loads(summary_proc.stdout)
        self.assertEqual(summary["span_s"], 28800.0)
        self.assertEqual(summary["min_bytes"], big)
        self.assertEqual(summary["max_bytes"], big + 4 * 1024 * 1024)
        self.assertEqual(summary["max_peak_bytes"], big + 4 * 1024 * 1024)
        self.assertGreater(summary["overall_slope_bytes_per_s"], 0)
        self.assertGreaterEqual(summary["n_samples"], 5)

    def test_malformed_cgroup_and_unwritable_output_refuse(self) -> None:
        for name, contents in (("nonnumeric", "oops\n"), ("negative", "-1\n"), ("empty", "")):
            cg = self.tmp / f"cg_{name}"
            cg.mkdir()
            (cg / "memory.current").write_text(contents, encoding="utf-8")
            log = self.tmp / f"{name}.jsonl"
            ready = self.tmp / f"{name}.ready"
            result = subprocess.run(
                [
                    sys.executable,
                    str(SAMPLER),
                    "sample",
                    "--cgroup-dir",
                    str(cg),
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
        cg = self.tmp / "cg_ok"
        cg.mkdir()
        (cg / "memory.current").write_text("123\n", encoding="utf-8")
        result = subprocess.run(
            [
                sys.executable,
                str(SAMPLER),
                "sample",
                "--cgroup-dir",
                str(cg),
                "--output",
                str(self.tmp / "no-such-dir" / "rss.jsonl"),
                "--interval",
                "0.1",
                "--ready-file",
                str(self.tmp / "unwritable.ready"),
                "--stop-file",
                str(self.tmp / "stop"),
            ],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertIn("REFUSE", result.stderr)
        self.assertFalse((self.tmp / "unwritable.ready").exists())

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
        for name, bad_line in (
            ("negative", '{"elapsed_s":0,"epoch_s":1,"memory_current_bytes":-5}\n'),
            ("nonnumeric", '{"elapsed_s":0,"epoch_s":1,"memory_current_bytes":"big"}\n'),
            ("nan", '{"elapsed_s":NaN,"epoch_s":1,"memory_current_bytes":5}\n'),
            ("bad_peak", '{"elapsed_s":0,"epoch_s":1,"memory_current_bytes":5,"memory_peak_bytes":-1}\n'),
        ):
            bad2 = self.tmp / f"bad_{name}.jsonl"
            bad2.write_text(bad_line, encoding="utf-8")
            p = subprocess.run(
                [sys.executable, str(SAMPLER), "summarize", "--input", str(bad2)],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(p.returncode, 2, (name, p.stderr))
            self.assertIn("rss_sampler: cannot summarize", p.stderr)


if __name__ == "__main__":
    unittest.main(verbosity=2)
