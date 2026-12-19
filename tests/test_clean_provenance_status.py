#!/usr/bin/env python3
"""Tests for the third headline clean-provenance status (T11.120.5).

Covers:
* exact counts, inclusion rule, included row and post-lock exclusions;
* deterministic ``--write`` / ``--check`` on a template root;
* fail-closed missing/malformed inputs;
* drift detection;
* dashboard / CLAIMS integration;
* no mutation of coverage/admission/answer inputs.
"""

from __future__ import annotations

import hashlib
import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

import clean_provenance_status as cps  # noqa: E402

TOOL = ROOT / "tools" / "clean_provenance_status.py"
TASK_INCLUDED = "x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT"
TASK_EXCLUDED_MIXED = "x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT"


def run_tool(root: Path, *args: str) -> subprocess.CompletedProcess:
    return subprocess.run(
        [sys.executable, str(TOOL), "--root", str(root), *args],
        cwd=str(ROOT),
        capture_output=True,
        text=True,
        check=False,
    )


def make_fixture(tmp: Path) -> Path:
    for rel in (
        cps.COVERAGE_REL,
        cps.ROWS_REL,
        cps.MAP_REL,
        cps.SCANNER_REPORT_REL,
        cps.STRICT_STATUS_REL,
        cps.REPORT_JSON_REL,
        cps.REPORT_MD_REL,
        "research/decisions/0002-constructor-development-without-human-proofs.md",
    ):
        target = tmp / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(ROOT / rel, target)
    shutil.copytree(
        ROOT / "research/axis-a/construction-records",
        tmp / "research/axis-a/construction-records",
    )
    return tmp


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


class CleanProvenanceStatusTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.report = cps.derive_status(ROOT)
        cls.counts = cls.report["counts"]
        cls.by_task = {r["task"]: r for r in cls.report["included_rows"]}

    def test_exact_counts_and_third_headline(self):
        c = self.counts
        self.assertEqual(c["official_accepted_rows"], 279)
        self.assertEqual(c["strict_self_contained_accepted"], 246)
        self.assertEqual(c["strict_pending_repair"], 33)
        self.assertEqual(c["post_lock_rows_exact_boundary"], 3)
        self.assertEqual(c["included_rows"], 1)
        self.assertEqual(c["excluded_post_lock_rows"], 2)
        self.assertEqual(c["unmatched_rows_classified"], 171)
        self.assertEqual(c["unmatched_rows_unresolved"], 0)
        self.assertEqual(self.report["schema"], cps.SCHEMA)
        self.assertEqual(self.report["rule"]["id"], cps.RULE_ID)
        self.assertTrue(self.report["separate_from_official_coverage"])
        self.assertTrue(self.report["separate_from_strict_self_containment"])
        self.assertFalse(self.report["independently_constructed_claim"])
        self.assertTrue(self.report["goal_metric"])
        self.assertFalse(self.report["coverage_mutated"])
        self.assertEqual(self.report["lock"]["commit"], "84b59dba7e3a9e0da6092d7e91d288789f340dd4")
        self.assertEqual(self.report["lock"]["timestamp"], "2026-12-16T10:42:19Z")
        self.assertEqual(
            self.report["third_headline"]["tasks"], [TASK_INCLUDED]
        )
        self.assertIn(
            "1 post-lock clean-provenance self-contained accepted",
            self.report["headline"],
        )
        self.assertEqual(list(self.by_task), [TASK_INCLUDED])

    def test_included_row_and_exclusions(self):
        row = self.by_task[TASK_INCLUDED]
        self.assertEqual(row["origin_exposure_summary"], "post-lock-no-human-proof-recorded")
        self.assertEqual(row["origin_exposure_classes"], ["post-lock-no-human-proof-recorded"])
        self.assertEqual(row["self_contained_status"], "self_contained")
        self.assertIs(row["strict_admission_eligible"], True)
        self.assertEqual(row["construction_lock_relation"], "post-lock")
        self.assertEqual(
            row["construction_receipt"], "research/receipts/xcii682-deamont-admission.md"
        )
        self.assertEqual(row["construction_record_exposure_class"], "development-exposed")
        self.assertEqual(row["construction_record_human_proof_consulted"], "no")
        excluded = {r["task"]: r for r in self.report["excluded_post_lock_rows"]}
        self.assertEqual(
            set(excluded),
            {
                "x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT",
                "x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT",
            },
        )
        self.assertTrue(
            any("mixed" in reason for reason in excluded[TASK_EXCLUDED_MIXED]["exclusion_reasons"])
        )
        self.assertTrue(
            any(
                "consulted-proof-derived" in reason
                for reason in excluded[TASK_EXCLUDED_MIXED]["exclusion_reasons"]
            )
        )
        sens = self.report["lock_boundary_sensitivity"]
        self.assertEqual(sens["post_lock_rows"], 5)
        self.assertEqual(sens["included_rows"], 1)
        self.assertEqual(sens["excluded_rows"], 4)
        cal_tasks = {r["task"] for r in sens["calendar_excluded"]}
        self.assertIn(TASK_EXCLUDED_MIXED, cal_tasks)
        self.assertIn(
            "x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT", cal_tasks
        )

    def test_write_check_deterministic_and_detects_drift(self):
        with tempfile.TemporaryDirectory() as td:
            tmp = make_fixture(Path(td))
            first = run_tool(tmp, "--write")
            self.assertEqual(first.returncode, 0, first.stdout + first.stderr)
            self.assertIn("included=1", first.stdout)
            self.assertIn(TASK_INCLUDED, first.stdout)
            json_path = tmp / cps.REPORT_JSON_REL
            md_path = tmp / cps.REPORT_MD_REL
            j1 = json_path.read_bytes()
            m1 = md_path.read_bytes()
            second = run_tool(tmp, "--write")
            self.assertEqual(second.returncode, 0, second.stdout + second.stderr)
            self.assertEqual(json_path.read_bytes(), j1)
            self.assertEqual(md_path.read_bytes(), m1)
            check = run_tool(tmp, "--check")
            self.assertEqual(check.returncode, 0, check.stdout + check.stderr)
            self.assertIn("clean_provenance_status: OK", check.stdout)
            self.assertIn("included=1", check.stdout)
            md_path.write_text(md_path.read_text(encoding="utf-8") + "drift\n", encoding="utf-8")
            drift = run_tool(tmp, "--check")
            self.assertEqual(drift.returncode, 1)
            self.assertIn("DRIFT", drift.stderr)

    def test_fail_closed_on_missing_or_malformed_inputs(self):
        with tempfile.TemporaryDirectory() as td:
            tmp = make_fixture(Path(td))
            (tmp / cps.SCANNER_REPORT_REL).unlink()
            with self.assertRaises(cps.StatusError):
                cps.derive_status(tmp)
            proc = run_tool(tmp, "--check")
            self.assertEqual(proc.returncode, 2)
            self.assertIn("REFUSED", proc.stderr)

        with tempfile.TemporaryDirectory() as td:
            tmp = make_fixture(Path(td))
            path = tmp / cps.ROWS_REL
            obj = json.loads(path.read_text(encoding="utf-8"))
            obj["rows"] = obj["rows"][1:]
            path.write_text(json.dumps(obj), encoding="utf-8")
            with self.assertRaises(cps.StatusError):
                cps.derive_status(tmp)

        with tempfile.TemporaryDirectory() as td:
            tmp = make_fixture(Path(td))
            path = tmp / cps.ROWS_REL
            obj = json.loads(path.read_text(encoding="utf-8"))
            obj["scope"]["lock"]["history_status"] = "unknown"
            path.write_text(json.dumps(obj), encoding="utf-8")
            with self.assertRaises(cps.StatusError):
                cps.derive_status(tmp)

        with tempfile.TemporaryDirectory() as td:
            tmp = make_fixture(Path(td))
            path = tmp / cps.SCANNER_REPORT_REL
            obj = json.loads(path.read_text(encoding="utf-8"))
            row = next(r for r in obj["rows"] if r["task"] == TASK_INCLUDED)
            row["status"] = "unbound"
            row["unbound_identifiers"] = [{"name": "x", "occurrences": 1}]
            path.write_text(json.dumps(obj), encoding="utf-8")
            report = cps.derive_status(tmp)
            self.assertEqual(report["counts"]["included_rows"], 0)
            self.assertEqual(report["counts"]["excluded_post_lock_rows"], 3)

    def test_no_mutation_of_protected_inputs(self):
        protected = [
            "research/axis-a/coverage.csv",
            "research/axis-a/coverage-summary.json",
            "research/axis-a/answer-self-containment.json",
            "research/axis-a/self-containment-admission-status.json",
            "research/axis-a/template-provenance-rows.json",
            "research/axis-a/template-provenance.json",
            "research/axis-a/evidence-dimensions.csv",
        ]
        before = {rel: sha256_file(ROOT / rel) for rel in protected}
        cps.derive_status(ROOT)
        proc = run_tool(ROOT, "--check")
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        after = {rel: sha256_file(ROOT / rel) for rel in protected}
        self.assertEqual(before, after)

    def test_dashboard_claims_and_committed_reports(self):
        dash = json.loads((ROOT / "research/dashboard.json").read_text(encoding="utf-8"))
        clean = dash["clean_provenance"]
        self.assertEqual(clean["count"], 1)
        self.assertEqual(clean["tasks"], [TASK_INCLUDED])
        self.assertIn(
            "1 post-lock clean-provenance self-contained accepted",
            clean["headline"],
        )
        self.assertTrue(clean["separate_from_official_coverage"])
        self.assertTrue(clean["separate_from_strict_self_containment"])
        self.assertFalse(clean["independently_constructed_claim"])
        self.assertTrue(clean["goal_metric"])
        headline = "1 post-lock clean-provenance self-contained accepted"
        self.assertIn(headline, (ROOT / "research/DASHBOARD.md").read_text(encoding="utf-8"))
        claims = (ROOT / "research/CLAIMS.md").read_text(encoding="utf-8")
        self.assertIn(headline, claims)
        self.assertIn("246 self-contained accepted + 33 pending repair", claims)
        self.assertIn("279 / 898", claims)
        dash_check = subprocess.run(
            [sys.executable, str(ROOT / "tools" / "research_dashboard.py"), "--check"],
            cwd=str(ROOT),
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(dash_check.returncode, 0, dash_check.stdout + dash_check.stderr)
        tool_check = run_tool(ROOT, "--check")
        self.assertEqual(tool_check.returncode, 0, tool_check.stdout + tool_check.stderr)


if __name__ == "__main__":
    unittest.main()
