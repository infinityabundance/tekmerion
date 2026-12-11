#!/usr/bin/env python3
"""Dependency-aware continuous formal-assurance lifecycle (development only).

This module is **exploration-plane** tooling.  It is not imported by the
Tekmerion library, checker, compiler, emitter or any public API, it is not in
``Cargo.toml``, it is not in the crate include list, and it uses only the
Python 3 standard library.  It does **not** check proofs, run a kernel, call a
solver, or produce a theorem.  It records and enforces the *state* of evidence
that other tools produce.

Model
-----
Two immutable, content-addressed layers:

``EvidenceRecord``
    A submission.  It binds a statement digest, an object/artefact digest, a
    certificate digest, a semantics/model version, a checker version, an
    assumption set, a defeater set, dependency ids, a declared admission
    status, a supersession pointer, an optional logical artefact name, a
    caller-supplied timestamp, and a note.  Its id is the SHA-256 of the
    canonical JSON bytes.  The declared status is a *claim*; it never confers
    state.

``Event``
    An append-only lifecycle action: ``register``, ``check``, ``admit``,
    ``invalidate``, ``revoke``, ``supersede``, ``restore``, ``refusal``,
    ``change`` or ``observe``.  Each event is content-addressed by its own
    canonical bytes and carries a deterministic sequence number.  Current
    state is derived by replaying events, never by rewriting a record.

The effective state of a record is one of::

    constructed -> checked -> admitted
                            -> superseded / revoked / invalidated

``checked`` and ``admitted`` are distinct.  A record is promoted to
``checked`` only when a caller supplies a verdict whose statement, object,
certificate, semantics and checker all match the record.  Admission requires a
``checked`` record whose identity matches the recorded verdict *and* whose
dependencies are currently admitted.  A failed promotion is a structured
``refusal`` event with a cause class and a typed :class:`LifecycleError`.

Identity is not authenticity
----------------------------
SHA-256 provides content identity, not authenticity.  There is no signature
and no secret.  Anyone can recompute a digest.  The lifecycle refuses a
substituted record because its *content* differs from the record the verdict
or dependency names; it does not and cannot prove who produced the bytes.

Determinism
-----------
Every timestamp is supplied by the caller (``created_at``/``at``).  No wall
clock is read.  The same record bodies and the same sequence of calls with the
same timestamps produce the same record ids, event ids, topological order and
audit output.
"""

from __future__ import annotations

import hashlib
import json
import re
from typing import Any, Iterable, Sequence

# ---------------------------------------------------------------------------
# Schemas, states and cause classes
# ---------------------------------------------------------------------------

SCHEMA_RECORD = "tekmerion.assurance.evidence/v1"
SCHEMA_EVENT = "tekmerion.assurance.event/v1"

STATE_CONSTRUCTED = "constructed"
STATE_CHECKED = "checked"
STATE_ADMITTED = "admitted"
STATE_SUPERSEDED = "superseded"
STATE_REVOKED = "revoked"
STATE_INVALIDATED = "invalidated"

ACTIVE_STATES = (STATE_CONSTRUCTED, STATE_CHECKED, STATE_ADMITTED)
TERMINAL_STATES = (STATE_SUPERSEDED, STATE_REVOKED, STATE_INVALIDATED)
ALL_STATES = ACTIVE_STATES + TERMINAL_STATES
STATUS_STATES = ACTIVE_STATES

# The twelve failure cause classes named by the directive.  ``supersession``
# and ``illegal-transition`` are event/error codes, not cause classes.
CAUSE_MODIFIED_BYTES = "modified-bytes"
CAUSE_CHANGED_SPEC = "changed-specification"
CAUSE_CHANGED_DEPENDENCY = "changed-dependency"
CAUSE_INVALIDATED_ASSUMPTION = "invalidated-assumption"
CAUSE_REVOKED_CERTIFICATE = "revoked-certificate"
CAUSE_CHANGED_SEMANTICS = "changed-semantics"
CAUSE_STALE_EVIDENCE = "stale-evidence"
CAUSE_INCOMPATIBLE_CHECKER = "incompatible-checker"
CAUSE_SUBSTITUTION = "substitution"
CAUSE_INTERRUPTION = "interruption"
CAUSE_CONCURRENT_MODIFICATION = "concurrent-modification"
CAUSE_TRANSITIVE_INVALIDATION = "transitive-invalidation"

CAUSES = (
    CAUSE_MODIFIED_BYTES,
    CAUSE_CHANGED_SPEC,
    CAUSE_CHANGED_DEPENDENCY,
    CAUSE_INVALIDATED_ASSUMPTION,
    CAUSE_REVOKED_CERTIFICATE,
    CAUSE_CHANGED_SEMANTICS,
    CAUSE_STALE_EVIDENCE,
    CAUSE_INCOMPATIBLE_CHECKER,
    CAUSE_SUBSTITUTION,
    CAUSE_INTERRUPTION,
    CAUSE_CONCURRENT_MODIFICATION,
    CAUSE_TRANSITIVE_INVALIDATION,
)

# Typed error codes.  They are finer-grained than the cause classes.
CODE_INVALID_RECORD = "invalid-record"
CODE_UNKNOWN_RECORD = "unknown-record"
CODE_ILLEGAL_TRANSITION = "illegal-transition"
CODE_VERDICT_NOT_CHECKED = "verdict-not-checked"
CODE_VERDICT_MISMATCH = "verdict-mismatch"
CODE_SUBSTITUTION = "substitution"
CODE_INCOMPATIBLE_CHECKER = "incompatible-checker"
CODE_CHANGED_SEMANTICS = "changed-semantics"
CODE_STALE_EVIDENCE = "stale-evidence"
CODE_CONCURRENT_MODIFICATION = "concurrent-modification"
CODE_DEPENDENCY_NOT_ADMITTED = "dependency-not-admitted"
CODE_SUPERSESSION_POINTER = "supersession-pointer"
CODE_DEPENDENCY_CYCLE = "dependency-cycle"

IDENTITY_KEYS = (
    "statement_digest",
    "object_digest",
    "certificate_digest",
    "semantics",
    "checker",
)

_CHANGE_CAUSE = {
    "artifact": CAUSE_MODIFIED_BYTES,
    "statement": CAUSE_CHANGED_SPEC,
    "certificate": CAUSE_REVOKED_CERTIFICATE,
    "semantics": CAUSE_CHANGED_SEMANTICS,
    "checker": CAUSE_INCOMPATIBLE_CHECKER,
    "assumption": CAUSE_INVALIDATED_ASSUMPTION,
    "dependency": CAUSE_CHANGED_DEPENDENCY,
    "record": CAUSE_TRANSITIVE_INVALIDATION,
}

_CHANGE_KINDS = tuple(_CHANGE_CAUSE)

_HEX64 = re.compile(r"^[0-9a-f]{64}$")


class LifecycleError(Exception):
    """A typed refusal or an illegal transition.

    ``code`` is the machine-readable error kind.  ``cause`` is one of the
    twelve :data:`CAUSES` classes.  A refusal raised by the lifecycle is also
    appended to the event log as a structured ``refusal`` event, so the refusal
    is auditable and is not silently swallowed.
    """

    def __init__(
        self,
        code: str,
        cause: str,
        message: str,
        record: str | None = None,
        detail: dict | None = None,
    ) -> None:
        super().__init__(message)
        self.code = code
        self.cause = cause
        self.message = message
        self.record = record
        self.detail = detail or {}

    def as_failure(self) -> dict:
        return {
            "code": self.code,
            "cause": self.cause,
            "message": self.message,
            "record": self.record,
            "detail": dict(self.detail),
        }

    def __str__(self) -> str:  # pragma: no cover - cosmetic
        return f"{self.code} ({self.cause}): {self.message}"


# ---------------------------------------------------------------------------
# Canonical JSON, digests and validation
# ---------------------------------------------------------------------------


def canonical_bytes(body: dict) -> bytes:
    """The unique canonical serialisation used for every content address."""
    return json.dumps(
        body, sort_keys=True, separators=(",", ":"), ensure_ascii=False
    ).encode("utf-8")


def address(body: dict) -> str:
    """The content address of a record or event body."""
    return hashlib.sha256(canonical_bytes(body)).hexdigest()


def digest_text(text: str) -> str:
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def digest_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def _require_hex(value: Any, name: str) -> None:
    if not isinstance(value, str) or not _HEX64.match(value):
        raise LifecycleError(
            CODE_INVALID_RECORD,
            CAUSE_SUBSTITUTION,
            f"{name} must be a lowercase 64-hex digest",
        )


def _str_list(values: Iterable[str] | None, name: str) -> list[str]:
    if values is None:
        return []
    out: list[str] = []
    for value in values:
        if not isinstance(value, str) or not value:
            raise LifecycleError(
                CODE_INVALID_RECORD,
                CAUSE_SUBSTITUTION,
                f"{name} entries must be non-empty strings",
            )
        out.append(value)
    return sorted(set(out))


def make_record(
    *,
    statement_digest: str,
    object_digest: str,
    certificate_digest: str,
    semantics: str,
    checker: str,
    assumptions: Iterable[str] | None = (),
    defeaters: Iterable[str] | None = (),
    dependencies: Iterable[str] | None = (),
    declared_status: str = STATE_CONSTRUCTED,
    supersedes: str | None = None,
    artifact: str | None = None,
    created_at: str,
    note: str = "",
) -> dict:
    """Build a validated, canonical evidence-record body.

    The declared status is a claim only.  The effective state starts at
    ``constructed`` and can be advanced only by check/admit events backed by
    supplied verdicts.
    """
    body = {
        "schema": SCHEMA_RECORD,
        "statement_digest": statement_digest,
        "object_digest": object_digest,
        "certificate_digest": certificate_digest,
        "semantics": semantics,
        "checker": checker,
        "assumptions": _str_list(assumptions, "assumptions"),
        "defeaters": _str_list(defeaters, "defeaters"),
        "dependencies": _str_list(dependencies, "dependencies"),
        "declared_status": declared_status,
        "supersedes": supersedes,
        "artifact": artifact,
        "created_at": created_at,
        "note": note,
    }
    validate_record(body)
    return body


def validate_record(body: dict) -> None:
    if not isinstance(body, dict):
        raise LifecycleError(CODE_INVALID_RECORD, CAUSE_SUBSTITUTION, "record body must be a mapping")
    if body.get("schema") != SCHEMA_RECORD:
        raise LifecycleError(CODE_INVALID_RECORD, CAUSE_SUBSTITUTION, f"record schema must be {SCHEMA_RECORD}")
    for key in ("statement_digest", "object_digest", "certificate_digest"):
        _require_hex(body.get(key), key)
    for key in ("semantics", "checker", "created_at"):
        if not isinstance(body.get(key), str) or not body[key]:
            raise LifecycleError(
                CODE_INVALID_RECORD, CAUSE_SUBSTITUTION, f"{key} must be a non-empty string"
            )
    for key in ("assumptions", "defeaters", "dependencies"):
        values = body.get(key)
        if not isinstance(values, list) or values != sorted(set(values)):
            raise LifecycleError(
                CODE_INVALID_RECORD,
                CAUSE_SUBSTITUTION,
                f"{key} must be a sorted, duplicate-free list",
            )
        for value in values:
            if not isinstance(value, str) or not value:
                raise LifecycleError(
                    CODE_INVALID_RECORD, CAUSE_SUBSTITUTION, f"{key} entries must be strings"
                )
    for dep in body["dependencies"]:
        _require_hex(dep, "dependency id")
    if body.get("declared_status") not in STATUS_STATES:
        raise LifecycleError(
            CODE_INVALID_RECORD,
            CAUSE_SUBSTITUTION,
            f"declared_status must be one of {STATUS_STATES}",
        )
    supersedes = body.get("supersedes")
    if supersedes is not None:
        _require_hex(supersedes, "supersedes")
    artifact = body.get("artifact")
    if artifact is not None and (not isinstance(artifact, str) or not artifact):
        raise LifecycleError(
            CODE_INVALID_RECORD, CAUSE_SUBSTITUTION, "artifact must be a non-empty string or null"
        )
    if not isinstance(body.get("note"), str):
        raise LifecycleError(CODE_INVALID_RECORD, CAUSE_SUBSTITUTION, "note must be a string")


def evidence_fingerprint(record: dict) -> tuple:
    """The evidence content that must change for a re-verification to count.

    The caller-supplied timestamp, the administrative supersession pointer and
    the declared status are deliberately excluded: they do not change what was
    verified.  Everything that binds the verification does.
    """
    return (
        record["statement_digest"],
        record["object_digest"],
        record["certificate_digest"],
        record["semantics"],
        record["checker"],
        tuple(record["assumptions"]),
        tuple(record["defeaters"]),
        tuple(record["dependencies"]),
    )


def verdict_for(record: dict, outcome: str = "checked") -> dict:
    """Build a verdict identity for a record (a convenience for callers)."""
    verdict = {key: record[key] for key in IDENTITY_KEYS}
    verdict["outcome"] = outcome
    return verdict


def admission_for(record: dict) -> dict:
    """Build an admission identity for a record (a convenience for callers)."""
    return {key: record[key] for key in IDENTITY_KEYS}


# ---------------------------------------------------------------------------
# Dependency graph
# ---------------------------------------------------------------------------


class DependencyGraph:
    """A deterministic graph over evidence records and assumption nodes.

    Edges are stored prerequisite -> dependent.  A record depends on each of
    its dependency records and on a node ``assumption:<id>`` for each
    assumption.  Cycles are reported, never silently accepted.
    """

    ASSUMPTION_PREFIX = "assumption:"

    def __init__(self, records: dict[str, dict]) -> None:
        self.records = dict(records)
        self.nodes: set[str] = set(records)
        self.edges: dict[str, set[str]] = {rid: set() for rid in records}
        for rid, record in records.items():
            for dep in record["dependencies"]:
                if dep not in records:
                    raise LifecycleError(
                        CODE_UNKNOWN_RECORD,
                        CAUSE_CHANGED_DEPENDENCY,
                        f"record {rid} names unknown dependency {dep}",
                        record=rid,
                    )
                self.edges.setdefault(dep, set()).add(rid)
            for assumption in record["assumptions"]:
                node = self.ASSUMPTION_PREFIX + assumption
                self.nodes.add(node)
                self.edges.setdefault(node, set()).add(rid)
        for node in self.nodes:
            self.edges.setdefault(node, set())

    def topological_order(self) -> list[str]:
        """A deterministic order with every prerequisite before its dependents."""
        indegree = {node: 0 for node in self.nodes}
        for _, dependents in self.edges.items():
            for dependent in dependents:
                indegree[dependent] += 1
        ready = sorted(node for node, degree in indegree.items() if degree == 0)
        order: list[str] = []
        while ready:
            node = ready.pop(0)
            order.append(node)
            newly_ready: list[str] = []
            for dependent in sorted(self.edges.get(node, ())):
                indegree[dependent] -= 1
                if indegree[dependent] == 0:
                    newly_ready.append(dependent)
            if newly_ready:
                ready.extend(newly_ready)
                ready.sort()
        if len(order) != len(self.nodes):
            stuck = sorted(node for node, degree in indegree.items() if degree > 0)
            raise LifecycleError(
                CODE_DEPENDENCY_CYCLE,
                CAUSE_TRANSITIVE_INVALIDATION,
                f"dependency cycle among {stuck}",
            )
        return order

    def dependents(self, node: str) -> list[str]:
        """All transitive dependents of ``node`` (reverse reachability)."""
        seen: set[str] = set()
        stack = [node]
        while stack:
            current = stack.pop()
            for dependent in self.edges.get(current, ()):
                if dependent not in seen and dependent != node:
                    seen.add(dependent)
                    stack.append(dependent)
        return sorted(seen)

    def prerequisites(self, node: str) -> list[str]:
        """All transitive prerequisites of ``node`` (forward reachability)."""
        reverse: dict[str, set[str]] = {n: set() for n in self.nodes}
        for source, dependents in self.edges.items():
            for dependent in dependents:
                reverse.setdefault(dependent, set()).add(source)
        seen: set[str] = set()
        stack = [node]
        while stack:
            current = stack.pop()
            for prerequisite in reverse.get(current, ()):
                if prerequisite not in seen and prerequisite != node:
                    seen.add(prerequisite)
                    stack.append(prerequisite)
        return sorted(seen)


# ---------------------------------------------------------------------------
# Replay result
# ---------------------------------------------------------------------------


class Snapshot:
    """The state reconstructed from an event sequence, up to a sequence point."""

    def __init__(
        self,
        records: dict[str, dict],
        events: list[dict],
        states: dict[str, str],
        superseded_by: dict[str, str],
        reasons: dict[str, list[dict]],
        histories: dict[str, list[dict]],
        was_admitted: dict[str, bool],
        checked_seq: dict[str, int],
        admitted_seq: dict[str, int],
        invalidated_seq: dict[str, int],
        revoked_seq: dict[str, int],
        superseded_seq: dict[str, int],
        check_identity: dict[str, dict],
        restorations: list[dict],
        failures: list[dict],
        registry: dict[str, str],
    ) -> None:
        self.records = records
        self.events = events
        self.states = states
        self.superseded_by = superseded_by
        self.reasons = reasons
        self.histories = histories
        self.was_admitted = was_admitted
        self.checked_seq = checked_seq
        self.admitted_seq = admitted_seq
        self.invalidated_seq = invalidated_seq
        self.revoked_seq = revoked_seq
        self.superseded_seq = superseded_seq
        self.check_identity = check_identity
        self.restorations = restorations
        self.failures = failures
        self.registry = registry

    # -- basic queries ------------------------------------------------------

    def state(self, record_id: str) -> str:
        if record_id not in self.records:
            raise LifecycleError(
                CODE_UNKNOWN_RECORD, CAUSE_STALE_EVIDENCE, f"unknown evidence record {record_id}"
            )
        return self.states[record_id]

    def is_valid(self, record_id: str) -> bool:
        """Current validity means *admitted now*, never was-admitted-once."""
        return self.states.get(record_id) == STATE_ADMITTED

    def valid_records(self) -> list[str]:
        return sorted(rid for rid, state in self.states.items() if state == STATE_ADMITTED)

    def stale_records(self) -> list[str]:
        """Records that were admitted once and are no longer admitted."""
        return sorted(
            rid
            for rid, state in self.states.items()
            if self.was_admitted.get(rid) and state != STATE_ADMITTED
        )

    def obligation_of(self, record_id: str) -> str:
        return self.records[record_id]["statement_digest"]

    def _lost_seq(self, record_id: str) -> int | None:
        values = [
            self.invalidated_seq.get(record_id),
            self.revoked_seq.get(record_id),
            self.superseded_seq.get(record_id),
        ]
        present = [value for value in values if value is not None]
        return max(present) if present else None

    def _invalid_lost_seq(self, record_id: str) -> int | None:
        values = [
            self.invalidated_seq.get(record_id),
            self.revoked_seq.get(record_id),
        ]
        present = [value for value in values if value is not None]
        return max(present) if present else None

    def assurance(self, obligation: str) -> dict:
        """Assurance status for one statement obligation.

        ``assured``   an admitted, currently-active record exists.
        ``dirty``     a previously admitted record was invalidated, revoked or
                      superseded, and no admitted replacement exists.
        ``restored``  assurance is present, and it comes from evidence
                      admitted after the invalidating/revoking event.
        """
        admitted: list[str] = []
        lost: list[str] = []
        invalid_lost: list[str] = []
        superseded_lost: list[str] = []
        for record_id, record in self.records.items():
            if record["statement_digest"] != obligation:
                continue
            state = self.states[record_id]
            if state == STATE_ADMITTED:
                admitted.append(record_id)
            if self.was_admitted.get(record_id) and state in TERMINAL_STATES:
                lost.append(record_id)
                if state == STATE_SUPERSEDED:
                    superseded_lost.append(record_id)
                else:
                    invalid_lost.append(record_id)
        invalid_seq = max(
            (self._invalid_lost_seq(rid) or 0 for rid in invalid_lost), default=0
        ) or None
        assured = bool(admitted)
        dirty = bool(lost) and not assured
        restored = bool(
            assured
            and invalid_seq is not None
            and any(self.admitted_seq.get(rid, -1) > invalid_seq for rid in admitted)
        )
        return {
            "obligation": obligation,
            "assured": assured,
            "dirty": dirty,
            "restored": restored,
            "valid_records": sorted(admitted),
            "lost_records": sorted(lost),
            "invalid_lost_records": sorted(invalid_lost),
            "superseded_lost_records": sorted(superseded_lost),
            "invalid_lost_seq": invalid_seq,
            "dirty_seq": max((self._lost_seq(rid) or 0 for rid in lost), default=0) or None,
        }

    def dirty_obligations(self) -> list[str]:
        obligations = sorted({rec["statement_digest"] for rec in self.records.values()})
        return [obl for obl in obligations if self.assurance(obl)["dirty"]]

    def restored_obligations(self) -> list[str]:
        restored: set[str] = set()
        for restoration in self.restorations:
            obligation = restoration["obligation"]
            if self.assurance(obligation)["assured"]:
                restored.add(obligation)
        return sorted(restored)

    def why(self, record_id: str) -> list[dict]:
        return list(self.reasons.get(record_id, ()))

    def audit_rows(self) -> list[dict]:
        rows = []
        for record_id in sorted(self.records):
            record = self.records[record_id]
            rows.append(
                {
                    "record": record_id,
                    "state": self.states[record_id],
                    "obligation": record["statement_digest"],
                    "object": record["object_digest"],
                    "certificate": record["certificate_digest"],
                    "checker": record["checker"],
                    "semantics": record["semantics"],
                    "superseded_by": self.superseded_by.get(record_id),
                    "reasons": self.why(record_id),
                }
            )
        return rows


def _identity_problem(record: dict, identity: dict) -> tuple[str, str, str] | None:
    """Return the first typed binding problem between an identity and a record."""
    if identity.get("checker") != record["checker"]:
        return (CODE_INCOMPATIBLE_CHECKER, CAUSE_INCOMPATIBLE_CHECKER, "checker version mismatch")
    if identity.get("semantics") != record["semantics"]:
        return (CODE_CHANGED_SEMANTICS, CAUSE_CHANGED_SEMANTICS, "semantics/model version mismatch")
    for key in ("object_digest", "certificate_digest", "statement_digest"):
        if identity.get(key) != record[key]:
            return (CODE_SUBSTITUTION, CAUSE_SUBSTITUTION, f"{key} mismatch")
    return None


def replay(events: Sequence[dict], upto: int | None = None) -> Snapshot:
    """Reconstruct the lifecycle state from an event sequence.

    ``events`` must be in increasing ``seq`` order.  A register event embeds its
    record body, so the sequence alone is sufficient to reconstruct the state
    at any point.  Illegal transitions in a supplied sequence are refused with
    a typed error rather than silently applied.
    """
    selected: list[dict] = []
    last_seq = 0
    for event in events:
        if not isinstance(event, dict) or not isinstance(event.get("seq"), int):
            raise LifecycleError(CODE_INVALID_RECORD, CAUSE_SUBSTITUTION, "event lacks an integer seq")
        seq = event["seq"]
        if seq <= last_seq:
            raise LifecycleError(
                CODE_INVALID_RECORD, CAUSE_SUBSTITUTION, "event sequence is not strictly increasing"
            )
        last_seq = seq
        if upto is None or seq <= upto:
            selected.append(event)

    records: dict[str, dict] = {}
    states: dict[str, str] = {}
    superseded_by: dict[str, str] = {}
    reasons: dict[str, list[dict]] = {}
    histories: dict[str, list[dict]] = {}
    was_admitted: dict[str, bool] = {}
    checked_seq: dict[str, int] = {}
    admitted_seq: dict[str, int] = {}
    invalidated_seq: dict[str, int] = {}
    revoked_seq: dict[str, int] = {}
    superseded_seq: dict[str, int] = {}
    check_identity: dict[str, dict] = {}
    restorations: list[dict] = []
    failures: list[dict] = []
    registry: dict[str, str] = {}

    def require(record_id: Any) -> str:
        if not isinstance(record_id, str) or record_id not in records:
            raise LifecycleError(
                CODE_UNKNOWN_RECORD,
                CAUSE_STALE_EVIDENCE,
                f"event names unknown record {record_id}",
                record=record_id if isinstance(record_id, str) else None,
            )
        return record_id

    def note(record_id: str, event: dict) -> None:
        if record_id in histories:
            histories[record_id].append(
                {
                    "seq": event["seq"],
                    "kind": event["kind"],
                    "cause": event.get("cause"),
                    "reason": event.get("reason", ""),
                    "event": event.get("id"),
                }
            )

    for event in selected:
        kind = event.get("kind")
        seq = event["seq"]
        record_id = event.get("record")
        identity = event.get("identity") or {}
        if kind == "register":
            body = event.get("record_body")
            if not isinstance(body, dict):
                raise LifecycleError(CODE_INVALID_RECORD, CAUSE_SUBSTITUTION, "register event lacks a record body")
            validate_record(body)
            expected = address(body)
            if record_id != expected:
                raise LifecycleError(
                    CODE_INVALID_RECORD,
                    CAUSE_SUBSTITUTION,
                    "register event record id does not match its body",
                    record=record_id,
                )
            if record_id in records:
                raise LifecycleError(
                    CODE_INVALID_RECORD, CAUSE_SUBSTITUTION, "record registered twice", record=record_id
                )
            records[record_id] = body
            states[record_id] = STATE_CONSTRUCTED
            was_admitted[record_id] = False
            histories[record_id] = []
            note(record_id, event)
        elif kind == "check":
            rid = require(record_id)
            if states[rid] != STATE_CONSTRUCTED:
                raise LifecycleError(
                    CODE_ILLEGAL_TRANSITION,
                    CAUSE_STALE_EVIDENCE if states[rid] in TERMINAL_STATES else CAUSE_INTERRUPTION,
                    f"replay: check on a {states[rid]} record",
                    record=rid,
                )
            if identity.get("outcome") != "checked":
                raise LifecycleError(
                    CODE_VERDICT_NOT_CHECKED, CAUSE_INTERRUPTION, "replay: verdict not checked"
                )
            problem = _identity_problem(records[rid], identity)
            if problem is not None:
                raise LifecycleError(problem[0], problem[1], "replay: " + problem[2], record=rid)
            artifact = records[rid].get("artifact")
            if artifact and artifact in registry:
                observed = identity.get("observed_artifact_digest")
                if observed is not None and observed != registry[artifact]:
                    raise LifecycleError(
                        CODE_CONCURRENT_MODIFICATION,
                        CAUSE_CONCURRENT_MODIFICATION,
                        "replay: verdict observed a different artifact",
                        record=rid,
                    )
                if registry[artifact] != records[rid]["object_digest"]:
                    raise LifecycleError(
                        CODE_CONCURRENT_MODIFICATION,
                        CAUSE_CONCURRENT_MODIFICATION,
                        "replay: artifact no longer matches the evidence",
                        record=rid,
                    )
            states[rid] = STATE_CHECKED
            checked_seq[rid] = seq
            check_identity[rid] = dict(identity)
            note(rid, event)
        elif kind == "admit":
            rid = require(record_id)
            if states[rid] == STATE_CONSTRUCTED:
                raise LifecycleError(
                    CODE_ILLEGAL_TRANSITION, CAUSE_INTERRUPTION, "replay: admission without a check", record=rid
                )
            if states[rid] != STATE_CHECKED:
                raise LifecycleError(
                    CODE_ILLEGAL_TRANSITION,
                    CAUSE_STALE_EVIDENCE if states[rid] in TERMINAL_STATES else CAUSE_INTERRUPTION,
                    f"replay: admission on a {states[rid]} record",
                    record=rid,
                )
            problem = _identity_problem(records[rid], identity)
            if problem is not None:
                raise LifecycleError(problem[0], problem[1], "replay: " + problem[2], record=rid)
            checked = check_identity.get(rid)
            if checked is None:
                raise LifecycleError(CODE_ILLEGAL_TRANSITION, CAUSE_INTERRUPTION, "replay: no verdict", record=rid)
            for key in IDENTITY_KEYS:
                if identity.get(key) != checked.get(key):
                    raise LifecycleError(
                        CODE_SUBSTITUTION,
                        CAUSE_SUBSTITUTION,
                        f"replay: admission {key} differs from the checked verdict",
                        record=rid,
                    )
            artifact = records[rid].get("artifact")
            if artifact and artifact in registry and registry[artifact] != records[rid]["object_digest"]:
                raise LifecycleError(
                    CODE_CONCURRENT_MODIFICATION,
                    CAUSE_CONCURRENT_MODIFICATION,
                    "replay: artifact no longer matches the evidence",
                    record=rid,
                )
            for dep in records[rid]["dependencies"]:
                if states.get(dep) != STATE_ADMITTED:
                    raise LifecycleError(
                        CODE_DEPENDENCY_NOT_ADMITTED,
                        CAUSE_CHANGED_DEPENDENCY,
                        f"replay: dependency {dep} is not admitted",
                        record=rid,
                    )
            states[rid] = STATE_ADMITTED
            admitted_seq[rid] = seq
            was_admitted[rid] = True
            note(rid, event)
        elif kind == "invalidate":
            rid = require(record_id)
            if states[rid] not in ACTIVE_STATES:
                raise LifecycleError(
                    CODE_ILLEGAL_TRANSITION,
                    CAUSE_STALE_EVIDENCE,
                    f"replay: cannot invalidate a {states[rid]} record",
                    record=rid,
                )
            states[rid] = STATE_INVALIDATED
            invalidated_seq[rid] = seq
            reasons.setdefault(rid, []).append(
                {
                    "kind": "invalidate",
                    "cause": event.get("cause"),
                    "reason": event.get("reason", ""),
                    "seq": seq,
                    "event": event.get("id"),
                }
            )
            note(rid, event)
        elif kind == "revoke":
            rid = require(record_id)
            if states[rid] == STATE_REVOKED:
                raise LifecycleError(CODE_ILLEGAL_TRANSITION, CAUSE_STALE_EVIDENCE, "replay: already revoked", record=rid)
            states[rid] = STATE_REVOKED
            revoked_seq[rid] = seq
            reasons.setdefault(rid, []).append(
                {
                    "kind": "revoke",
                    "cause": event.get("cause"),
                    "reason": event.get("reason", ""),
                    "seq": seq,
                    "event": event.get("id"),
                }
            )
            note(rid, event)
        elif kind == "supersede":
            rid = require(record_id)
            if states[rid] not in ACTIVE_STATES:
                raise LifecycleError(
                    CODE_ILLEGAL_TRANSITION,
                    CAUSE_STALE_EVIDENCE,
                    f"replay: cannot supersede a {states[rid]} record",
                    record=rid,
                )
            replacement = identity.get("superseded_by")
            if not isinstance(replacement, str) or replacement not in records:
                raise LifecycleError(
                    CODE_SUPERSESSION_POINTER,
                    CAUSE_SUBSTITUTION,
                    "replay: supersession names an unknown replacement",
                    record=rid,
                )
            if records[replacement].get("supersedes") != rid:
                raise LifecycleError(
                    CODE_SUPERSESSION_POINTER,
                    CAUSE_SUBSTITUTION,
                    "replay: replacement does not point at the superseded record",
                    record=rid,
                )
            if rid in records[replacement]["dependencies"]:
                raise LifecycleError(
                    CODE_SUPERSESSION_POINTER,
                    CAUSE_CHANGED_DEPENDENCY,
                    "replay: replacement depends on the record it supersedes",
                    record=rid,
                )
            states[rid] = STATE_SUPERSEDED
            superseded_by[rid] = replacement
            superseded_seq[rid] = seq
            reasons.setdefault(rid, []).append(
                {
                    "kind": "supersede",
                    "cause": "supersession",
                    "reason": event.get("reason", ""),
                    "seq": seq,
                    "event": event.get("id"),
                    "superseded_by": replacement,
                }
            )
            note(rid, event)
        elif kind == "restore":
            rid = require(record_id)
            if states[rid] != STATE_ADMITTED:
                raise LifecycleError(
                    CODE_ILLEGAL_TRANSITION,
                    CAUSE_STALE_EVIDENCE,
                    "replay: restoration names a record that is not admitted",
                    record=rid,
                )
            restorations.append(
                {
                    "seq": seq,
                    "record": rid,
                    "obligation": records[rid]["statement_digest"],
                    "related": list(event.get("related") or ()),
                    "reason": event.get("reason", ""),
                    "event": event.get("id"),
                }
            )
            note(rid, event)
        elif kind == "refusal":
            failure = {
                "seq": seq,
                "code": identity.get("code"),
                "cause": event.get("cause"),
                "message": event.get("reason", ""),
                "record": record_id,
                "detail": dict(identity.get("detail") or {}),
                "event": event.get("id"),
            }
            failures.append(failure)
            if isinstance(record_id, str):
                note(record_id, event)
        elif kind == "change":
            if isinstance(record_id, str) and record_id in records:
                note(record_id, event)
        elif kind == "observe":
            artifact = identity.get("artifact")
            digest = identity.get("digest")
            if isinstance(artifact, str) and isinstance(digest, str):
                registry[artifact] = digest
        else:
            raise LifecycleError(
                CODE_INVALID_RECORD, CAUSE_SUBSTITUTION, f"unknown event kind {kind!r}"
            )

    return Snapshot(
        records=records,
        events=selected,
        states=states,
        superseded_by=superseded_by,
        reasons=reasons,
        histories=histories,
        was_admitted=was_admitted,
        checked_seq=checked_seq,
        admitted_seq=admitted_seq,
        invalidated_seq=invalidated_seq,
        revoked_seq=revoked_seq,
        superseded_seq=superseded_seq,
        check_identity=check_identity,
        restorations=restorations,
        failures=failures,
        registry=registry,
    )


# ---------------------------------------------------------------------------
# Lifecycle
# ---------------------------------------------------------------------------


class Lifecycle:
    """Append-only, content-addressed evidence lifecycle."""

    def __init__(self) -> None:
        self._records: dict[str, dict] = {}
        self._events: list[dict] = []
        self._seq = 0
        self._registry: dict[str, str] = {}
        self._snapshot: Snapshot | None = None

    # -- internals ----------------------------------------------------------

    def _append(
        self,
        kind: str,
        at: str,
        *,
        record: str | None = None,
        cause: str | None = None,
        reason: str = "",
        related: Iterable[str] | None = (),
        identity: dict | None = None,
        record_body: dict | None = None,
    ) -> str:
        self._seq += 1
        body: dict[str, Any] = {
            "schema": SCHEMA_EVENT,
            "seq": self._seq,
            "kind": kind,
            "at": at,
            "record": record,
            "cause": cause,
            "reason": reason,
            "related": sorted(set(related or ())),
            "identity": dict(identity or {}),
        }
        if record_body is not None:
            body["record_body"] = record_body
        event_id = address(body)
        self._events.append({"id": event_id, **body})
        self._snapshot = None
        return event_id

    def _refuse(
        self,
        code: str,
        cause: str,
        message: str,
        *,
        at: str,
        record: str | None = None,
        detail: dict | None = None,
    ) -> None:
        self._append(
            "refusal",
            at,
            record=record,
            cause=cause,
            reason=message,
            identity={"code": code, "detail": dict(detail or {})},
        )
        raise LifecycleError(code, cause, message, record=record, detail=detail)

    def _require(self, record_id: str, at: str) -> dict:
        if record_id not in self._records:
            self._refuse(
                CODE_UNKNOWN_RECORD,
                CAUSE_STALE_EVIDENCE,
                f"unknown evidence record {record_id}",
                at=at,
                record=record_id,
            )
        return self._records[record_id]

    def _check_concurrency(self, record: dict, record_id: str, at: str, phase: str) -> None:
        artifact = record.get("artifact")
        if not artifact:
            return
        current = self._registry.get(artifact)
        if current is None:
            return
        if current != record["object_digest"]:
            self._refuse(
                CODE_CONCURRENT_MODIFICATION,
                CAUSE_CONCURRENT_MODIFICATION,
                "the artefact changed after the evidence was bound to it",
                at=at,
                record=record_id,
                detail={
                    "phase": phase,
                    "artifact": artifact,
                    "evidence": record["object_digest"],
                    "observed": current,
                },
            )

    # -- registration -------------------------------------------------------

    def register(self, body: dict) -> str:
        """Register an evidence-record body and return its content id.

        Registration is idempotent for identical bytes.  It does not confer
        ``checked`` or ``admitted`` state.
        """
        validate_record(body)
        record_id = address(body)
        if record_id in self._records:
            return record_id
        for dep in body["dependencies"]:
            if dep not in self._records:
                self._refuse(
                    CODE_UNKNOWN_RECORD,
                    CAUSE_CHANGED_DEPENDENCY,
                    f"record names unknown dependency {dep}",
                    at=body["created_at"],
                    record=record_id,
                    detail={"dependency": dep},
                )
        trial = dict(self._records)
        trial[record_id] = body
        try:
            DependencyGraph(trial).topological_order()
        except LifecycleError as exc:
            self._refuse(
                exc.code,
                exc.cause,
                exc.message,
                at=body["created_at"],
                record=record_id,
                detail=exc.detail,
            )
        self._records[record_id] = body
        self._append(
            "register",
            body["created_at"],
            record=record_id,
            reason=body.get("note", ""),
            record_body=body,
        )
        return record_id

    # -- transitions --------------------------------------------------------

    def check(self, record_id: str, verdict: dict, at: str) -> str:
        """Promote ``constructed`` -> ``checked`` using a supplied verdict."""
        record = self._require(record_id, at)
        snapshot = self.snapshot()
        state = snapshot.states[record_id]
        if state != STATE_CONSTRUCTED:
            cause = CAUSE_STALE_EVIDENCE if state in TERMINAL_STATES else CAUSE_INTERRUPTION
            self._refuse(
                CODE_ILLEGAL_TRANSITION,
                cause,
                f"checking requires a constructed record, this one is {state}",
                at=at,
                record=record_id,
                detail={"from": state, "to": STATE_CHECKED},
            )
        if verdict.get("outcome") != "checked":
            self._refuse(
                CODE_VERDICT_NOT_CHECKED,
                CAUSE_INTERRUPTION,
                "the supplied verdict did not report a completed check",
                at=at,
                record=record_id,
                detail={"outcome": verdict.get("outcome")},
            )
        problem = _identity_problem(record, verdict)
        if problem is not None:
            self._refuse(problem[0], problem[1], problem[2], at=at, record=record_id, detail={"phase": "check"})
        self._check_concurrency(record, record_id, at, "check")
        identity = {key: verdict.get(key) for key in IDENTITY_KEYS}
        identity["outcome"] = "checked"
        artifact = record.get("artifact")
        if artifact and artifact in self._registry:
            identity["observed_artifact_digest"] = self._registry[artifact]
        return self._append("check", at, record=record_id, identity=identity)

    def admit(self, record_id: str, admission: dict | None, at: str) -> str:
        """Promote ``checked`` -> ``admitted``.

        Requires a checked record, matching statement/object/certificate/
        semantics/checker on both the record and the recorded verdict, admitted
        dependencies, and (when the artefact is tracked) an artefact digest
        equal to the evidence.  A re-submission whose evidence fingerprint is
        identical to an invalidated or revoked record is refused as stale.
        """
        record = self._require(record_id, at)
        snapshot = self.snapshot()
        state = snapshot.states[record_id]
        if state == STATE_CONSTRUCTED:
            self._refuse(
                CODE_ILLEGAL_TRANSITION,
                CAUSE_INTERRUPTION,
                "admission requires a completed check first",
                at=at,
                record=record_id,
                detail={"from": state, "to": STATE_ADMITTED},
            )
        if state in TERMINAL_STATES:
            self._refuse(
                CODE_STALE_EVIDENCE,
                CAUSE_STALE_EVIDENCE,
                f"cannot admit a {state} record; stale evidence is not restored",
                at=at,
                record=record_id,
                detail={"from": state},
            )
        if state != STATE_CHECKED:
            self._refuse(
                CODE_ILLEGAL_TRANSITION,
                CAUSE_INTERRUPTION,
                f"admission requires a checked record, this one is {state}",
                at=at,
                record=record_id,
                detail={"from": state, "to": STATE_ADMITTED},
            )
        if admission is None:
            admission = dict(snapshot.check_identity.get(record_id) or {})
        problem = _identity_problem(record, admission)
        if problem is not None:
            self._refuse(problem[0], problem[1], problem[2], at=at, record=record_id, detail={"phase": "admission"})
        checked = snapshot.check_identity.get(record_id)
        if checked is None:
            self._refuse(
                CODE_ILLEGAL_TRANSITION,
                CAUSE_INTERRUPTION,
                "no recorded verdict exists for this record",
                at=at,
                record=record_id,
            )
        for key in IDENTITY_KEYS:
            if admission.get(key) != checked.get(key):
                self._refuse(
                    CODE_SUBSTITUTION,
                    CAUSE_SUBSTITUTION,
                    f"admission {key} differs from the checked verdict",
                    at=at,
                    record=record_id,
                    detail={"key": key},
                )
        self._check_concurrency(record, record_id, at, "admission")
        for dep in record["dependencies"]:
            if snapshot.states.get(dep) != STATE_ADMITTED:
                self._refuse(
                    CODE_DEPENDENCY_NOT_ADMITTED,
                    CAUSE_CHANGED_DEPENDENCY,
                    f"dependency {dep} is not admitted",
                    at=at,
                    record=record_id,
                    detail={"dependency": dep, "state": snapshot.states.get(dep)},
                )
        obligation = record["statement_digest"]
        info_before = snapshot.assurance(obligation)
        if info_before["dirty"]:
            fingerprint = evidence_fingerprint(record)
            for lost in info_before["invalid_lost_records"]:
                if evidence_fingerprint(self._records[lost]) == fingerprint:
                    self._refuse(
                        CODE_STALE_EVIDENCE,
                        CAUSE_STALE_EVIDENCE,
                        "resubmitted evidence is identical to invalidated evidence",
                        at=at,
                        record=record_id,
                        detail={"lost": lost},
                    )
        identity = {key: admission.get(key) for key in IDENTITY_KEYS}
        identity["outcome"] = "checked"
        artifact = record.get("artifact")
        if artifact and artifact in self._registry:
            identity["observed_artifact_digest"] = self._registry[artifact]
        event_id = self._append("admit", at, record=record_id, identity=identity)
        if info_before["dirty"] and info_before["invalid_lost_seq"] is not None:
            self._append(
                "restore",
                at,
                record=record_id,
                reason=f"newly admitted evidence restores obligation {obligation}",
                related=info_before["invalid_lost_records"],
            )
        return event_id

    # -- invalidation -------------------------------------------------------

    def matching_records(self, kind: str, value: str) -> list[str]:
        if kind not in _CHANGE_KINDS:
            raise LifecycleError(
                CODE_INVALID_RECORD,
                CAUSE_SUBSTITUTION,
                f"unknown change kind {kind!r}; expected one of {_CHANGE_KINDS}",
            )
        matches: list[str] = []
        for record_id, record in self._records.items():
            if kind == "artifact" and record["object_digest"] == value:
                matches.append(record_id)
            elif kind == "statement" and record["statement_digest"] == value:
                matches.append(record_id)
            elif kind == "certificate" and record["certificate_digest"] == value:
                matches.append(record_id)
            elif kind == "semantics" and record["semantics"] == value:
                matches.append(record_id)
            elif kind == "checker" and record["checker"] == value:
                matches.append(record_id)
            elif kind == "assumption" and value in record["assumptions"]:
                matches.append(record_id)
            elif kind == "dependency" and value in record["dependencies"]:
                matches.append(record_id)
            elif kind == "record" and record_id == value:
                matches.append(record_id)
        return sorted(matches)

    def affected_ids(self, kind: str, value: str) -> list[str]:
        """The local cone: direct matches plus their transitive dependents."""
        direct = self.matching_records(kind, value)
        graph = self.graph()
        affected: set[str] = set(direct)
        for record_id in direct:
            affected.update(graph.dependents(record_id))
        return sorted(affected)

    def plan_reverification(self, kind: str, value: str) -> dict:
        """The minimal set of records/obligations to re-check after a change.

        Unaffected records are never included.  The plan is computed without
        mutating state.
        """
        affected = self.affected_ids(kind, value)
        obligations = sorted({self._records[rid]["statement_digest"] for rid in affected})
        return {
            "kind": kind,
            "value": value,
            "affected_records": affected,
            "obligations": obligations,
            "unaffected_records": sorted(set(self._records) - set(affected)),
        }

    def _invalidate_roots(self, root_causes: dict[str, str], reason: str, at: str) -> dict:
        for cause in root_causes.values():
            if cause not in CAUSES:
                raise LifecycleError(
                    CODE_INVALID_RECORD,
                    CAUSE_SUBSTITUTION,
                    f"unknown cause class {cause!r}",
                )
        graph = self.graph()
        roots = sorted(root_causes)
        transitive_root: dict[str, str] = {}
        for root in roots:
            for dependent in graph.dependents(root):
                if dependent not in root_causes and dependent not in transitive_root:
                    transitive_root[dependent] = root
        active = {
            rid for rid, state in self.snapshot().states.items() if state in ACTIVE_STATES
        }
        direct_done: list[str] = []
        transitive_done: list[str] = []
        for record_id in roots:
            if record_id in active:
                self._append(
                    "invalidate",
                    at,
                    record=record_id,
                    cause=root_causes[record_id],
                    reason=reason,
                )
                direct_done.append(record_id)
        for record_id in sorted(transitive_root):
            if record_id in active:
                self._append(
                    "invalidate",
                    at,
                    record=record_id,
                    cause=CAUSE_TRANSITIVE_INVALIDATION,
                    reason=f"depends on {transitive_root[record_id]}: {reason}",
                )
                transitive_done.append(record_id)
        affected = sorted(set(direct_done) | set(transitive_done))
        return {
            "direct": sorted(direct_done),
            "transitive": sorted(transitive_done),
            "affected": affected,
            "preserved": sorted(set(self._records) - set(affected)),
        }

    def invalidate(self, record_id: str, cause: str, reason: str, at: str) -> dict:
        """Invalidate one record and its transitive dependents."""
        self._require(record_id, at)
        return self._invalidate_roots({record_id: cause}, reason, at)

    def invalidate_change(
        self,
        kind: str,
        value: str,
        at: str,
        *,
        reason: str | None = None,
        cause: str | None = None,
    ) -> dict:
        """Invalidate the local cone for an external change.

        ``kind`` is one of ``artifact``, ``statement``, ``certificate``,
        ``semantics``, ``checker``, ``assumption``, ``dependency`` or
        ``record``.  The direct matches receive the specific cause; transitive
        dependents receive ``transitive-invalidation``.
        """
        direct = self.matching_records(kind, value)
        affected = self.affected_ids(kind, value)
        if reason is None:
            reason = f"{kind} changed: {value}"
        if cause is None:
            cause = _CHANGE_CAUSE[kind]
        self._append(
            "change",
            at,
            reason=reason,
            identity={"kind": kind, "value": value, "direct": direct, "affected": affected},
        )
        if not direct:
            return {
                "direct": [],
                "transitive": [],
                "affected": [],
                "preserved": sorted(self._records),
            }
        return self._invalidate_roots({rid: cause for rid in direct}, reason, at)

    # -- revocation and supersession ---------------------------------------

    def revoke(self, record_id: str, reason: str, at: str) -> dict:
        """Revoke a record permanently and invalidate its dependents."""
        self._require(record_id, at)
        state = self.snapshot().states[record_id]
        if state == STATE_REVOKED:
            self._refuse(
                CODE_ILLEGAL_TRANSITION,
                CAUSE_STALE_EVIDENCE,
                "record is already revoked",
                at=at,
                record=record_id,
            )
        self._append(
            "revoke",
            at,
            record=record_id,
            cause=CAUSE_REVOKED_CERTIFICATE,
            reason=reason,
        )
        graph = self.graph()
        dependents = sorted(graph.dependents(record_id))
        active = {
            rid for rid, current in self.snapshot().states.items() if current in ACTIVE_STATES
        }
        invalidated: list[str] = []
        for dependent in dependents:
            if dependent in active:
                self._append(
                    "invalidate",
                    at,
                    record=dependent,
                    cause=CAUSE_TRANSITIVE_INVALIDATION,
                    reason=f"depends on revoked certificate {record_id}",
                )
                invalidated.append(dependent)
        affected = sorted({record_id} | set(invalidated))
        return {
            "revoked": record_id,
            "transitive": sorted(invalidated),
            "affected": affected,
            "preserved": sorted(set(self._records) - set(affected)),
        }

    def supersede(self, old_id: str, new_id: str, reason: str, at: str) -> dict:
        """Supersede ``old_id`` with ``new_id`` using an explicit event.

        The replacement's ``supersedes`` pointer must name the old record.
        The old record stays inspectable and is never reported valid again.
        """
        old_record = self._require(old_id, at)
        new_record = self._require(new_id, at)
        if old_id == new_id:
            self._refuse(
                CODE_SUPERSESSION_POINTER,
                CAUSE_SUBSTITUTION,
                "a record cannot supersede itself",
                at=at,
                record=old_id,
            )
        if new_record.get("supersedes") != old_id:
            self._refuse(
                CODE_SUPERSESSION_POINTER,
                CAUSE_SUBSTITUTION,
                "the replacement record does not point at the record it supersedes",
                at=at,
                record=new_id,
                detail={"old": old_id},
            )
        if old_id in new_record["dependencies"]:
            self._refuse(
                CODE_SUPERSESSION_POINTER,
                CAUSE_CHANGED_DEPENDENCY,
                "a superseding record must not depend on the record it supersedes",
                at=at,
                record=new_id,
            )
        state = self.snapshot().states[old_id]
        if state in TERMINAL_STATES:
            self._refuse(
                CODE_STALE_EVIDENCE,
                CAUSE_STALE_EVIDENCE,
                f"cannot supersede a {state} record",
                at=at,
                record=old_id,
            )
        self._append(
            "supersede",
            at,
            record=old_id,
            reason=reason,
            related=[new_id],
            identity={"superseded_by": new_id},
        )
        graph = self.graph()
        dependents = sorted(dep for dep in graph.dependents(old_id) if dep != new_id)
        active = {
            rid for rid, current in self.snapshot().states.items() if current in ACTIVE_STATES
        }
        invalidated: list[str] = []
        for dependent in dependents:
            if dependent in active:
                self._append(
                    "invalidate",
                    at,
                    record=dependent,
                    cause=CAUSE_TRANSITIVE_INVALIDATION,
                    reason=f"depends on superseded record {old_id}",
                )
                invalidated.append(dependent)
        return {
            "superseded": old_id,
            "by": new_id,
            "transitive": sorted(invalidated),
            "affected": sorted({old_id} | set(invalidated)),
            "preserved": sorted(set(self._records) - set(invalidated) - {old_id}),
        }

    # -- external observations ---------------------------------------------

    def observe(self, artifact: str, digest: str, at: str) -> str:
        """Record the current digest of a logical artefact name.

        Observation alone changes no evidence state.  A later check or
        admission whose evidence does not match this digest is refused as a
        concurrent modification.
        """
        if not isinstance(artifact, str) or not artifact:
            raise LifecycleError(CODE_INVALID_RECORD, CAUSE_SUBSTITUTION, "artifact must be a non-empty string")
        _require_hex(digest, "digest")
        self._registry[artifact] = digest
        return self._append(
            "observe",
            at,
            identity={"artifact": artifact, "digest": digest},
        )

    def current_artifact(self, artifact: str) -> str | None:
        return self._registry.get(artifact)

    # -- queries ------------------------------------------------------------

    def snapshot(self, upto: int | None = None) -> Snapshot:
        if upto is None and self._snapshot is not None:
            return self._snapshot
        result = replay(self._events, upto)
        if upto is None:
            self._snapshot = result
        return result

    def replay(self, upto: int | None = None) -> Snapshot:
        return replay(self._events, upto)

    def events(self) -> list[dict]:
        return [dict(event) for event in self._events]

    def event_model(self) -> dict:
        """A deterministic, JSON-ready view of the event log."""
        return {
            "schema": "tekmerion.assurance.event-log/v1",
            "events": [
                {
                    "id": event["id"],
                    "seq": event["seq"],
                    "kind": event["kind"],
                    "at": event["at"],
                    "record": event["record"],
                    "cause": event["cause"],
                    "reason": event["reason"],
                    "related": list(event["related"]),
                    "identity": dict(event["identity"]),
                }
                for event in self._events
            ],
        }

    def record(self, record_id: str) -> dict:
        if record_id not in self._records:
            raise LifecycleError(
                CODE_UNKNOWN_RECORD, CAUSE_STALE_EVIDENCE, f"unknown evidence record {record_id}"
            )
        return dict(self._records[record_id])

    def records(self) -> list[dict]:
        return [dict(self._records[rid]) for rid in sorted(self._records)]

    def graph(self) -> DependencyGraph:
        return DependencyGraph(self._records)

    def topological_order(self) -> list[str]:
        return self.graph().topological_order()

    def state(self, record_id: str) -> str:
        snapshot = self.snapshot()
        if record_id not in snapshot.records:
            raise LifecycleError(
                CODE_UNKNOWN_RECORD,
                CAUSE_STALE_EVIDENCE,
                f"unknown evidence record {record_id}",
                record=record_id,
            )
        return snapshot.states[record_id]

    def is_valid(self, record_id: str) -> bool:
        return self.snapshot().is_valid(record_id)

    def valid_records(self) -> list[str]:
        return self.snapshot().valid_records()

    def stale_records(self) -> list[str]:
        return self.snapshot().stale_records()

    def assurance(self, obligation: str) -> dict:
        return self.snapshot().assurance(obligation)

    def dirty_obligations(self) -> list[str]:
        return self.snapshot().dirty_obligations()

    def restored_obligations(self) -> list[str]:
        return self.snapshot().restored_obligations()

    def failures(self) -> list[dict]:
        return list(self.snapshot().failures)

    def why(self, record_id: str) -> list[dict]:
        return self.snapshot().why(record_id)

    def audit_rows(self) -> list[dict]:
        return self.snapshot().audit_rows()


__all__ = [
    "SCHEMA_RECORD",
    "SCHEMA_EVENT",
    "STATE_CONSTRUCTED",
    "STATE_CHECKED",
    "STATE_ADMITTED",
    "STATE_SUPERSEDED",
    "STATE_REVOKED",
    "STATE_INVALIDATED",
    "ACTIVE_STATES",
    "TERMINAL_STATES",
    "ALL_STATES",
    "CAUSES",
    "IDENTITY_KEYS",
    "LifecycleError",
    "DependencyGraph",
    "Snapshot",
    "canonical_bytes",
    "address",
    "digest_text",
    "digest_bytes",
    "make_record",
    "validate_record",
    "evidence_fingerprint",
    "verdict_for",
    "admission_for",
    "replay",
    "Lifecycle",
]
