#!/usr/bin/env python3
"""Unit tests for tools/session_budget.py (stdlib only)."""

from __future__ import annotations

import contextlib
import io
import os
import sys
import tempfile
import unittest

TOOLS = os.path.dirname(os.path.abspath(__file__))
if TOOLS not in sys.path:
    sys.path.insert(0, TOOLS)

import session_budget as sb  # noqa: E402


class ParseTests(unittest.TestCase):
    def test_jsonl_records(self) -> None:
        text = "\n".join(
            [
                "# comment",
                "",
                '{"elapsed_s":1.25,"epoch_s":10,"group":100,"max_process_vmhwm_kb":5,"rc":0,"sampled_group_peak_rss_kb":6}',
                '{"elapsed_s":0.5,"epoch_s":11,"group":null,"max_process_vmhwm_kb":2,"rc":2,"sampled_group_peak_rss_kb":3}',
            ]
        )
        records = sb.parse_ledger_text(text)
        self.assertEqual(len(records), 2)
        self.assertEqual(records[0]["rc"], 0)
        self.assertEqual(records[1]["rc"], 2)
        self.assertEqual(
            sb.summarize(records),
            "kernel_sessions=2 elapsed_s=1.750 max_session_s=1.250 nonzero_rc=1",
        )

    def test_tsv_with_header(self) -> None:
        text = "elapsed_s\trc\tepoch_s\n0.125\t0\t1\n0.875\t3\t2\n"
        self.assertEqual(
            sb.summarize(sb.parse_ledger_text(text)),
            "kernel_sessions=2 elapsed_s=1.000 max_session_s=0.875 nonzero_rc=1",
        )

    def test_key_value_records(self) -> None:
        text = "elapsed_s=0.2 rc=0 group=7\nelapsed_s=0.8 rc=1 group=8\n"
        self.assertEqual(
            sb.summarize(sb.parse_ledger_text(text)),
            "kernel_sessions=2 elapsed_s=1.000 max_session_s=0.800 nonzero_rc=1",
        )

    def test_empty_ledger(self) -> None:
        self.assertEqual(
            sb.summarize(sb.parse_ledger_text("")),
            "kernel_sessions=0 elapsed_s=0.000 max_session_s=0.000 nonzero_rc=0",
        )

    def test_rounding_to_three_places(self) -> None:
        records = sb.parse_ledger_text(
            '{"elapsed_s":0.0004,"rc":0}\n{"elapsed_s":0.0004,"rc":0}\n'
        )
        self.assertIn("elapsed_s=0.001", sb.summarize(records))

    def test_malformed_json_rejected(self) -> None:
        with self.assertRaises(sb.LedgerError):
            sb.parse_ledger_text('{"elapsed_s":\n')

    def test_negative_elapsed_rejected(self) -> None:
        with self.assertRaises(sb.LedgerError):
            sb.parse_ledger_text('{"elapsed_s":-1,"rc":0}\n')

    def test_missing_elapsed_rejected(self) -> None:
        with self.assertRaises(sb.LedgerError):
            sb.parse_ledger_text('{"rc":0}\n')


class ReceiptTests(unittest.TestCase):
    LINE = "kernel_sessions=2 elapsed_s=1.500 max_session_s=1.000 nonzero_rc=1"

    def test_append_preserves_prose_and_is_idempotent(self) -> None:
        existing = "# Receipt\n\nExisting prose stays.\n"
        once = sb.updated_receipt_text(existing, self.LINE)
        self.assertTrue(once.startswith(existing))
        self.assertIn(sb.START_MARKER, once)
        self.assertIn(self.LINE, once)
        twice = sb.updated_receipt_text(once, self.LINE)
        self.assertEqual(once, twice)

    def test_update_only_between_markers(self) -> None:
        existing = (
            "# Title\n\nBefore.\n\n"
            f"{sb.START_MARKER}\nold line\n{sb.END_MARKER}\n\nAfter.\n"
        )
        updated = sb.updated_receipt_text(existing, self.LINE)
        self.assertIn("Before.", updated)
        self.assertIn("After.", updated)
        self.assertNotIn("old line", updated)
        self.assertEqual(updated.count(sb.START_MARKER), 1)

    def test_missing_end_marker_refused(self) -> None:
        with self.assertRaises(sb.ReceiptError):
            sb.updated_receipt_text(f"{sb.START_MARKER}\nline\n", self.LINE)

    def test_duplicate_markers_refused(self) -> None:
        block = sb._block(self.LINE)
        with self.assertRaises(sb.ReceiptError):
            sb.updated_receipt_text(block + block, self.LINE)

    def test_update_and_check_round_trip(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "receipt.md")
            with open(path, "w", encoding="utf-8") as handle:
                handle.write("# Receipt\n\nProse.\n")
            sb.update_receipt(path, self.LINE)
            ok, message = sb.check_receipt(path, self.LINE)
            self.assertTrue(ok, message)
            ok2, _ = sb.check_receipt(path, "kernel_sessions=999 elapsed_s=0.000 max_session_s=0.000 nonzero_rc=0")
            self.assertFalse(ok2)
            with open(path, "r", encoding="utf-8") as handle:
                self.assertEqual(handle.read(), sb.updated_receipt_text("# Receipt\n\nProse.\n", self.LINE))

    def test_cli_update_and_check(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            ledger = os.path.join(tmp, "ledger.jsonl")
            receipt = os.path.join(tmp, "receipt.md")
            with open(ledger, "w", encoding="utf-8") as handle:
                handle.write('{"elapsed_s":0.25,"rc":0}\n{"elapsed_s":0.75,"rc":2}\n')
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                rc = sb.main(["--ledger", ledger, "--receipt", receipt])
            self.assertEqual(rc, 0)
            self.assertEqual(
                out.getvalue().strip(),
                "kernel_sessions=2 elapsed_s=1.000 max_session_s=0.750 nonzero_rc=1",
            )
            with contextlib.redirect_stdout(io.StringIO()):
                rc = sb.main(["--ledger", ledger, "--receipt", receipt, "--check"])
            self.assertEqual(rc, 0)
            with open(ledger, "w", encoding="utf-8") as handle:
                handle.write('{"elapsed_s":0.5,"rc":0}\n')
            with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                rc = sb.main(["--ledger", ledger, "--receipt", receipt, "--check"])
            self.assertEqual(rc, 1)


if __name__ == "__main__":
    unittest.main()
