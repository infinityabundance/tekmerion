#!/usr/bin/env python3
"""Generate the evidence-dimension table for the accepted Axis A answers.

T10.6.3 + T11.1 + T11.16.  Every cell is derived from a committed file; none is
hand edited.  T11.1 makes admissibility **fail closed**: it is the reviewer's
conjunction, not a label.  T11.16 corrects four schema defects:

* independent construction is a **verified target-proof withholding protocol**,
  not an identical answer digest and not `construction = generated`;
* T11.18.3 hardens that protocol: a record must name the protocol id and
  version, bind every withheld artifact to a digest, name the verifier and the
  run, and carry a **recomputed** receipt digest.  `verified = true` alone is
  never sufficient.
* admission is typed by an **evidence key** over
  `{artifact, statement, certificate, semantics, dependencies}`, not by a task
  name;
* current reproducibility is **revision-bound** to the emitter binary digest;
* the two emission paths (`standard` vs `inlined_answer`) are recorded per row.

    historically_accepted    an official `OK` verdict exists in a frozen
                             official-eval CSV (the same receipts the ledger
                             guard scans).
    currently_reproducible   the accepted answer identity was *emitted in the
                             current run* and the emitted SHA-256 equals the
                             audit's `answer_sha256` **and** the row's recorded
                             emitter digest equals the current emitter binary.
                             The evidence is `research/axis-a/current-emission.csv`,
                             written from `.bench/xcii39/nonregress.py` (standard
                             path) plus the `tests/xcii30_identity.rs` live path
                             (the four p25519 rows whose audited artefact is
                             `inlined_answer`, XCII.87).  A stale emitter digest
                             makes the cell `unknown`, never `yes`.
    dependency_closed        `dependencies_valid`: the genuine XCII.25 replay
                             row is PASS with axiom mask `[1,2,3]`, `nhyps = 0`
                             and `nfrees = 0`.
    artifact_bound           the proof is bound to the exact executable it is
                             about: a row in
                             `research/axis-a/artifact-bindings.csv` names an
                             object whose recorded SHA-256 equals the live
                             `sha256sum`.  `no` on a mismatch; `unknown` only
                             when the row or the object is absent.
    independently_constructed
                             a **verified withholding protocol**: an entry in
                             `research/protocols/withholding.json` names the
                             protocol, the withheld artifacts (the human target
                             proof and any pre-proved equivalent theorem) and a
                             receipt verifying the withholding was in force.
                             `construction = generated` is a provenance label,
                             not withholding evidence, and an identical answer
                             digest is deterministic reproducibility, not
                             independence, so neither is used.  With no record
                             the cell is `unknown`; a disclosed
                             `construction = transplanted:*` row is `no`.
    statement_bound          the task's conclusion is bound to an expected
                             statement digest derived **from the
                             specification**, independently of any proof or
                             capture: `research/axis-a/expected-statements.csv`
                             carries `expected_statement_sha256` with its
                             `statement_source` and `derivation` command.  A
                             malformed or unattributable row is `unknown`.
                             When a row also records an
                             `adjudicated_conclusion_sha256`, it must equal the
                             expected digest (`no` otherwise), so a captured
                             verdict can never contradict the binding.  The
                             specification-side derivation is the binding; the
                             equality of a *captured* conclusion to it is
                             enforced at adjudication time, not re-run here.
    currently_admissible     the reviewer's conjunction, every conjunct
                             derived:
                                 valid_proof(e)          official_accepted and
                                                         dependency-closed
                                                         replayed;
                                 artifact_bound(e)       == yes;
                                 statement_bound(e)      == yes;
                                 dependencies_valid(e)   == yes;
                                 not revoked(e)          not in the
                                                         supersession/revocation
                                                         events.
                             A row is admissible only if every conjunct is
                             `yes`.  An `unknown` conjunct makes the result
                             `unknown` (never `yes`); a `no` conjunct makes it
                             `no`.

Evidence key (T11.16.3 + T11.57.1.3 + T11.58 + T11.59.3).  A row carries a
dependency-addressed identity graph, not one globally coupled digest:

    K_proof        = H(artifact, statement, certificate, semantics,
                       dependencies, target_manifest, engine, kernel)
    K_observation  = H(K_proof, observation_sha256, transcript_sha256, verdict)
    K_collection   = MerkleRoot(K_observation_1 .. K_observation_n)

The eight `K_proof` components are the compiled-object SHA-256 (only when
artifact_bound == yes), the expected/current statement SHA-256 (only when
statement_bound == yes), the audited emitted-certificate SHA-256 (only when
currently_reproducible == yes), the ISA model digest, the canonical
dependency-closure digest, the frozen target manifest digest, and the engine and
kernel identities recorded at adjudication time.  `K_proof` never contains the
replay-ledger digest or the transcript: an unrelated append can change
`K_collection` without moving any existing `K_proof`.

`observation_sha256` is the canonical structured verdict (task, status, answer,
axiom mask, nhyps/nfrees and the identity fields present).
`transcript_sha256` is the digest of the actual captured execution record, when
the row records one; a historical replay row records none, so the component is
unavailable (`not-recorded-at-adjudication`) rather than borrowed from the
observation or the ledger.  The replay-ledger digest is kept as **collection
metadata**, not as an input to `K_proof`.

The freeze identities (`target_manifest`, `engine`, `kernel`) are derived from
distinct artefacts after the frozen descriptor passes an exhaustive schema check;
`manifest_sha256` is **not** the kernel environment.  A historical row that does
not record the engine/kernel digest in force when it was adjudicated leaves those
two components **unavailable**; the current freeze is never back-filled.

Any `unknown` component makes `K_proof` unavailable.  Admission requires an
available key that is identical across every observation of one task; a shared
task name is never sufficient, and a supplied well-formed hash without its
components is refused (`key-without-components`).  Key **consistency** is thus
distinct from **authenticity**: `--verify-authenticity` recomputes the
artifact/statement/certificate digests from the actual bytes where a path is
available and reports `unknown` (never `yes`) when the bytes are unavailable.
The components and keys are also written to `research/axis-a/evidence-keys.csv`.

Value rule (three-valued AND): `currently_admissible` is `yes` only when every
conjunct is `yes`; `no` when any conjunct is `no`; otherwise `unknown` with the
reason list.  An `unknown` conjunct (statement binding, for every row today) is
an honest `unknown`, never coerced to `yes`.

Usage:
    python3 tools/evidence_dimensions.py [--out PATH]
                                         [--audit PATH]
                                         [--frozen PATH]
                                         [--require-resolver]
                                         [--artifact-bindings PATH]
                                         [--evidence-keys-out PATH]
    python3 tools/evidence_dimensions.py --check-admission PATH
    python3 tools/evidence_dimensions.py --check-emission PATH
    python3 tools/evidence_dimensions.py --check-withholding PATH
    python3 tools/evidence_dimensions.py --verify-authenticity PATH
    python3 tools/evidence_dimensions.py --admit-observation PATH
    python3 tools/evidence_dimensions.py --bound-observations DIR

`--out` writes the table elsewhere (used for the control runs).
`--audit` points the current-emission and certificate cross-check at a
different current-identity audit; the default is the resolver's committed
current-identity audit (`research/receipts/xcii329-accepted-identity-audit.json`,
produced by `tools/current_evidence.py --out`).  The historical
`xcii22-provenance-audit.json` records provenance classes and no replay/engine
fields, so it is preserved rather than overwritten.  `--require-resolver`
refuses (rc=2, nothing written) unless every accepted task's `--audit` identity
equals the `tools/current_evidence.py` fold, so a stale intermediate audit
cannot be consumed.
`--artifact-bindings` points the binding check at an alternate CSV (used by the
corruption control); it never mutates the committed table.
`--frozen` points the freeze bindings at an alternate frozen engine descriptor
(default `research/sealed/frozen.json`); a missing or malformed descriptor, or
one whose target-manifest/engine/kernel identities cannot all be derived as
distinct 64-hex digests, is a refusal (rc=2, nothing written).
`--check-admission` reads a table of observations and exits non-zero when any
task's observations do not share one available evidence key (or carry only a
name, or supply a hash that does not match its components).
`--verify-authenticity` is the separate authenticity output: for a CSV table it
re-hashes the `artifact`, `statement` and `certificate` bytes wherever a path is
available and prints `yes`/`no`/`unknown` per task (unknown when the bytes are
unavailable); for a frozen JSON descriptor it re-hashes every recorded artifact.
`--admit-observation` reads one `bound-observation/v1` record (written by
`tools/re_adjudicate.py` after a real sealed capture), recomputes every `K_proof`
component from the bytes it names, re-derives the structured verdict and the
observation digest from the captured transcript, and admits the record only when
all eight components and both `K_observation` inputs are available and equal to
the recorded values.  A tampered or stale record is refused; nothing is taken
from a recorded hash alone.
`--bound-observations DIR` folds every recomputed `bound-observation/v1` record
into the production table.  The six shared components (artifact, statement,
certificate, semantics, dependencies, target manifest) must agree with the
historical row first; when they do, the record supplies the adjudication-time
engine, kernel, observation, transcript and verdict components, and `K_proof` /
`K_observation` are recomputed from the combined set.  A record that fails
recomputation, or disagrees on a shared component, is listed and left out; it
never overrides the row.  Without this option the table is the historical fold
and engine/kernel remain unrecorded.
`--check-emission` reads a current-emission table and exits non-zero
when any row is not currently reproducible against the built emitter.
`--check-withholding` validates a withholding protocol document (the committed
one, or a synthetic fixture): every record must satisfy the hardened schema and
its receipt digest is recomputed from the receipt file.

Writes: research/axis-a/evidence-dimensions.csv (or `--out`) and
        research/axis-a/evidence-keys.csv (or `--evidence-keys-out`).
"""

from __future__ import annotations

import csv
import gzip
import hashlib
import json
import os
import pathlib
import re
import shlex
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
try:
    import current_evidence
except Exception:  # pragma: no cover - the resolver is committed beside this file
    current_evidence = None

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

COVERAGE = os.path.join(ROOT, "research", "axis-a", "coverage.csv")
# The default is the resolver's committed current-identity audit.  The
# historical `xcii22-provenance-audit.json` carries provenance classifications
# (not replay/engine identities); it is preserved, not overwritten in place.
AUDIT = os.path.join(
    ROOT, "research", "receipts", "xcii329-accepted-identity-audit.json"
)
REPLAY = os.path.join(ROOT, "research", "receipts", "xcii25-dependency-closed-replay.json")
EVENTS = os.path.join(ROOT, "research", "receipts", "supersession-events.json")
ARTIFACTS = os.path.join(ROOT, "research", "axis-a", "artifact-bindings.csv")
CURRENT_EMISSION = os.path.join(ROOT, "research", "axis-a", "current-emission.csv")
# Optional future inputs.  Their absence is the current, recorded state, not an
# error: statement binding is `unknown` until a committed per-task record
# exists.
EXPECTED_STATEMENTS = os.path.join(ROOT, "research", "axis-a", "expected-statements.csv")
# T11.16.1: independent construction is a verified withholding protocol, not an
# identical digest.  No protocol run exists today; the file names the protocol
# and the shape of a valid record.
WITHHOLDING_PROTOCOL = os.path.join(ROOT, "research", "protocols", "withholding.json")
OUT = os.path.join(ROOT, "research", "axis-a", "evidence-dimensions.csv")
EVIDENCE_KEYS = os.path.join(ROOT, "research", "axis-a", "evidence-keys.csv")
# The frozen engine descriptor pins the freeze identities a verdict is about:
# target manifest, engine and kernel (kept separate, never borrowed).
FROZEN = os.path.join(ROOT, "research", "sealed", "frozen.json")

SEMANTICS_ROOT = os.path.join(ROOT, ".bench", "s2n-bignum")
SEMANTICS_FILE = {"arm": "arm/proofs/base.ml", "x86": "x86/proofs/base.ml"}
EMITTER = {
    "arm": os.path.join(ROOT, "target", "debug", "emit"),
    "x86": os.path.join(ROOT, "target", "debug", "emit_x86"),
}

# The frozen official-eval receipts: the union of their OK rows is the
# historical acceptance record.  Kept in step with tests/axis_a_ledger.rs.
VERDICT_RECEIPTS = [
    "xcii1-official-eval-48.csv",
    "xcii2-official-eval-triple.csv",
    "xcii2-official-eval-half.csv",
    "xcii2-official-eval-heldout.csv",
    "xcii2-official-eval-dualc.csv",
    "xcii2-official-eval-p521.csv",
    "xcii4-official-eval-sqr48alt.csv",
    "xcii5-official-eval-armschoolbook.csv",
    "xcii7-official-eval-x86-schoolbook.csv",
    "xcii9-official-eval-p521-triple.csv",
    "xcii12-official-eval-karatsuba.csv",
    "xcii13-official-eval-karatsuba-mul.csv",
    "xcii14-official-eval-karatsuba-3limb.csv",
    "xcii15-official-eval-x86-fastmul.csv",
    "xcii16-official-eval-modp.csv",
    "xcii17-official-eval-montgomery.csv",
    "xcii18-official-eval-amontmul.csv",
    "xcii19-official-eval-x86-montgomery.csv",
    "xcii20-official-eval-x86-montgomery2.csv",
    "xcii31-official-eval-mod-condsub.csv",
    "xcii32-official-eval-mod-condsub.csv",
    "xcii33-official-eval-byte-order.csv",
    "xcii35-official-eval-word.csv",
    "xcii36-official-eval-fixed-width.csv",
    "xcii41-official-eval-short-loop.csv",
    "xcii42-official-eval-loop-ext.csv",
    "xcii43-official-eval-copy.csv",
    "xcii46-official-eval-comparisons.csv",
    "xcii48-official-eval-optadd.csv",
    "xcii50-official-eval-optsub.csv",
    "xcii52-official-eval-pow2.csv",
    "xcii53-official-eval-modular-loops.csv",
    "xcii55-official-eval-scan.csv",
    "xcii58-official-eval-madd-shifts.csv",
    "xcii85-official-eval-add.csv",
    "xcii89-official-eval-sub.csv",
    "xcii96-official-eval-x86add.csv",
    "xcii98-official-eval-x86sub.csv",
    "xcii100-official-eval-windows.csv",
    "xcii321-official-eval-muladd.csv",
]

DIMENSIONS = [
    "historically_accepted",
    "valid_proof",
    "currently_reproducible",
    "dependency_closed",
    "artifact_bound",
    "independently_constructed",
    "statement_bound",
    "revoked",
    "currently_admissible",
]

EVIDENCE_KEY_COMPONENTS = [
    "artifact",
    "statement",
    "certificate",
    "semantics",
    "dependencies",
    "target_manifest",
    "engine",
    "kernel",
]

# `K_proof` is the proof identity that must agree across observations of one
# task; `ledger`, the observation digest and the captured transcript are not
# inputs to it (T11.59.3.4).  They are reported alongside it so the separate
# collection and observation layers are visible.
PROOF_KEY_COMPONENTS = EVIDENCE_KEY_COMPONENTS
COLLECTION_COMPONENTS = ["ledger", "observation_sha256", "transcript_sha256"]
CENSUS_COMPONENTS = PROOF_KEY_COMPONENTS + COLLECTION_COMPONENTS

EMISSION_PATHS = ("standard", "inlined_answer")

REPLAY_IDENTITIES = {"re-run", "reused-byte-identical", "rerun-current"}
FOUNDATIONAL_MASK = [1, 2, 3]

STATEMENT_ABSENT_REASON = (
    "no-per-task-expected-statement-digest-recorded: T11.1.4 binds each task to "
    "an expected conclusion digest derived from its specification, independent "
    "of any capture. No committed `task -> expected_statement_sha256` table "
    "exists yet. Establish it with `research/axis-a/expected-statements.csv` "
    "{task,statement_source,expected_statement_sha256,derivation}."
)
WITHHOLDING_ABSENT_REASON = (
    "no-verified-target-proof-withholding-record: independent construction "
    "requires a preregistered protocol in `research/protocols/withholding.json` "
    "naming the withheld artefacts (the human target proof and any pre-proved "
    "equivalent theorem) and a receipt verifying the withholding was in force "
    "while the answer was derived. `construction = generated` records who ran "
    "the emitter, not withholding; an identical answer digest is deterministic "
    "reproducibility, not independence."
)
TRANSPLANTED_REASON = (
    "disclosed-transplant: the coverage row records "
    "`construction = transplanted:<receipt>`, so the answer was derived from the "
    "human target proof body; the target proof was not withheld and the row is "
    "non-independent by definition."
)


def load_json(path: str):
    with open(path, "r", encoding="utf-8") as handle:
        return json.load(handle)


def load_json_with_digest(path: str):
    """Read once, hash the same bytes, parse the same immutable buffer."""
    with open(path, "rb") as handle:
        data = handle.read()
    return json.loads(data), hashlib.sha256(data).hexdigest()


def load_csv_map(path: str, key: str = "task") -> dict[str, dict[str, str]]:
    if not os.path.exists(path):
        return {}
    with open(path, "r", encoding="utf-8", newline="") as handle:
        return {row[key]: row for row in csv.DictReader(handle)}


def load_artifact_bindings() -> dict[str, dict[str, str]]:
    """The committed proof-to-object SHA-256 table, keyed by task."""
    return load_csv_map(ARTIFACTS)


def file_sha256(path: str) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def text_sha256(text: str) -> str:
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def is_hex64(value: str) -> bool:
    value = (value or "").strip().lower()
    return len(value) == 64 and all(c in "0123456789abcdef" for c in value)


def load_frozen_document(path: str) -> dict:
    """Read and parse a frozen descriptor (fail closed)."""
    if current_evidence is None:
        raise ValueError(
            "tools/current_evidence.py is unavailable; cannot read the freeze"
        )
    try:
        return current_evidence.load_frozen_document(pathlib.Path(path))
    except current_evidence.ResolveError as exc:
        raise ValueError(str(exc)) from exc


def load_frozen_identities(
    path: str, verify_bytes: bool = False, refuse_mismatch: bool = True
) -> dict:
    """Derive the three separate freeze identities from the descriptor (fail closed).

    Returns `{target_manifest_sha256, engine_sha256,
    kernel_environment_sha256}`.  A missing/unreadable/malformed descriptor, an
    incomplete artifact inventory, or one whose identities cannot all be derived
    as distinct 64-hex digests, is a refusal: a verdict that cannot be tied to an
    exact freeze must not be produced.  `manifest_sha256` is the TARGET manifest
    digest, never the kernel.  `verify_bytes=True` also re-hashes every artifact
    against the repository root (T11.59.3.3).
    """
    if current_evidence is None:
        raise ValueError(
            "tools/current_evidence.py is unavailable; cannot derive freeze identities"
        )
    try:
        with open(path, "rb") as handle:
            data = handle.read()
    except OSError as exc:
        raise ValueError(f"cannot read frozen descriptor {path}: {exc}") from exc
    try:
        doc = json.loads(data)
    except json.JSONDecodeError as exc:
        raise ValueError(f"frozen descriptor {path} is not valid JSON: {exc}") from exc
    if not isinstance(doc, dict):
        raise ValueError(f"frozen descriptor {path} is not an object")
    try:
        return current_evidence.frozen_identities_from_doc(
            doc,
            root=ROOT,
            verify_bytes=verify_bytes,
            refuse_mismatch=refuse_mismatch,
        )
    except current_evidence.ResolveError as exc:
        raise ValueError(str(exc)) from exc


def load_frozen_authenticity(path: str) -> tuple[str, dict]:
    """Byte-level authenticity of a frozen descriptor (separate from identities).

    The descriptor must still pass the exhaustive schema and the existence check:
    a malformed, absent or missing artifact inventory is a refusal.  A byte
    mismatch is reported as `no` here rather than refused, so the identity stays
    bound to the descriptor's pin while authenticity is a distinct answer.
    """
    if current_evidence is None:
        raise ValueError("tools/current_evidence.py is unavailable")
    doc = load_frozen_document(path)
    try:
        current_evidence.validate_frozen_descriptor(
            doc, root=ROOT, verify_bytes=True, refuse_mismatch=False
        )
    except current_evidence.ResolveError as exc:
        raise ValueError(str(exc)) from exc
    value, reason = current_evidence.frozen_authenticity(doc, ROOT)
    return value, {
        "reason": reason,
        "artifacts": current_evidence.frozen_artifact_results(doc, ROOT),
    }


def load_kernel_manifest(path: str) -> str:
    """Return the frozen descriptor's KERNEL environment identity (fail closed).

    This is the canonical SHA-256 over `hol` + `kernel_library` (the ISA
    semantics model is the separate `semantics` component).  It is **not** the
    target-manifest digest, and it is never borrowed from another artefact.
    """
    return load_frozen_identities(path)["kernel_environment_sha256"]


def arch_of(task: str) -> str:
    return task.split(".", 1)[0]


# ---------------------------------------------------------------------------
# Dimensions
# ---------------------------------------------------------------------------


def artifact_binding(task: str, bindings: dict[str, dict[str, str]]):
    """Return (yes/no/unknown, reason) for one task's compiled-object binding."""
    row = bindings.get(task)
    if row is None:
        return "unknown", "no-binding-row"
    rel = row["object_path"]
    recorded = row["object_sha256"].strip().lower()
    full = os.path.join(ROOT, rel)
    if not os.path.exists(full):
        return "unknown", f"object-missing:{rel}"
    current = file_sha256(full)
    if current != recorded:
        return "no", f"sha256-mismatch:recorded={recorded}:current={current}"
    return "yes", ""


def emitter_digest(task: str):
    """SHA-256 of the built emitter binary that realises this task's arch."""
    path = EMITTER.get(arch_of(task))
    if path is None or not os.path.exists(path):
        return None
    return file_sha256(path)


def current_emission_dimension(
    task: str,
    audit_row: dict | None,
    emission: dict[str, dict[str, str]],
    emitter_cache: dict[str, str | None],
):
    """Current emission evidence, revision-bound to the built emitter.

    Reads `research/axis-a/current-emission.csv` with columns
    `task, emission_path, emitted_sha256, audit_sha256, matches, command,
    compiler_revision, emitter_sha256, emitter_bytes_sha256`.

    The recorded observations must be self-consistent (`matches = yes`, the
    emitted hash well formed and equal to the audit's `answer_sha256`); a
    disagreement is `no`.  Even when they agree, the cell is `unknown` — not
    `yes` — unless the row's recorded `emitter_sha256` equals the digest of the
    currently built emitter binary.  A stale emitter digest means the table was
    written by a different compiler revision and cannot support a *current*
    reproducibility claim.
    """
    row = emission.get(task)
    if row is None:
        return "unknown", "no-current-emission-row"
    path = (row.get("emission_path") or "").strip()
    if path not in EMISSION_PATHS:
        return "unknown", f"emission-path-unrecorded:{path!r}"
    got = (row.get("emitted_sha256") or "").strip().lower()
    want = (row.get("audit_sha256") or "").strip().lower()
    marks = (row.get("matches") or "").strip()
    audit_sha = (audit_row or {}).get("answer_sha256", "").strip().lower()
    if marks != "yes":
        return "no", f"current-emission-sha256-mismatch:emitted={got}:audit={want or audit_sha}"
    if not is_hex64(got):
        return "no", f"current-emission-sha256-malformed:{got!r}"
    if not is_hex64(want):
        return "no", f"current-emission-audit-sha256-malformed:{want!r}"
    if got != want:
        return "no", f"current-emission-row-disagrees:emitted={got}:audit={want}"
    if audit_sha and got != audit_sha:
        return "no", f"current-emission-row-disagrees-with-audit:row={got}:audit={audit_sha}"

    # T11.16.4 revision binding: the recorded emitter identity must be the one
    # that is built right now.
    recorded_emitter = (row.get("emitter_sha256") or "").strip().lower()
    if not is_hex64(recorded_emitter):
        return "unknown", f"emitter-digest-unrecorded:{recorded_emitter!r}"
    current_emitter = emitter_cache.get(arch_of(task))
    if current_emitter is None:
        return "unknown", "emitter-binary-missing"
    if recorded_emitter != current_emitter:
        return (
            "unknown",
            f"stale-emitter-digest:recorded={recorded_emitter}:current={current_emitter}",
        )
    recorded_bytes = (row.get("emitter_bytes_sha256") or "").strip().lower()
    if not is_hex64(recorded_bytes):
        return "unknown", f"emitter-bytes-digest-unrecorded:{recorded_bytes!r}"
    return "yes", ""


def dependency_dimension(task: str, replay: dict[str, dict]):
    """`dependencies_valid`: PASS, mask [1,2,3], nhyps 0, nfrees 0."""
    row = replay.get(task)
    if row is None:
        return "unknown", "no-replay-row"
    problems = []
    if row.get("status") != "PASS":
        problems.append(f"status={row.get('status')!r}")
    mask = row.get("axiom_mask_ids")
    if mask != FOUNDATIONAL_MASK:
        problems.append(f"axiom_mask_ids={mask!r}")
    if row.get("nhyps") != 0:
        problems.append(f"nhyps={row.get('nhyps')!r}")
    if row.get("nfrees") != 0:
        problems.append(f"nfrees={row.get('nfrees')!r}")
    if problems:
        return "no", "replay-not-dependency-closed:" + ",".join(problems)
    return "yes", ""


def statement_dimension(task: str, expected: dict[str, dict[str, str]]):
    """The specification-derived expected conclusion digest.

    `statement_bound` is `yes` when the task has an expected conclusion digest
    derived from its specification, independent of any capture, and the row
    records where and how it was derived (`statement_source` and `derivation`).

    If a row also records an `adjudicated_conclusion_sha256` (a conclusion
    actually recorded at adjudication), it must equal the expected digest or
    the row is `no`.  Rows with no captured conclusion are still `yes`: the
    specification-side binding is the evidence, and the adjudicator enforces the
    captured-conclusion equality whenever a capture is run (XCII.111).
    """
    if not expected:
        return "unknown", STATEMENT_ABSENT_REASON
    row = expected.get(task)
    if row is None:
        return "unknown", "no-expected-statement-row"
    want = (row.get("expected_statement_sha256") or "").strip().lower()
    if not is_hex64(want):
        return "unknown", f"expected-statement-sha256-malformed:{want!r}"
    # A digest is evidence only when the row records that it was derived from the
    # specification.  An unlabelled digest could have been copied from a
    # capture, which would defeat the independence this dimension asserts.
    source = (row.get("statement_source") or "").strip()
    derivation = (row.get("derivation") or "").strip()
    if not source or not derivation:
        return "unknown", "expected-statement-derivation-unrecorded"
    got = (row.get("adjudicated_conclusion_sha256") or "").strip().lower()
    if got:
        if not is_hex64(got):
            return "unknown", f"adjudicated-conclusion-sha256-malformed:{got!r}"
        if got != want:
            return "no", f"conclusion-mismatch:adjudicated={got}:expected={want}"
    return "yes", ""


def _resolve_receipt(protocol_path: str, receipt: str) -> str:
    """Resolve a record's receipt path.

    Relative paths resolve against the protocol file's own directory first (so
    a synthetic fixture and its receipt can live together in `/tmp`), then the
    repository root (the committed protocol names a repo-relative receipt).
    """
    if os.path.isabs(receipt):
        return receipt
    protocol_dir = os.path.dirname(os.path.abspath(protocol_path))
    for base in (protocol_dir, ROOT):
        candidate = os.path.join(base, receipt)
        if os.path.exists(candidate):
            return candidate
    return os.path.join(ROOT, receipt)


def validate_withholding_record(
    record, protocol: dict, protocol_path: str = WITHHOLDING_PROTOCOL
):
    """Enforce every field of the withholding protocol (T11.18.3).

    Returns `(ok, reason)`.  A record is accepted only when it:

    * names the protocol id and version recorded in the protocol document;
    * names the task, verifier, run id and sealed-at time;
    * carries a non-empty `withheld` list whose items each bind an artifact
      name to a 64-hex SHA-256, and which covers every artifact the protocol
      declares (`withheld_artifacts`);
    * is marked `verified = true`; and
    * names a receipt file whose SHA-256, recomputed here, equals
      `receipt_sha256`.

    A Boolean `verified` flag alone is never sufficient.
    """
    if not isinstance(record, dict):
        return False, "record-not-an-object"
    protocol_id = protocol.get("protocol")
    if not isinstance(protocol_id, str) or not protocol_id:
        return False, "protocol-id-missing"
    version = protocol.get("version")
    if not isinstance(version, int):
        return False, "protocol-version-missing"

    for field in (
        "task",
        "protocol",
        "protocol_version",
        "withheld",
        "verifier",
        "run_id",
        "receipt",
        "receipt_sha256",
        "sealed_at",
    ):
        if field not in record or record[field] in (None, "", [], {}):
            return False, f"missing-field:{field}"
    if record["protocol"] != protocol_id:
        return False, f"protocol-mismatch:{record['protocol']!r}"
    if record["protocol_version"] != version:
        return False, f"protocol-version-mismatch:{record['protocol_version']!r}"
    if record.get("verified") is not True:
        return False, "not-verified"

    withheld = record["withheld"]
    if not isinstance(withheld, list):
        return False, "withheld-not-a-list"
    if not withheld:
        return False, "withheld-empty"
    required = set(protocol.get("withheld_artifacts") or [])
    named: set[str] = set()
    for item in withheld:
        if not isinstance(item, dict):
            return False, "withheld-item-not-an-object"
        artifact = item.get("artifact")
        digest = item.get("sha256")
        if not isinstance(artifact, str) or not artifact:
            return False, "withheld-item-missing-artifact"
        if not is_hex64(digest or ""):
            return False, f"withheld-item-bad-digest:{artifact}"
        named.add(artifact)
    missing = required - named
    if missing:
        return False, "withheld-artifacts-incomplete:" + ",".join(sorted(missing))

    claimed = str(record["receipt_sha256"]).strip().lower()
    if not is_hex64(claimed):
        return False, f"receipt-sha256-malformed:{claimed!r}"
    receipt_path = _resolve_receipt(protocol_path, str(record["receipt"]))
    if not os.path.isfile(receipt_path):
        return False, f"receipt-missing:{record['receipt']}"
    actual = file_sha256(receipt_path)
    if actual != claimed:
        return False, f"receipt-sha256-mismatch:claimed={claimed}:actual={actual}"
    return True, ""


def independence_dimension(
    task: str,
    coverage_row: dict,
    protocol: dict,
    protocol_path: str = WITHHOLDING_PROTOCOL,
):
    """Target-proof withholding evidence; never `construction = generated`.

    Order is deliberate and fail-closed:

    1. a disclosed `construction = transplanted:*` row is `no` by definition;
    2. a record that passes the hardened validator (T11.18.3) makes it `yes`;
    3. otherwise `unknown` if there is no record, and `no` if there is an
       invalid record.  A Boolean `verified = true` alone is never enough.
    """
    construction = (coverage_row.get("construction") or "").strip()
    if construction.startswith("transplanted:"):
        return "no", TRANSPLANTED_REASON
    records = (protocol or {}).get("records", {})
    entry = records.get(task) if isinstance(records, dict) else None
    if entry is None:
        if not protocol:
            return "unknown", WITHHOLDING_ABSENT_REASON
        return "unknown", "task-not-in-withholding-protocol"
    ok, reason = validate_withholding_record(entry, protocol, protocol_path)
    if ok:
        return "yes", ""
    return "no", f"withholding-record-invalid:{reason}"


def and3(conjuncts: list[tuple[str, str]]):
    """Three-valued AND over (name, value) pairs, value in {yes,no,unknown}.

    `no` if any conjunct is `no`; else `unknown` if any is `unknown`; else
    `yes`.  This is the admissibility value rule: `yes` demands *every*
    conjunct `yes`, and an `unknown` conjunct is never promoted to `yes`.
    """
    if any(value == "no" for _, value in conjuncts):
        return "no"
    if any(value == "unknown" for _, value in conjuncts):
        return "unknown"
    return "yes"


# ---------------------------------------------------------------------------
# Typed evidence key (T11.16.3)
# ---------------------------------------------------------------------------

KEY_MATERIAL_PREFIX = "evidence-proof-key/v1\n"
OBSERVATION_KEY_PREFIX = "evidence-observation-key/v1\n"
MERKLE_LEAF_PREFIX = "merkle-leaf/v1\n"
MERKLE_NODE_PREFIX = "merkle-node/v1\n"


def evidence_components(
    task: str,
    bindings: dict[str, dict[str, str]],
    artifact: str,
    expected: dict[str, dict[str, str]],
    statement: str,
    audit_row: dict | None,
    reproducible: str,
    replay: dict[str, dict],
    dependency: str,
    ledger: str,
    target_manifest: str,
    root: str = ROOT,
):
    """Return (components dict, reasons dict) for one task.

    Each per-evidence component is a 64-hex digest or `None` (unavailable).  A
    component is only populated from the same evidence that made its dimension
    `yes`, so a key never mixes `unknown` evidence into a hash.

    `ledger` is collection metadata (the digest of the replay-ledger bytes
    actually parsed) and is **not** an input to `K_proof`.  `target_manifest`
    (the SHA-256 of `research/sealed/targets.json`) and the engine/kernel
    identities are the freeze components.  `engine` and `kernel` are populated
    only from a digest the row recorded **at adjudication time**; a historical
    row that records none leaves them unavailable
    (`not-recorded-at-adjudication`) rather than silently borrowing the current
    freeze.  `observation_sha256` is the structured verdict;
    `transcript_sha256` is the actual captured execution record and is
    unavailable when the row records no capture.
    """
    components: dict[str, str | None] = {}
    reasons: dict[str, str] = {}
    row = replay.get(task) or {}

    if artifact == "yes":
        sha = (bindings.get(task, {}).get("object_sha256") or "").strip().lower()
        if is_hex64(sha):
            components["artifact"] = sha
            reasons["artifact"] = ""
        else:
            components["artifact"] = None
            reasons["artifact"] = "artifact-sha256-malformed"
    else:
        components["artifact"] = None
        reasons["artifact"] = f"artifact-unavailable:{artifact}"

    if statement == "yes":
        sha = (expected.get(task, {}).get("expected_statement_sha256") or "").strip().lower()
        if is_hex64(sha):
            components["statement"] = sha
            reasons["statement"] = ""
        else:
            components["statement"] = None
            reasons["statement"] = "statement-sha256-malformed"
    else:
        components["statement"] = None
        reasons["statement"] = f"statement-unavailable:{statement}"

    if reproducible == "yes":
        sha = (audit_row or {}).get("answer_sha256", "").strip().lower()
        if is_hex64(sha):
            components["certificate"] = sha
            reasons["certificate"] = ""
        else:
            components["certificate"] = None
            reasons["certificate"] = "certificate-sha256-malformed"
    else:
        components["certificate"] = None
        reasons["certificate"] = f"certificate-unavailable:{reproducible}"

    rel = SEMANTICS_FILE.get(arch_of(task))
    full = os.path.join(SEMANTICS_ROOT, rel) if rel else None
    if full and os.path.exists(full):
        components["semantics"] = file_sha256(full)
        reasons["semantics"] = ""
    else:
        components["semantics"] = None
        reasons["semantics"] = f"semantics-model-missing:{rel}"

    if dependency == "yes":
        material = (
            "dependency-closure/v1\n"
            + json.dumps(
                {
                    "axiom_mask_ids": row.get("axiom_mask_ids"),
                    "nhyps": row.get("nhyps"),
                    "nfrees": row.get("nfrees"),
                },
                sort_keys=True,
                separators=(",", ":"),
            )
            + "\n"
        )
        components["dependencies"] = text_sha256(material)
        reasons["dependencies"] = ""
    else:
        components["dependencies"] = None
        reasons["dependencies"] = f"dependencies-unavailable:{dependency}"

    if is_hex64(target_manifest or ""):
        components["target_manifest"] = target_manifest.strip().lower()
        reasons["target_manifest"] = ""
    else:
        components["target_manifest"] = None
        reasons["target_manifest"] = "target-manifest-digest-malformed"

    engine = None
    if current_evidence is not None:
        engine = current_evidence.row_recorded_identity(
            row, current_evidence.ENGINE_ROW_FIELDS
        )
    if is_hex64(engine or ""):
        components["engine"] = engine
        reasons["engine"] = ""
    else:
        components["engine"] = None
        reasons["engine"] = "not-recorded-at-adjudication"

    kernel = None
    if current_evidence is not None:
        kernel = current_evidence.row_recorded_identity(
            row, current_evidence.KERNEL_ROW_FIELDS
        )
    if is_hex64(kernel or ""):
        components["kernel"] = kernel
        reasons["kernel"] = ""
    else:
        components["kernel"] = None
        reasons["kernel"] = "not-recorded-at-adjudication"

    if is_hex64(ledger or ""):
        components["ledger"] = ledger.strip().lower()
        reasons["ledger"] = ""
    else:
        components["ledger"] = None
        reasons["ledger"] = "ledger-digest-malformed"

    observation = None
    if current_evidence is not None:
        observation = current_evidence.observation_identity(row)
    if is_hex64(observation or "") and observation != components["ledger"]:
        components["observation_sha256"] = observation
        reasons["observation_sha256"] = ""
    else:
        components["observation_sha256"] = None
        reasons["observation_sha256"] = (
            "observation-unavailable:not-recorded-at-adjudication"
            if not is_hex64(observation or "")
            else "observation-borrows-ledger-digest"
        )

    transcript = None
    if current_evidence is not None:
        transcript = current_evidence.transcript_identity(row, root)
    if is_hex64(transcript or "") and transcript != components["ledger"]:
        components["transcript_sha256"] = transcript
        reasons["transcript_sha256"] = ""
    else:
        components["transcript_sha256"] = None
        reasons["transcript_sha256"] = (
            "transcript-unavailable:not-recorded-at-adjudication"
            if not is_hex64(transcript or "")
            else "transcript-borrows-ledger-digest"
        )

    verdict = None
    if current_evidence is not None:
        verdict = current_evidence.verdict_identity(row)
    if is_hex64(verdict or ""):
        components["verdict"] = verdict
        reasons["verdict"] = ""
    else:
        components["verdict"] = None
        reasons["verdict"] = "verdict-unavailable:not-recorded-at-adjudication"

    return components, reasons


def compute_evidence_key(components: dict[str, str | None], reasons=None):
    """`K_proof`: SHA-256 over the eight proof components, or `unknown`.

    The replay ledger and the transcript are deliberately excluded; they belong
    to the collection and observation layers (T11.59.3.4).
    """
    missing = [
        name
        for name in PROOF_KEY_COMPONENTS
        if not is_hex64(components.get(name) or "")
    ]
    if missing:
        detail = []
        for name in missing:
            reason = (reasons or {}).get(name) or "unavailable"
            detail.append(f"{name}={reason}")
        return "unknown", "unavailable-components:" + ",".join(detail)
    material = KEY_MATERIAL_PREFIX + "".join(
        f"{name}={components[name]}\n" for name in PROOF_KEY_COMPONENTS
    )
    return text_sha256(material), ""


def compute_observation_key(components: dict[str, str | None], reasons=None):
    """`K_observation`: H(K_proof, observation_sha256, transcript_sha256, verdict).

    All four inputs must be available.  A historical row records no captured
    transcript, so its observation key is `unknown` rather than a key over the
    ledger or the structured verdict alone.
    """
    proof_key = components.get("proof_key")
    inputs = (
        ("proof_key", proof_key),
        ("observation_sha256", components.get("observation_sha256")),
        ("transcript_sha256", components.get("transcript_sha256")),
        ("verdict", components.get("verdict")),
    )
    missing = [name for name, value in inputs if not is_hex64(value or "")]
    if missing:
        detail = []
        for name in missing:
            reason = (reasons or {}).get(name) or "unavailable"
            detail.append(f"{name}={reason}")
        return "unknown", "unavailable-inputs:" + ",".join(detail)
    material = OBSERVATION_KEY_PREFIX + "".join(
        f"{name}={value}\n" for name, value in inputs
    )
    return text_sha256(material), ""


def merkle_root(observation_keys):
    """`K_collection`: Merkle root over the ordered observation keys.

    Returns `(root, reason)`.  A collection with any unavailable observation key
    has no root: a partial collection is not a collection identity.  Odd levels
    duplicate their last node so the root is deterministic for any length.
    """
    keys = list(observation_keys)
    if not keys:
        return "unknown", "empty-collection"
    if any(not is_hex64(key or "") for key in keys):
        return "unknown", "unavailable-observation-key"
    level = [text_sha256(MERKLE_LEAF_PREFIX + key) for key in keys]
    while len(level) > 1:
        if len(level) % 2:
            level = level + [level[-1]]
        level = [
            text_sha256(MERKLE_NODE_PREFIX + level[index] + level[index + 1])
            for index in range(0, len(level), 2)
        ]
    return level[0], ""


def admission_result(rows: list[dict[str, str]]):
    """Admit a task only when consistency is *proved*, never by a bare hash.

    `rows` are dicts with `task`, an optional `evidence_key`, and the components
    the table carries.  The rule is fail closed (T11.59.3.1):

    * a row that supplies a well-formed `evidence_key` but no components is
      refused with `key-without-components`;
    * when components are present the key is recomputed from exactly those
      components (in canonical order) and compared to the supplied key; a
      mismatch is refused with `key-components-mismatch`;
    * a row with no available component is a name-only match and is refused;
    * every observation of one task must then share the same recomputed key.

    A checker table declares its own binding schema by its columns.  The
    production path always supplies the eight `K_proof` components, so its key
    is the strict `K_proof`; a legacy five-component observation table still
    recomputes a meaningful (narrower) key from the components it carries.
    """
    by_task: dict[str, list[tuple[str | None, str]]] = {}
    for row in rows:
        task = row.get("task", "")
        supplied = (row.get("evidence_key") or "").strip().lower()
        names = [name for name in PROOF_KEY_COMPONENTS if name in row]
        recomputed = None
        if names:
            values = [row.get(name) for name in names]
            if all(is_hex64(value) for value in values):
                material = KEY_MATERIAL_PREFIX + "".join(
                    f"{name}={values[i].strip().lower()}\n"
                    for i, name in enumerate(names)
                )
                recomputed = text_sha256(material)

        if names:
            if recomputed is None:
                by_task.setdefault(task, []).append(
                    (None, "name-only-match:evidence-key-unavailable")
                )
            elif is_hex64(supplied) and supplied != recomputed:
                by_task.setdefault(task, []).append(
                    (
                        None,
                        f"key-components-mismatch:supplied={supplied}:recomputed={recomputed}",
                    )
                )
            else:
                by_task.setdefault(task, []).append((recomputed, ""))
        elif is_hex64(supplied):
            by_task.setdefault(task, []).append((None, "key-without-components"))
        else:
            by_task.setdefault(task, []).append(
                (None, "name-only-match:evidence-key-unavailable")
            )

    admitted: list[str] = []
    refusals: list[tuple[str, str]] = []
    for task in sorted(by_task):
        entries = by_task[task]
        reasons = [reason for _key, reason in entries if reason]
        if reasons:
            refusals.append((task, reasons[0]))
            continue
        keys = [key for key, _reason in entries]
        unique = sorted(set(keys))
        if len(unique) != 1:
            refusals.append(
                (task, "conflicting-evidence-keys:" + ",".join(unique))
            )
            continue
        admitted.append(task)
    return admitted, refusals


# ---------------------------------------------------------------------------
# Authenticity (separate from key consistency)
# ---------------------------------------------------------------------------


def _resolve_path(path: str):
    if not path:
        return None
    return path if os.path.isabs(path) else os.path.join(ROOT, path)


def _authenticate_path(path: str, recorded: str):
    """(value, reason) for one recorded digest and a byte path."""
    if not path:
        return "unknown", "path-unrecorded"
    if not is_hex64(recorded or ""):
        return "unknown", f"recorded-digest-unavailable:{recorded!r}"
    full = _resolve_path(path)
    if full is None or not os.path.isfile(full):
        return "unknown", f"bytes-unavailable:{path}"
    actual = file_sha256(full)
    recorded = recorded.strip().lower()
    if actual != recorded:
        return "no", f"digest-mismatch:recorded={recorded}:actual={actual}"
    return "yes", ""


def _certificate_path(task: str, emission_row: dict | None):
    if not emission_row:
        return ""
    command = emission_row.get("command") or ""
    try:
        words = shlex.split(command)
    except ValueError:
        words = command.split()
    for index, word in enumerate(words):
        if word == "--out" and index + 1 < len(words):
            return words[index + 1]
    fallback = os.path.join(".bench", "xcii349", f"{task}.answer.txt")
    return fallback if os.path.exists(os.path.join(ROOT, fallback)) else ""


def _recorded(value) -> str:
    """A recorded digest, treating the `unknown` sentinel as absent."""
    text = str(value or "").strip()
    return "" if text.lower() == "unknown" else text


def authenticity_result(
    task: str,
    row: dict,
    bindings: dict[str, dict[str, str]] | None = None,
    expected: dict[str, dict[str, str]] | None = None,
    emission: dict[str, dict[str, str]] | None = None,
) -> dict:
    """Recompute artifact/statement/certificate digests from actual bytes.

    This is deliberately **not** key consistency.  A component is `yes` only
    when a path resolves, the bytes exist, and they hash to the recorded digest;
    `no` on a mismatch; `unknown` when the path or bytes are unavailable.  The
    statement digest is over the derived term, not a file, so it stays `unknown`
    unless a row names an explicit `statement_path`.
    """
    bindings = bindings or {}
    expected = expected or {}
    emission = emission or {}
    binding = bindings.get(task, {})
    statement_row = expected.get(task, {})
    emission_row = emission.get(task, {})

    artifact_path = (
        row.get("artifact_path")
        or binding.get("object_path")
        or ""
    )
    artifact_sha = (
        _recorded(row.get("artifact_sha256"))
        or _recorded(row.get("artifact"))
        or binding.get("object_sha256")
        or ""
    )
    certificate_path = row.get("certificate_path") or _certificate_path(task, emission_row)
    certificate_sha = (
        _recorded(row.get("certificate_sha256"))
        or _recorded(row.get("certificate"))
        or emission_row.get("emitted_sha256")
        or ""
    )
    statement_path = row.get("statement_path") or ""
    statement_sha = (
        _recorded(row.get("statement_sha256"))
        or _recorded(row.get("statement"))
        or statement_row.get("expected_statement_sha256")
        or ""
    )

    results = {
        "artifact": _authenticate_path(artifact_path, artifact_sha),
        "statement": _authenticate_path(statement_path, statement_sha),
        "certificate": _authenticate_path(certificate_path, certificate_sha),
    }
    if any(value == "no" for value, _reason in results.values()):
        overall = "no"
    elif any(value == "unknown" for value, _reason in results.values()):
        overall = "unknown"
    else:
        overall = "yes"
    return {"task": task, "overall": overall, "components": results}


# ---------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------


def parse_args(argv: list[str]):
    opts = {
        "out": OUT,
        "audit": AUDIT,
        "artifacts": ARTIFACTS,
        "evidence_keys_out": EVIDENCE_KEYS,
        "frozen": FROZEN,
        "check_admission": None,
        "check_emission": None,
        "check_withholding": None,
        "verify_authenticity": None,
        "admit_observation": None,
        "bound_observations": None,
        "self_test": False,
        "require_resolver": True,
    }
    i = 0
    while i < len(argv):
        key = argv[i]
        if key == "--out":
            opts["out"] = argv[i + 1]
            i += 2
        elif key == "--audit":
            opts["audit"] = argv[i + 1]
            i += 2
        elif key == "--artifact-bindings":
            opts["artifacts"] = argv[i + 1]
            i += 2
        elif key == "--evidence-keys-out":
            opts["evidence_keys_out"] = argv[i + 1]
            i += 2
        elif key == "--frozen":
            opts["frozen"] = argv[i + 1]
            i += 2
        elif key == "--check-admission":
            opts["check_admission"] = argv[i + 1]
            i += 2
        elif key == "--check-emission":
            opts["check_emission"] = argv[i + 1]
            i += 2
        elif key == "--check-withholding":
            opts["check_withholding"] = argv[i + 1]
            i += 2
        elif key == "--verify-authenticity":
            opts["verify_authenticity"] = argv[i + 1]
            i += 2
        elif key == "--admit-observation":
            opts["admit_observation"] = argv[i + 1]
            i += 2
        elif key == "--bound-observations":
            opts["bound_observations"] = argv[i + 1]
            i += 2
        elif key == "--self-test":
            opts["self_test"] = True
            i += 1
        elif key == "--require-resolver":
            opts["require_resolver"] = True
            i += 1
        elif key == "--historical-audit":
            # Explicit opt-out: historical analysis only. This mode cannot publish
            # current assurance claims; production generation must use the
            # canonical resolver.
            opts["require_resolver"] = False
            i += 1
        else:
            raise SystemExit(f"unknown argument {key!r}")
    return opts


def official_ok_rows() -> set[str]:
    """Every task with an `OK` verdict in a frozen official-eval receipt."""
    ok: set[str] = set()
    for name in VERDICT_RECEIPTS:
        path = os.path.join(ROOT, "research", "receipts", name)
        with open(path, "r", encoding="utf-8") as handle:
            for line in handle:
                line = line.strip()
                if not line:
                    continue
                fields = [f.strip().strip('"') for f in line.split(",")]
                if len(fields) == 2 and fields[1] == "OK":
                    ok.add(fields[0])
    return ok


def emitter_cache_for(tasks: set[str]) -> dict[str, str | None]:
    cache: dict[str, str | None] = {}
    for task in tasks:
        arch = arch_of(task)
        if arch not in cache:
            cache[arch] = emitter_digest(task)
    return cache


def read_csv_rows(path: str) -> list[dict[str, str]]:
    with open(path, "r", encoding="utf-8", newline="") as handle:
        return list(csv.DictReader(handle))


def check_admission(path: str) -> int:
    rows = read_csv_rows(path)
    admitted, refusals = admission_result(rows)
    print(f"observations {len(rows)}")
    print(f"admitted {len(admitted)}")
    for task in admitted:
        print(f"  admit {task}")
    print(f"refused {len(refusals)}")
    for task, reason in refusals:
        print(f"  refuse {task}: {reason}")
    return 0 if not refusals else 1


BOUND_OBSERVATION_SCHEMA = "bound-observation/v1"
VERDICT_LINE_RE = re.compile(r"^===VERDICT=== (.+)$", re.MULTILINE)


def _record_path(path):
    if not isinstance(path, str) or not path.strip():
        return None
    return path if os.path.isabs(path) else os.path.join(ROOT, path)


def _digest_of_recorded_bytes(problems, label, entry, field="sha256"):
    """Re-hash one `{path, bytes, sha256}` artifact; return its digest or None.

    A missing file, a byte-count disagreement or a digest disagreement is a
    refusal.  Nothing is inferred from the recorded digest alone.
    """
    if not isinstance(entry, dict):
        problems.append(f"{label}:not-an-object")
        return None
    path = _record_path(entry.get("path"))
    if path is None or not os.path.isfile(path):
        problems.append(f"{label}:bytes-unavailable:{entry.get('path')!r}")
        return None
    actual_bytes = os.path.getsize(path)
    actual_sha = file_sha256(path)
    if entry.get("present") is False:
        problems.append(f"{label}:recorded-absent")
    if "bytes" in entry and entry.get("bytes") != actual_bytes:
        problems.append(
            f"{label}:bytes-mismatch:recorded={entry.get('bytes')}:actual={actual_bytes}"
        )
    recorded = (entry.get(field) or "").strip().lower()
    if not is_hex64(recorded):
        problems.append(f"{label}:digest-unrecorded:{recorded!r}")
        return None
    if recorded != actual_sha:
        problems.append(
            f"{label}:sha256-mismatch:recorded={recorded}:actual={actual_sha}"
        )
        return None
    return actual_sha


def _dependency_closure_digest(mask, nhyps, nfrees) -> str:
    """The same canonical closure digest `evidence_components` computes."""
    material = (
        "dependency-closure/v1\n"
        + json.dumps(
            {"axiom_mask_ids": mask, "nhyps": nhyps, "nfrees": nfrees},
            sort_keys=True,
            separators=(",", ":"),
        )
        + "\n"
    )
    return text_sha256(material)


def parse_verdict_line(text: str):
    """Parse the last `===VERDICT===` line of a captured kernel transcript."""
    matches = VERDICT_LINE_RE.findall(text)
    if not matches:
        return None
    fields = {}
    for part in matches[-1].split():
        if "=" in part:
            key, value = part.split("=", 1)
            fields[key] = value
    return fields


def recompute_bound_observation(record: dict):
    """Recompute every component of one bound observation from its bytes.

    Returns `(problems, recomputed)`.  `problems` is empty only when each of
    the eight `K_proof` components, both observation-layer digests and both
    keys agree with what is recorded.  The transcript's own verdict line is also
    required to name the bound statement, artifact, mask, hypothesis count and
    free-variable count: the structured verdict is never taken on trust.
    """
    problems: list[str] = []
    if not isinstance(record, dict):
        return ["record:not-an-object"], {}
    if record.get("schema") != BOUND_OBSERVATION_SCHEMA:
        problems.append(f"schema:{record.get('schema')!r}")
    task = record.get("task")
    arch = record.get("arch")
    if not isinstance(task, str) or not task:
        problems.append("task:missing")
    if arch not in ("arm", "x86"):
        problems.append(f"arch:{arch!r}")
    if problems:
        return problems, {}

    components: dict[str, str | None] = {}

    artifact = record.get("artifact") or {}
    components["artifact"] = _digest_of_recorded_bytes(problems, "artifact", artifact)

    statement = record.get("statement") or {}
    statement_file_sha = _digest_of_recorded_bytes(
        problems, "statement-file", statement, field="file_sha256"
    )
    expected = load_csv_map(EXPECTED_STATEMENTS).get(task, {})
    expected_sha = (expected.get("expected_statement_sha256") or "").strip().lower()
    if not is_hex64(expected_sha):
        problems.append("statement:no-expected-digest-for-task")
        components["statement"] = None
    else:
        recorded = (statement.get("expected_statement_sha256") or "").strip().lower()
        if recorded != expected_sha:
            problems.append(
                "statement:expected-digest-mismatch:"
                f"recorded={recorded}:table={expected_sha}"
            )
        components["statement"] = expected_sha
    if statement_file_sha is None:
        components["statement"] = None

    certificate = record.get("certificate") or {}
    components["certificate"] = _digest_of_recorded_bytes(
        problems, "certificate", certificate
    )

    semantics = record.get("semantics") or {}
    components["semantics"] = _digest_of_recorded_bytes(problems, "semantics", semantics)
    expected_semantics = SEMANTICS_FILE.get(arch)
    if expected_semantics and not str(semantics.get("path", "")).endswith(expected_semantics):
        problems.append(
            "semantics:wrong-model:"
            f"recorded={semantics.get('path')!r}:expected-suffix={expected_semantics}"
        )

    dependencies = record.get("dependencies") or {}
    mask = dependencies.get("axiom_mask_ids")
    nhyps = dependencies.get("nhyps")
    nfrees = dependencies.get("nfrees")
    if mask != FOUNDATIONAL_MASK or nhyps != 0 or nfrees != 0:
        problems.append(
            f"dependencies:not-foundational:mask={mask!r}:nhyps={nhyps!r}:nfrees={nfrees!r}"
        )
        components["dependencies"] = None
    else:
        digest = _dependency_closure_digest(mask, nhyps, nfrees)
        recorded = (dependencies.get("sha256") or "").strip().lower()
        if recorded != digest:
            problems.append(
                f"dependencies:digest-mismatch:recorded={recorded}:recomputed={digest}"
            )
        components["dependencies"] = digest

    target = record.get("target_manifest") or {}
    manifest_sha = _digest_of_recorded_bytes(problems, "target-manifest", target)
    frozen_doc = None
    try:
        with open(FROZEN, "rb") as handle:
            frozen_doc = json.loads(handle.read())
    except (OSError, json.JSONDecodeError) as exc:
        problems.append(f"frozen-descriptor-unreadable:{exc}")
    if isinstance(frozen_doc, dict) and manifest_sha is not None:
        frozen_manifest = (frozen_doc.get("manifest_sha256") or "").strip().lower()
        if frozen_manifest != manifest_sha:
            problems.append(
                "target-manifest:disagrees-with-freeze:"
                f"recorded={manifest_sha}:frozen={frozen_manifest}"
            )
    components["target_manifest"] = manifest_sha

    if current_evidence is None:
        problems.append("current_evidence-unavailable")
        components["engine"] = None
        components["kernel"] = None
    else:
        engine = record.get("engine") or {}
        engine_doc = engine.get("doc") or {}
        for index, entry in enumerate(engine_doc.get("engine_binaries") or []):
            _digest_of_recorded_bytes(problems, f"engine.binaries[{index}]", entry)
        cargo_lock_sha = _digest_of_recorded_bytes(
            problems, "engine.cargo_lock", engine_doc.get("cargo_lock") or {}
        )
        if isinstance(frozen_doc, dict):
            frozen_lock = (frozen_doc.get("cargo_lock") or {}).get("sha256", "")
            if (cargo_lock_sha or "").strip().lower() != frozen_lock.strip().lower():
                problems.append(
                    "engine.cargo_lock-disagrees-with-freeze:"
                    f"recorded={cargo_lock_sha}:frozen={frozen_lock}"
                )
            if engine_doc.get("dependency_closure") != frozen_doc.get(
                "dependency_closure"
            ):
                problems.append("engine.dependency_closure-disagrees-with-freeze")
        try:
            engine_sha = current_evidence.engine_identity_from_doc(engine_doc)
        except Exception as exc:  # pragma: no cover - defensive
            engine_sha = None
            problems.append(f"engine:identity-error:{exc}")
        recorded_engine = (engine.get("identity_sha256") or "").strip().lower()
        if not is_hex64(engine_sha or ""):
            problems.append("engine:identity-unavailable")
        elif recorded_engine != engine_sha:
            problems.append(
                f"engine:identity-mismatch:recorded={recorded_engine}:recomputed={engine_sha}"
            )
        components["engine"] = engine_sha if is_hex64(engine_sha or "") else None

        kernel = record.get("kernel") or {}
        kernel_doc = kernel.get("doc") or {}
        hol = kernel_doc.get("hol") or {}
        _digest_of_recorded_bytes(
            problems, "kernel.hol.entry_point", hol.get("entry_point") or {}
        )
        for index, entry in enumerate(hol.get("library") or []):
            _digest_of_recorded_bytes(problems, f"kernel.hol.library[{index}]", entry)
        for index, entry in enumerate(kernel_doc.get("kernel_library") or []):
            _digest_of_recorded_bytes(problems, f"kernel.scripts[{index}]", entry)
        try:
            kernel_sha = current_evidence.kernel_identity_from_doc(kernel_doc)
        except Exception as exc:  # pragma: no cover - defensive
            kernel_sha = None
            problems.append(f"kernel:identity-error:{exc}")
        recorded_kernel = (kernel.get("identity_sha256") or "").strip().lower()
        if not is_hex64(kernel_sha or ""):
            problems.append("kernel:identity-unavailable")
        elif recorded_kernel != kernel_sha:
            problems.append(
                f"kernel:identity-mismatch:recorded={recorded_kernel}:recomputed={kernel_sha}"
            )
        components["kernel"] = kernel_sha if is_hex64(kernel_sha or "") else None

    transcript = record.get("transcript") or {}
    transcript_text = None
    transcript_sha = None
    transcript_len = None
    path = _record_path(transcript.get("path"))
    if path is None or not os.path.isfile(path):
        problems.append(f"transcript:bytes-unavailable:{transcript.get('path')!r}")
    else:
        try:
            with open(path, "rb") as handle:
                raw = handle.read()
            if (transcript.get("encoding") or "") == "gzip":
                raw = gzip.decompress(raw)
            transcript_len = len(raw)
            transcript_text = raw.decode("utf-8", "replace")
            transcript_sha = hashlib.sha256(raw).hexdigest()
        except (OSError, gzip.BadGzipFile) as exc:
            problems.append(f"transcript:unreadable:{exc}")
    if transcript_text is not None:
        if transcript.get("bytes") != transcript_len:
            problems.append(
                "transcript:bytes-mismatch:"
                f"recorded={transcript.get('bytes')!r}:actual={transcript_len}"
            )
        recorded = (transcript.get("sha256") or "").strip().lower()
        if recorded != transcript_sha:
            problems.append(
                f"transcript:sha256-mismatch:recorded={recorded}:actual={transcript_sha}"
            )
    components["transcript_sha256"] = transcript_sha

    verdict = record.get("verdict") or {}
    observation = record.get("observation") or {}
    if transcript_text is not None:
        line = parse_verdict_line(transcript_text)
        if line is None:
            problems.append("transcript:no-verdict-line")
        else:
            checks = (
                ("status", line.get("status"), verdict.get("status")),
                ("theorem", line.get("theorem"), task.rsplit(".", 1)[-1]),
                (
                    "conclusion_sha256",
                    (line.get("conclusion_sha256") or "").lower(),
                    components.get("statement"),
                ),
                (
                    "object_sha256",
                    (line.get("object_sha256") or "").lower(),
                    components.get("artifact"),
                ),
                ("hyp", line.get("hyp"), str(verdict.get("nhyps"))),
                ("frees", line.get("frees"), str(verdict.get("nfrees"))),
                ("axiom_mask", line.get("axiom_mask"), ",".join(str(i) for i in FOUNDATIONAL_MASK)),
            )
            for name, got, want in checks:
                if got != want:
                    problems.append(
                        f"transcript:verdict-{name}-mismatch:line={got!r}:recorded={want!r}"
                    )

    if verdict.get("status") != "checked":
        problems.append(f"verdict:not-checked:{verdict.get('status')!r}")
    if verdict.get("adjudicator_exit") != 0 or verdict.get("kernel_exit") != 0:
        problems.append(
            "verdict:nonzero-exit:"
            f"adjudicator={verdict.get('adjudicator_exit')!r}:"
            f"kernel={verdict.get('kernel_exit')!r}"
        )
    if verdict.get("axiom_mask_ids") != FOUNDATIONAL_MASK:
        problems.append(f"verdict:axiom-mask:{verdict.get('axiom_mask_ids')!r}")
    if verdict.get("nhyps") != 0 or verdict.get("nfrees") != 0:
        problems.append(
            f"verdict:counts:hyp={verdict.get('nhyps')!r}:frees={verdict.get('nfrees')!r}"
        )
    verdict_sha = current_evidence.verdict_identity(verdict) if current_evidence else None
    recorded_verdict = (verdict.get("sha256") or "").strip().lower()
    if not is_hex64(verdict_sha or ""):
        problems.append("verdict:digest-unavailable")
    elif recorded_verdict != verdict_sha:
        problems.append(
            f"verdict:digest-mismatch:recorded={recorded_verdict}:recomputed={verdict_sha}"
        )
    components["verdict"] = verdict_sha

    observation_sha = (
        current_evidence.observation_identity(observation) if current_evidence else None
    )
    recorded_observation = (observation.get("sha256") or "").strip().lower()
    if not is_hex64(observation_sha or ""):
        problems.append("observation:digest-unavailable")
    elif recorded_observation != observation_sha:
        problems.append(
            "observation:digest-mismatch:"
            f"recorded={recorded_observation}:recomputed={observation_sha}"
        )
    components["observation_sha256"] = observation_sha

    proof_key, proof_reason = compute_evidence_key(components)
    components["proof_key"] = proof_key if is_hex64(proof_key) else None
    observation_key, observation_reason = compute_observation_key(components)
    keys = record.get("keys") or {}
    recorded_proof = (keys.get("K_proof") or "").strip().lower()
    recorded_observation_key = (keys.get("K_observation") or "").strip().lower()
    if not is_hex64(proof_key):
        problems.append(f"K_proof:unavailable:{proof_reason}")
    elif recorded_proof != proof_key:
        problems.append(
            f"K_proof:mismatch:recorded={recorded_proof}:recomputed={proof_key}"
        )
    if not is_hex64(observation_key):
        problems.append(f"K_observation:unavailable:{observation_reason}")
    elif recorded_observation_key != observation_key:
        problems.append(
            "K_observation:mismatch:"
            f"recorded={recorded_observation_key}:recomputed={observation_key}"
        )

    recomputed = {
        "task": task,
        "components": components,
        "K_proof": proof_key,
        "K_observation": observation_key,
        "proof_reason": proof_reason,
        "observation_reason": observation_reason,
    }
    return problems, recomputed


def load_bound_observations(directory):
    """Recompute every `bound-observation/v1` record in a directory.

    Returns `(by_task, unavailable)`.  Only a record whose every component
    re-hashes and whose keys reproduce is returned; a stale or tampered record
    is listed as unavailable and the task falls back to the historical row.
    """
    by_task: dict[str, dict] = {}
    unavailable: list[tuple[str, str]] = []
    if not directory:
        return by_task, unavailable
    if not os.path.isdir(directory):
        unavailable.append((directory, "bound-observations-directory-missing"))
        return by_task, unavailable
    for name in sorted(os.listdir(directory)):
        path = os.path.join(directory, name, "observation.json")
        if not os.path.isfile(path):
            continue
        try:
            with open(path, "r", encoding="utf-8") as handle:
                record = json.load(handle)
        except (OSError, json.JSONDecodeError) as exc:
            unavailable.append((name, f"unreadable:{exc}"))
            continue
        problems, recomputed = recompute_bound_observation(record)
        task = record.get("task") if isinstance(record, dict) else None
        if problems:
            unavailable.append((task or name, problems[0]))
            continue
        by_task[task] = recomputed
    return by_task, unavailable


def check_bound_observation(path: str) -> int:
    """`--admit-observation`: recompute one bound observation and admit it."""
    try:
        with open(path, "r", encoding="utf-8") as handle:
            record = json.load(handle)
    except (OSError, json.JSONDecodeError) as exc:
        print(f"refused 1")
        print(f"  refuse {path}: unreadable: {exc}")
        return 2
    problems, recomputed = recompute_bound_observation(record)
    task = (record or {}).get("task", "?") if isinstance(record, dict) else "?"
    print(f"bound_observation {task}")
    if problems:
        print(f"refused 1")
        for problem in problems:
            print(f"  refuse {task}: {problem}")
        return 1
    print(f"  K_proof {recomputed['K_proof']}")
    print(f"  K_observation {recomputed['K_observation']}")
    print("admitted 1")
    return 0


def check_emission(path: str) -> int:
    rows = read_csv_rows(path)
    tasks = {row.get("task", "") for row in rows}
    cache = emitter_cache_for(tasks)
    not_reproducible = 0
    for row in rows:
        task = row.get("task", "")
        value, reason = current_emission_dimension(task, {}, {task: row}, cache)
        if value != "yes":
            not_reproducible += 1
            print(f"  {task}: currently_reproducible={value} reason={reason}")
    print(f"rows {len(rows)}")
    print(f"currently_reproducible_yes {len(rows) - not_reproducible}")
    print(f"currently_reproducible_not_yes {not_reproducible}")
    return 0 if not_reproducible == 0 else 1


def check_withholding(path: str) -> int:
    """Validate a withholding protocol document and every record in it."""
    if not os.path.exists(path):
        print(f"withholding protocol not found: {path}")
        return 1
    protocol = load_json(path)
    problems: list[str] = []
    if not isinstance(protocol.get("protocol"), str) or not protocol["protocol"]:
        problems.append("protocol-id-missing")
    if not isinstance(protocol.get("version"), int):
        problems.append("protocol-version-missing")
    declared = protocol.get("withheld_artifacts")
    if not isinstance(declared, list) or not declared:
        problems.append("withheld-artifacts-missing")
    records = protocol.get("records")
    if not isinstance(records, dict):
        problems.append("records-not-an-object")
        records = {}

    accepted = 0
    for task in sorted(records):
        record = records[task]
        if isinstance(record, dict) and record.get("task") != task:
            problems.append(f"{task}:task-key-mismatch:{record.get('task')!r}")
            print(f"  refuse {task}: task-key-mismatch")
            continue
        ok, reason = validate_withholding_record(record, protocol, path)
        if ok:
            accepted += 1
            print(f"  accept {task}")
        else:
            problems.append(f"{task}:{reason}")
            print(f"  refuse {task}: {reason}")
    print(f"records {len(records)}")
    print(f"accepted {accepted}")
    if problems:
        print("refused " + "; ".join(problems))
        return 1
    return 0


def check_authenticity(path: str) -> int:
    """Recompute digests from bytes; never infer authenticity from a hash alone.

    A CSV table is checked per row (artifact, statement, certificate).  A JSON
    descriptor is checked artifact by artifact.  The result is a distinct output
    from key consistency: `yes` only when every checked byte set matches, `no`
    on a mismatch, `unknown` when the bytes are unavailable.
    """
    if path.lower().endswith(".json"):
        try:
            value, report = load_frozen_authenticity(path)
        except ValueError as exc:
            print(f"authenticity: {exc}")
            return 2
        counts = {"yes": 0, "no": 0, "unknown": 0}
        for kind, artifact, status, reason in report["artifacts"]:
            counts[status] += 1
            if status != "yes":
                print(f"  {kind} {artifact}: {status} {reason}")
        print(
            "frozen_authenticity "
            + " ".join(f"{name}={counts[name]}" for name in ("yes", "no", "unknown"))
            + f" overall={value}"
        )
        return 0 if value == "yes" else 1

    rows = read_csv_rows(path)
    bindings = load_csv_map(ARTIFACTS)
    expected = load_csv_map(EXPECTED_STATEMENTS)
    emission = load_csv_map(CURRENT_EMISSION)
    counts = {status: 0 for status in ("yes", "no", "unknown")}
    component_counts = {
        name: {status: 0 for status in ("yes", "no", "unknown")}
        for name in ("artifact", "statement", "certificate")
    }
    for row in rows:
        task = row.get("task", "")
        result = authenticity_result(task, row, bindings, expected, emission)
        counts[result["overall"]] += 1
        for name, (value, reason) in result["components"].items():
            component_counts[name][value] += 1
            if value != "yes":
                print(f"  {task} {name}: {value} {reason}")
    print(f"rows {len(rows)}")
    for name in ("artifact", "statement", "certificate"):
        c = component_counts[name]
        print(f"authenticity_{name}: yes={c['yes']} no={c['no']} unknown={c['unknown']}")
    print(
        "authenticity: "
        + " ".join(f"{name}={counts[name]}" for name in ("yes", "no", "unknown"))
    )
    return 0 if counts["yes"] == len(rows) else 1


def self_test() -> int:
    """Prove the separated identities, per-row transcript and fail-closed paths."""
    cases = []

    def check(name, cond):
        cases.append((name, bool(cond)))

    if current_evidence is None:
        print("self-test FAILED: tools/current_evidence.py is unavailable")
        return 1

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
    ids = current_evidence.frozen_identities_from_doc(frozen)
    target = ids["target_manifest_sha256"]
    engine = ids["engine_sha256"]
    kernel = ids["kernel_environment_sha256"]

    # (a) five separate identities: target manifest, engine and kernel differ.
    check("target manifest is a 64-hex digest", is_hex64(target))
    check("engine is a 64-hex digest", is_hex64(engine))
    check("kernel is a 64-hex digest", is_hex64(kernel))
    check("target manifest differs from the kernel", target != kernel)
    check("engine differs from the kernel", engine != kernel)
    check("engine differs from the target manifest", engine != target)

    # (b) the kernel identity moves when a kernel-library hash moves.
    kernel_changed = json.loads(json.dumps(frozen))
    kernel_changed["kernel_library"][0]["sha256"] = "9" * 64
    check(
        "kernel identity changes with a kernel-library hash",
        current_evidence.kernel_identity_from_doc(kernel_changed) != kernel,
    )
    check(
        "kernel change leaves the engine fixed",
        current_evidence.engine_identity_from_doc(kernel_changed) == engine,
    )

    # (c) the engine identity moves when an engine-binary hash moves.
    engine_changed = json.loads(json.dumps(frozen))
    engine_changed["engine_binaries"][0]["sha256"] = "8" * 64
    check(
        "engine identity changes with an engine-binary hash",
        current_evidence.engine_identity_from_doc(engine_changed) != engine,
    )
    check(
        "engine change leaves the kernel fixed",
        current_evidence.kernel_identity_from_doc(engine_changed) == kernel,
    )

    # (d)/(e) per-row transcript; unbound engine/kernel are not back-filled.
    task_a = "arm.example.TASK_A_CORRECT"
    task_b = "arm.example.TASK_B_CORRECT"
    row_a = {
        "task": task_a,
        "arch": "arm",
        "status": "PASS",
        "answer_sha256": "a" * 64,
        "axiom_mask_ids": [1, 2, 3],
        "nhyps": 0,
        "nfrees": 0,
        "identity": "rerun-current",
    }
    row_b = dict(row_a, task=task_b, answer_sha256="b" * 64)
    replay = {task_a: row_a, task_b: row_b}
    bindings = {
        task_a: {"object_path": "x", "object_sha256": "c" * 64},
        task_b: {"object_path": "y", "object_sha256": "d" * 64},
    }
    expected = {
        task_a: {
            "expected_statement_sha256": "e" * 64,
            "statement_source": "spec",
            "derivation": "cmd",
        },
        task_b: {
            "expected_statement_sha256": "f" * 64,
            "statement_source": "spec",
            "derivation": "cmd",
        },
    }
    ledger = "1" * 64
    comps_a, reasons_a = evidence_components(
        task_a,
        bindings,
        "yes",
        expected,
        "yes",
        {"answer_sha256": "a" * 64},
        "yes",
        replay,
        "yes",
        ledger,
        target,
    )
    comps_b, _ = evidence_components(
        task_b,
        bindings,
        "yes",
        expected,
        "yes",
        {"answer_sha256": "b" * 64},
        "yes",
        replay,
        "yes",
        ledger,
        target,
    )
    check("target manifest component is carried", comps_a["target_manifest"] == target)
    check("ledger component is carried", comps_a["ledger"] == ledger)
    check(
        "observation is the row's structured verdict digest",
        comps_a["observation_sha256"]
        == current_evidence.observation_identity(row_a),
    )
    check(
        "observation differs across tasks",
        comps_a["observation_sha256"] != comps_b["observation_sha256"],
    )
    check(
        "observation differs from the ledger",
        comps_a["observation_sha256"] != ledger
        and comps_b["observation_sha256"] != ledger,
    )
    check(
        "transcript is unavailable without a capture",
        comps_a["transcript_sha256"] is None
        and reasons_a["transcript_sha256"].startswith("transcript-unavailable"),
    )
    check(
        "engine is unavailable without an adjudication-time record",
        comps_a["engine"] is None
        and reasons_a["engine"] == "not-recorded-at-adjudication",
    )
    check(
        "kernel is unavailable without an adjudication-time record",
        comps_a["kernel"] is None
        and reasons_a["kernel"] == "not-recorded-at-adjudication",
    )
    check("engine is not silently bound to the current freeze", comps_a["engine"] != engine)
    check("kernel is not silently bound to the current freeze", comps_a["kernel"] != kernel)
    key_a, reason_a = compute_evidence_key(comps_a, reasons_a)
    check("key is unavailable when engine/kernel are unbound", key_a == "unknown")
    check(
        "key reason names the unbound components",
        "engine" in reason_a and "kernel" in reason_a,
    )

    # A row that does record adjudication-time digests binds them.
    bound_row = dict(row_a, engine_sha256="2" * 64, kernel_environment_sha256="3" * 64)
    comps_bound, reasons_bound = evidence_components(
        task_a,
        bindings,
        "yes",
        expected,
        "yes",
        {"answer_sha256": "a" * 64},
        "yes",
        {task_a: bound_row},
        "yes",
        ledger,
        target,
    )
    check(
        "a recorded engine digest binds the engine component",
        comps_bound["engine"] == "2" * 64 and reasons_bound["engine"] == "",
    )
    check(
        "a recorded kernel digest binds the kernel component",
        comps_bound["kernel"] == "3" * 64 and reasons_bound["kernel"] == "",
    )

    # (e) dependency-addressed identity graph (T11.59.3.4).  K_proof excludes the
    # ledger and the transcript; K_observation adds the observation, transcript
    # and verdict; K_collection is a Merkle root over observation keys.
    proof_key, proof_reason = compute_evidence_key(comps_bound, reasons_bound)
    check("K_proof is available when every proof component is bound", is_hex64(proof_key))
    different_ledger, _ = evidence_components(
        task_a,
        bindings,
        "yes",
        expected,
        "yes",
        {"answer_sha256": "a" * 64},
        "yes",
        {task_a: bound_row},
        "yes",
        "9" * 64,
        target,
    )
    different_ledger["proof_key"] = proof_key
    check(
        "K_proof does not depend on the ledger digest",
        compute_evidence_key(different_ledger, reasons_bound)[0] == proof_key,
    )

    transcript_row = dict(bound_row, transcript_sha256="4" * 64)
    comps_transcript, reasons_transcript = evidence_components(
        task_a,
        bindings,
        "yes",
        expected,
        "yes",
        {"answer_sha256": "a" * 64},
        "yes",
        {task_a: transcript_row},
        "yes",
        ledger,
        target,
    )
    comps_transcript["proof_key"] = proof_key
    check(
        "K_proof does not depend on the transcript",
        compute_evidence_key(comps_transcript, reasons_transcript)[0] == proof_key,
    )
    check(
        "a recorded transcript binds the transcript component",
        comps_transcript["transcript_sha256"] == "4" * 64
        and reasons_transcript["transcript_sha256"] == "",
    )
    observation_key, observation_reason = compute_observation_key(
        comps_transcript, reasons_transcript
    )
    check("K_observation is available with a transcript", is_hex64(observation_key))
    check("K_observation is unavailable without a transcript",
          compute_observation_key(comps_bound, reasons_bound)[0] == "unknown")

    other = {
        "artifact": "7" * 64,
        "statement": "7" * 64,
        "certificate": "7" * 64,
        "semantics": "7" * 64,
        "dependencies": "7" * 64,
        "target_manifest": "7" * 64,
        "engine": "7" * 64,
        "kernel": "7" * 64,
    }
    other_proof, _ = compute_evidence_key(other)
    other_observation, _ = compute_observation_key(
        {
            "proof_key": other_proof,
            "observation_sha256": "8" * 64,
            "transcript_sha256": "8" * 64,
            "verdict": "8" * 64,
        }
    )
    root_one, _ = merkle_root([observation_key])
    root_two, _ = merkle_root([observation_key, other_observation])
    check(
        "appending an unrelated observation leaves K_proof unchanged",
        compute_evidence_key(comps_transcript, reasons_transcript)[0] == proof_key,
    )
    check("appending an unrelated observation changes only K_collection", root_one != root_two)

    # (f) admission is consistency, never a bare hash (T11.59.3.1).
    only_key = "a" * 64
    admitted_keys, refusals = admission_result(
        [{"task": "t", "evidence_key": only_key}]
    )
    check(
        "a key without components is refused",
        admitted_keys == [] and refusals and refusals[0][1] == "key-without-components",
    )
    full_components = {name: "b" * 64 for name in PROOF_KEY_COMPONENTS}
    matching_key, _ = compute_evidence_key(full_components)
    admitted_keys, refusals = admission_result(
        [{"task": "t", "evidence_key": matching_key, **full_components}]
    )
    check(
        "matching components are admitted",
        admitted_keys == ["t"] and refusals == [],
    )
    admitted_keys, refusals = admission_result(
        [{"task": "t", "evidence_key": "c" * 64, **full_components}]
    )
    check(
        "a supplied key that disagrees with its components is refused",
        admitted_keys == []
        and refusals
        and refusals[0][1].startswith("key-components-mismatch"),
    )

    # (g) authenticity is a separate output from consistency.
    with tempfile.TemporaryDirectory() as tmp:
        object_path = os.path.join(tmp, "object.o")
        with open(object_path, "wb") as handle:
            handle.write(b"compiled-object")
        object_sha = file_sha256(object_path)
        good = authenticity_result(
            "t", {"task": "t", "artifact_path": object_path, "artifact_sha256": object_sha}
        )
        check(
            "matching artifact bytes authenticate",
            good["components"]["artifact"][0] == "yes",
        )
        bad = authenticity_result(
            "t", {"task": "t", "artifact_path": object_path, "artifact_sha256": "0" * 64}
        )
        check(
            "mismatched artifact bytes do not authenticate",
            bad["components"]["artifact"][0] == "no",
        )
        unknown = authenticity_result(
            "t", {"task": "t", "artifact_path": os.path.join(tmp, "absent")}
        )
        check(
            "unavailable bytes are unknown, never yes",
            unknown["components"]["artifact"][0] == "unknown",
        )

    # (f) missing/malformed still fail closed.
    with tempfile.TemporaryDirectory() as tmp:
        good_path = os.path.join(tmp, "frozen.json")
        with open(good_path, "w", encoding="utf-8") as handle:
            json.dump(frozen, handle)
        check(
            "kernel loader returns the kernel identity, not the target manifest",
            load_kernel_manifest(good_path) == kernel and load_kernel_manifest(good_path) != target,
        )
        bad_path = os.path.join(tmp, "bad.json")
        with open(bad_path, "w", encoding="utf-8") as handle:
            handle.write('{"schema": "sealed-engine-freeze/v1"}')
        try:
            load_frozen_identities(bad_path)
            refused = False
        except ValueError:
            refused = True
    check("loader refuses a descriptor with no identities", refused)

    missing_engine = {
        name: "a" * 64 for name in EVIDENCE_KEY_COMPONENTS if name != "engine"
    }
    check(
        "a missing component makes the key unavailable",
        compute_evidence_key(missing_engine)[0] == "unknown",
    )
    malformed_kernel = {
        name: ("XYZ" if name == "kernel" else "a" * 64)
        for name in EVIDENCE_KEY_COMPONENTS
    }
    check(
        "a malformed component makes the key unavailable",
        compute_evidence_key(malformed_kernel)[0] == "unknown",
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
    opts = parse_args(argv)

    if opts["self_test"]:
        return self_test()
    if opts["check_admission"] is not None:
        return check_admission(opts["check_admission"])
    if opts["check_emission"] is not None:
        return check_emission(opts["check_emission"])
    if opts["check_withholding"] is not None:
        return check_withholding(opts["check_withholding"])
    if opts["verify_authenticity"] is not None:
        return check_authenticity(opts["verify_authenticity"])
    if opts["admit_observation"] is not None:
        return check_bound_observation(opts["admit_observation"])

    with open(COVERAGE, "r", encoding="utf-8", newline="") as handle:
        reader = csv.DictReader(handle)
        header = set(reader.fieldnames or [])
        required = {"task", "status", "arch"}
        if not required.issubset(header):
            print(
                "refusing: coverage schema missing "
                + ", ".join(sorted(required - header)),
                file=sys.stderr,
            )
            return 2
        coverage = list(reader)

    accepted = [row for row in coverage if row["status"] == "official_accepted"]
    accepted.sort(key=lambda row: row["task"])
    if not accepted:
        print("refusing: no official_accepted rows", file=sys.stderr)
        return 2

    # Fail closed on the freeze identities before anything is read or written.
    # A verdict that cannot be tied to distinct target-manifest, engine and
    # kernel identities must not be produced.  The descriptor inventory is also
    # re-hashed (authenticity) and reported separately from the derived
    # identities (consistency).
    try:
        frozen_doc = load_frozen_document(opts["frozen"])
        if current_evidence is None:
            raise ValueError("tools/current_evidence.py is unavailable")
        identities = current_evidence.frozen_identities_from_doc(
            frozen_doc, root=ROOT, verify_bytes=True, refuse_mismatch=False
        )
        freeze_authenticity, _freeze_reason = current_evidence.frozen_authenticity(
            frozen_doc, ROOT
        )
        freeze_artifacts = current_evidence.frozen_artifact_results(frozen_doc, ROOT)
    except ValueError as exc:
        print(f"refusing: {exc}", file=sys.stderr)
        return 2
    except Exception as exc:  # current_evidence.ResolveError, kept explicit below
        if current_evidence is not None and isinstance(exc, current_evidence.ResolveError):
            print(f"refusing: {exc}", file=sys.stderr)
            return 2
        raise

    audit_doc = load_json(opts["audit"])
    audit = {entry["task"]: entry for entry in audit_doc["tasks"]}
    replay_base, replay_digest = load_json_with_digest(REPLAY)
    if not opts["require_resolver"]:
        # Physical separation: historical analysis cannot overwrite the
        # production evidence files.
        if os.path.abspath(opts["out"]) == os.path.abspath(OUT) or os.path.abspath(
            opts["evidence_keys_out"]
        ) == os.path.abspath(EVIDENCE_KEYS):
            print(
                "refusing: historical mode cannot write the production evidence files; "
                "pass explicit --out and --evidence-keys-out",
                file=sys.stderr,
            )
            return 2
        replay = {row["task"]: row for row in replay_base["rows"]}
    else:
        if current_evidence is None:
            print("refusing: tools/current_evidence.py is unavailable", file=sys.stderr)
            return 2
        recorded_replay = (audit_doc.get("replay_sha256") or "").strip().lower()
        current_replay = replay_digest
        if not recorded_replay:
            print(
                "refusing: the audit records no replay_sha256; regenerate it with "
                "tools/current_evidence.py --out",
                file=sys.stderr,
            )
            return 2
        if recorded_replay != current_replay:
            print(
                f"refusing: audit replay_sha256={recorded_replay} is stale "
                f"(current {current_replay})",
                file=sys.stderr,
            )
            return 2
        # Each freeze identity is fresh only if the audit names the one this run
        # derived.  The engine check binds `engine_sha256`, never the target
        # manifest; the kernel and target-manifest checks bind their own fields.
        for label, matcher, expected in (
            ("engine", current_evidence.audit_engine_matches, identities["engine_sha256"]),
            (
                "kernel",
                current_evidence.audit_kernel_matches,
                identities["kernel_environment_sha256"],
            ),
            (
                "target manifest",
                current_evidence.audit_target_manifest_matches,
                identities["target_manifest_sha256"],
            ),
        ):
            fresh, reason = matcher(audit_doc, expected)
            if not fresh:
                print(f"refusing: {label} binding is not fresh: {reason}", file=sys.stderr)
                return 2
        resolved, _resolved_events, rejections = current_evidence.resolve(replay_base)
        if rejections:
            print(
                "refusing: current-evidence resolver rejected "
                + ", ".join(rejections[:5]),
                file=sys.stderr,
            )
            return 2
        replay = resolved
        for task in (row["task"] for row in accepted):
            want = (audit.get(task) or {}).get("answer_sha256")
            got = (resolved.get(task) or {}).get("answer_sha256")
            if want is None or got is None or want != got:
                print(
                    f"refusing: audit identity for {task} does not match the resolver "
                    f"(audit={want}, resolver={got})",
                    file=sys.stderr,
                )
                return 2
    events = load_json(EVENTS).get("events", [])
    artifact_bindings = load_csv_map(opts["artifacts"])
    emission = load_csv_map(CURRENT_EMISSION)
    expected = load_csv_map(EXPECTED_STATEMENTS)
    protocol = load_json(WITHHOLDING_PROTOCOL) if os.path.exists(WITHHOLDING_PROTOCOL) else {}

    event_tasks = {event["task"] for event in events}
    accepted_tasks = [row["task"] for row in accepted]
    if len(set(accepted_tasks)) != len(accepted_tasks):
        print("refusing: duplicate accepted task", file=sys.stderr)
        return 1
    if event_tasks & set(accepted_tasks):
        print(
            "refusing: a superseded task is also marked accepted",
            file=sys.stderr,
        )
        return 1

    ok = official_ok_rows()
    emitters = emitter_cache_for(set(accepted_tasks))

    bound_observations, bound_unavailable = load_bound_observations(
        opts["bound_observations"]
    )
    bound_used = 0
    out_rows = []
    key_records = []
    key_observations = []
    counts = {name: {"yes": 0, "no": 0, "unknown": 0} for name in DIMENSIONS}
    key_counts = {"available": 0, "unavailable": 0}
    emitted_rows = set()
    for row in accepted:
        task = row["task"]
        if task in emission:
            emitted_rows.add(task)

        historically = "yes" if task in ok else "no"
        hist_reason = "" if historically == "yes" else "no-OK-row-in-frozen-verdict-receipts"

        reproducible, repro_reason = current_emission_dimension(
            task, audit.get(task), emission, emitters
        )
        dependency, dep_reason = dependency_dimension(task, replay)
        artifact, artifact_reason = artifact_binding(task, artifact_bindings)
        independent, indep_reason = independence_dimension(task, row, protocol)
        statement, statement_reason = statement_dimension(task, expected)

        revoked_bool = task in event_tasks
        revoked = "yes" if revoked_bool else "no"
        revoked_reason = "named-in-supersession-events" if revoked_bool else ""

        # valid_proof: the row is official_accepted AND a dependency-closed
        # replay row for it has status PASS.
        replay_row = replay.get(task)
        proof_ok = (
            row["status"] == "official_accepted"
            and replay_row is not None
            and replay_row.get("status") == "PASS"
        )
        valid_proof = "yes" if proof_ok else "no"
        if proof_ok:
            proof_reason = ""
        elif row["status"] != "official_accepted":
            proof_reason = "not-official_accepted"
        elif replay_row is None:
            proof_reason = "no-dependency-closed-replay-row"
        else:
            proof_reason = f"replay-status={replay_row.get('status')!r}"

        # The reviewer's conjunction, three-valued.
        conjuncts = [
            ("valid_proof", valid_proof),
            ("artifact_bound", artifact),
            ("statement_bound", statement),
            ("dependencies_valid", dependency),
            ("not_revoked", "no" if revoked_bool else "yes"),
        ]
        admissible = and3(conjuncts)
        admissible_reason = ""
        if admissible != "yes":
            admissible_reason = ";".join(
                f"{name}={value}" for name, value in conjuncts if value != "yes"
            )

        components, component_reasons = evidence_components(
            task,
            artifact_bindings,
            artifact,
            expected,
            statement,
            audit.get(task),
            reproducible,
            replay,
            dependency,
            replay_digest,
            identities["target_manifest_sha256"],
            root=ROOT,
        )
        # T11.59.3.5: a contemporaneously bound observation supplies the freeze
        # and capture-layer components the historical row cannot.  The six
        # shared components must agree first; a disagreement leaves the record
        # unused rather than mixing two evidence sets.
        bound = bound_observations.get(task)
        if bound is not None:
            shared = (
                "artifact",
                "statement",
                "certificate",
                "semantics",
                "dependencies",
                "target_manifest",
            )
            mismatch = [
                name
                for name in shared
                if bound["components"].get(name) != components.get(name)
            ]
            if mismatch:
                bound_unavailable.append(
                    (task, "components-disagree:" + ",".join(mismatch))
                )
            else:
                for name in ("engine", "kernel"):
                    components[name] = bound["components"].get(name)
                    component_reasons[name] = ""
                for name in ("observation_sha256", "transcript_sha256", "verdict"):
                    components[name] = bound["components"].get(name)
                    component_reasons[name] = ""
                bound_used += 1
        proof_key, key_reason = compute_evidence_key(components, component_reasons)
        components["proof_key"] = proof_key if is_hex64(proof_key) else None
        observation_key, observation_key_reason = compute_observation_key(
            components, component_reasons
        )
        key_observations.append(
            {
                "task": task,
                "evidence_key": proof_key,
                **{
                    name: components.get(name)
                    for name in PROOF_KEY_COMPONENTS
                },
            }
        )

        values = {
            "historically_accepted": historically,
            "valid_proof": valid_proof,
            "currently_reproducible": reproducible,
            "dependency_closed": dependency,
            "artifact_bound": artifact,
            "independently_constructed": independent,
            "statement_bound": statement,
            "revoked": revoked,
            "currently_admissible": admissible,
        }
        reasons = {
            "historically_accepted": hist_reason,
            "valid_proof": proof_reason,
            "currently_reproducible": repro_reason,
            "dependency_closed": dep_reason,
            "artifact_bound": artifact_reason,
            "independently_constructed": indep_reason,
            "statement_bound": statement_reason,
            "revoked": revoked_reason,
            "currently_admissible": admissible_reason,
        }
        for name in DIMENSIONS:
            if values[name] not in counts[name]:
                print(f"refusing: {task} {name}={values[name]!r}", file=sys.stderr)
                return 1
            counts[name][values[name]] += 1
        out_rows.append(
            [task, proof_key, key_reason]
            + [values[name] for name in DIMENSIONS]
            + [reasons[name] for name in DIMENSIONS]
        )
        key_counts["available" if is_hex64(proof_key) else "unavailable"] += 1
        key_records.append(
            {
                "task": task,
                "components": components,
                "proof_key": proof_key,
                "proof_reason": key_reason,
                "observation_key": observation_key,
                "observation_key_reason": observation_key_reason,
            }
        )

    ordered = sorted(key_records, key=lambda record: record["task"])
    collection_key, collection_reason = merkle_root(
        [record["observation_key"] for record in ordered]
    )
    key_rows = []
    for record in ordered:
        components = record["components"]
        key_rows.append(
            [record["task"]]
            + [(components.get(name) or "unknown") for name in CENSUS_COMPONENTS]
            + [
                record["proof_key"],
                record["observation_key"],
                collection_key,
                record["proof_key"],
                record["proof_reason"],
                record["observation_key_reason"],
            ]
        )
    observation_available = sum(
        1 for record in ordered if is_hex64(record["observation_key"])
    )

    header = (
        ["task", "evidence_key", "evidence_key_reason"]
        + DIMENSIONS
        + [f"{name}_reason" for name in DIMENSIONS]
    )
    with open(opts["out"], "w", encoding="utf-8", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(header)
        writer.writerows(out_rows)

    key_header = (
        ["task"]
        + CENSUS_COMPONENTS
        + [
            "proof_key",
            "observation_key",
            "collection_key",
            "evidence_key",
            "evidence_key_reason",
            "observation_key_reason",
        ]
    )
    with open(opts["evidence_keys_out"], "w", encoding="utf-8", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(key_header)
        writer.writerows(key_rows)

    admitted, refusals = admission_result(key_observations)

    # Binding census, derived from the rows actually written.  `executable` is
    # the `artifact` component (the compiled object the proof is about).
    binding_counts = {name: 0 for name in CENSUS_COMPONENTS}
    for key_row in key_rows:
        for index, name in enumerate(CENSUS_COMPONENTS):
            if is_hex64(key_row[1 + index]):
                binding_counts[name] += 1
    total = len(key_rows)
    census = [
        (label, binding_counts[component])
        for label, component in (
            ("statement", "statement"),
            ("executable", "artifact"),
            ("certificate", "certificate"),
            ("semantics", "semantics"),
            ("dependencies", "dependencies"),
            ("target_manifest", "target_manifest"),
            ("engine", "engine"),
            ("kernel", "kernel"),
            ("ledger", "ledger"),
            ("observation", "observation_sha256"),
            ("transcript", "transcript_sha256"),
        )
    ]

    print(f"wrote {opts['out']}")
    print(f"wrote {opts['evidence_keys_out']}")
    print(f"rows {len(out_rows)}")
    print(f"current_emission_rows {len(emitted_rows)}")
    for name in DIMENSIONS:
        c = counts[name]
        print(f"{name}: yes={c['yes']} no={c['no']} unknown={c['unknown']}")
    print(f"evidence_key: available={key_counts['available']} unavailable={key_counts['unavailable']}")
    print(
        f"proof_key: available={key_counts['available']} "
        f"unavailable={key_counts['unavailable']}"
    )
    print(
        f"observation_key: available={observation_available} "
        f"unavailable={len(ordered) - observation_available}"
    )
    print(f"collection_key: {collection_key} reason={collection_reason or '-'}")
    print(f"evidence_key_admitted {len(admitted)} refused {len(refusals)}")
    print(
        f"bound_observations: used={bound_used} "
        f"unavailable={len(bound_unavailable)}"
    )
    for task, reason in bound_unavailable[:20]:
        print(f"  bound-observation unavailable {task}: {reason}", file=sys.stderr)
    print(f"freeze_authenticity: {freeze_authenticity}")
    for kind, artifact, status, reason in freeze_artifacts:
        if status != "yes":
            print(f"  freeze {kind} {artifact}: {status} {reason}", file=sys.stderr)
    print(
        "bindings: "
        + " ".join(f"{label}={count}/{total}" for label, count in census)
    )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
