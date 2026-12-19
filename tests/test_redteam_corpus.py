#!/usr/bin/env python3
"""Permanent adversarial-corpus refusal regression tests (T11.119.12).

Runs ``tools/redteam_corpus.py`` in temporary fixtures only (no network, no
kernel, no cargo/HOL/OCaml compile, no tracked repository writes) and asserts
that every reviewer-listed category has at least one genuinely executed,
fail-closed refusal, that the 12-category coverage matrix is complete and
deterministic, and that the committed generated report is byte-reproducible via
``--check`` and under the 8 MiB blob limit.
"""

from __future__ import annotations

import hashlib
import json
import subprocess
import sys
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TOOLS = REPO / "tools"
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

import redteam_corpus as rc  # noqa: E402

REPORT_JSON = REPO / rc.REPORT_JSON_REL
REPORT_MD = REPO / rc.REPORT_MD_REL
MAX_BLOB_BYTES = 8 * 1024 * 1024

REQUIRED_ATTACKS = {
    "modified_theorem_statement": [
        "mt-binding-modified-query",
        "mt-statement-dimension-adjudicated-mismatch",
    ],
    "substituted_machine_artifact": [
        "sm-capture-substituted-object",
        "sm-artifact-binding-sha256-mismatch",
    ],
    "contaminated_snapshot": [
        "cs-snapshot-layer-object-tampered",
        "cs-snapshot-manifest-tampered",
    ],
    "missing_mathematical_premise": [
        "mp-layer-requires-missing-assumption",
        "mp-expected-statement-row-missing",
    ],
    "forged_certificate": [
        "fc-bundle-forged-certificate-anchor",
        "fc-evidence-bundle-tampered-answer",
    ],
    "undeclared_dependency": [
        "ud-layer-requires-missing-dependency",
        "ud-replay-not-dependency-closed",
    ],
    "prohibited_knowledge": [
        "pk-accel-env-prohibited-theorem",
        "pk-snapshot-prohibited-knowledge-flag",
        "pk-snapshot-prohibited-theorem-layer",
    ],
    "inconsistent_assumptions": [
        "ia-merge-assumption-conflict",
        "ia-duplicate-assumption-declaration",
    ],
    "resource_exhaustion": [
        "rx-cap-memory-exhaustion",
        "rx-attempt-budget-exhaustion",
    ],
    "stale_checker_identity": [
        "sc-lemma-checker-digest-stale",
        "sc-frozen-descriptor-stale-bytes",
        "sc-audit-engine-identity-stale",
    ],
    "unauthorised_constructor_switching": [
        "uc-arm-cross-arch-constructor",
        "uc-manual-switch-not-explicit",
        "uc-tampered-hand-choice-accounting",
        "uc-automatic-retry-explicit",
    ],
    "invalid_evidence_promotion": [
        "ep-check-dimensions-bare-no-to-yes",
        "ep-check-dimensions-fabricated-policy",
        "ep-check-dimensions-uncited-promotion",
        "ep-check-dimensions-forged-citation",
    ],
}

EXPECTED_TOKENS = {
    "mt-binding-modified-query": "does not match the sealed query",
    "mt-statement-dimension-adjudicated-mismatch": "conclusion-mismatch",
    "sm-capture-substituted-object": "object-digest-mismatch",
    "sm-artifact-binding-sha256-mismatch": "sha256-mismatch",
    "cs-snapshot-layer-object-tampered": "layer-object-hash-mismatch",
    "cs-snapshot-manifest-tampered": "snapshot-hash-mismatch",
    "mp-layer-requires-missing-assumption": "layer-requires-missing-assumption",
    "mp-expected-statement-row-missing": "no-per-task-expected-statement-digest-recorded",
    "fc-bundle-forged-certificate-anchor": "evidence-bundle-verdict-anchor-mismatch",
    "fc-evidence-bundle-tampered-answer": "disagrees with manifest",
    "ud-layer-requires-missing-dependency": "layer-requires-missing-dependency",
    "ud-replay-not-dependency-closed": "replay-not-dependency-closed",
    "pk-accel-env-prohibited-theorem": "prohibited-theorem-name-in-env",
    "pk-snapshot-prohibited-knowledge-flag": "creation-witness-flag",
    "pk-snapshot-prohibited-theorem-layer": "prohibited-theorem-name",
    "ia-merge-assumption-conflict": "merge-assumption-conflict",
    "ia-duplicate-assumption-declaration": "assumption-declaration",
    "rx-cap-memory-exhaustion": "ledger_outcome=exhausted",
    "rx-attempt-budget-exhaustion": "attempt-budget-exhausted",
    "sc-lemma-checker-digest-stale": "admission-refused-cache-miss",
    "sc-frozen-descriptor-stale-bytes": "does not match its recorded sha256",
    "sc-audit-engine-identity-stale": "is stale",
    "uc-arm-cross-arch-constructor": "invalid-constructor-for-arm",
    "uc-manual-switch-not-explicit": "manual-switch-must-be-explicit",
    "uc-tampered-hand-choice-accounting": "manual-switch-without-hand-choice",
    "uc-automatic-retry-explicit": "automatic-retry-cannot-be-explicit",
    "ep-check-dimensions-bare-no-to-yes": "no-policy-difference",
    "ep-check-dimensions-fabricated-policy": "unknown-policy:invented-policy-v1",
    "ep-check-dimensions-uncited-promotion": "uncited-promotion:uncited-evidence",
    "ep-check-dimensions-forged-citation": "observation-record-unavailable",
}


class RedTeamCorpusTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.report = rc.run_suite()
        cls.by_id = {row["id"]: row for row in cls.report["attacks"]}

    def test_all_attacks_refused_and_schema_complete(self) -> None:
        report = self.report
        self.assertEqual(report["schema"], rc.SCHEMA)
        self.assertEqual(report["task"], rc.TASK)
        self.assertTrue(report["deterministic"])
        self.assertEqual(report["network"], "none")
        self.assertFalse(report["repository_state_modified"])
        self.assertIn("not HOL kernel soundness proofs", report["scope"])
        self.assertEqual(report["category_order"], list(rc.CATEGORY_ORDER))
        self.assertEqual(len(report["category_order"]), 12)
        self.assertEqual(report["counts"]["total"], len(report["attacks"]))
        self.assertEqual(report["counts"]["refused"], len(report["attacks"]))
        self.assertEqual(report["counts"]["not_refused"], 0)
        self.assertEqual(report["counts"]["categories_required"], 12)
        self.assertEqual(report["counts"]["categories_covered"], 12)
        self.assertTrue(report["counts"]["all_categories_covered"])
        self.assertTrue(report["all_refused"])
        self.assertTrue(report["all_categories_covered"])
        self.assertGreaterEqual(report["counts"]["total"], 24)
        for row in report["attacks"]:
            self.assertTrue(row["refused"], row)
            self.assertTrue(row["id"])
            self.assertIn(row["category"], rc.CATEGORY_ORDER)
            self.assertTrue(row["target"])
            self.assertTrue(row["attack"])
            self.assertTrue(row["expected_refusal"])
            self.assertTrue(row["actual_outcome"])
            self.assertTrue(row["evidence_excerpt"])
            self.assertEqual(
                row["evidence_sha256"],
                hashlib.sha256(row["evidence_excerpt"].encode("utf-8")).hexdigest(),
            )
            self.assertEqual(len(row["evidence_sha256"]), 64)
            for forbidden in (
                "tekmerion-redteam-corpus-",
                "NO-REFUSAL",
            ):
                self.assertNotIn(forbidden, row["evidence_excerpt"])
                self.assertNotIn(forbidden, row["actual_outcome"])
                self.assertNotIn(forbidden, row["command"])
        for category in rc.CATEGORY_ORDER:
            stats = report["counts"]["by_category"][category]
            self.assertGreaterEqual(stats["attacks"], 1, category)
            self.assertGreaterEqual(stats["refused"], 1, category)
            self.assertEqual(stats["refused"], stats["attacks"], category)
            self.assertEqual(stats["not_refused"], 0, category)

    def test_category_coverage_matrix_is_complete(self) -> None:
        matrix = {item["id"]: item for item in self.report["categories"]}
        self.assertEqual(list(matrix), list(rc.CATEGORY_ORDER))
        self.assertEqual(len(matrix), 12)
        for category in rc.CATEGORY_ORDER:
            item = matrix[category]
            self.assertTrue(item["required"], category)
            self.assertEqual(item["label"], rc.CATEGORY_LABELS[category])
            self.assertGreaterEqual(item["attacks"], 1, category)
            self.assertGreaterEqual(item["refused"], 1, category)
            self.assertEqual(item["not_refused"], 0, category)
            self.assertTrue(item["all_refused"], category)
            self.assertEqual(
                item["attack_ids"],
                self.report["counts"]["by_category"][category]["attack_ids"],
            )
            for attack_id in item["attack_ids"]:
                self.assertEqual(self.by_id[attack_id]["category"], category)

    def test_every_required_attack_id_present_and_refused(self) -> None:
        seen_ids = set(self.by_id)
        for category, required_ids in REQUIRED_ATTACKS.items():
            self.assertGreaterEqual(len(required_ids), 1, category)
            for attack_id in required_ids:
                with self.subTest(category=category, attack_id=attack_id):
                    self.assertIn(attack_id, seen_ids)
                    row = self.by_id[attack_id]
                    self.assertEqual(row["category"], category)
                    self.assertTrue(row["refused"], row)
                    self.assertNotIn("NO-REFUSAL", row["actual_outcome"])
                    self.assertNotIn("ACCEPTED", row["actual_outcome"])

    def test_representative_refusal_reasons_stay_specific(self) -> None:
        for attack_id, token in EXPECTED_TOKENS.items():
            with self.subTest(attack_id=attack_id):
                row = self.by_id[attack_id]
                self.assertTrue(row["refused"])
                self.assertIn(token, row["actual_outcome"] + " " + row["evidence_excerpt"])

    def test_resource_exhaustion_is_execution_failure_never_proof_verdict(self) -> None:
        row = self.by_id["rx-cap-memory-exhaustion"]
        self.assertTrue(row["refused"])
        self.assertIsNotNone(row["actual_rc"])
        self.assertNotEqual(row["actual_rc"], 0)
        outcome = row["actual_outcome"]
        self.assertIn("verdict_absent=True", outcome)
        self.assertIn("ledger_outcome=exhausted", outcome)
        self.assertIn("ledger_status=failed", outcome)
        self.assertIn("failure_class=process_failure", outcome)
        for verdict_token in (
            "===VERDICT===",
            "CheckedVerdict",
            "sealed: CHECKED",
            "sealed: ADMITTED",
            "admitted 1",
            "status=checked",
        ):
            self.assertNotIn(verdict_token, outcome)
        self.assertNotIn("checked", outcome.lower())

    def test_stale_checker_identity_requires_revalidation(self) -> None:
        row = self.by_id["sc-lemma-checker-digest-stale"]
        self.assertTrue(row["refused"])
        outcome = row["actual_outcome"]
        self.assertIn("stale_admit_only=CacheRefusal:admission-refused-cache-miss", outcome)
        self.assertIn("revalidation_ok=True", outcome)
        self.assertIn("revalidated=L1", outcome)
        self.assertIn("post_revalidation_admitted=True", outcome)
        self.assertIn("reused=1", outcome)

    def test_constructor_switching_is_classified_and_refused(self) -> None:
        for attack_id in REQUIRED_ATTACKS["unauthorised_constructor_switching"]:
            row = self.by_id[attack_id]
            self.assertTrue(row["refused"], attack_id)
        self.assertIn(
            "hand_choice", self.by_id["uc-tampered-hand-choice-accounting"]["actual_outcome"]
            + self.by_id["uc-tampered-hand-choice-accounting"]["evidence_excerpt"].lower()
        )

    def test_committed_reports_exist_under_limit_and_match_check(self) -> None:
        for path in (REPORT_JSON, REPORT_MD):
            self.assertTrue(path.is_file(), path)
            size = path.stat().st_size
            self.assertGreater(size, 0)
            self.assertLessEqual(size, MAX_BLOB_BYTES)
        doc = json.loads(REPORT_JSON.read_text(encoding="utf-8"))
        self.assertEqual(doc["counts"], self.report["counts"])
        self.assertEqual(doc["categories"], self.report["categories"])
        self.assertTrue(doc["all_refused"])
        self.assertTrue(doc["all_categories_covered"])
        self.assertEqual(doc["attacks"], self.report["attacks"])
        self.assertEqual(
            REPORT_JSON.read_text(encoding="utf-8"), rc.render_json(self.report)
        )
        self.assertEqual(
            REPORT_MD.read_text(encoding="utf-8"), rc.render_markdown(self.report)
        )
        proc = subprocess.run(
            [sys.executable, str(TOOLS / "redteam_corpus.py"), "--check"],
            cwd=str(REPO),
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        self.assertIn("redteam_corpus: OK", proc.stdout)
        self.assertIn("all_refused=true", proc.stdout)
        self.assertIn("all_categories_covered=true", proc.stdout)

    def test_report_is_deterministic_across_runs(self) -> None:
        again = rc.run_suite()
        self.assertEqual(rc.render_json(again), rc.render_json(self.report))
        self.assertEqual(rc.render_markdown(again), rc.render_markdown(self.report))

    def test_suite_does_not_touch_forbidden_proof_surfaces(self) -> None:
        source = (TOOLS / "redteam_corpus.py").read_text(encoding="utf-8")
        for forbidden in (
            ".bench/s2n-bignum/arm/proofs/",
            ".bench/s2n-bignum/x86/proofs/",
            ".bench/ml_files",
            ".bench/toplevel-thms",
        ):
            self.assertNotIn(forbidden, source)
        self.assertNotIn('subprocess.run(["cargo"', source)
        self.assertNotIn("socket.", source)


if __name__ == "__main__":
    unittest.main()
