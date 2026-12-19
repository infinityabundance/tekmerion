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
    "research/axis-a/answer-self-containment.json",
    "research/axis-a/self-containment-admission-status.json",
    "research/axis-a/clean-provenance-status.json",
    "research/axis-a/template-provenance-rows.json",
    "research/axis-a/template-provenance.json",
    "research/axis-a/current-emission.csv",
    "research/axis-a/evidence-dimensions.csv",
    "research/axis-a/evidence-record-completeness.json",
    "research/axis-a/construction-exposure.json",
    "research/axis-a/disclosed-development-allowlist.json",
    "research/axis-a/sealed-reserve.json",
    "research/axis-a/sealed-reserve-spent.json",
    "research/sealed/reserve1/preregistration.json",
    "research/sealed/reserve2/preregistration.json",
    "research/sealed/reserve3/preregistration.json",
    "research/sealed/reserve3/attempt2/preregistration.json",
    "research/axis-a/bridge-dependencies.json",
    "research/axis-a/construction-records/hand-choices.csv",
    "research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json",
    "research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json",
    "research/axis-a/construction-records/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.construction.json",
    "research/axis-a/construction-records/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.construction.json",
    "research/axis-a/construction-records/x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT.construction.json",
    "research/axis-a/construction-records/x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT.construction.json",
    "research/axis-a/construction-records/x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT.construction.json",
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
        summary = json.loads(
            (ROOT / "research/axis-a/coverage-summary.json").read_text(encoding="utf-8")
        )
        self.assertEqual(m1["coverage"]["accepted"], summary["official_accepted"])
        self.assertEqual(m1["coverage"]["unsupported"], summary["unsupported"])
        self.assertEqual(
            sum(m1["emission"]["matches"].values()), m1["emission"]["rows"]
        )
        self.assertEqual(
            sum(m1["evidence"]["counts"]["independently_constructed"].values()),
            m1["evidence"]["rows"],
        )

    def test_strict_self_containment_headline_and_fail_closed(self):
        m = rd.derive_metrics(ROOT)
        strict = m["strict_self_containment"]
        self.assertEqual(strict["official_accepted_rows"], m["coverage"]["accepted"])
        self.assertEqual(strict["self_contained_accepted"], 246)
        self.assertEqual(strict["pending_repair_unbound"], 33)
        self.assertEqual(strict["strict_admission_eligible_rows"], 246)
        self.assertEqual(strict["strict_admission_ineligible_rows"], 33)
        self.assertEqual(
            strict["strict_headline"],
            "246 self-contained accepted + 33 pending repair",
        )
        self.assertEqual(strict["official_coverage_headline"], "279/898")
        row = [r for r in rd._metric_rows(m) if r[0].startswith("Strict self-containment")][0]
        self.assertIn("246 self-contained accepted + 33 pending repair", row[1])
        self.assertIn("existing rows", row[1] + row[2])

        with tempfile.TemporaryDirectory() as directory:
            tmp = make_temp_root(directory)
            path = tmp / "research/axis-a/self-containment-admission-status.json"
            obj = json.loads(path.read_text(encoding="utf-8"))
            obj["summary"]["pending_repair_unbound"] = 32
            path.write_text(json.dumps(obj), encoding="utf-8")
            with self.assertRaises(ValueError):
                rd.derive_metrics(tmp)
            result = run_script(tmp, "--check")
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("ERROR", result.stderr + result.stdout)

    def test_third_headline_clean_provenance_and_fail_closed(self):
        m = rd.derive_metrics(ROOT)
        clean = m["clean_provenance"]
        self.assertEqual(clean["count"], 1)
        self.assertEqual(
            clean["tasks"],
            ["x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT"],
        )
        self.assertIn("1 post-lock clean-provenance self-contained accepted", clean["headline"])
        self.assertEqual(clean["post_lock_rows_exact_boundary"], 3)
        self.assertEqual(clean["excluded_post_lock_rows"], 2)
        self.assertTrue(clean["separate_from_official_coverage"])
        self.assertTrue(clean["separate_from_strict_self_containment"])
        self.assertFalse(clean["independently_constructed_claim"])
        self.assertTrue(clean["goal_metric"])
        row = [
            r
            for r in rd._metric_rows(m)
            if r[0].startswith("Third headline: post-lock clean-provenance")
        ][0]
        self.assertIn("x86.bignum_deamont_p256_alt", row[1])
        self.assertIn("279 historical", row[1])
        self.assertIn("246 strict self-contained", row[1])
        self.assertIn("independent-construction", row[1])
        self.assertIn("post-lock-clean-provenance-self-contained-accepted", row[2])

        with tempfile.TemporaryDirectory() as directory:
            tmp = make_temp_root(directory)
            path = tmp / "research/axis-a/clean-provenance-status.json"
            obj = json.loads(path.read_text(encoding="utf-8"))
            obj["included_rows"] = []
            path.write_text(json.dumps(obj), encoding="utf-8")
            with self.assertRaises(ValueError):
                rd.derive_metrics(tmp)
            result = run_script(tmp, "--check")
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("ERROR", result.stderr + result.stdout)

        with tempfile.TemporaryDirectory() as directory:
            tmp = make_temp_root(directory)
            path = tmp / "research/axis-a/clean-provenance-status.json"
            obj = json.loads(path.read_text(encoding="utf-8"))
            obj["included_rows"][0]["origin_exposure_summary"] = "mixed"
            path.write_text(json.dumps(obj), encoding="utf-8")
            with self.assertRaises(ValueError):
                rd.derive_metrics(tmp)

    def test_canonical_values_match_ledgers(self):
        summary = json.loads(
            (ROOT / "research/axis-a/coverage-summary.json").read_text(encoding="utf-8")
        )
        m = rd.derive_metrics(ROOT)
        self.assertEqual(m["coverage"]["accepted"], summary["official_accepted"])
        self.assertEqual(m["coverage"]["unsupported"], summary["unsupported"])
        self.assertEqual(m["coverage"]["total"], summary["total"])
        self.assertEqual(
            summary["official_accepted"] + summary["unsupported"], summary["total"]
        )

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

    def test_reserve_spend_status_is_derived(self):
        m = rd.derive_metrics(ROOT)
        res = m["reserve"]
        spent = json.loads(
            (ROOT / "research/axis-a/sealed-reserve-spent.json").read_text(
                encoding="utf-8"
            )
        )
        self.assertEqual(res["spent_status"], "recorded")
        self.assertEqual(res["spent_count"], len(spent["spent"]))
        self.assertEqual(res["spent_tasks"], sorted(spent["spent"]))
        self.assertEqual(res["active_size"], spent["active_size"])
        self.assertEqual(
            res["active_task_list_sha256"], spent["active_task_list_sha256"]
        )
        self.assertEqual(res["archived_v1"], spent["archived_v1"])
        self.assertEqual(res["archived_v1_sha256"], spent["archived_v1_sha256"])
        self.assertEqual(res["archived_v1_ots"], spent["archived_v1_ots"])
        self.assertEqual(
            res["archived_v1_ots_sha256"], spent["archived_v1_ots_sha256"]
        )
        self.assertEqual(res["run_label"], spent["run_label"])
        self.assertEqual(res["preregistration"], spent["preregistration"])
        self.assertTrue(res["preregistration_present"])
        self.assertIn("sealed-reserve.json", res["source"])
        self.assertIn("sealed-reserve-spent.json", res["source"])
        row = [r for r in rd._metric_rows(m) if r[0] == "Sealed evaluation reserve"][0]
        self.assertIn("spent status recorded", row[1])
        self.assertNotIn("not recorded", row[1])
        self.assertIn(str(res["spent_count"]), row[1])
        self.assertIn("sealed-reserve.json", row[3])
        self.assertIn("sealed-reserve-spent.json", row[3])

    def test_missing_spent_manifest_falls_back(self):
        with tempfile.TemporaryDirectory() as directory:
            tmp = make_temp_root(directory)
            (tmp / "research/axis-a/sealed-reserve-spent.json").unlink()
            res = rd.derive_metrics(tmp)["reserve"]
            self.assertIn("not recorded", res["spent_status"])
            self.assertEqual(res["spent_count"], 0)
            self.assertEqual(res["sources"], ["research/axis-a/sealed-reserve.json"])

    def test_malformed_spent_manifest_is_flagged(self):
        with tempfile.TemporaryDirectory() as directory:
            tmp = make_temp_root(directory)
            path = tmp / "research/axis-a/sealed-reserve-spent.json"
            obj = json.loads(path.read_text(encoding="utf-8"))
            obj["active_size"] = obj["active_size"] - 1
            path.write_text(json.dumps(obj), encoding="utf-8")
            with self.assertRaises(ValueError):
                rd.derive_metrics(tmp)
            result = run_script(tmp, "--check")
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("ERROR", result.stderr + result.stdout)

    def test_check_detects_dashboard_json_drift(self):
        with tempfile.TemporaryDirectory() as directory:
            tmp = make_temp_root(directory)
            path = tmp / "research/dashboard.json"
            text = path.read_text(encoding="utf-8")
            accepted = rd.derive_metrics(tmp)["coverage"]["accepted"]
            target = f'"accepted": {accepted}'
            self.assertIn(target, text)
            path.write_text(
                text.replace(target, f'"accepted": {accepted - 1}', 1),
                encoding="utf-8",
            )
            result = run_script(tmp, "--check")
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("DRIFT", result.stderr + result.stdout)

    def test_check_detects_claims_block_drift(self):
        with tempfile.TemporaryDirectory() as directory:
            tmp = make_temp_root(directory)
            path = tmp / "research/CLAIMS.md"
            text = path.read_text(encoding="utf-8")
            metrics = rd.derive_metrics(tmp)
            accepted = metrics["coverage"]["accepted"]
            total = metrics["coverage"]["total"]
            target = f"{accepted} / {total}"
            self.assertIn(target, text)
            path.write_text(
                text.replace(target, f"{accepted - 1} / {total}", 1),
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
            indep = rd.derive_metrics(tmp)["evidence"]["counts"][
                "independently_constructed"
            ]
            target = (
                f"yes = 0, no = {indep['no']}, unknown = {indep['unknown']}"
            )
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
            summary["official_accepted"] = summary["official_accepted"] - 1
            path.write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
            result = run_script(tmp, "--check")
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("ERROR", result.stderr + result.stdout)


if __name__ == "__main__":
    unittest.main()
