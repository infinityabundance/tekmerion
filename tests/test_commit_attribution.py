#!/usr/bin/env python3
"""Tests for tools/commit_attribution.py (generic commit-trailer policy)."""

from __future__ import annotations

import os
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOOL = ROOT / "tools" / "commit_attribution.py"


def run_tool(*args: str, cwd: Path | None = None, env: dict[str, str] | None = None):
    return subprocess.run(
        ["python3", str(TOOL), *args],
        cwd=str(cwd or ROOT),
        env=env,
        capture_output=True,
        text=True,
    )


def git(cwd: Path, *args: str, env: dict[str, str] | None = None) -> str:
    result = subprocess.run(
        ["git", *args],
        cwd=str(cwd),
        env=env,
        capture_output=True,
        text=True,
        check=True,
    )
    return result.stdout.strip()


class CommitTrailerPolicyTests(unittest.TestCase):
    def test_trailer_is_refused(self) -> None:
        message = (
            "T11.x: example\n\nBody.\n\n"
            "Co-authored-by: Example <example@example.com>\n"
        )
        result = run_tool("check", "--message-text", message)
        self.assertEqual(result.returncode, 1)
        self.assertIn("forbidden co-author trailer", result.stderr)

    def test_trailer_case_and_indent_are_refused(self) -> None:
        for trailer in (
            "co-authored-by: A <a@example.com>",
            "  Co-Authored-By: B <b@example.com>",
        ):
            result = run_tool("check", "--message-text", f"Subject\n\n{trailer}\n")
            self.assertEqual(result.returncode, 1, trailer)

    def test_body_mentions_and_plain_message_are_allowed(self) -> None:
        message = (
            "Subject\n\nDiscussion of Co-authored-by: in prose is not a trailer.\n"
        )
        result = run_tool("check", "--message-text", message)
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_message_file_check(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "msg"
            path.write_text(
                "Subject\n\nCo-authored-by: Example <example@example.com>\n",
                encoding="utf-8",
            )
            result = run_tool("check", "--message-file", str(path))
            self.assertEqual(result.returncode, 1)
            path.write_text("Subject\n", encoding="utf-8")
            result = run_tool("check", "--message-file", str(path))
            self.assertEqual(result.returncode, 0, result.stderr)

    def test_mirror_filter_strips_all_coauthor_trailer_lines(self) -> None:
        message = (
            "Subject\n\nBody line.\n\n"
            "Co-authored-by: Example <example@example.com>\n"
            "co-authored-by: Another <another@example.com>\n"
        )
        import importlib.util

        spec = importlib.util.spec_from_file_location("commit_attribution", TOOL)
        assert spec and spec.loader
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        filtered = module.filter_mirror_message(message)
        self.assertEqual(filtered, "Subject\n\nBody line.\n\n")


class CommitAttributionMirrorTests(unittest.TestCase):
    def make_repo(self) -> tuple[tempfile.TemporaryDirectory, Path]:
        tmp = tempfile.TemporaryDirectory()
        repo = Path(tmp.name)
        env = os.environ.copy()
        env.update(
            {
                "GIT_AUTHOR_NAME": "Test Author",
                "GIT_AUTHOR_EMAIL": "author@example.com",
                "GIT_COMMITTER_NAME": "Test Author",
                "GIT_COMMITTER_EMAIL": "author@example.com",
            }
        )
        git(repo, "init", "-q")
        git(repo, "config", "user.name", "Test Author")
        git(repo, "config", "user.email", "author@example.com")
        (repo / "file.txt").write_text("base\n", encoding="utf-8")
        git(repo, "add", "file.txt")
        git(repo, "-c", "core.hooksPath=/dev/null", "commit", "-q", "-m", "base", env=env)
        (repo / "file.txt").write_text("change\n", encoding="utf-8")
        git(repo, "add", "file.txt")
        message = (
            "change\n\nBody.\n\n"
            "Co-authored-by: Example <example@example.com>\n"
        )
        git(repo, "-c", "core.hooksPath=/dev/null", "commit", "-q", "-m", message, env=env)
        return tmp, repo

    def test_filtered_commit_preserves_metadata_and_removes_trailer(self) -> None:
        tmp, repo = self.make_repo()
        try:
            canonical = git(repo, "rev-parse", "HEAD")
            parent = git(repo, "rev-parse", "HEAD^")
            raw = subprocess.check_output(
                ["git", "-C", str(repo), "cat-file", "commit", canonical], text=True
            )
            header, _ = raw.split("\n\n", 1)
            tree = [
                line.split()[1]
                for line in header.splitlines()
                if line.startswith("tree ")
            ][0]
            result = run_tool(
                "mirror-commit",
                "--git-dir",
                str(repo / ".git"),
                "--canonical-commit",
                canonical,
                "--parent",
                parent,
                "--update-ref",
                "refs/heads/mirror",
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            mirror = result.stdout.strip()
            mirror_raw = subprocess.check_output(
                ["git", "-C", str(repo), "cat-file", "commit", mirror], text=True
            )
            self.assertIn("Co-authored-by: Example", raw)
            self.assertNotIn("Co-authored-by:", mirror_raw)
            self.assertIn("Body.", mirror_raw)
            self.assertIn(f"tree {tree}", mirror_raw)
            self.assertIn(f"parent {parent}", mirror_raw)
            self.assertEqual(git(repo, "rev-parse", "refs/heads/mirror"), mirror)

            failed = run_tool(
                "check-refs", "--git-dir", str(repo / ".git"), "--ref", "refs/heads/master"
            )
            if failed.returncode != 1:
                failed = run_tool(
                    "check-refs", "--git-dir", str(repo / ".git"), "--ref", "refs/heads/main"
                )
            self.assertEqual(failed.returncode, 1)
            self.assertIn("Co-authored-by: Example", failed.stderr)

            clean = run_tool(
                "check-refs", "--git-dir", str(repo / ".git"), "--ref", "refs/heads/mirror"
            )
            self.assertEqual(clean.returncode, 0, clean.stderr)
        finally:
            tmp.cleanup()

    def test_hook_invokes_trailer_gate_before_subject_check(self) -> None:
        hook = (ROOT / ".githooks" / "commit-msg").read_text(encoding="utf-8")
        self.assertIn("tools/commit_attribution.py check", hook)
        self.assertLess(
            hook.index("tools/commit_attribution.py check"),
            hook.index("tools/commit_subject_check.py"),
        )


if __name__ == "__main__":
    unittest.main()
