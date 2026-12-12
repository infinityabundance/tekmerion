#!/usr/bin/env python3
"""Tests for tools/answer_version.py (T11.95.5) and the XCII.548 drift validator (T11.95.6)."""

from __future__ import annotations

import copy
import hashlib
import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TOOL = os.path.join(ROOT, "tools", "answer_version.py")
VALIDATOR = os.path.join(ROOT, "research", "experiments", "xcii548", "validate_manifest.py")
MANIFEST = os.path.join(ROOT, "research", "experiments", "xcii548", "variant-manifest.json")

TASK = "x86.bignum_madd.BIGNUM_MADD_CORRECT"
THEOREM = "BIGNUM_MADD_CORRECT"
EXPERIMENT_ID = "03ce66dc32bc6921e68e44591a9c9022c03ebba3f40b8fb5a9cf69a0063166a1"
OBJECT = "b" * 64
OTHER_OBJECT = "c" * 64
CONCLUSION = "d" * 64


def sha256_file(path: str) -> str:
    with open(path, "rb") as fh:
        return hashlib.sha256(fh.read()).hexdigest()


def make_manifest(
    path: str,
    checked: bool = True,
    bound: bool = True,
    include_experiment_id: bool = True,
    row_experiment_id: str | None = None,
) -> None:
    row = {
        "operator": "register_permutation",
        "index": 0,
        "experiment_id": EXPERIMENT_ID if row_experiment_id is None else row_experiment_id,
        "kernel_status": "checked" if checked else "tactic-failed",
        "hyp": "0",
        "frees": "0",
        "axiom_mask": "1,2,3",
        "object_sha256": OBJECT,
        "verdict_object_sha256": OBJECT if bound else OTHER_OBJECT,
    }
    doc = {"variants": [row]}
    if include_experiment_id:
        doc["experiment_id"] = EXPERIMENT_ID
    with open(path, "w", encoding="utf-8") as fh:
        json.dump(doc, fh)


def make_transcript(
    path: str,
    status: str = "checked",
    theorem: str = THEOREM,
    object_sha: str = OBJECT,
    answer_sha: str | None = None,
    include_answer: bool = True,
    conclusion: str | None = CONCLUSION,
) -> None:
    parts = [f"===VERDICT=== status={status}", f"theorem={theorem}"]
    if conclusion is not None:
        parts.append(f"conclusion_sha256={conclusion}")
    parts += ["hyp=0", "frees=0", "axiom_mask=1,2,3", f"object_sha256={object_sha}"]
    if include_answer and answer_sha is not None:
        parts.append(f"answer_sha256={answer_sha}")
    with open(path, "w", encoding="utf-8") as fh:
        fh.write(" ".join(parts) + "\n")


def make_adjudication(
    path: str,
    status: str = "checked",
    theorem: str = THEOREM,
    object_sha: str = OBJECT,
    answer_sha: str | None = None,
    conclusion: str | None = CONCLUSION,
) -> None:
    record = {
        "adjudicator": "tekmerion.adjudicator/1",
        "status": status,
        "theorem": theorem,
        "object_sha256": object_sha,
        "answer_fed_sha256": answer_sha,
        "conclusion_sha256": conclusion,
        "hyp": 0,
        "frees": 0,
        "axiom_mask": [1, 2, 3],
    }
    with open(path, "w", encoding="utf-8") as fh:
        json.dump(record, fh)


def run(args: list[str]) -> subprocess.CompletedProcess:
    return subprocess.run(
        [sys.executable, TOOL, *args], cwd=ROOT, capture_output=True, text=True
    )


def with_arg(args: list[str], flag: str, value: str) -> list[str]:
    out = list(args)
    out[out.index(flag) + 1] = value
    return out


def load_validator():
    spec = importlib.util.spec_from_file_location("xcii548_validate_manifest", VALIDATOR)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class AnswerVersionTest(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)

        self.old_cert = os.path.join(self.tmp.name, "old-certificate.txt")
        with open(self.old_cert, "w", encoding="utf-8") as fh:
            fh.write("previously admitted certificate\n")
        self.old_digest = sha256_file(self.old_cert)

        self.answer = os.path.join(self.tmp.name, "answer.txt")
        with open(self.answer, "w", encoding="utf-8") as fh:
            fh.write("the new certificate\n")
        self.answer_digest = sha256_file(self.answer)

        self.transcript = os.path.join(self.tmp.name, "verdict.txt")
        make_transcript(self.transcript, answer_sha=self.answer_digest)

        self.adjudication = os.path.join(self.tmp.name, "adjudication.json")
        make_adjudication(self.adjudication, answer_sha=self.answer_digest)

        self.manifest = os.path.join(self.tmp.name, "variants.json")
        make_manifest(self.manifest)

        self.out = os.path.join(self.tmp.name, "versions.json")

    def base(self) -> list[str]:
        return [
            "--task", TASK,
            "--old-digest", self.old_digest,
            "--old-certificate", self.old_cert,
            "--new-answer", self.answer,
            "--expected-object", OBJECT,
            "--experiment-id", EXPERIMENT_ID,
            "--transcript", self.transcript,
            "--variants", self.manifest,
            "--out", self.out,
        ]

    # --- positive paths -------------------------------------------------

    def test_a_checked_version_with_a_real_triple_is_recorded(self) -> None:
        result = run(self.base())
        self.assertEqual(result.returncode, 0, result.stderr)
        registry = json.load(open(self.out))
        record = registry["versions"][0]
        self.assertEqual(record["supersedes"], self.old_digest)
        self.assertNotEqual(record["certificate"], self.old_digest)
        self.assertEqual(record["certificate"], self.answer_digest)
        self.assertEqual(record["verdict"]["status"], "checked")
        self.assertEqual(record["verdict"]["theorem"], THEOREM)
        self.assertEqual(record["verdict"]["object_sha256"], OBJECT)
        self.assertEqual(record["verdict"]["answer_sha256"], self.answer_digest)
        self.assertEqual(record["experiment_id"], EXPERIMENT_ID)
        self.assertEqual(record["variants_checked"], 1)
        self.assertEqual(record["evidence_source"], "transcript")
        self.assertIn("does not confer admission", record["admission"])

    def test_a_structured_adjudication_record_is_accepted(self) -> None:
        args = with_arg(self.base(), "--transcript", self.adjudication)
        args[args.index("--transcript")] = "--adjudication-record"
        result = run(args)
        self.assertEqual(result.returncode, 0, result.stderr)
        record = json.load(open(self.out))["versions"][0]
        self.assertEqual(record["evidence_source"], "adjudication-record")
        self.assertEqual(record["verdict"]["answer_sha256"], self.answer_digest)
        self.assertNotEqual(record["adjudication_record_sha256"], None)

    # --- negative controls ---------------------------------------------

    def test_a_transcript_without_a_verdict_is_refused(self) -> None:
        open(self.transcript, "w", encoding="utf-8").write("no verdict here\n")
        result = run(self.base())
        self.assertEqual(result.returncode, 2)
        self.assertIn("no ===VERDICT===", result.stderr)

    def test_a_transcript_without_an_answer_digest_is_refused(self) -> None:
        make_transcript(self.transcript, include_answer=False)
        result = run(self.base())
        self.assertEqual(result.returncode, 2)
        self.assertIn("no answer digest", result.stderr)
        self.assertIn("--adjudication-record", result.stderr)

    def test_a_non_checked_verdict_is_refused(self) -> None:
        make_transcript(self.transcript, status="unchecked", answer_sha=self.answer_digest)
        result = run(self.base())
        self.assertEqual(result.returncode, 2)
        self.assertIn("not 'checked'", result.stderr)

    def test_a_wrong_theorem_is_refused(self) -> None:
        make_transcript(
            self.transcript, theorem="SOME_OTHER_THEOREM", answer_sha=self.answer_digest
        )
        result = run(self.base())
        self.assertEqual(result.returncode, 2)
        self.assertIn("does not match task component", result.stderr)

    def test_a_wrong_object_is_refused(self) -> None:
        make_transcript(
            self.transcript, object_sha=OTHER_OBJECT, answer_sha=self.answer_digest
        )
        result = run(self.base())
        self.assertEqual(result.returncode, 2)
        self.assertIn("does not match --expected-object", result.stderr)

    def test_a_wrong_answer_digest_is_refused(self) -> None:
        make_transcript(self.transcript, answer_sha="f" * 64)
        result = run(self.base())
        self.assertEqual(result.returncode, 2)
        self.assertIn("answer digest does not match", result.stderr)

    def test_a_missing_old_certificate_is_refused(self) -> None:
        args = with_arg(
            self.base(), "--old-certificate", os.path.join(self.tmp.name, "absent.txt")
        )
        result = run(args)
        self.assertEqual(result.returncode, 2)
        self.assertIn("old certificate is missing", result.stderr)

    def test_an_old_certificate_that_does_not_match_the_digest_is_refused(self) -> None:
        args = with_arg(self.base(), "--old-digest", "a" * 64)
        result = run(args)
        self.assertEqual(result.returncode, 2)
        self.assertIn("does not match --old-digest", result.stderr)

    def test_a_manifest_without_a_population_identity_is_refused(self) -> None:
        make_manifest(self.manifest, include_experiment_id=False)
        result = run(self.base())
        self.assertEqual(result.returncode, 2)
        self.assertIn("population identity missing", result.stderr)

    def test_a_variant_from_another_population_is_refused(self) -> None:
        make_manifest(self.manifest, row_experiment_id="0" * 64)
        result = run(self.base())
        self.assertEqual(result.returncode, 2)
        self.assertIn("population identity mismatch", result.stderr)

    def test_a_variant_without_a_bound_verdict_is_refused(self) -> None:
        make_manifest(self.manifest, checked=False)
        result = run(self.base())
        self.assertEqual(result.returncode, 2)
        self.assertIn("not individually checked", result.stderr)

    def test_a_verdict_bound_to_another_object_is_refused(self) -> None:
        make_manifest(self.manifest, bound=False)
        result = run(self.base())
        self.assertEqual(result.returncode, 2)
        self.assertIn("not bound to object", result.stderr)

    def test_a_byte_identical_answer_is_refused(self) -> None:
        args = with_arg(self.base(), "--old-certificate", self.answer)
        args = with_arg(args, "--old-digest", self.answer_digest)
        result = run(args)
        self.assertEqual(result.returncode, 2)
        self.assertIn("nothing to version", result.stderr)

    def test_the_same_version_twice_is_refused(self) -> None:
        self.assertEqual(run(self.base()).returncode, 0)
        result = run(self.base())
        self.assertEqual(result.returncode, 2)
        self.assertIn("already recorded", result.stderr)


class Xcii548DriftManifestTest(unittest.TestCase):
    def setUp(self) -> None:
        self.vm = load_validator()
        self.doc = json.loads(open(MANIFEST, encoding="utf-8").read())

    def test_the_checked_manifest_reconciles_with_the_receipt(self) -> None:
        self.assertEqual(self.vm.validate(self.doc), [])

    def test_a_post_drift_checked_row_cannot_be_counted_as_frozen(self) -> None:
        doc = copy.deepcopy(self.doc)
        victim = next(
            row
            for row in doc["variants"]
            if row["phase"] == "post-drift" and row["kernel_status"] == "checked"
        )
        victim["phase"] = "pre-drift"  # promote a post-drift row into the frozen set
        problems = self.vm.validate(doc)
        self.assertTrue(problems)
        self.assertTrue(
            any("pre_drift_counts" in p or "frozen checked total" in p for p in problems),
            problems,
        )

    def test_declared_pre_counts_cannot_absorb_a_post_drift_row(self) -> None:
        doc = copy.deepcopy(self.doc)
        doc["pre_drift_counts"]["register_permutation"] = {
            "total": 1,
            "checked": 1,
            "failed": 0,
            "not_run": 0,
            "crashed": 0,
        }
        problems = self.vm.validate(doc)
        self.assertTrue(any("register_permutation" in p for p in problems), problems)

    def test_a_row_without_a_phase_is_refused(self) -> None:
        doc = copy.deepcopy(self.doc)
        doc["variants"][0].pop("phase")
        problems = self.vm.validate(doc)
        self.assertTrue(any("phase" in p for p in problems), problems)

    def test_a_non_reconciling_post_count_is_refused(self) -> None:
        doc = copy.deepcopy(self.doc)
        doc["post_drift_counts"]["register_permutation"]["not_run"] = 0
        problems = self.vm.validate(doc)
        self.assertTrue(problems)


if __name__ == "__main__":
    unittest.main()
