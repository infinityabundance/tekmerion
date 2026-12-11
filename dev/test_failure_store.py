#!/usr/bin/env python3
"""Tests for dev/failure_store/store.py (P0.3.A / T11.86.3.1).

Standard library only.  No network, no cargo, no HOL, no kernel.

Run with:
    python3 -m unittest dev/test_failure_store.py -v
"""

from __future__ import annotations

import hashlib
import json
import sys
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(Path(__file__).resolve().parent / "failure_store"))

import store as failure_store  # noqa: E402

COMMITTED = REPO_ROOT / "research" / "failures"
CONTROL = (
    REPO_ROOT
    / "research"
    / "axis-a"
    / "observations"
    / "arm__bignum_madd__BIGNUM_MADD_CORRECT"
    / "observation.json"
)

FAKE_SHA = "0" * 64


def outcome(kind: str, **payload) -> dict:
    return {"type": kind, **payload}


def event_body(outcome_dict: dict, attempt: str = "test/attempt") -> dict:
    derived = failure_store.classify(outcome_dict)
    return {
        "schema": failure_store.SCHEMA_EVENT,
        "record_class": "observation",
        "recorded_at": "2026-12-10",
        "attempt": attempt,
        "parent": None,
        "obligation": "synthetic test obligation",
        "context": "synthetic test context",
        "backend": "synthetic test backend",
        "before": {"state": "synthetic before state"},
        "outcome": outcome_dict,
        "operation": {"name": "synthetic-operation", "detail": ""},
        "dependencies": [],
        "cost": {
            "wall_millis": None,
            "memory_bytes": None,
            "steps": None,
            "note": "not measured",
        },
        "provenance": [{"role": "test", "path": "test/source.json", "sha256": FAKE_SHA}],
        "retention": {"tier": "structured", "artifact": None},
        "replay": {"status": "not-recorded", "reason": "synthetic test"},
        "observation": {"status": "synthetic"},
        "epistemic": {
            "category": derived["category"],
            "logical_invalidity": derived["logical_invalidity"],
            "note": "synthetic test record; not a theorem or verdict",
        },
    }


def diagnostic_body(of: str, **overrides) -> dict:
    body = {
        "schema": failure_store.SCHEMA_DIAGNOSIS,
        "record_class": "diagnosis",
        "of": of,
        "kind": "mathematical_residual",
        "confidence": "medium",
        "relation": "confirms",
        "supersedes": None,
        "evidence": [{"source": "test", "detail": "synthetic diagnosis"}],
        "rationale": "synthetic test diagnosis",
    }
    body.update(overrides)
    return body


class SyntheticStoreTest(unittest.TestCase):
    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory(prefix="failure-store-")
        self.store = failure_store.FailureStore(
            Path(self._tmp.name) / "store", repo_root=None
        )

    def tearDown(self) -> None:
        self._tmp.cleanup()

    # -- content addressing ---------------------------------------------

    def test_canonical_json_and_address_are_deterministic(self) -> None:
        one = {"b": 2, "a": 1, "nested": {"z": [3, 2, 1], "y": "é"}}
        two = {"nested": {"y": "é", "z": [3, 2, 1]}, "a": 1, "b": 2}
        self.assertEqual(
            failure_store.canonical_bytes(one), failure_store.canonical_bytes(two)
        )
        raw = failure_store.canonical_bytes(one)
        self.assertNotIn(b" ", raw)
        self.assertNotIn(b"\n", raw)
        self.assertTrue(raw.startswith(b'{"a":1,"b":2,'))
        digest = hashlib.sha256(raw).hexdigest()
        self.assertEqual(failure_store.address(one), digest)
        self.assertEqual(failure_store.address(two), digest)
        self.assertEqual(len(digest), 64)

    def test_record_file_name_is_the_content_address(self) -> None:
        record_id, added = self.store.add_event(
            event_body(outcome("residual", residual="r"))
        )
        self.assertTrue(added)
        path = self.store.path_for("event", record_id)
        raw = path.read_bytes()
        self.assertEqual(hashlib.sha256(raw).hexdigest(), record_id)
        self.assertEqual(path.stem, record_id)
        self.assertEqual(failure_store.canonical_bytes(json.loads(raw)), raw)
        # Loading adds the derived id in memory; the file has no id field.
        loaded = self.store.events()[record_id]
        self.assertEqual(loaded["id"], record_id)
        self.assertNotIn("id", json.loads(raw))

    # -- append-only / duplicates ---------------------------------------

    def test_duplicate_ingestion_is_a_noop(self) -> None:
        body = event_body(outcome("residual", residual="r"))
        first_id, first_added = self.store.add_event(body)
        raw_before = self.store.path_for("event", first_id).read_bytes()
        second_id, second_added = self.store.add_event(body)
        self.assertTrue(first_added)
        self.assertFalse(second_added)
        self.assertEqual(first_id, second_id)
        self.assertEqual(
            len(list(self.store.directory("event").glob("*.json"))), 1
        )
        self.assertEqual(
            self.store.path_for("event", first_id).read_bytes(), raw_before
        )

    def test_append_only_refuses_to_overwrite_an_address(self) -> None:
        record_id, _ = self.store.add_event(
            event_body(outcome("residual", residual="r"))
        )
        path = self.store.path_for("event", record_id)
        original = path.read_bytes()
        path.write_bytes(b'{"tampered":true}')
        with self.assertRaises(failure_store.StoreError):
            self.store.add_event(event_body(outcome("residual", residual="r")))
        self.assertEqual(path.read_bytes(), b'{"tampered":true}')
        self.assertNotEqual(path.read_bytes(), original)
        problems = self.store.verify()
        self.assertTrue(problems)
        self.assertTrue(any("mismatch" in problem for problem in problems))
        self.assertFalse(hasattr(self.store, "delete"))

    # -- provenance: drift is not a hard problem --------------------------

    def test_changed_source_is_drift_missing_source_is_hard(self) -> None:
        repo = Path(self._tmp.name) / "repo"
        repo.mkdir()
        source = repo / "source.txt"
        source.write_text("original\n", encoding="utf-8")
        recorded = failure_store.sha256_file(source)
        store = failure_store.FailureStore(
            Path(self._tmp.name) / "drift-store", repo_root=repo
        )
        body = event_body(outcome("residual", residual="r"))
        body["provenance"] = [
            {"role": "test", "path": "source.txt", "sha256": recorded}
        ]
        event_id, _ = store.add_event(body)

        # Unchanged source: no drift and a clean verify.
        self.assertEqual(store.provenance_drift(), [])
        self.assertEqual(store.verify(), [])

        # Changed source: named drift, the record keeps its recorded digest, and
        # verify() stays clean because the source still exists.
        source.write_text("changed\n", encoding="utf-8")
        drift = store.provenance_drift()
        self.assertEqual(len(drift), 1)
        self.assertEqual(drift[0]["event_id"], event_id)
        self.assertEqual(drift[0]["recorded"], recorded)
        self.assertEqual(
            drift[0]["current"], failure_store.sha256_file(source)
        )
        self.assertEqual(
            store.events()[event_id]["provenance"][0]["sha256"], recorded
        )
        self.assertEqual(store.verify(), [])

        # Missing source: a hard problem, not drift.
        source.unlink()
        self.assertEqual(store.provenance_drift(), [])
        problems = store.verify()
        self.assertTrue(problems)
        self.assertTrue(
            any("provenance source missing" in problem for problem in problems),
            problems,
        )

    # -- typed outcomes / classification ---------------------------------

    def test_all_eight_outcomes_classify_conservatively(self) -> None:
        cases = {
            "residual": (
                outcome("residual", residual="r"),
                "mathematical_residual",
                "typed-residual",
                False,
            ),
            "missing_premise": (
                outcome("missing_premise", theorem="T", required=["p"]),
                "missing_premise",
                "insufficient-evidence",
                False,
            ),
            "representation_mismatch": (
                outcome("representation_mismatch", expected="e", actual="a"),
                "representation_mismatch",
                "typed-residual",
                False,
            ),
            "unsupported_semantics": (
                outcome("unsupported_semantics", operation="op"),
                "semantic_gap",
                "unsupported-functionality",
                False,
            ),
            "resource_exhausted": (
                outcome(
                    "resource_exhausted",
                    limit={"resource": "memory", "limit": "cap"},
                ),
                "resource_exhaustion",
                "exhausted-resources",
                False,
            ),
            "backend_exception": (
                outcome("backend_exception", diagnostic="boom"),
                "implementation_defect",
                "implementation-fault",
                False,
            ),
            "policy_refusal": (
                outcome("policy_refusal", violation="v"),
                "assurance_refusal",
                "policy-refusal",
                False,
            ),
        }
        for label, (outcome_dict, kind, category, invalid) in cases.items():
            with self.subTest(label):
                derived = failure_store.classify(outcome_dict)
                self.assertEqual(derived["kind"], kind)
                self.assertEqual(derived["category"], category)
                self.assertIs(derived["logical_invalidity"], invalid)
                self.assertIs(derived["can_exclude"], False)
                record_id, added = self.store.add_event(
                    event_body(outcome_dict, attempt=f"test/{label}")
                )
                self.assertTrue(added)
                self.assertTrue(self.store.path_for("event", record_id).is_file())

        unvalidated = outcome(
            "counterexample",
            proposition="P",
            witness="w",
            validation={"status": "unvalidated"},
        )
        derived = failure_store.classify(unvalidated)
        self.assertEqual(derived["kind"], "missing_witness")
        self.assertEqual(derived["category"], "insufficient-evidence")
        self.assertFalse(derived["logical_invalidity"])

        validated = outcome(
            "counterexample",
            proposition="P",
            witness="w",
            validation={"status": "checked", "checker": "kernel", "domain": "64-bit"},
        )
        derived = failure_store.classify(validated)
        self.assertEqual(derived["kind"], "verified_counterexample")
        self.assertEqual(derived["category"], "validated-refutation")
        self.assertTrue(derived["logical_invalidity"])
        self.assertTrue(derived["can_exclude"])

    def test_a_resource_limit_or_policy_gate_is_never_a_false_theorem(self) -> None:
        for label, outcome_dict in {
            "resource": outcome(
                "resource_exhausted", limit={"resource": "time", "limit": "1s"}
            ),
            "backend": outcome("backend_exception", diagnostic="boom"),
            "policy": outcome("policy_refusal", violation="v"),
            "unsupported": outcome("unsupported_semantics", operation="op"),
            "missing-premise": outcome(
                "missing_premise", theorem="T", required=["p"]
            ),
        }.items():
            with self.subTest(label):
                body = event_body(outcome_dict, attempt=f"test/{label}")
                self.assertFalse(body["epistemic"]["logical_invalidity"])
                # Marking it as a refutation is refused, not stored.
                bad = dict(body)
                bad["epistemic"] = dict(body["epistemic"])
                bad["epistemic"]["logical_invalidity"] = True
                with self.assertRaises(failure_store.StoreError):
                    self.store.add_event(bad)

    def test_unknown_outcome_is_refused(self) -> None:
        with self.assertRaises(failure_store.StoreError):
            self.store.add_event(
                event_body({"type": "proved-false", "detail": "invented"})
            )

    # -- causal edges -----------------------------------------------------

    def test_all_edge_kinds_and_status_discipline(self) -> None:
        first, _ = self.store.add_event(
            event_body(outcome("residual", residual="a"), attempt="test/a")
        )
        second, _ = self.store.add_event(
            event_body(outcome("residual", residual="b"), attempt="test/b")
        )
        for kind in failure_store.EDGE_KINDS:
            with self.subTest(kind=kind):
                link = {
                    "schema": failure_store.SCHEMA_LINK,
                    "record_class": "link",
                    "from": first,
                    "to": second,
                    "kind": kind,
                    "status": "hypothesis",
                    "evidence": [{"source": "test", "detail": f"synthetic {kind}"}],
                }
                record_id, added = self.store.add_link(link)
                self.assertTrue(added)
                self.assertEqual(
                    self.store.links()[record_id]["status"], "hypothesis"
                )

        established = {
            "schema": failure_store.SCHEMA_LINK,
            "record_class": "link",
            "from": second,
            "to": first,
            "kind": "depends_on",
            "status": "established",
            "evidence": [{"source": "test", "detail": "synthetic established edge"}],
        }
        self.store.add_link(established)

        no_evidence = dict(established, kind="generalizes", evidence=[])
        with self.assertRaises(failure_store.StoreError):
            self.store.add_link(no_evidence)

        # Re-adding identical bytes is a duplicate no-op, not an error.
        _, duplicate_added = self.store.add_link(dict(established))
        self.assertFalse(duplicate_added)

        # A different record for the same (from, to, kind) is refused.
        conflicting_evidence = dict(
            established,
            evidence=[{"source": "test", "detail": "different evidence"}],
        )
        with self.assertRaises(failure_store.StoreError):
            self.store.add_link(conflicting_evidence)

        dangling = dict(established, to="f" * 64)
        with self.assertRaises(failure_store.StoreError):
            self.store.add_link(dangling)

        self_loop = dict(established)
        self_loop["from"] = first
        self_loop["to"] = first
        with self.assertRaises(failure_store.StoreError):
            self.store.add_link(self_loop)

        index = self.store.index()
        self.assertEqual(index["counts"]["links"], len(failure_store.EDGE_KINDS) + 1)
        self.assertEqual(index["counts"]["links_established"], 1)
        self.assertEqual(
            index["counts"]["links_hypothesis"], len(failure_store.EDGE_KINDS)
        )

    # -- diagnoses --------------------------------------------------------

    def test_diagnoses_are_appended_and_supersession_is_checked(self) -> None:
        event_id, _ = self.store.add_event(
            event_body(outcome("residual", residual="r"))
        )
        first = self.store.add_diagnosis(diagnostic_body(event_id))[0]
        second = self.store.add_diagnosis(
            diagnostic_body(
                event_id,
                relation="supersedes",
                supersedes=first,
                rationale="corrected reading",
            )
        )[0]
        self.assertEqual(
            self.store.diagnoses()[second]["supersedes"], first
        )
        # The observation is unchanged by diagnosis.
        self.assertEqual(
            self.store.events()[event_id]["outcome"]["type"], "residual"
        )
        with self.assertRaises(failure_store.StoreError):
            self.store.add_diagnosis(
                diagnostic_body(
                    event_id, relation="supersedes", supersedes="e" * 64
                )
            )
        with self.assertRaises(failure_store.StoreError):
            self.store.add_diagnosis(diagnostic_body("d" * 64))

    # -- negative-knowledge authority ------------------------------------

    def test_empirical_failure_only_schedules(self) -> None:
        event_id, _ = self.store.add_event(
            event_body(outcome("unsupported_semantics", operation="op"))
        )
        entry = {
            "schema": failure_store.SCHEMA_NEGATIVE,
            "record_class": "negative-knowledge",
            "kind": "semantic_gap",
            "statement": "the strategy did not work",
            "domain": "test-domain",
            "authority": "empirical_strategy_failure",
            "evidence": [{"source": "test", "detail": "one failed attempt"}],
            "attempts": 1,
            "events": [event_id],
            "scheduling_weight": 1,
        }
        self.store.add_negative(entry)
        self.assertFalse(self.store.may_exclude("test-domain")[0])
        self.assertEqual(self.store.scheduling_weight("test-domain"), 1)
        self.assertFalse(self.store.may_exclude("another-domain")[0])

    def test_certified_impossibility_needs_a_validated_refutation(self) -> None:
        residual_id, _ = self.store.add_event(
            event_body(outcome("residual", residual="r"), attempt="test/residual")
        )
        certified = {
            "schema": failure_store.SCHEMA_NEGATIVE,
            "record_class": "negative-knowledge",
            "kind": "mathematical_residual",
            "statement": "impossible",
            "domain": "test-domain",
            "authority": "certified_impossibility",
            "evidence": [{"source": "test", "detail": "claimed"}],
            "attempts": 1,
            "events": [residual_id],
            "scheduling_weight": 0,
            "refutation": {"event": residual_id, "domain": "test-domain"},
        }
        # A residual is not a validated counterexample.
        with self.assertRaises(failure_store.StoreError):
            self.store.add_negative(certified)

        counterexample_id, _ = self.store.add_event(
            event_body(
                outcome(
                    "counterexample",
                    proposition="P",
                    witness="w",
                    validation={
                        "status": "checked",
                        "checker": "kernel",
                        "domain": "test-domain",
                    },
                ),
                attempt="test/counterexample",
            )
        )
        certified["events"] = [counterexample_id]
        certified["refutation"] = {
            "event": counterexample_id,
            "domain": "test-domain",
        }
        self.store.add_negative(certified)
        may_exclude, by = self.store.may_exclude("test-domain")
        self.assertTrue(may_exclude)
        self.assertIsNotNone(by)
        self.assertFalse(self.store.may_exclude("other-domain")[0])

        # A certified entry without evidence is refused at validation.
        missing_evidence = dict(certified, evidence=[])
        with self.assertRaises(failure_store.StoreError):
            self.store.add_negative(missing_evidence)


class RealFailureStoreTest(unittest.TestCase):
    """Ingest the committed failures and check the derived tree."""

    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory(prefix="failure-store-real-")
        self.store = failure_store.FailureStore(
            Path(self._tmp.name) / "failures", repo_root=REPO_ROOT
        )
        self.counts = failure_store.seed_real(self.store, REPO_ROOT)

    def tearDown(self) -> None:
        self._tmp.cleanup()

    def _by(self, predicate):
        matches = [event for event in self.store.events().values() if predicate(event)]
        self.assertEqual(len(matches), 1, f"expected exactly one match, got {len(matches)}")
        return matches[0]

    def test_real_records_are_reproducible_and_content_addressed(self) -> None:
        committed_index = json.loads((COMMITTED / "index.json").read_text())
        committed_counts = committed_index["counts"]
        # seed_real rebuilds every committed record; the expected total is the
        # committed index's own record count, not a hardcoded number.
        expected_records = sum(
            committed_counts[key]
            for key in ("events", "diagnoses", "links", "negative_knowledge")
        )
        self.assertEqual(self.counts["added"], expected_records)
        committed_ids = {
            path.stem for path in (COMMITTED / "events").glob("*.json")
        }
        self.assertEqual(set(self.store.events()), committed_ids)
        self.assertEqual(len(committed_ids), committed_counts["events"])

        for path in sorted(self.store.directory("event").glob("*.json")):
            raw = path.read_bytes()
            self.assertEqual(hashlib.sha256(raw).hexdigest(), path.stem)
            self.assertEqual(failure_store.canonical_bytes(json.loads(raw)), raw)

        # A provenance source that still exists may have changed since the
        # event was recorded.  That is non-fatal drift: it must be reported as
        # drift, never silently accepted and never confused with a missing
        # source (which verify() treats as a hard problem).
        drift = {
            (item["event_id"], item["path"]): item
            for item in self.store.provenance_drift()
        }
        for event_id, event in self.store.events().items():
            for source in event["provenance"]:
                path = REPO_ROOT / source["path"]
                self.assertTrue(path.is_file(), source["path"])
                actual = failure_store.sha256_file(path)
                key = (event_id, source["path"])
                if actual == source["sha256"]:
                    self.assertNotIn(key, drift, f"unexpected drift for {key}")
                else:
                    self.assertIn(key, drift, f"unreported drift for {key}")
                    self.assertEqual(drift[key]["recorded"], source["sha256"])
                    self.assertEqual(drift[key]["current"], actual)

        index = self.store.index()
        self.assertEqual(index, committed_index)

        again = failure_store.seed_real(self.store, REPO_ROOT)
        self.assertEqual(again["added"], 0)
        self.assertEqual(again["duplicate"], expected_records)

    def test_real_epistemic_discipline(self) -> None:
        index = self.store.index()
        self.assertEqual(index["counts"]["logical_refutations"], 0)
        self.assertEqual(index["counts"]["certified_impossibilities"], 0)
        self.assertEqual(index["counts"]["empirical_strategy_failures"], 3)
        for event in self.store.events().values():
            self.assertFalse(event["epistemic"]["logical_invalidity"])
            self.assertNotEqual(event["outcome"]["type"], "counterexample")
        # No event claims a replay that was actually run.
        statuses = {event["replay"]["status"] for event in self.store.events().values()}
        self.assertNotIn("replayed", statuses)
        self.assertIn("not-recorded", statuses)
        self.assertIn("command-recorded-not-run", statuses)
        for event in self.store.events().values():
            if event["replay"]["status"] == "not-recorded":
                self.assertTrue(event["replay"]["reason"])
            if event["replay"]["status"] == "command-recorded-not-run":
                self.assertTrue(event["replay"]["command"])

    def test_the_five_real_failure_stories(self) -> None:
        refusal = self._by(
            lambda e: e["outcome"]["type"] == "policy_refusal"
        )
        self.assertEqual(refusal["outcome"]["violation"], "no-audited-answer-identity")
        self.assertEqual(refusal["observation"]["status"], "refused")
        self.assertEqual(refusal["epistemic"]["category"], "policy-refusal")

        coarse = self._by(
            lambda e: e["outcome"].get("residual")
            == "modular-reduction-of-product-plus-addend"
        )
        refined = self._by(
            lambda e: e["outcome"].get("residual") == "REDUCE_STEP_ARITH"
        )
        refine_links = [
            link
            for link in self.store.links().values()
            if (link["from"], link["to"], link["kind"], link["status"])
            == (coarse["id"], refined["id"], "refines", "established")
        ]
        self.assertEqual(len(refine_links), 1)

        memdest = self._by(
            lambda e: e["outcome"]["type"] == "unsupported_semantics"
        )
        gap = self._by(
            lambda e: e["outcome"].get("residual", "").startswith(
                "sequential-assembly"
            )
        )
        established = self._by(
            lambda e: e["outcome"].get("residual", "").startswith(
                "kernel-instantiation"
            )
        )
        resolved_memdest = [
            link
            for link in self.store.links().values()
            if (link["from"], link["to"], link["kind"], link["status"])
            == (memdest["id"], gap["id"], "resolved_by", "established")
        ]
        resolved_gap = [
            link
            for link in self.store.links().values()
            if (link["from"], link["to"], link["kind"], link["status"])
            == (gap["id"], established["id"], "resolved_by", "established")
        ]
        self.assertEqual(len(resolved_memdest), 1)
        self.assertEqual(len(resolved_gap), 1)
        self.assertEqual(established["observation"]["kernel_verdict"], "absent")

        tactic = self._by(
            lambda e: e["outcome"]["type"] == "backend_exception"
            and e["observation"].get("kernel_verdict") == "absent"
        )
        order_fix = self._by(
            lambda e: e["outcome"]["type"] == "resource_exhausted"
        )
        self.assertEqual(tactic["observation"]["kernel_verdict"], "absent")
        self.assertEqual(order_fix["observation"]["kernel_verdict"], "absent")
        hypothesis_links = [
            link
            for link in self.store.links().values()
            if (link["from"], link["to"], link["kind"], link["status"])
            == (tactic["id"], order_fix["id"], "resolved_by", "hypothesis")
        ]
        self.assertEqual(len(hypothesis_links), 1)

        diagnoses = [
            diagnosis
            for diagnosis in self.store.diagnoses().values()
            if diagnosis["of"] == tactic["id"]
        ]
        superseding = [
            diagnosis for diagnosis in diagnoses if diagnosis["relation"] == "supersedes"
        ]
        self.assertEqual(len(superseding), 1)
        target = self.store.diagnoses()[superseding[0]["supersedes"]]
        self.assertEqual(target["of"], tactic["id"])
        self.assertEqual(target["kind"], "implementation_defect")
        self.assertEqual(superseding[0]["kind"], "representation_mismatch")

        # The successful control is checked, and is not ingested as a failure.
        control = json.loads(CONTROL.read_text())
        self.assertEqual(control["observation"]["status"], "checked")
        self.assertEqual(control["verdict"]["status"], "checked")
        paths = {
            source["path"]
            for event in self.store.events().values()
            for source in event["provenance"]
        }
        self.assertNotIn(
            "research/axis-a/observations/arm__bignum_madd__BIGNUM_MADD_CORRECT/observation.json",
            paths,
        )
        self.assertFalse(
            any(event["attempt"].startswith("arm.") for event in self.store.events().values())
        )

    def test_verify_is_clean(self) -> None:
        self.assertEqual(self.store.verify(), [])

    def test_provenance_drift_is_named_and_non_fatal(self) -> None:
        # XCII.496 recorded a pre-existing emit.rs digest change for the
        # schedule-reordering kernel event.  The event keeps its recorded
        # digest; the difference is reported as drift, and verify() stays clean
        # because the source still exists.
        key = (
            "c39def44e61a0dd28bd82bf1d344f1556de44627e6f35022ebb18e61f6fbb068",
            "src/tools/emit.rs",
        )
        drift = {
            (item["event_id"], item["path"]): item
            for item in self.store.provenance_drift()
        }
        self.assertIn(key, drift, "the recorded emit.rs drift must be reported")
        self.assertEqual(
            drift[key]["recorded"],
            "9b61a4092bf2b24d479dd8582c1f39b1a2c20be964caf0dd775053e19dfe4468",
        )
        self.assertEqual(
            drift[key]["current"],
            failure_store.sha256_file(REPO_ROOT / "src/tools/emit.rs"),
        )
        event = self.store.events()[key[0]]
        source = next(
            item for item in event["provenance"] if item["path"] == key[1]
        )
        self.assertEqual(
            source["sha256"], drift[key]["recorded"], "the record must be preserved"
        )
        self.assertEqual(self.store.verify(), [])


if __name__ == "__main__":
    unittest.main(verbosity=2)
