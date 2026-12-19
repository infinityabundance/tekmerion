#!/usr/bin/env python3
"""Tests for the kernel attempt ledger and constructor-switch accounting (T11.118.7).

These tests use the existing committed x86 failure-log excerpt
(`research/experiments/xcii555/evidence/x86-driver-excerpt.txt`) and temporary
synthetic transcripts.  They read no proof files and run no HOL process.

Run from the repository root:

    python3 -m unittest tests.test_t11_118_7_attempt_ledger -v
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

REPO = Path(__file__).resolve().parents[1]
TOOLS = REPO / "tools"
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

import attempt_ledger as al  # noqa: E402
import evidence_dimensions as ed  # noqa: E402
import re_adjudicate as radj  # noqa: E402
import sealed_clean_capture as scc  # noqa: E402

FAILURE_LOG = REPO / "research/experiments/xcii555/evidence/x86-driver-excerpt.txt"
X86_TOMONT_RECORD = (
    REPO
    / "research/dev-corpus/tomont-real/construction-records"
    / "x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT.construction.json"
)
LEDGER_TOOL = TOOLS / "attempt_ledger.py"
CAPTURE_SH = TOOLS / "sealed_capture.sh"
CLEAN_CAPTURE = TOOLS / "sealed_clean_capture.py"
PASS_TRANSCRIPT = (
    "===VERDICT=== status=checked theorem=FIXTURE_CORRECT "
    "conclusion_sha256=" + "a" * 64 + " hyp=0 frees=0 axiom_mask=1,2,3 "
    "object_sha256=" + "b" * 64 + "\n"
    "===RESIDUAL===\n===CLOSED===\n===END===\n"
)


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def failure_excerpt() -> str:
    lines = FAILURE_LOG.read_text(encoding="utf-8").splitlines()
    selected = [line for line in lines if "bytes_loaded" in line]
    if not selected:
        raise AssertionError(f"{FAILURE_LOG} carries no bytes_loaded failure line")
    return "\n".join(selected) + "\n"


def write_attempts(root: Path) -> tuple[Path, Path, Path]:
    attempt1 = root / "verdict.attempt1.transcript"
    attempt2 = root / "verdict.attempt2.transcript"
    attempt1.write_text(failure_excerpt(), encoding="utf-8")
    attempt2.write_text(PASS_TRANSCRIPT, encoding="utf-8")
    ledger = root / "attempt-ledger.json"
    return ledger, attempt1, attempt2


class AttemptLedgerTests(unittest.TestCase):
    def test_both_attempts_logged_and_automatic_retry_labelled(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            ledger_path, attempt1, attempt2 = write_attempts(root)
            al.record_attempt(
                str(ledger_path),
                task="x86.fixture.FIXTURE_CORRECT",
                arch="x86",
                default_constructor="X86_MK_EXEC_RULE",
                constructor="X86_MK_EXEC_RULE",
                kernel_rc=0,
                transcript_path=str(attempt1),
                switch_kind="default",
            )
            al.record_attempt(
                str(ledger_path),
                task="x86.fixture.FIXTURE_CORRECT",
                arch="x86",
                default_constructor="X86_MK_EXEC_RULE",
                constructor="X86_MK_CORE_EXEC_RULE",
                kernel_rc=0,
                transcript_path=str(attempt2),
                switch_kind="automatic_retry",
            )
            al.finalize_attempt(
                str(ledger_path),
                outcome="checked",
                status="passing",
                reason=al.REASON_ADJUDICATED_CHECKED,
                adjudicator_rc=0,
            )
            ledger, problems = al.validate_ledger_file(
                str(ledger_path), require_transcripts=True, expected_outcome="checked"
            )
            self.assertEqual(problems, [])
            assert ledger is not None
            self.assertEqual(len(ledger["attempts"]), 2)
            first, second = ledger["attempts"]
            self.assertEqual(first["attempt_index"], 1)
            self.assertEqual(first["constructor"], "X86_MK_EXEC_RULE")
            self.assertEqual(first["reason"], al.REASON_STRUCTURAL_MISMATCH)
            self.assertEqual(first["status"], "failed")
            self.assertFalse(first["automatic_retry"])
            self.assertFalse(first["manual_switch"])
            self.assertEqual(first["transcript_sha256"], sha256_file(attempt1))
            self.assertEqual(first["transcript_bytes"], attempt1.stat().st_size)
            self.assertEqual(second["attempt_index"], 2)
            self.assertEqual(second["constructor"], "X86_MK_CORE_EXEC_RULE")
            self.assertEqual(second["switch_kind"], "automatic_retry")
            self.assertTrue(second["automatic_retry"])
            self.assertFalse(second["manual_switch"])
            self.assertFalse(second["hand_choice"])
            self.assertEqual(second["reason"], al.REASON_ADJUDICATED_CHECKED)
            self.assertEqual(second["status"], "passing")
            self.assertEqual(second["adjudicator_rc"], 0)
            self.assertEqual(second["transcript_sha256"], sha256_file(attempt2))
            self.assertEqual(ledger["hand_choice_count"], 0)
            cli = subprocess.run(
                [sys.executable, str(LEDGER_TOOL), "validate", "--ledger", str(ledger_path)],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(cli.returncode, 0, cli.stdout + cli.stderr)
            self.assertIn("attempts=2", cli.stdout)
            self.assertIn("automatic_retry=True", cli.stdout)
            self.assertIn("attempt_ledger: OK", cli.stdout)

    def test_manual_switch_requires_hand_choice_accounting(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            ledger_path, attempt1, attempt2 = write_attempts(root)
            al.record_attempt(
                str(ledger_path),
                task="x86.fixture.FIXTURE_CORRECT",
                arch="x86",
                default_constructor="X86_MK_EXEC_RULE",
                constructor="X86_MK_EXEC_RULE",
                kernel_rc=0,
                transcript_path=str(attempt1),
                switch_kind="default",
            )
            al.record_attempt(
                str(ledger_path),
                task="x86.fixture.FIXTURE_CORRECT",
                arch="x86",
                default_constructor="X86_MK_EXEC_RULE",
                constructor="X86_MK_CORE_EXEC_RULE",
                kernel_rc=0,
                transcript_path=str(attempt2),
                switch_kind="manual_switch",
                explicit_constructor=True,
            )
            al.finalize_attempt(
                str(ledger_path), outcome="checked", status="passing", adjudicator_rc=0
            )
            ledger, problems = al.validate_ledger_file(
                str(ledger_path), require_transcripts=True, expected_outcome="checked"
            )
            self.assertEqual(problems, [])
            assert ledger is not None
            manual = ledger["attempts"][1]
            self.assertTrue(manual["manual_switch"])
            self.assertTrue(manual["hand_choice"])
            self.assertEqual(manual["hand_choice_kind"], al.HAND_CHOICE_KIND)
            self.assertEqual(ledger["hand_choice_count"], 1)
            self.assertEqual(len(ledger["hand_choices"]), 1)
            with self.assertRaisesRegex(ValueError, "manual-switch-without-hand-choice"):
                al.classify_switch(
                    "x86",
                    "X86_MK_EXEC_RULE",
                    "X86_MK_CORE_EXEC_RULE",
                    switch_kind="manual_switch",
                    explicit_constructor=True,
                    hand_choice=False,
                )
            tampered = json.loads(json.dumps(ledger))
            tampered["attempts"][1]["hand_choice"] = False
            problems = al.validate_ledger_data(tampered, require_transcripts=False)
            self.assertTrue(
                any("manual-switch-without-hand-choice" in p for p in problems), problems
            )
            tampered = json.loads(json.dumps(ledger))
            tampered["hand_choice_count"] = 0
            problems = al.validate_ledger_data(tampered, require_transcripts=False)
            self.assertTrue(any("hand-choice-count" in p for p in problems), problems)
            tampered = json.loads(json.dumps(ledger))
            tampered["hand_choices"] = []
            problems = al.validate_ledger_data(tampered, require_transcripts=False)
            self.assertTrue(any("hand-choices-array" in p for p in problems), problems)

    def test_refuses_missing_transcript_and_missing_attempt(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            ledger_path, attempt1, attempt2 = write_attempts(root)
            missing = root / "does-not-exist.transcript"
            with self.assertRaisesRegex(ValueError, "transcript-missing"):
                al.record_attempt(
                    str(ledger_path),
                    task="x86.fixture.FIXTURE_CORRECT",
                    arch="x86",
                    default_constructor="X86_MK_EXEC_RULE",
                    constructor="X86_MK_EXEC_RULE",
                    kernel_rc=0,
                    transcript_path=str(missing),
                    switch_kind="default",
                )
            al.record_attempt(
                str(ledger_path),
                task="x86.fixture.FIXTURE_CORRECT",
                arch="x86",
                default_constructor="X86_MK_EXEC_RULE",
                constructor="X86_MK_EXEC_RULE",
                kernel_rc=0,
                transcript_path=str(attempt1),
                switch_kind="default",
            )
            al.finalize_attempt(str(ledger_path), outcome="checked", adjudicator_rc=0)
            attempt1.unlink()
            _, problems = al.validate_ledger_file(str(ledger_path), require_transcripts=True)
            self.assertTrue(any("transcript-missing" in p for p in problems), problems)

            empty_ledger = root / "empty-ledger.json"
            empty_ledger.write_text(
                json.dumps(
                    {
                        "schema": al.SCHEMA,
                        "task": "x86.fixture.FIXTURE_CORRECT",
                        "arch": "x86",
                        "default_constructor": "X86_MK_EXEC_RULE",
                        "attempts": [],
                        "final_attempt_index": 0,
                        "outcome": "incomplete",
                        "hand_choice_count": 0,
                        "hand_choices": [],
                    }
                ),
                encoding="utf-8",
            )
            _, problems = al.validate_ledger_file(
                str(empty_ledger), require_transcripts=False
            )
            self.assertIn("attempts-missing-or-empty", problems)
            cli = subprocess.run(
                [sys.executable, str(LEDGER_TOOL), "validate", "--ledger", str(empty_ledger)],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertNotEqual(cli.returncode, 0)
            self.assertIn("attempts-missing-or-empty", cli.stderr)

            gap_ledger = root / "gap-ledger.json"
            data = json.loads(ledger_path.read_text(encoding="utf-8"))
            data["attempts"][0]["attempt_index"] = 2
            gap_ledger.write_text(json.dumps(data), encoding="utf-8")
            _, problems = al.validate_ledger_file(
                str(gap_ledger), require_transcripts=False
            )
            self.assertTrue(any("attempt-index" in p for p in problems), problems)

    def test_structural_retry_decision_and_no_task_specialisation(self) -> None:
        failure_text = failure_excerpt()
        self.assertTrue(al.is_structural_mismatch(failure_text))
        self.assertFalse(al.is_structural_mismatch(PASS_TRANSCRIPT))
        self.assertTrue(
            scc.automatic_retry_decision("x86", "X86_MK_EXEC_RULE", False, failure_text)
        )
        self.assertFalse(
            scc.automatic_retry_decision("x86", "X86_MK_EXEC_RULE", True, failure_text)
        )
        self.assertFalse(
            scc.automatic_retry_decision("arm", "ARM_MK_EXEC_RULE", False, failure_text)
        )
        self.assertFalse(
            scc.automatic_retry_decision("x86", "X86_MK_CORE_EXEC_RULE", False, failure_text)
        )
        module_text = LEDGER_TOOL.read_text(encoding="utf-8")
        for forbidden in ("p384", "p521", "bignum_tomont", "bignum_cmul", "bignum_madd"):
            self.assertNotIn(forbidden, module_text)
        shell_text = CAPTURE_SH.read_text(encoding="utf-8")
        for needle in (
            "attempt_ledger.py",
            "automatic_retry",
            "verdict.attempt1.transcript",
            "verdict.attempt2.transcript",
            "manual_switch",
        ):
            self.assertIn(needle, shell_text)
        clean_text = CLEAN_CAPTURE.read_text(encoding="utf-8")
        for needle in (
            "automatic_retry_decision",
            "verdict.attempt1.transcript",
            "verdict.attempt2.transcript",
            "X86_MK_CORE_EXEC_RULE",
        ):
            self.assertIn(needle, clean_text)
        batch_text = (TOOLS / "sealed_clean_batch.py").read_text(encoding="utf-8")
        for needle in ("attempt_ledger", "attempt-ledger.json", "manual_switch"):
            self.assertIn(needle, batch_text)

    def test_hand_choice_construction_accounting_enforced(self) -> None:
        record = json.loads(X86_TOMONT_RECORD.read_text(encoding="utf-8"))
        self.assertEqual(ed.validate_construction_record(record, str(X86_TOMONT_RECORD)), [])
        self.assertEqual(record["hand_choices"]["count"], 4)
        self.assertEqual(record["hand_choices"]["manual_switch_hand_choices"], 1)
        self.assertTrue(record["attempt_accounting"]["hand_choice_accounted"])
        self.assertEqual(record["attempt_accounting"]["manual_switch_hand_choice_count"], 1)
        self.assertEqual(len(record["attempt_accounting"]["attempts"]), 2)
        self.assertTrue(record["attempt_accounting"]["attempts"][1]["manual_switch"])
        self.assertTrue(record["attempt_accounting"]["attempts"][1]["hand_choice"])

        unaccounted = json.loads(json.dumps(record))
        unaccounted["hand_choices"]["manual_switch_hand_choices"] = 0
        unaccounted["hand_choices"]["count"] = 3
        unaccounted["attempt_accounting"]["hand_choice_accounted"] = False
        problems = ed.validate_construction_record(unaccounted, str(X86_TOMONT_RECORD))
        self.assertTrue(
            any("attempt-accounting-manual-switch-not-accounted" in p for p in problems),
            problems,
        )
        self.assertTrue(
            any("attempt-accounting-hand-choices-manual-switch-count" in p for p in problems),
            problems,
        )

        dropped = json.loads(json.dumps(record))
        dropped["attempt_accounting"]["attempts"][1]["hand_choice"] = False
        problems = ed.validate_construction_record(dropped, str(X86_TOMONT_RECORD))
        self.assertTrue(
            any("manual-switch-without-hand-choice" in p for p in problems), problems
        )

        missing_accounting = json.loads(json.dumps(record))
        missing_accounting.pop("attempt_accounting")
        problems = ed.validate_construction_record(missing_accounting, str(X86_TOMONT_RECORD))
        self.assertIn(
            "attempt-accounting-missing-for-manual-switch-hand-choice", problems
        )

    def test_persist_attempt_evidence_preserves_both_transcripts(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            workdir = root / "work"
            obs_dir = root / "obs"
            workdir.mkdir()
            obs_dir.mkdir()
            ledger_path, attempt1, attempt2 = write_attempts(workdir)
            al.record_attempt(
                str(ledger_path),
                task="x86.fixture.FIXTURE_CORRECT",
                arch="x86",
                default_constructor="X86_MK_EXEC_RULE",
                constructor="X86_MK_EXEC_RULE",
                kernel_rc=0,
                transcript_path=str(attempt1),
                switch_kind="default",
            )
            al.record_attempt(
                str(ledger_path),
                task="x86.fixture.FIXTURE_CORRECT",
                arch="x86",
                default_constructor="X86_MK_EXEC_RULE",
                constructor="X86_MK_CORE_EXEC_RULE",
                kernel_rc=0,
                transcript_path=str(attempt2),
                switch_kind="automatic_retry",
            )
            al.finalize_attempt(str(ledger_path), outcome="checked", adjudicator_rc=0)
            record, problems = radj.persist_attempt_evidence(
                str(obs_dir),
                str(workdir),
                require_valid=True,
                expected_outcome="checked",
            )
            self.assertEqual(problems, [])
            assert record is not None
            self.assertEqual(record["hand_choice_count"], 0)
            self.assertEqual(len(record["attempts"]), 2)
            self.assertTrue((obs_dir / "attempt-ledger.json").is_file())
            self.assertEqual(
                sha256_file(obs_dir / "attempt-ledger.json"),
                sha256_file(ledger_path),
            )
            self.assertEqual(
                record["attempts"][0]["transcript"]["sha256"], sha256_file(attempt1)
            )
            self.assertEqual(
                record["attempts"][1]["transcript"]["sha256"], sha256_file(attempt2)
            )
            self.assertTrue((obs_dir / "attempt-1.transcript.gz").is_file())
            self.assertTrue((obs_dir / "attempt-2.transcript.gz").is_file())
            attempt1.unlink()
            record, problems = radj.persist_attempt_evidence(
                str(obs_dir),
                str(workdir),
                require_valid=True,
                expected_outcome="checked",
            )
            self.assertIsNone(record)
            self.assertTrue(any("transcript-missing" in p for p in problems), problems)


if __name__ == "__main__":
    unittest.main()
