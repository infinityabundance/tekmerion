#!/usr/bin/env python3
"""Focused tests for the TODO split/index/lint tooling."""

from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))

import todo_index  # noqa: E402
import todo_lint  # noqa: E402


class TodoSplitIndexLintTests(unittest.TestCase):
    def make_fixture(self) -> tuple[tempfile.TemporaryDirectory, Path]:
        tmp = tempfile.TemporaryDirectory()
        root = Path(tmp.name)
        (root / "research/todo-archive").mkdir(parents=True)
        (root / "research/todo-open").mkdir(parents=True)
        (root / "TODO.md").write_text(
            "# TODO\n\n"
            "## T11.125 — active\n\n"
            "- [ ] **T11.125.1 (P0) Open task.** Acceptance: do it.\n\n",
            encoding="utf-8",
        )
        (root / "research/todo-open/T11.100.md").write_text(
            "# TODO open backlog — T11.100\n\n"
            "## T11.100 — old\n\n"
            "- [~] **T11.100.1 (P1) In-progress backlog.** Acceptance: later.\n\n",
            encoding="utf-8",
        )
        (root / "research/todo-archive/T11.99.md").write_text(
            "# TODO archive — T11.99\n\n"
            "## T11.99 — old done\n\n"
            "- [x] **T11.99.1 (P1) Finished.** Acceptance: met.\n"
            "  - **Archive-record:** status=done; receipt/evidence=[research/receipts/r.md](../../research/receipts/r.md)\n\n",
            encoding="utf-8",
        )
        doc, md = todo_index.build_index(root)
        (root / todo_index.INDEX_JSON_REL).write_bytes(todo_index.render_json(doc))
        (root / todo_index.INDEX_MD_REL).write_bytes(todo_index.render_markdown(md))
        return tmp, root

    def test_index_and_lint_pass_on_valid_fixture(self) -> None:
        tmp, root = self.make_fixture()
        try:
            doc, _ = todo_index.build_index(root)
            self.assertEqual(doc["counts"]["total"], 3)
            self.assertEqual(doc["counts"]["open"], 2)
            self.assertEqual(doc["counts"]["done"], 1)
            self.assertEqual(todo_lint.check(root, 10000), [])
        finally:
            tmp.cleanup()

    def test_index_is_deterministic_and_detects_staleness(self) -> None:
        tmp, root = self.make_fixture()
        try:
            doc1, md1 = todo_index.build_index(root)
            doc2, md2 = todo_index.build_index(root)
            self.assertEqual(todo_index.render_json(doc1), todo_index.render_json(doc2))
            self.assertEqual(md1, md2)
            (root / todo_index.INDEX_MD_REL).write_text("stale\n", encoding="utf-8")
            problems = todo_index.check_outputs(root)
            self.assertTrue(any("todo-index.md" in p for p in problems))
        finally:
            tmp.cleanup()

    def test_lint_rejects_size_limit_and_done_item_in_active(self) -> None:
        tmp, root = self.make_fixture()
        try:
            problems = todo_lint.check(root, max_bytes=10)
            self.assertTrue(any("above the 10-byte limit" in p for p in problems))
            with (root / "TODO.md").open("a", encoding="utf-8") as handle:
                handle.write("- [x] **T11.125.2 Done in active.**\n")
            todo_index.main(["--root", str(root)])
            problems = todo_lint.check(root, 10000)
            self.assertTrue(any("done item" in p for p in problems))
        finally:
            tmp.cleanup()

    def test_archive_requires_archive_record(self) -> None:
        tmp, root = self.make_fixture()
        try:
            archive = root / "research/todo-archive/T11.99.md"
            archive.write_text(
                archive.read_text(encoding="utf-8").replace(
                    "  - **Archive-record:** status=done; receipt/evidence=[research/receipts/r.md](../../research/receipts/r.md)\n",
                    "",
                ),
                encoding="utf-8",
            )
            todo_index.main(["--root", str(root)])
            problems = todo_lint.check(root, 10000)
            self.assertTrue(any("Archive-record" in p for p in problems))
        finally:
            tmp.cleanup()


if __name__ == "__main__":
    unittest.main()
