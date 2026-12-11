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
import review  # noqa: E402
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
        # A pointer is supporting evidence, not acceptance verification.
        self.assertEqual(self.item(c, "A2")["status"], "historically_complete_unverified")
        self.assertTrue(self.item(c, "A2")["historical_marked_complete"])
        self.assertTrue(self.item(c, "A2")["evidence_located"])
        self.assertFalse(self.item(c, "A2")["acceptance_verified"])
        self.assertFalse(self.item(c, "A2")["audited"])
        self.assertEqual(self.item(c, "A6")["status"], "historically_complete_unverified")
        self.assertFalse(self.item(c, "A6")["evidence_located"])
        self.assertFalse(self.item(c, "A6")["audited"])
        self.assertEqual(self.item(c, "A1")["status"], "open")
        self.assertEqual(self.item(c, "A4")["status"], "in_progress")
        self.assertEqual(self.item(c, "A3")["status"], "blocked")
        historical = storage.historical_counts(c)
        self.assertEqual(historical["total_x"], 2)
        self.assertEqual(historical["HISTORICALLY_MARKED_COMPLETE"], 2)
        self.assertEqual(historical["SUPPORTING_EVIDENCE_LOCATED"], 1)
        self.assertEqual(historical["ACCEPTANCE_CRITERIA_VERIFIED"], 0)
        self.assertEqual(historical["unverified"], 2)
        self.assertEqual(storage.summary_counts(c, False)["statuses"]["completed_with_evidence"], 0)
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
        self.assertEqual(self.item(c, "A2")["status"], "historically_complete_unverified")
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
        # A changed criterion invalidates any verification.  An unverified
        # historical item stays in the frontier rather than being marked stale.
        self.assertEqual(self.item(c, "A2")["status"], "historically_complete_unverified")
        self.assertFalse(self.item(c, "A2")["acceptance_verified"])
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
        self.assertTrue(any(i["code"] == "completed_without_acceptance_verification"
                            for i in issues))

    def test_acceptance_verification_promotes_only_after_check(self) -> None:
        self.scan()
        base = ["--repo", str(self.root), "--todo", str(self.todo),
                "--db", str(self.db), "--out-dir", str(self.out)]
        rc, _ = self.cli("audit", "A2", "--status", "completed_with_evidence",
                         "--note", "acceptance checked", *base)
        self.assertEqual(rc, 2)  # verification flag is mandatory
        rc, out = self.cli("audit", "A2", "--status", "completed_with_evidence",
                           "--acceptance-verified", "--note", "acceptance checked",
                           *base, "--json")
        self.assertEqual(rc, 0)
        self.assertTrue(json.loads(out)["changed"])
        c = self.conn()
        item = self.item(c, "A2")
        self.assertEqual(item["status"], "completed_with_evidence")
        self.assertTrue(item["acceptance_verified"])
        self.assertTrue(item["audited"])
        historical = storage.historical_counts(c)
        self.assertEqual(historical["ACCEPTANCE_CRITERIA_VERIFIED"], 1)
        self.assertEqual(historical["unverified"], 1)
        self.assertEqual(storage.summary_counts(c, False)["statuses"]["completed_with_evidence"], 1)
        c.close()

        rc, out = self.cli("status", *base, "--json")
        self.assertEqual(rc, 0)
        payload = json.loads(out)
        self.assertEqual(payload["historical_evidence"]["HISTORICALLY_MARKED_COMPLETE"], 2)
        self.assertEqual(payload["historical_evidence"]["SUPPORTING_EVIDENCE_LOCATED"], 1)
        self.assertEqual(payload["historical_evidence"]["ACCEPTANCE_CRITERIA_VERIFIED"], 1)

    def test_next_and_remaining_include_historically_unverified(self) -> None:
        only_x = self.root / "TODO-x.md"
        only_x.write_text(
            "# Only a historical tick\n\n"
            "- [x] **ZX1. Marked done in an old pass.**\n"
            "  *Acceptance:* nobody checked this yet.\n", encoding="utf-8")
        base = ["--repo", str(self.root), "--todo", str(only_x),
                "--db", str(self.root / "x.sqlite3"), "--out-dir", str(self.root / "xout")]
        rc, _ = self.cli("scan", *base)
        self.assertEqual(rc, 0)
        rc, out = self.cli("next", *base, "--json")
        self.assertEqual(rc, 0)
        payload = json.loads(out)
        self.assertIsNotNone(payload["execution_cursor"])
        self.assertEqual(payload["execution_cursor"]["id"], "ZX1")
        self.assertEqual(payload["execution_cursor"]["status"],
                         "historically_complete_unverified")
        rc, out = self.cli("remaining", *base, "--json")
        self.assertEqual(rc, 0)
        ids = [i["id"] for i in json.loads(out)["items"]]
        self.assertIn("ZX1", ids)

    def test_restore_rebuilds_identical_state(self) -> None:
        self.scan()
        base = ["--repo", str(self.root), "--todo", str(self.todo),
                "--db", str(self.db), "--out-dir", str(self.out)]
        rc, before = self.cli("status", *base, "--json")
        self.assertEqual(rc, 0)
        for suffix in ("", "-wal", "-shm"):
            Path(str(self.db) + suffix).unlink(missing_ok=True)
        rc, out = self.cli("restore", *base, "--json")
        self.assertEqual(rc, 0, out)
        payload = json.loads(out)
        self.assertTrue(payload["verified"])
        self.assertEqual(payload["mismatches"], [])
        rc, after = self.cli("status", *base, "--json")
        self.assertEqual(rc, 0)
        self.assertEqual(json.loads(before), json.loads(after))

    def test_prose_review_accounts_for_every_block(self) -> None:
        self.scan()
        census = parser.parse_todo(self.todo)
        c = self.conn()
        rows = storage.prose_review_list(c)
        self.assertEqual(len(rows), census.prose_blocks_total)
        self.assertTrue(all(row["reviewed"] for row in rows))
        self.assertTrue(all(row["classification"] in storage.PROSE_CLASSES for row in rows))
        self.assertTrue(all(row["rationale"] for row in rows))
        counts = storage.prose_review_counts(c)
        self.assertEqual(counts["unaccounted"], 0)
        self.assertEqual(counts["total"], census.prose_blocks_total)
        c.close()
        rc, out = self.cli("status", "--repo", str(self.root), "--todo", str(self.todo),
                           "--db", str(self.db), "--out-dir", str(self.out), "--json")
        self.assertEqual(rc, 0)
        self.assertEqual(json.loads(out)["prose"]["unaccounted"], 0)
        self.assertTrue((self.out / "prose-review.md").exists())

    def test_migration_preserves_audit_records(self) -> None:
        self.scan()
        c = self.conn()
        with c:
            c.execute("UPDATE requirements SET audited=1, audit_note='kept', "
                      "status='standing', disposition='standing', status_locked=1 "
                      "WHERE id='A6'")
            storage.audit_add(c, "A6", "historically_complete_unverified", "standing",
                              "kept", "test")
        # Simulate a v1 database: remove the v2 evidence-state columns and the
        # version marker, then run init_schema again.
        for column in ("historical_marked_complete", "evidence_located",
                       "acceptance_verified", "verification_note"):
            c.execute(f"ALTER TABLE requirements DROP COLUMN {column}")
        c.execute("DELETE FROM meta WHERE key='schema_version'")
        c.commit()
        storage.init_schema(c)
        self.assertEqual(storage.get_meta(c, "schema_version"), "2")
        migrated = storage.get_requirement(c, "A6")
        self.assertTrue(migrated["audited"])
        self.assertEqual(migrated["audit_note"], "kept")
        self.assertEqual(migrated["status"], "standing")
        self.assertEqual(c.execute("SELECT COUNT(*) FROM audit_log").fetchone()[0], 1)
        c.close()

    def test_real_duplicate_decisions_cover_every_duplicate(self) -> None:
        todo = REPO_ROOT / "TODO.md"
        if not todo.exists():
            self.skipTest("TODO.md not found")
        census = parser.parse_todo(todo)
        decisions = review.load_duplicate_decisions()
        entries = decisions.get("entries", {})
        self.assertEqual(len(census.duplicates), len(entries))
        for duplicate in census.duplicates:
            self.assertIn(duplicate["id"], entries, duplicate["id"])
            entry = entries[duplicate["id"]]
            self.assertTrue(entry.get("rationale"), duplicate["id"])
            self.assertIn(entry.get("verdict"), ("duplicate", "distinct"))
            if entry["verdict"] == "distinct":
                self.assertTrue(entry.get("derived_id"))
        reviews, _renames = review.apply_duplicate_decisions(census.items, decisions)
        self.assertEqual(len(reviews), len(census.duplicates))
        self.assertTrue(all(r["reviewed"] for r in reviews))
        remaining = {i.id for i in census.items if i.duplicate_of}
        collapsed = {r["final_id"] for r in reviews if r["verdict"] == "duplicate"}
        self.assertEqual(remaining, collapsed)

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
