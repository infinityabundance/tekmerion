#!/usr/bin/env python3
"""Permanent checks for T11.121.2 outcome labels and T11.121.1 continuation prereg.

Verifies (without reading answer text):
  * the canonical resource-limited outcome class is `no_verdict_resource`;
  * the XCII.773 final run-result carries the outcome-label erratum preserving
    the original `failed` value and original file SHA-256, while the
    OTS-anchored final preregistration and original logs are unchanged;
  * decision 0026 authorizes the continuation 200G cap and hard ceiling;
  * the continuation preregistration freezes the pinned answer hash/size
    (never its text), the cgroup-only 200G/swap=0 policy, host blocker,
    witness-first protocol, outcome classes including no_verdict_resource,
    and is anchored by an OTS proof whose file hash matches its SHA-256.
"""

from __future__ import annotations

import hashlib
import json
import re
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FINAL = ROOT / "research/sealed/reserve3/attempt2/reexecution/final"
CONT = ROOT / "research/sealed/reserve3/attempt2/reexecution/continuation"
DECISION = ROOT / "research/decisions/0026-cgroup-only-memory-enforcement-and-continuation.md"
RECEIPT = ROOT / "research/receipts/xcii775-resource-corrected-continuation-prereg.md"

ANSWER_SHA256 = "7ea3fd163afe0a851103596345e246c5e269c0b3d35767270839529a30bdb901"
ANSWER_BYTES = 428057
FINAL_PREREG_SHA256 = "8fd6ef6c156088a44984fe54dc09565056048bd29033a177e67ec4645e3ad666"
FINAL_PREREG_OTS_SHA256 = "32ce867e2caeb31de979408dfe597e9034aebcae6f42abeddb909dda1b1aa7f8"
FINAL_RUN_RESULT_ORIGINAL_SHA256 = (
    "fb04b896ce0542f95e7ad34a344a06d56e23ea2cef0a3b13f72d05697fbae173"
)
CONT_PREREG_SHA256 = "16252b044092d905740b911d79a6bbc65d741a575fb3ab95d4494b3ca4ee6279"
CONT_PREREG_OTS_SHA256 = "af4347cbe6681a3ae0af9b490e81c63aaadd441f4fc64c0210bf30c4c92864a8"
DECISION_SHA256 = "bc03ab2d1a953d8f6d101a02e43a1e272fe3c6e1c1d081e688af52ed1c2ff8df"
CANONICAL_RESOURCE_LABEL = "no_verdict_resource"


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


class OutcomeLabelAndContinuationTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.final_result = json.loads((FINAL / "run-result.json").read_text(encoding="utf-8"))
        cls.cont = json.loads((CONT / "preregistration.json").read_text(encoding="utf-8"))
        cls.final_prereg = json.loads((FINAL / "preregistration.json").read_text(encoding="utf-8"))

    def test_resource_limited_outcome_class_is_canonical(self) -> None:
        outcome = self.final_result["outcome"]
        self.assertEqual(outcome["outcome_class"], CANONICAL_RESOURCE_LABEL)
        self.assertNotEqual(outcome["outcome_class"], "failed")
        self.assertNotEqual(outcome["outcome_class"], "refused")
        self.assertEqual(outcome["status"], "no verdict: resource limit")
        self.assertFalse(outcome["verdict_reached"])
        self.assertTrue(outcome["resource_limit_hit"])
        self.assertTrue(outcome["spend_attempt_bookkeeping"]["not_refused"])
        self.assertTrue(outcome["spend_attempt_bookkeeping"]["not_a_failure_of_the_target"])

        erratum = self.final_result["outcome_label_erratum"]
        self.assertEqual(erratum["task"], "T11.121.2")
        self.assertEqual(erratum["original_outcome_class"], "failed")
        self.assertEqual(erratum["canonical_value"], CANONICAL_RESOURCE_LABEL)
        self.assertEqual(erratum["original_run_result_sha256"], FINAL_RUN_RESULT_ORIGINAL_SHA256)
        self.assertEqual(erratum["receipt"], "research/receipts/xcii775-resource-corrected-continuation-prereg.md")

        # Historical OTS-anchored files and original logs remain untouched.
        self.assertEqual(sha256(FINAL / "preregistration.json"), FINAL_PREREG_SHA256)
        self.assertEqual(sha256(FINAL / "preregistration.json.ots"), FINAL_PREREG_OTS_SHA256)
        self.assertEqual(self.final_prereg["answer"]["sha256"], ANSWER_SHA256)
        self.assertEqual(self.final_prereg["answer"]["bytes"], ANSWER_BYTES)

    def test_decision_0026_authorization_lines_and_hash(self) -> None:
        self.assertTrue(DECISION.is_file())
        self.assertEqual(sha256(DECISION), DECISION_SHA256)
        text = DECISION.read_text(encoding="utf-8")
        self.assertRegex(text, r"(?m)^authorized-max-gb:\s*200\s*$")
        self.assertRegex(text, r"(?m)^authorized-hard-max-gb:\s*200\s*$")

    def test_continuation_preregistration_frozen_fields(self) -> None:
        p = self.cont
        self.assertEqual(
            p["schema"], "tekmerion.reserve3-attempt2-continuation-preregistration/v1"
        )
        self.assertEqual(p["task"], "T11.121.1")
        self.assertTrue(p["not_a_new_attempt"])
        self.assertTrue(p["target_remains_spent"])
        self.assertFalse(p["execution_status"]["executed"])
        self.assertFalse(p["execution_status"]["witness_check_run"])
        self.assertFalse(p["execution_status"]["pinned_kernel_run"])
        self.assertIn("hardware/credential blocker", p["execution_status"]["reason"])

        answer = p["frozen_inputs"]["answer"]
        self.assertEqual(answer["sha256"], ANSWER_SHA256)
        self.assertEqual(answer["bytes"], ANSWER_BYTES)
        self.assertEqual(answer["repin_sha256"], ANSWER_SHA256)
        self.assertFalse(answer["answer_text_read"])
        self.assertIn("hash/size only", answer["privacy"])

        enforcement = p["resource_enforcement"]
        self.assertIn("cgroup v2 memory.max only", enforcement["mechanism"])
        self.assertEqual(enforcement["cgroup_memory_max"]["spec"], "200G")
        self.assertEqual(enforcement["cgroup_memory_max"]["bytes"], 200 * 1024**3)
        self.assertEqual(enforcement["memory_swap_max"], 0)
        self.assertTrue(enforcement["nested_cap_sh"]["must_not_apply_rlimit_as"])
        self.assertTrue(enforcement["nested_cap_sh"]["normal_cap_sh_unchanged"])
        self.assertEqual(enforcement["authorization"]["authorized_max_gb"], 200)
        self.assertEqual(enforcement["authorization"]["authorized_hard_max_gb"], 200)

        self.assertEqual(p["measurement_protocol"]["interval_s"], 1.0)
        phases = p["measurement_protocol"]["per_phase_markers"]["phases"]
        for phase in ("simulation", "bridge_arithmetic", "final_justification"):
            self.assertIn(phase, phases)
        self.assertIn("no_verdict_resource", p["outcome_policy"]["outcome_classes"])
        self.assertEqual(p["outcome_policy"]["resource_limit_label"], CANONICAL_RESOURCE_LABEL)
        self.assertTrue(p["outcome_policy"]["not_failed_or_refused_when_resource_limited"])
        self.assertTrue(p["outcome_policy"]["one_primary_run_only"])
        self.assertEqual(p["outcome_policy"]["retries_permitted"], 0)
        self.assertFalse(p["outcome_policy"]["second_cap_permitted"])
        self.assertIn("T11.121.3", p["remediation_if_resources_exhaust"]["linked_task"])

        exact = p["exact_command"]["command"]
        self.assertIn("tools/cap_rss.sh", exact)
        self.assertIn("200G", exact)
        self.assertIn("--decision research/decisions/0026-cgroup-only-memory-enforcement-and-continuation.md", exact)
        self.assertNotIn("tools/cap.sh --timeout", exact)
        self.assertEqual(p["private_p384_witness"]["run_order"], "witness first, pinned answer second, sequential, no other heavy process")
        self.assertFalse(p["private_p384_witness"]["witness_run_now"])
        self.assertEqual(p["proof_exposure_precondition"]["exposure_log_lines"], 0)
        self.assertFalse(p["proof_exposure_precondition"]["content_read"])

        # Every pinned path exists (excluding the future continuation evidence paths).
        for group in ("historical_identity",):
            ident = p["frozen_inputs"][group]
            for key in (
                "capture_driver",
                "adjudicator",
                "frozen_json",
                "freeze_attestation",
                "guard_manifest",
                "harness_manifest_jail",
                "image_allowlist",
                "image_manifest",
                "image_meta",
            ):
                path = ident[key].get("resolved_path") or ident[key]["path"]
                self.assertTrue((ROOT / path).is_file(), f"missing {group}.{key}: {path}")
        for rel in p["tool_pins"]:
            self.assertTrue((ROOT / rel).is_file(), rel)
            self.assertEqual(p["tool_pins"][rel]["sha256"], sha256(ROOT / rel), rel)

    def test_continuation_preregistration_ots_anchor(self) -> None:
        self.assertEqual(sha256(CONT / "preregistration.json"), CONT_PREREG_SHA256)
        self.assertEqual(sha256(CONT / "preregistration.json.ots"), CONT_PREREG_OTS_SHA256)
        ots = ROOT / ".bench/ots-venv/bin/ots"
        if not (ots.is_file() and ots.stat().st_mode & 0o111):
            self.skipTest("ots client not installed under .bench; .ots byte check still done")
        proc = subprocess.run(
            [str(ots), "info", str(CONT / "preregistration.json.ots")],
            capture_output=True,
            text=True,
            check=False,
            timeout=60,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        match = re.search(r"File sha256 hash:\s*([0-9a-f]{64})", proc.stdout)
        self.assertIsNotNone(match, proc.stdout)
        assert match is not None
        self.assertEqual(match.group(1), CONT_PREREG_SHA256)

    def test_receipt_exists(self) -> None:
        self.assertTrue(RECEIPT.is_file(), "XCII.775 receipt missing")
        self.assertLess(RECEIPT.stat().st_size, 8 * 1024 * 1024)


if __name__ == "__main__":
    unittest.main(verbosity=2)
