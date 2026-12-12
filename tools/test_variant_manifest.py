#!/usr/bin/env python3
"""Tests for ``tools/variant_manifest.py`` (T11.92.2/.4).

The decisive property: ``checked`` is never inferred from an answer digest shared
with the standard answer.  It requires a per-variant verdict record that binds
``status=checked``, ``hyp=0``, ``frees=0``, ``axiom_mask=1,2,3`` and the
variant's own ``object_sha256``.
"""

from __future__ import annotations

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import variant_manifest as vm  # noqa: E402

STANDARD_ANSWER = (
    "ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927"
)
OBJECT = "11" * 32
OTHER_OBJECT = "22" * 32
CONCLUSION = "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f"


def full_record(object_sha: str = OBJECT, **overrides: object) -> dict:
    record = {
        "path": Path("<synthetic>/verdict.transcript"),
        "status": "checked",
        "theorem": "BIGNUM_MADD_CORRECT",
        "conclusion_sha256": CONCLUSION,
        "hyp": 0,
        "frees": 0,
        "axiom_mask": "1,2,3",
        "object_sha256": object_sha,
        "transcript_sha256": "ab" * 32,
    }
    record.update(overrides)
    return record


def verdict_text(object_sha: str, *, status: str = "checked", mask: str = "1,2,3") -> str:
    return (
        "noise before\n"
        f"===VERDICT=== status={status} theorem=BIGNUM_MADD_CORRECT "
        f"conclusion_sha256={CONCLUSION} hyp=0 frees=0 axiom_mask={mask} "
        f"object_sha256={object_sha}\n"
        "noise after\n"
    )


class TransferredStatusIsRefused(unittest.TestCase):
    def test_answer_digest_equal_to_standard_is_not_checked(self) -> None:
        status, conclusion, record = vm.kernel_status_for(
            None, OBJECT, STANDARD_ANSWER
        )
        self.assertEqual(status, "emitted-unchecked")
        self.assertIsNone(conclusion)
        self.assertIsNone(record)

    def test_no_answer_is_not_emitted(self) -> None:
        status, conclusion, record = vm.kernel_status_for(None, OBJECT, None)
        self.assertEqual(status, "not-emitted")
        self.assertIsNone(conclusion)
        self.assertIsNone(record)


class FullVerdictIsAccepted(unittest.TestCase):
    def test_full_record_binds_object_and_is_checked(self) -> None:
        record = full_record()
        status, conclusion, accepted = vm.kernel_status_for(
            record, OBJECT, STANDARD_ANSWER
        )
        self.assertEqual(status, "checked")
        self.assertEqual(conclusion, CONCLUSION)
        self.assertIs(accepted, record)

    def test_non_full_record_is_not_checked(self) -> None:
        for overrides in (
            {"status": "refused"},
            {"hyp": 1},
            {"frees": 2},
            {"axiom_mask": "1,2"},
        ):
            with self.subTest(overrides=overrides):
                status, _conclusion, _record = vm.kernel_status_for(
                    full_record(**overrides), OBJECT, STANDARD_ANSWER
                )
                self.assertEqual(status, "emitted-unchecked")


class WrongObjectVerdictIsRefused(unittest.TestCase):
    def test_verdict_bound_to_another_object_raises(self) -> None:
        with self.assertRaises(vm.DigestMismatch):
            vm.kernel_status_for(
                full_record(OTHER_OBJECT), OBJECT, STANDARD_ANSWER
            )

    def test_validate_verdict_raises_on_object_mismatch(self) -> None:
        with self.assertRaises(vm.DigestMismatch):
            vm.validate_verdict(full_record(OTHER_OBJECT), OBJECT)


class TranscriptDiscovery(unittest.TestCase):
    def test_matching_transcript_is_found(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "verdict.transcript"
            path.write_text(verdict_text(OBJECT), encoding="utf-8")
            found = vm.find_variant_verdict([path], OBJECT)
            self.assertIsNotNone(found)
            self.assertEqual(found["object_sha256"], OBJECT)
            self.assertEqual(found["transcript_sha256"], vm.sha256_file(path))

    def test_only_wrong_object_transcript_is_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "verdict.transcript"
            path.write_text(verdict_text(OTHER_OBJECT), encoding="utf-8")
            with self.assertRaises(vm.DigestMismatch):
                vm.find_variant_verdict([path], OBJECT)

    def test_absent_transcript_is_none(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            self.assertIsNone(
                vm.find_variant_verdict([Path(tmp) / "missing.transcript"], OBJECT)
            )

    def test_match_preferred_over_stale_wrong_object(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            stale = Path(tmp) / "stale.transcript"
            stale.write_text(verdict_text(OTHER_OBJECT), encoding="utf-8")
            good = Path(tmp) / "good.transcript"
            good.write_text(verdict_text(OBJECT), encoding="utf-8")
            found = vm.find_variant_verdict([stale, good], OBJECT)
            self.assertIsNotNone(found)
            self.assertEqual(found["path"], good)


if __name__ == "__main__":
    unittest.main()
