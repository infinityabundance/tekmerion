#!/usr/bin/env python3
"""Tests for the XCII.694 unsupported Montgomery-row classifier.

Run:
    python3 research/experiments/xcii694/test_classifier.py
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


def load_module():
    spec = importlib.util.spec_from_file_location("classify_montmul_rows", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


class ClassifierTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.document = json.loads(JSON_OUT.read_text(encoding="utf-8"))
        cls.rows = cls.document["rows"]
        cls.problems = json.loads((ROOT / ".bench/problems.json").read_text(encoding="utf-8"))
        with (ROOT / "research/axis-a/coverage.csv").open(encoding="utf-8") as handle:
            cls.coverage = list(csv.DictReader(handle))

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
        self.assertEqual([row["task"] for row in self.rows], sorted(row["task"] for row in self.rows))
        self.assertEqual(self.document["outcome"], "B")
        self.assertEqual(self.document["scope"]["emitted"], 0)
        self.assertEqual(self.document["scope"]["guard_refused"], 8)
        self.assertEqual(self.document["scope"]["disclosed_development_rows"], 16)

    def test_expected_refusal_token_distribution(self):
        expected = {
            "almost-montgomery-square-no-constructor": 2,
            "guard-held-out:sm2": 8,
            "montgomery-core-theorem-cheated": 12,
            "montgomery-karatsuba-almost-unregistered": 8,
            "montgomery-karatsuba-no-vector-product": 16,
            "montgomery-word-no-nprime-multiply": 4,
            "montgomery-x86-almost-unregistered": 2,
            "montgomery-x86-no-nprime-multiply": 4,
            "montgomery-x86-select-count": 4,
            "no-nonoverlapping-shape": 1,
            "op-token-not-registered": 1,
            "unrecognised-postcondition-equality-shape": 14,
            "variable-length-modifier-no-close": 3,
            "x86-return-offset-mismatch": 1,
        }
        self.assertEqual(self.document["counts"]["by_refusal_token"], expected)
        self.assertEqual(
            self.document["counts"]["by_decoded_idiom"],
            {"montgomery-karatsuba": 12, "none": 68},
        )
        self.assertEqual(self.document["counts"]["dev_shape_matches"], 0)
        self.assertEqual(
            self.document["counts"]["same_shape_kernel_constructor_true"], 0
        )

    def test_every_row_has_named_missing_relation_and_exact_refusal(self):
        for row in self.rows:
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

    def test_representative_verbatim_refusals(self):
        by_task = {row["task"]: row for row in self.rows}
        self.assertEqual(
            by_task["arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT"][
                "refusal_message"
            ],
            'REFUSED by structure: "arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT" '
            "(montmul) matches the non-`_alt` Karatsuba Montgomery route, whose only "
            "close cites a `<OP>_CORE_CORRECT` theorem that the benchmark `setup.ml` "
            "proves with CHEAT_TAC; an OK from it is not a proof, so no close is "
            "emitted (reason=montgomery-core-theorem-cheated)",
        )
        self.assertEqual(
            by_task["arm.bignum_montmul_sm2.BIGNUM_AMONTMUL_SM2_CORRECT"][
                "refusal_message"
            ],
            'refused: held-out marker "sm2" in task '
            '"arm.bignum_montmul_sm2.BIGNUM_AMONTMUL_SM2_CORRECT"',
        )
        self.assertEqual(
            by_task["x86.bignum_montmul.BIGNUM_MONTMUL_CORRECT"]["refusal_token"],
            "x86-return-offset-mismatch",
        )
        self.assertIn(
            "returns at offset 0x177",
            by_task["x86.bignum_montmul.BIGNUM_MONTMUL_CORRECT"]["refusal_message"],
        )
        self.assertEqual(
            by_task["arm.bignum_amontmul.BIGNUM_AMONTMUL_CORRECT"]["refusal_token"],
            "op-token-not-registered",
        )
        self.assertEqual(
            by_task["arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT"][
                "refusal_token"
            ],
            "unrecognised-postcondition-equality-shape",
        )

    def test_dev_witnesses_are_exact_checked_verdicts_bound_to_objects(self):
        witnesses = self.document["dev_constructor"]["witnesses"]
        self.assertEqual([w["n"] for w in witnesses], [4, 5, 6, 7, 8, 9])
        self.assertTrue(self.document["dev_constructor"]["all_widths_kernel_checked"])
        for witness in witnesses:
            n = witness["n"]
            theorem = f"BIGNUM_MONTMUL_DEV_N{n}_CORRECT"
            object_path = ROOT / witness["object"]
            object_sha = hashlib.sha256(object_path.read_bytes()).hexdigest()
            self.assertEqual(witness["object_sha256"], object_sha)
            receipt = ROOT / witness["verdict_receipt"]
            self.assertTrue(receipt.is_file())
            self.assertEqual(
                witness["verdict_receipt_sha256"],
                hashlib.sha256(receipt.read_bytes()).hexdigest(),
            )
            receipt_text = receipt.read_text(encoding="utf-8")
            self.assertIn(witness["verdict_line"], receipt_text.splitlines())
            self.assertTrue(witness["verdict_line"].startswith(
                f"===VERDICT=== status=checked theorem={theorem} "
            ))
            self.assertIn(f"object_sha256={object_sha}", witness["verdict_line"])
            self.assertIn("hyp=0", witness["verdict_line"])
            self.assertIn("frees=0", witness["verdict_line"])
            self.assertIn("axiom_mask=1,2,3", witness["verdict_line"])

    def test_production_witness_validation_fails_closed(self):
        module = load_module()
        line = (
            "theorem=BIGNUM_MONTMUL_P256_CORRECT conclusion_sha256=aa "
            "object_sha256=bb hyp=0 frees=0 mask=[1, 2, 3] "
            "source=x86.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT"
        )
        self.assertEqual(
            module.validate_checked_verdict(
                line, "BIGNUM_MONTMUL_P256_CORRECT", "bb"
            ),
            (True, "valid checked verdict"),
        )
        for mutated in (
            line.replace("hyp=0", "hyp=1"),
            line.replace("frees=0", "frees=2"),
            line.replace("mask=[1, 2, 3]", "mask=[1, 2]"),
            line.replace("object_sha256=bb", "object_sha256=cc"),
            line.replace("BIGNUM_MONTMUL_P256_CORRECT", "OTHER"),
        ):
            ok, _ = module.validate_checked_verdict(
                mutated, "BIGNUM_MONTMUL_P256_CORRECT", "bb"
            )
            self.assertFalse(ok, mutated)
        dev_line = (
            "===VERDICT=== status=checked theorem=BIGNUM_MONTMUL_DEV_N4_CORRECT "
            "conclusion_sha256=aa hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=bb"
        )
        self.assertTrue(
            module.validate_dev_verdict(
                dev_line, "BIGNUM_MONTMUL_DEV_N4_CORRECT", "bb"
            )[0]
        )
        for mutated in (
            dev_line.replace("status=checked", "status=emitted"),
            dev_line.replace("hyp=0", "hyp=1"),
            dev_line.replace("frees=0", "frees=1"),
            dev_line.replace("axiom_mask=1,2,3", "axiom_mask=1,2"),
            dev_line.replace("object_sha256=bb", "object_sha256=cc"),
        ):
            ok, _ = module.validate_dev_verdict(
                mutated, "BIGNUM_MONTMUL_DEV_N4_CORRECT", "bb"
            )
            self.assertFalse(ok, mutated)

    def test_query_form_and_object_resolution_units(self):
        module = load_module()
        cases = {
            "arm.bignum_montmul.BIGNUM_MONTMUL_CORRECT": "variable_length_mont_mul_reduced",
            "arm.bignum_amontmul.BIGNUM_AMONTMUL_CORRECT": "variable_length_mont_mul_almost",
            "arm.bignum_amontsqr.BIGNUM_AMONTSQR_CORRECT": "variable_length_mont_sqr_almost",
            "arm.bignum_montmul_p256.BIGNUM_AMONTMUL_P256_CORRECT": "fixed_width_mont_mul_almost",
            "arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT": "fixed_width_mont_sqr_almost",
            "x86.bignum_montsqr.BIGNUM_MONTSQR_CORRECT": "variable_length_mont_sqr_reduced",
        }
        for task, shape in cases.items():
            form = module.parse_query_form(self.problems[task]["query"])
            self.assertEqual(form["query_shape_class"], shape, task)

        bindings = module.load_bindings()
        main_obj, source = module.resolve_object(
            "arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT",
            "arm",
            "BIGNUM_MONTMUL_P256_CORRECT",
            bindings,
        )
        self.assertEqual(module.rel(main_obj), ".bench/s2n-bignum/arm/p256/bignum_montmul_p256.o")
        self.assertEqual(source, "routine-basename")
        unopt_obj, source = module.resolve_object(
            "arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_UNOPT_CORRECT",
            "arm",
            "BIGNUM_MONTMUL_P256_UNOPT_CORRECT",
            bindings,
        )
        self.assertEqual(
            module.rel(unopt_obj),
            ".bench/s2n-bignum/arm/p256/unopt/bignum_montmul_p256_base.o",
        )
        self.assertEqual(source, "unopt-base-by-theorem")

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
        self.assertEqual(
            list(rows[0].keys()),
            module.CSV_COLUMNS,
        )


if __name__ == "__main__":
    unittest.main()
