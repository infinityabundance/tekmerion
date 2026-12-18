#!/usr/bin/env python3
"""Tests for tools/product_lattice.py (T11.116.21 / XCII.742).

Standard library only.  No network, cargo, HOL, kernel, emitter or human-proof
file is opened.  Temporary trees live under tempfile.

Run:
    python3 -m unittest tests.test_product_lattice -v
"""

from __future__ import annotations

import importlib.util
import inspect
import json
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
TOOL = REPO_ROOT / "tools" / "product_lattice.py"
GEN = REPO_ROOT / "tools" / "product_lattice_fixtures.py"
RESULTS = REPO_ROOT / "research/receipts/xcii742-product-lattice-results.json"
FIXTURE_ROOT = REPO_ROOT / "research/dev-corpus/product-lattice"


def load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    assert spec is not None and spec.loader is not None
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


class ProductLatticeTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.tool = load_module("product_lattice_tool", TOOL)
        cls.gen = load_module("product_lattice_fixtures_tool", GEN)
        cls.report = json.loads(RESULTS.read_text(encoding="utf-8"))
        cls.by_path = {f["path"]: f for f in cls.report["fixtures"]}

    def test_fixture_generator_committed_bytes(self) -> None:
        result = subprocess.run(
            [sys.executable, str(GEN), "--check"],
            capture_output=True,
            text=True,
            cwd=str(REPO_ROOT),
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("product_lattice_fixtures: OK", result.stdout)

    def test_report_check_passes_and_summary_counts(self) -> None:
        result = subprocess.run(
            [sys.executable, str(TOOL), "--check"],
            capture_output=True,
            text=True,
            cwd=str(REPO_ROOT),
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("product_lattice: OK", result.stdout)
        s = self.report["summary"]
        self.assertEqual(s["fixtures_total"], 30)
        self.assertEqual(s["recognized"], 16)
        self.assertEqual(s["refused"], 14)
        self.assertEqual(
            s["schedules"],
            {"comba": 2, "independent_carry": 1, "interleaved": 1, "schoolbook": 12},
        )
        self.assertEqual(s["architectures"], {"arm64": 15, "x86_64": 1})
        self.assertEqual(s["lattice_kinds"], {"rectangular": 14, "square": 2})

    def test_positive_fixtures_schedules_and_equivalence(self) -> None:
        expected = {
            "research/dev-corpus/product-lattice/schoolbook_arm_n3.S": (
                "schoolbook",
                "rectangular",
                [3, 3],
            ),
            "research/dev-corpus/product-lattice/schoolbook_arm_n3_altreg.S": (
                "schoolbook",
                "rectangular",
                [3, 3],
            ),
            "research/dev-corpus/product-lattice/schoolbook_arm_n4.S": (
                "schoolbook",
                "rectangular",
                [4, 4],
            ),
            "research/dev-corpus/product-lattice/comba_arm_n3.S": (
                "comba",
                "rectangular",
                [3, 3],
            ),
            "research/dev-corpus/product-lattice/independent_carry_arm_n3.S": (
                "independent_carry",
                "rectangular",
                [3, 3],
            ),
            "research/dev-corpus/product-lattice/interleaved_arm_n3.S": (
                "interleaved",
                "rectangular",
                [3, 3],
            ),
            "research/dev-corpus/product-lattice/schoolbook_x86_n3.S": (
                "schoolbook",
                "rectangular",
                [3, 3],
            ),
        }
        for path, (sched, kind, sizes) in expected.items():
            rec = self.by_path[path]
            self.assertEqual(rec["status"], "recognized", path)
            self.assertEqual(rec["schedule"]["class"], sched, path)
            self.assertEqual(rec["lattice"]["kind"], kind, path)
            self.assertEqual(rec["lattice"]["sizes"], sizes, path)
            n = sizes[0] * sizes[1]
            self.assertEqual(rec["lattice"]["term_count"], n, path)
            self.assertEqual(rec["lattice"]["weighted_term_count"], n, path)
            eq = rec["equivalence"]["exact_numeric"]
            self.assertEqual(eq["vectors"], 16, path)
            self.assertEqual(eq["passed"], 16, path)
            self.assertEqual(eq["failed"], 0, path)
            self.assertTrue(rec["equivalence"]["structural"]["positions_consistent"])
            self.assertTrue(rec["equivalence"]["structural"]["output_checked"], path)

    def test_schedule_and_register_allocation_signature_equality(self) -> None:
        group = None
        for g in self.report["equivalent_groups"]:
            if "research/dev-corpus/product-lattice/schoolbook_arm_n3.S" in g["fixtures"]:
                group = g
                break
        self.assertIsNotNone(group)
        self.assertEqual(
            set(group["fixtures"]),
            {
                "research/dev-corpus/product-lattice/schoolbook_arm_n3.S",
                "research/dev-corpus/product-lattice/schoolbook_arm_n3_altreg.S",
                "research/dev-corpus/product-lattice/comba_arm_n3.S",
                "research/dev-corpus/product-lattice/independent_carry_arm_n3.S",
                "research/dev-corpus/product-lattice/interleaved_arm_n3.S",
                "research/dev-corpus/product-lattice/schoolbook_x86_n3.S",
            },
        )
        sig = group["signature_sha256"]
        for path in group["fixtures"]:
            self.assertEqual(
                self.by_path[path]["structure_signature"]["sha256"], sig, path
            )

    def test_mont_fixtures_embedded_product_lattice(self) -> None:
        madd = self.by_path["research/dev-corpus/mont/bignum_madd_dev_n4.S"]
        self.assertEqual(madd["status"], "recognized")
        self.assertEqual(madd["schedule"]["class"], "schoolbook")
        self.assertEqual(madd["lattice"]["kind"], "rectangular")
        self.assertEqual(madd["lattice"]["sizes"], [4, 4])
        self.assertEqual(madd["lattice"]["term_count"], 16)
        self.assertEqual(madd["lattice"]["addends"], [{"limbs": 4, "indices": [0, 1, 2, 3]}])
        self.assertTrue(madd["equivalence"]["structural"]["output_checked"])
        self.assertEqual(madd["equivalence"]["exact_numeric"]["passed"], 16)

        for n in range(4, 10):
            path = f"research/dev-corpus/mont/bignum_montmul_dev_n{n}.S"
            rec = self.by_path[path]
            self.assertEqual(rec["status"], "recognized", path)
            self.assertEqual(rec["schedule"]["class"], "schoolbook", path)
            self.assertEqual(rec["lattice"]["kind"], "rectangular", path)
            self.assertEqual(rec["lattice"]["sizes"], [n, n], path)
            self.assertEqual(rec["lattice"]["term_count"], n * n, path)
            self.assertEqual(rec["lattice"]["product_event_count"], n * n, path)
            self.assertEqual(rec["lattice"]["addends"], [], path)
            self.assertFalse(rec["equivalence"]["structural"]["output_checked"], path)
            self.assertEqual(rec["equivalence"]["exact_numeric"]["passed"], 16, path)

        n4 = self.by_path["research/dev-corpus/mont/bignum_montmul_dev_n4.S"]
        school4 = self.by_path["research/dev-corpus/product-lattice/schoolbook_arm_n4.S"]
        self.assertEqual(
            n4["structure_signature"]["sha256"],
            school4["structure_signature"]["sha256"],
        )
        self.assertNotEqual(
            n4["structure_signature"]["sha256"],
            madd["structure_signature"]["sha256"],
        )

    def test_square_diagonal_and_doubled_cross_representation(self) -> None:
        upper = self.by_path["research/dev-corpus/product-lattice/square_arm_n3.S"]
        ordered = self.by_path["research/dev-corpus/product-lattice/square_ordered_arm_n3.S"]
        for rec, source in (
            (upper, "single_product_doubled"),
            (ordered, "two_ordered_products"),
        ):
            self.assertEqual(rec["status"], "recognized")
            self.assertEqual(rec["lattice"]["kind"], "square")
            self.assertEqual(rec["lattice"]["sizes"], [3])
            self.assertEqual(rec["lattice"]["term_count"], 6)
            self.assertEqual(rec["lattice"]["weighted_term_count"], 9)
            rep = rec["lattice"]["square_representation"]
            self.assertEqual(rep["cross_source"], source)
            self.assertEqual(
                [t["factors"] for t in rep["diagonal_terms"]],
                [[0, 0], [1, 1], [2, 2]],
            )
            self.assertEqual(
                [t["factors"] for t in rep["doubled_cross_terms"]],
                [[0, 1], [0, 2], [1, 2]],
            )
            self.assertTrue(all(t["weight"] == 1 for t in rep["diagonal_terms"]))
            self.assertTrue(all(t["weight"] == 2 for t in rep["doubled_cross_terms"]))
            self.assertEqual(rec["equivalence"]["exact_numeric"]["passed"], 16)
        self.assertEqual(
            upper["structure_signature"]["sha256"],
            ordered["structure_signature"]["sha256"],
        )

    def test_negative_and_adversarial_refusals(self) -> None:
        expected = {
            "malformed_missing_operand.S": "MalformedInstruction",
            "unsupported_mnemonic.S": "UnsupportedMnemonic",
            "unaligned_load.S": "UnalignedLimbAccess",
            "no_lattice_product.S": "NoLatticeProduct",
            "incomplete_missing_term.S": "IncompleteLattice",
            "duplicate_term.S": "DuplicateTerm",
            "missing_high_half.S": "PartialProductWord",
            "diagonal_only.S": "IncompleteLattice",
            "mixed_families.S": "MixedFamilies",
            "noncontiguous_family.S": "NonContiguousFamilyIndices",
            "square_missing_double.S": "NumericEquivalenceFailed",
            "square_missing_cross.S": "IncompleteLattice",
            "adversarial_comment.S": "IncompleteLattice",
            "position_conflict.S": "PositionConflict",
        }
        for name, code in expected.items():
            path = f"research/dev-corpus/product-lattice/negative/{name}"
            rec = self.by_path[path]
            self.assertEqual(rec["status"], "refused", path)
            self.assertEqual(rec["refusal"]["code"], code, path)

    def test_refusal_summary_counts(self) -> None:
        s = self.report["summary"]
        self.assertEqual(
            s["refusal_codes"],
            {
                "DuplicateTerm": 1,
                "IncompleteLattice": 4,
                "MalformedInstruction": 1,
                "MixedFamilies": 1,
                "NoLatticeProduct": 1,
                "NonContiguousFamilyIndices": 1,
                "NumericEquivalenceFailed": 1,
                "PartialProductWord": 1,
                "PositionConflict": 1,
                "UnalignedLimbAccess": 1,
                "UnsupportedMnemonic": 1,
            },
        )

    def test_register_rename_and_comment_strip_invariance(self) -> None:
        original_path = FIXTURE_ROOT / "schoolbook_arm_n3_altreg.S"
        text = original_path.read_text(encoding="utf-8")
        regs = sorted(set(re.findall(r"\bx\d+\b", text)))
        # Rotate register names deterministically.
        mapping = {reg: regs[(i + 5) % len(regs)] for i, reg in enumerate(regs)}
        renamed = re.sub(
            r"\bx\d+\b", lambda m: mapping[m.group(0)], text
        )
        stripped = "\n".join(
            line.split("//", 1)[0] for line in renamed.splitlines()
        )
        before = self.tool.recognize_program(self.tool.decode_text(text, "orig"))
        after = self.tool.recognize_program(self.tool.decode_text(stripped, "renamed"))
        self.assertEqual(before["status"], "recognized")
        self.assertEqual(after["status"], "recognized")
        self.assertEqual(
            before["structure_signature"]["sha256"],
            after["structure_signature"]["sha256"],
        )
        self.assertEqual(after["schedule"]["class"], before["schedule"]["class"])
        self.assertEqual(after["lattice"]["sizes"], before["lattice"]["sizes"])

    def test_no_register_or_task_specific_branch_in_recognizer(self) -> None:
        recognizer_sources = []
        for fn in (
            self.tool.Pass._attach_product,
            self.tool.Pass._add_or_sub,
            self.tool._schedule_features,
            self.tool._canonical_signature,
            self.tool._recognize_program,
        ):
            recognizer_sources.append(inspect.getsource(fn))
        joined = "\n".join(recognizer_sources)
        for forbidden in (
            r"\bx[0-9]+\b",
            r"\brax\b",
            r"\brdi\b",
            r"schoolbook_arm",
            r"bignum_madd",
            r"bignum_montmul",
            r"T11\.116",
            r"xcii742",
        ):
            self.assertIsNone(re.search(forbidden, joined, re.IGNORECASE), forbidden)

    def test_karatsuba_certification_and_refusals(self) -> None:
        k = self.report["karatsuba"]
        self.assertEqual(k["status"], "certified")
        self.assertEqual(len(k["cases"]), 5)
        for case in k["cases"]:
            self.assertTrue(case["certified"])
            self.assertEqual(case["passed"], case["vectors"])
            self.assertEqual(case["failed"], 0)
            self.assertIn("decomposition", case["identities"])
            self.assertIn("recomposition", case["identities"])
        self.assertEqual(
            [r["status"] for r in k["refusals"]], ["refused"] * 5
        )
        self.assertEqual(
            [r["refusal"]["code"] for r in k["refusals"]],
            [
                "InvalidWidth",
                "InvalidWidth",
                "InvalidLimbCount",
                "InvalidSplit",
                "InvalidSplit",
            ],
        )
        # Independent exact identity check at a fresh split.
        cert = self.tool.certify_karatsuba(64, 5, 2, trials=8)
        self.assertTrue(cert["certified"])
        self.assertEqual(cert["passed"], 8)

    def test_forbidden_human_proof_inputs_fail_closed(self) -> None:
        for bad in (
            Path("/tmp/nonexistent/.bench/ml_files/foo.txt"),
            Path("/tmp/nonexistent/.bench/toplevel-thms/x.ml"),
            Path("/tmp/nonexistent/.bench/s2n-bignum/arm/proofs/top.ml"),
            Path("/tmp/nonexistent/some_proof.ml"),
        ):
            rec = self.tool.recognize_file(bad)
            self.assertEqual(rec["status"], "refused")
            self.assertEqual(rec["refusal"]["code"], "ForbiddenInputPath")
            self.assertIsNone(rec["sha256"])

    def test_report_rebuild_is_byte_identical(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            # Minimal mirror: fixture roots plus output path.
            for rel in (
                "research/dev-corpus/product-lattice",
                "research/dev-corpus/mont",
            ):
                src = REPO_ROOT / rel
                dst = root / rel
                dst.mkdir(parents=True, exist_ok=True)
                for p in src.rglob("*.S"):
                    target = dst / p.relative_to(src)
                    target.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copy2(p, target)
            out = root / "out.json"
            result = subprocess.run(
                [
                    sys.executable,
                    str(TOOL),
                    "--root",
                    str(root),
                    "--write-results",
                    str(out.relative_to(root)),
                ],
                capture_output=True,
                text=True,
                cwd=str(root),
            )
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertEqual(out.read_bytes(), RESULTS.read_bytes())


if __name__ == "__main__":
    unittest.main()
