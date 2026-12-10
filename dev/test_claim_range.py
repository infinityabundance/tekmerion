#!/usr/bin/env python3
"""Tests for tools/claim_range_check.py (T11.83.4).

These build throwaway git repositories and run the **shipped** auditor
(``tools/claim_range_check.py``), which in turn runs the **shipped** checker
(``tools/commit_subject_check.py``) exactly as CI does.  No copy of either tool
is used.

Run with:
    python3 -m unittest discover -s dev -p 'test_claim_range.py' -v
or:
    python3 dev/test_claim_range.py
"""

from __future__ import annotations

import hashlib
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
AUDITOR = REPO_ROOT / "tools" / "claim_range_check.py"


def git(repo: Path, *args: str, check: bool = True) -> subprocess.CompletedProcess:
    proc = subprocess.run(
        ["git", "-C", str(repo), *args],
        capture_output=True,
        text=True,
        check=False,
    )
    if check and proc.returncode != 0:
        raise AssertionError(
            f"git {' '.join(args)} failed (rc={proc.returncode})\n"
            f"stdout:\n{proc.stdout}\nstderr:\n{proc.stderr}"
        )
    return proc


def run_auditor(repo: Path, *args: str) -> subprocess.CompletedProcess:
    return subprocess.run(
        [sys.executable, str(AUDITOR), "--repo", str(repo), *args],
        capture_output=True,
        text=True,
        check=False,
    )


class ClaimRangeCheckTest(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = Path(tempfile.mkdtemp(prefix="claim-range-"))
        self.repo = self.tmp / "repo"
        self.repo.mkdir()
        git(self.repo, "init", "-q", "-b", "main")
        git(self.repo, "config", "user.email", "test@example.invalid")
        git(self.repo, "config", "user.name", "Claim Range Test")
        git(self.repo, "config", "commit.gpgsign", "false")
        # The host may set a global core.hooksPath; keep this throwaway repo
        # hermetic so an unrelated pre-commit hook cannot rewrite history.
        hooks = self.repo / ".git" / "no-hooks"
        hooks.mkdir()
        git(self.repo, "config", "core.hooksPath", str(hooks))
        self._build_history()

    def tearDown(self) -> None:
        shutil.rmtree(self.tmp, ignore_errors=True)

    def commit(self, subject: str, files: dict[str, str]) -> str:
        for rel, content in files.items():
            path = self.repo / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            with open(path, "w", encoding="utf-8") as handle:
                handle.write(content)
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", subject)
        return git(self.repo, "rev-parse", "HEAD").stdout.strip()

    def _build_history(self) -> None:
        self.c0 = self.commit("T0: initial scaffold", {"README.md": "scaffold\n"})
        # A real overclaim before the baseline tag.  It must be refused when it
        # is inside the audited range, and excluded when it is before the tag.
        self.c1 = self.commit(
            "T0: close the pre-baseline widget", {"pre-baseline.txt": "old\n"}
        )
        git(self.repo, "tag", "v0.0.1")
        self.c2 = self.commit("T0: record the plan", {"plan.txt": "plan\n"})
        self.c3 = self.commit("T0: close the widget", {"bad.txt": "bad\n"})

        evidence = (
            "CheckedVerdict theorem=TEST_THM conclusion_sha256=deadbeef hyp=0\n"
        )
        digest = hashlib.sha256(evidence.encode("utf-8")).hexdigest()
        receipt = (
            "# bound receipt\n"
            "claim_evidence=research/evidence/TEST_THM.txt\n"
            f"claim_evidence_sha256={digest}\n"
            "transition=checked\n"
            "target=TEST_THM\n"
        )
        self.c4 = self.commit(
            "T0: close TEST_THM",
            {
                "research/evidence/TEST_THM.txt": evidence,
                "research/receipts/zz-test-bound.md": receipt,
            },
        )

    # (a) a benign subject passes.
    def test_benign_commit_passes(self) -> None:
        result = run_auditor(self.repo, "--base", self.c1, "--head", self.c2)
        output = result.stdout + result.stderr
        self.assertEqual(result.returncode, 0, output)
        self.assertIn("checked 1 commit(s)", result.stdout)
        self.assertIn("PASS", result.stdout)
        self.assertIn(self.c2[:12], result.stdout)
        self.assertNotIn("pre-baseline widget", result.stdout)

    # (b) a close/prove subject with no bound evidence fails.
    def test_unbound_close_is_refused(self) -> None:
        result = run_auditor(self.repo, "--base", self.c2, "--head", self.c3)
        output = result.stdout + result.stderr
        self.assertEqual(result.returncode, 1, output)
        self.assertIn("FAIL", output)
        self.assertIn(self.c3[:12], output)
        self.assertIn("close the widget", output)
        self.assertIn("subject-claim-without-verdict", output)
        self.assertIn("FAIL: 1 commit(s) refused", output)

    # (c) a commit with a correctly bound CheckedVerdict passes.
    def test_bound_checked_verdict_passes(self) -> None:
        result = run_auditor(self.repo, "--base", self.c3, "--head", self.c4)
        output = result.stdout + result.stderr
        self.assertEqual(result.returncode, 0, output)
        self.assertIn("checked 1 commit(s)", result.stdout)
        self.assertIn("PASS", result.stdout)
        self.assertIn(self.c4[:12], result.stdout)

    # (d) the tag boundary excludes a pre-baseline overclaim, which is still
    #     refused when it is inside an audited range.
    def test_range_boundary_excludes_pre_baseline_overclaim(self) -> None:
        inside = run_auditor(self.repo, "--base", self.c0, "--head", self.c1)
        self.assertEqual(inside.returncode, 1, inside.stdout + inside.stderr)
        self.assertIn("subject-claim-without-verdict", inside.stdout + inside.stderr)

        excluded = run_auditor(self.repo, "--since-tag", "--head", self.c2)
        output = excluded.stdout + excluded.stderr
        self.assertEqual(excluded.returncode, 0, output)
        self.assertIn("checked 1 commit(s) since v0.0.1", excluded.stdout)
        self.assertIn("PASS", excluded.stdout)
        self.assertNotIn(self.c1[:12], excluded.stdout)

    def test_shallow_clone_is_refused(self) -> None:
        shallow = self.tmp / "shallow"
        clone = subprocess.run(
            ["git", "clone", "-q", "--depth", "1", self.repo.as_uri(), str(shallow)],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(clone.returncode, 0, clone.stdout + clone.stderr)

        result = run_auditor(shallow, "--since-tag")
        output = result.stdout + result.stderr
        self.assertEqual(result.returncode, 2, output)
        self.assertIn("shallow", output.lower())
        self.assertIn("fetch-depth: 0", output)


if __name__ == "__main__":
    unittest.main(verbosity=2)
