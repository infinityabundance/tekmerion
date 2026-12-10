"""Standard-library tests for the standalone TODO tracker.

Run from the repository root:

    python3 -m unittest discover dev/todo_tracker/tests
"""

from __future__ import annotations

import io
import json
import sqlite3
import subprocess
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

HERE = Path(__file__).resolve()
TRACKER_DIR = HERE.parents[1]
REPO_ROOT = HERE.parents[3]
sys.path.insert(0, str(TRACKER_DIR))

import parser  # noqa: E402
import storage  # noqa: E402
import tracker  # noqa: E402

SYNTHETIC = """# Synthetic TODO

A preamble paragraph that must be implemented before anything else.

## Alpha

- [ ] **A1. First requirement.**
  Do the first thing.
  *Acceptance:* the first thing works.
- [x] **A2. A completed requirement.**
  Done in a previous pass.
  *Acceptance:* the second thing works.
- [!] **A3. A blocked requirement.**
  **BLOCKED:** no credentials.
- [~] **A4. A working requirement.**
  *Acceptance:* partial progress is visible.
- [ ] **A5. A duplicated requirement.**
  First copy.
- [ ] A checkbox without an identifier.
  *Acceptance:* the derived id is stable.
- [ ] **N1. Parent requirement.**
  1. First nested requirement must happen.
  2. Second nested requirement.
- [x] **A6. An unverified completed requirement.**
  No receipt names this item.

## Beta

1. A numbered top-level requirement.
2. Another numbered requirement.
- [ ] **B1. Beta requirement.**
- [ ] **A5. A duplicated requirement.**
  Second copy.

A closing paragraph that should be reconciled because it adds work.
"""


class TrackerTest(unittest.TestCase):
    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory()
        self.root = Path(self._tmp.name)
        self.todo = self.root / "TODO.md"
        self.db = self.root / "state.sqlite3"
        self.out = self.root
        (self.root / "research" / "receipts").mkdir(parents=True)
        (self.root / "research" / "receipts" / "evidence.md").write_text(
            "Receipt: A2 was completed with a command transcript.\n", encoding="utf-8"
        )
        self.todo.write_text(SYNTHETIC, encoding="utf-8")

    def tearDown(self) -> None:
        self._tmp.cleanup()

    # -- helpers -----------------------------------------------------------

    def cli(self, *args: str) -> tuple[int, str]:
        buf = io.StringIO()
        with redirect_stdout(buf), redirect_stderr(buf):
            rc = tracker.main(list(args))
        return rc, buf.getvalue()

    def scan(self, *extra: str) -> tuple[int, str]:
        return self.cli("scan", "--repo", str(self.root), "--todo", str(self.todo),
                        "--db", str(self.db), "--out-dir", str(self.out), *extra)

    def reconcile(self) -> tuple[int, str]:
        return self.cli("reconcile", "--repo", str(self.root), "--todo", str(self.todo),
                        "--db", str(self.db), "--out-dir", str(self.out), "--json")

    def conn(self) -> sqlite3.Connection:
        c = storage.connect(self.db)
        storage.init_schema(c)
        return c

    def item(self, c: sqlite3.Connection, item_id: str) -> dict:
        row = storage.find_requirement(c, item_id)
        self.assertIsNotNone(row, item_id)
        return row

    # -- census ------------------------------------------------------------

    def test_full_document_read(self) -> None:
        census = parser.parse_todo(self.todo)
        self.assertGreater(census.counts()["total"], 0)
        checkboxes = [i for i in census.items if i.kind == "checkbox"]
        self.assertEqual(len(checkboxes), census.checkbox_markers)
        self.assertEqual(census.checkbox_markers, 10)
        self.assertEqual({i.checkbox for i in checkboxes}, {" ", "x", "~", "!"})
        self.assertTrue(all(i.id for i in census.items))
        self.assertEqual(len({i.id for i in census.items}), len(census.items))
        self.assertGreater(census.prose_captured, 0)
        self.assertEqual(
            census.prose_unaccounted,
            census.prose_blocks_total - census.prose_captured,
        )

    def test_document_order(self) -> None:
        census = parser.parse_todo(self.todo)
        positions = [(i.line_start, i.document_order) for i in census.items]
        lines = [p[0] for p in positions]
        self.assertEqual(lines, sorted(lines))
        self.assertEqual([p[1] for p in positions], list(range(len(positions))))

    def test_nested_requirements(self) -> None:
        census = parser.parse_todo(self.todo)
        nested = [i for i in census.items if i.kind == "numbered" and i.parent_id == "N1"]
        self.assertEqual(len(nested), 2)
        self.assertEqual(nested[0].id, "sec:alpha:1")
        self.assertEqual(nested[1].id, "sec:alpha:2")
        self.assertIn("must happen", nested[0].text)

    def test_stable_ids_across_synthetic_reorder(self) -> None:
        parts = SYNTHETIC.split("\n## ")
        head = parts[0]
        alpha = "## " + parts[1]
        beta = "## " + parts[2]
        reordered = head + "\n" + beta.rstrip() + "\n\n" + alpha.rstrip() + "\n"
        first = parser.parse_todo(self.todo)
        other_path = self.root / "TODO-reordered.md"
        other_path.write_text(reordered, encoding="utf-8")
        second = parser.parse_todo(other_path)

        def derived_ids(census):
            return {
                i.id for i in census.items
                if i.kind == "checkbox" and i.original_id is None
            } | {i.id for i in census.items if i.kind == "prose"}

        self.assertEqual(derived_ids(first), derived_ids(second))
        self.assertEqual(
            {i.original_id for i in first.items if i.original_id},
            {i.original_id for i in second.items if i.original_id},
        )

    def test_missing_and_duplicate_detection(self) -> None:
        rc, _ = self.scan()
        self.assertEqual(rc, 0)
        c = self.conn()
        duplicate = self.item(c, "A5#2")
        self.assertEqual(duplicate["status"], "duplicate")
        self.assertEqual(duplicate["duplicate_of"], "A5")
        c.close()

        text = SYNTHETIC.replace("- [ ] **B1. Beta requirement.**\n", "")
        self.todo.write_text(text, encoding="utf-8")
        rc, out = self.reconcile()
        self.assertEqual(rc, 0)
        payload = json.loads(out)
        self.assertIn("B1", payload["reconcile"]["removed"])
        c = self.conn()
        removed = self.item(c, "B1")
        self.assertTrue(removed["removed"])
        self.assertEqual(removed["status"], "open")
        c.close()

    # -- status / reconciliation ------------------------------------------

    def test_completed_vs_incomplete_separation(self) -> None:
        self.scan()
        c = self.conn()
        self.assertEqual(self.item(c, "A2")["status"], "completed_with_evidence")
        self.assertFalse(self.item(c, "A2")["audited"])
        self.assertEqual(self.item(c, "A6")["status"], "historically_complete_unverified")
        self.assertFalse(self.item(c, "A6")["audited"])
        self.assertEqual(self.item(c, "A1")["status"], "open")
        self.assertEqual(self.item(c, "A4")["status"], "in_progress")
        self.assertEqual(self.item(c, "A3")["status"], "blocked")
        historical = storage.historical_counts(c)
        self.assertEqual(historical["total_x"], 2)
        self.assertEqual(historical["dispositions"]["completed_with_evidence"], 1)
        self.assertEqual(historical["dispositions"]["historically_complete_unverified"], 1)
        c.close()

    def test_fresh_scan_has_zero_audited(self) -> None:
        self.scan()
        rc, out = self.cli("status", "--repo", str(self.root), "--todo", str(self.todo),
                           "--db", str(self.db), "--out-dir", str(self.out), "--json")
        self.assertEqual(rc, 0)
        payload = json.loads(out)
        self.assertEqual(payload["counts"]["audited"], 0)
        self.assertEqual(payload["counts"]["unaudited"], payload["counts"]["total"])
        self.assertEqual(payload["audit_cursor"]["line_start"], 3)
        self.assertNotEqual(payload["execution_cursor"]["id"], payload["audit_cursor"]["id"])
        self.assertEqual(payload["execution_cursor"]["status"], "open")
        self.assertEqual(payload["execution_cursor"]["id"], "A1")
        c = self.conn()
        self.assertEqual(sum(1 for i in storage.list_requirements(c, False) if i["audited"]), 0)
        self.assertFalse(self.item(c, "A2")["audited"])
        self.assertEqual(self.item(c, "A2")["status"], "completed_with_evidence")
        c.close()

    def test_audit_limit_advances_and_requires_disposition(self) -> None:
        self.scan()
        c = self.conn()
        first = next(i for i in storage.list_requirements(c, False) if not i["audited"])
        c.close()

        rc, _ = self.cli("audit", "--limit", "1", "--note", "reviewed",
                         "--repo", str(self.root), "--todo", str(self.todo),
                         "--db", str(self.db), "--out-dir", str(self.out))
        self.assertEqual(rc, 2)  # disposition required
        rc, _ = self.cli("audit", "--limit", "1", "--status", "open",
                         "--repo", str(self.root), "--todo", str(self.todo),
                         "--db", str(self.db), "--out-dir", str(self.out))
        self.assertEqual(rc, 2)  # note required
        c = self.conn()
        self.assertEqual(storage.summary_counts(c, False)["audited"], 0)
        c.close()

        rc, out = self.cli("audit", "--limit", "1", "--status", "open",
                           "--note", "reviewed",
                           "--repo", str(self.root), "--todo", str(self.todo),
                           "--db", str(self.db), "--out-dir", str(self.out), "--json")
        self.assertEqual(rc, 0)
        payload = json.loads(out)
        self.assertEqual(payload["count"], 1)
        self.assertEqual(payload["audited"][0]["requirement"], first["id"])
        self.assertTrue(payload["audited"][0]["changed"])
        self.assertNotEqual(payload["audit_cursor"]["id"], first["id"])

        c = self.conn()
        audited = self.item(c, first["id"])
        self.assertTrue(audited["audited"])
        self.assertEqual(audited["status"], "open")
        self.assertEqual(audited["audit_note"], "reviewed")
        self.assertEqual(storage.summary_counts(c, False)["audited"], 1)
        self.assertEqual(storage.summary_counts(c, False)["unaudited"],
                         storage.summary_counts(c, False)["total"] - 1)
        c.close()

    def test_audit_is_idempotent(self) -> None:
        self.scan()
        c = self.conn()
        first = next(i for i in storage.list_requirements(c, False) if not i["audited"])
        c.close()
        args = ("audit", first["id"], "--status", "open", "--note", "reviewed",
                "--repo", str(self.root), "--todo", str(self.todo),
                "--db", str(self.db), "--out-dir", str(self.out), "--json")
        rc, first_out = self.cli(*args)
        self.assertEqual(rc, 0)
        self.assertTrue(json.loads(first_out)["changed"])
        self.scan()
        c = self.conn()
        self.assertTrue(self.item(c, first["id"])["audited"])
        c.close()
        exports = {name: (self.out / name).read_bytes()
                   for name in ("inventory.json", "ledger.json", "report.md", "continuation.json")}
        rc, second_out = self.cli(*args)
        self.assertEqual(rc, 0)
        self.assertFalse(json.loads(second_out)["changed"])
        self.assertEqual(exports, {name: (self.out / name).read_bytes() for name in exports})
        c = self.conn()
        count = c.execute("SELECT COUNT(*) FROM audit_log WHERE requirement_id = ?",
                          (first["id"],)).fetchone()[0]
        self.assertEqual(count, 1)
        c.close()

    def test_changed_acceptance_criteria(self) -> None:
        self.scan()
        text = SYNTHETIC.replace(
            "*Acceptance:* the second thing works.",
            "*Acceptance:* the second thing works under a new criterion.",
        ).replace(
            "*Acceptance:* the first thing works.",
            "*Acceptance:* the first thing works under a new criterion.",
        )
        self.todo.write_text(text, encoding="utf-8")
        rc, out = self.reconcile()
        self.assertEqual(rc, 0)
        payload = json.loads(out)["reconcile"]
        self.assertIn("A1", payload["acceptance_changed"])
        self.assertIn("A2", payload["acceptance_changed"])
        c = self.conn()
        self.assertEqual(self.item(c, "A2")["status"], "stale")
        c.close()

    def test_blocked_retention(self) -> None:
        self.scan()
        self.scan()
        c = self.conn()
        self.assertEqual(self.item(c, "A3")["status"], "blocked")
        self.assertIn("no credentials", self.item(c, "A3")["blocker"])
        c.close()
        rc, out = self.cli("blocked", "--repo", str(self.root), "--todo", str(self.todo),
                           "--db", str(self.db), "--out-dir", str(self.out), "--json")
        self.assertEqual(rc, 0)
        ids = [i["id"] for i in json.loads(out)["items"]]
        self.assertIn("A3", ids)

    def test_newly_added_items(self) -> None:
        self.scan()
        text = SYNTHETIC + "\n- [ ] **B2. A newly added requirement.**\n  *Acceptance:* new.\n"
        self.todo.write_text(text, encoding="utf-8")
        rc, out = self.reconcile()
        self.assertEqual(rc, 0)
        self.assertIn("B2", json.loads(out)["reconcile"]["added"])
        c = self.conn()
        self.assertEqual(self.item(c, "B2")["status"], "open")
        c.close()

    # -- persistence / interruption ---------------------------------------

    def test_transaction_safe_write_and_resume(self) -> None:
        self.scan()
        c = self.conn()
        try:
            with self.assertRaises(RuntimeError):
                with c:
                    storage.attempt_add(c, "A1", action="interrupted", closed=False)
                    c.execute("UPDATE requirements SET status='bogus' WHERE id='A1'")
                    raise RuntimeError("simulated interruption")
        finally:
            c.close()

        c = self.conn()
        self.assertEqual(storage.attempt_list(c, "A1"), [])
        self.assertEqual(self.item(c, "A1")["status"], "open")
        with c:
            storage.attempt_add(
                c, "A1", action="started audit", result="in progress",
                next_action="finish the first thing", closed=False,
            )
        c.close()

        rc, out = self.cli("resume", "--repo", str(self.root), "--todo", str(self.todo),
                           "--db", str(self.db), "--out-dir", str(self.out), "--json")
        self.assertEqual(rc, 0)
        payload = json.loads(out)
        self.assertEqual(len(payload["open_attempts"]), 1)
        self.assertEqual(payload["open_attempts"][0]["requirement_id"], "A1")
        self.assertTrue(payload["next_executable_action"])

    def test_reproducible_aggregate_counts(self) -> None:
        self.scan()
        first = {name: (self.out / name).read_bytes() for name in
                 ("inventory.json", "ledger.json", "continuation.json", "report.md")}
        self.scan()
        second = {name: (self.out / name).read_bytes() for name in first}
        self.assertEqual(first, second)

        # A clean database must produce the same exports.
        for suffix in ("", "-wal", "-shm"):
            Path(str(self.db) + suffix).unlink(missing_ok=True)
        self.scan()
        third = {name: (self.out / name).read_bytes() for name in first}
        self.assertEqual(first, third)

        c = self.conn()
        counts = storage.summary_counts(c, include_removed=False)
        c.close()
        inventory = json.loads(first["inventory.json"])
        self.assertEqual(inventory["counts"]["total"], counts["total"])
        self.assertEqual(sum(inventory["counts"]["statuses"].values()), counts["total"])

    def test_inconsistent_state_detection(self) -> None:
        self.scan()
        c = self.conn()
        with c:
            c.execute(
                "UPDATE requirements SET status='completed_with_evidence', evidence='[]' "
                "WHERE id='A1'"
            )
        issues = storage.consistency_check(c)
        c.close()
        self.assertTrue(any(i["code"] == "completed_without_evidence" for i in issues))

    # -- CLI ---------------------------------------------------------------

    def test_every_cli_command(self) -> None:
        rc, _ = self.scan()
        self.assertEqual(rc, 0)
        base = ["--repo", str(self.root), "--todo", str(self.todo),
                "--db", str(self.db), "--out-dir", str(self.out)]
        commands = [
            ("scan",),
            ("status",),
            ("next",),
            ("remaining",),
            ("completed",),
            ("blocked",),
            ("unverified",),
            ("regressions",),
            ("inspect", "A1"),
            ("reconcile",),
            ("resume",),
            ("report",),
        ]
        for command in commands:
            rc, out = self.cli(*command, *base, "--json")
            self.assertEqual(rc, 0, command)
            self.assertTrue(out.strip(), command)
            json.loads(out)

        rc, out = self.cli("audit", "A1", "--status", "in_progress",
                           "--note", "test audit",
                           "--action", "test audit", "--result", "ok",
                           "--next-action", "continue", *base, "--json")
        self.assertEqual(rc, 0)
        payload = json.loads(out)
        self.assertEqual(payload["audited"][0]["requirement"], "A1")
        self.assertEqual(payload["audited"][0]["status"], "in_progress")

        rc, out = self.cli("next", "--defer", "A1", "--reason", "test deferral",
                           *base, "--json")
        self.assertEqual(rc, 0)
        self.assertTrue(any(d["reason"] == "manual" for d in json.loads(out)["deferrals"]))

    # -- real document -----------------------------------------------------

    def test_real_census_assertion(self) -> None:
        todo = REPO_ROOT / "TODO.md"
        if not todo.exists():
            self.skipTest("TODO.md not found")
        census = parser.parse_todo(todo)
        self.assertGreater(census.counts()["total"], 0)
        checkboxes = [i for i in census.items if i.kind == "checkbox"]
        self.assertEqual(len(checkboxes), census.checkbox_markers)
        self.assertTrue(all(i.checkbox in {" ", "x", "~", "!"} for i in checkboxes))
        self.assertEqual(len({i.id for i in census.items}), len(census.items))
        self.assertGreater(census.prose_blocks_total, 0)
        self.assertEqual(
            census.prose_unaccounted,
            census.prose_blocks_total - census.prose_captured,
        )
        self.assertGreater(census.prose_captured, 0)


if __name__ == "__main__":
    unittest.main()
