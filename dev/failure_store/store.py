#!/usr/bin/env python3
"""Content-addressed failure-evidence store (development only).

This module is an **exploration-plane** tool.  It is not imported by the
library, the checker, the compiler, the emitter or any public API, and nothing
here is a theorem, certificate or verdict.  It records *what happened* when an
attempt failed, with an explicit epistemic classification, and it keeps the
immutable observation separate from appended diagnoses.

Storage model
-------------
Every record is a JSON object whose canonical serialisation is

    json.dumps(body, sort_keys=True, separators=(",", ":"), ensure_ascii=False)

encoded as UTF-8.  The record's **id** is the SHA-256 of exactly those bytes,
and the file is named ``<id>.json`` and contains exactly those bytes.  There
is no ``id`` field inside the file: the address *is* the file name, so
``sha256(read_bytes(path)) == path.stem`` always holds.  Loading a record adds
the derived ``id`` key in memory.

Records live in four append-only directories::

    <root>/events/      immutable failure observations
    <root>/diagnoses/   appended readings of an observation
    <root>/links/       causal/structural edges between observations
    <root>/negative/    negative knowledge entries

``<root>/index.json`` is a deterministic, derived view; it is rebuilt from the
records and may be overwritten.  It is never used as an input when hashing.

Append-only rule: ``put`` creates a file with ``O_EXCL``; an existing file is
never rewritten.  Re-adding identical bytes is reported as a duplicate and is
a no-op.  A differing file at the same address is an error.

Epistemic rule
--------------
The eight typed outcomes mirror ``src/tools/failure.rs`` conceptually.  The
classification never turns a resource limit, a backend exception, a missing
artifact or a policy refusal into a refuted proposition.  Only a counterexample
whose validation names both a checker and a domain may set
``logical_invalidity``.  All real records in this repository set it false.

Negative knowledge
------------------
``CertifiedImpossibility`` may exclude candidates in its exact domain, and only
with a validated refutation.  ``EmpiricalStrategyFailure`` may only contribute a
scheduling weight.  The committed store contains zero certified impossibilities.

Usage
-----
    python3 dev/failure_store/store.py seed-real
    python3 dev/failure_store/store.py index
    python3 dev/failure_store/store.py list
    python3 dev/failure_store/store.py show <id-or-unique-prefix>
    python3 dev/failure_store/store.py graph
    python3 dev/failure_store/store.py negative
    python3 dev/failure_store/store.py verify
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import sys
from pathlib import Path

# ---------------------------------------------------------------------------
# Vocabulary (conceptually mirrors src/tools/failure.rs; it does not import it)
# ---------------------------------------------------------------------------

SCHEMA_EVENT = "tekmerion-failure-event/v1"
SCHEMA_DIAGNOSIS = "tekmerion-failure-diagnosis/v1"
SCHEMA_LINK = "tekmerion-failure-link/v1"
SCHEMA_NEGATIVE = "tekmerion-failure-negative/v1"
SCHEMA_INDEX = "tekmerion-failure-store-index/v1"

OUTCOME_TYPES = (
    "residual",
    "missing_premise",
    "counterexample",
    "representation_mismatch",
    "unsupported_semantics",
    "resource_exhausted",
    "backend_exception",
    "policy_refusal",
)

FAILURE_KINDS = (
    "mathematical_residual",
    "missing_premise",
    "incorrect_invariant",
    "missing_range_bound",
    "missing_witness",
    "representation_mismatch",
    "semantic_gap",
    "abstraction_gap",
    "verified_counterexample",
    "tactic_failure",
    "resource_exhaustion",
    "implementation_defect",
    "assurance_refusal",
)

RETENTION_TIERS = ("occurrence", "structured", "diagnostic", "replayable")
EDGE_KINDS = (
    "depends_on",
    "caused_by",
    "refines",
    "contradicts",
    "resolved_by",
    "generalizes",
    "recurs_in",
    "supersedes",
    "invalidated_by",
)
EDGE_STATUS = ("hypothesis", "established")
AUTHORITIES = ("certified_impossibility", "empirical_strategy_failure")
REPLAY_STATUS = (
    "replayed",
    "command-recorded-not-run",
    "artifact-retained",
    "not-recorded",
)
CONFIDENCE = ("low", "medium", "high")
RELATIONS = ("confirms", "corrects", "supersedes")
EPISTEMIC_CATEGORIES = (
    "typed-residual",
    "insufficient-evidence",
    "unsupported-functionality",
    "exhausted-resources",
    "implementation-fault",
    "policy-refusal",
    "validated-refutation",
)

# Edge read as a sentence with ``from`` as the subject.  ``refines`` and
# ``resolved_by`` are passive on ``from``: "from is refined to / resolved by to".
EDGE_MEANING = {
    "depends_on": "from depends on to",
    "caused_by": "from was caused by to",
    "refines": "from is refined to to (to is the smaller residual or record)",
    "contradicts": "from contradicts to",
    "resolved_by": "from is resolved by to",
    "generalizes": "from generalizes to",
    "recurs_in": "from recurs in to",
    "supersedes": "from supersedes to",
    "invalidated_by": "from is invalidated by to",
}

_HEX64 = re.compile(r"^[0-9a-f]{64}$")


class StoreError(Exception):
    """A record is malformed, inconsistent, or would overwrite storage."""


# ---------------------------------------------------------------------------
# Canonical JSON and content addresses
# ---------------------------------------------------------------------------


def canonical_bytes(body: dict) -> bytes:
    """The unique canonical serialisation used for every address."""
    return json.dumps(
        body, sort_keys=True, separators=(",", ":"), ensure_ascii=False
    ).encode("utf-8")


def address(body: dict) -> str:
    """The content address of a record body."""
    return hashlib.sha256(canonical_bytes(body)).hexdigest()


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


# ---------------------------------------------------------------------------
# Machine-readable supersession annotation (derived; records stay immutable)
# ---------------------------------------------------------------------------

SUPERSESSIONS_RELATIVE = Path("research") / "axis-a" / "supersessions.json"


def load_supersession_entries(repo_root: Path | None) -> list[dict]:
    """Read the supersession registry, if present.

    This is a *derived* annotation only.  The registry is authored and
    validated by ``tools/supersession.py``; the store never edits a record and
    never rewrites an address.  An absent or unreadable registry simply means
    no annotation is available here.
    """
    if repo_root is None:
        return []
    path = Path(repo_root) / SUPERSESSIONS_RELATIVE
    if not path.is_file():
        return []
    try:
        body = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, json.JSONDecodeError):
        return []
    entries = body.get("supersessions") if isinstance(body, dict) else body
    if not isinstance(entries, list):
        return []
    return [entry for entry in entries if isinstance(entry, dict)]


def annotate_event_supersession(body: dict, repo_root: Path | None) -> dict:
    """Add derived supersession facts to a loaded event.

    The file on disk is untouched; only the in-memory view carries
    ``superseded_by`` and ``effective_status``.  Each matching provenance entry
    is annotated with the supersession id, so the historical record stays
    present while a consumer cannot mistake it for current.
    """
    entries = load_supersession_entries(repo_root)
    if not entries:
        return body
    provenance = body.get("provenance")
    if not isinstance(provenance, list):
        return body

    applied: set[str] = set()
    per_source: dict[int, dict] = {}
    for entry in entries:
        superseded = entry.get("superseded")
        if not isinstance(superseded, dict):
            continue
        path = superseded.get("path")
        digest = superseded.get("sha256")
        if not path or not digest:
            continue
        for source in provenance:
            if not isinstance(source, dict):
                continue
            if source.get("path") == path and source.get("sha256") == digest:
                bucket = per_source.setdefault(
                    id(source), {"source": source, "ids": set(), "supersessions": []}
                )
                bucket["ids"].add(entry.get("id"))
                bucket["supersessions"].append(
                    {
                        "id": entry.get("id"),
                        "superseding": entry.get("superseding"),
                        "reason": entry.get("reason"),
                    }
                )
                applied.add(entry.get("id"))
    for bucket in per_source.values():
        source = bucket["source"]
        source["superseded_by"] = sorted(bucket["ids"])
        source["supersessions"] = bucket["supersessions"]
    if applied:
        body["superseded_by"] = sorted(applied)
        body["effective_status"] = "superseded"
    return body


# ---------------------------------------------------------------------------
# Typed outcome classification
# ---------------------------------------------------------------------------


def _counterexample_is_validated(outcome: dict) -> bool:
    validation = outcome.get("validation") or {}
    if validation.get("status") != "checked":
        return False
    checker = str(validation.get("checker", "")).strip()
    domain = str(validation.get("domain", "")).strip()
    return bool(checker) and bool(domain)


def classify(outcome: dict) -> dict:
    """Classify an outcome without asserting more than the record carries.

    Returns the failure kind, the epistemic category, and the logical status.
    A resource limit, a backend exception, a missing premise, a representation
    mismatch, an unsupported operation or a policy refusal is never a refuted
    proposition.
    """
    kind = outcome.get("type")
    if kind == "residual":
        return {
            "kind": "mathematical_residual",
            "category": "typed-residual",
            "logical_status": "not-refuted",
            "logical_invalidity": False,
            "can_exclude": False,
            "caveat": "a residual names a discrepancy; it is not a refutation",
        }
    if kind == "missing_premise":
        named = [
            p
            for p in outcome.get("required", []) or []
            if isinstance(p, str) and p.strip()
        ]
        return {
            "kind": "missing_premise",
            "category": "insufficient-evidence",
            "logical_status": "not-refuted",
            "logical_invalidity": False,
            "can_exclude": False,
            "caveat": (
                "a named premise is still missing; the proposition is neither "
                "proved nor refuted"
                if named
                else "no required premise is named; the gap is asserted, not evidenced"
            ),
        }
    if kind == "counterexample":
        if _counterexample_is_validated(outcome):
            validation = outcome["validation"]
            return {
                "kind": "verified_counterexample",
                "category": "validated-refutation",
                "logical_status": "refuted-in-domain",
                "logical_invalidity": True,
                "can_exclude": True,
                "caveat": (
                    "the refutation holds in the checked domain "
                    f"{validation.get('domain')!r} only; it is not a universal "
                    "falsehood"
                ),
            }
        return {
            "kind": "missing_witness",
            "category": "insufficient-evidence",
            "logical_status": "not-refuted",
            "logical_invalidity": False,
            "can_exclude": False,
            "caveat": "an unvalidated or rejected witness is not a refutation",
        }
    if kind == "representation_mismatch":
        return {
            "kind": "representation_mismatch",
            "category": "typed-residual",
            "logical_status": "not-refuted",
            "logical_invalidity": False,
            "can_exclude": False,
            "caveat": "a representation mismatch concerns form and encoding, not truth",
        }
    if kind == "unsupported_semantics":
        return {
            "kind": "semantic_gap",
            "category": "unsupported-functionality",
            "logical_status": "not-refuted",
            "logical_invalidity": False,
            "can_exclude": False,
            "caveat": "unsupported functionality is a gap in the backend, not a false theorem",
        }
    if kind == "resource_exhausted":
        return {
            "kind": "resource_exhaustion",
            "category": "exhausted-resources",
            "logical_status": "not-refuted",
            "logical_invalidity": False,
            "can_exclude": False,
            "caveat": "resource exhaustion neither refutes nor confirms the proposition",
        }
    if kind == "backend_exception":
        return {
            "kind": "implementation_defect",
            "category": "implementation-fault",
            "logical_status": "not-refuted",
            "logical_invalidity": False,
            "can_exclude": False,
            "caveat": "a backend exception is an implementation or tactic fault, not a refutation",
        }
    if kind == "policy_refusal":
        return {
            "kind": "assurance_refusal",
            "category": "policy-refusal",
            "logical_status": "not-refuted",
            "logical_invalidity": False,
            "can_exclude": False,
            "caveat": "a policy refusal withholds assurance; no mathematical claim follows",
        }
    raise StoreError(f"unknown outcome type: {kind!r}")


# ---------------------------------------------------------------------------
# Validation
# ---------------------------------------------------------------------------


def _require(condition: bool, message: str) -> None:
    if not condition:
        raise StoreError(message)


def _require_dict(value, name: str) -> dict:
    _require(isinstance(value, dict), f"{name} must be an object")
    return value


def _require_str(value, name: str) -> str:
    _require(isinstance(value, str) and value.strip() != "", f"{name} must be a non-empty string")
    return value


def _require_hex(value, name: str) -> str:
    _require(isinstance(value, str) and bool(_HEX64.match(value)), f"{name} must be a 64-hex id")
    return value


def _validate_evidence(evidence, name: str) -> None:
    _require(isinstance(evidence, list), f"{name} must be a list")
    for index, item in enumerate(evidence):
        item = _require_dict(item, f"{name}[{index}]")
        _require_str(item.get("source"), f"{name}[{index}].source")
        _require_str(item.get("detail"), f"{name}[{index}].detail")


def _validate_outcome(outcome) -> dict:
    outcome = _require_dict(outcome, "outcome")
    kind = outcome.get("type")
    _require(kind in OUTCOME_TYPES, f"outcome.type must be one of {OUTCOME_TYPES}, got {kind!r}")
    if kind == "residual":
        _require_str(outcome.get("residual"), "outcome.residual")
    elif kind == "missing_premise":
        _require_str(outcome.get("theorem"), "outcome.theorem")
        _require(isinstance(outcome.get("required", []), list), "outcome.required must be a list")
    elif kind == "counterexample":
        _require_str(outcome.get("proposition"), "outcome.proposition")
        _require_str(outcome.get("witness"), "outcome.witness")
        validation = _require_dict(outcome.get("validation"), "outcome.validation")
        _require(
            validation.get("status") in ("unvalidated", "checked", "rejected"),
            "outcome.validation.status must be unvalidated, checked or rejected",
        )
        if validation.get("status") == "checked":
            _require_str(validation.get("checker"), "outcome.validation.checker")
            _require_str(validation.get("domain"), "outcome.validation.domain")
        if validation.get("status") == "rejected":
            _require_str(validation.get("reason"), "outcome.validation.reason")
    elif kind == "representation_mismatch":
        _require_str(outcome.get("expected"), "outcome.expected")
        _require_str(outcome.get("actual"), "outcome.actual")
    elif kind == "unsupported_semantics":
        _require_str(outcome.get("operation"), "outcome.operation")
    elif kind == "resource_exhausted":
        limit = _require_dict(outcome.get("limit"), "outcome.limit")
        _require_str(limit.get("resource"), "outcome.limit.resource")
        _require_str(limit.get("limit"), "outcome.limit.limit")
    elif kind == "backend_exception":
        _require_str(outcome.get("diagnostic"), "outcome.diagnostic")
    elif kind == "policy_refusal":
        _require_str(outcome.get("violation"), "outcome.violation")
    return outcome


def _validate_replay(replay) -> dict:
    replay = _require_dict(replay, "replay")
    status = replay.get("status")
    _require(status in REPLAY_STATUS, f"replay.status must be one of {REPLAY_STATUS}")
    if status == "not-recorded":
        _require_str(replay.get("reason"), "replay.reason")
    if status in ("replayed", "command-recorded-not-run"):
        _require_str(replay.get("command"), "replay.command")
    if status in ("replayed", "artifact-retained"):
        artifacts = replay.get("artifacts")
        _require(isinstance(artifacts, list) and artifacts, "replay.artifacts must be a non-empty list")
        for index, artifact in enumerate(artifacts):
            artifact = _require_dict(artifact, f"replay.artifacts[{index}]")
            _require_str(artifact.get("path"), f"replay.artifacts[{index}].path")
            _require_hex(artifact.get("sha256"), f"replay.artifacts[{index}].sha256")
    return replay


def validate_event(body) -> dict:
    body = _require_dict(body, "event")
    _require(body.get("schema") == SCHEMA_EVENT, f"event.schema must be {SCHEMA_EVENT}")
    _require(body.get("record_class") == "observation", "event.record_class must be observation")
    _require_str(body.get("recorded_at"), "recorded_at")
    _require_str(body.get("attempt"), "attempt")
    parent = body.get("parent")
    _require(parent is None or (isinstance(parent, str) and bool(_HEX64.match(parent))), "parent must be null or a 64-hex id")
    _require_str(body.get("obligation"), "obligation")
    _require_str(body.get("context"), "context")
    _require_str(body.get("backend"), "backend")
    before = _require_dict(body.get("before"), "before")
    _require_str(before.get("state"), "before.state")

    outcome = _validate_outcome(body.get("outcome"))
    operation = _require_dict(body.get("operation"), "operation")
    _require_str(operation.get("name"), "operation.name")

    dependencies = body.get("dependencies")
    _require(isinstance(dependencies, list), "dependencies must be a list")
    for index, dependency in enumerate(dependencies):
        dependency = _require_dict(dependency, f"dependencies[{index}]")
        _require_str(dependency.get("obligation"), f"dependencies[{index}].obligation")
        _require_str(dependency.get("description"), f"dependencies[{index}].description")

    cost = _require_dict(body.get("cost"), "cost")
    for key in ("wall_millis", "memory_bytes", "steps"):
        _require(key in cost, f"cost.{key} must be present")
        _require(cost[key] is None or (isinstance(cost[key], int) and cost[key] >= 0), f"cost.{key} must be null or a non-negative integer")

    provenance = body.get("provenance")
    _require(isinstance(provenance, list) and provenance, "provenance must be a non-empty list")
    for index, source in enumerate(provenance):
        source = _require_dict(source, f"provenance[{index}]")
        _require_str(source.get("role"), f"provenance[{index}].role")
        _require_str(source.get("path"), f"provenance[{index}].path")
        _require_hex(source.get("sha256"), f"provenance[{index}].sha256")

    retention = _require_dict(body.get("retention"), "retention")
    _require(retention.get("tier") in RETENTION_TIERS, f"retention.tier must be one of {RETENTION_TIERS}")

    _validate_replay(body.get("replay"))

    observation = _require_dict(body.get("observation"), "observation")
    _require(observation, "observation must not be empty")

    epistemic = _require_dict(body.get("epistemic"), "epistemic")
    derived = classify(outcome)
    _require(
        epistemic.get("category") == derived["category"],
        "epistemic.category must match the typed classification "
        f"({derived['category']!r}), got {epistemic.get('category')!r}",
    )
    _require(
        isinstance(epistemic.get("logical_invalidity"), bool),
        "epistemic.logical_invalidity must be a boolean",
    )
    _require(
        epistemic.get("logical_invalidity") == derived["logical_invalidity"],
        "logical_invalidity may be true only for a counterexample validated by a "
        "named checker in a named domain; a timeout, missing artifact, backend "
        "exception or policy refusal is never a false theorem",
    )
    _require_str(epistemic.get("note"), "epistemic.note")
    return body


def validate_diagnosis(body) -> dict:
    body = _require_dict(body, "diagnosis")
    _require(body.get("schema") == SCHEMA_DIAGNOSIS, f"diagnosis.schema must be {SCHEMA_DIAGNOSIS}")
    _require(body.get("record_class") == "diagnosis", "diagnosis.record_class must be diagnosis")
    _require_hex(body.get("of"), "diagnosis.of")
    _require(body.get("kind") in FAILURE_KINDS, f"diagnosis.kind must be one of {FAILURE_KINDS}")
    _require(body.get("confidence") in CONFIDENCE, f"diagnosis.confidence must be one of {CONFIDENCE}")
    relation = body.get("relation")
    _require(relation in RELATIONS, f"diagnosis.relation must be one of {RELATIONS}")
    supersedes = body.get("supersedes")
    if relation == "supersedes":
        _require_hex(supersedes, "diagnosis.supersedes")
    else:
        _require(supersedes is None, "only a supersedes diagnosis may name a superseded diagnosis")
    _validate_evidence(body.get("evidence"), "diagnosis.evidence")
    _require_str(body.get("rationale"), "diagnosis.rationale")
    return body


def validate_link(body) -> dict:
    body = _require_dict(body, "link")
    _require(body.get("schema") == SCHEMA_LINK, f"link.schema must be {SCHEMA_LINK}")
    _require(body.get("record_class") == "link", "link.record_class must be link")
    _require_hex(body.get("from"), "link.from")
    _require_hex(body.get("to"), "link.to")
    _require(body["from"] != body["to"], "a link must not be a self-loop")
    _require(body.get("kind") in EDGE_KINDS, f"link.kind must be one of {EDGE_KINDS}")
    status = body.get("status")
    _require(status in EDGE_STATUS, f"link.status must be one of {EDGE_STATUS}")
    evidence = body.get("evidence")
    _validate_evidence(evidence, "link.evidence")
    if status == "established":
        _require(bool(evidence), "an established link requires evidence")
    return body


def validate_negative(body) -> dict:
    body = _require_dict(body, "negative knowledge")
    _require(body.get("schema") == SCHEMA_NEGATIVE, f"negative.schema must be {SCHEMA_NEGATIVE}")
    _require(
        body.get("record_class") == "negative-knowledge",
        "negative.record_class must be negative-knowledge",
    )
    _require(body.get("kind") in FAILURE_KINDS, f"negative.kind must be one of {FAILURE_KINDS}")
    _require_str(body.get("statement"), "negative.statement")
    _require_str(body.get("domain"), "negative.domain")
    authority = body.get("authority")
    _require(authority in AUTHORITIES, f"negative.authority must be one of {AUTHORITIES}")
    _validate_evidence(body.get("evidence"), "negative.evidence")
    attempts = body.get("attempts")
    _require(isinstance(attempts, int) and attempts >= 1, "negative.attempts must be a positive integer")
    events = body.get("events")
    _require(isinstance(events, list) and events, "negative.events must be a non-empty list")
    for index, event_id in enumerate(events):
        _require_hex(event_id, f"negative.events[{index}]")
    weight = body.get("scheduling_weight")
    _require(isinstance(weight, int) and weight >= 0, "negative.scheduling_weight must be a non-negative integer")
    if authority == "certified_impossibility":
        _require(bool(body.get("evidence")), "a certified impossibility requires evidence")
        refutation = _require_dict(body.get("refutation"), "negative.refutation (required for certified)")
        _require_hex(refutation.get("event"), "negative.refutation.event")
        domain = _require_str(refutation.get("domain"), "negative.refutation.domain")
        _require(domain == body["domain"], "a certified impossibility must name the same domain as its refutation")
    else:
        _require(
            body.get("refutation") is None,
            "an empirical strategy failure must not carry a refutation claim",
        )
    return body


# ---------------------------------------------------------------------------
# Store
# ---------------------------------------------------------------------------


class FailureStore:
    """Append-only, content-addressed record store."""

    DIRECTORIES = {
        "event": "events",
        "diagnosis": "diagnoses",
        "link": "links",
        "negative": "negative",
    }

    def __init__(self, root: Path, repo_root: Path | None = None) -> None:
        self.root = Path(root)
        self.repo_root = Path(repo_root) if repo_root is not None else None

    # -- paths ------------------------------------------------------------

    def directory(self, kind: str) -> Path:
        try:
            return self.root / self.DIRECTORIES[kind]
        except KeyError:  # pragma: no cover - internal misuse
            raise StoreError(f"unknown record kind: {kind!r}") from None

    def path_for(self, kind: str, record_id: str) -> Path:
        return self.directory(kind) / f"{record_id}.json"

    # -- writing ----------------------------------------------------------

    def put(self, kind: str, body: dict) -> tuple[str, bool]:
        """Validate and append one record.  Returns (id, added)."""
        if kind == "event":
            validate_event(body)
        elif kind == "diagnosis":
            validate_diagnosis(body)
        elif kind == "link":
            validate_link(body)
        elif kind == "negative":
            validate_negative(body)
        else:  # pragma: no cover
            raise StoreError(f"unknown record kind: {kind!r}")

        record_id = address(body)
        data = canonical_bytes(body)
        directory = self.directory(kind)
        directory.mkdir(parents=True, exist_ok=True)
        path = directory / f"{record_id}.json"

        if path.exists():
            if path.read_bytes() == data:
                return record_id, False
            raise StoreError(
                f"append-only violation: {path} exists with different bytes "
                f"for address {record_id}"
            )

        self._validate_references(kind, body)

        try:
            descriptor = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o644)
        except FileExistsError:
            if path.read_bytes() == data:
                return record_id, False
            raise StoreError(f"append-only violation: concurrent write to {path}") from None
        try:
            os.write(descriptor, data)
        finally:
            os.close(descriptor)
        return record_id, True

    def _validate_references(self, kind: str, body: dict) -> None:
        """Refuse dangling references and duplicate edges for a new record."""
        if kind == "event":
            return
        events = self.events()
        if kind == "diagnosis":
            if body["of"] not in events:
                raise StoreError(f"diagnosis names an unknown event: {body['of']}")
            supersedes = body.get("supersedes")
            if supersedes is not None:
                target = self.diagnoses().get(supersedes)
                if target is None:
                    raise StoreError(
                        f"diagnosis supersedes an unknown diagnosis: {supersedes}"
                    )
                if target["of"] != body["of"]:
                    raise StoreError(
                        "diagnosis supersedes a diagnosis of another event"
                    )
        elif kind == "link":
            for endpoint in ("from", "to"):
                if body[endpoint] not in events:
                    raise StoreError(
                        f"link names an unknown {endpoint} event: {body[endpoint]}"
                    )
            for existing in self.links().values():
                if (
                    existing["from"] == body["from"]
                    and existing["to"] == body["to"]
                    and existing["kind"] == body["kind"]
                ):
                    raise StoreError(
                        "duplicate edge: "
                        f"({body['from']}, {body['to']}, {body['kind']})"
                    )
        elif kind == "negative":
            for event_id in body["events"]:
                if event_id not in events:
                    raise StoreError(
                        f"negative knowledge names an unknown event: {event_id}"
                    )
            if body["authority"] == "certified_impossibility":
                refutation = body.get("refutation") or {}
                event = events.get(refutation.get("event"))
                if event is None:
                    raise StoreError(
                        "a certified impossibility requires a refutation event"
                    )
                derived = classify(event["outcome"])
                if not (
                    derived["kind"] == "verified_counterexample"
                    and derived["logical_invalidity"]
                ):
                    raise StoreError(
                        "a certified impossibility must be backed by a validated "
                        "counterexample"
                    )

    def add_event(self, body: dict) -> tuple[str, bool]:
        return self.put("event", body)

    def add_diagnosis(self, body: dict) -> tuple[str, bool]:
        return self.put("diagnosis", body)

    def add_link(self, body: dict) -> tuple[str, bool]:
        return self.put("link", body)

    def add_negative(self, body: dict) -> tuple[str, bool]:
        return self.put("negative", body)

    # -- reading ----------------------------------------------------------

    def records(self, kind: str) -> dict[str, dict]:
        directory = self.directory(kind)
        found: dict[str, dict] = {}
        if not directory.is_dir():
            return found
        for path in sorted(directory.glob("*.json")):
            raw = path.read_bytes()
            digest = hashlib.sha256(raw).hexdigest()
            if path.stem != digest:
                raise StoreError(
                    f"content-address mismatch: {path} is named {path.stem} but hashes to {digest}"
                )
            try:
                body = json.loads(raw.decode("utf-8"))
            except (UnicodeDecodeError, json.JSONDecodeError) as error:
                raise StoreError(f"unreadable record {path}: {error}") from None
            if canonical_bytes(body) != raw:
                raise StoreError(f"record {path} is not in canonical form")
            body = dict(body)
            body["id"] = path.stem
            if kind == "event":
                annotate_event_supersession(body, self.repo_root)
            found[path.stem] = body
        return found

    def events(self) -> dict[str, dict]:
        return self.records("event")

    def diagnoses(self) -> dict[str, dict]:
        return self.records("diagnosis")

    def links(self) -> dict[str, dict]:
        return self.records("link")

    def negative(self) -> dict[str, dict]:
        return self.records("negative")

    # -- derived views ----------------------------------------------------

    def index(self) -> dict:
        events = self.events()
        diagnoses = self.diagnoses()
        links = self.links()
        negative = self.negative()

        event_rows = []
        logical_refutations = 0
        for event_id in sorted(events):
            event = events[event_id]
            derived = classify(event["outcome"])
            if derived["logical_invalidity"]:
                logical_refutations += 1
            event_rows.append(
                {
                    "id": event_id,
                    "recorded_at": event["recorded_at"],
                    "attempt": event["attempt"],
                    "obligation": event["obligation"],
                    "outcome_type": event["outcome"]["type"],
                    "kind": derived["kind"],
                    "epistemic_category": derived["category"],
                    "logical_status": derived["logical_status"],
                    "retention_tier": event["retention"]["tier"],
                    "sources": [source["path"] for source in event["provenance"]],
                }
            )

        edge_rows = []
        for link_id in sorted(
            links, key=lambda key: (links[key]["from"], links[key]["to"], links[key]["kind"])
        ):
            link = links[link_id]
            edge_rows.append(
                {
                    "id": link_id,
                    "from": link["from"],
                    "to": link["to"],
                    "kind": link["kind"],
                    "status": link["status"],
                    "meaning": EDGE_MEANING[link["kind"]],
                    "evidence": link["evidence"],
                }
            )

        diagnosis_rows = []
        for diagnosis_id in sorted(diagnoses):
            diagnosis = diagnoses[diagnosis_id]
            diagnosis_rows.append(
                {
                    "id": diagnosis_id,
                    "of": diagnosis["of"],
                    "kind": diagnosis["kind"],
                    "relation": diagnosis["relation"],
                    "confidence": diagnosis["confidence"],
                    "supersedes": diagnosis.get("supersedes"),
                }
            )

        negative_rows = []
        certified = 0
        for negative_id in sorted(negative):
            entry = negative[negative_id]
            if entry["authority"] == "certified_impossibility":
                certified += 1
            negative_rows.append(
                {
                    "id": negative_id,
                    "kind": entry["kind"],
                    "authority": entry["authority"],
                    "domain": entry["domain"],
                    "statement": entry["statement"],
                    "attempts": entry["attempts"],
                    "scheduling_weight": entry["scheduling_weight"],
                    "events": entry["events"],
                    "may_exclude_in_its_domain": entry["authority"]
                    == "certified_impossibility",
                }
            )

        established = sum(1 for link in links.values() if link["status"] == "established")
        return {
            "schema": SCHEMA_INDEX,
            "generated_by": "dev/failure_store/store.py",
            "counts": {
                "events": len(event_rows),
                "diagnoses": len(diagnosis_rows),
                "links": len(edge_rows),
                "links_established": established,
                "links_hypothesis": len(edge_rows) - established,
                "negative_knowledge": len(negative_rows),
                "certified_impossibilities": certified,
                "empirical_strategy_failures": len(negative_rows) - certified,
                "logical_refutations": logical_refutations,
            },
            "events": event_rows,
            "edges": edge_rows,
            "diagnoses": diagnosis_rows,
            "negative_knowledge": negative_rows,
        }

    def write_index(self) -> Path:
        path = self.root / "index.json"
        path.parent.mkdir(parents=True, exist_ok=True)
        data = json.dumps(self.index(), sort_keys=True, indent=2, ensure_ascii=False) + "\n"
        path.write_text(data, encoding="utf-8")
        return path

    # -- negative-knowledge authority ------------------------------------

    def may_exclude(self, candidate_domain: str) -> tuple[bool, str | None]:
        """True only for a certified impossibility with an exact domain match."""
        for entry in self.negative().values():
            if (
                entry["authority"] == "certified_impossibility"
                and entry["domain"] == candidate_domain
            ):
                return True, entry["id"]
        return False, None

    def scheduling_weight(self, candidate_domain: str) -> int:
        total = 0
        for entry in self.negative().values():
            if (
                entry["authority"] == "empirical_strategy_failure"
                and entry["domain"] == candidate_domain
            ):
                total += entry["scheduling_weight"]
        return total

    # -- verification -----------------------------------------------------

    def verify(self) -> list[str]:
        problems: list[str] = []
        records: dict[str, dict[str, dict]] = {}
        for kind in ("event", "diagnosis", "link", "negative"):
            try:
                records[kind] = self.records(kind)
            except StoreError as error:
                problems.append(str(error))
                records[kind] = {}

        events = records["event"]
        diagnoses = records["diagnosis"]
        links = records["link"]
        negative = records["negative"]

        for kind, items in records.items():
            validator = {
                "event": validate_event,
                "diagnosis": validate_diagnosis,
                "link": validate_link,
                "negative": validate_negative,
            }[kind]
            for record_id, body in items.items():
                payload = {key: value for key, value in body.items() if key != "id"}
                try:
                    validator(payload)
                except StoreError as error:
                    problems.append(f"{kind} {record_id}: {error}")

        # Provenance digests are recomputed from the working tree.  A *missing*
        # source is a hard problem: the record can no longer be audited.  A
        # source that is still present but hashes differently is *drift*: the
        # event keeps its recorded digest and content address, and only the
        # recorded-vs-current difference is reported by provenance_drift().
        # Drift is never a hard problem and never rewrites a record.
        if self.repo_root is not None:
            for event_id, event in events.items():
                for source in event.get("provenance", []):
                    path = self.repo_root / source["path"]
                    if not path.is_file():
                        problems.append(
                            f"event {event_id}: provenance source missing: {source['path']}"
                        )

        # Diagnosis targets.
        for diagnosis_id, diagnosis in diagnoses.items():
            if diagnosis["of"] not in events:
                problems.append(f"diagnosis {diagnosis_id}: unknown event {diagnosis['of']}")
            supersedes = diagnosis.get("supersedes")
            if supersedes is not None:
                target = diagnoses.get(supersedes)
                if target is None:
                    problems.append(
                        f"diagnosis {diagnosis_id}: supersedes unknown diagnosis {supersedes}"
                    )
                elif target["of"] != diagnosis["of"]:
                    problems.append(
                        f"diagnosis {diagnosis_id}: supersedes a diagnosis of another event"
                    )

        # Link endpoints, duplicates, and promotion discipline.
        seen: set[tuple[str, str, str]] = set()
        for link_id, link in links.items():
            for endpoint in ("from", "to"):
                if link[endpoint] not in events:
                    problems.append(f"link {link_id}: unknown {endpoint} event {link[endpoint]}")
            key = (link["from"], link["to"], link["kind"])
            if key in seen:
                problems.append(f"link {link_id}: duplicate edge {key}")
            seen.add(key)

        # Negative knowledge authority.
        for negative_id, entry in negative.items():
            for event_id in entry["events"]:
                if event_id not in events:
                    problems.append(
                        f"negative {negative_id}: unknown event {event_id}"
                    )
            if entry["authority"] == "certified_impossibility":
                refutation = entry.get("refutation") or {}
                event = events.get(refutation.get("event"))
                if event is None:
                    problems.append(
                        f"negative {negative_id}: certified impossibility without a refutation event"
                    )
                else:
                    derived = classify(event["outcome"])
                    if not (
                        derived["kind"] == "verified_counterexample"
                        and derived["logical_invalidity"]
                    ):
                        problems.append(
                            f"negative {negative_id}: certified impossibility is not backed by "
                            "a validated counterexample"
                        )

        # Provenance: missing sources are hard problems (above); a changed
        # source is non-fatal drift reported by provenance_drift().

        return problems

    def provenance_drift(self) -> list[dict]:
        """Recorded-vs-current provenance digest differences (non-fatal).

        A source that is *missing* is a hard problem reported by verify().  A
        source that still exists but hashes differently is drift: the event is
        preserved with its recorded digest and address, and the difference is
        reported here with both digests.  This never edits or deletes a record.
        """
        drift: list[dict] = []
        if self.repo_root is None:
            return drift
        for event_id, event in sorted(self.events().items()):
            for source in event.get("provenance", []):
                path = self.repo_root / source["path"]
                if not path.is_file():
                    continue
                current = sha256_file(path)
                if current != source["sha256"]:
                    drift.append(
                        {
                            "event_id": event_id,
                            "path": source["path"],
                            "recorded": source["sha256"],
                            "current": current,
                        }
                    )
        return drift


# ---------------------------------------------------------------------------
# Real-record ingestion
# ---------------------------------------------------------------------------

REPO_ROOT = Path(__file__).resolve().parents[2]

X86_REFUSAL = "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/refusal.json"
X86_CONTROL = "research/axis-a/observations/arm__bignum_madd__BIGNUM_MADD_CORRECT/observation.json"
RECEIPT_455 = "research/receipts/xcii455-modular-close.md"
RECEIPT_456 = "research/receipts/xcii456-cmadd-tail-channel.md"
RECEIPT_457 = "research/receipts/xcii457-cmadd-sequential.md"
RECEIPT_460 = "research/receipts/xcii460-sibling-transfer.md"
RECEIPT_464 = "research/receipts/xcii464-register-mutations.md"
RECEIPT_474 = "research/receipts/xcii474-kernel-variant-checks.md"
RECEIPT_482 = "research/receipts/xcii482-loop-identity-transfer.md"
REPLAY_455 = "tools/n25519_reduce_replay.py"

# The ``src/tools/emit.rs`` digest recorded with event c39def44 when XCII.474
# wrote that record.  The file changed afterwards, so the working-tree digest
# differs.  The store keeps the *recorded* digest so the event address stays
# reproducible, and reports the difference as non-fatal provenance drift on
# read (XCII.496 / XCII.497).  It is a recorded value, not a claim that the
# current file hashes to it.
EMIT_RS_RECORDED_SHA256 = (
    "9b61a4092bf2b24d479dd8582c1f39b1a2c20be964caf0dd775053e19dfe4468"
)

CAP_PEAK = re.compile(r"sampled_group_peak_rss_kb=(\d+)")
TABLE_DIGEST = re.compile(
    r"\|\s*`([^`]+)`[^|]*\|\s*`([0-9a-f]{64})`\s*\|"
)
INLINE_DIGEST = re.compile(r"`([^`]+)`,\s*sha256\s*`([0-9a-f]{64})`")
MANIFEST_DIGEST = re.compile(r"(object|answer)=(\S+)\s+sha256=([0-9a-f]{64})")


def _read(repo_root: Path, relative: str) -> str:
    return (repo_root / relative).read_text(encoding="utf-8")


def _source(repo_root: Path, relative: str, role: str) -> dict:
    return {
        "role": role,
        "path": relative,
        "sha256": sha256_file(repo_root / relative),
    }


def _digests(text: str) -> dict[str, str]:
    found: dict[str, str] = {}
    for pattern in (TABLE_DIGEST, INLINE_DIGEST):
        for match in pattern.finditer(text):
            found[match.group(1)] = match.group(2)
    return found


def _command(text: str, needle: str) -> str:
    lines = text.splitlines()
    index = 0
    while index < len(lines):
        if lines[index].startswith("$ "):
            parts = [lines[index][2:].strip()]
            following = index + 1
            while (
                following < len(lines)
                and lines[following].startswith("    ")
                and lines[following].strip()
            ):
                parts.append(lines[following].strip())
                following += 1
            command = " ".join(parts)
            if needle in command:
                return command
            index = following
            continue
        index += 1
    raise StoreError(f"command containing {needle!r} not found")


def _section(text: str, start: str, end: str) -> str:
    begin = text.find(start)
    if begin < 0:
        raise StoreError(f"section {start!r} not found")
    finish = text.find(end, begin + len(start))
    if finish < 0:
        raise StoreError(f"section end {end!r} not found after {start!r}")
    return text[begin:finish]


def _event(
    *,
    attempt: str,
    parent: str | None,
    obligation: str,
    context: str,
    backend: str,
    before: dict,
    outcome: dict,
    operation: dict,
    dependencies: list,
    cost: dict,
    provenance: list,
    retention_tier: str,
    retention_artifact: str | None,
    replay: dict,
    observation: dict,
    note: str,
    recorded_at: str = "2026-12-10",
) -> dict:
    derived = classify(outcome)
    return {
        "schema": SCHEMA_EVENT,
        "record_class": "observation",
        "recorded_at": recorded_at,
        "attempt": attempt,
        "parent": parent,
        "obligation": obligation,
        "context": context,
        "backend": backend,
        "before": before,
        "outcome": outcome,
        "operation": operation,
        "dependencies": dependencies,
        "cost": cost,
        "provenance": provenance,
        "retention": {"tier": retention_tier, "artifact": retention_artifact},
        "replay": replay,
        "observation": observation,
        "epistemic": {
            "category": derived["category"],
            "logical_invalidity": derived["logical_invalidity"],
            "note": note,
        },
    }


def _diagnosis(
    of: str,
    *,
    kind: str,
    confidence: str,
    relation: str,
    rationale: str,
    evidence: list,
    supersedes: str | None = None,
) -> dict:
    return {
        "schema": SCHEMA_DIAGNOSIS,
        "record_class": "diagnosis",
        "of": of,
        "kind": kind,
        "confidence": confidence,
        "relation": relation,
        "supersedes": supersedes,
        "evidence": evidence,
        "rationale": rationale,
    }


def _link(
    source: str,
    target: str,
    *,
    kind: str,
    status: str,
    evidence: list,
    note: str | None = None,
) -> dict:
    body = {
        "schema": SCHEMA_LINK,
        "record_class": "link",
        "from": source,
        "to": target,
        "kind": kind,
        "status": status,
        "evidence": evidence,
    }
    if note is not None:
        body["note"] = note
    return body


def _negative(
    *,
    kind: str,
    statement: str,
    domain: str,
    events: list,
    attempts: int,
    weight: int,
    evidence: list,
) -> dict:
    return {
        "schema": SCHEMA_NEGATIVE,
        "record_class": "negative-knowledge",
        "kind": kind,
        "statement": statement,
        "domain": domain,
        "authority": "empirical_strategy_failure",
        "evidence": evidence,
        "attempts": attempts,
        "events": events,
        "scheduling_weight": weight,
    }


def seed_real(store: FailureStore, repo_root: Path) -> dict:
    """Ingest the real failures from the committed receipts and refusal.

    Source digests are recomputed from ``repo_root``; artifact digests for
    git-ignored ``.bench`` inputs are parsed from the receipts, never typed.
    Returns counts of added/duplicate records.
    """
    repo_root = Path(repo_root)
    refusal = json.loads(_read(repo_root, X86_REFUSAL))
    receipt_455 = _read(repo_root, RECEIPT_455)
    receipt_456 = _read(repo_root, RECEIPT_456)
    receipt_457 = _read(repo_root, RECEIPT_457)
    receipt_460 = _read(repo_root, RECEIPT_460)
    section_13 = _section(receipt_460, "## 13.", "## 14.")

    digests_455 = _digests(receipt_455)
    digests_456 = _digests(receipt_456)
    digests_457 = _digests(receipt_457)
    manifest_460 = {
        match.group(1): (match.group(2), match.group(3))
        for match in MANIFEST_DIGEST.finditer(section_13)
    }
    peak_match = CAP_PEAK.search(section_13)

    counts = {"added": 0, "duplicate": 0}

    def put(kind: str, body: dict) -> str:
        record_id, added = store.put(kind, body)
        counts["added" if added else "duplicate"] += 1
        return record_id

    provenance_refusal = [_source(repo_root, X86_REFUSAL, "observation")]
    provenance_455 = [_source(repo_root, RECEIPT_455, "receipt")]
    provenance_456 = [_source(repo_root, RECEIPT_456, "receipt")]
    provenance_457 = [_source(repo_root, RECEIPT_457, "receipt")]
    provenance_460 = [_source(repo_root, RECEIPT_460, "receipt")]
    provenance_464 = [_source(repo_root, RECEIPT_464, "observation")]

    artifacts_455 = [
        {"path": path, "sha256": digest}
        for path, digest in digests_455.items()
        if path.startswith(".bench/")
    ]
    artifacts_456 = [
        {"path": path, "sha256": digest}
        for path, digest in digests_456.items()
        if path.startswith(".bench/")
    ]
    artifacts_457 = [
        {"path": path, "sha256": digest}
        for path, digest in digests_457.items()
        if path.startswith(".bench/")
    ]
    # §13's manifest elides the directory; keep the path exactly as recorded.
    artifacts_460 = [
        {"path": path, "sha256": digest}
        for key in ("object", "answer")
        if key in manifest_460
        for path, digest in [manifest_460[key]]
    ]

    # 1. x86 madd strict-admission refusal: a policy/assurance gate.
    event_x86_refusal = put(
        "event",
        _event(
            attempt="x86.bignum_madd.BIGNUM_MADD_CORRECT/strict-admission",
            parent=None,
            obligation=(
                "strict admission of a sealed observation for "
                "x86.bignum_madd.BIGNUM_MADD_CORRECT"
            ),
            context=(
                "x86; task x86.bignum_madd.BIGNUM_MADD_CORRECT; sealed-capture "
                "strict-admission gate"
            ),
            backend="sealed_capture strict-admission / adjudicate",
            before={
                "state": (
                    "no audited answer identity is available to the strict-admission "
                    "gate; the observation is null"
                ),
                "task": refusal.get("task", "x86.bignum_madd.BIGNUM_MADD_CORRECT"),
            },
            outcome={
                "type": "policy_refusal",
                "violation": refusal.get("reason", "no-audited-answer-identity"),
                "detail": (
                    "the gate refused before any observation; refusal.json records "
                    "status=refused and observation=null"
                ),
            },
            operation={
                "name": "strict-admission",
                "detail": (
                    "admit a sealed observation only when its answer identity is "
                    "audited"
                ),
            },
            dependencies=[
                {
                    "obligation": "audited answer identity",
                    "description": (
                        "strict admission requires an answer identity that the audit "
                        "accepts"
                    ),
                }
            ],
            cost={
                "wall_millis": None,
                "memory_bytes": None,
                "steps": None,
                "note": "not recorded in refusal.json",
            },
            provenance=provenance_refusal,
            retention_tier="structured",
            retention_artifact=X86_REFUSAL,
            replay={
                "status": "artifact-retained",
                "artifacts": [
                    {"path": X86_REFUSAL, "sha256": provenance_refusal[0]["sha256"]}
                ],
                "note": (
                    "refusal.json is itself the retained observation; no kernel run, "
                    "theorem or verdict is implied"
                ),
            },
            observation={
                "status": refusal.get("status"),
                "reason": refusal.get("reason"),
                "observation": refusal.get("observation"),
                "task": refusal.get("task"),
            },
            note=(
                "a policy refusal withholds assurance; it is not a false theorem. "
                "The arm madd observation is a checked control and is not ingested "
                "as a failure."
            ),
        ),
    )

    # 2. n25519 coarse modular-reduction residual (before xcii455's refinement).
    event_n25519_coarse = put(
        "event",
        _event(
            attempt="x86.bignum_madd_n25519.BIGNUM_MADD_N25519_CORRECT/close",
            parent=None,
            obligation="structural close of NatMulAddMod (a*b+c) MOD n_25519",
            context=(
                "n_25519 = 2^252 + d; four limbs; x86; query and object digests are "
                "quoted in xcii455 §1"
            ),
            backend="emit_x86 NatMulAddMod close",
            before={
                "state": (
                    "no structural close is registered; the refusal names a modular "
                    "reduction of the product-plus-addend"
                ),
                "previous_residual": "modular reduction of the product-plus-addend",
            },
            outcome={
                "type": "residual",
                "residual": "modular-reduction-of-product-plus-addend",
                "detail": (
                    "the decoded conclusion is NatMulAddMod over n_25519; no structural "
                    "close existed before the xcii455 refinement"
                ),
            },
            operation={
                "name": "modular-reduction-close",
                "detail": (
                    "emit_x86 --op madd close for BIGNUM_MADD_N25519_CORRECT and its "
                    "_alt sibling"
                ),
            },
            dependencies=[
                {
                    "obligation": "BIGNUM_MADD_N25519_CORRECT",
                    "description": "the decoded NatMulAddMod conclusion over n_25519",
                },
                {
                    "obligation": "BIGNUM_MADD_N25519_ALT_CORRECT",
                    "description": "the sibling conclusion, refused by the same close",
                },
            ],
            cost={
                "wall_millis": None,
                "memory_bytes": None,
                "steps": None,
                "note": "the refusal records no cost; emit_x86 exits rc=1",
            },
            provenance=provenance_455,
            retention_tier="diagnostic",
            retention_artifact=RECEIPT_455,
            replay={
                "status": "command-recorded-not-run",
                "command": _command(
                    receipt_455, "--theorem BIGNUM_MADD_N25519_CORRECT"
                ),
                "artifacts": artifacts_455,
                "note": (
                    "the command and .bench digests are quoted from xcii455 §1 and §7; "
                    "they were not re-run in this item (no cargo, no .bench guarantee)"
                ),
            },
            observation={
                "emitter_exit": 1,
                "answer_written": False,
                "named_residual": "modular reduction of the product-plus-addend",
                "kernel_run": False,
            },
            note=(
                "a typed residual names a discrepancy; it does not establish that the "
                "proposition is false. No answer means no sealed adjudication."
            ),
        ),
    )

    # 3. REDUCE_STEP_ARITH: the smaller named residual introduced by xcii455.
    event_reduce_step = put(
        "event",
        _event(
            attempt="x86.bignum_madd_n25519.BIGNUM_MADD_N25519_CORRECT/close-refined",
            parent=event_n25519_coarse,
            obligation="per-round conditional modular-reduction lemma REDUCE_STEP_ARITH",
            context=(
                "n_25519 = 2^252 + d; single conditional round with q = m DIV 2^252; "
                "five-round application; four limbs"
            ),
            backend="emit_x86 NatMulAddMod close (refined residual)",
            before={
                "state": (
                    "the coarse modular-reduction residual is replaced by a named "
                    "per-round conditional value lemma and its five-round application"
                ),
                "previous_residual": "modular reduction of the product-plus-addend",
            },
            outcome={
                "type": "residual",
                "residual": "REDUCE_STEP_ARITH",
                "statement": (
                    "q = m DIV 2^252, lo = m MOD 2^252, p = q*d, p < n implies "
                    "(if lo < p then lo + n - p else lo - p) = m MOD n"
                ),
                "detail": (
                    "the composition law MOD_STEP and the ring steps RING_HIGH, "
                    "RING_LOW, MOD_ADD_SELF are kernel-checked; what remains is the "
                    "per-round value selection and its bounds, the five-round "
                    "application, and the instruction-level x86 simulation"
                ),
            },
            operation={
                "name": "modular-reduction-close",
                "detail": "name the strictly smaller residual in the emitter refusal",
            },
            dependencies=[
                {
                    "obligation": "MOD_STEP",
                    "description": "kernel-checked Horner composition law (xcii455 §4)",
                },
                {
                    "obligation": "RING_HIGH",
                    "description": "kernel-checked direct-subtraction ring identity",
                },
                {
                    "obligation": "RING_LOW",
                    "description": "kernel-checked carry-through-m+n ring identity",
                },
                {
                    "obligation": "MOD_ADD_SELF",
                    "description": "kernel-checked +n idempotence",
                },
            ],
            cost={
                "wall_millis": None,
                "memory_bytes": None,
                "steps": None,
                "note": (
                    "the arithmetic replay covers 200005 cases (xcii455 §3); no "
                    "target-specific HOL proof was authored"
                ),
            },
            provenance=provenance_455
            + [_source(repo_root, REPLAY_455, "replay-script")],
            retention_tier="diagnostic",
            retention_artifact=RECEIPT_455,
            replay={
                "status": "command-recorded-not-run",
                "command": "python3 tools/n25519_reduce_replay.py",
                "artifacts": [
                    {
                        "path": REPLAY_455,
                        "sha256": sha256_file(repo_root / REPLAY_455),
                    }
                ],
                "note": (
                    "the replay reproduces the arithmetic function of the reduction "
                    "(xcii455 §3), not the failure observation and not a theorem; it "
                    "was not re-run in this item"
                ),
            },
            observation={
                "residual": "REDUCE_STEP_ARITH",
                "kernel_checked_dependencies": [
                    "MOD_STEP",
                    "RING_HIGH",
                    "RING_LOW",
                    "MOD_ADD_SELF",
                ],
                "replay_cases": 200005,
                "kernel_run": False,
            },
            note=(
                "the residual is smaller and named; it remains a mathematical "
                "residual, not a refutation. No theorem was proved in this item."
            ),
        ),
    )

    # 4. cmadd memory-destination blanket refusal (before xcii456).
    event_cmadd_memdest = put(
        "event",
        _event(
            attempt="x86.bignum_cmadd.BIGNUM_CMADD_CORRECT/lift-before-xcii456",
            parent=None,
            obligation="carry recurrence over a memory destination in the x86 typed lift",
            context=(
                "x86 cmadd; second loop stores with adc qword ptr [rsi+r10*8], r11; "
                "64-bit limbs"
            ),
            backend="arith_derive typed lift (pre-xcii456)",
            before={
                "state": (
                    "a memory destination was blanket-refused by the typed lift; the "
                    "old named two-phase gap test asserted the refusal"
                ),
                "previous_test": "a_memory_destination_carry_propagation_is_the_named_two_phase_gap",
            },
            outcome={
                "type": "unsupported_semantics",
                "operation": "read-modify-write memory destination (adc qword ptr [addr], reg)",
                "detail": (
                    "no stored-limb address, SSA phase, or memory carry recurrence was "
                    "available; the destination could not be lifted"
                ),
            },
            operation={
                "name": "stored-limb-lift",
                "detail": "lift a memory destination as a typed read-modify-write equation",
            },
            dependencies=[
                {
                    "obligation": "BIGNUM_CMADD_CORRECT",
                    "description": "the variable-length madd routine with a stored tail",
                }
            ],
            cost={
                "wall_millis": None,
                "memory_bytes": None,
                "steps": None,
                "note": "not recorded; the refusal is a lift-level capability gap",
            },
            provenance=provenance_456,
            retention_tier="structured",
            retention_artifact=RECEIPT_456,
            replay={
                "status": "not-recorded",
                "reason": (
                    "the blanket refusal was removed by xcii456 and no runnable pre-fix "
                    "revision or command is retained in the receipt; the receipt records "
                    "the change, not a replay"
                ),
            },
            observation={
                "refusal": "memory destination unsupported by the typed lift",
                "superseded_test": "a_memory_destination_carry_propagation_is_the_named_two_phase_gap",
                "kernel_run": False,
            },
            note=(
                "unsupported functionality is a capability gap, not a false theorem; "
                "no kernel verdict follows."
            ),
        ),
    )

    # 5. cmadd sequential-phase assembly gap (xcii456 outcome).
    event_cmadd_gap = put(
        "event",
        _event(
            attempt="x86.bignum_cmadd.BIGNUM_CMADD_CORRECT/close-after-xcii456",
            parent=event_cmadd_memdest,
            obligation="sequential assembly of the principal transition with the stored-limb tail",
            context=(
                "x86 cmadd; principal loop counter RCX, tail loop counter RDI; phases "
                "are disjoint CFG regions and nested=[]"
            ),
            backend="emit_x86 madd close after the stored-limb channel",
            before={
                "state": (
                    "the tail phase composes to mem[...]@1 + 2^64*c1 = mem[...]@0 + "
                    "r11@0 + c0, but the principal transition and the tail are not "
                    "assembled; nested=[] prevents the candidate path"
                ),
            },
            outcome={
                "type": "residual",
                "residual": "sequential-assembly-of-principal-transition-and-stored-limb-tail",
                "detail": (
                    "the stored-limb tail composes as its own typed recurrence; what "
                    "remains is channelling the principal terminal accumulator and "
                    "carry into the tail entry and linking the stored-limb phases "
                    "across the two loops"
                ),
            },
            operation={
                "name": "variable-length-madd-close",
                "detail": "emit_x86 --op cmadd close for BIGNUM_CMADD_CORRECT",
            },
            dependencies=[
                {
                    "obligation": "stored-limb channel",
                    "description": "typed base + index*stride address and SSA phase (xcii456 §1)",
                },
                {
                    "obligation": "BIGNUM_CMADD_CORRECT",
                    "description": "the two-phase variable-length madd routine",
                },
            ],
            cost={
                "wall_millis": None,
                "memory_bytes": None,
                "steps": None,
                "note": "emit_x86 exits rc=1 and writes no answer; no cost is recorded",
            },
            provenance=provenance_456,
            retention_tier="diagnostic",
            retention_artifact=RECEIPT_456,
            replay={
                "status": "command-recorded-not-run",
                "command": _command(receipt_456, "--theorem BIGNUM_CMADD_CORRECT"),
                "artifacts": artifacts_456,
                "note": (
                    "the command and digests are quoted from xcii456 §4.3; not re-run "
                    "in this item"
                ),
            },
            observation={
                "emitter_exit": 1,
                "answer_written": False,
                "route_lines": [
                    "reason=variable-arith form=madd phases=2 direction=down counter=RCX",
                    "reason=sequential-phase index=1 counter=RDI relation=mem[rsi@0+r10@0*8]@1 + 2 EXP 64*c1 = mem[rsi@0+r10@0*8]@0 + r11@0 + c0",
                ],
                "named_gap": "sequential assembly (T11.77.22)",
                "kernel_run": False,
            },
            note=(
                "the gap is a typed residual; the routine is not refuted and no kernel "
                "verdict exists."
            ),
        ),
    )

    # 6. cmadd sequential assembly established (xcii457), still no answer.
    event_cmadd_established = put(
        "event",
        _event(
            attempt="x86.bignum_cmadd.BIGNUM_CMADD_CORRECT/close-after-xcii457",
            parent=event_cmadd_gap,
            obligation="kernel instantiation of the assembled cmadd phase recurrences",
            context=(
                "x86 cmadd; disjoint phases ordered from the decoded CFG as 0 -> 1; "
                "handoff binds accumulator r11, carry c3 -> c0, stored limb"
            ),
            backend="emit_x86 madd close after the sequential assembler",
            before={
                "state": (
                    "the disjoint phases are ordered by the decoded control flow "
                    "(0 -> 1); every crossing quantity is checked and bound; nested is "
                    "no longer required for the assembly"
                ),
            },
            outcome={
                "type": "residual",
                "residual": "kernel-instantiation-over-decoded-bounds-and-terminal-bridge",
                "detail": (
                    "what remains is the kernel instantiation of each phase recurrence "
                    "over its own decoded bound plus the terminal stored-limb/accumulator "
                    "bridge, not the phase assembly"
                ),
            },
            operation={
                "name": "variable-length-madd-close",
                "detail": "emit_x86 --op cmadd close after the sequential assembler",
            },
            dependencies=[
                {
                    "obligation": "sequential-phase assembler",
                    "description": "CFG-derived ordering and checked handoff (xcii457 §1)",
                },
                {
                    "obligation": "stored-limb channel",
                    "description": "the xcii456 tail recurrence",
                },
            ],
            cost={
                "wall_millis": None,
                "memory_bytes": None,
                "steps": None,
                "note": "emit_x86 exits rc=1 and writes no answer; no cost is recorded",
            },
            provenance=provenance_457,
            retention_tier="diagnostic",
            retention_artifact=RECEIPT_457,
            replay={
                "status": "command-recorded-not-run",
                "command": _command(receipt_457, "--theorem BIGNUM_CMADD_CORRECT"),
                "artifacts": artifacts_457,
                "note": (
                    "the command and digests are quoted from xcii457 §2.3; not re-run "
                    "in this item. No answer file was written."
                ),
            },
            observation={
                "emitter_exit": 1,
                "answer_written": False,
                "route_lines": [
                    "reason=sequential-handoff from=0 to=1 bindings=[accumulator:r11->r11@0 (64 bits); carry:c3->c0 (64 bits); stored-limb:mem[rsi + r10*8]->mem[rsi + r10*8] (64 bits)]",
                    "reason=sequential-assembly order=[0,1] handoffs=1",
                ],
                "named_gap": "kernel instantiation of each recurrence and the terminal bridge",
                "kernel_run": False,
                "kernel_verdict": "absent",
            },
            note=(
                "the assembly is established at the typed/certificate level; no kernel "
                "verdict is claimed and no theorem is proved."
            ),
        ),
    )

    # 7. variant-A kernel tactic exception / exit conservation (§13).
    event_variant_tactic = put(
        "event",
        _event(
            attempt="x86.bignum_madd.BIGNUM_MADD_CORRECT/variantA-sealed-11G",
            parent=None,
            obligation="sealed adjudication of the renamed variant-A bignum_madd answer",
            context=(
                "x86; variant A renames all eight internal roles; sealed run made at an "
                "explicitly recorded 11G cap"
            ),
            backend="sealed_capture / HOL Light kernel tactic",
            before={
                "state": (
                    "a sealed run of the variant-A answer was started; the post-store "
                    "conservation gate was not closed"
                ),
                "answer_sha256": manifest_460.get("answer", ("", ""))[1] or None,
            },
            outcome={
                "type": "backend_exception",
                "diagnostic": (
                    'EXIT_CONSERVATION_UNCLOSED: post-store conservation; '
                    '===TACTIC EXCEPTION=== Failure("hd")'
                ),
                "detail": (
                    "the kernel close raised a tactic exception; the adjudicator "
                    "rejected the capture (adjudicator rc=1, kernel rc=0)"
                ),
            },
            operation={
                "name": "sealed-kernel-close",
                "detail": "run the sealed adjudication on the variant-A answer",
            },
            dependencies=[
                {
                    "obligation": "post-store conservation",
                    "description": "the exit-conservation gate the close must discharge",
                },
                {
                    "obligation": "variant-A object",
                    "description": "the all-eight-role renamed x86 implementation object",
                },
            ],
            cost={
                "wall_millis": None,
                "memory_bytes": (
                    int(peak_match.group(1)) * 1024 if peak_match is not None else None
                ),
                "steps": None,
                "note": (
                    "sampled_group_peak_rss_kb is quoted from the capped run in "
                    "xcii460 §13; wall time and steps are not recorded"
                ),
            },
            provenance=provenance_460,
            retention_tier="diagnostic",
            retention_artifact=RECEIPT_460,
            replay={
                "status": "command-recorded-not-run",
                "command": _command(
                    section_13,
                    "--object .bench/s2n-bignum/x86/generic/bignum_madd_variant.o",
                ),
                "artifacts": artifacts_460,
                "note": (
                    "the command and manifest digests are quoted from xcii460 §13; not "
                    "re-run in this item"
                ),
            },
            observation={
                "exit_conservation": "EXIT_CONSERVATION_UNCLOSED: post-store conservation",
                "tactic_exception": 'Failure("hd")',
                "sealed": "REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)",
                "kernel_verdict": "absent",
            },
            note=(
                "a kernel tactic exception is an implementation/tactic fault, not a "
                "mathematical refutation; no kernel verdict is claimed."
            ),
        ),
    )

    # 8. variant-A order fix, sealed run withheld by the resource gate (§14).
    event_order_fix = put(
        "event",
        _event(
            attempt="x86.bignum_madd.BIGNUM_MADD_CORRECT/variantA-sealed-after-order-fix",
            parent=event_variant_tactic,
            obligation="sealed adjudication after the invariant-window order fix",
            context=(
                "x86; variant A; inner invariant window rendered in base-power "
                "(significance) order instead of register-token order"
            ),
            backend="sealed_capture / HOL Light kernel tactic (withheld)",
            before={
                "state": (
                    "the §13 reading attributed the failure to exit-stability subgoal "
                    "indexing; the indices were already the decoded post-store "
                    "first-write states"
                ),
            },
            outcome={
                "type": "resource_exhausted",
                "limit": {
                    "resource": "memory",
                    "limit": (
                        "AGENTS.md §7a three-times-cap rule for the 11G sealed run"
                    ),
                    "observed": (
                        "available memory was below the threshold; the sealed run was "
                        "withheld and recorded as a resource decision"
                    ),
                },
                "detail": (
                    "the invariant-window order fix was applied and its regression test "
                    "passes, but the sealed kernel run was not started"
                ),
            },
            operation={
                "name": "sealed-kernel-close",
                "detail": "run the sealed adjudication after the significance-order fix",
            },
            dependencies=[
                {
                    "obligation": "significance-ordered invariant window",
                    "description": (
                        "inner_summary_lowered_with sorts LHS summands by base-power "
                        "degree (xcii460 §14.1)"
                    ),
                },
                {
                    "obligation": "resource gate",
                    "description": "three times the cap must be available before the run",
                },
            ],
            cost={
                "wall_millis": None,
                "memory_bytes": None,
                "steps": None,
                "note": "the sealed run was not started; no cost was incurred",
            },
            provenance=provenance_460,
            retention_tier="structured",
            retention_artifact=RECEIPT_460,
            replay={
                "status": "not-recorded",
                "reason": (
                    "the sealed run was withheld, so there is no observation to replay; "
                    "xcii460 §14.4 quotes the ready-to-run command but it was not executed"
                ),
            },
            observation={
                "order_fix": (
                    "inner_summary_lowered_with retains each LHS summand with its "
                    "base-power degree and stably sorts by degree ascending"
                ),
                "regression_test": (
                    "a_renamed_accumulator_invariant_is_in_significance_order passes"
                ),
                "sealed_run": "withheld by the resource gate",
                "kernel_verdict": "absent",
            },
            note=(
                "resource exhaustion is an operational limit; it neither refutes nor "
                "confirms the proposition. No kernel verdict is claimed."
            ),
        ),
    )

    # 9. schedule-reordering outer-composition residual: the outer contract
    #    refused before emission (T11.88.6 / XCII.482).
    event_sched_residual = put(
        "event",
        _event(
            recorded_at="2026-12-11",
            attempt=(
                "x86.bignum_madd.BIGNUM_MADD_CORRECT/schedule_reordering_000/"
                "outer-composition"
            ),
            parent=None,
            obligation="compose the scheduled (reordered) bignum_madd outer loop",
            context=(
                "x86; variable-length madd; schedule_reordering variants 000, 016, "
                "035-041 (9 of 50); outer/inner loop composition"
            ),
            backend="emit_x86 / arith_derive::OuterIndexRelation::derive",
            before={
                "state": (
                    "emitter at staging 0066ee0; the outer contract refused before "
                    "emission"
                ),
            },
            outcome={
                "type": "residual",
                "residual": (
                    "the outer contract refuses: the rbx loop is not contained in the "
                    "rbx loop's CFG region"
                ),
            },
            operation={
                "name": "outer-composition",
                "detail": "derive the outer index relation from the decoded step stream",
            },
            dependencies=[
                {
                    "obligation": "loop identity",
                    "description": (
                        "the outer and inner counters resolve to distinct nested CFG "
                        "regions"
                    ),
                },
            ],
            cost={
                "wall_millis": None,
                "memory_bytes": None,
                "steps": None,
            },
            provenance=provenance_464,
            retention_tier="diagnostic",
            retention_artifact=None,
            replay={
                "status": "command-recorded-not-run",
                "command": (
                    "./target/debug/emit_x86 --task "
                    "x86.bignum_madd.BIGNUM_MADD_CORRECT --query "
                    ".bench/xcii464/query/schedule_reordering_000.query --object "
                    ".bench/s2n-bignum/x86/generic/"
                    "bignum_madd_xcii464_schedule_reordering_000.o --mode answer "
                    "--out /tmp/sched000.answer"
                ),
            },
            observation={
                "object_sha256": (
                    "dd0d3ee3b7ca7d2a2512d083518098a2d71834f6bab2ce20bb8360b3126cde2f"
                ),
                "query_sha256": (
                    "2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18"
                ),
                "refusal": (
                    "the outer contract refuses: the rbx loop is not contained in the "
                    "rbx loop's CFG region"
                ),
                "status": "refused",
                "variants": [
                    "000",
                    "016",
                    "035",
                    "036",
                    "037",
                    "038",
                    "039",
                    "040",
                    "041",
                ],
            },
            note=(
                "a typed composition residual; it names a missing decoded fact, not a "
                "false theorem"
            ),
        ),
    )

    # 10. schedule-reordering kernel tactic exception: the emitted proof script
    #     still encodes the original instruction order (T11.88.6 / XCII.482).
    event_sched_kernel = put(
        "event",
        _event(
            recorded_at="2026-12-11",
            attempt=(
                "x86.bignum_madd.BIGNUM_MADD_CORRECT/schedule_reordering_000/kernel"
            ),
            parent=None,
            obligation="kernel-check the emitted schedule-reordered madd candidate",
            context="x86; schedule_reordering variant 000; sealed capture under HOL Light",
            backend="tools/sealed_capture.sh (HOL Light x86 model)",
            before={
                "state": (
                    "the candidate emits (168731 B, sha256 41effe8f...) after the "
                    "loop/counter/bound generalisation"
                ),
            },
            outcome={
                "type": "backend_exception",
                "diagnostic": 'Failure("hd")',
            },
            operation={
                "name": "sealed-capture",
                "detail": "replay the emitted answer against the object in the kernel",
            },
            dependencies=[
                {
                    "obligation": "schedule-independent proof script",
                    "description": (
                        "the generated tactic stepping must match the decoded "
                        "instruction order"
                    ),
                },
            ],
            cost={
                "wall_millis": None,
                "memory_bytes": None,
                "steps": None,
            },
            provenance=[
                _source(repo_root, RECEIPT_474, "command-shape"),
                {
                    "role": "generator",
                    "path": "src/tools/emit.rs",
                    "sha256": EMIT_RS_RECORDED_SHA256,
                },
            ],
            retention_tier="diagnostic",
            retention_artifact=None,
            replay={
                "status": "command-recorded-not-run",
                "command": (
                    "tools/cap.sh --timeout 2400 3G -- tools/sealed_capture.sh --task "
                    "x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 --statement "
                    ".bench/xcii464/query/schedule_reordering_000.query --library-dir "
                    ".bench/xcii34/gen --object "
                    ".bench/s2n-bignum/x86/generic/"
                    "bignum_madd_xcii464_schedule_reordering_000.o --answer "
                    ".bench/xcii464/answer/schedule_reordering_000.generated.answer "
                    "--exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 2400 "
                    "--workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii482/sealed_000c"
                ),
            },
            observation={
                "answer_sha256": (
                    "41effe8f610fb49ba00ddf78894b15a448cb019295fad03e98c7783cd2e816ae"
                ),
                "baseline": (
                    "variant 001, same family, closes: status=checked hyp=0 frees=0 "
                    "axiom_mask=1,2,3; strict admission refused by ObjectMismatch"
                ),
                "exception": 'Failure("hd")',
                "newly_emitted_checked": {
                    "000": 'Failure("hd")',
                    "016": 'Failure("hd")',
                    "035": 'Failure("hd")',
                    "036": 'Failure("hd")',
                    "037": 'Failure("tryfind")/Failure("dest_eq")',
                    "038": 'Failure("tryfind")/Failure("dest_eq")',
                    "039": 'Failure("tryfind")/Failure("dest_eq")',
                    "040": 'Failure("tryfind")/Failure("dest_eq")',
                    "041": 'Failure("tryfind")/Failure("dest_eq")',
                },
                "object_sha256": (
                    "dd0d3ee3b7ca7d2a2512d083518098a2d71834f6bab2ce20bb8360b3126cde2f"
                ),
                "status": "tactic-exception",
                "variant": "000",
            },
            note=(
                "a tactic fault in the emitted proof script; it is not a refutation of "
                "the theorem"
            ),
        ),
    )

    # ------------------------------------------------------------------
    # Appended diagnoses (never edits to the observations above)
    # ------------------------------------------------------------------
    diag_x86 = put(
        "diagnosis",
        _diagnosis(
            event_x86_refusal,
            kind="assurance_refusal",
            confidence="high",
            relation="confirms",
            rationale=(
                "the observation is a strict-admission policy refusal; the reason string "
                "is the whole finding and no mathematical claim follows"
            ),
            evidence=[
                {
                    "source": X86_REFUSAL,
                    "detail": "status=refused, reason=no-audited-answer-identity",
                }
            ],
        ),
    )
    diag_coarse = put(
        "diagnosis",
        _diagnosis(
            event_n25519_coarse,
            kind="mathematical_residual",
            confidence="medium",
            relation="confirms",
            rationale=(
                "a named modular-reduction residual; the emitter wrote no answer so no "
                "sealed adjudication exists"
            ),
            evidence=[
                {
                    "source": RECEIPT_455,
                    "detail": "§5 names the residual; §7 shows rc=1 and no answer file",
                }
            ],
        ),
    )
    diag_refined = put(
        "diagnosis",
        _diagnosis(
            event_reduce_step,
            kind="mathematical_residual",
            confidence="medium",
            relation="confirms",
            rationale=(
                "the residual is strictly smaller and named; the replay confirms the "
                "arithmetic function, not the machine-checked lemma"
            ),
            evidence=[
                {
                    "source": RECEIPT_455,
                    "detail": "§3 replay over 200005 cases; §4 kernel-checked lemmas",
                }
            ],
        ),
    )
    diag_memdest = put(
        "diagnosis",
        _diagnosis(
            event_cmadd_memdest,
            kind="semantic_gap",
            confidence="high",
            relation="confirms",
            rationale=(
                "a typed-lift capability gap, replaced by the stored-limb channel; it "
                "was never a claim about the routine's correctness"
            ),
            evidence=[
                {
                    "source": RECEIPT_456,
                    "detail": "§1.1 removes the blanket refusal; §3 names the typed refusals",
                }
            ],
        ),
    )
    diag_gap = put(
        "diagnosis",
        _diagnosis(
            event_cmadd_gap,
            kind="semantic_gap",
            confidence="high",
            relation="confirms",
            rationale=(
                "the remaining gap is phase assembly, not arithmetic; the answer is "
                "absent and no kernel verdict exists"
            ),
            evidence=[
                {
                    "source": RECEIPT_456,
                    "detail": "§4.3 REFUSED at close with the sequential assembly sentence",
                }
            ],
        ),
    )
    diag_established = put(
        "diagnosis",
        _diagnosis(
            event_cmadd_established,
            kind="mathematical_residual",
            confidence="medium",
            relation="confirms",
            rationale=(
                "the assembly is established at the typed/certificate level; the "
                "remaining residual is kernel instantiation and no answer was emitted"
            ),
            evidence=[
                {
                    "source": RECEIPT_457,
                    "detail": "§2.3 sequential-assembly order=[0,1] handoffs=1; no answer",
                }
            ],
        ),
    )
    diag_tactic_initial = put(
        "diagnosis",
        _diagnosis(
            event_variant_tactic,
            kind="implementation_defect",
            confidence="medium",
            relation="confirms",
            rationale=(
                "the §13 reading attributed the tactic exception to exit-stability "
                "subgoal indexing derived from the original accumulator letters"
            ),
            evidence=[
                {
                    "source": RECEIPT_460,
                    "detail": "§13 addendum: EXIT_CONSERVATION_UNCLOSED and Failure(\"hd\")",
                }
            ],
        ),
    )
    diag_tactic_corrected = put(
        "diagnosis",
        _diagnosis(
            event_variant_tactic,
            kind="representation_mismatch",
            confidence="high",
            relation="supersedes",
            supersedes=diag_tactic_initial,
            rationale=(
                "§14 corrects §13: the stability indices were already the decoded "
                "post-store first-write states; the blocker was the inner invariant's "
                "accumulator-window order"
            ),
            evidence=[
                {
                    "source": RECEIPT_460,
                    "detail": "§14.1 root cause; §14.6 supersedes the §13 diagnosis",
                },
                {
                    "source": RECEIPT_460,
                    "detail": "the significance-order regression test passes",
                },
            ],
        ),
    )
    diag_order_fix = put(
        "diagnosis",
        _diagnosis(
            event_order_fix,
            kind="resource_exhaustion",
            confidence="high",
            relation="confirms",
            rationale=(
                "the sealed run was withheld by the resource gate; the order fix is "
                "unverified by a kernel run and no verdict is claimed"
            ),
            evidence=[
                {
                    "source": RECEIPT_460,
                    "detail": "§14.4 records available memory below three times the cap",
                }
            ],
        ),
    )

    # Diagnoses for the schedule-reordering residual chain (T11.88.6 / XCII.482).
    diag_sched_kernel = put(
        "diagnosis",
        _diagnosis(
            event_sched_kernel,
            kind="tactic_failure",
            confidence="high",
            relation="confirms",
            rationale=(
                "Emission transferred to all nine schedules, but the generated proof "
                "script still encodes the original instruction order. The baseline "
                "variant 001 closes, so the kernel is sound and the object is "
                "checkable; the residual is in the candidate, not the kernel. A "
                "schedule-independent proof-script generator (out of the allowed file "
                "scope) is still required."
            ),
            evidence=[
                {
                    "source": "src/tools/emit.rs",
                    "detail": (
                        "the X86_VACCSTEP_KEEP_TAC / simulation stepping is generated "
                        "from the step stream and is sensitive to the exact instruction "
                        "order"
                    ),
                },
                {
                    "source": RECEIPT_464,
                    "detail": (
                        "the schedule operator was recorded as emission-level only; no "
                        "kernel verdict was claimed for it"
                    ),
                },
            ],
        ),
    )
    diag_sched_residual = put(
        "diagnosis",
        _diagnosis(
            event_sched_residual,
            kind="abstraction_gap",
            confidence="high",
            relation="corrects",
            rationale=(
                "The refusal was not a genuine non-nesting. A register reused across "
                "the two loops made the first-update lookup return the same innermost "
                "loop for both counters, and the phase counter was mis-selected when a "
                "flag-preserving instruction sat between the compare and its branch. "
                "The mechanism is loop/test selection by adjacency rather than by CFG "
                "structure."
            ),
            evidence=[
                {
                    "source": "src/tools/arith_derive/eliminate.rs",
                    "detail": (
                        "loop_of_counter took the first counter update and its innermost "
                        "loop, so one register carrying two counters returned one region "
                        "for both"
                    ),
                },
                {
                    "source": "src/tools/shape.rs",
                    "detail": (
                        "test_register inspected only the instruction immediately before "
                        "the branch, so a scheduled flag-preserving mov hid the cmp and "
                        "the outer phase fell back to the inner counter"
                    ),
                },
            ],
        ),
    )

    # ------------------------------------------------------------------
    # Causal / structural links
    # ------------------------------------------------------------------
    put(
        "link",
        _link(
            event_n25519_coarse,
            event_reduce_step,
            kind="refines",
            status="established",
            evidence=[
                {
                    "source": RECEIPT_455,
                    "detail": "§5 replaces the coarse residual with REDUCE_STEP_ARITH and its application",
                }
            ],
        ),
    )
    put(
        "link",
        _link(
            event_cmadd_memdest,
            event_cmadd_gap,
            kind="resolved_by",
            status="established",
            evidence=[
                {
                    "source": RECEIPT_456,
                    "detail": "§1.1 stored-limb address/read/write composes the tail recurrence; §4.3 relation",
                }
            ],
        ),
    )
    put(
        "link",
        _link(
            event_cmadd_gap,
            event_cmadd_established,
            kind="resolved_by",
            status="established",
            evidence=[
                {
                    "source": RECEIPT_457,
                    "detail": "§2.3 order=[0,1] handoffs=1; the assembly no longer requires nested",
                }
            ],
        ),
    )
    put(
        "link",
        _link(
            event_cmadd_established,
            event_cmadd_gap,
            kind="depends_on",
            status="established",
            evidence=[
                {
                    "source": RECEIPT_457,
                    "detail": "the assembler composes the xcii456 stored-limb channel; it does not replace it",
                }
            ],
        ),
    )
    put(
        "link",
        _link(
            event_variant_tactic,
            event_order_fix,
            kind="resolved_by",
            status="hypothesis",
            evidence=[
                {
                    "source": RECEIPT_460,
                    "detail": "§14.1 root-cause fix and passing regression test",
                }
            ],
            note=(
                "the root cause is fixed at the emitter level, but no sealed kernel run "
                "was made; the resolution is not independently established"
            ),
        ),
    )
    put(
        "link",
        _link(
            event_order_fix,
            event_variant_tactic,
            kind="caused_by",
            status="hypothesis",
            evidence=[
                {
                    "source": RECEIPT_460,
                    "detail": "§14 is the follow-up task to the §13 tactic exception",
                }
            ],
            note="task sequencing is documented; mechanistic causality is not proved",
        ),
    )
    put(
        "link",
        _link(
            event_sched_residual,
            event_sched_kernel,
            kind="refines",
            status="established",
            evidence=[
                {
                    "source": RECEIPT_482,
                    "detail": (
                        "the loop-identity refusal no longer occurs; the same schedules "
                        "now emit and fail at the kernel tactic stage"
                    ),
                }
            ],
            note=(
                "the original outer-composition residual is refined to the remaining "
                "schedule-sensitive kernel tactic failure"
            ),
        ),
    )

    # ------------------------------------------------------------------
    # Negative knowledge: empirical only, zero certified impossibilities
    # ------------------------------------------------------------------
    put(
        "negative",
        _negative(
            kind="semantic_gap",
            statement=(
                "a memory destination without a typed stored-limb address cannot be "
                "lifted into the carry recurrence"
            ),
            domain="x86 typed lift: memory destination without a typed stored-limb address",
            events=[event_cmadd_memdest],
            attempts=1,
            weight=1,
            evidence=[
                {
                    "source": RECEIPT_456,
                    "detail": "§1 replaces the blanket refusal with a typed channel",
                }
            ],
        ),
    )
    put(
        "negative",
        _negative(
            kind="semantic_gap",
            statement=(
                "requiring a nested phase pair leaves disjoint sequential phases "
                "unassembled in the madd answer path"
            ),
            domain="x86 madd answer path: nested-only phase assembly",
            events=[event_cmadd_gap],
            attempts=1,
            weight=1,
            evidence=[
                {
                    "source": RECEIPT_457,
                    "detail": "§1 the block is deliberately not gated on plan.nested",
                }
            ],
        ),
    )
    put(
        "negative",
        _negative(
            kind="representation_mismatch",
            statement=(
                "register-token order is not significance order for a renamed "
                "accumulator window"
            ),
            domain="positional invariant renderer: register-token iteration order",
            events=[event_variant_tactic, event_order_fix],
            attempts=1,
            weight=2,
            evidence=[
                {
                    "source": RECEIPT_460,
                    "detail": "§14.1 the token order produced B*mid + low + B^2*high",
                }
            ],
        ),
    )

    store.write_index()
    return counts


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def _resolve(store: FailureStore, prefix: str) -> str:
    events = store.events()
    if prefix in events:
        return prefix
    matches = [event_id for event_id in events if event_id.startswith(prefix)]
    if not matches:
        raise StoreError(f"no event id starts with {prefix!r}")
    if len(matches) > 1:
        raise StoreError(
            f"ambiguous prefix {prefix!r}: " + ", ".join(sorted(matches))
        )
    return matches[0]


def _cmd_list(store: FailureStore) -> int:
    events = store.events()
    if not events:
        print("no events")
        return 0
    for event_id in sorted(events):
        event = events[event_id]
        derived = classify(event["outcome"])
        print(
            f"{event_id}  {event['outcome']['type']:<22} {derived['category']:<26} "
            f"{event['obligation']}"
        )
    return 0


def _cmd_show(store: FailureStore, prefix: str) -> int:
    event_id = _resolve(store, prefix)
    event = store.events()[event_id]
    diagnoses = [
        d for d in store.diagnoses().values() if d["of"] == event_id
    ]
    links = [
        link
        for link in store.links().values()
        if event_id in (link["from"], link["to"])
    ]
    negative = [
        entry for entry in store.negative().values() if event_id in entry["events"]
    ]
    print(f"id={event_id}")
    print(json.dumps(event, sort_keys=True, indent=2, ensure_ascii=False))
    print(f"\ndiagnoses={len(diagnoses)}")
    print(json.dumps(sorted(diagnoses, key=lambda d: d["id"]), sort_keys=True, indent=2, ensure_ascii=False))
    print(f"\nlinks={len(links)}")
    print(json.dumps(sorted(links, key=lambda l: l["id"]), sort_keys=True, indent=2, ensure_ascii=False))
    print(f"\nnegative_knowledge={len(negative)}")
    print(json.dumps(sorted(negative, key=lambda n: n["id"]), sort_keys=True, indent=2, ensure_ascii=False))
    return 0


def _cmd_graph(store: FailureStore) -> int:
    links = store.links()
    if not links:
        print("no links")
        return 0
    for link in sorted(
        links.values(), key=lambda l: (l["from"], l["kind"], l["to"])
    ):
        print(
            f"{link['from'][:12]} --{link['kind']}[{link['status']}]--> "
            f"{link['to'][:12]}  ({EDGE_MEANING[link['kind']]})"
        )
    counts = store.index()["counts"]
    print(
        f"\nlinks={counts['links']} established={counts['links_established']} "
        f"hypothesis={counts['links_hypothesis']}"
    )
    return 0


def _cmd_negative(store: FailureStore) -> int:
    index = store.index()
    entries = store.negative()
    if not entries:
        print("no negative knowledge")
        return 0
    for entry in sorted(entries.values(), key=lambda e: e["id"]):
        may_exclude, _ = store.may_exclude(entry["domain"])
        print(
            f"{entry['id'][:12]}  {entry['authority']:<28} "
            f"may_exclude={str(may_exclude).lower():<5} weight={entry['scheduling_weight']}  "
            f"{entry['domain']}"
        )
        print(f"             {entry['statement']}")
    counts = index["counts"]
    print(
        f"\ncertified_impossibilities={counts['certified_impossibilities']} "
        f"empirical_strategy_failures={counts['empirical_strategy_failures']}"
    )
    return 0


def _cmd_verify(store: FailureStore) -> int:
    problems = store.verify()
    drift = store.provenance_drift()
    index = store.index()
    counts = index["counts"]
    print(
        f"events={counts['events']} diagnoses={counts['diagnoses']} "
        f"links={counts['links']} negative={counts['negative_knowledge']} "
        f"certified_impossibilities={counts['certified_impossibilities']} "
        f"logical_refutations={counts['logical_refutations']}"
    )
    if problems:
        for problem in problems:
            print(f"PROBLEM {problem}")
    # Drift is named and non-fatal: the event keeps its recorded digest, so a
    # changed source is reported here but does not make the store invalid.
    for item in drift:
        print(
            f"PROVENANCE_DRIFT event {item['event_id']} {item['path']} "
            f"recorded {item['recorded']} current {item['current']}"
        )
    if drift:
        print(
            f"provenance_drift={len(drift)} (non-fatal: recorded source changed; "
            "event preserved, not rewritten)"
        )
    if problems:
        return 1
    print("ok")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--root",
        default=str(REPO_ROOT / "research" / "failures"),
        help="store directory (default: research/failures)",
    )
    sub = parser.add_subparsers(dest="command", required=True)

    sub.add_parser("seed-real", help="ingest the real committed failures")
    sub.add_parser("index", help="rebuild index.json from the records")
    sub.add_parser("list", help="list events")
    show = sub.add_parser("show", help="show one event by id or unique prefix")
    show.add_argument("prefix")
    sub.add_parser("graph", help="print the link graph")
    sub.add_parser("negative", help="print negative knowledge and authority")
    sub.add_parser("verify", help="verify addresses, provenance and cross-references")

    args = parser.parse_args(argv)
    store = FailureStore(Path(args.root), repo_root=REPO_ROOT)

    try:
        if args.command == "seed-real":
            counts = seed_real(store, REPO_ROOT)
            print(
                f"seed-real: added={counts['added']} duplicate={counts['duplicate']} "
                f"root={store.root}"
            )
            return 0
        if args.command == "index":
            path = store.write_index()
            print(f"wrote {path}")
            return 0
        if args.command == "list":
            return _cmd_list(store)
        if args.command == "show":
            return _cmd_show(store, args.prefix)
        if args.command == "graph":
            return _cmd_graph(store)
        if args.command == "negative":
            return _cmd_negative(store)
        if args.command == "verify":
            return _cmd_verify(store)
    except StoreError as error:
        print(f"error: {error}", file=sys.stderr)
        return 2
    return 2  # pragma: no cover


if __name__ == "__main__":
    sys.exit(main())
