#!/usr/bin/env python3
"""Tests for the existing-row strict self-containment gate (T11.119.4).

Covers:
* exact 246/33 strict counts derived from committed inputs;
* per-row strict eligibility (33 pending rows not eligible, 246 eligible);
* the fail-closed gate refusing pending/adversarial rows;
* count/mismatch/missing-input failures;
* deterministic ``--write`` / ``--check`` on a template root;
* dashboard / CLAIMS integration and the evidence-dimensions hook;
* no mutation of coverage or evidence files.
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

import evidence_dimensions as ed  # noqa: E402
import self_containment_status as scs  # noqa: E402

TOOL = ROOT / "tools" / "self_containment_status.py"
TASK_SELF = "arm.bignum_add.BIGNUM_ADD_CORRECT"
TASK_PENDING = "arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT"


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
        scs.COVERAGE_REL,
        scs.SCANNER_REPORT_REL,
        scs.ALLOWLIST_REL,
    ):
        target = tmp / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(ROOT / rel, target)
    return tmp


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


class SelfContainmentStatusTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.report = scs.derive_status(ROOT)
        cls.summary = cls.report["summary"]
        cls.rows = {row["task"]: row for row in cls.report["rows"]}

    def test_exact_counts_and_strict_headline(self):
        s = self.summary
        self.assertEqual(s["official_accepted_rows"], 279)
        self.assertEqual(s["self_contained_accepted"], 246)
        self.assertEqual(s["pending_repair_unbound"], 33)
        self.assertEqual(s["strict_admission_eligible_rows"], 246)
        self.assertEqual(s["strict_admission_ineligible_rows"], 33)
        self.assertEqual(s["distinct_unbound_identifiers"], 12)
        self.assertEqual(s["unbound_identifier_occurrences"], 37)
        self.assertEqual(
            s["strict_headline"], "246 self-contained accepted + 33 pending repair"
        )
        self.assertEqual(s["official_coverage"]["headline"], "279/898")
        self.assertTrue(self.report["separate_from_official_coverage"])
        self.assertFalse(self.report["coverage_mutated"])
        self.assertEqual(len(self.report["rows"]), 279)
        self.assertEqual(self.rows[TASK_SELF]["strict_admission_eligible"], True)
        self.assertEqual(self.rows[TASK_PENDING]["strict_admission_eligible"], False)
        self.assertIn("mmlemma", self.rows[TASK_PENDING]["unbound_identifiers"])

    def test_per_row_strict_eligibility(self):
        eligible = [r for r in self.report["rows"] if r["strict_admission_eligible"]]
        pending = [r for r in self.report["rows"] if not r["strict_admission_eligible"]]
        self.assertEqual(len(eligible), 246)
        self.assertEqual(len(pending), 33)
        for row in eligible:
            self.assertEqual(row["classification"], scs.CLASS_SELF_CONTAINED)
            self.assertEqual(row["status"], "self_contained")
            self.assertEqual(row["pending_repair"], False)
            self.assertEqual(row["unbound_identifiers"], [])
            self.assertEqual(row["unbound_count"], 0)
        for row in pending:
            self.assertEqual(row["classification"], scs.CLASS_PENDING_REPAIR)
            self.assertEqual(row["status"], "unbound")
            self.assertEqual(row["pending_repair"], True)
            self.assertTrue(row["unbound_identifiers"])
            self.assertEqual(row["unbound_count"], len(row["unbound_identifiers"]))
            self.assertIs(row["strict_admission_eligible"], False)
        self.assertFalse(
            any(
                r["strict_admission_eligible"]
                and r["status"] != "self_contained"
                for r in self.report["rows"]
            )
        )

    def test_gate_accepts_self_contained_and_refuses_pending_adversarial(self):
        self.assertIs(
            scs.require_self_contained(self.rows[TASK_SELF]), self.rows[TASK_SELF]
        )
        pending = self.rows[TASK_PENDING]
        with self.assertRaises(scs.StrictAdmissionRefused):
            scs.require_self_contained(pending)
        forged = dict(pending)
        forged["strict_admission_eligible"] = True
        with self.assertRaises(scs.StrictAdmissionRefused):
            scs.require_self_contained(forged)
        forged2 = dict(pending)
        forged2["classification"] = scs.CLASS_SELF_CONTAINED
        with self.assertRaises(scs.StrictAdmissionRefused):
            scs.require_self_contained(forged2)
        forged3 = dict(pending)
        forged3["status"] = "self_contained"
        forged3["unbound_identifiers"] = []
        forged3["unbound_count"] = 0
        with self.assertRaises(scs.StrictAdmissionRefused):
            scs.require_self_contained(forged3)
        self.assertFalse(scs.is_strict_admission_eligible(None))
        self.assertFalse(scs.is_strict_admission_eligible({"task": "x"}))
        self.assertEqual(scs.require_self_contained(self.rows[TASK_SELF])["task"], TASK_SELF)

    def test_mismatch_and_missing_inputs_fail_closed(self):
        with tempfile.TemporaryDirectory() as td:
            tmp = make_fixture(Path(td))
            scanner_path = tmp / scs.SCANNER_REPORT_REL
            original = json.loads(scanner_path.read_text(encoding="utf-8"))

            # Missing scanner row
            broken = json.loads(json.dumps(original))
            broken["rows"] = broken["rows"][1:]
            scanner_path.write_text(json.dumps(broken), encoding="utf-8")
            with self.assertRaises(scs.StatusError):
                scs.derive_status(tmp)
            scanner_path.write_text(json.dumps(original), encoding="utf-8")

            # Unclassified status
            broken = json.loads(json.dumps(original))
            broken["rows"][0]["status"] = "mystery"
            scanner_path.write_text(json.dumps(broken), encoding="utf-8")
            with self.assertRaises(scs.StatusError):
                scs.derive_status(tmp)
            scanner_path.write_text(json.dumps(original), encoding="utf-8")

            # Changed class counts (consistent internal flip to 245/34)
            broken = json.loads(json.dumps(original))
            row = next(r for r in broken["rows"] if r["status"] == "self_contained")
            row["status"] = "unbound"
            row["unbound_count"] = 1
            row["unbound_identifiers"] = [
                {
                    "name": "mmlemma",
                    "class": "unbound-proof-local",
                    "occurrences": 1,
                    "first_line": 1,
                }
            ]
            broken["summary"]["self_contained_rows"] -= 1
            broken["summary"]["unbound_rows"] += 1
            scanner_path.write_text(json.dumps(broken), encoding="utf-8")
            with self.assertRaises(scs.StatusError):
                scs.derive_status(tmp)
            scanner_path.write_text(json.dumps(original), encoding="utf-8")

            # Coverage change without scanner refresh (hash/count mismatch)
            cov_path = tmp / scs.COVERAGE_REL
            cov_text = cov_path.read_text(encoding="utf-8")
            cov_path.write_text(
                cov_text.replace('"official_accepted"', '"unsupported"', 1),
                encoding="utf-8",
            )
            with self.assertRaises(scs.StatusError):
                scs.derive_status(tmp)

        with tempfile.TemporaryDirectory() as td:
            tmp = make_fixture(Path(td))
            (tmp / scs.SCANNER_REPORT_REL).unlink()
            with self.assertRaises(scs.StatusError):
                scs.derive_status(tmp)
            proc = run_tool(tmp, "--check")
            self.assertEqual(proc.returncode, 2)
            self.assertIn("REFUSED", proc.stderr)

        with tempfile.TemporaryDirectory() as td:
            tmp = make_fixture(Path(td))
            allow = tmp / scs.ALLOWLIST_REL
            allow.write_text(allow.read_text(encoding="utf-8") + " ", encoding="utf-8")
            with self.assertRaises(scs.StatusError):
                scs.derive_status(tmp)

    def test_write_check_deterministic_and_detects_drift(self):
        with tempfile.TemporaryDirectory() as td:
            tmp = make_fixture(Path(td))
            first = run_tool(tmp, "--write")
            self.assertEqual(first.returncode, 0, first.stdout + first.stderr)
            self.assertIn("246 self-contained accepted + 33 pending repair", first.stdout)
            json_path = tmp / scs.REPORT_JSON_REL
            md_path = tmp / scs.REPORT_MD_REL
            self.assertTrue(json_path.is_file())
            self.assertTrue(md_path.is_file())
            j1 = json_path.read_bytes()
            m1 = md_path.read_bytes()
            second = run_tool(tmp, "--write")
            self.assertEqual(second.returncode, 0, second.stdout + second.stderr)
            self.assertEqual(json_path.read_bytes(), j1)
            self.assertEqual(md_path.read_bytes(), m1)
            check = run_tool(tmp, "--check")
            self.assertEqual(check.returncode, 0, check.stdout + check.stderr)
            self.assertIn("self_containment_status: OK", check.stdout)
            self.assertIn("246 self-contained accepted + 33 pending repair", check.stdout)
            md_path.write_text(md_path.read_text(encoding="utf-8") + "drift\n", encoding="utf-8")
            drift = run_tool(tmp, "--check")
            self.assertEqual(drift.returncode, 1)
            self.assertIn("DRIFT", drift.stderr)

    def test_evidence_dimensions_hook_refuses_pending_existing_row(self):
        pending = self.rows[TASK_PENDING]
        answer = ROOT / pending["answer_path"]
        query = ROOT / pending["query_path"]
        self.assertTrue(
            scs.strict_gate_problem(TASK_PENDING, root=ROOT).startswith(
                "self_containment:strict-status-refused:"
            )
        )
        self.assertEqual(scs.strict_gate_problem(TASK_SELF, root=ROOT), "")
        self.assertEqual(scs.strict_gate_problem("arm.new.NEW_CORRECT", root=ROOT), "")
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            self.assertIn(
                "status-report-unavailable",
                scs.strict_gate_problem(TASK_PENDING, root=tmp),
            )
            safe_answer = tmp / "answer.fed"
            safe_query = tmp / "statement.txt"
            safe_answer.write_text("(fun g -> g)\n", encoding="utf-8")
            safe_query.write_text("`!x. x = x`\n", encoding="utf-8")
            # Live bytes are self-contained, but the existing pending task is
            # still refused by the strict status gate.
            problems = ed._self_containment_problems(
                TASK_PENDING, str(safe_answer), str(safe_query)
            )
            self.assertTrue(
                any(p.startswith("self_containment:strict-status-refused:") for p in problems),
                problems,
            )
            live_problems = ed._self_containment_problems(
                TASK_PENDING, str(answer), str(query)
            )
            self.assertTrue(
                any(p.startswith("self_containment:unbound:") for p in live_problems),
                live_problems,
            )
            self.assertTrue(
                any(p.startswith("self_containment:strict-status-refused:") for p in live_problems),
                live_problems,
            )

    def test_dashboard_claims_and_committed_reports(self):
        dash = json.loads((ROOT / "research/dashboard.json").read_text(encoding="utf-8"))
        strict = dash["strict_self_containment"]
        self.assertEqual(strict["self_contained_accepted"], 246)
        self.assertEqual(strict["pending_repair_unbound"], 33)
        self.assertEqual(
            strict["strict_headline"], "246 self-contained accepted + 33 pending repair"
        )
        headline = "246 self-contained accepted + 33 pending repair"
        self.assertIn(headline, (ROOT / "research/DASHBOARD.md").read_text(encoding="utf-8"))
        claims = (ROOT / "research/CLAIMS.md").read_text(encoding="utf-8")
        self.assertIn(headline, claims)
        self.assertIn("279 / 898", claims)
        check = subprocess.run(
            [sys.executable, str(ROOT / "tools" / "research_dashboard.py"), "--check"],
            cwd=str(ROOT),
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(check.returncode, 0, check.stdout + check.stderr)
        status_check = run_tool(ROOT, "--check")
        self.assertEqual(status_check.returncode, 0, status_check.stdout + status_check.stderr)

    def test_no_mutation_of_coverage_or_evidence_inputs(self):
        protected = [
            "research/axis-a/coverage.csv",
            "research/axis-a/coverage-summary.json",
            "research/axis-a/evidence-dimensions.csv",
            "research/axis-a/evidence-record-completeness.json",
            "research/axis-a/answer-self-containment.json",
        ]
        before = {rel: sha256_file(ROOT / rel) for rel in protected}
        scs.derive_status(ROOT)
        scs.strict_gate_problem(TASK_PENDING, root=ROOT)
        proc = run_tool(ROOT, "--check")
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        after = {rel: sha256_file(ROOT / rel) for rel in protected}
        self.assertEqual(before, after)


if __name__ == "__main__":
    unittest.main()
