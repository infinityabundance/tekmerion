#!/usr/bin/env python3
"""Tests for the XCII.557 pooled reordering analysis (T11.95.8 + T11.95.9).

Run with:

    python3 research/experiments/xcii557/test_pooled_analysis.py

The tests are offline: they read the recorded manifests and object files and
never invoke HOL, the emitter, or a proof.  They assert determinism, that the
counts reconcile with the manifests, and that dropping a row is a hard failure
rather than a quieter denominator.
"""

from __future__ import annotations

import json
import sys
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import pool  # noqa: E402


def _frozen_rows(spec: dict) -> list[dict]:
    manifest = json.loads(spec["manifest"].read_text())
    rows = [
        r for r in manifest["variants"] if r["operator"] == "schedule_reordering"
    ]
    if spec["pre_drift_only"]:
        rows = [r for r in rows if r.get("phase") == "pre-drift"]
    return rows


def _manifest_counts(spec: dict) -> dict:
    manifest = json.loads(spec["manifest"].read_text())
    if spec["pre_drift_only"] and "pre_drift_counts" in manifest:
        block = manifest["pre_drift_counts"]["schedule_reordering"]
    else:
        block = manifest["counts"]["schedule_reordering"]
    return {
        "total": block["total"],
        "checked": block["checked"],
        "failed": block.get("failed", block.get("refused")),
    }


class PooledAnalysisTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.doc = pool.build_document()

    def test_report_is_deterministic(self) -> None:
        first = pool.build_document()
        second = pool.build_document()
        self.assertEqual(
            json.dumps(first, sort_keys=True, indent=2),
            json.dumps(second, sort_keys=True, indent=2),
        )
        self.assertEqual(pool.render_markdown(first), pool.render_markdown(second))
        self.assertEqual(pool.render_markdown(first), pool.render_markdown(self.doc))

    def test_committed_artifacts_are_current(self) -> None:
        fresh = pool.build_document()
        self.assertEqual(
            pool.OUT_JSON.read_text(),
            json.dumps(fresh, indent=2, sort_keys=True) + "\n",
        )
        self.assertEqual(pool.OUT_MD.read_text(), pool.render_markdown(fresh))

    def test_no_row_dropped(self) -> None:
        expected = set()
        for spec in pool.SEED_SPECS:
            for row in _frozen_rows(spec):
                expected.add((spec["seed"], row["index"]))
        got = {(o["seed"], o["row_index"]) for o in self.doc["objects"]}
        self.assertEqual(
            got,
            expected,
            "the report must cover exactly the frozen schedule_reordering rows",
        )

    def test_dropped_row_fails_reconciliation(self) -> None:
        records, expectations = pool.load_population()
        self.assertGreater(len(records), 0)
        dropped = records[:-1]
        with self.assertRaises(AssertionError):
            pool.reconcile(dropped, expectations)
        # Dropping the last row of one seed must also fail, not just the tail.
        seed = records[0]["seed"]
        without_one = [r for r in records if not (r["seed"] == seed and r["row_index"] == records[0]["row_index"])]
        with self.assertRaises(AssertionError):
            pool.reconcile(without_one, expectations)

    def test_counts_reconcile_with_manifests(self) -> None:
        for spec in pool.SEED_SPECS:
            seed = spec["seed"]
            rows = _frozen_rows(spec)
            expected = _manifest_counts(spec)
            self.assertEqual(len(rows), expected["total"])
            checked = sum(r["kernel_status"] == "checked" for r in rows)
            failed = sum(r["kernel_status"] == "tactic-failed" for r in rows)
            self.assertEqual(checked, expected["checked"])
            self.assertEqual(failed, expected["failed"])
            self.assertEqual(
                self.doc["reconciled"][str(seed)],
                {"rows": len(rows), "checked": checked, "failed": failed},
            )
            block = self.doc["rates"]["by_seed"][str(seed)]
            self.assertEqual((block["checked"], block["failed"]), (checked, failed))

    def test_unique_object_counts(self) -> None:
        dedup = self.doc["dedup"]
        objects = self.doc["objects"]
        self.assertEqual(dedup["rows"], sum(v["rows"] for v in dedup["per_seed"].values()))
        self.assertEqual(
            dedup["unique_objects"],
            sum(v["unique_objects"] for v in dedup["per_seed"].values()),
        )
        self.assertEqual(len(objects), dedup["unique_objects"])
        self.assertEqual(len({o["object_sha256"] for o in objects}), len(objects))
        self.assertEqual(dedup["duplicates_removed"], dedup["rows"] - dedup["unique_objects"])
        self.assertEqual(len(dedup["status_conflicts"]), 0)

    def test_tag_vocabulary(self) -> None:
        for obj in self.doc["objects"]:
            self.assertIn(obj["tag"], pool.TAGS)

    def test_tag_tables_reconcile_with_objects(self) -> None:
        objects = self.doc["objects"]
        total = len(objects)
        pooled = self.doc["tags"]["pooled"]
        self.assertEqual(sum(pooled[t]["total"] for t in pool.TAGS), total)
        self.assertEqual(
            sum(pooled[t]["checked"] for t in pool.TAGS),
            sum(o["kernel_status"] == "checked" for o in objects),
        )
        self.assertEqual(
            sum(pooled[t]["failed"] for t in pool.TAGS),
            sum(o["kernel_status"] == "tactic-failed" for o in objects),
        )
        for tag in pool.TAGS:
            self.assertEqual(
                pooled[tag]["total"],
                sum(o["tag"] == tag for o in objects),
                f"tag {tag} does not reconcile with the object list",
            )

    def test_tag_tables_sum_by_seed(self) -> None:
        for seed, table in self.doc["tags"]["by_seed"].items():
            n = sum(1 for o in self.doc["objects"] if str(o["seed"]) == seed)
            self.assertEqual(sum(table[t]["total"] for t in pool.TAGS), n)
            self.assertEqual(
                table["exit-unchanged"]["total"] + table["mixed"]["total"]
                + table["moved-into-exit"]["total"] + table["moved-out-of-exit"]["total"]
                + table["within-exit"]["total"] + table["undecodable"]["total"],
                n,
            )

    def test_pooled_rate_reconciles_with_engine_pools(self) -> None:
        pooled = self.doc["rates"]["all_seeds_pooled"]
        engines = self.doc["rates"]["by_engine"]
        self.assertEqual(sum(e["checked"] for e in engines.values()), pooled["checked"])
        self.assertEqual(sum(e["failed"] for e in engines.values()), pooled["failed"])
        self.assertEqual(sum(e["total"] for e in engines.values()), pooled["total"])
        self.assertEqual(len(engines), 4)

    def test_wilson_interval_contains_rate(self) -> None:
        for block in [self.doc["rates"]["all_seeds_pooled"], *self.doc["rates"]["by_engine"].values()]:
            lo, hi = block["wilson95"]
            self.assertLessEqual(lo, block["rate"])
            self.assertGreaterEqual(hi, block["rate"])
            self.assertGreaterEqual(lo, 0.0)
            self.assertLessEqual(hi, 1.0)

    def test_undecodable_variants_are_retained(self) -> None:
        objects = self.doc["objects"]
        undecodable = [o for o in objects if o["tag"] == "undecodable"]
        # Every object, decodable or not, is in the object list and in a tag bucket.
        self.assertEqual(len(objects), self.doc["dedup"]["unique_objects"])
        self.assertEqual(
            self.doc["tags"]["pooled"]["undecodable"]["total"], len(undecodable)
        )
        for o in undecodable:
            self.assertTrue(o["decode_error"])

    def test_exit_boundary_is_decoded(self) -> None:
        boundary = self.doc["exit_boundary"]
        window = boundary["decoded_window"]
        self.assertGreaterEqual(len(window), 2)
        self.assertTrue(window[0]["text"].split()[0].startswith(("cmp", "test")))
        self.assertEqual(window[-1]["text"], "ret")
        self.assertEqual(window[0]["addr"], boundary["test_instruction_address"])
        self.assertIn("Lbignum_madd_outerloop", boundary["principal_loop_back_edge"])

    def test_prediction_is_present_and_computed(self) -> None:
        p = self.doc["prediction"]
        self.assertEqual(sum(p["failures_by_tag"].values()), p["total_failures"])
        self.assertIn(p["dominant_failure_tag"], pool.TAGS)
        self.assertTrue(p["concentration_statement"])
        self.assertTrue(p["explanation_statement"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
