#!/usr/bin/env python3
"""Tests for tools/mutation_harness.py (T11.117.8).

Standard library only.  No HOL, cargo, network, or human proof path is read.
Run with:
    python3 -m unittest tests.test_mutation_harness -v
"""

from __future__ import annotations

import copy
import json
import os
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPO_ROOT / "tools"))

import concrete_counterexample as cc  # noqa: E402
import mutation_harness as mh  # noqa: E402

SYNTHETIC_SOURCE = """\
.text
.balign 4
.globl demo
.type demo, %function
demo:
\tldr\tx3, [x2]
\tmov\tx20, xzr
\tmul\tx21, x3, x1
\tumulh\tx22, x3, x1
\tadds\tx21, x21, x20
\tadc\tx22, x22, xzr
\tmov\tx20, x22
\tstr\tx21, [x0]
\tret
.size demo, .-demo
"""

SYNTHETIC_QUERY = """\
`!z c x a pc.
        nonoverlapping (word pc,0x20) (z,8 * 1)
        ==> ensures arm
             (\\s. C_ARGUMENTS [z; c; x] s /\\ bignum_from_memory (x,1) s = a)
             (\\s. (a < 2 EXP 0
                   ==> bignum_from_memory (z,1) s =
                       (val c * a) MOD p_demo))
             (MAYCHANGE [PC])`
"""


def strip_timing(result: dict) -> dict:
    out = copy.deepcopy(result)
    for key in ("elapsed_ms", "detection_ms", "minimization_ms", "total_ms"):
        out.pop(key, None)
    return out


class MutationHarnessTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.row = mh.load_row(
            mh.DEFAULT_MANIFEST,
            mh.DEFAULT_TASK,
            mh.DEFAULT_SOURCE,
        )
        cls.mutants, cls.excluded = mh.generate_mutants(cls.row.instructions, 6)

    def test_generation_is_deterministic_and_bounded(self) -> None:
        first, first_excluded = mh.generate_mutants(self.row.instructions, 6)
        second, second_excluded = mh.generate_mutants(self.row.instructions, 6)
        self.assertEqual([m.to_json() for m in first], [m.to_json() for m in second])
        self.assertEqual(first_excluded, second_excluded)
        self.assertEqual(len(first), 100)
        self.assertEqual(len({m.canonical_sha256 for m in first}), 100)
        self.assertEqual([m.id for m in first], [f"M{i:03d}" for i in range(1, 101)])
        operators = {m.operator for m in first}
        self.assertEqual(operators, {"drop", "flip", "swap"})
        self.assertEqual(len(self.excluded), 1)
        self.assertEqual(self.excluded[0]["index"], 41)
        self.assertIn("dead", self.excluded[0]["reason"])
        subset_a = [m.id for m in mh.select_kernel_subset(first, 5)]
        subset_b = [m.id for m in mh.select_kernel_subset(second, 5)]
        self.assertEqual(subset_a, subset_b)
        self.assertEqual(len(subset_a), 5)
        killed_ids = {m.id for m in first if m.operator == "flip" and m.category == "ldr"}
        eligible = [m.id for m in mh.select_kernel_subset(first, 3, killed_ids)]
        self.assertTrue(set(eligible) <= killed_ids)

    def test_mutant_source_rendering_handles_drop_flip_swap(self) -> None:
        for operator in ("drop", "flip", "swap"):
            mutant = next(m for m in self.mutants if m.operator == operator)
            text = mh.render_mutant_source(
                self.row.source_text, self.row, mutant.instructions
            )
            self.assertNotEqual(text, self.row.source_text)
            extracted, _ = mh.extract_instructions(text)
            self.assertEqual(extracted, mutant.instructions)
        drop = next(m for m in self.mutants if m.operator == "drop")
        self.assertEqual(len(drop.instructions), len(self.row.instructions) - 1)

    def test_fast_search_kills_representative_mutants_and_never_proves(self) -> None:
        baseline = mh.fast_search_one(
            self.row.instructions, seed=11708, random_cases=16, name="baseline"
        )
        self.assertEqual(baseline["status"], "no_counterexample_found")
        self.assertFalse(baseline["proves_correct"])
        self.assertTrue(baseline["bounded"])
        self.assertTrue(baseline["coverage_limited"])
        self.assertIsNone(baseline["counterexample"])

        for operator in ("drop", "flip", "swap"):
            mutant = next(
                m
                for m in self.mutants
                if m.operator == operator
                and m.id
                not in {
                    "M011", "M039", "M041", "M053", "M080", "M081",
                    "M083", "M086", "M100",
                }
            )
            result = mh.fast_search_one(
                mutant.instructions, seed=11708, random_cases=16, name=mutant.id
            )
            self.assertEqual(result["status"], "counterexample", mutant.description)
            self.assertTrue(result["rejected"])
            self.assertFalse(result["proves_correct"])
            self.assertIsNotNone(result["counterexample"])

    def test_fast_evaluation_reports_score_and_survivor_defects(self) -> None:
        result = mh.fast_evaluate_row(
            self.row,
            self.mutants,
            seed=11708,
            random_cases=16,
        )
        self.assertEqual(result["mutant_count"], 100)
        self.assertEqual(result["killed_fast"], 91)
        self.assertEqual(result["survived_fast"], 9)
        self.assertEqual(result["fast_mutation_score"], "91/100")
        self.assertFalse(result["baseline_proves_correct"])
        self.assertEqual(result["baseline"]["status"], "no_counterexample_found")
        survivors = {entry["id"]: entry for entry in result["survivors"]}
        self.assertEqual(
            set(survivors),
            {"M011", "M039", "M041", "M053", "M080", "M081", "M083", "M086", "M100"},
        )
        for entry in survivors.values():
            self.assertFalse(entry["killed_fast"])
            self.assertIn("defect", entry)
            self.assertTrue(entry["defect"])
        for entry in result["mutants"]:
            if entry["killed_fast"]:
                self.assertEqual(entry["status"], "counterexample")
                self.assertFalse(entry["proves_correct"])

    def test_statement_generation_and_refusal_are_deterministic(self) -> None:
        statement = mh.read_text_allowed(mh.DEFAULT_STATEMENT)
        first = mh.generate_statement_mutants(statement)
        second = mh.generate_statement_mutants(statement)
        self.assertEqual([m.to_json() for m in first], [m.to_json() for m in second])
        self.assertEqual([m.id for m in first], ["S1", "S2"])
        self.assertEqual([m.operator for m in first], ["weaken_conclusion", "loosen_precondition"])
        entry = mh.load_manifest_entry(mh.DEFAULT_MANIFEST, mh.DEFAULT_TASK)
        self.assertIsNone(
            mh.statement_refusal_reason(statement.encode("utf-8"), entry)
        )
        for mutant in first:
            reason = mh.statement_refusal_reason(
                mutant.statement.encode("utf-8"), entry
            )
            self.assertIsNotNone(reason)
            self.assertIn("statement-digest-mismatch", reason)
        with self.assertRaises(mh.MalformedInput) as captured:
            mh.generate_statement_mutants("not a theorem statement")
        self.assertEqual(captured.exception.reason, "statement-pattern")

    def test_statement_binding_checker_refuses_mutants(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "statements"
            result = mh.statement_refusal_run(
                mh.DEFAULT_STATEMENT,
                mh.DEFAULT_MANIFEST,
                mh.DEFAULT_TASK,
                out_dir=out,
                binding_script=mh.HERE / "sealed_capture_binding.sh",
            )
            self.assertEqual(result["refused_count"], 2)
            self.assertEqual(result["total"], 2)
            for record in result["mutants"]:
                self.assertTrue(record["refused_by_digest_checker"])
                self.assertTrue(record["refused_by_binding_checker"])
                self.assertEqual(record["binding_lookup"]["rc"], 4)
                self.assertIn("does not match the sealed query", record["binding_lookup"]["stderr"])

    @unittest.skipUnless(
        (REPO_ROOT / "target/debug/adjudicate").is_file(),
        "adjudicate binary not built",
    )
    def test_adjudicator_refuses_mutated_conclusion_digest(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            original = "37" * 32
            mutated = "ab" * 32
            object_sha = "0c" * 32
            transcript = tmp_path / "verdict.transcript"
            transcript.write_text(
                "===VERDICT=== status=checked theorem=P_CMUL_DEV_N6_CORRECT "
                f"conclusion_sha256={original} hyp=0 frees=0 axiom_mask=1,2,3 "
                f"object_sha256={object_sha}\n===END===\n",
                encoding="utf-8",
            )
            answer = tmp_path / "answer.fed"
            answer.write_bytes(b"(TAC)\n")
            result = mh.run_adjudicator_mismatch(
                REPO_ROOT / "target/debug/adjudicate",
                "P_CMUL_DEV_N6_CORRECT",
                mutated,
                object_sha,
                answer,
                mh.sha256_file(answer),
                transcript,
                mh.DEFAULT_TASK,
            )
            self.assertTrue(result["refused"])
            self.assertTrue(result["conclusion_mismatch"])
            self.assertEqual(result["rc"], 1)
            self.assertIn("ConclusionMismatch", result["stderr"])

    def test_statement_run_refuses_original_digest_as_not_mutated(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            transcript = tmp_path / "verdict.transcript"
            transcript.write_text("===END===\n", encoding="utf-8")
            answer = tmp_path / "answer.fed"
            answer.write_bytes(b"(TAC)\n")
            digest_path = tmp_path / "digests.json"
            original = "37" * 32
            digest_path.write_text(
                json.dumps({"S1": original, "S2": "ab" * 32}), encoding="utf-8"
            )
            with self.assertRaises(mh.MalformedInput) as captured:
                mh.statement_refusal_run(
                    mh.DEFAULT_STATEMENT,
                    mh.DEFAULT_MANIFEST,
                    mh.DEFAULT_TASK,
                    out_dir=tmp_path / "statements",
                    adjudicator=REPO_ROOT / "target/debug/adjudicate",
                    transcript=transcript,
                    answer=answer,
                    object_sha256="0c" * 32,
                    mutated_digests=json.loads(digest_path.read_text()),
                    original_conclusion_sha256=original,
                )
            self.assertEqual(captured.exception.reason, "digest-not-mutated")

    def test_no_false_acceptance_in_capture_classification(self) -> None:
        checked_stdout = (
            "===VERDICT=== status=checked theorem=P_CMUL_DEV_N6_CORRECT "
            "conclusion_sha256=aa hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=bb\n"
            "sealed: CHECKED: kernel rc=0, adjudicator rc=0\n"
        )
        accepted = mh.parse_capture_evidence(0, checked_stdout, "", False)
        self.assertFalse(accepted["killed"])
        self.assertEqual(accepted["status"], "accepted_false_mutant_defect")

        refused_stderr = (
            "Rejection: TacticException\n"
            "sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)\n"
        )
        killed = mh.parse_capture_evidence(5, "", refused_stderr, False)
        self.assertTrue(killed["killed"])
        self.assertTrue(killed["adjudicator_rejected"])
        self.assertEqual(killed["status"], "killed_kernel_or_adjudicator")

        cap_refusal = (
            "cap.sh: cannot set RLIMIT_AS to 16777216K; refusing to run uncapped\n"
        )
        blocked = mh.parse_capture_evidence(3, "", cap_refusal, False)
        self.assertFalse(blocked["killed"])
        self.assertTrue(blocked["cap_refusal"])
        self.assertEqual(blocked["status"], "blocked_cap_or_timeout")

        pre_kernel = (
            "sealed: refused: query sha256 11 does not match the sealed query 22\n"
        )
        blocked2 = mh.parse_capture_evidence(4, "", pre_kernel, False)
        self.assertFalse(blocked2["killed"])
        self.assertTrue(blocked2["pre_kernel_refusal"])
        self.assertEqual(blocked2["status"], "blocked_pre_kernel_refusal")

        ambiguous = mh.parse_capture_evidence(1, "", "some unrelated error\n", False)
        self.assertFalse(ambiguous["killed"])
        self.assertEqual(ambiguous["status"], "blocked_ambiguous")

    def test_malformed_inputs_are_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            # malformed manifest JSON
            bad_json = tmp_path / "bad.json"
            bad_json.write_text("{not json", encoding="utf-8")
            with self.assertRaises(mh.MalformedManifest) as captured:
                mh.load_manifest_entry(bad_json, mh.DEFAULT_TASK)
            self.assertEqual(captured.exception.reason, "malformed-manifest")

            # unknown task and duplicate task
            manifest = {
                "tasks": [
                    {
                        "task": "x",
                        "arch": "arm",
                        "object_path": "o.o",
                        "object_sha256": "0" * 64,
                        "statement_path": "q.txt",
                        "statement_sha256": "1" * 64,
                    },
                    {
                        "task": "x",
                        "arch": "arm",
                        "object_path": "o.o",
                        "object_sha256": "0" * 64,
                        "statement_path": "q.txt",
                        "statement_sha256": "1" * 64,
                    },
                ]
            }
            dup = tmp_path / "dup.json"
            dup.write_text(json.dumps(manifest), encoding="utf-8")
            with self.assertRaises(mh.MalformedManifest) as captured:
                mh.load_manifest_entry(dup, "x")
            self.assertEqual(captured.exception.reason, "duplicate-task")
            with self.assertRaises(mh.MalformedManifest) as captured:
                mh.load_manifest_entry(dup, "missing")
            self.assertEqual(captured.exception.reason, "unknown-task")

            # malformed / unsupported source
            with self.assertRaises(mh.MalformedSource) as captured:
                mh.extract_instructions("\t!bad\n")
            self.assertEqual(captured.exception.reason, "malformed-source")
            with self.assertRaises(mh.MalformedSource) as captured:
                mh.extract_instructions("// only a comment\n")
            self.assertEqual(captured.exception.reason, "empty-source")
            with self.assertRaises(mh.MalformedSource) as captured:
                mh.generate_mutants(("nop",), 6)
            self.assertEqual(captured.exception.reason, "missing-ret")
            with self.assertRaises(mh.MalformedSource) as captured:
                mh.generate_mutants(("sdiv x0, x1, x2", "ret"), 6)
            self.assertEqual(captured.exception.reason, "uncompilable-instructions")
            with self.assertRaises(mh.MalformedInput) as captured:
                mh.generate_mutants(self.row.instructions, 0)
            self.assertEqual(captured.exception.reason, "bad-width")

            # malformed concrete inputs and precondition violation
            task = mh.CmulDevTask(self.row.instructions, width=6)
            with self.assertRaises(cc.MalformedInput) as captured:
                task.build_case((0,) * 7, "not_a_mode")
            self.assertEqual(captured.exception.reason, "bad-alias-mode")
            with self.assertRaises(cc.MalformedInput) as captured:
                task.build_case((1 << 64,) + (0,) * 6, "disjoint")
            self.assertEqual(captured.exception.reason, "bad-values")
            with self.assertRaises(cc.MalformedInput) as captured:
                task.build_case((1, 0, 0, 0, 0, 0, 1), "disjoint")
            self.assertEqual(captured.exception.reason, "precondition-violated")
            with self.assertRaises(cc.MalformedInput) as captured:
                cc.execute(task.routine, {}, {}, initial_flags={"CC": 1})
            self.assertEqual(captured.exception.reason, "malformed-flags")

            # missing statement / object and digest mismatches via load_row
            with self.assertRaises(mh.MalformedInput) as captured:
                mh.load_row(
                    mh.DEFAULT_MANIFEST,
                    mh.DEFAULT_TASK,
                    mh.DEFAULT_SOURCE,
                    statement_path=tmp_path / "missing.txt",
                )
            self.assertEqual(captured.exception.reason, "missing-statement")
            bad_statement = tmp_path / "query.txt"
            bad_statement.write_text("`!x. T`", encoding="utf-8")
            with self.assertRaises(mh.MalformedManifest) as captured:
                mh.load_row(
                    mh.DEFAULT_MANIFEST,
                    mh.DEFAULT_TASK,
                    mh.DEFAULT_SOURCE,
                    statement_path=bad_statement,
                )
            self.assertEqual(captured.exception.reason, "statement-digest-mismatch")

    def test_forbidden_proof_paths_are_refused_before_read(self) -> None:
        forbidden = [
            ".bench/s2n-bignum/arm/proofs/bignum_add.ml",
            ".bench/s2n-bignum/x86/proofs/bignum_add.ml",
            ".bench/ml_files/some.ml",
            ".bench/toplevel-thms/thing.ml",
        ]
        for rel in forbidden:
            with self.subTest(path=rel):
                with self.assertRaises(mh.ForbiddenProofAccess) as captured:
                    mh.read_text_allowed(REPO_ROOT / rel)
                self.assertEqual(captured.exception.reason, "forbidden-proof-access")
        with self.assertRaises(mh.ForbiddenProofAccess):
            mh.load_row(
                mh.DEFAULT_MANIFEST,
                mh.DEFAULT_TASK,
                REPO_ROOT / ".bench/ml_files/x.S",
            )

    def test_emission_capture_one_records_success_and_refusal(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            mutant = next(m for m in self.mutants if m.id == "M011")
            ok_emitter = tmp_path / "fake_emit_ok.sh"
            ok_emitter.write_text(
                "#!/bin/sh\n"
                "while [ \"$#\" -gt 0 ]; do\n"
                "  if [ \"$1\" = \"--out\" ]; then out=\"$2\"; fi\n"
                "  shift\n"
                "done\n"
                "printf '(TAC)\\n' > \"$out\"\n",
                encoding="utf-8",
            )
            ok_emitter.chmod(ok_emitter.stat().st_mode | stat.S_IXUSR)
            rec = mh.emission_capture_one(
                self.row,
                mutant,
                emitter=ok_emitter,
                answer_out=tmp_path / "answer.txt",
                workdir=tmp_path / "work_ok",
                dev_object_root=tmp_path,
                cap="128M",
                timeout_s=30,
                expected_answer_sha256="00" * 32,
            )
            self.assertEqual(rec["rc"], 0)
            self.assertTrue(rec["answer_written"])
            self.assertEqual(rec["answer_bytes"], 6)
            self.assertEqual(
                rec["answer_sha256"],
                mh.sha256_file(tmp_path / "answer.txt"),
            )
            self.assertFalse(rec["matches_expected_answer"])
            self.assertIn("--dev-object-root", rec["command"])
            self.assertTrue((tmp_path / "work_ok" / "emission-result.json").is_file())

            bad_emitter = tmp_path / "fake_emit_bad.sh"
            bad_emitter.write_text("#!/bin/sh\necho refused >&2\nexit 7\n", encoding="utf-8")
            bad_emitter.chmod(bad_emitter.stat().st_mode | stat.S_IXUSR)
            refused = mh.emission_capture_one(
                self.row,
                mutant,
                emitter=bad_emitter,
                answer_out=tmp_path / "missing_answer.txt",
                workdir=tmp_path / "work_bad",
                dev_object_root=tmp_path,
                cap="128M",
                timeout_s=30,
            )
            self.assertEqual(refused["rc"], 7)
            self.assertFalse(refused["answer_written"])
            self.assertIsNone(refused["answer_sha256"])
            self.assertIn("refused", refused["stderr"])

    def test_kernel_parser_accepts_attempt_budget_and_sealed_capture_rejects_bad(self) -> None:
        args = mh.build_parser().parse_args(
            [
                "kernel",
                "--mutant-id",
                "M011",
                "--answer",
                "a.answer",
                "--library-dir",
                "lib",
                "--workdir",
                "wd",
                "--attempt-budget",
                "1",
            ]
        )
        self.assertEqual(args.attempt_budget, 1)
        default_args = mh.build_parser().parse_args(
            [
                "kernel",
                "--mutant-id",
                "M011",
                "--answer",
                "a.answer",
                "--library-dir",
                "lib",
                "--workdir",
                "wd",
            ]
        )
        self.assertIsNone(default_args.attempt_budget)
        for bad in ("0", "-1", "abc"):
            with self.subTest(bad=bad):
                proc = subprocess.run(
                    [
                        str(REPO_ROOT / "tools/sealed_capture.sh"),
                        "--attempt-budget",
                        bad,
                        "--task",
                        "arm.fixture.FIXTURE_CORRECT",
                        "--arch",
                        "arm",
                        "--library-dir",
                        str(REPO_ROOT),
                    ],
                    capture_output=True,
                    text=True,
                    check=False,
                )
                self.assertEqual(proc.returncode, 2, proc.stdout + proc.stderr)
                self.assertIn("--attempt-budget must be a positive integer", proc.stderr)

    def test_attempt_ledger_init_preregisters_budget_and_refuses_change(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            ledger = root / "attempt-ledger.json"
            transcript = root / "verdict.transcript"
            transcript.write_text(
                "===VERDICT=== status=checked theorem=FIXTURE_CORRECT "
                "conclusion_sha256=" + "a" * 64 + " hyp=0 frees=0 axiom_mask=1,2,3 "
                "object_sha256=" + "b" * 64 + "\n===END===\n",
                encoding="utf-8",
            )
            ledger_tool = str(REPO_ROOT / "tools/attempt_ledger.py")
            budget_tool = str(REPO_ROOT / "tools/attempt_budget.py")
            init_cmd = [
                sys.executable,
                ledger_tool,
                "init",
                "--ledger",
                str(ledger),
                "--task",
                "arm.fixture.FIXTURE_CORRECT",
                "--arch",
                "arm",
                "--default-constructor",
                "ARM_MK_EXEC_RULE",
                "--attempt-budget",
                "1",
            ]
            first = subprocess.run(init_cmd, capture_output=True, text=True, check=False)
            self.assertEqual(first.returncode, 0, first.stdout + first.stderr)
            self.assertIn("attempt_budget=1", first.stdout)
            data = json.loads(ledger.read_text(encoding="utf-8"))
            self.assertEqual(data["attempt_budget"], 1)
            self.assertEqual(data["attempts"], [])
            second = subprocess.run(init_cmd, capture_output=True, text=True, check=False)
            self.assertEqual(second.returncode, 1)
            self.assertIn("ledger-exists", second.stderr)
            record_cmd = [
                sys.executable,
                ledger_tool,
                "record",
                "--ledger",
                str(ledger),
                "--task",
                "arm.fixture.FIXTURE_CORRECT",
                "--arch",
                "arm",
                "--default-constructor",
                "ARM_MK_EXEC_RULE",
                "--constructor",
                "ARM_MK_EXEC_RULE",
                "--switch-kind",
                "default",
                "--kernel-rc",
                "0",
                "--transcript",
                str(transcript),
                "--attempt-budget",
                "1",
            ]
            rec = subprocess.run(record_cmd, capture_output=True, text=True, check=False)
            self.assertEqual(rec.returncode, 0, rec.stdout + rec.stderr)
            over = subprocess.run(record_cmd, capture_output=True, text=True, check=False)
            self.assertEqual(over.returncode, 1)
            self.assertIn("attempt-budget-exhausted", over.stderr)
            fin = subprocess.run(
                [
                    sys.executable,
                    ledger_tool,
                    "finalize",
                    "--ledger",
                    str(ledger),
                    "--outcome",
                    "checked",
                    "--status",
                    "passing",
                    "--reason",
                    "adjudicated-checked",
                    "--adjudicator-rc",
                    "0",
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(fin.returncode, 0, fin.stdout + fin.stderr)
            val = subprocess.run(
                [sys.executable, ledger_tool, "validate", "--ledger", str(ledger)],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(val.returncode, 0, val.stdout + val.stderr)
            self.assertIn("attempt_ledger: OK", val.stdout)
            chk = subprocess.run(
                [
                    sys.executable,
                    budget_tool,
                    "check-ledger",
                    "--ledger",
                    str(ledger),
                    "--budget",
                    "1",
                    "--target",
                    "arm.fixture.FIXTURE_CORRECT",
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(chk.returncode, 0, chk.stdout + chk.stderr)
            self.assertIn('"ok":true', chk.stdout)

    def test_concrete_initial_flags_are_observable(self) -> None:
        routine = cc.compile_routine(
            "flag_probe", "arm", ["adds x0, x1, x2", "adc x3, x4, x5", "ret"]
        )
        memory: dict[int, int] = {}
        regs = {"x1": 1, "x2": 2, "x4": 5, "x5": 6}
        without = cc.execute(routine, regs, memory, initial_flags={"C": 0})
        with_carry = cc.execute(routine, regs, memory, initial_flags={"C": 1})
        self.assertEqual(without.registers[3], 11)
        # adds 1+2 = 3 does not set carry, so C stays 0 for both; use an
        # overflowing add to prove the initial flag is consumed.
        routine2 = cc.compile_routine(
            "flag_probe2", "arm", ["adc x3, x4, x5", "ret"]
        )
        self.assertEqual(
            cc.execute(routine2, regs, memory, initial_flags={"C": 0}).registers[3],
            11,
        )
        self.assertEqual(
            cc.execute(routine2, regs, memory, initial_flags={"C": 1}).registers[3],
            12,
        )


if __name__ == "__main__":
    unittest.main()
