#!/usr/bin/env python3
"""Tests for the T11.92.6 structured-residual extractor.

Run with:

    python3 research/experiments/xcii533/test_residuals.py

The tests are offline: they read the frozen manifest and transcripts, and they
never invoke HOL or the emitter.
"""

from __future__ import annotations

import json
import unittest
from pathlib import Path

import residuals

HERE = Path(__file__).resolve().parent
REQUIRED_FIELDS = {
    "index",
    "object_sha256",
    "answer_sha256",
    "failing_tactic",
    "obligation",
    "step_pc",
    "expected_relation",
    "observed_relation",
    "transcript_sha256",
}


class ExtractorTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.document = residuals.build_document()
        cls.canonical = cls.document["source"]["canonical_success_markers"]

    def test_extraction_is_deterministic(self) -> None:
        first = json.dumps(self.document, sort_keys=True, indent=2)
        second = json.dumps(residuals.build_document(), sort_keys=True, indent=2)
        self.assertEqual(first, second)

    def test_every_failed_schedule_row_has_one_record(self) -> None:
        manifest = residuals.load_manifest()
        expected = sorted(
            row["index"]
            for row in manifest["variants"]
            if row["operator"] == residuals.OPERATOR
            and row["kernel_status"] == "tactic-failed"
        )
        actual = [row["index"] for row in self.document["failures"]]
        self.assertEqual(len(actual), 25)
        self.assertEqual(actual, expected)
        self.assertEqual(len({row["index"] for row in self.document["failures"]}), 25)

    def test_required_fields_and_obligation_vocabulary(self) -> None:
        for row in self.document["failures"]:
            self.assertTrue(
                REQUIRED_FIELDS <= row.keys(),
                f"row {row['index']} missing {REQUIRED_FIELDS - row.keys()}",
            )
            self.assertIn(row["obligation"], residuals.ALLOWED_OBLIGATIONS)
            self.assertEqual(len(row["transcript_sha256"]), 64)
            self.assertTrue(row["expected_relation"])
            self.assertTrue(row["observed_relation"])

    def test_unknown_transcript_line_is_unclassified_not_dropped(self) -> None:
        transcript = "\n".join(
            [
                "Searching with limit 0",
                "UNKNOWN_STAGE_MARKER",
                "Stepping to state s1",
                residuals.EXCEPTION_MARKER,
                'Failure("mystery_exception")',
                residuals.RESIDUAL_MARKER,
                "1 subgoal (1 total)",
                residuals.END_MARKER,
            ]
        )
        parsed = residuals.parse_transcript(transcript)
        obligation, evidence = residuals.classify_obligation(parsed, self.canonical)
        self.assertEqual(obligation, "Unclassified")
        self.assertEqual(parsed["raw_exception_line"], 'Failure("mystery_exception")')
        self.assertEqual(evidence["first_unreached_success_marker"], self.canonical[0])
        # The raw line is carried, not discarded.
        self.assertEqual(parsed["exception_token"], "mystery_exception")

    def test_unknown_exception_with_full_completion_prefix_is_unclassified(self) -> None:
        # Even if the run reached every pre-exit marker, an unknown exception
        # payload must not be guessed into `Exit`.
        prefix = "\n".join(self.canonical[:6])
        transcript = "\n".join(
            [
                prefix,
                residuals.EXCEPTION_MARKER,
                'Failure("totally_unknown")',
                residuals.RESIDUAL_MARKER,
                "1 subgoal (1 total)",
                residuals.END_MARKER,
            ]
        )
        parsed = residuals.parse_transcript(transcript)
        obligation, _ = residuals.classify_obligation(parsed, self.canonical)
        self.assertEqual(obligation, "Unclassified")
        self.assertEqual(parsed["raw_exception_line"], 'Failure("totally_unknown")')

    def test_pairs_match_identical_answer_digests(self) -> None:
        for row in self.document["failures"]:
            pair = row["pair"]
            if pair["answer_digest_match"]:
                self.assertEqual(row["answer_sha256"], pair["success_answer_sha256"])
            self.assertIn(
                pair["earliest_divergent_obligation"],
                residuals.ALLOWED_OBLIGATIONS,
            )

    def test_committed_artifacts_are_current(self) -> None:
        json_path = HERE / "structured-residuals.json"
        md_path = HERE / "structured-residuals.md"
        self.assertTrue(json_path.exists(), "structured-residuals.json is missing")
        self.assertTrue(md_path.exists(), "structured-residuals.md is missing")
        committed = json.loads(json_path.read_text(encoding="utf-8"))
        self.assertEqual(committed, self.document)
        self.assertEqual(
            md_path.read_text(encoding="utf-8"),
            residuals.render_markdown(self.document),
        )

    def test_summary_counts_are_consistent(self) -> None:
        summary = self.document["summary"]
        self.assertEqual(sum(summary["by_obligation"].values()), 25)
        self.assertEqual(sum(summary["by_failing_tactic"].values()), 25)
        self.assertEqual(
            sum(summary["by_obligation_and_tactic"].values()), 25
        )
        self.assertEqual(summary["unclassified_without_raw_line"], 0)


if __name__ == "__main__":
    unittest.main(verbosity=2)
