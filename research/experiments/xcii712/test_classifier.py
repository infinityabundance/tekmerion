#!/usr/bin/env python3
"""Tests for the XCII.712 unsupported Montgomery-row classifier.

Run:
    python3 research/experiments/xcii712/test_classifier.py -v
"""

from __future__ import annotations

import csv
import hashlib
import importlib.util
import json
import subprocess
import sys
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
SCRIPT = HERE / "classify_montmul_rows.py"
JSON_OUT = HERE / "classification.json"
CSV_OUT = HERE / "classification.csv"
OLD_JSON = ROOT / "research/experiments/xcii694/classification.json"


def load_module():
    spec = importlib.util.spec_from_file_location("classify_montmul_rows_712", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


class ClassifierTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.document = json.loads(JSON_OUT.read_text(encoding="utf-8"))
        cls.rows = cls.document["rows"]
        cls.by_task = {row["task"]: row for row in cls.rows}
        cls.problems = json.loads((ROOT / ".bench/problems.json").read_text(encoding="utf-8"))
        with (ROOT / "research/axis-a/coverage.csv").open(encoding="utf-8") as handle:
            cls.coverage = list(csv.DictReader(handle))
        cls.old = json.loads(OLD_JSON.read_text(encoding="utf-8"))
        cls.old_by_task = {row["task"]: row for row in cls.old["rows"]}

    def test_scope_is_all_80_unsupported_mont_rows(self):
        coverage = {
            row["task"]
            for row in self.coverage
            if row["op"] in {"montmul", "montsqr", "amontmul", "amontsqr"}
            and row["status"] != "official_accepted"
        }
        self.assertEqual(len(coverage), 80)
        self.assertEqual({row["task"] for row in self.rows}, coverage)
        self.assertEqual(len(self.rows), 80)
        self.assertEqual(
            [row["task"] for row in self.rows],
            sorted(row["task"] for row in self.rows),
        )
        self.assertEqual(self.document["outcome"], "C")
        self.assertEqual(self.document["scope"]["emitted"], 4)
        self.assertEqual(self.document["scope"]["guard_refused"], 8)
        self.assertEqual(self.document["scope"]["disclosed_development_rows"], 16)

    def test_expected_refusal_token_distribution(self):
        expected = {
            "almost-montgomery-square-no-constructor": 2,
            "emitted": 4,
            "guard-held-out:sm2": 8,
            "montgomery-core-theorem-cheated": 12,
            "montgomery-karatsuba-almost-unregistered": 16,
            "montgomery-karatsuba-no-vector-product": 16,
            "montgomery-word-no-nprime-multiply": 4,
            "montgomery-x86-almost-unregistered": 4,
            "montgomery-x86-no-nprime-multiply": 4,
            "montgomery-x86-select-count": 4,
            "no-nonoverlapping-shape": 1,
            "op-token-not-registered": 1,
            "variable-length-modifier-no-close": 3,
            "x86-return-offset-mismatch": 1,
        }
        self.assertEqual(self.document["counts"]["by_refusal_token"], expected)
        self.assertNotIn(
            "unrecognised-postcondition-equality-shape",
            self.document["counts"]["by_refusal_token"],
        )
        self.assertEqual(
            self.document["counts"]["by_decoded_idiom"],
            {
                "montgomery-karatsuba": 12,
                "montgomery-word-carry": 4,
                "none": 64,
            },
        )
        self.assertEqual(self.document["counts"]["dev_shape_matches"], 0)
        self.assertEqual(self.document["counts"]["same_shape_kernel_constructor_true"], 0)

    def test_only_the_14_typed_almost_squares_changed_and_66_are_unchanged(self):
        old = self.old_by_task
        changed = [
            task
            for task in sorted(self.by_task)
            if (old[task]["refusal_token"], old[task]["emitted"])
            != (
                self.by_task[task]["refusal_token"],
                self.by_task[task]["emitted"],
            )
        ]
        self.assertEqual(len(changed), 14)
        for task in changed:
            self.assertEqual(
                old[task]["refusal_token"],
                "unrecognised-postcondition-equality-shape",
            )
        emitted = sorted(
            task for task in changed if self.by_task[task]["emitted"]
        )
        self.assertEqual(
            emitted,
            [
                "arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT",
                "arm.bignum_montsqr_p384_alt.BIGNUM_AMONTSQR_P384_ALT_CORRECT",
                "x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT",
                "x86.bignum_montsqr_p384_alt.BIGNUM_AMONTSQR_P384_ALT_CORRECT",
            ],
        )
        by_new_token: dict[str, int] = {}
        for task in changed:
            token = self.by_task[task]["refusal_token"]
            by_new_token[token] = by_new_token.get(token, 0) + 1
        self.assertEqual(
            by_new_token,
            {
                "emitted": 4,
                "montgomery-karatsuba-almost-unregistered": 8,
                "montgomery-x86-almost-unregistered": 2,
            },
        )
        for task in sorted(set(self.by_task) - set(changed)):
            self.assertEqual(
                self.by_task[task]["refusal_token"],
                old[task]["refusal_token"],
                task,
            )
            self.assertEqual(
                self.by_task[task]["emitted"], old[task]["emitted"], task
            )

    def test_emitted_rows_are_typed_almost_montgomery_squares(self):
        for task in [
            "arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT",
            "arm.bignum_montsqr_p384_alt.BIGNUM_AMONTSQR_P384_ALT_CORRECT",
            "x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT",
            "x86.bignum_montsqr_p384_alt.BIGNUM_AMONTSQR_P384_ALT_CORRECT",
        ]:
            row = self.by_task[task]
            self.assertTrue(row["emitted"], task)
            self.assertEqual(row["exit_code"], 0, task)
            self.assertEqual(row["refusal_class"], "emitted", task)
            self.assertEqual(row["refusal_token"], "emitted", task)
            self.assertGreater(row["answer_bytes"], 0, task)
            self.assertEqual(len(row["answer_sha256"]), 64, task)
            plan = row["decoded_plan"]
            self.assertIsNotNone(plan, task)
            self.assertEqual(plan["idiom"], "montgomery-word-carry", task)
            self.assertEqual(plan["op"], "sqr", task)
            self.assertTrue(plan["almost"], task)
            self.assertIn("wrote ", row["refusal_message"])
            self.assertIn("typed almost-Montgomery square", row["missing_relation"])

    def test_every_refused_row_still_has_named_relation_and_exact_refusal(self):
        for row in self.rows:
            if row["emitted"]:
                continue
            self.assertTrue(row["refusal_message"], row["task"])
            self.assertTrue(row["missing_relation"], row["task"])
            self.assertTrue(row["next_constructor_requirement"], row["task"])
            self.assertTrue(row["object"].startswith(".bench/s2n-bignum/"), row["task"])
            self.assertNotIn("/proofs/", row["object"], row["task"])
            self.assertTrue((ROOT / row["object"]).is_file(), row["task"])
            query = self.problems[row["task"]]["query"]
            self.assertEqual(
                row["query_sha256"],
                hashlib.sha256(query.encode("utf-8")).hexdigest(),
                row["task"],
            )
            self.assertEqual(row["exit_code"], 1, row["task"])
            self.assertFalse(row["emitted"], row["task"])
            self.assertFalse(row["dev_shape_match"], row["task"])
            self.assertFalse(
                row["same_shape_kernel_constructor"]["present"], row["task"]
            )

    def test_representative_verbatim_outputs(self):
        by_task = self.by_task
        self.assertEqual(
            by_task["arm.bignum_montsqr_p256.BIGNUM_AMONTSQR_P256_CORRECT"][
                "refusal_message"
            ],
            'REFUSED by structure: '
            '"arm.bignum_montsqr_p256.BIGNUM_AMONTSQR_P256_CORRECT" (montsqr) '
            "is a Montgomery statement whose decoded plan has no sound close "
            "(reason=montgomery-karatsuba-almost-unregistered)",
        )
        self.assertEqual(
            by_task["x86.bignum_montsqr_p256.BIGNUM_AMONTSQR_P256_CORRECT"][
                "refusal_message"
            ],
            'REFUSED by structure: '
            '"x86.bignum_montsqr_p256.BIGNUM_AMONTSQR_P256_CORRECT" (montsqr) '
            "is not a recognised x86 Montgomery shape "
            "(montgomery-x86-almost-unregistered); no close is registered",
        )
        self.assertEqual(
            by_task["arm.bignum_montmul_sm2.BIGNUM_AMONTMUL_SM2_CORRECT"][
                "refusal_message"
            ],
            'refused: held-out marker "sm2" in task '
            '"arm.bignum_montmul_sm2.BIGNUM_AMONTMUL_SM2_CORRECT"',
        )
        emitted = by_task[
            "arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT"
        ]
        self.assertIn("wrote ", emitted["refusal_message"])
        self.assertIn("bytes=3896", emitted["refusal_message"])
        self.assertTrue(
            any(
                "reason=montgomery idiom=montgomery-word-carry op=sqr almost=true"
                in line
                for line in emitted["route_reasons"]
            )
        )

    def test_accepted_production_answers_are_byte_identical_to_xcii694(self):
        old_dir = ROOT / ".bench/xcii694/answers"
        if not old_dir.is_dir():
            self.skipTest("xcii694 scratch answers absent")
        self.assertEqual(len(self.document["accepted_production_rows"]), 22)
        for row in self.document["accepted_production_rows"]:
            task = row["task"]
            path = old_dir / ("accepted__" + task.replace("/", "_") + ".ans")
            self.assertTrue(path.is_file(), task)
            self.assertEqual(
                row["answer_sha256"],
                hashlib.sha256(path.read_bytes()).hexdigest(),
                task,
            )

    def test_proof_open_guard_fails_closed(self):
        code = (
            "import importlib.util;"
            f"spec=importlib.util.spec_from_file_location('c', {str(SCRIPT)!r});"
            "m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);"
            "m.install_proof_open_guard();"
            "open('.bench/s2n-bignum/x86/proofs/bignum_montmul_p256.ml','rb')"
        )
        result = subprocess.run(
            [sys.executable, "-c", code],
            cwd=str(ROOT),
            capture_output=True,
            text=True,
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("forbidden proof path open", result.stderr)
        code_ml = (
            "import importlib.util;"
            f"spec=importlib.util.spec_from_file_location('c', {str(SCRIPT)!r});"
            "m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);"
            "m.install_proof_open_guard();"
            "open('.bench/ml_files/arm/bignum_montmul_p256.ml','rb')"
        )
        result = subprocess.run(
            [sys.executable, "-c", code_ml],
            cwd=str(ROOT),
            capture_output=True,
            text=True,
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("forbidden proof path open", result.stderr)

    def test_kernel_capture_evidence_is_bound_and_checked(self):
        doc = json.loads((HERE / "kernel-capture.json").read_text(encoding="utf-8"))
        self.assertEqual(doc["schema"], "tekmerion.development-kernel-capture/v1")
        self.assertEqual(doc["status"], "checked")
        self.assertTrue(doc["development_only"])
        self.assertFalse(doc["coverage_or_admission_claim"])
        verdict = doc["verdict_line"]
        self.assertTrue(verdict.startswith("===VERDICT=== status=checked "))
        self.assertIn(f"theorem={doc['theorem']}", verdict)
        self.assertIn(f"conclusion_sha256={doc['conclusion_sha256']}", verdict)
        self.assertIn(f"object_sha256={doc['object_sha256']}", verdict)
        self.assertIn("hyp=0", verdict)
        self.assertIn("frees=0", verdict)
        self.assertIn("axiom_mask=1,2,3", verdict)
        query = ROOT / doc["query"]
        self.assertEqual(
            doc["query_sha256"], hashlib.sha256(query.read_bytes()).hexdigest()
        )
        manifest = ROOT / doc["sealed_manifest"]
        self.assertEqual(
            doc["sealed_manifest_sha256"],
            hashlib.sha256(manifest.read_bytes()).hexdigest(),
        )
        entry = json.loads(manifest.read_text(encoding="utf-8"))["tasks"][0]
        self.assertEqual(entry["statement_sha256"], doc["query_sha256"])
        self.assertEqual(entry["object_sha256"], doc["object_sha256"])
        self.assertEqual(len(doc["answer_sha256"]), 64)
        self.assertGreater(doc["answer_bytes"], 0)

    def test_full_regeneration_is_deterministic_and_byte_identical(self):
        module = load_module()
        module.install_proof_open_guard()
        document = module.build_classification()
        json_text, csv_text = module.serialize(document)
        self.assertEqual(
            hashlib.sha256(json_text.encode("utf-8")).hexdigest(),
            hashlib.sha256(JSON_OUT.read_bytes()).hexdigest(),
        )
        self.assertEqual(
            hashlib.sha256(csv_text.encode("utf-8")).hexdigest(),
            hashlib.sha256(CSV_OUT.read_bytes()).hexdigest(),
        )
        with CSV_OUT.open(encoding="utf-8", newline="") as handle:
            rows = list(csv.DictReader(handle))
        self.assertEqual(len(rows), 80)
        self.assertEqual(list(rows[0].keys()), module.CSV_COLUMNS)


if __name__ == "__main__":
    unittest.main()
