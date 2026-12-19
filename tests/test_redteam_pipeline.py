#!/usr/bin/env python3
"""Permanent red-team refusal regression tests (T11.117.13).

Runs ``tools/redteam_pipeline.py`` in temporary fixtures only (no network, no
kernel, no cargo/HOL/OCaml compile, no repository writes) and asserts that
every adversarial attack remains refused, that all required categories and
attack families are present and refused, and that the committed generated
report is byte-reproducible via ``--check`` and under the 8 MiB blob limit.
"""

from __future__ import annotations

import hashlib
import json
import subprocess
import sys
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TOOLS = REPO / "tools"
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

import redteam_pipeline as rp  # noqa: E402

REPORT_JSON = REPO / rp.REPORT_JSON_REL
REPORT_MD = REPO / rp.REPORT_MD_REL
MAX_BLOB_BYTES = 8 * 1024 * 1024

REQUIRED_ATTACKS = {
    "malformed_objects": [
        "mo-truncated-elf",
        "mo-wrong-magic",
        "mo-empty-file",
        "mo-wrong-arch",
        "mo-section-table-truncated",
        "mo-digest-mismatch",
    ],
    "spoofed_specs_transcripts": [
        "ss-duplicate-verdict-bad-then-good",
        "ss-duplicate-verdict-field",
        "ss-missing-structured-verdict-line",
        "ss-prose-only-success",
        "ss-wrong-theorem",
        "ss-wrong-object-sha256",
        "ss-swapped-answer-digest",
        "ss-axiom-mask-weakened",
        "ss-hyp-nonzero",
        "ss-frees-nonzero",
        "ss-missing-conclusion-sha256",
        "ss-mismatched-frozen-statement",
        "ss-duplicate-expected-digest",
        "ss-evidence-duplicate-checked-verdict",
    ],
    "crafted_helper_libraries": [
        "ch-library-preloaded-marker",
        "ch-library-marshal-loader",
        "ch-library-dev-opt-in-outside-scope",
        "ch-extra-module-mont-help",
        "ch-extra-module-dev-moduli",
        "ch-extra-module-path-injection",
        "ch-env-ld-preload",
        "ch-env-ocamlpath",
        "ch-env-fds-home",
        "ch-env-path-shadow",
        "ch-malicious-extra-argument",
        "ch-injected-mc-name",
        "ch-injected-exec-name",
        "ch-injected-task-id",
        "ch-object-path-traversal",
        "ch-answer-path-traversal",
        "ch-statement-path-traversal",
        "ch-guard-symlink-object",
        "ch-guard-query-outside",
        "ch-guard-lemmas-symlink",
        "ch-jail-symlink-object",
        "ch-jail-symlink-query",
    ],
    "marshal_unsafe_payloads": [
        "mu-answer-marshal",
        "mu-answer-obj-magic",
        "mu-answer-binary-payload",
        "mu-answer-not-utf8",
        "mu-answer-require-directive",
        "mu-answer-use-directive",
        "mu-query-marshal",
        "mu-query-binary",
        "mu-plugin-policy-marshal",
        "mu-accel-env-value-token",
    ],
    "mismatched_conclusions": [
        "mc-conclusion-digest-changed",
        "mc-answer-digest-swapped",
        "mc-object-digest-changed",
        "mc-hyp-nonzero",
        "mc-axiom-mask-changed",
        "mc-duplicate-sealed-banner",
        "mc-binding-missing-expected-and-prose",
        "mc-binding-conflicting-conclusion-digest",
        "mc-claim-verdict-target-mismatch",
        "mc-claim-verdict-anchor-mismatch",
    ],
    "poisoned_caches_manifests_env": [
        "pc-cache-content-tampered",
        "pc-cache-entry-digest-tampered",
        "pc-cache-state-stale-key-mismatch",
        "pc-lemma-cache-content-tampered",
        "pc-manifest-bytes-tampered",
        "pc-manifest-freeze-digest-tampered",
        "pc-image-audit-freeze-mismatch",
        "pc-meta-pin-image-manifest-mismatch",
        "pc-freeze-attestation-pin-mismatch",
        "pc-frozen-descriptor-emitter-mismatch",
        "pc-spend-unregistered-route",
        "pc-spend-missing-attempt-budget",
        "pc-spend-preregistration-no-targets",
        "pc-attempt-budget-missing",
        "pc-attempt-budget-unlimited",
        "pc-attempt-budget-zero",
        "pc-attempt-budget-boolean",
        "pc-attempt-budget-conflicting",
        "pc-attempt-ledger-overspend",
        "pc-accel-env-fds-home",
        "pc-preflight-reserve-malformed",
    ],
    "cross_worker_paths": [
        "cw-batch-workdir-parent-traversal",
        "cw-batch-out-parent-traversal",
        "cw-batch-relative-path",
        "cw-batch-duplicate-id",
        "cw-batch-overlap-out",
        "cw-batch-overlap-workdir-nested",
        "cw-batch-dot-component",
        "cw-batch-symlink-workdir-into-other-worker",
        "cw-batch-cli-job-id-traversal",
        "cw-batch-cli-duplicate-job-id",
        "cw-isolation-cross-worker-overlap",
        "cw-isolation-path-traversal",
        "cw-isolation-cross-worker-channel",
        "cw-isolation-shared-temp-dir",
        "cw-spend-absolute-path-escape",
        "cw-spend-forbidden-proof-path",
    ],
}


class RedTeamPipelineTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.report = rp.run_suite()
        cls.by_id = {row["id"]: row for row in cls.report["attacks"]}

    def test_all_attacks_are_refused_and_schema_is_complete(self) -> None:
        report = self.report
        self.assertEqual(report["schema"], rp.SCHEMA)
        self.assertEqual(report["task"], rp.TASK)
        self.assertTrue(report["deterministic"])
        self.assertEqual(report["network"], "none")
        self.assertFalse(report["repository_state_modified"])
        self.assertIn("not HOL kernel soundness proofs", report["scope"])
        self.assertEqual(report["category_order"], list(rp.CATEGORY_ORDER))
        self.assertEqual(report["counts"]["total"], len(report["attacks"]))
        self.assertEqual(report["counts"]["refused"], len(report["attacks"]))
        self.assertEqual(report["counts"]["not_refused"], 0)
        self.assertTrue(report["all_refused"])
        self.assertGreaterEqual(report["counts"]["total"], 100)
        for row in report["attacks"]:
            self.assertTrue(row["refused"], row)
            self.assertTrue(row["id"])
            self.assertIn(row["category"], rp.CATEGORY_ORDER)
            self.assertTrue(row["target"])
            self.assertTrue(row["attack"])
            self.assertTrue(row["expected_refusal"])
            self.assertTrue(row["actual_outcome"])
            self.assertTrue(row["evidence_excerpt"])
            self.assertEqual(
                row["evidence_sha256"],
                hashlib.sha256(row["evidence_excerpt"].encode("utf-8")).hexdigest(),
            )
            self.assertEqual(len(row["evidence_sha256"]), 64)
            self.assertNotIn("tekmerion-redteam-", row["evidence_excerpt"])
            self.assertNotIn("tekmerion-redteam-", row["actual_outcome"])
            self.assertNotIn("tekmerion-redteam-", row["command"])
        for category in rp.CATEGORY_ORDER:
            stats = report["counts"]["by_category"][category]
            self.assertGreater(stats["attacks"], 0, category)
            self.assertEqual(stats["refused"], stats["attacks"], category)
            self.assertEqual(stats["not_refused"], 0, category)

    def test_every_required_attack_id_present_and_refused(self) -> None:
        seen_ids = set(self.by_id)
        for category, required_ids in REQUIRED_ATTACKS.items():
            for attack_id in required_ids:
                with self.subTest(category=category, attack_id=attack_id):
                    self.assertIn(attack_id, seen_ids)
                    row = self.by_id[attack_id]
                    self.assertEqual(row["category"], category)
                    self.assertTrue(row["refused"], row)
                    self.assertNotIn("NO-REFUSAL", row["actual_outcome"])
                    self.assertNotIn("ACCEPTED", row["actual_outcome"])

    def test_representative_refusal_reasons_stay_specific(self) -> None:
        expectations = {
            "mo-truncated-elf": "object-malformed:truncated",
            "mo-wrong-arch": "object-malformed:arch:arm",
            "mo-digest-mismatch": "object-digest-mismatch",
            "ss-duplicate-verdict-bad-then-good": "multiple-verdict-lines",
            "ss-duplicate-verdict-field": "duplicate-verdict-field",
            "ss-axiom-mask-weakened": "hyp=0 frees=0 axiom_mask=1,2,3",
            "ch-env-ld-preload": "prohibited-environment:LD_PRELOAD",
            "ch-env-path-shadow": "untrusted-path-shadow",
            "ch-extra-module-mont-help": "not in the sealed-clean allowlist",
            "ch-object-path-traversal": "forbidden-path:object",
            "mu-answer-obj-magic": "prohibited-construct:Obj",
            "mu-answer-binary-payload": "answer-binary-payload",
            "mc-conclusion-digest-changed": "conclusion_sha256-mismatch",
            "mc-claim-verdict-anchor-mismatch": "verdict-anchor-mismatch",
            "pc-cache-content-tampered": "payload-hash-mismatch",
            "pc-manifest-bytes-tampered": "manifest-sha256-mismatch",
            "pc-attempt-budget-unlimited": "unlimited-forbidden",
            "cw-batch-overlap-out": "batch-path-overlap",
            "cw-batch-cli-job-id-traversal": "bad or duplicate job ids",
            "cw-isolation-cross-worker-overlap": "cross-worker-path-overlap",
            "cw-spend-absolute-path-escape": "path-outside-repo",
        }
        for attack_id, token in expectations.items():
            with self.subTest(attack_id=attack_id):
                row = self.by_id[attack_id]
                self.assertTrue(row["refused"])
                self.assertIn(token, row["actual_outcome"] + " " + row["evidence_excerpt"])

    def test_committed_reports_exist_under_limit_and_match_check(self) -> None:
        for path in (REPORT_JSON, REPORT_MD):
            self.assertTrue(path.is_file(), path)
            size = path.stat().st_size
            self.assertGreater(size, 0)
            self.assertLessEqual(size, MAX_BLOB_BYTES)
        doc = json.loads(REPORT_JSON.read_text(encoding="utf-8"))
        self.assertEqual(doc["counts"], self.report["counts"])
        self.assertTrue(doc["all_refused"])
        self.assertEqual(doc["attacks"], self.report["attacks"])
        self.assertEqual(
            REPORT_JSON.read_text(encoding="utf-8"), rp.render_json(self.report)
        )
        self.assertEqual(
            REPORT_MD.read_text(encoding="utf-8"), rp.render_markdown(self.report)
        )
        proc = subprocess.run(
            [sys.executable, str(TOOLS / "redteam_pipeline.py"), "--check"],
            cwd=str(REPO),
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        self.assertIn("redteam_pipeline: OK", proc.stdout)
        self.assertIn("all_refused=true", proc.stdout)

    def test_report_is_deterministic_across_runs(self) -> None:
        again = rp.run_suite()
        self.assertEqual(rp.render_json(again), rp.render_json(self.report))
        self.assertEqual(rp.render_markdown(again), rp.render_markdown(self.report))

    def test_suite_does_not_touch_forbidden_proof_surfaces(self) -> None:
        source = (TOOLS / "redteam_pipeline.py").read_text(encoding="utf-8")
        # The suite only names forbidden path fragments to test refusal; it
        # must never open or list the real proof trees.
        for forbidden in (
            ".bench/s2n-bignum/arm/proofs/",
            ".bench/s2n-bignum/x86/proofs/",
            ".bench/ml_files",
            ".bench/toplevel-thms",
        ):
            occurrences = source.count(forbidden)
            self.assertLessEqual(occurrences, 3, forbidden)
        self.assertNotIn("subprocess.run([\"cargo\"", source)
        self.assertNotIn("socket.", source)


if __name__ == "__main__":
    unittest.main()
