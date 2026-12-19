#!/usr/bin/env python3
"""Tests for T11.118.6 spent/voided exclusion from v4 eligibility/selection."""

from __future__ import annotations

import hashlib
import json
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOOLS = ROOT / "tools"
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

import reserve_populations as rp  # noqa: E402

TASK = "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT"
ACTIVE = ROOT / "research/axis-a/sealed-reserve.json"
SPENT = ROOT / "research/axis-a/sealed-reserve-spent.json"
ARCHIVE_V4 = ROOT / "research/axis-a/sealed-reserve-v4.json"
ARCHIVE_V5 = ROOT / "research/axis-a/sealed-reserve-v5.json"
SPENT_ATTEMPT1 = (
    ROOT / "research/axis-a/sealed-reserve-spent-reserve3-attempt1.json"
)
SPENT_PRE_ATTEMPT2 = (
    ROOT / "research/axis-a/sealed-reserve-spent-pre-reserve3-attempt2.json"
)
ANCHORED_REPORT = (
    ROOT / "research/sealed/reserve-populations-v4-eligibility.json"
)
REPORT_V2 = (
    ROOT / "research/sealed/reserve-populations-v4-eligibility-v2.json"
)


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


class SpentLedgerSemanticsTests(unittest.TestCase):
    def test_live_ledger_excludes_target_and_retains_void_and_attempt_history(self) -> None:
        doc = json.loads(SPENT.read_text(encoding="utf-8"))
        analysis = rp.analyze_spent_ledger(doc)
        self.assertIn(TASK, analysis["current_spent_ids_sorted"])
        self.assertEqual(analysis["voided_but_restored_ids_sorted"], [])
        self.assertEqual(analysis["voided_ids_sorted"], [TASK])
        self.assertEqual(
            [(entry["attempt"], entry["status"]) for entry in analysis["attempt_history"]],
            [(1, "voided"), (2, "spent")],
        )
        # Attempt 1 was returned to the active reserve, but attempt 2 spent it.
        self.assertTrue(analysis["attempt_history"][0]["returned_to_active_reserve"])
        active = json.loads(ACTIVE.read_text(encoding="utf-8"))
        self.assertNotIn(TASK, active["tasks"])
        self.assertEqual(len(active["tasks"]), 32)

    def test_void_restored_snapshot_has_target_active_until_later_spend(self) -> None:
        restored_doc = json.loads(SPENT_PRE_ATTEMPT2.read_text(encoding="utf-8"))
        restored = rp.analyze_spent_ledger(restored_doc)
        self.assertNotIn(TASK, restored["current_spent_ids_sorted"])
        self.assertEqual(restored["voided_but_restored_ids_sorted"], [TASK])
        self.assertEqual(
            [entry["status"] for entry in restored["attempt_history"]], ["voided"]
        )
        v5 = json.loads(ARCHIVE_V5.read_text(encoding="utf-8"))
        self.assertEqual(len(v5["tasks"]), 33)
        self.assertIn(TASK, v5["tasks"])

        post_attempt1 = json.loads(SPENT_ATTEMPT1.read_text(encoding="utf-8"))
        spent1 = rp.analyze_spent_ledger(post_attempt1)
        self.assertIn(TASK, spent1["current_spent_ids_sorted"])
        self.assertEqual(spent1["voided_but_restored_ids_sorted"], [])
        self.assertEqual(spent1["attempt_history"], [])
        v4 = json.loads(ARCHIVE_V4.read_text(encoding="utf-8"))
        self.assertEqual(len(v4["tasks"]), 32)
        self.assertNotIn(TASK, v4["tasks"])

    def test_attempt_spent_target_is_current_spent_without_spent_map_entry(self) -> None:
        doc = {
            "spent": {},
            "attempts": [
                {"attempt": 1, "target": TASK, "status": "voided", "returned_to_active_reserve": True},
                {"attempt": 2, "target": TASK, "status": "spent"},
            ],
            "voids": [
                {"attempt": 1, "target": TASK, "status": "voided", "returned_to_active_reserve": True}
            ],
        }
        analysis = rp.analyze_spent_ledger(doc)
        self.assertEqual(analysis["current_spent_ids_sorted"], [TASK])
        self.assertEqual(analysis["voided_but_restored_ids_sorted"], [])


class RederiveEligibilityTests(unittest.TestCase):
    def test_live_rederivation_excludes_spent_target_and_reports_states(self) -> None:
        report = rp.rederive_v4_eligibility(ROOT)
        counts = report["counts"]
        self.assertEqual(report["schema"], "tekmerion.reserve-v4-rederivation/v2")
        self.assertEqual(counts["total"], 33)
        self.assertEqual(counts["v4_witness_eligible"], 5)
        self.assertEqual(counts["v4_eligible"], 4)
        self.assertEqual(counts["v4_ineligible"], 29)
        self.assertEqual(counts["eligible_in_active_reserve"], 4)
        self.assertEqual(counts["spent_excluded"], 1)
        self.assertEqual(counts["voided_but_restored"], 0)
        self.assertEqual(counts["currently_spent_total"], 8)
        self.assertEqual(counts["reserve_spent_this_operation"], 0)
        self.assertEqual(report["spent_excluded_ids_sorted"], [TASK])
        self.assertEqual(report["voided_but_restored_ids_sorted"], [])
        self.assertNotIn(TASK, report["v4_eligible_ids_sorted"])
        self.assertIn(TASK, report["v4_witness_eligible_ids_sorted"])
        self.assertNotIn(TASK, report["eligible_in_active_reserve_ids_sorted"])
        active = json.loads(ACTIVE.read_text(encoding="utf-8"))
        active_tasks = set(active["tasks"])
        for task in report["v4_eligible_ids_sorted"]:
            self.assertIn(task, active_tasks)
            self.assertNotIn(task, report["current_spent_ids_sorted"])
        rows = {row["task"]: row for row in report["rows"]}
        target = rows[TASK]
        self.assertTrue(target["v4_witness_eligible"])
        self.assertFalse(target["v4_eligible"])
        self.assertFalse(target["in_active_reserve"])
        self.assertTrue(target["currently_spent"])
        self.assertTrue(target["spent_excluded"])
        self.assertFalse(target["voided_but_restored"])
        self.assertEqual(target["eligibility_state"], "spent_excluded")
        self.assertEqual(report["sources"]["active_reserve"]["size"], 32)
        self.assertEqual(report["sources"]["spent"]["current_spent_count"], 8)
        self.assertEqual(report["sources"]["spent"]["attempt_count"], 2)

    def test_rederivation_is_deterministic_and_matches_committed_v2_report(self) -> None:
        first = rp.canonical_text(rp.rederive_v4_eligibility(ROOT))
        second = rp.canonical_text(rp.rederive_v4_eligibility(ROOT))
        self.assertEqual(first, second)
        self.assertTrue(REPORT_V2.is_file())
        self.assertEqual(REPORT_V2.read_text(encoding="utf-8"), first)
        # The old report is pinned by the anchored attempt-2 preregistration and
        # remains byte-identical.
        self.assertEqual(
            sha256_file(ANCHORED_REPORT),
            "e57c3c556cfc55846ff01d0f353abe0498b5f3211f746bdcb871fc15aefa19ed",
        )

    def test_historical_void_restored_snapshot_reports_restored_target(self) -> None:
        report = rp.rederive_v4_eligibility(
            ROOT,
            reserve_snapshot=ARCHIVE_V5,
            spent_snapshot=SPENT_PRE_ATTEMPT2,
        )
        counts = report["counts"]
        self.assertEqual(counts["total"], 33)
        self.assertEqual(counts["v4_witness_eligible"], 5)
        self.assertEqual(counts["v4_eligible"], 5)
        self.assertEqual(counts["eligible_in_active_reserve"], 5)
        self.assertEqual(counts["spent_excluded"], 0)
        self.assertEqual(counts["voided_but_restored"], 1)
        self.assertEqual(counts["currently_spent_total"], 7)
        self.assertEqual(report["voided_but_restored_ids_sorted"], [TASK])
        self.assertEqual(report["spent_excluded_ids_sorted"], [])
        self.assertIn(TASK, report["eligible_in_active_reserve_ids_sorted"])
        rows = {row["task"]: row for row in report["rows"]}
        target = rows[TASK]
        self.assertTrue(target["v4_eligible"])
        self.assertTrue(target["in_active_reserve"])
        self.assertFalse(target["currently_spent"])
        self.assertTrue(target["voided_but_restored"])
        self.assertEqual(target["eligibility_state"], "voided_but_restored")
        self.assertEqual(
            [(entry["attempt"], entry["status"]) for entry in report["attempt_history"]],
            [(1, "voided")],
        )

    def test_historical_post_attempt1_snapshot_excludes_spent_target(self) -> None:
        report = rp.rederive_v4_eligibility(
            ROOT,
            reserve_snapshot=ARCHIVE_V4,
            spent_snapshot=SPENT_ATTEMPT1,
        )
        counts = report["counts"]
        self.assertEqual(counts["total"], 33)
        self.assertEqual(counts["v4_witness_eligible"], 5)
        self.assertEqual(counts["v4_eligible"], 4)
        self.assertEqual(counts["spent_excluded"], 1)
        self.assertEqual(counts["voided_but_restored"], 0)
        self.assertEqual(report["spent_excluded_ids_sorted"], [TASK])
        rows = {row["task"]: row for row in report["rows"]}
        self.assertEqual(rows[TASK]["eligibility_state"], "spent_excluded")
        self.assertEqual(report["sources"]["active_reserve"]["size"], 32)

    def test_selection_never_selects_spent_id_from_historical_v3_registry(self) -> None:
        v3_path = ROOT / "research/sealed/reserve-populations-v3.json"
        selected = rp.select_population("A", root=ROOT, registry_path=v3_path)
        self.assertNotIn(TASK, selected["eligible_ids_sorted"])
        self.assertNotIn(TASK, selected["selected_task_ids"])
        self.assertEqual(selected["spent_excluded_ids_sorted"], [TASK])
        self.assertFalse(selected["spent"])


if __name__ == "__main__":
    unittest.main()
