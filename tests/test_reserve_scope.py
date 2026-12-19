#!/usr/bin/env python3
"""Tests for T11.110.1 mechanical shape-tested reserve scope."""

from __future__ import annotations

import copy
import hashlib
import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOOLS = ROOT / "tools"
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

import reserve_scope  # noqa: E402

VERDICT_LINE = (
    "===VERDICT=== status=checked theorem=BIGNUM_DEMONT_TEST_CORRECT "
    "conclusion_sha256=1111111111111111111111111111111111111111111111111111111111111111 "
    "hyp=0 frees=0 axiom_mask=1,2,3 "
    "object_sha256=2222222222222222222222222222222222222222222222222222222222222222"
)


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write_json(path: Path, data: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def make_document(classes: dict) -> dict:
    return {
        "schema": reserve_scope.SCHEMA,
        "classes": classes,
    }


def make_witness(receipt_path: Path, root: Path, **overrides) -> dict:
    witness = {
        "task": "x86.bignum_demont_test.BIGNUM_DEMONT_TEST_CORRECT",
        "routine": "x86.bignum_demont_test",
        "theorem": "BIGNUM_DEMONT_TEST_CORRECT",
        "source_class": "exposed",
        "arch": "x86",
        "verdict": "checked",
        "verdict_line": VERDICT_LINE,
        "verdict_receipt": receipt_path.relative_to(root).as_posix(),
        "verdict_receipt_sha256": sha256_file(receipt_path),
    }
    witness.update(overrides)
    return witness


class ReserveScopeWitnessTests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.receipt = self.root / "research/receipts/verdict.md"
        self.receipt.parent.mkdir(parents=True, exist_ok=True)
        self.receipt.write_text(
            "Header\n\n```text\n" + VERDICT_LINE + "\n===RESIDUAL===\n===CLOSED===\n```\n",
            encoding="utf-8",
        )

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def test_recognised_shape_without_witness_is_out_of_scope(self) -> None:
        document = make_document(
            {
                "forward_montgomery_conversion": {
                    "witnesses": [],
                    "reason": "recognised shape, no kernel-checked witness",
                }
            }
        )
        row = {
            "task": "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT",
            "arch": "arm",
            "query_shape_class": "forward_montgomery_conversion",
        }
        evaluation = reserve_scope.evaluate_candidate(row, document, root=self.root)
        self.assertFalse(evaluation["witness_present"])
        self.assertFalse(evaluation["in_scope"])
        self.assertIn("no kernel-checked witness", evaluation["reason"])
        self.assertEqual(reserve_scope.select_reserve([row], document, root=self.root), [])
        with self.assertRaises(reserve_scope.ScopeError):
            reserve_scope.require_witnesses(
                [row["task"]], {row["task"]: row}, document, root=self.root
            )

    def test_valid_kernel_witness_is_accepted(self) -> None:
        witness = make_witness(self.receipt, self.root)
        document = make_document(
            {"fixed_width_x86_demont_inverse_mod": {"witnesses": [witness]}}
        )
        ok, reason = reserve_scope.validate_witness(witness, root=self.root)
        self.assertTrue(ok, reason)
        row = {
            "task": "x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT",
            "arch": "x86",
            "query_shape_class": "fixed_width_x86_demont_inverse_mod",
        }
        evaluation = reserve_scope.evaluate_candidate(row, document, root=self.root)
        self.assertTrue(evaluation["witness_present"])
        self.assertTrue(evaluation["in_scope"])
        selected = reserve_scope.select_reserve([row], document, cap=4, root=self.root)
        self.assertEqual(selected, [row["task"]])
        reserve_scope.require_witnesses(
            [row["task"]], {row["task"]: row}, document, root=self.root
        )
        # A witness is arch-typed; an arm row is not in scope for this x86 witness.
        arm_row = dict(row, arch="arm", task="arm.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT")
        arm_eval = reserve_scope.evaluate_candidate(arm_row, document, root=self.root)
        self.assertTrue(arm_eval["witness_present"])
        self.assertFalse(arm_eval["in_scope"])

    def test_emitted_only_residual_and_missing_witnesses_rejected(self) -> None:
        cases = []
        # emitted-only verdict line in receipt
        emitted_receipt = self.root / "research/receipts/emitted.md"
        emitted_line = VERDICT_LINE.replace("status=checked", "status=emitted")
        emitted_receipt.write_text(emitted_line + "\n", encoding="utf-8")
        cases.append(
            (
                "emitted",
                make_witness(
                    emitted_receipt,
                    self.root,
                    verdict="emitted",
                    verdict_line=emitted_line,
                ),
            )
        )
        # residual verdict line
        residual_receipt = self.root / "research/receipts/residual.md"
        residual_line = "===RESIDUAL=== Failure(\"DISCH_TAC\")"
        residual_receipt.write_text(residual_line + "\n", encoding="utf-8")
        cases.append(
            (
                "residual",
                make_witness(
                    residual_receipt,
                    self.root,
                    verdict="residual",
                    verdict_line=residual_line,
                ),
            )
        )
        # missing cited receipt
        missing = make_witness(self.receipt, self.root)
        missing["verdict_receipt"] = "research/receipts/nonexistent.md"
        cases.append(("missing-receipt", missing))
        # checked witness but receipt does not contain the cited checked line
        other_receipt = self.root / "research/receipts/no-verdict.md"
        other_receipt.write_text("emitted answer only\n", encoding="utf-8")
        cases.append(
            (
                "missing-verdict-line",
                make_witness(other_receipt, self.root),
            )
        )
        # digest mismatch
        mismatched = make_witness(self.receipt, self.root)
        mismatched["verdict_receipt_sha256"] = "0" * 64
        cases.append(("digest-mismatch", mismatched))

        for name, witness in cases:
            with self.subTest(name=name):
                ok, reason = reserve_scope.validate_witness(witness, root=self.root)
                self.assertFalse(ok, f"{name} unexpectedly accepted: {reason}")
                document = make_document(
                    {"fixed_width_x86_demont_inverse_mod": {"witnesses": [witness]}}
                )
                evaluation = reserve_scope.evaluate_class(
                    "fixed_width_x86_demont_inverse_mod", document, root=self.root
                )
                self.assertFalse(evaluation["witness_present"], name)
                # selector must not accept a candidate on this invalid witness
                row = {
                    "task": witness["task"],
                    "arch": "x86",
                    "query_shape_class": "fixed_width_x86_demont_inverse_mod",
                }
                self.assertEqual(
                    reserve_scope.select_reserve([row], document, root=self.root), []
                )
                with self.assertRaises(reserve_scope.ScopeError):
                    reserve_scope.require_witnesses(
                        [row["task"]], {row["task"]: row}, document, root=self.root
                    )

    def test_verdict_line_must_be_a_receipt_line(self) -> None:
        inline_receipt = self.root / "research/receipts/inline.md"
        inline_receipt.write_text("prefix " + VERDICT_LINE + " suffix\n", encoding="utf-8")
        witness = make_witness(inline_receipt, self.root)
        ok, reason = reserve_scope.validate_witness(witness, root=self.root)
        self.assertFalse(ok)
        self.assertIn("verdict line", reason)


def base_v4_contract(**overrides) -> dict:
    contract = {
        "task": "x86.bignum_v4_fixture.BIGNUM_V4_FIXTURE_CORRECT",
        "arch": "x86",
        "query_shape_class": "forward_montgomery_conversion",
        "v4_supported": True,
        "operation_class": "forward_montgomery_conversion",
        "preconditions": {
            "limb_count": 6,
            "guard_shape": "unguarded",
            "guard_bound_bits": None,
            "reduction_requirement": "forward_multiply_mod_reduction",
        },
        "modulus_class": {
            "residue_class": "multi_limb",
            "word_boundary_mersenne": False,
        },
    }
    contract.update(overrides)
    return contract


def base_v4_metadata(contract: dict, **overrides) -> dict:
    metadata = {
        "schema": reserve_scope.WITNESS_METADATA_SCHEMA_V4,
        "rule_version": reserve_scope.WITNESS_RULE_VERSION_V4,
        "operation_class": contract["operation_class"],
        "preconditions": copy.deepcopy(contract["preconditions"]),
        "modulus_class": copy.deepcopy(contract["modulus_class"]),
    }
    metadata.update(overrides)
    return metadata


class ReserveScopeV4Tests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.receipt = self.root / "research/receipts/verdict.md"
        self.receipt.parent.mkdir(parents=True, exist_ok=True)
        self.receipt.write_text(
            "Header\n\n```text\n" + VERDICT_LINE + "\n===RESIDUAL===\n===CLOSED===\n```\n",
            encoding="utf-8",
        )

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def _witness_with_metadata(self, metadata: dict) -> dict:
        return make_witness(self.receipt, self.root, v4_metadata=metadata)

    def _evaluate(self, witness: dict, contract: dict) -> dict:
        document = make_document({"forward_montgomery_conversion": {"witnesses": [witness]}})
        if contract.get("query_shape_class") == "constant_multiply_mod":
            document = make_document({"constant_multiply_mod": {"witnesses": [witness]}})
        return reserve_scope.evaluate_candidate_v4(
            {
                "task": contract["task"],
                "arch": contract["arch"],
                "query_shape_class": contract["query_shape_class"],
            },
            document,
            {
                "schema": reserve_scope.TARGET_CONTRACTS_SCHEMA_V4,
                "rule_version": reserve_scope.WITNESS_RULE_VERSION_V4,
                "rows": [contract],
            },
            root=self.root,
        )

    def test_trivial_small_limb_witness_rejected_for_multi_limb_target(self) -> None:
        contract = base_v4_contract()
        metadata = base_v4_metadata(
            contract,
            modulus_class={
                "residue_class": "single_small_limb",
                "word_boundary_mersenne": False,
            },
        )
        witness = self._witness_with_metadata(metadata)
        ok, reason = reserve_scope.validate_witness_v4(witness, contract, root=self.root)
        self.assertFalse(ok)
        self.assertIn("modulus_class.residue_class", reason)
        self.assertIn("target='multi_limb'", reason)
        self.assertIn("witness='single_small_limb'", reason)
        evaluation = self._evaluate(witness, contract)
        self.assertFalse(evaluation["witness_present"])
        self.assertFalse(evaluation["in_scope"])
        self.assertIn("single_small_limb", evaluation["reason"])

    def test_power_of_two_shift_witness_rejected_for_multi_limb_target(self) -> None:
        contract = base_v4_contract()
        metadata = base_v4_metadata(
            contract,
            modulus_class={
                "residue_class": "power_of_two_shift",
                "word_boundary_mersenne": False,
            },
        )
        witness = self._witness_with_metadata(metadata)
        ok, reason = reserve_scope.validate_witness_v4(witness, contract, root=self.root)
        self.assertFalse(ok)
        self.assertIn("target='multi_limb'", reason)
        self.assertIn("witness='power_of_two_shift'", reason)
        self.assertFalse(self._evaluate(witness, contract)["in_scope"])

    def test_multi_limb_witness_accepted_only_when_contract_matches(self) -> None:
        contract = base_v4_contract()
        witness = self._witness_with_metadata(base_v4_metadata(contract))
        ok, reason = reserve_scope.validate_witness_v4(witness, contract, root=self.root)
        self.assertTrue(ok, reason)
        evaluation = self._evaluate(witness, contract)
        self.assertTrue(evaluation["witness_present"])
        self.assertTrue(evaluation["in_scope"])
        self.assertEqual(evaluation["valid_witness_count"], 1)
        # Precondition guard mismatch is rejected even when modulus class matches.
        guard_contract = base_v4_contract()
        guard_contract["preconditions"]["guard_shape"] = "a_lt_p"
        ok, reason = reserve_scope.validate_witness_v4(
            witness, guard_contract, root=self.root
        )
        self.assertFalse(ok)
        self.assertIn("preconditions.guard_shape", reason)
        # Limb-count mismatch is rejected.
        width_contract = base_v4_contract()
        width_contract["preconditions"]["limb_count"] = 9
        ok, reason = reserve_scope.validate_witness_v4(
            witness, width_contract, root=self.root
        )
        self.assertFalse(ok)
        self.assertIn("preconditions.limb_count", reason)
        # Modulus class mismatch is rejected.
        mod_contract = base_v4_contract()
        mod_contract["modulus_class"]["residue_class"] = "power_of_two_shift"
        ok, reason = reserve_scope.validate_witness_v4(
            witness, mod_contract, root=self.root
        )
        self.assertFalse(ok)
        self.assertIn("modulus_class.residue_class", reason)

    def test_guarded_cmul_witness_rejected_for_full_reduction_target(self) -> None:
        contract = base_v4_contract(
            task="x86.bignum_cmul_v4_fixture.BIGNUM_CMUL_V4_FIXTURE_CORRECT",
            query_shape_class="constant_multiply_mod",
            operation_class="constant_multiply_mod",
            preconditions={
                "limb_count": 6,
                "guard_shape": "a_lt_p",
                "guard_bound_bits": None,
                "reduction_requirement": "full_modular_reduction",
            },
            modulus_class={
                "residue_class": "multi_limb",
                "word_boundary_mersenne": False,
            },
        )
        workspace = copy.deepcopy(contract)
        metadata = base_v4_metadata(contract)
        metadata["preconditions"] = {
            "limb_count": 6,
            "guard_shape": "a_lt_2exp_k",
            "guard_bound_bits": 320,
            "reduction_requirement": "product_below_modulus",
        }
        metadata["modulus_class"] = {
            "residue_class": "single_small_limb",
            "word_boundary_mersenne": True,
        }
        witness = self._witness_with_metadata(metadata)
        ok, reason = reserve_scope.validate_witness_v4(witness, contract, root=self.root)
        self.assertFalse(ok)
        self.assertIn("preconditions.guard_shape", reason)
        self.assertIn("target='a_lt_p'", reason)
        self.assertIn("witness='a_lt_2exp_k'", reason)
        self.assertIn("preconditions.reduction_requirement", reason)
        self.assertIn("modulus_class.residue_class", reason)
        evaluation = self._evaluate(witness, contract)
        self.assertFalse(evaluation["in_scope"])
        self.assertIn("guard_shape", evaluation["reason"])
        # A matching full-reduction cmul witness is accepted.
        matching_metadata = base_v4_metadata(workspace)
        matching = self._witness_with_metadata(matching_metadata)
        ok, reason = reserve_scope.validate_witness_v4(matching, workspace, root=self.root)
        self.assertTrue(ok, reason)
        self.assertTrue(self._evaluate(matching, workspace)["in_scope"])

    def test_missing_or_malformed_v4_metadata_fails_closed(self) -> None:
        contract = base_v4_contract()
        missing = make_witness(self.receipt, self.root)
        ok, reason = reserve_scope.validate_witness_v4(missing, contract, root=self.root)
        self.assertFalse(ok)
        self.assertIn("v4 metadata missing", reason)
        self.assertFalse(self._evaluate(missing, contract)["in_scope"])
        for name, metadata in (
            (
                "schema",
                base_v4_metadata(
                    contract, schema="tekmerion.reserve-witness-metadata/v3"
                ),
            ),
            (
                "rule_version",
                base_v4_metadata(contract, rule_version="v3"),
            ),
        ):
            with self.subTest(name=name):
                witness = self._witness_with_metadata(metadata)
                ok, reason = reserve_scope.validate_witness_v4(
                    witness, contract, root=self.root
                )
                self.assertFalse(ok)
                self.assertIn(name, reason)
                self.assertFalse(self._evaluate(witness, contract)["in_scope"])


class ReserveScopeCurrentReserveTests(unittest.TestCase):
    # T11.117.15 spent arm.bignum_tomont_p384; the active reserve has 32 ids
    # and the four remaining private-witness-backed ids are all in scope.
    IN_SCOPE_IDS = sorted(
        [
            "arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT",
            "x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT",
            "x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT",
            "x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT",
        ]
    )
    SHAPE_CLASS_BY_TASK = {
        "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT": (
            "forward_montgomery_conversion"
        ),
        "arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT": (
            "forward_montgomery_conversion"
        ),
        "x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT": (
            "forward_montgomery_conversion"
        ),
        "x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT": "constant_multiply_mod",
        "x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT": "constant_multiply_mod",
    }

    def test_current_32_active_reserve_ids_scope_matches_witnesses(self) -> None:
        reserve = json.loads((ROOT / "research/axis-a/sealed-reserve.json").read_text())
        self.assertEqual(len(reserve["tasks"]), 32)
        classifier_path = ROOT / "research/experiments/xcii678/classify_reserve.py"
        # classify_reserve installs a permanent in-process audit hook that
        # rejects .ml opens.  Run it in a child process so the hook cannot leak
        # into later test modules in the same discovery process.
        with tempfile.TemporaryDirectory(dir=ROOT) as tmpdir:
            out_path = Path(tmpdir) / "reserve-classification.json"
            proc = subprocess.run(
                [
                    sys.executable,
                    str(classifier_path),
                    "--write",
                    "--out",
                    str(out_path),
                    "--reserve",
                    str(ROOT / "research/axis-a/sealed-reserve.json"),
                    "--record-reserve-path",
                    "research/axis-a/sealed-reserve.json",
                ],
                cwd=ROOT,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
            classification = json.loads(out_path.read_text(encoding="utf-8"))
        document = reserve_scope.load_witnesses()
        in_scope, evaluated = reserve_scope.filter_in_scope(classification["rows"], document)
        self.assertEqual(len(evaluated), 32)
        self.assertEqual(in_scope, self.IN_SCOPE_IDS)
        self.assertEqual(
            reserve_scope.select_reserve(classification["rows"], document, cap=4),
            self.IN_SCOPE_IDS[:4],
        )
        for item in evaluated:
            expected = item["task"] in self.IN_SCOPE_IDS
            self.assertEqual(item["witness_present"], expected, item["task"])
            self.assertEqual(item["in_scope"], expected, item["task"])
            if expected:
                self.assertEqual(
                    item["shape_class"],
                    self.SHAPE_CLASS_BY_TASK[item["task"]],
                    item["task"],
                )
        # The forward-Montgomery class has six private witnesses (the three
        # original multiply-by-3 witnesses and the three real-arithmetic
        # witnesses) and the constant-multiply-mod class has six private
        # witnesses (the four old guarded product witnesses plus the two new
        # x86 full-reduction a < p witnesses); the fixed-width x86
        # de-Montgomery class retains its exposed witnesses.
        self.assertTrue(
            reserve_scope.evaluate_class(
                "forward_montgomery_conversion", document
            )["witness_present"]
        )
        self.assertEqual(
            reserve_scope.evaluate_class(
                "forward_montgomery_conversion", document
            )["valid_witness_count"],
            6,
        )
        cmul = reserve_scope.evaluate_class("constant_multiply_mod", document)
        self.assertTrue(cmul["witness_present"])
        self.assertEqual(cmul["valid_witness_count"], 6)
        self.assertEqual(cmul["arches"], ["arm", "x86"])
        self.assertTrue(
            reserve_scope.evaluate_class(
                "fixed_width_x86_demont_inverse_mod", document
            )["witness_present"]
        )
        self.assertGreaterEqual(
            reserve_scope.evaluate_class(
                "fixed_width_x86_demont_inverse_mod", document
            )["valid_witness_count"],
            3,
        )

    def test_reserve3_selector_uses_scope_module_and_reports_witness_backed_selection(self) -> None:
        selector_path = ROOT / "research/sealed/reserve3/select_reserve3.py"
        spec = importlib.util.spec_from_file_location("reserve3_selector_test", selector_path)
        assert spec is not None and spec.loader is not None
        selector = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(selector)
        selector.require_scope_module()
        selection = selector.build_selection()
        # After T11.117.15 spent arm.bignum_tomont_p384, the reserve3 selector
        # sees the four remaining private-witness-backed ids through
        # tools/reserve_scope.py (two tomont, two x86 cmul) and selects all four
        # within the cap.  It is a selection-only report; no spend is performed
        # and no benchmark proof path is touched.
        self.assertEqual(selection["in_scope_ids_sorted"], self.IN_SCOPE_IDS)
        self.assertEqual(selection["selected_task_ids"], self.IN_SCOPE_IDS[:4])
        self.assertTrue(selection["spend_permitted"])
        self.assertIn("4 witness-backed reserve id(s) selected", selection["spend_statement"])


if __name__ == "__main__":
    unittest.main()
