#!/usr/bin/env python3
"""Tests for tools/hf_mirror_map.py."""

from __future__ import annotations

import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "tools" / "hf_mirror_map.py"
MAP_PATH = ROOT / "research" / "hf-mirror-map.json"
MIRROR = "/tmp/hf-rebuild2"


def load_module():
    spec = importlib.util.spec_from_file_location("hf_mirror_map", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(module)
    return module


hm = load_module()


def run_git(repo: Path, *args: str) -> None:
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
        ["git", "-C", str(repo), *args],
        capture_output=True,
        text=True,
        env=env,
    )
    if result.returncode != 0:
        raise AssertionError(
            f"git {' '.join(args)} failed: {result.stderr or result.stdout}"
        )


def make_repo(
    path: Path,
    subjects: list[str],
    extra_message: str = "",
    author: tuple[str, str] = ("Test Author", "test@example.com"),
) -> None:
    path.mkdir(parents=True, exist_ok=True)
    run_git(path, "init", "-q", "-b", "main")
    for index, subject in enumerate(subjects):
        (path / "file.txt").write_text(f"{index}\n", encoding="utf-8")
        run_git(path, "add", "file.txt")
        message = subject
        if extra_message and index == len(subjects) - 1:
            message = f"{subject}\n\n{extra_message}"
        subprocess.run(
            ["git", "-C", str(path), "commit", "-q", "-m", message],
            check=True,
            env={
                **os.environ,
                "GIT_AUTHOR_NAME": author[0],
                "GIT_AUTHOR_EMAIL": author[1],
                "GIT_COMMITTER_NAME": author[0],
                "GIT_COMMITTER_EMAIL": author[1],
            },
        )
    run_git(path, "branch", "staging")


class HfMirrorMapTests(unittest.TestCase):
    @unittest.skipUnless(os.path.isdir(MIRROR), "HF mirror clone is absent")
    def test_committed_map_passes_check(self):
        result = subprocess.run(
            [sys.executable, str(SCRIPT), "--check", str(MAP_PATH)],
            capture_output=True,
            text=True,
            cwd=str(ROOT),
        )
        self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
        self.assertIn("hf_mirror_map: OK pairs=", result.stdout)
        self.assertIn("tree_equals=true", result.stdout)

    @unittest.skipUnless(os.path.isdir(MIRROR), "HF mirror clone is absent")
    def test_generation_is_deterministic(self):
        document = json.loads(MAP_PATH.read_text(encoding="utf-8"))
        mapped = document["mapped_through"]
        first = hm.serialize(
            hm.build_map(
                str(ROOT),
                MIRROR,
                anchor_canonical=mapped["canonical"],
                anchor_hf=mapped["hf"],
            )
        )
        second = hm.serialize(
            hm.build_map(
                str(ROOT),
                MIRROR,
                anchor_canonical=mapped["canonical"],
                anchor_hf=mapped["hf"],
            )
        )
        self.assertEqual(first, second)
        self.assertEqual(first, MAP_PATH.read_text(encoding="utf-8"))

    def test_committed_map_structure(self):
        document = json.loads(MAP_PATH.read_text(encoding="utf-8"))
        self.assertEqual(document["schema"], "tekmerion.hf-mirror-map/1")
        self.assertEqual(document["decision_record"], hm.DECISION_RECORD)
        self.assertEqual(document["generated_by"], "tools/hf_mirror_map.py")
        pairs = document["pairs"]
        self.assertEqual(len(pairs), document["pairs_count"])
        self.assertGreater(len(pairs), 0)
        self.assertEqual(len({p["canonical"] for p in pairs}), len(pairs))
        self.assertEqual(len({p["hf"] for p in pairs}), len(pairs))
        for pair in pairs:
            self.assertRegex(pair["canonical"], r"^[0-9a-f]{40}$")
            self.assertRegex(pair["hf"], r"^[0-9a-f]{40}$")
        self.assertEqual(
            document["mapped_through"]["canonical"],
            pairs[-1]["canonical"],
        )
        self.assertEqual(
            document["mapped_through"]["hf"],
            pairs[-1]["hf"],
        )
        self.assertTrue(
            document["main_mapping"]["tree_equals_filtered_canonical_tree"]
        )

    def test_count_mismatch_is_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            canonical = base / "canonical"
            mirror = base / "mirror"
            make_repo(canonical, ["one", "two"])
            make_repo(mirror, ["one"])
            with self.assertRaisesRegex(hm.MapError, "commit count mismatch"):
                hm.build_map(str(canonical), str(mirror))

    def test_subject_mismatch_is_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            canonical = base / "canonical"
            mirror = base / "mirror"
            make_repo(canonical, ["one", "two"])
            make_repo(mirror, ["one", "two-different"])
            with self.assertRaisesRegex(hm.MapError, "subject mismatch"):
                hm.build_map(str(canonical), str(mirror))

    def test_matching_synthetic_repos_map(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            canonical = base / "canonical"
            mirror = base / "mirror"
            make_repo(canonical, ["one", "two"])
            make_repo(
                mirror,
                ["one", "two"],
                extra_message="Co-authored-by: Agent <a@example.com>",
                author=("Mirror Author", "mirror@example.com"),
            )
            document = hm.build_map(
                str(canonical),
                str(mirror),
                mirror_main_ref="refs/heads/main",
            )
            self.assertEqual(document["pairs_count"], 2)
            self.assertNotEqual(
                document["pairs"][0]["canonical"], document["pairs"][0]["hf"]
            )
            self.assertTrue(
                document["main_mapping"]["tree_equals_filtered_canonical_tree"]
            )

    @unittest.skipUnless(os.path.isdir(MIRROR), "HF mirror clone is absent")
    def test_corrupted_map_fails_check(self):
        document = json.loads(MAP_PATH.read_text(encoding="utf-8"))
        document["pairs"][0]["hf"] = "0" * 40
        with tempfile.TemporaryDirectory() as tmp:
            bad = Path(tmp) / "bad.json"
            bad.write_text(json.dumps(document, indent=2) + "\n", encoding="utf-8")
            result = subprocess.run(
                [sys.executable, str(SCRIPT), "--check", str(bad)],
                capture_output=True,
                text=True,
                cwd=str(ROOT),
            )
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("FAIL", result.stderr)


if __name__ == "__main__":
    unittest.main()
