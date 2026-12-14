#!/usr/bin/env python3
"""Canonical current-evidence resolver for the dependency-closure ledger (XCII.335).

The XCII.25 replay ledger is append-only: the top-level `rows` hold the base
evidence, and later `*_extension` objects carry replacement rows for artefacts
whose emitted bytes changed. Reading only `rows` selects the historical identity;
selecting the "latest" row without validation can silently accept a stale or
conflicting replacement.

This tool folds the validated replacement events over the base evidence and
refuses, rather than guesses, in four cases:

* a replacement names a task that is not in the base evidence (`unknown-task`);
* two replacements for one task occur in the same extension (`conflict`);
* a replacement records a `previous_answer_sha256` that is not the identity it is
  replacing at that point in the fold (`stale-previous`);
* a hash is missing or malformed (`invalid-hash`).

An optional `identity_rebinding.tasks` list is cross-checked against the folded
rows; a disagreement is reported as `rebinding-row-mismatch`. The base evidence is
never rewritten.

Admission is fail-closed: every row that becomes current must record a `PASS` in
the genuine session with axiom mask `[1,2,3]`, `nhyps = 0` and `nfrees = 0`
(`invalid-evidence` otherwise), and every actual identity change must name the
identity it replaces (`missing-previous` when it does not). `--out` is written
atomically and **only after** the fold is admitted, so a rejected or partial
resolution can never be consumed as a current audit.

Observation and transcript are distinct (T11.59.3.2).  `observation_identity` is
the canonical structured verdict (task, status, answer digest, axiom mask,
hypothesis/free-variable counts and the identity fields present).
`transcript_identity` is the digest of the actual captured execution record, and
is `None` unless the row records one (a `*transcript*` digest, or a transcript
path that exists).  Neither is the replay-ledger digest.

The frozen engine descriptor is exhaustively schema-validated before any
identity is derived (T11.59.3.3).  Every required artifact record must carry
`path`, `bytes`, `sha256` and `present`, and `present` must be true; an
incomplete inventory is a refusal, never a digest of the partial inventory.
`verify_bytes=True` additionally re-hashes each artifact where a filesystem root
is supplied: a missing file is always a refusal, and a byte mismatch is a refusal
unless the caller asks for the separate authenticity report
(`refuse_mismatch=False`).

Usage:
    python3 tools/current_evidence.py --check
    python3 tools/current_evidence.py --out /tmp/current-identity-audit.json
    python3 tools/current_evidence.py --self-test

`--out` also records the **separate** freeze identities derived from the frozen
descriptor (`research/sealed/frozen.json`, or `--frozen PATH`):

* `target_manifest_sha256` -- the SHA-256 of `research/sealed/targets.json`
  (the frozen *task* manifest), which is what `frozen.json:manifest_sha256`
  has always held;
* `engine_sha256` -- canonical SHA-256 over the engine binaries, `Cargo.lock`
  and the dependency closure;
* `kernel_environment_sha256` -- canonical SHA-256 over the HOL entry
  point/library and the kernel scripts;
* `replay_sha256` / `ledger_sha256` -- the replay-ledger bytes digest.

These are distinct identities from distinct artefacts.  In particular,
`manifest_sha256` is **not** the kernel environment: changing a kernel script or
engine binary while leaving `targets.json` untouched would not move it.  The
deprecated `engine_manifest_sha256` field is kept only as an alias for
`target_manifest_sha256` (what it always was).

A committed sealed evidence bundle (`research/evidence/<name>/MANIFEST.json`,
schema `tekmerion.evidence-bundle/1`) supplies a **separate** certificate
identity for its task.  When such a bundle exists, the audit entry names it as
`certificate_answer_sha256` with `certificate_source` and records whether it
matches the replay identity (`certificate_matches_answer_sha256`).  This is a
companion field only: `answer_sha256` remains the replay-ledger identity and is
never rewritten to the sealed certificate digest, nor is a bundle digest
trusted unless `answer.answer` re-hashes to both the manifest digest and its
`files` entry.

Exit: 0 on a clean fold (and on `--self-test`), 1 on any rejection or missing
accepted task, 2 on an I/O or schema error.
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import json
import os
import re
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REPLAY = ROOT / "research" / "receipts" / "xcii25-dependency-closed-replay.json"
COVERAGE = ROOT / "research" / "axis-a" / "coverage.csv"
FROZEN = ROOT / "research" / "sealed" / "frozen.json"
TARGET_MANIFEST = ROOT / "research" / "sealed" / "targets.json"
EVIDENCE_DIR = ROOT / "research" / "evidence"
EVIDENCE_BUNDLE_SCHEMA = "tekmerion.evidence-bundle/1"
SCHEMA = "tekmerion.current-identity-audit.v1"
HEX64 = re.compile(r"^[0-9a-f]{64}$")


class ResolveError(Exception):
    pass


def is_sha256(value) -> bool:
    return isinstance(value, str) and bool(HEX64.match(value))


# ---------------------------------------------------------------------------
# Separate identities
# ---------------------------------------------------------------------------
#
# `frozen.json` carries several different identities.  `manifest_sha256` is the
# SHA-256 of `research/sealed/targets.json` -- the frozen TASK manifest -- not
# the engine and not the HOL kernel environment.  The helpers below derive each
# identity from its own artefact and fail closed (a 64-hex digest or `None`),
# never borrowing one for another.

ENGINE_IDENTITY_FIELDS = ("engine_binaries", "cargo_lock", "dependency_closure")
KERNEL_IDENTITY_FIELDS = ("hol", "kernel_library")

# Every artifact record in the frozen descriptor must carry exactly these fields
# (T11.59.3.3).  `present` must be true: a record that declares an artifact absent
# leaves the inventory incomplete, which is a refusal, not a partial digest.
FROZEN_RECORD_FIELDS = ("path", "bytes", "sha256", "present")

# Per-row field names a replay row may use to record the engine/kernel identity
# that was actually in force when its verdict was adjudicated.  Historical rows
# record none of these, so their component is unavailable -- the current freeze
# is never back-filled.
ENGINE_ROW_FIELDS = (
    "engine_sha256",
    "engine_identity_sha256",
    "adjudication_engine_sha256",
)
KERNEL_ROW_FIELDS = (
    "kernel_environment_sha256",
    "kernel_identity_sha256",
    "adjudication_kernel_sha256",
    "kernel_patch_sha256",
)

OBSERVATION_CORE_FIELDS = (
    "task",
    "status",
    "answer_sha256",
    "axiom_mask_ids",
    "nhyps",
    "nfrees",
)
OBSERVATION_OPTIONAL_FIELDS = ("arch", "identity")

# A row may record the digest of the actual captured execution record under any
# of these names.  No replay row carries one today, so the component is
# unavailable for historical rows rather than borrowed from the observation or
# the replay ledger.
TRANSCRIPT_ROW_FIELDS = (
    "transcript_sha256",
    "capture_transcript_sha256",
    "replay_transcript_sha256",
    "execution_transcript_sha256",
)
TRANSCRIPT_PATH_FIELDS = ("transcript_path", "capture_transcript_path")


def canonical_json_sha256(obj) -> str:
    """SHA-256 of a canonical JSON encoding (sorted keys, no whitespace)."""
    material = json.dumps(
        obj, sort_keys=True, separators=(",", ":"), ensure_ascii=False
    )
    return hashlib.sha256(material.encode("utf-8")).hexdigest()


def _validated(value) -> str | None:
    if not isinstance(value, str):
        return None
    value = value.strip().lower()
    return value if is_sha256(value) else None


def target_manifest_from_doc(doc) -> str | None:
    """The TARGET manifest digest, or None.

    `frozen.json:manifest_sha256` is the SHA-256 of
    `research/sealed/targets.json` (the frozen task manifest).  It is documented
    here as the target manifest, *not* the engine or kernel environment.
    """
    if not isinstance(doc, dict):
        return None
    return _validated(doc.get("manifest_sha256"))


def engine_identity_from_doc(doc) -> str | None:
    """Canonical SHA-256 over the engine binaries, Cargo.lock and dependency closure."""
    if not isinstance(doc, dict):
        return None
    if any(name not in doc for name in ENGINE_IDENTITY_FIELDS):
        return None
    binaries = doc.get("engine_binaries")
    lock = doc.get("cargo_lock")
    closure = doc.get("dependency_closure")
    if not isinstance(binaries, list) or not binaries:
        return None
    if not isinstance(lock, dict) or not isinstance(closure, list):
        return None
    if not all(isinstance(entry, dict) for entry in binaries):
        return None
    return canonical_json_sha256(
        {
            "engine_binaries": binaries,
            "cargo_lock": lock,
            "dependency_closure": closure,
        }
    )


def kernel_identity_from_doc(doc) -> str | None:
    """Canonical SHA-256 over the HOL entry/library and kernel scripts.

    The ISA semantics model is the separate `semantics` component, so it is not
    folded in here.  A result equal to the target-manifest digest is refused
    (`None`): the kernel identity must never borrow the manifest identity.
    """
    if not isinstance(doc, dict):
        return None
    hol = doc.get("hol")
    library = doc.get("kernel_library")
    if not isinstance(hol, dict) or not isinstance(library, list) or not library:
        return None
    digest = canonical_json_sha256({"hol": hol, "kernel_library": library})
    if digest == target_manifest_from_doc(doc):
        return None
    return digest


def row_recorded_identity(row, fields) -> str | None:
    """The first valid 64-hex digest a row records for `fields`, else None."""
    if not isinstance(row, dict):
        return None
    for field in fields:
        value = _validated(row.get(field))
        if value is not None:
            return value
    return None


def observation_identity(row) -> str | None:
    """Canonical structured verdict digest for this observation, or None.

    Canonical JSON over the fields that constitute the observation (task,
    status, answer digest, axiom mask, hypothesis/free-variable counts and the
    arch/identity fields actually present).  This is the structured verdict, not
    the captured execution record and not the replay-ledger digest.  Missing or
    malformed required fields make it unavailable rather than guessed.
    """
    if not isinstance(row, dict):
        return None
    task = row.get("task")
    status = row.get("status")
    answer = _validated(row.get("answer_sha256"))
    mask = row.get("axiom_mask_ids")
    if not isinstance(task, str) or not task:
        return None
    if not isinstance(status, str) or not status:
        return None
    if answer is None:
        return None
    if not isinstance(mask, list) or not mask:
        return None
    if row.get("nhyps") is None or row.get("nfrees") is None:
        return None
    observation = {
        "task": task,
        "status": status,
        "answer_sha256": answer,
        "axiom_mask_ids": mask,
        "nhyps": row.get("nhyps"),
        "nfrees": row.get("nfrees"),
    }
    for field in OBSERVATION_OPTIONAL_FIELDS:
        if field in row and row.get(field) is not None:
            observation[field] = row.get(field)
    return canonical_json_sha256(observation)


def transcript_identity(row, root=None) -> str | None:
    """Digest of the actual captured execution record, or None.

    This is deliberately *not* the structured observation and *not* the replay
    ledger.  A row that records a capture digest under a `*transcript*` field
    binds it; a row that records a transcript path binds the SHA-256 of those
    bytes when the file exists.  A historical replay row records neither, so the
    component is unavailable (`None`) rather than borrowed.
    """
    if not isinstance(row, dict):
        return None
    for field in TRANSCRIPT_ROW_FIELDS:
        digest = _validated(row.get(field))
        if digest is not None:
            return digest
    if root is not None:
        for field in TRANSCRIPT_PATH_FIELDS:
            raw = row.get(field)
            if not isinstance(raw, str) or not raw.strip():
                continue
            full = raw if os.path.isabs(raw) else os.path.join(root, raw)
            if os.path.isfile(full):
                with open(full, "rb") as handle:
                    return hashlib.sha256(handle.read()).hexdigest()
    return None


def verdict_identity(row) -> str | None:
    """Canonical digest of the verdict fields used by K_observation, or None."""
    if not isinstance(row, dict):
        return None
    status = row.get("status")
    mask = row.get("axiom_mask_ids")
    if not isinstance(status, str) or not status:
        return None
    if not isinstance(mask, list) or not mask:
        return None
    if row.get("nhyps") is None or row.get("nfrees") is None:
        return None
    return canonical_json_sha256(
        {
            "status": status,
            "axiom_mask_ids": mask,
            "nhyps": row.get("nhyps"),
            "nfrees": row.get("nfrees"),
        }
    )


def _record_problem(kind: str, entry) -> str | None:
    """Return a schema problem for one artifact record, or None when it is complete."""
    if not isinstance(entry, dict):
        return f"{kind}:not-an-object"
    for field in FROZEN_RECORD_FIELDS:
        if field not in entry:
            return f"{kind}:missing-{field}"
    path = entry.get("path")
    if not isinstance(path, str) or not path.strip():
        return f"{kind}:bad-path"
    size = entry.get("bytes")
    if isinstance(size, bool) or not isinstance(size, int) or size < 0:
        return f"{kind}:bad-bytes"
    if not is_sha256(entry.get("sha256")):
        return f"{kind}:bad-sha256"
    if entry.get("present") is not True:
        return f"{kind}:absent"
    return None


def validate_frozen_descriptor(
    doc, root=None, verify_bytes: bool = False, refuse_mismatch: bool = True
) -> None:
    """Require the exhaustive frozen-descriptor schema before deriving anything.

    Every required inventory (`engine_binaries`, `kernel_library`, `hol.entry_point`,
    `hol.library`, `cargo_lock`, `dependency_closure`) must be present, nonempty
    and complete.  A missing field, a malformed value, or a record that declares
    its artifact absent is a refusal: an identity derived from an incomplete
    inventory would name a different environment than the one the verdict is
    about.

    With `verify_bytes=True` and a filesystem `root`, each artifact must exist and
    is re-hashed.  A missing file is always a refusal.  A byte mismatch is a
    refusal when `refuse_mismatch` is true (the strict check); the production
    fold sets it false so the mismatch is reported by the separate authenticity
    output while the identity stays bound to the descriptor's pin.
    """
    if not isinstance(doc, dict):
        raise ResolveError("frozen descriptor is not an object")
    schema = doc.get("schema")
    if not isinstance(schema, str) or not schema.strip():
        raise ResolveError("frozen descriptor has no `schema`")
    if not is_sha256(doc.get("manifest_sha256")):
        raise ResolveError(
            "frozen descriptor has no valid target manifest digest "
            "(`manifest_sha256`, the SHA-256 of research/sealed/targets.json)"
        )

    engine = doc.get("engine_binaries")
    if not isinstance(engine, list) or not engine:
        raise ResolveError("frozen descriptor has no nonempty `engine_binaries`")
    kernel = doc.get("kernel_library")
    if not isinstance(kernel, list) or not kernel:
        raise ResolveError("frozen descriptor has no nonempty `kernel_library`")
    hol = doc.get("hol")
    if not isinstance(hol, dict):
        raise ResolveError("frozen descriptor has no `hol` object")
    entry_point = hol.get("entry_point")
    library = hol.get("library")
    if not isinstance(library, list) or not library:
        raise ResolveError("frozen descriptor has no nonempty `hol.library`")
    lock = doc.get("cargo_lock")
    closure = doc.get("dependency_closure")
    if not isinstance(closure, list) or not closure:
        raise ResolveError("frozen descriptor has no nonempty `dependency_closure`")
    for item in closure:
        if (
            not isinstance(item, dict)
            or not isinstance(item.get("name"), str)
            or not item.get("name")
            or not isinstance(item.get("version"), str)
            or not item.get("version")
        ):
            raise ResolveError(
                "frozen descriptor `dependency_closure` entry is malformed "
                "(expected {name, version})"
            )

    records = [("engine_binaries", item) for item in engine]
    records += [("kernel_library", item) for item in kernel]
    records += [("hol.entry_point", entry_point)]
    records += [("hol.library", item) for item in library]
    records += [("cargo_lock", lock)]
    for kind, item in records:
        problem = _record_problem(kind, item)
        if problem is not None:
            raise ResolveError(f"frozen descriptor {problem}")
        if verify_bytes and root is not None:
            path = item["path"]
            full = path if os.path.isabs(path) else os.path.join(root, path)
            if not os.path.isfile(full):
                raise ResolveError(
                    f"frozen descriptor {kind} artifact is missing: {path}"
                )
            with open(full, "rb") as handle:
                actual = hashlib.sha256(handle.read()).hexdigest()
            recorded = item["sha256"].strip().lower()
            if actual != recorded and refuse_mismatch:
                raise ResolveError(
                    f"frozen descriptor {kind} artifact does not match its recorded "
                    f"sha256: {path} recorded={recorded} actual={actual}"
                )


def frozen_artifact_results(doc, root) -> list[tuple[str, str | None, str, str]]:
    """Authenticity of each frozen-descriptor artifact: (kind, path, value, reason).

    `value` is `yes` when the file's bytes hash to the recorded SHA-256, `no` on a
    mismatch, and `unknown` when the bytes are unavailable.  This is a separate
    output from the identity derivation: the derivation refuses an incomplete
    inventory, while this report says whether the pinned bytes are the bytes on
    disk (T11.59.3.3, T11.59.3.1 distinctness).
    """
    results: list[tuple[str, str | None, str, str]] = []

    def add(kind: str, item) -> None:
        problem = _record_problem(kind, item)
        path = item.get("path") if isinstance(item, dict) else None
        if problem is not None:
            results.append((kind, path, "unknown", problem))
            return
        full = item["path"] if os.path.isabs(item["path"]) else os.path.join(root, item["path"])
        if not os.path.isfile(full):
            results.append((kind, item["path"], "unknown", f"bytes-unavailable:{item['path']}"))
            return
        with open(full, "rb") as handle:
            actual = hashlib.sha256(handle.read()).hexdigest()
        recorded = item["sha256"].strip().lower()
        if actual != recorded:
            results.append(
                (
                    kind,
                    item["path"],
                    "no",
                    f"digest-mismatch:recorded={recorded}:actual={actual}",
                )
            )
        else:
            results.append((kind, item["path"], "yes", ""))

    if not isinstance(doc, dict):
        return results
    for item in doc.get("engine_binaries") or []:
        add("engine_binaries", item)
    for item in doc.get("kernel_library") or []:
        add("kernel_library", item)
    hol = doc.get("hol") or {}
    if isinstance(hol, dict):
        add("hol.entry_point", hol.get("entry_point"))
        for item in hol.get("library") or []:
            add("hol.library", item)
    add("cargo_lock", doc.get("cargo_lock"))
    return results


def frozen_authenticity(doc, root) -> tuple[str, str]:
    """Three-valued authenticity over every frozen-descriptor artifact."""
    results = frozen_artifact_results(doc, root)
    if not results:
        return "unknown", "no-artifacts"
    if any(value == "no" for _, _, value, _ in results):
        return "no", ""
    if any(value == "unknown" for _, _, value, _ in results):
        return "unknown", ""
    return "yes", ""


def frozen_identities_from_doc(
    doc, root=None, verify_bytes: bool = False, refuse_mismatch: bool = True
) -> dict:
    """Derive the three freeze identities from one descriptor, fail closed.

    Returns `{target_manifest_sha256, engine_sha256,
    kernel_environment_sha256}`.  A missing/malformed field, or two identities
    collapsing to one digest, is a refusal: no identity is borrowed from
    another artefact.
    """
    target = target_manifest_from_doc(doc)
    validate_frozen_descriptor(
        doc, root=root, verify_bytes=verify_bytes, refuse_mismatch=refuse_mismatch
    )
    if target is None:
        raise ResolveError(
            "frozen descriptor has no valid target manifest digest "
            "(manifest_sha256, the SHA-256 of research/sealed/targets.json)"
        )
    engine = engine_identity_from_doc(doc)
    if engine is None:
        raise ResolveError(
            "frozen descriptor cannot name the engine identity "
            "(engine_binaries + cargo_lock + dependency_closure)"
        )
    kernel = kernel_identity_from_doc(doc)
    if kernel is None:
        raise ResolveError(
            "frozen descriptor cannot name the kernel identity "
            "(hol + kernel_library), or it equals the target manifest digest"
        )
    if len({target, engine, kernel}) != 3:
        raise ResolveError(
            "target manifest, engine and kernel identities are not distinct"
        )
    return {
        "target_manifest_sha256": target,
        "engine_sha256": engine,
        "kernel_environment_sha256": kernel,
    }


def load_frozen_document(path: Path) -> dict:
    """Read and parse a frozen descriptor once, returning the document."""
    try:
        data = path.read_bytes()
    except OSError as exc:
        raise ResolveError(f"cannot read frozen descriptor {path}: {exc}") from exc
    try:
        doc = json.loads(data)
    except json.JSONDecodeError as exc:
        raise ResolveError(f"frozen descriptor {path} is not valid JSON: {exc}") from exc
    if not isinstance(doc, dict):
        raise ResolveError(f"frozen descriptor {path} is not an object")
    return doc


def load_frozen_identities(
    path: Path, verify_bytes: bool = False, refuse_mismatch: bool = True
) -> dict:
    """Read a frozen descriptor and return its three separate identities.

    The descriptor is always schema-validated; `verify_bytes=True` also requires
    every artifact file to exist and re-hashes it (`refuse_mismatch=False` reports
    a mismatch through the separate authenticity output instead of refusing).
    """
    doc = load_frozen_document(path)
    return frozen_identities_from_doc(
        doc, root=ROOT, verify_bytes=verify_bytes, refuse_mismatch=refuse_mismatch
    )


def load_target_manifest(path: Path) -> str:
    """Read a frozen descriptor and return its TARGET manifest digest."""
    try:
        data = path.read_bytes()
    except OSError as exc:
        raise ResolveError(f"cannot read frozen descriptor {path}: {exc}") from exc
    try:
        doc = json.loads(data)
    except json.JSONDecodeError as exc:
        raise ResolveError(f"frozen descriptor {path} is not valid JSON: {exc}") from exc
    manifest = target_manifest_from_doc(doc)
    if manifest is None:
        raise ResolveError(
            f"frozen descriptor {path} has no valid target manifest digest "
            "(manifest_sha256)"
        )
    return manifest


# Deprecated compatibility aliases.  These names used to imply the value was a
# KERNEL/ENGINE identity.  It is the TARGET manifest digest (SHA-256 of
# research/sealed/targets.json); use the explicitly named helpers above.
def engine_manifest_from_doc(doc) -> str | None:
    return target_manifest_from_doc(doc)


def load_engine_manifest(path: Path) -> str:
    return load_target_manifest(path)


def _sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def load_evidence_certificates(root: Path = EVIDENCE_DIR) -> dict[str, dict]:
    """Map task -> sealed certificate digest from committed evidence bundles.

    Each bundle under `research/evidence/<name>/MANIFEST.json` with schema
    `tekmerion.evidence-bundle/1` may name a task and a sealed answer digest in
    `digests.answer_sha256`.  The digest is admitted only when the bundle's
    `answer.answer` actually re-hashes to it and the manifest's `files` entry
    for `answer.answer` records the same digest.  A malformed bundle is refused
    rather than silently skipped, and conflicting bundles for one task are
    refused.  The digest is a separate certificate identity; callers report it
    alongside the replay-ledger `answer_sha256`, never as a replacement.
    """
    bundles: dict[str, dict] = {}
    if not root.is_dir():
        return bundles
    for bundle in sorted(root.iterdir()):
        manifest_path = bundle / "MANIFEST.json"
        if not bundle.is_dir() or not manifest_path.is_file():
            continue
        try:
            manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as exc:
            raise ResolveError(
                f"evidence bundle manifest {manifest_path} unreadable: {exc}"
            ) from exc
        if (
            not isinstance(manifest, dict)
            or manifest.get("schema") != EVIDENCE_BUNDLE_SCHEMA
        ):
            continue
        task = manifest.get("task")
        if not isinstance(task, str) or not task.strip():
            raise ResolveError(f"evidence bundle {manifest_path} names no task")
        digests = manifest.get("digests")
        answer = digests.get("answer_sha256") if isinstance(digests, dict) else None
        if not is_sha256(answer):
            raise ResolveError(
                f"evidence bundle {manifest_path} records no valid answer digest"
            )
        answer_path = bundle / "answer.answer"
        if not answer_path.is_file():
            raise ResolveError(
                f"evidence bundle {manifest_path} has no answer.answer"
            )
        actual = _sha256_file(answer_path)
        if actual != answer:
            raise ResolveError(
                f"evidence bundle {bundle.name}: answer.answer sha256={actual} "
                f"disagrees with manifest digests.answer_sha256={answer}"
            )
        files = manifest.get("files")
        file_entry = None
        if isinstance(files, list):
            file_entry = next(
                (
                    item
                    for item in files
                    if isinstance(item, dict) and item.get("name") == "answer.answer"
                ),
                None,
            )
        recorded_file = (
            str(file_entry.get("sha256") or "").strip().lower()
            if isinstance(file_entry, dict)
            else ""
        )
        if recorded_file != answer:
            raise ResolveError(
                f"evidence bundle {manifest_path}: files[answer.answer] does not "
                "bind digests.answer_sha256"
            )
        try:
            source = manifest_path.relative_to(ROOT).as_posix()
        except ValueError:
            source = str(manifest_path)
        entry = {"answer_sha256": answer, "source": source}
        prior = bundles.get(task)
        if prior is not None and prior["answer_sha256"] != answer:
            raise ResolveError(
                f"conflicting evidence bundles for {task}: "
                f"{prior['answer_sha256']} vs {answer}"
            )
        bundles[task] = entry
    return bundles


def audit_identity_matches(doc: dict, field: str, expected: str) -> tuple[bool, str]:
    """Require `doc[field]` to equal the expected 64-hex identity, fail closed."""
    recorded = (doc.get(field) or "").strip().lower() if isinstance(doc, dict) else ""
    if not recorded:
        return (
            False,
            f"the audit records no {field}; regenerate it with "
            "tools/current_evidence.py --out",
        )
    if not is_sha256(recorded):
        return False, f"audit {field} is malformed: {recorded!r}"
    expected = (expected or "").strip().lower()
    if recorded != expected:
        return False, f"audit {field}={recorded} is stale (current {expected})"
    return True, ""


def audit_engine_matches(doc: dict, expected: str) -> tuple[bool, str]:
    """Compare the audit's ENGINE identity (`engine_sha256`), not the target manifest."""
    return audit_identity_matches(doc, "engine_sha256", expected)


def audit_kernel_matches(doc: dict, expected: str) -> tuple[bool, str]:
    return audit_identity_matches(doc, "kernel_environment_sha256", expected)


def audit_target_manifest_matches(doc: dict, expected: str) -> tuple[bool, str]:
    return audit_identity_matches(doc, "target_manifest_sha256", expected)


def audit_ledger_matches(doc: dict, expected: str) -> tuple[bool, str]:
    return audit_identity_matches(doc, "replay_sha256", expected)


def evidence_ok(row: dict) -> bool:
    """The replay verdict an admitted identity must carry.

    A hash is not evidence on its own: the row must record a `PASS` in the
    genuine session with axiom mask `[1,2,3]`, no hypotheses and no free
    variables. This is the admission condition the resolver enforces.
    """
    return (
        row.get("status") == "PASS"
        and tuple(row.get("axiom_mask_ids") or ()) == (1, 2, 3)
        and row.get("nhyps") == 0
        and row.get("nfrees") == 0
    )


def admitted(doc: dict, rejections: list[str]) -> bool:
    """Fail closed: no rejection and no accepted task without evidence."""
    return not rejections and not doc["missing"]


def load_with_digest(path: Path) -> tuple[dict, str]:
    """Read once, hash the same bytes, and parse that same immutable buffer.

    Hashing the file and parsing it in separate operations is a TOCTOU gap: the
    bytes parsed need not be the bytes whose digest was recorded.
    """
    try:
        data = path.read_bytes()
    except OSError as exc:
        raise ResolveError(f"cannot read {path}: {exc}") from exc
    digest = hashlib.sha256(data).hexdigest()
    try:
        parsed = json.loads(data)
    except json.JSONDecodeError as exc:
        raise ResolveError(f"cannot read {path}: {exc}") from exc
    if not isinstance(parsed, dict) or not isinstance(parsed.get("rows"), list):
        raise ResolveError(f"{path}: expected an object with a `rows` list")
    return parsed, digest


def load(path: Path) -> dict:
    return load_with_digest(path)[0]


def accepted_tasks(path: Path) -> list[str]:
    try:
        with open(path, newline="", encoding="utf-8") as handle:
            reader = csv.DictReader(handle)
            header = set(reader.fieldnames or [])
            required = {"task", "status"}
            if not required.issubset(header):
                raise ResolveError(
                    f"{path}: coverage schema missing {sorted(required - header)}"
                )
            rows = list(reader)
    except OSError as exc:
        raise ResolveError(f"cannot read {path}: {exc}") from exc
    tasks = [row["task"] for row in rows if row.get("status") == "official_accepted"]
    if not tasks:
        raise ResolveError(f"{path}: no official_accepted rows (empty or wrong schema)")
    return tasks


def resolve(replay: dict) -> tuple[dict, list[dict], list[str]]:
    """Fold the extension rows over the base rows.

    Returns `(current, events, rejections)`. `current` maps task -> record;
    `events` is the applied replacement order; `rejections` is empty on success.
    """
    rejections: list[str] = []
    current: dict[str, dict] = {}
    for row in replay["rows"]:
        if not isinstance(row, dict) or not isinstance(row.get("task"), str):
            rejections.append("base-row-malformed")
            continue
        task = row["task"]
        if task in current:
            rejections.append(f"base-duplicate:{task}")
            continue
        if not is_sha256(row.get("answer_sha256")):
            rejections.append(f"base-invalid-hash:{task}")
            continue
        if not evidence_ok(row):
            rejections.append(f"base-invalid-evidence:{task}")
            continue
        current[task] = row

    events: list[dict] = []
    for name, value in replay.items():
        if name == "rows" or not isinstance(value, dict):
            continue
        rows = value.get("rows")
        if not isinstance(rows, list):
            continue
        seen_in_extension: set[str] = set()
        for row in rows:
            if not isinstance(row, dict) or not isinstance(row.get("task"), str):
                rejections.append(f"{name}:row-malformed")
                continue
            task = row["task"]
            new_hash = row.get("answer_sha256")
            if not is_sha256(new_hash):
                rejections.append(f"{name}:invalid-hash:{task}")
                continue
            if task not in current:
                rejections.append(f"{name}:unknown-task:{task}")
                continue
            if task in seen_in_extension:
                rejections.append(f"{name}:conflict:{task}")
                continue
            seen_in_extension.add(task)
            previous = row.get("previous_answer_sha256")
            replaced = current[task]["answer_sha256"]
            if new_hash != replaced:
                # Every actual identity change must name its predecessor.
                if previous is None:
                    rejections.append(f"{name}:missing-previous:{task}")
                    continue
                if not is_sha256(previous):
                    rejections.append(f"{name}:invalid-previous:{task}")
                    continue
                if previous != replaced:
                    rejections.append(f"{name}:stale-previous:{task}")
                    continue
            elif previous is not None and previous != replaced:
                rejections.append(f"{name}:stale-previous:{task}")
                continue
            if not evidence_ok(row):
                rejections.append(f"{name}:invalid-evidence:{task}")
                continue
            current[task] = dict(row)
            events.append(
                {
                    "extension": name,
                    "task": task,
                    "previous_answer_sha256": previous,
                    "answer_sha256": new_hash,
                }
            )
        # The structured rebinding list is a cross-check, not a second source.
        rebinding = value.get("identity_rebinding")
        if isinstance(rebinding, dict):
            declared = rebinding.get("tasks")
            if isinstance(declared, list):
                for entry in declared:
                    if not isinstance(entry, dict):
                        rejections.append(f"{name}:rebinding-malformed")
                        continue
                    task = entry.get("task")
                    want = entry.get("answer_sha256")
                    got = (current.get(task) or {}).get("answer_sha256")
                    if task is None or want != got:
                        rejections.append(f"{name}:rebinding-row-mismatch:{task}")
                        continue
                    event = next(
                        (
                            e
                            for e in events
                            if e["extension"] == name and e["task"] == task
                        ),
                        None,
                    )
                    declared_previous = entry.get("previous_answer_sha256")
                    if event is None or (
                        declared_previous is not None
                        and declared_previous != event["previous_answer_sha256"]
                    ):
                        rejections.append(f"{name}:rebinding-row-mismatch:{task}")
    return current, events, rejections


def audit(
    current: dict,
    accepted: list[str],
    replay_sha256: str = "",
    target_manifest_sha256: str = "",
    engine_sha256: str = "",
    kernel_environment_sha256: str = "",
    certificates: dict[str, dict] | None = None,
) -> dict:
    tasks = []
    missing = []
    for task in sorted(accepted):
        row = current.get(task)
        if row is None:
            missing.append(task)
            continue
        entry = {
            "task": task,
            "arch": task.split(".")[0],
            "answer_sha256": row["answer_sha256"],
            "source": "research/receipts/xcii25-dependency-closed-replay.json",
        }
        certificate = (certificates or {}).get(task)
        if isinstance(certificate, dict) and is_sha256(
            certificate.get("answer_sha256")
        ):
            entry["certificate_answer_sha256"] = certificate["answer_sha256"]
            entry["certificate_source"] = certificate.get("source") or ""
            entry["certificate_matches_answer_sha256"] = (
                certificate["answer_sha256"] == row["answer_sha256"]
            )
        tasks.append(entry)
    return {
        "schema": SCHEMA,
        "generated_by": "tools/current_evidence.py",
        "replay_sha256": replay_sha256,
        "ledger_sha256": replay_sha256,
        "target_manifest_sha256": target_manifest_sha256,
        # Deprecated alias: `manifest_sha256` was always the TARGET manifest
        # digest (SHA-256 of research/sealed/targets.json), never the engine.
        "engine_manifest_sha256": target_manifest_sha256,
        "engine_sha256": engine_sha256,
        "kernel_environment_sha256": kernel_environment_sha256,
        "note": (
            "answer_sha256 is the accepted/current identity after folding the validated "
            "identity-rebinding extensions over the base replay rows; it is not a fresh emission. "
            "Where a committed sealed evidence bundle exists, certificate_answer_sha256 names "
            "that bundle's answer digest (certificate_source) alongside answer_sha256, never "
            "substituted for it; certificate_matches_answer_sha256 records whether they agree"
        ),
        "source": "research/receipts/xcii25-dependency-closed-replay.json",
        "tasks": tasks,
        "missing": missing,
    }


def self_test() -> int:
    base = {
        "rows": [
            {"task": "t.a", "answer_sha256": "a" * 64, "status": "PASS",
             "axiom_mask_ids": [1, 2, 3], "nhyps": 0, "nfrees": 0},
            {"task": "t.b", "answer_sha256": "b" * 64, "status": "PASS",
             "axiom_mask_ids": [1, 2, 3], "nhyps": 0, "nfrees": 0},
        ],
        "ext1": {
            "rows": [
                {
                    "task": "t.a",
                    "previous_answer_sha256": "a" * 64,
                    "answer_sha256": "c" * 64,
                    "status": "PASS",
                    "axiom_mask_ids": [1, 2, 3],
                    "nhyps": 0,
                    "nfrees": 0,
                }
            ],
            "identity_rebinding": {
                "tasks": [{"task": "t.a", "answer_sha256": "c" * 64}]
            },
        },
    }
    cases = []

    def check(name, cond):
        cases.append((name, bool(cond)))

    cur, ev, rej = resolve(base)
    check("clean fold applies replacement", cur["t.a"]["answer_sha256"] == "c" * 64)
    check("clean fold keeps untouched row", cur["t.b"]["answer_sha256"] == "b" * 64)
    check("clean fold records one event", len(ev) == 1)
    check("clean fold has no rejection", rej == [])

    # Stale previous identity.
    stale = json.loads(json.dumps(base))
    stale["ext1"]["rows"][0]["previous_answer_sha256"] = "d" * 64
    _, _, rej = resolve(stale)
    check("stale previous refused", any(r.startswith("ext1:stale-previous") for r in rej))

    # An actual identity change with no predecessor is refused.
    no_prev = json.loads(json.dumps(base))
    del no_prev["ext1"]["rows"][0]["previous_answer_sha256"]
    _, _, rej = resolve(no_prev)
    check("missing predecessor refused", any(r.startswith("ext1:missing-previous") for r in rej))

    # A change without replay evidence (hypotheses) is not admitted.
    bad_evidence = json.loads(json.dumps(base))
    bad_evidence["ext1"]["rows"][0]["nhyps"] = 1
    _, _, rej = resolve(bad_evidence)
    check("invalid evidence refused", any(r.startswith("ext1:invalid-evidence") for r in rej))

    # Base evidence is validated too.
    bad_base = json.loads(json.dumps(base))
    bad_base["rows"][1]["axiom_mask_ids"] = [1, 2]
    _, _, rej = resolve(bad_base)
    check("invalid base evidence refused", any(r.startswith("base-invalid-evidence") for r in rej))

    # Fail-closed admission: a rejection or a missing task is not admitted.
    good = audit(cur, ["t.a", "t.b"])
    check("clean doc admitted", admitted(good, []) is True)
    check("rejection not admitted", admitted(good, ["x"]) is False)
    check(
        "missing task not admitted",
        admitted(audit(cur, ["t.a", "t.b", "t.missing"]), []) is False,
    )

    # Unknown task.
    unknown = json.loads(json.dumps(base))
    unknown["ext1"]["rows"][0]["task"] = "t.zzz"
    unknown["ext1"]["identity_rebinding"]["tasks"][0]["task"] = "t.zzz"
    _, _, rej = resolve(unknown)
    check("unknown task refused", any(r.startswith("ext1:unknown-task") for r in rej))

    # Two replacements in one extension.
    dup = json.loads(json.dumps(base))
    dup["ext1"]["rows"].append(dict(dup["ext1"]["rows"][0]))
    _, _, rej = resolve(dup)
    check("duplicate in one extension refused", any("ext1:conflict" in r for r in rej))

    # Malformed hash.
    bad = json.loads(json.dumps(base))
    bad["ext1"]["rows"][0]["answer_sha256"] = "XYZ"
    _, _, rej = resolve(bad)
    check("malformed hash refused", any("ext1:invalid-hash" in r for r in rej))

    # Rebinding list disagrees with the row.
    mismatch = json.loads(json.dumps(base))
    mismatch["ext1"]["identity_rebinding"]["tasks"][0]["answer_sha256"] = "e" * 64
    _, _, rej = resolve(mismatch)
    check(
        "rebinding-row mismatch refused",
        any("ext1:rebinding-row-mismatch" in r for r in rej),
    )

    # Missing accepted task.
    doc = audit(cur, ["t.a", "t.b", "t.missing"])
    check("missing accepted task reported", doc["missing"] == ["t.missing"])

    # Separate freeze identities (T11.58): target manifest, engine and kernel are
    # derived from their own artefacts, never borrowed, and the transcript is a
    # per-observation digest rather than the whole-ledger digest.
    frozen = {
        "schema": "sealed-engine-freeze/v1",
        "manifest_sha256": "1" * 64,
        "engine_binaries": [
            {
                "name": "emit",
                "path": "target/release/emit",
                "present": True,
                "bytes": 10,
                "sha256": "a" * 64,
                "profile": "release",
            }
        ],
        "cargo_lock": {
            "path": "Cargo.lock",
            "present": True,
            "bytes": 1,
            "sha256": "b" * 64,
        },
        "dependency_closure": [{"name": "tekmerion", "version": "0.4.1"}],
        "hol": {
            "entry_point": {
                "path": "hol.sh",
                "present": True,
                "bytes": 1,
                "sha256": "c" * 64,
            },
            "library": [
                {
                    "path": "hol_lib.cmxa",
                    "present": True,
                    "bytes": 1,
                    "sha256": "d" * 64,
                }
            ],
        },
        "kernel_library": [
            {
                "path": "tools/telescope_check.ml",
                "present": True,
                "bytes": 1,
                "sha256": "e" * 64,
            }
        ],
    }
    ids = frozen_identities_from_doc(frozen)
    target = ids["target_manifest_sha256"]
    engine = ids["engine_sha256"]
    kernel = ids["kernel_environment_sha256"]
    check("target manifest identity is the descriptor digest", target == "1" * 64)
    check("target manifest is not the kernel identity", target != kernel)
    check("engine is not the kernel identity", engine != kernel)
    check("engine is not the target manifest", engine != target)
    check("freeze identities are 64-hex", all(is_sha256(x) for x in (target, engine, kernel)))

    # (b) the kernel identity moves when a kernel-library hash moves.
    kernel_changed = json.loads(json.dumps(frozen))
    kernel_changed["kernel_library"][0]["sha256"] = "9" * 64
    check(
        "kernel identity changes with a kernel-library hash",
        kernel_identity_from_doc(kernel_changed) != kernel,
    )
    check(
        "kernel change leaves the engine identity fixed",
        engine_identity_from_doc(kernel_changed) == engine,
    )

    # (c) the engine identity moves when an engine-binary hash moves.
    engine_changed = json.loads(json.dumps(frozen))
    engine_changed["engine_binaries"][0]["sha256"] = "8" * 64
    check(
        "engine identity changes with an engine-binary hash",
        engine_identity_from_doc(engine_changed) != engine,
    )
    check(
        "engine change leaves the kernel identity fixed",
        kernel_identity_from_doc(engine_changed) == kernel,
    )

    # (d) the observation is the structured verdict; the transcript is a separate
    # captured-record digest and is unavailable when no capture is recorded.
    row_a = {
        "task": "t.a",
        "arch": "arm",
        "status": "PASS",
        "answer_sha256": "a" * 64,
        "axiom_mask_ids": [1, 2, 3],
        "nhyps": 0,
        "nfrees": 0,
        "identity": "rerun-current",
    }
    row_b = dict(row_a, task="t.b", answer_sha256="b" * 64)
    observation_a = observation_identity(row_a)
    observation_b = observation_identity(row_b)
    ledger = "e" * 64
    check(
        "observation is a 64-hex structured verdict",
        is_sha256(observation_a) and is_sha256(observation_b),
    )
    check("observation differs across tasks", observation_a != observation_b)
    check(
        "observation differs from the ledger digest",
        observation_a != ledger and observation_b != ledger,
    )
    check(
        "a row without a capture has no transcript",
        transcript_identity(row_a) is None,
    )
    transcript_row = dict(row_a, transcript_sha256="7" * 64)
    check(
        "a recorded transcript is carried verbatim",
        transcript_identity(transcript_row) == "7" * 64,
    )
    with tempfile.TemporaryDirectory() as tmp:
        capture = Path(tmp) / "capture.log"
        capture.write_bytes(b"captured execution record")
        check(
            "a transcript path is re-hashed from its bytes",
            transcript_identity({"transcript_path": "capture.log"}, tmp)
            == hashlib.sha256(b"captured execution record").hexdigest(),
        )
        check(
            "a missing transcript path is unavailable",
            transcript_identity({"transcript_path": "absent.log"}, tmp) is None,
        )
    check(
        "observation and transcript are distinct outputs",
        observation_identity(transcript_row) != transcript_identity(transcript_row),
    )
    check(
        "verdict digest is structured and task-independent",
        verdict_identity(row_a) == verdict_identity(row_b)
        and is_sha256(verdict_identity(row_a)),
    )

    # (e) a row without an adjudication-time engine/kernel record is unbound and
    # is never silently assigned the current freeze identity.
    check(
        "row without an engine record has no engine identity",
        row_recorded_identity(row_a, ENGINE_ROW_FIELDS) is None,
    )
    check(
        "row without a kernel record has no kernel identity",
        row_recorded_identity(row_a, KERNEL_ROW_FIELDS) is None,
    )

    # (f) fail closed on missing or malformed inputs.
    check("empty descriptor has no target manifest", target_manifest_from_doc({}) is None)
    check("empty descriptor has no engine identity", engine_identity_from_doc({}) is None)
    check("empty descriptor has no kernel identity", kernel_identity_from_doc({}) is None)
    check(
        "malformed target manifest rejected",
        target_manifest_from_doc({"manifest_sha256": "XYZ"}) is None,
    )
    check(
        "empty engine-binaries list rejected",
        engine_identity_from_doc(dict(frozen, engine_binaries=[])) is None,
    )
    check(
        "malformed kernel library rejected",
        kernel_identity_from_doc(dict(frozen, kernel_library="nope")) is None,
    )
    check(
        "malformed observation row rejected",
        observation_identity(
            {
                "task": "t.a",
                "status": "PASS",
                "answer_sha256": "XYZ",
                "axiom_mask_ids": [1, 2, 3],
                "nhyps": 0,
                "nfrees": 0,
            }
        )
        is None,
    )
    collision = json.loads(json.dumps(frozen))
    collision["manifest_sha256"] = kernel_identity_from_doc(collision)
    check(
        "kernel identity equal to the target manifest is refused",
        kernel_identity_from_doc(collision) is None,
    )
    try:
        frozen_identities_from_doc(collision)
        collision_rejected = False
    except ResolveError:
        collision_rejected = True
    check("colliding identities are refused as a freeze", collision_rejected)

    # (g) T11.59.3.3: the frozen descriptor schema is exhaustive.  A missing or
    # malformed inventory is a refusal, never a digest of the partial inventory.
    def frozen_rejected(doc):
        try:
            frozen_identities_from_doc(doc)
            return False
        except ResolveError:
            return True

    check("descriptor without schema refused", frozen_rejected({}))
    check(
        "descriptor without engine_binaries refused",
        frozen_rejected(dict(frozen, engine_binaries=[])),
    )
    check(
        "descriptor without kernel_library refused",
        frozen_rejected(dict(frozen, kernel_library=[])),
    )
    check(
        "descriptor without hol.library refused",
        frozen_rejected(
            {
                **json.loads(json.dumps(frozen)),
                "hol": {
                    "entry_point": frozen["hol"]["entry_point"],
                    "library": [],
                },
            }
        ),
    )
    missing_present = json.loads(json.dumps(frozen))
    del missing_present["engine_binaries"][0]["present"]
    check("artifact record without present refused", frozen_rejected(missing_present))
    absent_entry = json.loads(json.dumps(frozen))
    absent_entry["kernel_library"][0]["present"] = False
    check("artifact record declared absent refused", frozen_rejected(absent_entry))
    bad_bytes = json.loads(json.dumps(frozen))
    bad_bytes["engine_binaries"][0]["bytes"] = "ten"
    check("artifact record with malformed bytes refused", frozen_rejected(bad_bytes))
    empty_closure = json.loads(json.dumps(frozen))
    empty_closure["dependency_closure"] = []
    check("descriptor without dependency_closure refused", frozen_rejected(empty_closure))

    # (h) T11.59.3.3: with a filesystem root the bytes are verified too.
    with tempfile.TemporaryDirectory() as tmp:
        def record(name, data):
            path = Path(tmp) / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
            return {
                "path": name,
                "present": True,
                "bytes": len(data),
                "sha256": hashlib.sha256(data).hexdigest(),
            }

        checksummed = {
            "schema": "sealed-engine-freeze/v1",
            "manifest_sha256": "1" * 64,
            "engine_binaries": [record("emit", b"engine")],
            "kernel_library": [record("kernel.ml", b"kernel")],
            "hol": {
                "entry_point": record("hol.sh", b"hol"),
                "library": [record("hol_lib.cmxa", b"library")],
            },
            "cargo_lock": record("Cargo.lock", b"lock"),
            "dependency_closure": [{"name": "tekmerion", "version": "0.4.1"}],
        }
        try:
            frozen_identities_from_doc(checksummed, root=tmp, verify_bytes=True)
            bytes_ok = True
        except ResolveError:
            bytes_ok = False
        check("matching artifact bytes derive identities", bytes_ok)

        mismatched = json.loads(json.dumps(checksummed))
        mismatched["kernel_library"][0]["sha256"] = "0" * 64
        try:
            validate_frozen_descriptor(mismatched, root=tmp, verify_bytes=True)
            mismatch_rejected = False
        except ResolveError:
            mismatch_rejected = True
        check("mismatched artifact bytes refused", mismatch_rejected)

        missing = json.loads(json.dumps(checksummed))
        missing["engine_binaries"][0]["path"] = "does-not-exist"
        try:
            validate_frozen_descriptor(missing, root=tmp, verify_bytes=True)
            missing_rejected = False
        except ResolveError:
            missing_rejected = True
        check("missing artifact bytes refused", missing_rejected)

        authenticity, _reason = frozen_authenticity(checksummed, tmp)
        check("matching frozen bytes authenticate", authenticity == "yes")
        authenticity, _reason = frozen_authenticity(mismatched, tmp)
        check("mismatched frozen bytes do not authenticate", authenticity == "no")

    with tempfile.TemporaryDirectory() as tmp:
        good_descriptor = Path(tmp) / "frozen.json"
        good_descriptor.write_text(json.dumps(frozen))
        loaded = load_frozen_identities(good_descriptor)
        check(
            "loader returns three distinct identities",
            len(
                {
                    loaded["target_manifest_sha256"],
                    loaded["engine_sha256"],
                    loaded["kernel_environment_sha256"],
                }
            )
            == 3,
        )
        no_manifest = Path(tmp) / "bad.json"
        no_manifest.write_text('{"schema": "sealed-engine-freeze/v1"}')
        try:
            load_frozen_identities(no_manifest)
            loaded_rejected = False
        except ResolveError:
            loaded_rejected = True
    check("loader refuses a descriptor with no identities", loaded_rejected)

    # Audit freshness binds each identity by its correct field, and the engine
    # check must not accept the target manifest.
    doc = audit(cur, ["t.a", "t.b"], ledger, target, engine, kernel)
    check("audit records the target manifest", doc["target_manifest_sha256"] == target)
    check("audit records the engine identity", doc["engine_sha256"] == engine)
    check(
        "audit records the kernel identity",
        doc["kernel_environment_sha256"] == kernel,
    )
    check(
        "audit keeps engine_manifest_sha256 as the target alias",
        doc["engine_manifest_sha256"] == target,
    )
    check("matching engine identity accepted", audit_engine_matches(doc, engine)[0] is True)
    check(
        "engine check refuses the target manifest",
        audit_engine_matches(doc, target)[0] is False,
    )
    check("matching kernel identity accepted", audit_kernel_matches(doc, kernel)[0] is True)
    check(
        "matching target manifest accepted",
        audit_target_manifest_matches(doc, target)[0] is True,
    )
    check("matching ledger accepted", audit_ledger_matches(doc, ledger)[0] is True)
    check("missing engine identity refused", audit_engine_matches({}, engine)[0] is False)
    check(
        "malformed engine identity refused",
        audit_engine_matches({"engine_sha256": "XYZ"}, engine)[0] is False,
    )
    check(
        "stale engine identity refused",
        audit_engine_matches({"engine_sha256": "f" * 64}, engine)[0] is False,
    )
    check(
        "legacy accessor returns the target manifest",
        engine_manifest_from_doc({"manifest_sha256": "1" * 64}) == "1" * 64,
    )
    check(
        "legacy accessor rejects a malformed manifest",
        engine_manifest_from_doc({"manifest_sha256": "XYZ"}) is None,
    )
    with tempfile.TemporaryDirectory() as tmp:
        no_manifest = Path(tmp) / "frozen.json"
        no_manifest.write_text('{"schema": "sealed-engine-freeze/v1"}')
        try:
            load_target_manifest(no_manifest)
            target_loader_rejected = False
        except ResolveError:
            target_loader_rejected = True
    check(
        "loader refuses descriptor with no target manifest",
        target_loader_rejected,
    )

    failed = [name for name, ok in cases if not ok]
    for name, ok in cases:
        print(f"self-test {'ok' if ok else 'FAIL'} {name}")
    if failed:
        print(f"self-test FAILED: {len(failed)} case(s)")
        return 1
    print(f"self-test ok: {len(cases)} cases")
    return 0


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--replay", type=Path, default=REPLAY)
    parser.add_argument("--coverage", type=Path, default=COVERAGE)
    parser.add_argument("--frozen", type=Path, default=FROZEN)
    parser.add_argument("--out", type=Path)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args(argv)

    if args.self_test:
        return self_test()

    try:
        replay, replay_digest = load_with_digest(args.replay)
        accepted = accepted_tasks(args.coverage)
        identities = load_frozen_identities(args.frozen) if args.out else {}
        certificates = load_evidence_certificates() if args.out else {}
    except ResolveError as exc:
        print(f"RESOLVE_ERROR {exc}", file=sys.stderr)
        return 2

    current, events, rejections = resolve(replay)
    doc = audit(
        current,
        accepted,
        replay_digest,
        identities.get("target_manifest_sha256", ""),
        identities.get("engine_sha256", ""),
        identities.get("kernel_environment_sha256", ""),
        certificates,
    )
    print(f"BASE_ROWS {len(replay['rows'])}")
    print(f"EVENTS_APPLIED {len(events)}")
    print(f"REJECTIONS {len(rejections)}")
    for reason in rejections:
        print(f"  REJECTED {reason}", file=sys.stderr)
    print(f"ACCEPTED_TASKS {len(accepted)}")
    print(f"RESOLVED_IDENTITIES {len(doc['tasks'])}")
    print(f"MISSING {len(doc['missing'])}")
    for task in doc["missing"]:
        print(f"  MISSING {task}", file=sys.stderr)

    if args.out:
        print(f"ledger_sha256 {doc['ledger_sha256']}")
        print(f"target_manifest_sha256 {doc['target_manifest_sha256']}")
        print(f"engine_sha256 {doc['engine_sha256']}")
        print(f"kernel_environment_sha256 {doc['kernel_environment_sha256']}")
        certificate_joins = [
            entry for entry in doc["tasks"] if "certificate_answer_sha256" in entry
        ]
        print(f"certificate_joins {len(certificate_joins)}")
        for entry in certificate_joins:
            if not entry.get("certificate_matches_answer_sha256"):
                print(
                    "certificate_identity_split "
                    f"{entry['task']} "
                    f"answer_sha256={entry['answer_sha256']} "
                    f"certificate_answer_sha256={entry['certificate_answer_sha256']} "
                    f"source={entry['certificate_source']}"
                )

    if not admitted(doc, rejections):
        return 1

    if args.out:
        # Written only after admission; atomic replace so a rejected or partial
        # resolution can never be consumed as a current audit.
        args.out.parent.mkdir(parents=True, exist_ok=True)
        tmp = args.out.with_name(args.out.name + ".tmp")
        tmp.write_text(json.dumps(doc, indent=1, sort_keys=True) + "\n")
        os.replace(tmp, args.out)

    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
