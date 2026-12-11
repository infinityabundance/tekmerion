"""Lint negative controls and the full TODO tracker test suite.

Run from the repository root:

    python3 -m unittest dev.todo_tracker.test_tracker

The comprehensive tracker suite lives in ``tests/test_tracker.py`` and is
re-exported here so both this module and
``python3 -m unittest discover dev/todo_tracker/tests`` run it.
"""

from __future__ import annotations

import io
import json
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

from dev.todo_tracker import parser, tracker
from dev.todo_tracker.tests.test_tracker import TrackerTest  # noqa: F401


class LintTest(unittest.TestCase):
    """Negative controls for the mechanical tick lint (T11.89.15)."""

    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory()
        self.root = Path(self._tmp.name)
        self.todo = self.root / "TODO.md"
        self.db = self.root / "state.sqlite3"

    def tearDown(self) -> None:
        self._tmp.cleanup()

    def cli(self, *args: str) -> tuple[int, str]:
        buf = io.StringIO()
        with redirect_stdout(buf), redirect_stderr(buf):
            rc = tracker.main(list(args))
        return rc, buf.getvalue()

    def write(self, checkbox: str, note: str) -> parser.Census:
        self.todo.write_text(
            "# Lint control\n\n"
            f"- [{checkbox}] **L1. A lint control item.**\n"
            f"  {note}\n",
            encoding="utf-8",
        )
        return parser.parse_todo(self.todo)

    def reasons(self, census: parser.Census) -> set[str]:
        return {violation["reason"] for violation in tracker.lint_census(census)}

    def test_ticked_partial_is_flagged(self) -> None:
        self.assertIn("ticked-partial",
                      self.reasons(self.write("x", "**Partial** — outstanding.")))

    def test_in_progress_partial_is_not_flagged(self) -> None:
        self.assertEqual(
            tracker.lint_census(self.write("~", "**Partial** — outstanding.")), [])

    def test_ticked_without_verdict_is_flagged(self) -> None:
        self.assertIn("ticked-without-verdict",
                      self.reasons(self.write("x", "Nothing here says it was checked.")))

    def test_partial_substring_is_not_a_marker(self) -> None:
        self.todo.write_text(
            "# Precision\n\n"
            "- [x] **P1. Reads a file named partial-order.md.**\n"
            "  The method is only partially routine-specific.\n"
            "  *Acceptance:* checked by the acceptance criterion.\n",
            encoding="utf-8",
        )
        self.assertEqual(tracker.lint_census(parser.parse_todo(self.todo)), [])

    def test_cli_and_strict_scan(self) -> None:
        self.write("x", "**Partial:** still outstanding.")
        base = ["--repo", str(self.root), "--todo", str(self.todo),
                "--db", str(self.db), "--out-dir", str(self.root)]
        rc, out = self.cli("lint", *base)
        self.assertEqual(rc, 1)
        self.assertIn("L1 ticked-partial", out)
        rc, out = self.cli("lint", *base, "--json")
        self.assertEqual(rc, 1)
        payload = json.loads(out)
        self.assertIn("ticked-partial",
                      {violation["reason"] for violation in payload["violations"]})
        rc, out = self.cli("scan", *base)
        self.assertEqual(rc, 0)
        self.assertIn("lint:", out)
        rc, _out = self.cli("scan", *base, "--strict")
        self.assertEqual(rc, 1)


if __name__ == "__main__":
    unittest.main()
