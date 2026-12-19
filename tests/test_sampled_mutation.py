#!/usr/bin/env python3
"""Tests for tools/sampled_mutation.py (T11.119.8).

Standard library only.  No HOL, cargo, network, or human proof path is read.
Run with:
    python3 -m unittest tests.test_sampled_mutation -v
"""

from __future__ import annotations

import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPO_ROOT / "tools"))

import mutation_harness as mh  # noqa: E402
import sampled_mutation as sm  # noqa: E402

EVIDENCE_DIR = REPO_ROOT / "research/experiments/xcii772"


class SampledMutationTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.sample = sm.build_sample()
        cls.by_task = {entry["task"]: entry for entry in cls.sample["selected"]}
        with (EVIDENCE_DIR / "results.json").open(encoding="utf-8") as handle:
            cls.results = json.load(handle)
        cls.results_by_task = {
            row["task"]: row for row in cls.results.get("rows", [])
        }

    def test_sample_is_deterministic_and_covers_the_246_population(self) -> None:
        first = sm.canonical_json(sm.build_sample())
        second = sm.canonical_json(sm.build_sample())
        self.assertEqual(first, second)
        self.assertEqual(self.sample["sample_size"], 48)
        self.assertEqual(
            self.sample["population"]["eligible_self_contained_accepted"], 246
        )
        self.assertEqual(
            self.sample["population"]["excluded_pending_repair_unbound"], 33
        )
        selected = self.sample["selected"]
        self.assertEqual(len(selected), 48)
        self.assertEqual(len({item["task"] for item in selected}), 48)
        self.assertEqual([item["task"] for item in selected], sorted(item["task"] for item in selected))
        for item in selected:
            self.assertIn(item["arch"], ("arm", "x86"))
            self.assertFalse(item["construction"].startswith("pending"))
            self.assertNotIn("/proofs/", item["observation_path"])
            self.assertNotIn("/proofs/", item["object_path"])
        strata = self.sample["strata"]
        self.assertEqual(len(strata), self.sample["stratum_count"])
        self.assertEqual(sum(item["population"] for item in strata), 246)
        self.assertEqual(sum(item["sample"] for item in strata), 48)
        for item in strata:
            self.assertGreaterEqual(item["sample"], 1)
            self.assertLessEqual(item["sample"], item["population"])
            self.assertEqual(
                item["inclusion_probability"],
                f"{item['sample']}/{item['population']}",
            )
            self.assertEqual(len(item["selected"]), item["sample"])

    def test_generated_sample_bytes_are_reproducible(self) -> None:
        text = sm.canonical_json(self.sample)
        self.assertEqual(text, (EVIDENCE_DIR / "sample.json").read_text(encoding="utf-8"))

    def test_pending_repair_rows_are_excluded(self) -> None:
        excluded = set(self.sample["exclusions"]["pending_repair_unbound_tasks"])
        self.assertEqual(len(excluded), 33)
        selected = {item["task"] for item in self.sample["selected"]}
        self.assertFalse(excluded & selected)
        admission = sm.read_json_allowed(sm.ADMISSION_PATH)
        pending = {
            row["task"]
            for row in admission["rows"]
            if not row.get("strict_admission_eligible")
        }
        self.assertEqual(excluded, pending)

    def test_modulus_constants_match_cited_committed_sources(self) -> None:
        for name, info in sm.MODULI.items():
            text = mh.read_text_allowed(sm.ROOT / info["source"])
            value = info["value"]
            self.assertTrue(
                str(value) in text or f"0x{value:X}".lower() in text.lower(),
                f"{name} not found in {info['source']}",
            )

    def test_no_proof_path_access_is_refused_before_read(self) -> None:
        proof_paths = [
            REPO_ROOT / ".bench/s2n-bignum/arm/proofs/does-not-exist.ml",
            REPO_ROOT / ".bench/s2n-bignum/x86/proofs/does-not-exist.ml",
            REPO_ROOT / ".bench/ml_files/does-not-exist",
            REPO_ROOT / ".bench/toplevel-thms/does-not-exist.ml",
        ]
        for path in proof_paths:
            with self.assertRaises(mh.ForbiddenProofAccess):
                sm.path_sha256(path)
            with self.assertRaises(mh.Refusal):
                sm.read_json_allowed(path)
        with self.assertRaises(sm.SampledRefusal) as captured:
            sm.preprocess_source(proof_paths[0])
        self.assertEqual(captured.exception.reason, "forbidden-proof-access")

    def test_statement_mutants_generated_for_every_sampled_row(self) -> None:
        for entry in self.sample["selected"]:
            text = mh.read_text_allowed(sm.ROOT / entry["query_path"])
            original_sha = sm.sha256_text(text)
            mutants = sm.generate_generic_statement_mutants(text)
            self.assertEqual([m["id"] for m in mutants], ["S1", "S2"], entry["task"])
            self.assertEqual(
                [m["operator"] for m in mutants],
                ["weaken_conclusion", "loosen_precondition"],
            )
            for mutant in mutants:
                self.assertIn(mutant["new_text"], ("(\\s. T)", "(\\s'. T)"))
                self.assertNotEqual(mutant["mutant_statement"], text)
                self.assertNotEqual(mutant["mutant_statement_sha256"], original_sha)
        for row in self.results["rows"]:
            st = row["statement_mutation"]
            self.assertEqual(st["status"], "evaluated")
            self.assertEqual(st["mutants_generated"], 2)
            self.assertEqual(st["refused"], 2)
            self.assertEqual(st["accepted_defects"], 0)
            self.assertEqual(st["refusal_score"], "2/2")
            for mutant in st["mutants"]:
                self.assertTrue(mutant["digest_refused"])
                self.assertTrue(mutant["refused_by_binding_checker"])
                self.assertEqual(mutant["binding_lookup"]["rc"], 4)

    def test_spec_derivation_and_honest_refusals(self) -> None:
        compiled = {
            "arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT": "add",
            "arm.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT": "mod",
            "arm.bignum_mux_6.BIGNUM_MUX_6_CORRECT": "mux",
            "arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT": "neg",
            "arm.bignum_optneg_p256.BIGNUM_OPTNEG_P256_CORRECT": "optneg",
            "arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT": "optneg",
        }
        for task, kind in compiled.items():
            entry = self.by_task[task]
            statement = mh.read_text_allowed(sm.ROOT / entry["query_path"])
            spec, refusal = sm.derive_spec(statement)
            self.assertIsNone(refusal, task)
            self.assertEqual(spec["kind"], kind)
        # x86 sample row: instruction mutation is refused, not killed.
        x86 = next(item for item in self.sample["selected"] if item["arch"] == "x86")
        statement = mh.read_text_allowed(sm.ROOT / x86["query_path"])
        inputs, problems = sm.input_evidence(x86)
        self.assertEqual(problems, [])
        result = sm.evaluate_instruction_mutation(x86, statement, inputs)
        self.assertEqual(result["status"], "refused")
        self.assertEqual(
            result["refusal"]["reason"], "unsupported-arch-concrete-model"
        )
        self.assertNotIn("mutants", result)
        # ARM row outside the straight-line concrete model: exact parser/model refusal.
        refused_arm = next(
            item
            for item in self.sample["selected"]
            if item["arch"] == "arm"
            and item["task"] not in compiled
        )
        statement = mh.read_text_allowed(sm.ROOT / refused_arm["query_path"])
        inputs, _ = sm.input_evidence(refused_arm)
        result = sm.evaluate_instruction_mutation(refused_arm, statement, inputs)
        self.assertEqual(result["status"], "refused")
        self.assertIn(
            result["refusal"]["reason"],
            ("concrete-model-unsupported", "no-concrete-spec-oracle", "parser-refusal"),
        )
        self.assertNotIn("mutants", result)

    def test_instruction_mutation_records_kills_and_survivor_defects(self) -> None:
        entry = self.by_task[
            "arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT"
        ]
        statement = mh.read_text_allowed(sm.ROOT / entry["query_path"])
        inputs, problems = sm.input_evidence(entry)
        self.assertEqual(problems, [])
        result = sm.evaluate_instruction_mutation(entry, statement, inputs)
        self.assertEqual(result["status"], "evaluated")
        self.assertEqual(result["baseline"]["status"], "no_counterexample_found")
        self.assertFalse(result["baseline"]["proves_correct"])
        self.assertGreater(result["mutants_generated"], 0)
        self.assertEqual(
            result["killed"] + result["survived"] + result["blocked_evaluation"],
            result["mutants_generated"],
        )
        self.assertEqual(result["score_denominator"], result["killed"] + result["survived"])
        self.assertEqual(
            result["mutation_score"],
            f"{result['killed']}/{result['score_denominator']}",
        )
        self.assertGreater(result["killed"], 0)
        survivors = [m for m in result["mutants"] if m["status"] == "survived"]
        self.assertGreaterEqual(len(survivors), 1)
        for mutant in survivors:
            self.assertTrue(mutant["defect_ledger_entry"])
            self.assertTrue(mutant["defect"])
            self.assertIn("survivor", mutant["defect"])
        for mutant in result["mutants"]:
            if mutant["status"] == "killed":
                self.assertIsNotNone(mutant["counterexample"])
                self.assertFalse(mutant["proves_correct"])
                self.assertEqual(mutant["status"], "killed")

    def test_score_accounting_excludes_blocked_rows_and_records_survivors(self) -> None:
        rows = [
            {
                "instruction_mutation": {
                    "status": "evaluated",
                    "mutants_generated": 4,
                    "killed": 2,
                    "survived": 1,
                    "blocked_evaluation": 1,
                },
                "statement_mutation": {
                    "status": "evaluated",
                    "mutants_generated": 2,
                    "refused": 2,
                    "accepted_defects": 0,
                    "blocked_evaluation": 0,
                },
            },
            {
                "instruction_mutation": {
                    "status": "refused",
                    "refusal": {"reason": "unsupported-arch-concrete-model"},
                },
                "statement_mutation": {
                    "status": "blocked",
                    "refusal": {"reason": "statement-layout-unrecognized"},
                },
            },
        ]
        agg = sm.aggregate_results(rows, [])
        self.assertEqual(agg["instruction"]["rows_evaluated"], 1)
        self.assertEqual(agg["instruction"]["rows_refused_or_blocked"], 1)
        self.assertEqual(agg["instruction"]["score_denominator"], 3)
        self.assertEqual(agg["instruction"]["mutation_score"], "2/3")
        self.assertEqual(agg["instruction"]["blocked_evaluation"], 1)
        self.assertEqual(
            agg["instruction"]["refusal_classes"],
            {"unsupported-arch-concrete-model": 1},
        )
        self.assertEqual(agg["statement"]["refusal_score"], "2/2")
        self.assertEqual(
            agg["statement"]["blocked_classes"],
            {"statement-layout-unrecognized": 1},
        )

    def test_committed_results_keep_every_survivor_and_aggregate(self) -> None:
        agg = self.results["aggregate"]
        self.assertEqual(agg["instruction"]["killed"], 293)
        self.assertEqual(agg["instruction"]["survived"], 16)
        self.assertEqual(agg["instruction"]["score_denominator"], 309)
        self.assertEqual(agg["instruction"]["mutation_score"], "293/309")
        self.assertEqual(agg["instruction"]["rows_evaluated"], 6)
        self.assertEqual(agg["instruction"]["rows_refused_or_blocked"], 42)
        self.assertEqual(
            agg["instruction"]["refusal_classes"],
            {"concrete-model-unsupported": 15, "unsupported-arch-concrete-model": 27},
        )
        self.assertEqual(agg["statement"]["refused"], 96)
        self.assertEqual(agg["statement"]["accepted_defects"], 0)
        self.assertEqual(agg["statement"]["refusal_score"], "96/96")
        # Every surviving mutant in a row is present in the survivor ledger.
        row_survivors = []
        for row in self.results["rows"]:
            ins = row["instruction_mutation"]
            if ins.get("status") == "evaluated":
                for mutant in ins.get("mutants", []):
                    if mutant.get("status") == "survived":
                        row_survivors.append((row["task"], mutant["id"]))
        ledger = {(item["task"], item["mutant_id"]) for item in self.results["survivors"]}
        self.assertEqual(set(row_survivors), ledger)
        self.assertEqual(len(self.results["survivors"]), 16)
        for item in self.results["survivors"]:
            self.assertTrue(item["reason"])
        self.assertEqual(self.results["statement_defects"], [])

    def test_report_json_and_markdown_are_deterministic(self) -> None:
        sample = sm.build_sample()
        report_json = sm.build_report_json(sample, self.results)
        self.assertEqual(
            sm.canonical_json(report_json),
            (EVIDENCE_DIR / "report.json").read_text(encoding="utf-8"),
        )
        self.assertEqual(
            sm.render_report_md(report_json),
            (EVIDENCE_DIR / "report.md").read_text(encoding="utf-8"),
        )
        # Timings are not stored, so outputs remain byte-deterministic.
        for row in self.results["rows"]:
            ins = row["instruction_mutation"]
            for mutant in ins.get("mutants", []):
                for key in ("elapsed_ms", "detection_ms", "total_time_ms", "total_ms"):
                    self.assertNotIn(key, mutant)

    def test_evidence_blobs_are_under_8_mib(self) -> None:
        for name in ("sample.json", "results.json", "report.json", "report.md"):
            path = EVIDENCE_DIR / name
            self.assertTrue(path.is_file(), name)
            self.assertLess(path.stat().st_size, 8 * 1024 * 1024, name)

    def test_cli_check_modes_and_tamper_detection(self) -> None:
        proc = subprocess.run(
            [
                sys.executable,
                str(REPO_ROOT / "tools/sampled_mutation.py"),
                "sample",
                "--check",
                str(EVIDENCE_DIR / "sample.json"),
            ],
            cwd=REPO_ROOT,
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("sample check OK", proc.stdout)
        proc = subprocess.run(
            [
                sys.executable,
                str(REPO_ROOT / "tools/sampled_mutation.py"),
                "run",
                "--check",
                "--out-dir",
                str(EVIDENCE_DIR),
                "--work-dir",
                str(REPO_ROOT / ".bench/xcii772/test-work"),
            ],
            cwd=REPO_ROOT,
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("run check OK", proc.stdout)
        with tempfile.TemporaryDirectory() as tmp:
            bad = Path(tmp) / "sample.json"
            bad.write_text("{}\n", encoding="utf-8")
            proc = subprocess.run(
                [
                    sys.executable,
                    str(REPO_ROOT / "tools/sampled_mutation.py"),
                    "sample",
                    "--check",
                    str(bad),
                ],
                cwd=REPO_ROOT,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(proc.returncode, 1)
            self.assertIn("FAILED", proc.stderr)


if __name__ == "__main__":
    unittest.main()
