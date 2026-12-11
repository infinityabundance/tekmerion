#!/usr/bin/env python3
"""Adversarial and positive tests for the development-only assurance lifecycle.

Standard library only.  No network, no cargo, no HOL, no kernel.

Run with:
    python3 -m unittest -v test_lifecycle
"""

from __future__ import annotations

import copy
import json
import sys
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import lifecycle as lc  # noqa: E402


def T(second: int) -> str:
    """A caller-supplied logical timestamp.  The module never reads a clock."""
    return f"2026-12-11T00:00:{second:02d}Z"


def dg(text: str) -> str:
    return lc.digest_text(text)


def record(
    *,
    statement: str = "spec",
    obj: str = "obj",
    cert: str = "cert",
    semantics: str = "isa-v1",
    checker: str = "checker-1",
    assumptions=(),
    defeaters=(),
    dependencies=(),
    declared_status: str = lc.STATE_CONSTRUCTED,
    supersedes=None,
    artifact=None,
    created_at: str = T(0),
    note: str = "",
) -> dict:
    return lc.make_record(
        statement_digest=dg(statement),
        object_digest=dg(obj),
        certificate_digest=dg(cert),
        semantics=semantics,
        checker=checker,
        assumptions=assumptions,
        defeaters=defeaters,
        dependencies=dependencies,
        declared_status=declared_status,
        supersedes=supersedes,
        artifact=artifact,
        created_at=created_at,
        note=note,
    )


class Base:
    """Root -> composed evidence plus an independent control.

    The control uses a different semantics version and checker version, so a
    change to the root's semantics/checker cannot touch it.
    """

    def __init__(self) -> None:
        self.life = lc.Lifecycle()
        self.root_body = record(
            statement="spec-root",
            obj="mc-root",
            cert="cert-root",
            assumptions=("assump-a",),
            created_at=T(1),
        )
        self.root = self.admit(self.root_body, T(2))
        self.composed_body = record(
            statement="spec-composed",
            obj="mc-composed",
            cert="cert-composed",
            dependencies=(self.root,),
            created_at=T(3),
        )
        self.composed = self.admit(self.composed_body, T(4))
        self.control_body = record(
            statement="spec-control",
            obj="mc-control",
            cert="cert-control",
            semantics="isa-other",
            checker="checker-other",
            created_at=T(5),
        )
        self.control = self.admit(self.control_body, T(6))

    def admit(self, body: dict, at: str) -> str:
        record_id = self.life.register(body)
        self.life.check(record_id, lc.verdict_for(body), at)
        self.life.admit(record_id, lc.admission_for(body), at)
        return record_id

    def register_checked(self, body: dict, at: str) -> str:
        record_id = self.life.register(body)
        self.life.check(record_id, lc.verdict_for(body), at)
        return record_id


class LifecycleTestCase(unittest.TestCase):
    # -- shared assertions --------------------------------------------------

    def assert_boundary(self, life: lc.Lifecycle, affected, unaffected) -> None:
        """Affected assurance invalidated; unaffected assurance preserved.

        Stale evidence (was admitted once) is never reported current.
        """
        snapshot = life.snapshot()
        for record_id in affected:
            self.assertIn(record_id, snapshot.states, "invalidated record must remain inspectable")
            self.assertNotEqual(
                snapshot.states[record_id],
                lc.STATE_ADMITTED,
                f"affected record {record_id} is still admitted",
            )
            self.assertNotIn(record_id, life.valid_records())
        for record_id in unaffected:
            self.assertEqual(
                snapshot.states[record_id],
                lc.STATE_ADMITTED,
                f"unaffected record {record_id} was not preserved",
            )
            self.assertIn(record_id, life.valid_records())
        for record_id in snapshot.stale_records():
            self.assertNotIn(record_id, life.valid_records())

    def assert_restored(self, life: lc.Lifecycle, obligation: str, new_record: str, old_records) -> None:
        self.assertIn(obligation, life.restored_obligations())
        self.assertTrue(life.assurance(obligation)["assured"])
        for old in old_records:
            self.assertNotEqual(new_record, old, "restoration must use newly admitted evidence")
            self.assertFalse(life.is_valid(old), "a terminal record must never become valid again")

    # -- positive lifecycle tests ------------------------------------------

    def test_content_addressing_is_deterministic_and_excludes_no_evidence(self):
        first = record(statement="spec-x", obj="mc-x", cert="cert-x", created_at=T(1))
        second = record(statement="spec-x", obj="mc-x", cert="cert-x", created_at=T(1))
        self.assertEqual(lc.address(first), lc.address(second))
        changed_time = record(
            statement="spec-x", obj="mc-x", cert="cert-x", created_at=T(2)
        )
        self.assertNotEqual(lc.address(first), lc.address(changed_time))
        changed_object = record(
            statement="spec-x", obj="mc-x-v2", cert="cert-x-v2", created_at=T(1)
        )
        self.assertNotEqual(lc.address(first), lc.address(changed_object))
        # Re-serialising the same body must not change its address.
        round_tripped = json.loads(json.dumps(first, sort_keys=True))
        self.assertEqual(lc.address(first), lc.address(round_tripped))

    def test_identical_event_sequences_produce_identical_addresses(self):
        def build() -> lc.Lifecycle:
            base = Base()
            base.life.invalidate_change("artifact", dg("mc-root"), T(10), reason="bytes changed")
            return base.life

        left = build()
        right = build()
        self.assertEqual(
            [event["id"] for event in left.events()],
            [event["id"] for event in right.events()],
        )
        self.assertEqual(left.topological_order(), right.topological_order())
        self.assertEqual(left.valid_records(), right.valid_records())

    def test_declared_status_does_not_confer_state(self):
        life = lc.Lifecycle()
        body = record(
            statement="spec-claimed",
            obj="mc-claimed",
            cert="cert-claimed",
            declared_status=lc.STATE_ADMITTED,
            created_at=T(1),
        )
        record_id = life.register(body)
        self.assertEqual(life.state(record_id), lc.STATE_CONSTRUCTED)
        self.assertFalse(life.is_valid(record_id))
        with self.assertRaises(lc.LifecycleError) as caught:
            life.admit(record_id, lc.admission_for(body), T(2))
        self.assertEqual(caught.exception.cause, lc.CAUSE_INTERRUPTION)

    def test_topological_order_is_deterministic_and_dependencies_first(self):
        base = Base()
        order = base.life.topological_order()
        self.assertEqual(order, base.life.topological_order())
        self.assertLess(order.index(base.root), order.index(base.composed))
        assumption_node = lc.DependencyGraph.ASSUMPTION_PREFIX + "assump-a"
        self.assertIn(assumption_node, order)
        self.assertLess(order.index(assumption_node), order.index(base.root))

    def test_illegal_transitions_are_refused_with_a_typed_error(self):
        base = Base()
        # constructed -> admitted
        fresh = base.life.register(
            record(statement="spec-fresh", obj="mc-fresh", cert="cert-fresh", created_at=T(20))
        )
        with self.assertRaises(lc.LifecycleError) as caught:
            base.life.admit(fresh, None, T(21))
        self.assertEqual(caught.exception.code, lc.CODE_ILLEGAL_TRANSITION)
        # checked -> checked
        base.life.check(fresh, lc.verdict_for(base.life.record(fresh)), T(22))
        with self.assertRaises(lc.LifecycleError) as caught:
            base.life.check(fresh, lc.verdict_for(base.life.record(fresh)), T(23))
        self.assertEqual(caught.exception.code, lc.CODE_ILLEGAL_TRANSITION)
        # admitted -> checked
        with self.assertRaises(lc.LifecycleError) as caught:
            base.life.check(base.root, lc.verdict_for(base.root_body), T(24))
        self.assertEqual(caught.exception.code, lc.CODE_ILLEGAL_TRANSITION)
        # invalidated -> admitted
        base.life.invalidate(base.root, lc.CAUSE_MODIFIED_BYTES, "bytes changed", T(25))
        with self.assertRaises(lc.LifecycleError) as caught:
            base.life.admit(base.root, lc.admission_for(base.root_body), T(26))
        self.assertEqual(caught.exception.cause, lc.CAUSE_STALE_EVIDENCE)
        # revoked -> admitted
        base.life.revoke(base.composed, "certificate revoked", T(27))
        with self.assertRaises(lc.LifecycleError) as caught:
            base.life.admit(base.composed, lc.admission_for(base.composed_body), T(28))
        self.assertEqual(caught.exception.cause, lc.CAUSE_STALE_EVIDENCE)

    def test_superseded_record_is_not_valid_and_cannot_be_admitted(self):
        base = Base()
        replacement_body = record(
            statement="spec-root",
            obj="mc-root",
            cert="cert-root-v2",
            assumptions=("assump-a",),
            supersedes=base.root,
            created_at=T(20),
        )
        replacement = base.life.register(replacement_body)
        base.life.check(replacement, lc.verdict_for(replacement_body), T(21))
        base.life.supersede(base.root, replacement, "replacement evidence", T(22))
        self.assertEqual(base.life.state(base.root), lc.STATE_SUPERSEDED)
        self.assertEqual(base.life.snapshot().superseded_by[base.root], replacement)
        self.assertFalse(base.life.is_valid(base.root))
        # The dependent is invalidated by the supersession.
        self.assertFalse(base.life.is_valid(base.composed))
        with self.assertRaises(lc.LifecycleError):
            base.life.admit(base.root, lc.admission_for(base.root_body), T(23))
        base.life.admit(replacement, lc.admission_for(replacement_body), T(24))
        self.assertTrue(base.life.is_valid(replacement))
        self.assertTrue(base.life.is_valid(base.control))
        self.assertFalse(base.life.is_valid(base.root))
        # The old record is still inspectable.
        self.assertEqual(base.life.record(base.root)["certificate_digest"], dg("cert-root"))
        self.assertEqual(base.life.why(base.root)[0]["kind"], "supersede")

    def test_revocation_is_permanent_and_the_record_stays_inspectable(self):
        base = Base()
        base.life.revoke(base.root, "certificate revoked", T(20))
        self.assertEqual(base.life.state(base.root), lc.STATE_REVOKED)
        self.assertFalse(base.life.is_valid(base.root))
        self.assertFalse(base.life.is_valid(base.composed))
        self.assertTrue(base.life.is_valid(base.control))
        with self.assertRaises(lc.LifecycleError) as caught:
            base.life.check(base.root, lc.verdict_for(base.root_body), T(21))
        self.assertEqual(caught.exception.cause, lc.CAUSE_STALE_EVIDENCE)
        with self.assertRaises(lc.LifecycleError) as caught:
            base.life.admit(base.root, lc.admission_for(base.root_body), T(22))
        self.assertEqual(caught.exception.cause, lc.CAUSE_STALE_EVIDENCE)
        self.assertEqual(base.life.state(base.root), lc.STATE_REVOKED)
        self.assertEqual(base.life.record(base.root)["object_digest"], dg("mc-root"))

    def test_audit_reconstruction_at_any_point(self):
        base = Base()
        before_change = base.life.events()[-1]["seq"]
        base.life.invalidate_change("artifact", dg("mc-root"), T(10), reason="bytes changed")
        after_change = base.life.events()[-1]["seq"]
        earlier = base.life.replay(upto=before_change)
        later = base.life.replay(upto=after_change)
        self.assertEqual(earlier.state(base.root), lc.STATE_ADMITTED)
        self.assertEqual(earlier.state(base.composed), lc.STATE_ADMITTED)
        self.assertEqual(later.state(base.root), lc.STATE_INVALIDATED)
        self.assertEqual(later.state(base.composed), lc.STATE_INVALIDATED)
        self.assertFalse(earlier.assurance(dg("spec-root"))["dirty"])
        self.assertTrue(later.assurance(dg("spec-root"))["dirty"])
        self.assertEqual(later.why(base.root)[0]["cause"], lc.CAUSE_MODIFIED_BYTES)
        self.assertEqual(later.why(base.composed)[0]["cause"], lc.CAUSE_TRANSITIVE_INVALIDATION)
        # The live log reconstructs the same state.
        self.assertEqual(base.life.snapshot().states, later.states)

    def test_tampered_register_event_is_refused_on_replay(self):
        base = Base()
        events = base.life.events()
        for event in events:
            if event["kind"] == "register" and event["record"] == base.root:
                event["record_body"] = copy.deepcopy(event["record_body"])
                event["record_body"]["statement_digest"] = dg("spec-tampered")
                break
        else:  # pragma: no cover - defensive
            self.fail("no register event found")
        with self.assertRaises(lc.LifecycleError) as caught:
            lc.replay(events)
        self.assertEqual(caught.exception.code, lc.CODE_INVALID_RECORD)

    def test_incremental_plan_excludes_unaffected_records(self):
        base = Base()
        plan = base.life.plan_reverification("artifact", dg("mc-root"))
        self.assertEqual(set(plan["affected_records"]), {base.root, base.composed})
        self.assertNotIn(base.control, plan["affected_records"])
        self.assertEqual(
            set(plan["obligations"]), {dg("spec-root"), dg("spec-composed")}
        )
        self.assertNotIn(dg("spec-control"), plan["obligations"])
        self.assertIn(base.control, plan["unaffected_records"])
        # A local change to the control only dirties the control.
        local = base.life.plan_reverification("artifact", dg("mc-control"))
        self.assertEqual(local["affected_records"], [base.control])
        self.assertNotIn(base.root, local["affected_records"])

    # -- adversarial scenarios ---------------------------------------------

    def test_01_modified_machine_code_bytes(self):
        base = Base()
        result = base.life.invalidate_change(
            "artifact", dg("mc-root"), T(10), reason="machine-code bytes modified"
        )
        self.assertEqual(set(result["affected"]), {base.root, base.composed})
        self.assertIn(base.control, result["preserved"])
        self.assert_boundary(base.life, [base.root, base.composed], [base.control])
        self.assertIn(dg("spec-root"), base.life.dirty_obligations())
        with self.assertRaises(lc.LifecycleError) as caught:
            base.life.admit(base.root, lc.admission_for(base.root_body), T(11))
        self.assertEqual(caught.exception.cause, lc.CAUSE_STALE_EVIDENCE)

        new_root_body = record(
            statement="spec-root",
            obj="mc-root-v2",
            cert="cert-root-v2",
            assumptions=("assump-a",),
            created_at=T(12),
        )
        new_root = base.admit(new_root_body, T(13))
        self.assert_restored(base.life, dg("spec-root"), new_root, [base.root])
        self.assertIn(dg("spec-composed"), base.life.dirty_obligations())
        self.assertFalse(base.life.is_valid(base.composed))

        new_composed_body = record(
            statement="spec-composed",
            obj="mc-composed-v2",
            cert="cert-composed-v2",
            dependencies=(new_root,),
            created_at=T(14),
        )
        new_composed = base.admit(new_composed_body, T(15))
        self.assert_restored(
            base.life, dg("spec-composed"), new_composed, [base.composed]
        )
        self.assert_boundary(
            base.life,
            [base.root, base.composed],
            [base.control, new_root, new_composed],
        )

    def test_02_changed_specifications(self):
        base = Base()
        result = base.life.invalidate_change(
            "statement", dg("spec-root"), T(10), reason="specification changed"
        )
        self.assertIn(base.root, result["direct"])
        self.assertIn(base.composed, result["transitive"])
        self.assert_boundary(base.life, [base.root, base.composed], [base.control])

        new_root_body = record(
            statement="spec-root-v2",
            obj="mc-root",
            cert="cert-root-v2",
            assumptions=("assump-a",),
            created_at=T(11),
        )
        new_root = base.admit(new_root_body, T(12))
        self.assertTrue(base.life.assurance(dg("spec-root-v2"))["assured"])
        # The old specification's assurance can never be restored by a
        # different specification.
        self.assertTrue(base.life.assurance(dg("spec-root"))["dirty"])
        self.assertFalse(base.life.is_valid(base.root))
        self.assertFalse(base.life.is_valid(base.composed))
        self.assertTrue(base.life.is_valid(base.control))

        new_composed_body = record(
            statement="spec-composed-v2",
            obj="mc-composed",
            cert="cert-composed-v2",
            dependencies=(new_root,),
            created_at=T(13),
        )
        new_composed = base.admit(new_composed_body, T(14))
        self.assertTrue(base.life.assurance(dg("spec-composed-v2"))["assured"])
        self.assertTrue(base.life.assurance(dg("spec-composed"))["dirty"])
        # A changed specification is a new obligation: the old obligation is
        # not "restored", and the new one is assured only by the new evidence.
        self.assertNotIn(dg("spec-root"), base.life.restored_obligations())
        self.assertNotIn(dg("spec-composed"), base.life.restored_obligations())
        self.assertTrue(base.life.is_valid(new_root))
        self.assertFalse(base.life.is_valid(base.composed))
        self.assertTrue(base.life.is_valid(new_composed))
        self.assertTrue(base.life.is_valid(base.control))

    def test_03_altered_dependencies(self):
        base = Base()
        result = base.life.invalidate(
            base.composed,
            lc.CAUSE_CHANGED_DEPENDENCY,
            "dependency binding altered",
            T(10),
        )
        self.assertEqual(set(result["affected"]), {base.composed})
        self.assert_boundary(base.life, [base.composed], [base.root, base.control])
        self.assertIn(dg("spec-composed"), base.life.dirty_obligations())

        new_composed_body = record(
            statement="spec-composed",
            obj="mc-composed",
            cert="cert-composed-v2",
            dependencies=(base.root,),
            created_at=T(11),
        )
        new_composed = base.admit(new_composed_body, T(12))
        self.assert_restored(
            base.life, dg("spec-composed"), new_composed, [base.composed]
        )
        self.assertFalse(base.life.is_valid(base.composed))
        self.assertTrue(base.life.is_valid(base.root))
        self.assertTrue(base.life.is_valid(base.control))

    def test_04_invalidated_assumptions(self):
        base = Base()
        result = base.life.invalidate_change(
            "assumption", "assump-a", T(10), reason="assumption falsified"
        )
        self.assertIn(base.root, result["direct"])
        self.assertIn(base.composed, result["transitive"])
        self.assert_boundary(base.life, [base.root, base.composed], [base.control])

        new_root_body = record(
            statement="spec-root",
            obj="mc-root",
            cert="cert-root-v2",
            assumptions=("assump-a-v2",),
            created_at=T(11),
        )
        new_root = base.admit(new_root_body, T(12))
        self.assert_restored(base.life, dg("spec-root"), new_root, [base.root])
        self.assertFalse(base.life.is_valid(base.composed))
        self.assertTrue(base.life.is_valid(base.control))

        new_composed_body = record(
            statement="spec-composed",
            obj="mc-composed",
            cert="cert-composed-v2",
            dependencies=(new_root,),
            created_at=T(13),
        )
        new_composed = base.admit(new_composed_body, T(14))
        self.assert_restored(
            base.life, dg("spec-composed"), new_composed, [base.composed]
        )
        self.assertTrue(base.life.is_valid(base.control))

    def test_05_revoked_certificates(self):
        base = Base()
        result = base.life.revoke(base.root, "certificate revoked", T(10))
        self.assertEqual(base.life.state(base.root), lc.STATE_REVOKED)
        self.assertIn(base.composed, result["transitive"])
        self.assert_boundary(base.life, [base.root, base.composed], [base.control])
        with self.assertRaises(lc.LifecycleError) as caught:
            base.life.admit(base.root, lc.admission_for(base.root_body), T(11))
        self.assertEqual(caught.exception.cause, lc.CAUSE_STALE_EVIDENCE)

        new_root_body = record(
            statement="spec-root",
            obj="mc-root",
            cert="cert-root-v2",
            assumptions=("assump-a",),
            created_at=T(12),
        )
        new_root = base.admit(new_root_body, T(13))
        self.assert_restored(base.life, dg("spec-root"), new_root, [base.root])
        self.assertEqual(base.life.state(base.root), lc.STATE_REVOKED)
        self.assertFalse(base.life.is_valid(base.root))
        self.assertFalse(base.life.is_valid(base.composed))
        self.assertTrue(base.life.is_valid(base.control))

    def test_06_changed_semantic_models(self):
        base = Base()
        result = base.life.invalidate_change(
            "semantics", "isa-v1", T(10), reason="ISA model changed"
        )
        self.assertIn(base.root, result["direct"])
        self.assertIn(base.composed, result["direct"])
        self.assertNotIn(base.control, result["affected"])
        self.assert_boundary(base.life, [base.root, base.composed], [base.control])

        new_root_body = record(
            statement="spec-root",
            obj="mc-root",
            cert="cert-root-v2",
            semantics="isa-v2",
            assumptions=("assump-a",),
            created_at=T(11),
        )
        new_root = base.admit(new_root_body, T(12))
        self.assert_restored(base.life, dg("spec-root"), new_root, [base.root])
        self.assertFalse(base.life.is_valid(base.composed))
        self.assertTrue(base.life.is_valid(base.control))

    def test_07_stale_evidence_is_never_restored(self):
        base = Base()
        base.life.invalidate_change("artifact", dg("mc-root"), T(10), reason="bytes changed")
        with self.assertRaises(lc.LifecycleError) as caught:
            base.life.check(base.root, lc.verdict_for(base.root_body), T(11))
        self.assertEqual(caught.exception.cause, lc.CAUSE_STALE_EVIDENCE)
        with self.assertRaises(lc.LifecycleError) as caught:
            base.life.admit(base.root, lc.admission_for(base.root_body), T(12))
        self.assertEqual(caught.exception.cause, lc.CAUSE_STALE_EVIDENCE)

        # A byte-identical resubmission under a new timestamp is still stale.
        stale_body = record(
            statement="spec-root",
            obj="mc-root",
            cert="cert-root",
            assumptions=("assump-a",),
            created_at=T(13),
        )
        stale = base.life.register(stale_body)
        self.assertNotEqual(stale, base.root)
        base.life.check(stale, lc.verdict_for(stale_body), T(14))
        with self.assertRaises(lc.LifecycleError) as caught:
            base.life.admit(stale, lc.admission_for(stale_body), T(15))
        self.assertEqual(caught.exception.cause, lc.CAUSE_STALE_EVIDENCE)
        self.assertNotIn(stale, base.life.valid_records())
        self.assert_boundary(base.life, [base.root, base.composed], [base.control])

        # Genuine new evidence (different object and certificate) restores.
        new_root_body = record(
            statement="spec-root",
            obj="mc-root-v2",
            cert="cert-root-v2",
            assumptions=("assump-a",),
            created_at=T(16),
        )
        new_root = base.admit(new_root_body, T(17))
        self.assert_restored(base.life, dg("spec-root"), new_root, [base.root, stale])
        self.assertFalse(base.life.is_valid(base.composed))
        self.assertTrue(base.life.is_valid(base.control))

    def test_08_incompatible_checker_versions(self):
        base = Base()
        result = base.life.invalidate_change(
            "checker", "checker-1", T(10), reason="checker version changed"
        )
        self.assertIn(base.root, result["direct"])
        self.assertIn(base.composed, result["direct"])
        self.assertNotIn(base.control, result["affected"])
        self.assert_boundary(base.life, [base.root, base.composed], [base.control])

        new_root_body = record(
            statement="spec-root",
            obj="mc-root",
            cert="cert-root-v2",
            checker="checker-2",
            assumptions=("assump-a",),
            created_at=T(11),
        )
        new_root = base.life.register(new_root_body)
        old_checker_verdict = lc.verdict_for(new_root_body)
        old_checker_verdict["checker"] = "checker-1"
        with self.assertRaises(lc.LifecycleError) as caught:
            base.life.check(new_root, old_checker_verdict, T(12))
        self.assertEqual(caught.exception.cause, lc.CAUSE_INCOMPATIBLE_CHECKER)
        base.life.check(new_root, lc.verdict_for(new_root_body), T(13))
        base.life.admit(new_root, lc.admission_for(new_root_body), T(14))
        self.assert_restored(base.life, dg("spec-root"), new_root, [base.root])
        self.assertFalse(base.life.is_valid(base.composed))
        self.assertTrue(base.life.is_valid(base.control))

    def test_09_malicious_evidence_substitution_is_refused(self):
        base = Base()
        base.life.invalidate(
            base.root, lc.CAUSE_MODIFIED_BYTES, "bytes modified", T(10)
        )
        # Same statement, different object/certificate.
        evil_body = record(
            statement="spec-root",
            obj="mc-evil",
            cert="cert-evil",
            assumptions=("assump-a",),
            created_at=T(11),
        )
        evil = base.life.register(evil_body)
        # Negative control: the old verdict names a different object and
        # certificate, so it cannot authorise the substituted evidence.
        with self.assertRaises(lc.LifecycleError) as caught:
            base.life.check(evil, lc.verdict_for(base.root_body), T(12))
        self.assertEqual(caught.exception.cause, lc.CAUSE_SUBSTITUTION)
        # It was never checked, so admission is refused too.
        with self.assertRaises(lc.LifecycleError) as caught:
            base.life.admit(evil, lc.admission_for(evil_body), T(13))
        self.assertEqual(caught.exception.cause, lc.CAUSE_INTERRUPTION)
        self.assertNotIn(evil, base.life.valid_records())
        self.assert_boundary(base.life, [base.root, base.composed], [base.control])

        genuine_body = record(
            statement="spec-root",
            obj="mc-root-v2",
            cert="cert-root-v2",
            assumptions=("assump-a",),
            created_at=T(14),
        )
        genuine = base.admit(genuine_body, T(15))
        self.assert_restored(base.life, dg("spec-root"), genuine, [base.root, evil])
        self.assertFalse(base.life.is_valid(base.composed))
        self.assertTrue(base.life.is_valid(base.control))

    def test_10_interrupted_verification_workflow(self):
        base = Base()
        base.life.invalidate_change("artifact", dg("mc-root"), T(10), reason="bytes changed")
        new_root_body = record(
            statement="spec-root",
            obj="mc-root-v2",
            cert="cert-root-v2",
            assumptions=("assump-a",),
            created_at=T(11),
        )
        new_root = base.register_checked(new_root_body, T(12))
        self.assertEqual(base.life.state(new_root), lc.STATE_CHECKED)
        self.assertFalse(base.life.is_valid(new_root))
        self.assertNotIn(new_root, base.life.valid_records())
        self.assertTrue(base.life.assurance(dg("spec-root"))["dirty"])
        self.assertNotIn(dg("spec-root"), base.life.restored_obligations())
        self.assert_boundary(base.life, [base.root, base.composed], [base.control])

        unstarted_body = record(
            statement="spec-unstarted",
            obj="mc-unstarted",
            cert="cert-unstarted",
            created_at=T(13),
        )
        unstarted = base.life.register(unstarted_body)
        with self.assertRaises(lc.LifecycleError) as caught:
            base.life.admit(unstarted, lc.admission_for(unstarted_body), T(14))
        self.assertEqual(caught.exception.cause, lc.CAUSE_INTERRUPTION)

        base.life.admit(new_root, lc.admission_for(new_root_body), T(15))
        self.assert_restored(base.life, dg("spec-root"), new_root, [base.root])
        self.assertFalse(base.life.is_valid(base.root))
        self.assertFalse(base.life.is_valid(base.composed))
        self.assertTrue(base.life.is_valid(base.control))

    def test_11_concurrent_artefact_modification(self):
        life = lc.Lifecycle()
        life.observe("mc-root", dg("mc-root"), T(0))
        root_body = record(
            statement="spec-root",
            obj="mc-root",
            cert="cert-root",
            assumptions=("assump-a",),
            artifact="mc-root",
            created_at=T(1),
        )
        root = life.register(root_body)
        life.check(root, lc.verdict_for(root_body), T(2))
        life.admit(root, lc.admission_for(root_body), T(3))
        composed_body = record(
            statement="spec-composed",
            obj="mc-composed",
            cert="cert-composed",
            dependencies=(root,),
            created_at=T(4),
        )
        composed = life.register(composed_body)
        life.check(composed, lc.verdict_for(composed_body), T(5))
        life.admit(composed, lc.admission_for(composed_body), T(6))
        control_body = record(
            statement="spec-control",
            obj="mc-control",
            cert="cert-control",
            semantics="isa-other",
            checker="checker-other",
            created_at=T(7),
        )
        control = life.register(control_body)
        life.check(control, lc.verdict_for(control_body), T(8))
        life.admit(control, lc.admission_for(control_body), T(9))

        # A concurrent writer changes the artefact.
        life.observe("mc-root", dg("mc-root-v2"), T(10))
        result = life.invalidate_change(
            "artifact",
            dg("mc-root"),
            T(11),
            cause=lc.CAUSE_CONCURRENT_MODIFICATION,
            reason="concurrent artefact write",
        )
        self.assertEqual(set(result["affected"]), {root, composed})
        self.assertIn(control, result["preserved"])
        self.assert_boundary(life, [root, composed], [control])

        stale_body = record(
            statement="spec-root",
            obj="mc-root",
            cert="cert-root",
            assumptions=("assump-a",),
            artifact="mc-root",
            created_at=T(12),
        )
        stale = life.register(stale_body)
        with self.assertRaises(lc.LifecycleError) as caught:
            life.check(stale, lc.verdict_for(stale_body), T(13))
        self.assertEqual(caught.exception.cause, lc.CAUSE_CONCURRENT_MODIFICATION)

        new_root_body = record(
            statement="spec-root",
            obj="mc-root-v2",
            cert="cert-root-v2",
            assumptions=("assump-a",),
            artifact="mc-root",
            created_at=T(14),
        )
        new_root = life.register(new_root_body)
        life.check(new_root, lc.verdict_for(new_root_body), T(15))
        life.admit(new_root, lc.admission_for(new_root_body), T(16))
        self.assert_restored(life, dg("spec-root"), new_root, [root, stale])
        self.assertFalse(life.is_valid(composed))
        self.assertTrue(life.is_valid(control))

    def test_12_transitive_dependency_invalidation(self):
        life = lc.Lifecycle()

        def build_admitted(body: dict, at: str) -> str:
            record_id = life.register(body)
            life.check(record_id, lc.verdict_for(body), at)
            life.admit(record_id, lc.admission_for(body), at)
            return record_id

        a_body = record(statement="spec-a", obj="mc-a", cert="cert-a", created_at=T(1))
        a = build_admitted(a_body, T(2))
        b_body = record(
            statement="spec-b", obj="mc-b", cert="cert-b", dependencies=(a,), created_at=T(3)
        )
        b = build_admitted(b_body, T(4))
        c_body = record(
            statement="spec-c", obj="mc-c", cert="cert-c", dependencies=(b,), created_at=T(5)
        )
        c = build_admitted(c_body, T(6))
        control_body = record(
            statement="spec-control",
            obj="mc-control",
            cert="cert-control",
            semantics="isa-other",
            checker="checker-other",
            created_at=T(7),
        )
        control = build_admitted(control_body, T(8))

        plan = life.plan_reverification("artifact", dg("mc-a"))
        self.assertEqual(set(plan["affected_records"]), {a, b, c})
        self.assertNotIn(control, plan["affected_records"])
        result = life.invalidate_change("artifact", dg("mc-a"), T(10), reason="root bytes changed")
        self.assertEqual(set(result["affected"]), {a, b, c})
        self.assert_boundary(life, [a, b, c], [control])
        self.assertEqual(
            set(life.dirty_obligations()),
            {dg("spec-a"), dg("spec-b"), dg("spec-c")},
        )

        # Rebuild in dependency order.  Admitting b2 before a2 must fail
        # because the dependency is only checked.
        a2_body = record(
            statement="spec-a", obj="mc-a-v2", cert="cert-a-v2", created_at=T(11)
        )
        a2 = life.register(a2_body)
        life.check(a2, lc.verdict_for(a2_body), T(12))
        b2_body = record(
            statement="spec-b",
            obj="mc-b-v2",
            cert="cert-b-v2",
            dependencies=(a2,),
            created_at=T(13),
        )
        b2 = life.register(b2_body)
        life.check(b2, lc.verdict_for(b2_body), T(14))
        with self.assertRaises(lc.LifecycleError) as caught:
            life.admit(b2, lc.admission_for(b2_body), T(15))
        self.assertEqual(caught.exception.cause, lc.CAUSE_CHANGED_DEPENDENCY)
        self.assertNotIn(b2, life.valid_records())

        life.admit(a2, lc.admission_for(a2_body), T(16))
        life.admit(b2, lc.admission_for(b2_body), T(17))
        c2_body = record(
            statement="spec-c",
            obj="mc-c-v2",
            cert="cert-c-v2",
            dependencies=(b2,),
            created_at=T(18),
        )
        c2 = life.register(c2_body)
        life.check(c2, lc.verdict_for(c2_body), T(19))
        life.admit(c2, lc.admission_for(c2_body), T(20))

        for obligation, new_record in (
            (dg("spec-a"), a2),
            (dg("spec-b"), b2),
            (dg("spec-c"), c2),
        ):
            self.assertIn(obligation, life.restored_obligations())
            self.assertTrue(life.assurance(obligation)["assured"])
        for old in (a, b, c):
            self.assertFalse(life.is_valid(old))
        self.assertTrue(life.is_valid(control))


if __name__ == "__main__":
    unittest.main()
