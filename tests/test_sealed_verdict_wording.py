#!/usr/bin/env python3
"""Tests for the sealed kernel-verdict wording (T11.105.1).

`tools/sealed_capture.sh` now prints `sealed: CHECKED:` for a successful kernel
verdict, because a checked kernel verdict is not an admission.  Historical
capture logs printed `sealed: ADMITTED:` and must keep parsing identically.

Run from the repository root:

    python3 -m unittest tests.test_sealed_verdict_wording
"""

from __future__ import annotations

import subprocess
import sys
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPO / "tools"))

import evidence_dimensions as ed  # noqa: E402
import re_adjudicate  # noqa: E402

CAPTURE_SCRIPT = REPO / "tools" / "sealed_capture.sh"

TASK = "arm.test.T_CORRECT"
STATEMENT = "a" * 64
OBJECT = "b" * 64
CERT = "c" * 64
STATEMENT_FILE = "d" * 64
ADJUDICATOR = "e" * 64


def capture_text(banner: str) -> str:
    return (
        "===SEALED MANIFEST===\n"
        f"task={TASK}\n"
        "kernel=/tmp/hol\n"
        f"adjudicator=/tmp/adjudicate sha256={ADJUDICATOR}\n"
        f"answer=/tmp/answer.fed sha256={CERT}\n"
        f"answer_fed=/tmp/fed/answer.fed sha256={CERT}\n"
        f"statement=/tmp/statement.txt sha256={STATEMENT_FILE}\n"
        f"object=/tmp/object.o sha256={OBJECT}\n"
        f"expected_statement_sha256={STATEMENT}\n"
        f"expected_object_sha256={OBJECT}\n"
        "===END MANIFEST===\n"
        "===EXEC CTOR=== ctor=ARM_MK_EXEC_RULE retried=0\n"
        f"CheckedVerdict theorem=T_CORRECT conclusion_sha256={STATEMENT} "
        f"answer_sha256={CERT} object_sha256={OBJECT} hyp=0 frees=0 "
        f"mask=[1, 2, 3] source={TASK}\n"
        f"sealed: {banner}: kernel rc=0, adjudicator rc=0\n"
    )


class SealedVerdictWordingTests(unittest.TestCase):
    def test_success_line_says_checked_not_admitted(self) -> None:
        script = CAPTURE_SCRIPT.read_text(encoding="utf-8")
        self.assertIn(
            'echo "sealed: CHECKED: kernel rc=$kernel_rc, adjudicator rc=0"',
            script,
        )
        self.assertNotIn('echo "sealed: ADMITTED:', script)
        check = subprocess.run(
            ["bash", "-n", str(CAPTURE_SCRIPT)],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(check.returncode, 0, check.stderr)

    def test_both_banners_parse_to_the_same_verdict_codes(self) -> None:
        parsed = {}
        for banner in ("ADMITTED", "CHECKED"):
            event = ed.parse_adjudication_event(capture_text(banner))
            self.assertIsNotNone(event, banner)
            parsed[banner] = event
            self.assertEqual(event.get("kernel_exit"), 0, banner)
            self.assertEqual(event.get("adjudicator_exit"), 0, banner)
            self.assertEqual(event.get("theorem"), "T_CORRECT", banner)
            self.assertEqual(event.get("conclusion_sha256"), STATEMENT, banner)
            self.assertEqual(event.get("source"), TASK, banner)
        self.assertEqual(
            parsed["ADMITTED"],
            parsed["CHECKED"],
            "historical and current banners must parse identically",
        )

    def test_both_banners_build_the_same_adjudication_entry(self) -> None:
        entries = {}
        for banner in ("ADMITTED", "CHECKED"):
            entry, problems = ed.adjudication_event_entry(
                "capture.log.gz",
                capture_text(banner),
                task=TASK,
                certificate_sha=CERT,
                statement_sha=STATEMENT,
                artifact_sha=OBJECT,
                statement_file_sha=STATEMENT_FILE,
                adjudicator_sha=ADJUDICATOR,
            )
            self.assertEqual(problems, [], banner)
            self.assertIsNotNone(entry, banner)
            entries[banner] = {
                key: value
                for key, value in entry.items()
                if key not in ("bytes", "sha256")
            }
        self.assertEqual(entries["ADMITTED"], entries["CHECKED"])

    def test_re_adjudicate_accepts_both_banners(self) -> None:
        self.assertTrue(re_adjudicate.has_verdict_line(capture_text("ADMITTED")))
        self.assertTrue(re_adjudicate.has_verdict_line(capture_text("CHECKED")))
        self.assertFalse(
            re_adjudicate.has_verdict_line(
                "sealed: REFUSED: adjudicator rejected the capture "
                "(adjudicator rc=5, kernel rc=0)\n"
            )
        )


if __name__ == "__main__":
    unittest.main()
