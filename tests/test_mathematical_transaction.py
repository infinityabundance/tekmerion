#!/usr/bin/env python3
"""Focused tests for tools/mathematical_transaction.py (T11.126.4).

Run with:
    python3 -m unittest tests.test_mathematical_transaction -v

Standard library only; no network, HOL Light, cargo, answer text or protected
proof path is read.  These tests exercise:
  * persistent DAG structural sharing and weak interning (no forced GC);
  * rollback/failure isolation and explicit scope lifetime;
  * snapshot isolation, restore verification and tamper refusal;
  * compact admissible obstruction records and bounded ledger;
  * bounded caches and weak interning under repeated attempts;
  * resource-aware admission and host-memory policy refusal;
  * verified-commit acceptance and rejection;
  * the prototype benchmark invariants;
  * ingestion of the real T11.126.6 failed-construction report;
  * the OCaml source-level retaining-reference cleanup.
"""

from __future__ import annotations

import gc
import importlib.util
import json
import sys
import unittest
import weakref
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TOOL = ROOT / "tools" / "mathematical_transaction.py"
BRIDGE_FWD = ROOT / "tools" / "bridge_fwd_mont.ml"
CAP_SH = ROOT / "tools" / "cap.sh"
FAILURE_STORE = ROOT / "dev" / "failure_store" / "store.py"
REPORT = (
    ROOT / "research" / "receipts" / "t11_126_6-measurements"
    / "failed_construction_benchmark.json"
)


def load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(mod)
    return mod


MT = load_module("mathematical_transaction", TOOL)


def valid_verifier(engine):
    return lambda node: MT.VerificationWitness(
        "test-kernel-check",
        MT.sha256_text("proof:" + node.id),
        engine.fingerprint,
    )


class MathematicalTransactionTests(unittest.TestCase):
    def test_persistent_dag_structural_sharing_and_weak_interning(self):
        interner = MT.WeakInterner()
        leaf, created = interner.intern("leaf", "x", ())
        self.assertTrue(created)
        unary_a, created_a = interner.intern("unary", "u", (leaf,))
        unary_b, created_b = interner.intern("unary", "u", (leaf,))
        self.assertTrue(created_a)
        self.assertFalse(created_b)
        self.assertIs(unary_a, unary_b)
        self.assertEqual(interner.hits, 1)
        self.assertEqual(interner.total_created, 2)
        # Structural sharing: both roots reference the same child object.
        self.assertIs(unary_a.children[0], leaf)
        ref_a = weakref.ref(unary_a)
        ref_leaf = weakref.ref(leaf)
        self.assertEqual(interner.live_count(), 2)
        del unary_a, unary_b
        self.assertIsNone(ref_a())
        self.assertEqual(interner.live_count(), 1)  # leaf still rooted locally
        del leaf
        self.assertIsNone(ref_leaf())
        self.assertEqual(interner.live_count(), 0)

    def test_failure_isolation_and_explicit_lifetime(self):
        engine = MT.TransactionEngine(fingerprint="test-kernel")
        base_tx = engine.begin(estimate_bytes=0)
        base = base_tx.node("base", "root", ())
        base_tx.write("base", base)
        base_tx.commit_verified("base", valid_verifier(engine))
        base_tx.finish()
        baseline_live = engine.interner.live_count()
        baseline_digest = engine.committed.digest

        tx = engine.begin(estimate_bytes=0)
        chain = tx.node("attempt", "leaf", (base,))
        for index in range(5):
            chain = tx.node("unary", f"u{index}", (chain,))
        tx.write("attempt", chain)
        self.assertIsNotNone(tx.get("attempt"))
        record = tx.rollback(
            "FWD_CERT_NOMATCH",
            detail="failed attempt",
            residual="uniform-residual",
        )
        del chain
        self.assertTrue(record.verify()[0])
        self.assertEqual(record.statistics["discarded_nodes"], 6)
        self.assertGreater(record.statistics["discarded_bytes"], 0)
        self.assertEqual(engine.committed.digest, baseline_digest)
        self.assertEqual(engine.interner.live_count(), baseline_live)
        self.assertEqual(tx.state, "rolled_back")
        self.assertTrue(tx.scope.closed)
        self.assertEqual(tx.scope.held_count(), 0)
        with self.assertRaises(MT.TransactionInvariantError):
            tx.read("base")
        with self.assertRaises(MT.TransactionInvariantError):
            tx.rollback("AGAIN")
        self.assertEqual(len(engine.obstructions), 1)
        self.assertEqual(engine.scheduler.used_bytes, 0)

    def test_snapshot_isolation_structural_sharing_and_restore(self):
        engine = MT.TransactionEngine(fingerprint="test-kernel")
        base_tx = engine.begin(estimate_bytes=0)
        node = base_tx.node("leaf", "base", ())
        for index in range(8):
            node = base_tx.node("unary", f"b{index}", (node,))
        base_tx.write("base", node)
        base_tx.commit_verified("base", valid_verifier(engine))
        base_tx.finish()
        snap0 = engine.snapshot()
        root0 = snap0.reachable()

        tx1 = engine.begin(estimate_bytes=0)
        tx2 = engine.begin(estimate_bytes=0)
        tx1.write_expr("a", "expr", "tx1", (node,))
        tx2.write_expr("b", "expr", "tx2", (node,))
        # Snapshot isolation: neither transaction sees the other's writes.
        self.assertIsNotNone(tx1.get("a"))
        self.assertIsNone(tx1.get("b"))
        self.assertIsNotNone(tx2.get("b"))
        self.assertIsNone(tx2.get("a"))
        snap1 = tx1.snapshot()
        snap1_nodes = snap1.reachable()
        self.assertEqual(set(root0) - set(snap1_nodes), set())
        self.assertEqual(len(snap1_nodes), len(root0) + 1)
        tx1.rollback("ISOLATED_FAILURE")
        # Immutable tx1 snapshot and tx2's read snapshot survive rollback.
        self.assertEqual(len(snap1.reachable()), len(root0) + 1)
        self.assertIsNotNone(tx2.get("b"))
        self.assertIs(tx2.get("base"), node)
        self.assertEqual(engine.committed.digest, snap0.digest)
        tx2.rollback("ISOLATED_FAILURE")

        # Restore path: mutate committed, restore snapshot, verify.
        tx3 = engine.begin(estimate_bytes=0)
        tx3.write_expr("extra", "expr", "extra", (node,))
        tx3.commit_verified("extra", valid_verifier(engine))
        tx3.finish()
        self.assertNotEqual(engine.committed.digest, snap0.digest)
        restored = engine.restore(snap0)
        self.assertEqual(restored.digest, snap0.digest)
        self.assertEqual(engine.committed.digest, snap0.digest)
        self.assertEqual(engine.restore_count, 1)
        self.assertGreater(engine.committed.generation, snap0.generation)
        # Snapshot tamper and fingerprint mismatch fail closed.
        tampered = engine.snapshot()
        tampered.digest = "0" * 64
        with self.assertRaises(MT.RestoreRefused):
            engine.restore(tampered)
        wrong_fp = MT.StateSnapshot(snap0.root, "other-kernel", 0, "wrong")
        with self.assertRaises(MT.RestoreRefused):
            engine.restore(wrong_fp)

    def test_compact_obstruction_bounded_and_admissible(self):
        engine = MT.TransactionEngine(fingerprint="test-kernel")
        tx = engine.begin(estimate_bytes=0)
        huge = "x" * 200_000
        record = tx.rollback(
            "FWD_" + "C" * 500,
            detail=huge,
            residual=huge,
            extra_statistics={
                "probe_nodes": 123456789,
                "probe_bytes": 987654321,
            },
        )
        self.assertLessEqual(record.byte_size, MT.MAX_OBSTRUCTION_BYTES)
        self.assertLessEqual(len(record.text.encode("utf-8")), MT.MAX_OBSTRUCTION_BYTES)
        self.assertTrue(record.verify()[0])
        body = record.to_dict()
        self.assertIs(body["may_exclude"], False)
        self.assertEqual(body["authority"], "empirical_strategy_failure")
        self.assertEqual(body["exclusion_authority"], "scheduling_weight_only")
        self.assertIs(body["logical_invalidity"], False)
        self.assertEqual(body["kind"], "mathematical_residual")
        self.assertEqual(body["epistemic_category"], "typed-residual")
        self.assertNotIn(huge, record.text)
        # Persisted obstruction is consistent with the existing failure store's
        # typed classification (empirical residual is never a refutation).
        if FAILURE_STORE.is_file():
            store = load_module("failure_store_for_tx_test", FAILURE_STORE)
            derived = store.classify({"type": "residual"})
            self.assertEqual(derived["kind"], body["kind"])
            self.assertEqual(derived["category"], body["epistemic_category"])
            self.assertEqual(derived["logical_invalidity"], body["logical_invalidity"])
            self.assertFalse(derived["can_exclude"])

        # Bounded ledger: unique records are evicted, repeated evidence dedupes.
        ledger = MT.ObstructionLedger(max_records=8)
        records = []
        for index in range(100):
            t = engine.begin(estimate_bytes=0)
            records.append(
                t.rollback("UNIQUE_OBSTRUCTION", residual=f"r-{index}")
            )
        for record in records:
            ledger.add(record)
        self.assertLessEqual(len(ledger), 8)
        self.assertLessEqual(ledger.bytes, 8 * MT.MAX_OBSTRUCTION_BYTES)
        self.assertEqual(ledger.evicted, 92)
        dedup = MT.ObstructionLedger(max_records=8)
        first = records[0]
        for _ in range(50):
            dedup.add(first)
        self.assertEqual(len(dedup), 1)
        self.assertEqual(dedup.bytes, first.byte_size)
        self.assertEqual(dedup.occurrences(first.obstruction_id), 50)
        self.assertEqual(dedup.total_added, 50)
        # Invalid/oversized obstruction inputs fail closed.
        t = engine.begin(estimate_bytes=0)
        with self.assertRaises(MT.TransactionInvariantError):
            t.rollback("X", extra_statistics={"bad-key": 1})
        with self.assertRaises(MT.ObstructionBoundError):
            t.rollback(
                "X",
                extra_statistics={f"k{i}": i for i in range(MT.MAX_OBSTRUCTION_STATS + 1)},
            )
        # Rollback failed before changing state, so the transaction is active.
        t.rollback("X")

    def test_bounded_cache_and_weak_interning_under_repeated_attempts(self):
        interner = MT.WeakInterner()
        cache = MT.BoundedCache(max_entries=16, max_bytes=4096)
        engine = MT.TransactionEngine(
            fingerprint="test-kernel",
            interner=interner,
            cache_entries=16,
            cache_bytes=4096,
        )
        for attempt in range(300):
            tx = engine.begin(estimate_bytes=0)
            node = tx.node("attempt", f"a{attempt}", ())
            self.assertTrue(cache.put(f"k{attempt}", node))
            tx.write("attempt", node)
            tx.rollback("FAILED_ATTEMPT")
            del node, tx
        self.assertLessEqual(len(cache), 16)
        self.assertLessEqual(cache.bytes(), 4096)
        self.assertGreater(cache.evictions, 0)
        self.assertLessEqual(interner.live_count(), 16 + 1)  # cache + base none
        self.assertFalse(cache.put("oversize", object(), 8192))
        self.assertEqual(cache.too_large, 1)
        cache.clear()
        self.assertEqual(interner.live_count(), 0)
        self.assertEqual(len(engine.obstructions), 1)
        self.assertEqual(engine.obstructions.total_added, 300)

    def test_resource_admission_and_host_policy(self):
        scheduler = MT.ResourceScheduler(budget_bytes=1000)
        engine = MT.TransactionEngine(
            fingerprint="test-kernel", scheduler=scheduler
        )
        tx1 = engine.begin(estimate_bytes=600)
        self.assertEqual(scheduler.used_bytes, 600)
        with self.assertRaises(MT.AdmissionRefused):
            engine.begin(estimate_bytes=500)
        self.assertEqual(scheduler.refusals, 1)
        self.assertEqual(engine.active_count(), 1)
        tx1.rollback("BUDGET_TEST")
        self.assertEqual(scheduler.used_bytes, 0)
        tx2 = engine.begin(estimate_bytes=900)
        self.assertEqual(scheduler.peak_bytes, 900)
        tx2.finish()
        with self.assertRaises(MT.TransactionInvariantError):
            scheduler.release("missing")
        with self.assertRaises(MT.TransactionInvariantError):
            scheduler.reserve("x", -1)
        with self.assertRaises(MT.AdmissionRefused):
            scheduler.reserve("x", 1001)
        with self.assertRaises(MT.TransactionInvariantError):
            MT.ResourceScheduler(0)

        cap = 4 << 30
        allow = MT.HostMemoryGate.evaluate(cap, 3 * cap, policy="legacy_3x")
        refuse = MT.HostMemoryGate.evaluate(cap, 3 * cap - 1, policy="legacy_3x")
        self.assertEqual(allow["verdict"], "allow")
        self.assertEqual(refuse["verdict"], "refuse")
        reserve_allow = MT.HostMemoryGate.evaluate(
            cap, cap + MT.DEFAULT_RESERVE_BYTES, policy="reserve"
        )
        reserve_refuse = MT.HostMemoryGate.evaluate(
            cap, cap + MT.DEFAULT_RESERVE_BYTES - 1, policy="reserve"
        )
        self.assertEqual(reserve_allow["verdict"], "allow")
        self.assertEqual(reserve_refuse["verdict"], "refuse")
        self.assertEqual(
            MT.HostMemoryGate.evaluate(cap, None)["verdict"], "refuse"
        )
        with self.assertRaises(MT.PolicyRefusal):
            MT.HostMemoryGate.evaluate(cap, 3 * cap, policy="unknown")
        with self.assertRaises(MT.PolicyRefusal):
            MT.HostMemoryGate.require(cap, 3 * cap - 1)
        live = MT.HostMemoryGate.available_bytes()
        self.assertIsNotNone(live)
        self.assertGreater(live, 0)
        live_result = MT.HostMemoryGate.evaluate(cap, live)
        self.assertIn(live_result["verdict"], ("allow", "refuse"))
        # The policy mirrors tools/cap.sh's documented preflight constants.
        cap_text = CAP_SH.read_text(encoding="utf-8")
        self.assertIn("safety_factor=3", cap_text)
        self.assertIn("MemAvailable >= cap + explicit host reserve", cap_text)

    def test_verified_commit_accepts_only_witnessed_results(self):
        engine = MT.TransactionEngine(fingerprint="test-kernel")
        tx = engine.begin(estimate_bytes=0)
        node = tx.node("result", "theorem", ())
        tx.write("result", node)
        initial_digest = engine.committed.digest

        def reject_false(_n):
            return False

        def reject_none(_n):
            return None

        def reject_raise(_n):
            raise RuntimeError("checker failed")

        def reject_digest(_n):
            return MT.VerificationWitness("checker", "not-hex", engine.fingerprint)

        def reject_fingerprint(_n):
            return MT.VerificationWitness("checker", "a" * 64, "other-kernel")

        for verifier in (
            reject_false,
            reject_none,
            reject_raise,
            reject_digest,
            reject_fingerprint,
        ):
            with self.assertRaises(MT.CommitRejected):
                tx.commit_verified("result", verifier)
        self.assertEqual(engine.committed.digest, initial_digest)
        self.assertEqual(engine.commits, [])
        self.assertTrue(tx.get("result") is not None)

        record = tx.commit_verified("result", valid_verifier(engine))
        self.assertEqual(record.name, "result")
        self.assertEqual(record.node_id, node.id)
        self.assertEqual(record.parent_committed_digest, initial_digest)
        self.assertEqual(record.committed_digest, engine.committed.digest)
        self.assertEqual(record.proof_digest, MT.sha256_text("proof:" + node.id))
        self.assertEqual(engine.committed.reachable(), {node.id: node})
        # A verified commit survives the transaction's later rollback.
        obstruction = tx.rollback("POST_COMMIT_ROLLBACK")
        self.assertTrue(obstruction.verify()[0])
        self.assertEqual(engine.committed.digest, record.committed_digest)
        self.assertIsNotNone(engine.committed.root)
        self.assertIs(MT.pmap_get(engine.committed.root, "result"), node)

        # Nested transactions cannot bypass the gate into committed state.
        parent = engine.begin(estimate_bytes=0)
        child = engine.begin(parent=parent, estimate_bytes=0)
        child.write_expr("nested", "x", "nested", ())
        with self.assertRaises(MT.TransactionInvariantError):
            child.commit_verified("nested", valid_verifier(engine))
        child.finish()
        parent.rollback("PARENT_ROLLBACK")

    def test_report_integration_and_benchmark_invariants(self):
        result = MT.run_benchmark(
            n_list=[1, 10, 50],
            spec_depth=4,
            commit_n=5,
            restore_iterations=5,
            ledger_records=8,
        )
        self.assertEqual(result["schema"], MT.SCHEMA_BENCH)
        for row in result["failure_rollback"]["cases"]:
            self.assertEqual(row["live_node_delta"], 0)
            self.assertEqual(row["live_byte_delta"], 0)
            self.assertLessEqual(row["max_obstruction_bytes"], MT.MAX_OBSTRUCTION_BYTES)
            self.assertGreater(row["discarded_nodes_total"], 0)
        self.assertEqual(result["failure_rollback"]["live_byte_slope"], 0.0)
        self.assertEqual(result["failure_rollback"]["live_node_slope"], 0.0)
        self.assertEqual(len(result["failure_rollback"]["cases"]), 3)
        obs = result["failure_rollback"]["uniform_obstruction"]
        self.assertEqual(obs["ledger_records"], 1)
        self.assertEqual(obs["occurrences"], 61)
        self.assertLessEqual(obs["ledger_bytes"], MT.MAX_OBSTRUCTION_BYTES)
        self.assertTrue(result["commit_rejection"]["committed_unchanged"])
        self.assertEqual(result["commit_rejection"]["rejected_attempts"], 5)
        iso = result["snapshot_isolation"]
        self.assertFalse(iso["tx1_sees_tx2"])
        self.assertFalse(iso["tx2_sees_tx1"])
        self.assertTrue(iso["committed_digest_unchanged"])
        self.assertTrue(iso["tx2_isolation_after_tx1_rollback"])
        self.assertTrue(result["restore"]["snapshot_restore_verified"])
        self.assertEqual(result["restore"]["final_delta_nodes"], 0)
        self.assertEqual(result["restore"]["max_abs_delta_nodes"], 0)
        cache = result["cache_and_weak_interning"]
        self.assertLessEqual(cache["cache_entries"], cache["cache_max_entries"])
        self.assertLessEqual(cache["cache_bytes"], cache["cache_max_bytes"])
        self.assertEqual(cache["interner_live_after_cache_clear"], 0)
        self.assertTrue(cache["too_large_refused"])
        admission = result["admission"]
        self.assertEqual(admission["scheduler_refusals"], 1)
        self.assertLessEqual(
            admission["peak_reserved_bytes"], admission["budget_bytes"]
        )
        self.assertEqual(admission["synthetic_legacy_refuse"], "refuse")
        self.assertEqual(admission["synthetic_reserve_refuse"], "refuse")
        self.assertEqual(admission["unknown_available_refuse"], "refuse")
        self.assertTrue(result["gc"]["disabled_during_measurement"])
        self.assertEqual(result["gc"]["forced_gc_calls"], 0)

        # The real T11.126.6 report is ingested without fabricating numbers.
        self.assertTrue(REPORT.is_file())
        ingest = MT.ingest_failed_construction_report(REPORT)
        self.assertEqual(ingest["schema"], MT.SCHEMA_INGEST)
        self.assertTrue(ingest["report_gate_passed"])
        self.assertEqual(ingest["rejected_cases"], 0)
        self.assertGreater(ingest["committed_cases"], 0)
        self.assertGreater(ingest["failure_events_represented"], 0)
        self.assertLessEqual(
            ingest["obstruction_max_bytes"], MT.MAX_OBSTRUCTION_BYTES
        )
        self.assertGreaterEqual(ingest["obstruction_min_bytes"], 1)
        self.assertLessEqual(
            ingest["max_abandoned_live_delta_bytes"],
            ingest["live_delta_tolerance_bytes"],
        )
        self.assertTrue(ingest["restore_verification_complete"])
        self.assertEqual(
            ingest["structural_sharing"]["case_nodes_sharing_schema"],
            ingest["committed_cases"],
        )
        self.assertEqual(ingest["report_sha256"], MT.sha256_bytes(REPORT.read_bytes()))

    @unittest.skipUnless(BRIDGE_FWD.is_file(), "bridge source absent")
    def test_ocaml_source_level_retention_cleanup_present(self):
        text = BRIDGE_FWD.read_text(encoding="utf-8")
        self.assertIn("let fwd_clear_attempt_refs () =", text)
        helper = text[text.index("let fwd_clear_attempt_refs () =") :]
        helper = helper[: helper.index(";;") + 2]
        self.assertIn("fwd_contra_ref := None", helper)
        self.assertIn("fwd_extra_ineq_ths := []", helper)
        self.assertIn("let fwd_close_branch_tac_body : tactic =", text)
        self.assertIn("let fwd_close_branch_tac : tactic =", text)
        wrapper = text[text.index("let fwd_close_branch_tac : tactic ="):]
        wrapper = wrapper[: wrapper.index("let BRIDGE_FWD_MONT_DECODED_TAC")]
        self.assertIn("fwd_clear_attempt_refs ()", wrapper)
        self.assertIn("fwd_close_branch_tac_body (asl,w)", wrapper)
        self.assertIn("| exception exn ->", wrapper)
        self.assertIn("raise exn", wrapper)


if __name__ == "__main__":
    unittest.main()
