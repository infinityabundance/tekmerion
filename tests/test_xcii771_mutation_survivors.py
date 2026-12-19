#!/usr/bin/env python3
"""Permanent tests for XCII.771 (T11.119.7) cmul mutation survivor evidence.

Standard library only.  Reads committed evidence under
``research/experiments/xcii771/``, the historical mutant definitions in
``research/experiments/xcii747/mutants.json`` and ``research/sealed/frozen.json``.
No proof file is opened and no HOL/kernel process is run.

Run with:
    python3 -m unittest tests.test_xcii771_mutation_survivors -v
"""

from __future__ import annotations

import copy
import hashlib
import json
import sys
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TOOLS = REPO / "tools"
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

import attempt_budget as ab  # noqa: E402
import attempt_ledger as al  # noqa: E402

EVIDENCE = REPO / "research/experiments/xcii771"
IDS = ["M011", "M039", "M041", "M053", "M080", "M081", "M083", "M086", "M100"]
ORIGINAL_ANSWER_SHA = "ebffdb9fb1897702a87835eb0986602e2948edb8be50036528b64f5eccf78009"
ARCHIVED_EMITTER_SHA = "c4dee837b1164968441e13f8c0ab5a63cc4a2bd68a5e72b444563845932e0f9f"
CURRENT_FROZEN_EMIT_SHA = "70bb149712058088e8b1269361d041bf6db3e00cb4e2d1a0e48a28871f5e893f"
MAX_BLOB_BYTES = 8_388_608
RAND_CONV_IDS = {"M011", "M039", "M041"}
GUARD_IDS = set(IDS) - RAND_CONV_IDS


def load(name: str) -> dict:
    return json.loads((EVIDENCE / name).read_text(encoding="utf-8"))


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


class Xcii771MutationSurvivorsTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.results = load("results.json")
        cls.defects = load("defect-ledger.json")
        cls.mutants = load("mutants.json")
        cls.emission = load("emission-results.json")
        cls.frozen = json.loads(
            (REPO / "research/sealed/frozen.json").read_text(encoding="utf-8")
        )
        cls.historical_mutants = {
            m["id"]: m
            for m in json.loads(
                (REPO / "research/experiments/xcii747/mutants.json").read_text(
                    encoding="utf-8"
                )
            )["mutants"]
        }

    def test_evidence_is_complete_and_under_blob_limit(self) -> None:
        self.assertEqual(self.results["survivors"], IDS)
        self.assertEqual(self.mutants["mutant_count"], 9)
        self.assertEqual([m["id"] for m in self.mutants["mutants"]], IDS)
        for m in self.mutants["mutants"]:
            mid = m["id"]
            historical = self.historical_mutants[mid]
            self.assertEqual(m["operator"], historical["operator"], mid)
            self.assertEqual(m["index"], historical["index"], mid)
            self.assertEqual(m["original"], historical["original"], mid)
            self.assertEqual(m["mutated"], historical["mutated"], mid)
            self.assertEqual(len(m["source_sha256"]), 64, mid)
            self.assertEqual(len(m["object_sha256"]), 64, mid)
            self.assertEqual(m["object_bytes"], 696, mid)

        self.assertEqual([r["id"] for r in self.results["rows"]], IDS)
        entries = self.defects["entries"]
        self.assertEqual([e["id"] for e in entries], IDS)
        self.assertEqual(self.defects["summary"]["survivors_total"], 9)
        self.assertEqual(
            self.defects["summary"]["confirmed_equivalent_under_emission_and_kernel"], 0
        )
        self.assertEqual(
            self.defects["summary"]["not_closed_emission_kernel_weakness"], 9
        )
        for entry in entries:
            self.assertFalse(entry["equivalence_confirmed_by_emission_and_kernel"])
            self.assertEqual(entry["status"], "not_closed_emission_kernel_weakness")
            self.assertIn("legacy", entry["observed_defect"])
            self.assertTrue(entry["observed_defect"])
            self.assertTrue(entry["prior_equivalence_claim"])

        for path in EVIDENCE.rglob("*"):
            if path.is_file():
                self.assertLess(
                    path.stat().st_size,
                    MAX_BLOB_BYTES,
                    f"evidence blob over 8 MiB: {path}",
                )
        self.assertTrue((EVIDENCE / "README.md").is_file())
        self.assertTrue((EVIDENCE / "tooling-incident-M011.json").is_file())

    def test_emission_identity_and_outcomes(self) -> None:
        frozen_emit = next(
            e for e in self.frozen["engine_binaries"] if e["name"] == "emit"
        )
        self.assertEqual(frozen_emit["sha256"], CURRENT_FROZEN_EMIT_SHA)
        emitters = self.emission["emitters"]
        self.assertEqual(
            emitters["current_frozen_release"]["sha256"], CURRENT_FROZEN_EMIT_SHA
        )
        self.assertTrue(emitters["current_frozen_release"]["matches_frozen_json"])
        self.assertEqual(
            emitters["archived_xcii716_frozen_release"]["sha256"],
            ARCHIVED_EMITTER_SHA,
        )
        artifact = REPO / emitters["archived_xcii716_frozen_release"]["source_artifact"]
        self.assertTrue(artifact.is_file())
        self.assertEqual(
            self.emission["original_answer_sha256"], ORIGINAL_ANSWER_SHA
        )
        self.assertEqual(self.emission["original_answer_bytes"], 409816)
        for mid in IDS:
            rec = self.emission["mutants"][mid]
            current = rec["current_frozen_release"]
            self.assertEqual(current["emitter_sha256"], CURRENT_FROZEN_EMIT_SHA, mid)
            self.assertEqual(current["rc"], 1, mid)
            self.assertFalse(current["answer_written"], mid)
            self.assertIn(
                "constant-multiply-mod query requires full-reduction guard", current["stderr"]
            )
            archived = rec["archived_xcii716_frozen_release"]
            self.assertEqual(archived["emitter_sha256"], ARCHIVED_EMITTER_SHA, mid)
            self.assertEqual(archived["rc"], 0, mid)
            self.assertTrue(archived["answer_written"], mid)
            self.assertEqual(len(archived["answer_sha256"]), 64, mid)
            self.assertNotEqual(archived["answer_sha256"], ORIGINAL_ANSWER_SHA, mid)
            self.assertFalse(archived["matches_original_answer"], mid)
            if mid in {"M080", "M081", "M100"}:
                self.assertTrue(archived["matches_archived_original_answer"], mid)
            else:
                self.assertFalse(archived["matches_archived_original_answer"], mid)

    def test_kernel_outcomes_and_budget_one_ledgers(self) -> None:
        for mid in IDS:
            with self.subTest(mid=mid):
                result = load(f"kernel/{mid}.json")
                self.assertEqual(result["status"], "killed_kernel_or_adjudicator")
                self.assertTrue(result["killed"])
                self.assertEqual(result["answer_sha256"], self.emission["mutants"][mid]["archived_xcii716_frozen_release"]["answer_sha256"])
                kernel = result["kernel"]
                self.assertEqual(kernel["sealed_capture_rc"], 5)
                self.assertTrue(kernel["tactic_exception"])
                self.assertTrue(kernel["adjudicator_rejected"])
                self.assertFalse(kernel["checked_line"])
                self.assertTrue(kernel["refused_line"])
                self.assertIn("sealed: REFUSED: adjudicator rejected the capture", kernel["stderr_tail"])
                self.assertIn("cap.sh: group=", kernel["stderr_tail"])
                self.assertEqual(result["attempt_budget"], 1)
                self.assertIn("--attempt-budget 1", result["command"])

                ledger = load(f"attempt-ledgers/{mid}.json")
                transcript_path = EVIDENCE / f"transcripts/{mid}.txt"
                transcript_raw = transcript_path.read_bytes()
                self.assertEqual(ledger["attempt_budget"], 1)
                self.assertEqual(len(ledger["attempts"]), 1)
                self.assertEqual(ledger["outcome"], "refused")
                attempt = ledger["attempts"][0]
                self.assertEqual(attempt["attempt_index"], 1)
                self.assertEqual(attempt["status"], "failed")
                self.assertEqual(attempt["kernel_rc"], 0)
                self.assertEqual(attempt["adjudicator_rc"], 1)
                self.assertEqual(attempt["failure_information"]["failure_class"], "tactic_exception")
                self.assertEqual(
                    attempt["transcript_sha256"], sha256_bytes(transcript_raw)
                )
                self.assertEqual(attempt["transcript_bytes"], len(transcript_raw))

                # Validate the committed ledger against the committed transcript copy.
                local = copy.deepcopy(ledger)
                local["attempts"][0]["transcript"] = str(transcript_path)
                problems = al.validate_ledger_data(
                    local,
                    ledger_path=str(EVIDENCE / f"attempt-ledgers/{mid}.json"),
                    require_transcripts=True,
                    require_failure_information=True,
                )
                self.assertEqual(problems, [], mid)
                checked = ab.validate_budgeted_ledger(
                    local,
                    budget=1,
                    ledger_path=str(EVIDENCE / f"attempt-ledgers/{mid}.json"),
                    require_transcripts=True,
                    require_failure_information=True,
                    target_task="arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT",
                )
                self.assertTrue(checked["ok"], checked)
                self.assertEqual(checked["budget"], 1)
                self.assertEqual(checked["attempts"], 1)
                self.assertEqual(checked["outcome"], "refused")

                row = next(r for r in self.results["rows"] if r["id"] == mid)
                self.assertEqual(row["ledger_validate_rc"], 0)
                self.assertEqual(row["ledger_budget_check_rc"], 0)
                self.assertEqual(row["kernel_sealed_capture_rc"], 5)
                self.assertFalse(row["kernel_closed"])

    def test_exact_observed_exception_classes(self) -> None:
        for mid in IDS:
            result = load(f"kernel/{mid}.json")
            transcript = (EVIDENCE / f"transcripts/{mid}.txt").read_text(
                encoding="utf-8", errors="replace"
            )
            if mid in RAND_CONV_IDS:
                self.assertIn('ANSWER_EXCEPTION: Failure("RAND_CONV: Not a combination")', transcript)
                self.assertIn("===TACTIC EXCEPTION===", transcript)
            elif mid in GUARD_IDS:
                self.assertIn(
                    "ANSWER_EXCEPTION: Failure(\"BRIDGE_CMUL_TAC: full modular reduction requires the guard `a < p'\")",
                    transcript,
                )
                self.assertIn("===TACTIC EXCEPTION===", transcript)
            else:
                self.fail(mid)
            self.assertNotIn("===VERDICT=== status=checked", transcript)
            self.assertEqual(result["kernel"]["sealed_capture_rc"], 5)


if __name__ == "__main__":
    unittest.main()
