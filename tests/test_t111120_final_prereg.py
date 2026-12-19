#!/usr/bin/env python3
"""Permanent invariant checks for the T11.120.1 final attempt-2 preregistration.

Verifies (without reading answer text):
  * decision 0025 authorizes at most 28G via its machine-readable line;
  * the OTS-anchored final preregistration freezes the 23G host-safe cap,
    MemorySwapMax=0, OOMPolicy=continue, 1s RSS sampling, the pinned answer
    hash/size and the exact command;
  * preregistration bytes still match the OTS proof file hash;
  * the final run-result records `no verdict: resource limit` honestly,
    no retry/new attempt, target remains spent, and the cgroup cap did not
    fire (oom_kill=0, peak < max).
"""

from __future__ import annotations

import hashlib
import json
import re
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DECISION = ROOT / "research/decisions/0025-attempt2-final-memory-cap.md"
FINAL = ROOT / "research/sealed/reserve3/attempt2/reexecution/final"
PREREG = FINAL / "preregistration.json"
PREREG_OTS = FINAL / "preregistration.json.ots"
PREFLIGHT = FINAL / "preflight-verification.json"
RUN_RESULT = FINAL / "run-result.json"

PREREG_SHA256 = "8fd6ef6c156088a44984fe54dc09565056048bd29033a177e67ec4645e3ad666"
PREREG_OTS_SHA256 = "32ce867e2caeb31de979408dfe597e9034aebcae6f42abeddb909dda1b1aa7f8"
DECISION_SHA256 = "1ec6e5a69a4d13838cc363352a186ad993758c7c7915399c10ecbfbccd5b13ec"
ANSWER_SHA256 = "7ea3fd163afe0a851103596345e246c5e269c0b3d35767270839529a30bdb901"
ANSWER_BYTES = 428057


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


class FinalPreregInvariantTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.prereg = json.loads(PREREG.read_text(encoding="utf-8"))
        cls.result = json.loads(RUN_RESULT.read_text(encoding="utf-8"))

    def test_decision_authorization_and_hash(self) -> None:
        self.assertTrue(DECISION.is_file())
        self.assertEqual(sha256(DECISION), DECISION_SHA256)
        text = DECISION.read_text(encoding="utf-8")
        match = re.search(r"^authorized-max-gb:\s*(\d+)\s*$", text, re.M)
        self.assertIsNotNone(match, "decision 0025 machine line missing")
        assert match is not None
        self.assertEqual(int(match.group(1)), 28)

    def test_preregistration_frozen_fields(self) -> None:
        p = self.prereg
        self.assertEqual(p["schema"], "tekmerion.reserve3-attempt2-final-preregistration/v1")
        self.assertEqual(p["task"], "T11.120.1")
        self.assertTrue(p["not_a_new_attempt"])
        self.assertTrue(p["target_remains_spent"])
        self.assertFalse(p["answer"]["answer_text_read"])
        self.assertEqual(p["answer"]["sha256"], ANSWER_SHA256)
        self.assertEqual(p["answer"]["bytes"], ANSWER_BYTES)
        cap = p["resource_limit"]["final_cap"]
        self.assertEqual(cap["spec"], "23G")
        self.assertEqual(cap["bytes"], 23 * 1024**3)
        self.assertLessEqual(int(cap["spec"].rstrip("G")), 28)
        self.assertEqual(cap["memory_swap_max"], 0)
        self.assertEqual(cap["oom_policy"], "continue")
        self.assertEqual(cap["required_available_gb"], 69)
        self.assertEqual(p["resource_limit"]["decision"]["authorized_max_gb"], 28)
        self.assertIn("28G", p["resource_limit"]["why_28g_not_run"])
        self.assertEqual(p["rss_sampling"]["interval_s"], 1.0)
        self.assertEqual(
            p["rss_sampling"]["log"]["path"],
            "research/experiments/xcii773/rss-samples.jsonl",
        )
        self.assertTrue(p["outcome_policy"]["one_final_run_only"])
        self.assertEqual(p["outcome_policy"]["retries_permitted"], 0)
        self.assertFalse(p["outcome_policy"]["second_cap_permitted"])
        self.assertTrue(p["outcome_policy"]["no_coverage_or_admission_claim"])
        self.assertEqual(p["exact_command"]["command"].count("23G"), 3)
        self.assertIn("--rss-log research/experiments/xcii773/rss-samples.jsonl", p["exact_command"]["command"])
        self.assertIn("--decision research/decisions/0025-attempt2-final-memory-cap.md", p["exact_command"]["command"])

    def test_preregistration_anchored_to_ots_and_preflight(self) -> None:
        self.assertEqual(sha256(PREREG), PREREG_SHA256)
        self.assertEqual(sha256(PREREG_OTS), PREREG_OTS_SHA256)
        self.assertEqual(self.prereg["preregistration_preflight"]["sha256"], sha256(PREFLIGHT))
        self.assertEqual(self.prereg["resource_limit"]["decision"]["sha256"], DECISION_SHA256)
        ots = ROOT / ".bench/ots-venv/bin/ots"
        if not (ots.is_file() and ots.stat().st_mode & 0o111):
            self.skipTest("ots client not installed under .bench; .ots byte check still done")
        proc = subprocess.run(
            [str(ots), "info", str(PREREG_OTS)],
            capture_output=True,
            text=True,
            check=False,
            timeout=60,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        match = re.search(r"File sha256 hash:\s*([0-9a-f]{64})", proc.stdout)
        self.assertIsNotNone(match, proc.stdout)
        assert match is not None
        self.assertEqual(match.group(1), PREREG_SHA256)

    def test_run_result_honest_no_verdict_and_no_retry(self) -> None:
        r = self.result
        self.assertEqual(r["preregistration"]["sha256"], PREREG_SHA256)
        self.assertEqual(r["preregistration"]["ots_sha256"], PREREG_OTS_SHA256)
        self.assertTrue(r["preregistration"]["ots_hash_matches_prereg"])
        self.assertEqual(r["answer"]["sha256"], ANSWER_SHA256)
        self.assertEqual(r["answer"]["bytes_after_result"], ANSWER_BYTES)
        self.assertFalse(r["answer"]["changed_after_result"])
        outcome = r["outcome"]
        self.assertEqual(outcome["status"], "no verdict: resource limit")
        self.assertEqual(outcome["kernel_rc"], 134)
        self.assertFalse(outcome["verdict_reached"])
        self.assertIsNone(outcome["conclusion_sha256"])
        self.assertIn("no verdict", outcome["spend_attempt_bookkeeping"]["label"])
        self.assertTrue(outcome["spend_attempt_bookkeeping"]["not_refused"])
        self.assertTrue(outcome["spend_attempt_bookkeeping"]["not_a_failure_of_the_target"])
        self.assertFalse(outcome["spend_attempt_bookkeeping"]["new_attempt_claimed"])
        memory = r["memory"]
        self.assertEqual(memory["cgroup"]["memory_max_bytes"], 23 * 1024**3)
        self.assertEqual(memory["cgroup"]["memory_swap_max"], 0)
        self.assertEqual(memory["cgroup"]["events"]["oom_kill"], 0)
        self.assertEqual(memory["cgroup"]["events"]["max"], 0)
        self.assertFalse(memory["cgroup"]["memory_peak_equals_max"])
        self.assertTrue(memory["cgroup_cap_fired"] is False)
        self.assertTrue(r["stopping_rule_observed"])
        for evidence in r["evidence_files"]:
            path = ROOT / evidence
            self.assertTrue(path.is_file(), f"missing evidence {evidence}")

    def test_referenced_evidence_paths_exist_and_answer_not_copied(self) -> None:
        evidence_dir = ROOT / "research/experiments/xcii773"
        for name in (
            "rss-samples.jsonl",
            "rss-summary.json",
            "reexecution.stdout.txt",
            "reexecution.stderr.txt",
            "reexecution.rc.txt",
            "verdict.transcript",
            "ots-info.txt",
            "pre-run-checks.txt",
            "post-run-checks.txt",
        ):
            self.assertTrue((evidence_dir / name).is_file(), name)
        # No answer copy is committed in evidence; only the hash/size appears.
        for p in evidence_dir.iterdir():
            if p.is_file():
                self.assertLess(p.stat().st_size, 8 * 1024 * 1024, p)
                self.assertNotIn("answer.fed", p.name)


if __name__ == "__main__":
    unittest.main(verbosity=2)
