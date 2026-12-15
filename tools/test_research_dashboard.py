#!/usr/bin/env python3
"""Tests for tools/research_dashboard.py (T11.105.3).

Covers:
* deterministic rendering (two runs byte-identical);
* regeneration on a copied tree leaves committed outputs unchanged;
* --check passes on the committed tree;
* drift in dashboard.json, the generated CLAIMS block, CLAIMS current prose,
  or the canonical ledger is detected with a non-zero exit.
"""

from __future__ import annotations

import importlib.util
import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "tools" / "research_dashboard.py"


def load_module():
    spec = importlib.util.spec_from_file_location("research_dashboard", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


rd = load_module()

COPY_FILES = [
    "research/axis-a/coverage-summary.json",
    "research/axis-a/coverage.csv",
    "research/axis-a/current-emission.csv",
    "research/axis-a/evidence-dimensions.csv",
    "research/axis-a/evidence-record-completeness.json",
    "research/axis-a/construction-exposure.json",
    "research/axis-a/disclosed-development-allowlist.json",
    "research/axis-a/sealed-reserve.json",
    "research/axis-a/bridge-dependencies.json",
    "research/axis-a/construction-records/hand-choices.csv",
    "research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json",
    "research/axis-a/construction-records/schema.json",
    "TODO.md",
    "research/DASHBOARD.md",
    "research/dashboard.json",
    "research/CLAIMS.md",
]


def make_temp_root(directory: str) -> Path:
    tmp = Path(directory)
    for rel in COPY_FILES:
        source = ROOT / rel
        target = tmp / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source, target)
    return tmp


def run_script(root: Path, *args: str) -> subprocess.CompletedProcess:
    return subprocess.run(
        [sys.executable, str(SCRIPT), "--root", str(root), *args],
        capture_output=True,
        text=True,
        cwd=str(ROOT),
    )


class ResearchDashboardTests(unittest.TestCase):
    def test_rendering_is_deterministic_and_relative(self):
        m1 = rd.derive_metrics(ROOT)
        m2 = rd.derive_metrics(ROOT)
        self.assertEqual(
            rd.render_dashboard(m1), rd.render_dashboard(m2)
        )
        self.assertEqual(rd.render_json(m1), rd.render_json(m2))
        self.assertEqual(rd.render_claims_block(m1), rd.render_claims_block(m2))
        rendered = (
            rd.render_dashboard(m1) + rd.render_json(m1) + rd.render_claims_block(m1)
        )
        self.assertNotIn(str(ROOT), rendered)
        self.assertEqual(m1["coverage"]["accepted"], 272)
        self.assertEqual(m1["coverage"]["unsupported"], 626)
        self.assertEqual(m1["emission"]["matches"], {"no": 46, "yes": 226})
        self.assertEqual(
            m1["evidence"]["counts"]["independently_constructed"],
            {"no": 45, "unknown": 227},
        )

    def test_canonical_values_match_ledgers(self):
        summary = json.loads(
            (ROOT / "research/axis-a/coverage-summary.json").read_text(encoding="utf-8")
        )
        m = rd.derive_metrics(ROOT)
        self.assertEqual(m["coverage"]["accepted"], summary["official_accepted"])
        self.assertEqual(m["coverage"]["unsupported"], summary["unsupported"])
        self.assertEqual(m["coverage"]["total"], summary["total"])
        self.assertEqual(summary["official_accepted"], 272)
        self.assertEqual(summary["unsupported"], 626)

    def test_committed_dashboard_and_json_are_current(self):
        m = rd.derive_metrics(ROOT)
        self.assertEqual(
            (ROOT / "research/DASHBOARD.md").read_text(encoding="utf-8"),
            rd.render_dashboard(m),
        )
        self.assertEqual(
            (ROOT / "research/dashboard.json").read_text(encoding="utf-8"),
            rd.render_json(m),
        )
        claims = (ROOT / "research/CLAIMS.md").read_text(encoding="utf-8")
        self.assertIn(rd.render_claims_block(m), claims)
        result = run_script(ROOT, "--check")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("research_dashboard: OK", result.stdout)

    def test_write_twice_is_byte_identical_on_copy(self):
        with tempfile.TemporaryDirectory() as directory:
            tmp = make_temp_root(directory)
            committed = {
                rel: (tmp / rel).read_bytes()
                for rel in (
                    "research/DASHBOARD.md",
                    "research/dashboard.json",
                    "research/CLAIMS.md",
                )
            }
            first = run_script(tmp)
            self.assertEqual(first.returncode, 0, first.stdout + first.stderr)
            after_first = {rel: (tmp / rel).read_bytes() for rel in committed}
            second = run_script(tmp)
            self.assertEqual(second.returncode, 0, second.stdout + second.stderr)
            after_second = {rel: (tmp / rel).read_bytes() for rel in committed}
            self.assertEqual(after_first, after_second)
            self.assertEqual(after_second, committed)
            check = run_script(tmp, "--check")
            self.assertEqual(check.returncode, 0, check.stdout + check.stderr)

    def test_check_detects_dashboard_json_drift(self):
        with tempfile.TemporaryDirectory() as directory:
            tmp = make_temp_root(directory)
            path = tmp / "research/dashboard.json"
            text = path.read_text(encoding="utf-8")
            self.assertIn('"accepted": 272', text)
            path.write_text(text.replace('"accepted": 272', '"accepted": 271', 1), encoding="utf-8")
            result = run_script(tmp, "--check")
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("DRIFT", result.stderr + result.stdout)

    def test_check_detects_claims_block_drift(self):
        with tempfile.TemporaryDirectory() as directory:
            tmp = make_temp_root(directory)
            path = tmp / "research/CLAIMS.md"
            text = path.read_text(encoding="utf-8")
            self.assertIn("272 / 898 (30.29%)", text)
            path.write_text(
                text.replace("272 / 898 (30.29%)", "271 / 898 (30.29%)", 1),
                encoding="utf-8",
            )
            result = run_script(tmp, "--check")
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("DRIFT", result.stderr + result.stdout)

    def test_check_detects_claims_prose_drift(self):
        with tempfile.TemporaryDirectory() as directory:
            tmp = make_temp_root(directory)
            path = tmp / "research/CLAIMS.md"
            text = path.read_text(encoding="utf-8")
            target = "yes = 0, no = 45, unknown = 227"
            self.assertIn(target, text)
            path.write_text(
                text.replace(target, "yes = 0, no = 44, unknown = 211", 1),
                encoding="utf-8",
            )
            result = run_script(tmp, "--check")
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("DRIFT", result.stderr + result.stdout)

    def test_check_detects_corrupted_canonical_ledger(self):
        with tempfile.TemporaryDirectory() as directory:
            tmp = make_temp_root(directory)
            path = tmp / "research/axis-a/coverage-summary.json"
            summary = json.loads(path.read_text(encoding="utf-8"))
            summary["official_accepted"] = 271
            path.write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
            result = run_script(tmp, "--check")
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("ERROR", result.stderr + result.stdout)


if __name__ == "__main__":
    unittest.main()
