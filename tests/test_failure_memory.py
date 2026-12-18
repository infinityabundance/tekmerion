#!/usr/bin/env python3
"""Tests for tools/failure_memory.py (T11.116.9).

Standard library only.  No network, cargo, HOL or proof tree is read.
Run with:
    python3 -m unittest tests.test_failure_memory -v
"""

from __future__ import annotations

import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPO_ROOT / "tools"))
sys.path.insert(0, str(REPO_ROOT / "dev" / "failure_store"))

import failure_memory as fm  # noqa: E402
import store as failure_store  # noqa: E402

PROVENANCE_PATH = "dev/failure_store/README.md"
PROVENANCE_SHA = failure_store.sha256_file(REPO_ROOT / PROVENANCE_PATH)


def event_body(outcome: dict, *, attempt: str, obligation: str, context: str = "synthetic") -> dict:
    derived = failure_store.classify(outcome)
    return {
        "schema": failure_store.SCHEMA_EVENT,
        "record_class": "observation",
        "recorded_at": "2026-12-18",
        "attempt": attempt,
        "parent": None,
        "obligation": obligation,
        "context": context,
        "backend": "synthetic test backend",
        "before": {"state": "synthetic before state"},
        "outcome": outcome,
        "operation": {"name": "synthetic-op", "detail": "test"},
        "dependencies": [],
        "cost": {"wall_millis": None, "memory_bytes": None, "steps": None},
        "provenance": [{"role": "test", "path": PROVENANCE_PATH, "sha256": PROVENANCE_SHA}],
        "retention": {"tier": "structured", "artifact": None},
        "replay": {"status": "not-recorded", "reason": "synthetic test"},
        "observation": {"status": "synthetic"},
        "epistemic": {
            "category": derived["category"],
            "logical_invalidity": derived["logical_invalidity"],
            "note": "synthetic test observation; not a theorem or verdict",
        },
    }


def negative_body(event_id: str, *, statement: str, domain: str, kind: str = "semantic_gap") -> dict:
    return {
        "schema": failure_store.SCHEMA_NEGATIVE,
        "record_class": "negative-knowledge",
        "kind": kind,
        "statement": statement,
        "domain": domain,
        "authority": "empirical_strategy_failure",
        "evidence": [{"source": "test", "detail": "synthetic dead end"}],
        "attempts": 1,
        "events": [event_id],
        "scheduling_weight": 2,
    }


class FailureMemoryCommittedTest(unittest.TestCase):
    def test_committed_export_and_prompt_are_current_and_deterministic(self) -> None:
        export = fm.build_export(REPO_ROOT)
        again = fm.build_export(REPO_ROOT)
        self.assertEqual(fm.canonical_text_json(export), fm.canonical_text_json(again))
        self.assertEqual(export["schema"], fm.SCHEMA_EXPORT)
        self.assertTrue(export["store"]["verified"])
        self.assertGreaterEqual(export["counts"]["exported_known_dead_ends"], 3)
        self.assertGreaterEqual(export["counts"]["exported_failure_events"], 10)
        self.assertGreaterEqual(export["counts"]["failure_store_obstruction_classes"], 5)
        self.assertGreaterEqual(export["counts"]["linear_certificate_obstruction_classes"], 5)
        statements = [row["statement"] for row in export["known_dead_ends"]]
        self.assertIn(
            "a memory destination without a typed stored-limb address cannot be lifted into the carry recurrence",
            statements,
        )
        for row in export["known_dead_ends"]:
            self.assertEqual(row["authority"], "empirical_strategy_failure")
            self.assertFalse(row["may_exclude"])
            self.assertEqual(row["exclusion_authority"], "scheduling_weight_only")
        classes = {row["class"] for row in export["obstruction_classes"]["failure_store"]}
        self.assertIn("semantic_gap", classes)
        self.assertIn("mathematical_residual", classes)
        linear = export["obstruction_classes"]["linear_certificate"]
        self.assertTrue(linear["available"])
        self.assertIn("MissingMachineStateRelation", linear["variants"])
        self.assertIn("InsufficientCarryRepresentation", linear["variants"])
        self.assertEqual(len(export["filter"]["dropped_reasons"]), 0)
        prompt = export["prompt"]["text"]
        self.assertIn("Known dead ends", prompt)
        self.assertIn("a memory destination without a typed stored-limb address", prompt)
        self.assertIn("MissingMachineStateRelation", prompt)
        self.assertIn("may_exclude=false", prompt)

        # Committed export files must be byte-identical to a fresh build.
        committed = REPO_ROOT / "research" / "failure-memory"
        self.assertEqual((committed / "export.json").read_text(encoding="utf-8"), fm.canonical_text_json(export))
        self.assertEqual((committed / "prompt.txt").read_text(encoding="utf-8"), prompt)

    def test_check_command_and_query_filters(self) -> None:
        proc = subprocess.run(
            [sys.executable, str(REPO_ROOT / "tools" / "failure_memory.py"), "check"],
            cwd=str(REPO_ROOT),
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("check=ok", proc.stdout)

        export = fm.build_export(REPO_ROOT)
        result = fm.query_document(export, kind="semantic_gap")
        self.assertEqual(result["counts"]["known_dead_ends"], 2)
        self.assertEqual(result["counts"]["failure_events"], 1)
        self.assertTrue(all(row["kind"] == "semantic_gap" for row in result["known_dead_ends"]))
        by_domain = fm.query_document(export, domain="memory destination")
        self.assertEqual(by_domain["counts"]["known_dead_ends"], 1)
        self.assertIn("stored-limb address", by_domain["known_dead_ends"][0]["statement"])
        by_task = fm.query_document(export, task="cmadd")
        self.assertEqual(by_task["counts"]["known_dead_ends"], 2)

    def test_no_protected_or_prohibited_terms_in_committed_export(self) -> None:
        export = fm.build_export(REPO_ROOT)
        protected, _ = fm.load_protected_target_ids(REPO_ROOT)
        prohibited, _ = fm.load_prohibited_terms(REPO_ROOT)
        serialised = (
            fm.canonical_text_json(export) + export["prompt"]["text"]
        ).lower()
        for target in protected:
            self.assertNotIn(target.lower(), serialised)
        for term in prohibited:
            self.assertNotIn(term.lower(), serialised)


class FailureMemorySyntheticFilterTest(unittest.TestCase):
    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory(prefix="failure-memory-")
        self.root = Path(self._tmp.name)
        self.store = failure_store.FailureStore(self.root / "store", repo_root=REPO_ROOT)
        module = fm._load_store_module(REPO_ROOT)
        self.store = module.FailureStore(self.root / "store", repo_root=REPO_ROOT)
        self.module = module

    def tearDown(self) -> None:
        self._tmp.cleanup()

    def test_known_dead_end_surfaced_and_leaky_records_dropped(self) -> None:
        protected, _ = fm.load_protected_target_ids(REPO_ROOT)
        reserve_id = sorted(protected)[0]
        prohibited = "Mont_help"

        clean_event, _ = self.store.add_event(
            event_body(
                {"type": "residual", "residual": "clean residual"},
                attempt="x86.synthetic_clean.CLEAN_CORRECT/close",
                obligation="clean synthetic obligation",
                context="clean synthetic context",
            )
        )
        leaky_target_event, _ = self.store.add_event(
            event_body(
                {"type": "residual", "residual": "protected target residual"},
                attempt=f"{reserve_id}/close",
                obligation=f"target {reserve_id}",
                context="leaky by protected target",
            )
        )
        leaky_term_event, _ = self.store.add_event(
            event_body(
                {"type": "unsupported_semantics", "operation": "synthetic-op"},
                attempt="x86.synthetic_leak.LEAK_CORRECT/close",
                obligation="clean obligation",
                context=f"uses {prohibited} plugin",
            )
        )
        self.store.add_negative(
            negative_body(
                clean_event,
                statement="known clean dead end: do not require the impossible synthetic order",
                domain="synthetic clean domain",
                kind="semantic_gap",
            )
        )
        self.store.add_negative(
            negative_body(
                leaky_target_event,
                statement="this dead end names a protected target and must be dropped",
                domain=f"domain for {reserve_id}",
                kind="representation_mismatch",
            )
        )
        self.store.add_negative(
            negative_body(
                leaky_term_event,
                statement=f"this dead end mentions {prohibited} and must be dropped",
                domain="clean domain with prohibited term",
                kind="abstraction_gap",
            )
        )

        export = fm.build_export(REPO_ROOT, self.store.root)
        self.assertEqual(export["counts"]["exported_known_dead_ends"], 1)
        self.assertEqual(export["counts"]["exported_failure_events"], 1)
        self.assertEqual(export["counts"]["dropped_known_dead_ends"], 2)
        self.assertEqual(export["counts"]["dropped_events"], 2)
        self.assertEqual(export["counts"]["dropped_records"], 4)
        self.assertEqual(
            export["filter"]["dropped_reasons"],
            {"prohibited-term": 2, "protected-target-hint": 2},
        )
        dead_end = export["known_dead_ends"][0]
        self.assertIn("known clean dead end", dead_end["statement"])
        self.assertFalse(dead_end["may_exclude"])
        self.assertEqual(dead_end["exclusion_authority"], "scheduling_weight_only")
        self.assertEqual(export["failure_events"][0]["attempt"], "x86.synthetic_clean.CLEAN_CORRECT/close")

        serialised = fm.canonical_text_json(export) + export["prompt"]["text"]
        self.assertNotIn(reserve_id.lower(), serialised.lower())
        self.assertNotIn(prohibited.lower(), serialised.lower())
        self.assertNotIn("protected target and must be dropped", serialised)
        self.assertIn("known clean dead end", export["prompt"]["text"])

    def test_filter_public_query_does_not_leak_or_exclude(self) -> None:
        clean_event, _ = self.store.add_event(
            event_body(
                {"type": "unsupported_semantics", "operation": "synthetic-op"},
                attempt="x86.synthetic_clean.CLEAN_CORRECT/close",
                obligation="clean obligation",
                context="clean context",
            )
        )
        self.store.add_negative(
            negative_body(
                clean_event,
                statement="known dead end statement",
                domain="clean domain",
                kind="semantic_gap",
            )
        )
        export = fm.build_export(REPO_ROOT, self.store.root)
        result = fm.query_document(export, kind="semantic_gap")
        self.assertEqual(result["counts"]["known_dead_ends"], 1)
        self.assertEqual(result["counts"]["failure_events"], 1)
        for row in result["known_dead_ends"]:
            self.assertFalse(row["may_exclude"])
            self.assertEqual(row["exclusion_authority"], "scheduling_weight_only")
        prompt = fm.render_prompt(
            {
                "store": export["store"],
                "counts": export["counts"],
                "filter": export["filter"],
                "obstruction_classes": export["obstruction_classes"],
                "known_dead_ends": result["known_dead_ends"],
                "failure_events": result["failure_events"],
                "limits": export["limits"],
            }
        )
        self.assertIn("known dead end statement", prompt)

    def test_export_check_detects_tamper(self) -> None:
        clean_event, _ = self.store.add_event(
            event_body(
                {"type": "residual", "residual": "clean residual"},
                attempt="x86.synthetic_clean.CLEAN_CORRECT/close",
                obligation="clean obligation",
            )
        )
        self.store.add_negative(
            negative_body(
                clean_event,
                statement="known dead end statement",
                domain="clean domain",
            )
        )
        export = fm.build_export(REPO_ROOT, self.store.root)
        out = self.root / "out"
        out.mkdir()
        (out / "export.json").write_text(fm.canonical_text_json(export), encoding="utf-8")
        (out / "prompt.txt").write_text(export["prompt"]["text"], encoding="utf-8")
        rc = fm.main(
            ["--repo", str(REPO_ROOT), "--store-root", str(self.store.root),
             "check", "--dir", str(out)]
        )
        self.assertEqual(rc, 0)
        (out / "prompt.txt").write_text("tampered\n", encoding="utf-8")
        rc = fm.main(
            ["--repo", str(REPO_ROOT), "--store-root", str(self.store.root),
             "check", "--dir", str(out)]
        )
        self.assertEqual(rc, 1)


if __name__ == "__main__":
    unittest.main()
