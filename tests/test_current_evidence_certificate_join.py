#!/usr/bin/env python3
"""Tests for the audit companion certificate join (T11.104.12).

`tools/current_evidence.py` keeps `answer_sha256` as the replay-ledger identity.
When a committed sealed evidence bundle exists for a task, the audit also names
the bundle's certificate digest as `certificate_answer_sha256`, with
`certificate_source` and `certificate_matches_answer_sha256`.  The join is
fail-closed: the bundle's `answer.answer` must re-hash to the manifest digest
and the manifest's `files` entry must bind the same digest.  The replay
identity is never substituted.

Run directly:

    python3 tests/test_current_evidence_certificate_join.py

or with the stdlib runner:

    python3 -m unittest tests.test_current_evidence_certificate_join -v
"""

from __future__ import annotations

import csv
import hashlib
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

import current_evidence  # noqa: E402

TASK = "x86.bignum_madd.BIGNUM_MADD_CORRECT"


def write_bundle(
    root: Path,
    name: str,
    task: str,
    answer_bytes: bytes,
    *,
    manifest_digest: str | None = None,
    file_digest: str | None = None,
) -> Path:
    bundle = root / name
    bundle.mkdir(parents=True)
    actual = hashlib.sha256(answer_bytes).hexdigest()
    answer_path = bundle / "answer.answer"
    answer_path.write_bytes(answer_bytes)
    digest = manifest_digest or actual
    manifest = {
        "schema": "tekmerion.evidence-bundle/1",
        "task": task,
        "digests": {"answer_sha256": digest},
        "files": [
            {
                "name": "answer.answer",
                "sha256": file_digest or digest,
                "bytes": len(answer_bytes),
            }
        ],
    }
    manifest_path = bundle / "MANIFEST.json"
    manifest_path.write_text(json.dumps(manifest), encoding="utf-8")
    return manifest_path


class CertificateJoinTests(unittest.TestCase):
    def test_valid_bundle_supplies_certificate_without_touching_replay_identity(self):
        replay_answer = "1" * 64
        with tempfile.TemporaryDirectory() as tmp:
            evidence = Path(tmp) / "evidence"
            write_bundle(evidence, "bundle", TASK, b"certificate bytes")
            certificates = current_evidence.load_evidence_certificates(evidence)
            entry = certificates[TASK]
            self.assertEqual(
                entry["answer_sha256"],
                hashlib.sha256(b"certificate bytes").hexdigest(),
            )
            doc = current_evidence.audit(
                {TASK: {"task": TASK, "answer_sha256": replay_answer}},
                [TASK],
                certificates=certificates,
            )
            row = doc["tasks"][0]
            self.assertEqual(row["answer_sha256"], replay_answer)
            self.assertEqual(
                row["certificate_answer_sha256"],
                hashlib.sha256(b"certificate bytes").hexdigest(),
            )
            self.assertNotEqual(row["certificate_answer_sha256"], replay_answer)
            self.assertIs(row["certificate_matches_answer_sha256"], False)
            self.assertEqual(row["certificate_source"], str(entry["source"]))

    def test_equal_certificate_is_marked_matching(self):
        digest = hashlib.sha256(b"same bytes").hexdigest()
        with tempfile.TemporaryDirectory() as tmp:
            evidence = Path(tmp) / "evidence"
            write_bundle(evidence, "same", TASK, b"same bytes")
            certificates = current_evidence.load_evidence_certificates(evidence)
            doc = current_evidence.audit(
                {TASK: {"task": TASK, "answer_sha256": digest}},
                [TASK],
                certificates=certificates,
            )
            row = doc["tasks"][0]
            self.assertEqual(row["answer_sha256"], digest)
            self.assertEqual(row["certificate_answer_sha256"], digest)
            self.assertIs(row["certificate_matches_answer_sha256"], True)

    def test_tampered_answer_is_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            evidence = Path(tmp) / "evidence"
            write_bundle(
                evidence,
                "tampered",
                TASK,
                b"actual bytes",
                manifest_digest=hashlib.sha256(b"other bytes").hexdigest(),
                file_digest=hashlib.sha256(b"other bytes").hexdigest(),
            )
            with self.assertRaises(current_evidence.ResolveError) as caught:
                current_evidence.load_evidence_certificates(evidence)
            self.assertIn("answer.answer", str(caught.exception))

    def test_files_entry_must_bind_manifest_digest(self):
        with tempfile.TemporaryDirectory() as tmp:
            evidence = Path(tmp) / "evidence"
            write_bundle(
                evidence,
                "role-mismatch",
                TASK,
                b"certificate bytes",
                file_digest="3" * 64,
            )
            with self.assertRaises(current_evidence.ResolveError) as caught:
                current_evidence.load_evidence_certificates(evidence)
            self.assertIn("files[answer.answer]", str(caught.exception))

    def test_real_x86_madd_audit_names_both_identities_and_census_stays_honest(self):
        certificates = current_evidence.load_evidence_certificates(
            ROOT / "research" / "evidence"
        )
        self.assertIn(TASK, certificates)
        replay = current_evidence.load(current_evidence.REPLAY)
        current, _events, rejections = current_evidence.resolve(replay)
        self.assertEqual(rejections, [])
        doc = current_evidence.audit(current, [TASK], certificates=certificates)
        row = doc["tasks"][0]
        self.assertEqual(
            row["answer_sha256"],
            current[TASK]["answer_sha256"],
        )
        manifest = json.loads(
            (ROOT / "research" / "evidence" / "x86.bignum_madd" / "MANIFEST.json")
            .read_text(encoding="utf-8")
        )
        sealed_answer = manifest["digests"]["answer_sha256"]
        self.assertEqual(row["certificate_answer_sha256"], sealed_answer)
        self.assertIs(row["certificate_matches_answer_sha256"], False)
        self.assertEqual(
            row["certificate_source"], "research/evidence/x86.bignum_madd/MANIFEST.json"
        )
        with open(
            ROOT / "research" / "axis-a" / "current-emission.csv",
            newline="",
            encoding="utf-8",
        ) as handle:
            census = {item["task"]: item for item in csv.DictReader(handle)}
        census_row = census[TASK]
        self.assertEqual(census_row["matches"], "no")
        self.assertEqual(census_row["emitted_sha256"], sealed_answer)
        self.assertEqual(census_row["audit_sha256"], row["answer_sha256"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
