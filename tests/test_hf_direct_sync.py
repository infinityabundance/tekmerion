#!/usr/bin/env python3
"""Fixture-only tests for tools/hf_direct_sync.py."""

from __future__ import annotations

import contextlib
import importlib.util
import io
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "tools" / "hf_direct_sync.py"


def load_module():
    spec = importlib.util.spec_from_file_location("hf_direct_sync", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


hds = load_module()


def run_git(repo: Path, *args: str, check: bool = True):
    import os
    import subprocess

    env = dict(os.environ)
    env.update(
        {
            "GIT_AUTHOR_NAME": "Test Author",
            "GIT_AUTHOR_EMAIL": "test@example.com",
            "GIT_COMMITTER_NAME": "Test Author",
            "GIT_COMMITTER_EMAIL": "test@example.com",
        }
    )
    result = subprocess.run(
        ["git", "-c", "core.hooksPath=/dev/null", "-C", str(repo), *args],
        capture_output=True,
        text=True,
        env=env,
    )
    if check and result.returncode != 0:
        raise AssertionError(
            f"git {' '.join(args)} failed: {result.stderr or result.stdout}"
        )
    return result


def make_repo(path: Path, commits: list[tuple[str, str]]) -> str:
    """Create a repo with one commit per (filename, content) and both branches."""
    path.mkdir(parents=True, exist_ok=True)
    run_git(path, "init", "-q", "-b", "main")
    run_git(path, "config", "core.hooksPath", "/dev/null")
    run_git(path, "config", "user.name", "Test Author")
    run_git(path, "config", "user.email", "test@example.com")
    for index, (name, content) in enumerate(commits):
        target = path / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(content, encoding="utf-8")
        run_git(path, "add", name)
        run_git(path, "commit", "-q", "-m", f"commit {index}")
    run_git(path, "branch", "staging")
    return run_git(path, "rev-parse", "staging").stdout.strip()


def make_remote_with_refs(tmp: Path, canonical: Path, staging_sha: str, main_sha: str) -> Path:
    remote = tmp / "remote.git"
    run_git(tmp, "init", "-q", "--bare", str(remote))
    run_git(
        canonical,
        "push",
        "-q",
        str(remote),
        f"{staging_sha}:refs/heads/staging",
        f"{main_sha}:refs/heads/main",
    )
    return remote


class HfDirectSyncTests(unittest.TestCase):
    def test_parse_remote_refs(self):
        output = (
            "1111111111111111111111111111111111111111\tHEAD\n"
            "2222222222222222222222222222222222222222\trefs/heads/main\n"
            "3333333333333333333333333333333333333333\trefs/heads/staging\n"
            "4444444444444444444444444444444444444444\trefs/tags/v1\n"
            "5555555555555555555555555555555555555555\trefs/pull/1/head\n"
        )
        heads, tags, other = hds.parse_remote_refs(output)
        self.assertEqual(
            heads,
            [
                ("2222222222222222222222222222222222222222", "refs/heads/main"),
                ("3333333333333333333333333333333333333333", "refs/heads/staging"),
            ],
        )
        self.assertEqual(tags, [("4444444444444444444444444444444444444444", "refs/tags/v1")])
        self.assertEqual(other, [("5555555555555555555555555555555555555555", "refs/pull/1/head")])

    def test_preflight_detects_oversized_non_lfs_and_accepts_pointer(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            repo = base / "repo"
            sha = make_repo(repo, [("big.bin", "x" * 200)])
            result = hds.preflight(str(repo), limit=100)
            self.assertFalse(result["ok"])
            self.assertEqual(result["staging"], sha)
            self.assertEqual(len(result["oversized_non_lfs"]), 1)
            item = result["oversized_non_lfs"][0]
            self.assertEqual(item["path"], "big.bin")
            self.assertEqual(item["size"], 200)
            self.assertIn("preflight BLOCKED", hds.format_preflight(result))

            repo2 = base / "repo2"
            pointer = (
                "version https://git-lfs.github.com/spec/v1\n"
                "oid sha256:" + "0" * 64 + "\nsize 200\n"
            )
            make_repo(repo2, [("big.bin", pointer)])
            result2 = hds.preflight(str(repo2), limit=100)
            self.assertTrue(result2["ok"])
            self.assertIn("preflight OK", hds.format_preflight(result2))

    def test_preflight_ok_for_small_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp) / "repo"
            sha = make_repo(repo, [("a.txt", "small")])
            result = hds.preflight(str(repo))
            self.assertTrue(result["ok"])
            self.assertEqual(result["staging"], sha)
            self.assertEqual(result["oversized_non_lfs"], [])

    def test_verify_ok_and_failures(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            repo = base / "repo"
            sha = make_repo(repo, [("a.txt", "one")])
            main_sha = run_git(repo, "rev-parse", "main").stdout.strip()
            remote = make_remote_with_refs(base, repo, sha, main_sha)

            result = hds.verify_remote(str(repo), remote=str(remote), expect_main=main_sha)
            self.assertTrue(result["ok"], result["errors"])
            self.assertEqual(result["remote_staging"], sha)
            self.assertEqual(result["tags"], [])
            self.assertIn("verify OK", hds.format_verify(result))

            # Add a tag: verification must fail.
            run_git(remote, "update-ref", "refs/tags/vtest", sha)
            result = hds.verify_remote(str(repo), remote=str(remote))
            self.assertFalse(result["ok"])
            self.assertTrue(any("tag" in e for e in result["errors"]))
            self.assertIn("verify FAIL", hds.format_verify(result))

            # Remove tag, add unexpected branch: verification must fail.
            run_git(remote, "update-ref", "-d", "refs/tags/vtest")
            run_git(remote, "update-ref", "refs/heads/extra", sha)
            result = hds.verify_remote(str(repo), remote=str(remote))
            self.assertFalse(result["ok"])
            self.assertTrue(any("unexpected branches" in e for e in result["errors"]))
            run_git(remote, "update-ref", "-d", "refs/heads/extra")

            # Move remote staging: hash mismatch.
            run_git(repo, "checkout", "-q", "staging")
            (repo / "b.txt").write_text("two", encoding="utf-8")
            run_git(repo, "add", "b.txt")
            run_git(repo, "commit", "-q", "-m", "second")
            run_git(repo, "checkout", "-q", "main")
            result = hds.verify_remote(str(repo), remote=str(remote))
            self.assertFalse(result["ok"])
            self.assertTrue(any("staging hash mismatch" in e for e in result["errors"]))

    def test_build_push_command(self):
        cmd = hds.build_push_command("huggingface", "refs/heads/staging")
        self.assertNotIn("--force-with-lease", " ".join(cmd))
        self.assertEqual(cmd[-2:], ["huggingface", "refs/heads/staging:refs/heads/staging"])
        cmd = hds.build_push_command(
            "huggingface",
            "refs/heads/staging",
            old_remote_staging="a" * 40,
            transition_force=True,
        )
        self.assertIn(f"--force-with-lease=refs/heads/staging:{'a' * 40}", cmd)
        with self.assertRaisesRegex(hds.SyncError, "requires --expect-old-staging"):
            hds.build_push_command(
                "huggingface",
                "refs/heads/staging",
                old_remote_staging=None,
                transition_force=True,
            )

    def test_sync_fast_forward_local_bare(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            repo = base / "repo"
            first = make_repo(repo, [("a.txt", "one")])
            main_sha = first
            remote = make_remote_with_refs(base, repo, first, main_sha)

            run_git(repo, "checkout", "-q", "staging")
            (repo / "b.txt").write_text("two", encoding="utf-8")
            run_git(repo, "add", "b.txt")
            run_git(repo, "commit", "-q", "-m", "second")
            new_sha = run_git(repo, "rev-parse", "staging").stdout.strip()

            result = hds.sync(
                str(repo),
                remote=str(remote),
                expect_main=main_sha,
                timeout=60,
            )
            self.assertTrue(result["verification"]["ok"], result["verification"]["errors"])
            self.assertEqual(result["verification"]["remote_staging"], new_sha)
            self.assertEqual(result["verification"]["remote_main"], main_sha)
            self.assertIn("staging", result["push_output"])

    def test_sync_refuses_non_fast_forward_without_transition_flag(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            repo = base / "repo"
            first = make_repo(repo, [("a.txt", "one")])
            # Unrelated staging commit in a local branch keeps the object local
            # so the tool's ancestor check is deterministic.
            run_git(repo, "checkout", "-q", "--orphan", "other")
            run_git(repo, "rm", "-q", "-rf", ".")
            (repo / "c.txt").write_text("other", encoding="utf-8")
            run_git(repo, "add", "c.txt")
            run_git(repo, "commit", "-q", "-m", "other root")
            other_sha = run_git(repo, "rev-parse", "other").stdout.strip()
            run_git(repo, "checkout", "-q", "staging")
            remote = make_remote_with_refs(base, repo, first, first)
            # Replace remote staging with the unrelated commit.
            run_git(repo, "push", "-q", "--force", str(remote), f"{other_sha}:refs/heads/staging")
            with self.assertRaisesRegex(hds.SyncError, "non-fast-forward"):
                hds.sync(str(repo), remote=str(remote), timeout=60)
            # Remote staging remains untouched.
            result = hds.verify_remote(str(repo), remote=str(remote))
            self.assertEqual(result["remote_staging"], other_sha)

    def test_sync_transition_force_with_lease(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            repo = base / "repo"
            first = make_repo(repo, [("a.txt", "one")])
            run_git(repo, "checkout", "-q", "--orphan", "other")
            run_git(repo, "rm", "-q", "-rf", ".")
            (repo / "c.txt").write_text("other", encoding="utf-8")
            run_git(repo, "add", "c.txt")
            run_git(repo, "commit", "-q", "-m", "other root")
            other_sha = run_git(repo, "rev-parse", "other").stdout.strip()
            run_git(repo, "checkout", "-q", "staging")
            remote = make_remote_with_refs(base, repo, first, first)
            run_git(repo, "push", "-q", "--force", str(remote), f"{other_sha}:refs/heads/staging")

            result = hds.sync(
                str(repo),
                remote=str(remote),
                transition_force=True,
                expect_old_staging=other_sha,
                expect_main=first,
                timeout=60,
            )
            self.assertTrue(result["verification"]["ok"], result["verification"]["errors"])
            self.assertEqual(result["verification"]["remote_staging"], first)
            self.assertEqual(result["verification"]["remote_main"], first)

            # Wrong lease expectation must refuse before pushing.
            with self.assertRaisesRegex(hds.SyncError, "lease precondition failed"):
                hds.sync(
                    str(repo),
                    remote=str(remote),
                    transition_force=True,
                    expect_old_staging="0" * 40,
                    timeout=60,
                )

    def test_sync_refuses_blocked_preflight(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            repo = base / "repo"
            sha = make_repo(repo, [("big.bin", "x" * 200)])
            remote = make_remote_with_refs(base, repo, sha, sha)
            with self.assertRaisesRegex(hds.SyncError, "blocked by non-LFS"):
                hds.sync(str(repo), remote=str(remote), limit_bytes=100, timeout=60)

    def test_cli_check_exit_codes(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            repo = base / "repo"
            sha = make_repo(repo, [("a.txt", "one")])
            remote = make_remote_with_refs(base, repo, sha, sha)
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                rc = hds.main(
                    [
                        "--canonical",
                        str(repo),
                        "--remote",
                        str(remote),
                        "--check",
                        "--timeout",
                        "60",
                    ]
                )
            self.assertEqual(rc, 0, out.getvalue())
            self.assertIn("verify OK", out.getvalue())

            # Remove staging from remote to force a mismatch failure.
            run_git(remote, "update-ref", "refs/heads/staging", sha)
            run_git(repo, "checkout", "-q", "staging")
            (repo / "b.txt").write_text("two", encoding="utf-8")
            run_git(repo, "add", "b.txt")
            run_git(repo, "commit", "-q", "-m", "second")
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                rc = hds.main(
                    [
                        "--canonical",
                        str(repo),
                        "--remote",
                        str(remote),
                        "--check",
                        "--timeout",
                        "60",
                    ]
                )
            self.assertEqual(rc, 1)
            self.assertIn("verify FAIL", out.getvalue())


if __name__ == "__main__":
    unittest.main()
