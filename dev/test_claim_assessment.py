#!/usr/bin/env python3
"""Tests for tools/claim_assessment.py (T11.83.7 / T11.83.8).

The tests use the **real committed evidence** for the positive and variant-A
claims, and throwaway files under ``tempfile`` for the controls.  The shipped
tool is imported directly (so the residual classes can be asserted) and is also
run through its CLI (so the exit codes are asserted).

Run with:
    python3 -m unittest dev/test_claim_assessment.py -v
or:
    python3 -m unittest discover -s dev -p 'test_claim_assessment.py' -v
"""

from __future__ import annotations

import hashlib
import importlib.util
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
TOOL = REPO_ROOT / "tools" / "claim_assessment.py"
CLAIMS = REPO_ROOT / "research" / "assessments" / "claims"

VERDICT = REPO_ROOT / "research" / "evidence" / "x86.bignum_madd" / "verdict.txt"
REFUSAL = (
    REPO_ROOT
    / "research"
    / "axis-a"
    / "observations"
    / "x86__bignum_madd__BIGNUM_MADD_CORRECT"
    / "refusal.json"
)


def load_tool():
    spec = importlib.util.spec_from_file_location("claim_assessment_under_test", TOOL)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    # Register the module before execution: dataclasses (Python 3.14) resolves
    # annotation names through sys.modules[cls.__module__].
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


CA = load_tool()


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def base_claim(transition: str = "checked", required: list | None = None) -> dict:
    return {
        "schema": "tekmerion.claim/1",
        "id": "synthetic-control",
        "statement": "A prose sentence; descriptive only and never authority.",
        "target": {
            "kind": "theorem",
            "name": "BIGNUM_MADD_CORRECT",
            "task": "x86.bignum_madd.BIGNUM_MADD_CORRECT",
        },
        "transition": transition,
        "required": [] if required is None else required,
    }


def verdict_role(path: Path | str, **overrides) -> dict:
    role = {
        "role": "verdict",
        "kind": "checked_verdict",
        "path": str(path),
        "sha256": sha256_file(Path(path)),
        "target": "BIGNUM_MADD_CORRECT",
    }
    role.update(overrides)
    return role


def assess(claim: dict, repo: Path = REPO_ROOT) -> dict:
    return CA.assess_claim(CA.validate_claim_schema(claim), str(repo))


def run_cli(*args: str) -> subprocess.CompletedProcess:
    return subprocess.run(
        [sys.executable, str(TOOL), *args],
        capture_output=True,
        text=True,
        check=False,
    )


class ClaimAssessmentTest(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = Path(tempfile.mkdtemp(prefix="claim-assessment-"))

    def tearDown(self) -> None:
        shutil.rmtree(self.tmp, ignore_errors=True)

    # (1) the real x86 evidence bundle + construction record establish the
    #     checked state.
    def test_established_x86_bundle_and_record(self) -> None:
        claim = json.loads((CLAIMS / "x86-bignum-madd-checked.claim.json").read_text())
        result = assess(claim)
        self.assertEqual(result["status"], "ESTABLISHED", result["residual"])
        self.assertEqual(result["residual"], [])
        self.assertEqual(result["validated_roles"], ["construction_record", "evidence_bundle"])
        self.assertTrue(result["mechanism"]["supported"])
        self.assertEqual(result["chain_status"], "complete")

        proc = run_cli("--claim", str(CLAIMS / "x86-bignum-madd-checked.claim.json"), "--json")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        payload = json.loads(proc.stdout)
        self.assertEqual(payload["status"], "ESTABLISHED")
        self.assertFalse(payload["statement_is_authority"])

    # (2) a required role whose file is absent is MissingEvidence and UNRESOLVED.
    def test_missing_object_is_unresolved_with_missing_evidence(self) -> None:
        claim = base_claim(required=[
            {
                "role": "absent",
                "kind": "checked_verdict",
                "path": "does-not-exist.txt",
                "sha256": "a" * 64,
            }
        ])
        result = assess(claim, self.tmp)
        self.assertEqual(result["status"], "UNRESOLVED")
        classes = [item["class"] for item in result["residual"]]
        self.assertIn("MissingEvidence", classes)
        evidence = [item for item in result["residual"] if item["class"] == "MissingEvidence"]
        self.assertEqual(evidence[0]["role"], "absent")
        self.assertEqual(evidence[0]["reason"], "missing")

        proc = run_cli("--claim", str(self._write_claim(claim)), "--repo", str(self.tmp), "--json")
        self.assertEqual(proc.returncode, 1, proc.stderr)

    # (3) a file whose bytes no longer hash to the recorded digest is STALE.
    def test_digest_mismatch_is_stale(self) -> None:
        copied = self.tmp / "verdict.txt"
        shutil.copyfile(VERDICT, copied)
        claim = base_claim(required=[
            {
                "role": "verdict",
                "kind": "checked_verdict",
                "path": "verdict.txt",
                "sha256": "0" * 64,
            }
        ])
        result = assess(claim, self.tmp)
        self.assertEqual(result["status"], "STALE")
        classes = [item["class"] for item in result["residual"]]
        self.assertIn("MissingEvidence", classes)
        reasons = [item["reason"] for item in result["residual"]]
        self.assertIn("digest_mismatch", reasons)

    # (4) prose alone never establishes a claim.
    def test_prose_only_is_unresolved(self) -> None:
        result = assess(base_claim(required=[]))
        self.assertEqual(result["status"], "UNRESOLVED")
        self.assertFalse(result["statement_is_authority"])
        self.assertIn("MissingMechanism", [item["class"] for item in result["residual"]])

    # (5) a validated record that supports `checked` cannot support `admitted`.
    def test_transition_mismatch_is_unresolved(self) -> None:
        claim = base_claim(transition="admitted", required=[verdict_role(VERDICT)])
        result = assess(claim)
        self.assertEqual(result["status"], "UNRESOLVED")
        self.assertEqual(result["validated_roles"], ["verdict"])
        mechanism = [item for item in result["residual"] if item["class"] == "MissingMechanism"]
        self.assertEqual(len(mechanism), 1)
        self.assertEqual(mechanism[0]["transition"], "admitted")
        self.assertIn("checked", result["mechanism"]["supported_transitions"])

    # (6) a validated refusal record refutes the claim it names.
    def test_refusal_record_refutes(self) -> None:
        role = {
            "role": "observation_refusal",
            "kind": "refusal",
            "path": str(REFUSAL),
            "sha256": sha256_file(REFUSAL),
            "target": "x86.bignum_madd.BIGNUM_MADD_CORRECT",
        }
        result = assess(base_claim(transition="refuted", required=[role]))
        self.assertEqual(result["status"], "REFUTED")
        self.assertEqual(result["refutation"]["role"], "observation_refusal")
        self.assertIn("no-audited-answer-identity", result["refutation"]["reason"])

        proc = run_cli(
            "--claim",
            str(self._write_claim(base_claim(transition="refuted", required=[role]))),
            "--json",
        )
        self.assertEqual(proc.returncode, 1, proc.stderr)

    # (7) variant A's answer exists, but there is no sealed-kernel verdict, so
    #     the generalisation claim is UNRESOLVED with the missing kernel role.
    def test_variant_a_generalisation_missing_kernel(self) -> None:
        claim = json.loads((CLAIMS / "variant-a-generalises.claim.json").read_text())
        result = assess(claim)
        self.assertEqual(result["status"], "UNRESOLVED")
        self.assertEqual(result["validated_roles"], ["variant_a_transfer"])
        self.assertEqual(result["chain_status"], "incomplete")

        transfer = next(r for r in result["required"] if r["role"] == "variant_a_transfer")
        self.assertEqual(transfer["state"], "validated")
        self.assertEqual(transfer["supported_transitions"], ["transferred"])
        self.assertNotIn("generalises", transfer["supported_transitions"])

        kernel = next(r for r in result["required"] if r["role"] == "variant_a_kernel_verdict")
        self.assertNotEqual(kernel["state"], "validated")
        self.assertIn("no-checked-verdict", kernel["detail"])

        evidence = [item for item in result["residual"] if item["class"] == "MissingEvidence"]
        self.assertTrue(evidence)
        self.assertEqual(evidence[0]["role"], "variant_a_kernel_verdict")
        self.assertEqual(evidence[0]["reason"], "no-checked-verdict")
        mechanism = [item for item in result["residual"] if item["class"] == "MissingMechanism"]
        self.assertEqual(mechanism[0]["transition"], "generalises")
        self.assertFalse(result["mechanism"]["supported"])

    # (8) a declared unimplemented capability is a typed residual, not silence.
    def test_missing_capability_is_typed(self) -> None:
        role = verdict_role(VERDICT, capability="hol-kernel-replay")
        result = assess(base_claim(required=[role]))
        self.assertEqual(result["status"], "UNRESOLVED")
        capabilities = [
            item for item in result["residual"] if item["class"] == "MissingCapability"
        ]
        self.assertEqual(len(capabilities), 1)
        self.assertEqual(capabilities[0]["capability"], "hol-kernel-replay")

    # CLI usage / schema errors are exit 2, never a silent assessment.
    def test_usage_and_schema_errors_are_exit_2(self) -> None:
        no_claim = run_cli("--json")
        self.assertEqual(no_claim.returncode, 2, no_claim.stdout + no_claim.stderr)

        bad = self.tmp / "bad.json"
        bad.write_text("{not json", encoding="utf-8")
        proc = run_cli("--claim", str(bad))
        self.assertEqual(proc.returncode, 2, proc.stdout + proc.stderr)

        wrong_schema = base_claim()
        wrong_schema["schema"] = "not-a-claim"
        proc = run_cli("--claim", str(self._write_claim(wrong_schema)))
        self.assertEqual(proc.returncode, 2, proc.stdout + proc.stderr)

    def test_cli_self_test(self) -> None:
        proc = run_cli("--self-test")
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        self.assertIn("self-test ok", proc.stdout)

    def _write_claim(self, claim: dict) -> Path:
        path = self.tmp / "claim.json"
        path.write_text(json.dumps(claim), encoding="utf-8")
        return path


if __name__ == "__main__":
    unittest.main(verbosity=2)
