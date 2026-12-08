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

Evidence key (T11.16.3 + T11.57.1.3).  A row also carries a computed
`evidence_key`: the SHA-256 of a canonical encoding of seven typed components,
in the fixed order

    artifact      the compiled-object SHA-256 (only when artifact_bound == yes)
    statement     the expected/current statement SHA-256 (only when
                  statement_bound == yes)
    certificate   the audited emitted-certificate SHA-256 (only when
                  currently_reproducible == yes)
    semantics     the ISA model digest, `.bench/s2n-bignum/<arch>/proofs/base.ml`
                  (the file whose digest is recorded in
                  `research/receipts/ix76-disassembler-and-identity.md`)
    dependencies  the canonical dependency-closure digest (only when
                  dependency_closed == yes)
    transcript    the SHA-256 of the replay-ledger bytes actually parsed (the
                  same digest the audit records as `replay_sha256`)
    kernel        the frozen engine descriptor's `manifest_sha256`
                  (`research/sealed/frozen.json`, or `--frozen PATH`)

The last two are global: identical for every row, but they bind the verdict to
the exact kernel environment and replay transcript, so a verdict that cannot be
tied to them is refused rather than assumed.

Any `unknown` component makes the key unavailable.  Admission requires an
available key that is identical across every observation of one task; a shared
task name is never sufficient.  The components and keys are also written to
`research/axis-a/evidence-keys.csv`.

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

`--out` writes the table elsewhere (used for the control runs).
`--audit` points the current-emission and certificate cross-check at a
current-identity audit other than the historical XCII.22 document (used by
XCII.329); the default is unchanged.  `--require-resolver` refuses (rc=2,
nothing written) unless every accepted task's `--audit` identity equals the
`tools/current_evidence.py` fold, so a stale intermediate audit cannot be
consumed.
`--artifact-bindings` points the binding check at an alternate CSV (used by the
corruption control); it never mutates the committed table.
`--frozen` points the kernel binding at an alternate frozen engine descriptor
(default `research/sealed/frozen.json`); a missing or malformed descriptor, or a
`manifest_sha256` that is not a 64-hex digest, is a refusal (rc=2, nothing
written).
`--check-admission` reads a table of observations and exits non-zero when any
task's observations do not share one available evidence key (or carry only a
name).  `--check-emission` reads a current-emission table and exits non-zero
when any row is not currently reproducible against the built emitter.
`--check-withholding` validates a withholding protocol document (the committed
one, or a synthetic fixture): every record must satisfy the hardened schema and
its receipt digest is recomputed from the receipt file.

Writes: research/axis-a/evidence-dimensions.csv (or `--out`) and
        research/axis-a/evidence-keys.csv (or `--evidence-keys-out`).
"""

from __future__ import annotations

import csv
import hashlib
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
try:
    import current_evidence
except Exception:  # pragma: no cover - the resolver is committed beside this file
    current_evidence = None

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

COVERAGE = os.path.join(ROOT, "research", "axis-a", "coverage.csv")
AUDIT = os.path.join(ROOT, "research", "receipts", "xcii22-provenance-audit.json")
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
# The frozen engine descriptor pins the kernel environment a verdict is about.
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
    "transcript",
    "kernel",
]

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


def load_kernel_manifest(path: str) -> str:
    """Return the frozen engine descriptor's `manifest_sha256` (fail closed).

    The kernel environment a verdict is about is identified by the frozen
    descriptor's `manifest_sha256`.  A missing/unreadable/malformed descriptor,
    an absent `manifest_sha256`, or a value that is not a 64-hex digest is a
    refusal: a verdict that cannot be tied to an exact kernel environment must
    not be produced.
    """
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
    manifest = doc.get("manifest_sha256")
    if manifest is None:
        raise ValueError(f"frozen descriptor {path} has no manifest_sha256")
    if not isinstance(manifest, str) or not is_hex64(manifest):
        raise ValueError(
            f"frozen descriptor {path} manifest_sha256 is not a 64-hex digest: {manifest!r}"
        )
    return manifest.strip().lower()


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

KEY_MATERIAL_PREFIX = "evidence-key/v1\n"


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
    transcript: str,
    kernel: str,
):
    """Return (components dict, reasons dict) for one task.

    Each component is a 64-hex digest or `None` (unavailable).  A component is
    only populated from the same evidence that made its dimension `yes`, so a
    key never mixes `unknown` evidence into a hash.  `transcript` (the digest of
    the replay ledger bytes actually parsed) and `kernel` (the frozen engine
    descriptor's `manifest_sha256`) are global bindings, identical for every row.
    """
    components: dict[str, str | None] = {}
    reasons: dict[str, str] = {}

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
        row = replay.get(task, {})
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

    if is_hex64(transcript or ""):
        components["transcript"] = transcript.strip().lower()
        reasons["transcript"] = ""
    else:
        components["transcript"] = None
        reasons["transcript"] = "transcript-digest-malformed"

    if is_hex64(kernel or ""):
        components["kernel"] = kernel.strip().lower()
        reasons["kernel"] = ""
    else:
        components["kernel"] = None
        reasons["kernel"] = "kernel-manifest-malformed"

    return components, reasons


def compute_evidence_key(components: dict[str, str | None]):
    """SHA-256 over the seven typed components, or `unknown` if any is absent."""
    missing = [
        name
        for name in EVIDENCE_KEY_COMPONENTS
        if not is_hex64(components.get(name) or "")
    ]
    if missing:
        return "unknown", "unavailable-components:" + ",".join(missing)
    material = KEY_MATERIAL_PREFIX + "".join(
        f"{name}={components[name]}\n" for name in EVIDENCE_KEY_COMPONENTS
    )
    return text_sha256(material), ""


def admission_result(rows: list[dict[str, str]]):
    """Admit a task only when every observation shares one available key.

    `rows` are dicts with `task` and `evidence_key` (and optionally the
    components, from which the key is computed if `evidence_key` is absent).
    A task is admitted only if:
      * every observation has an available (64-hex) key, and
      * those keys are identical.
    A shared task name with an unavailable key is a name-only match and is
    refused; two observations with different keys are refused.

    A checker table declares its own binding schema by its columns.  When no
    `evidence_key` is supplied, the key is computed over exactly the canonical
    components the row carries, so a legacy 5-component observation table stays
    a meaningful observation table.  The production path always supplies an
    explicit seven-component `evidence_key`, so this fallback never narrows a
    production key.
    """
    by_task: dict[str, list[str | None]] = {}
    for row in rows:
        task = row.get("task", "")
        key = (row.get("evidence_key") or "").strip().lower()
        if not is_hex64(key):
            names = [name for name in EVIDENCE_KEY_COMPONENTS if name in row]
            values = [row.get(name) for name in names]
            if names and all(is_hex64(value) for value in values):
                material = KEY_MATERIAL_PREFIX + "".join(
                    f"{name}={values[i].strip().lower()}\n"
                    for i, name in enumerate(names)
                )
                key = text_sha256(material)
            else:
                key = "unknown"
        by_task.setdefault(task, []).append(key if is_hex64(key) else None)

    admitted: list[str] = []
    refusals: list[tuple[str, str]] = []
    for task in sorted(by_task):
        keys = by_task[task]
        if any(key is None for key in keys):
            refusals.append((task, "name-only-match:evidence-key-unavailable"))
            continue
        unique = sorted(set(keys))
        if len(unique) != 1:
            refusals.append(
                (task, "conflicting-evidence-keys:" + ",".join(unique))
            )
            continue
        admitted.append(task)
    return admitted, refusals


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


def main(argv: list[str]) -> int:
    opts = parse_args(argv)

    if opts["check_admission"] is not None:
        return check_admission(opts["check_admission"])
    if opts["check_emission"] is not None:
        return check_emission(opts["check_emission"])
    if opts["check_withholding"] is not None:
        return check_withholding(opts["check_withholding"])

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

    # Fail closed on the kernel environment before anything is read or written.
    # A verdict that cannot be tied to the exact frozen engine manifest must not
    # be produced.
    try:
        kernel_manifest = load_kernel_manifest(opts["frozen"])
    except ValueError as exc:
        print(f"refusing: {exc}", file=sys.stderr)
        return 2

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
        # The kernel binding is fresh only if the audit names the frozen engine
        # manifest that this run is reading.
        engine_ok, engine_reason = current_evidence.audit_engine_matches(
            audit_doc, kernel_manifest
        )
        if not engine_ok:
            print(f"refusing: {engine_reason}", file=sys.stderr)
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

    out_rows = []
    key_rows = []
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
            kernel_manifest,
        )
        evidence_key, key_reason = compute_evidence_key(components)
        key_observations.append({"task": task, "evidence_key": evidence_key})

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
            [task, evidence_key, key_reason]
            + [values[name] for name in DIMENSIONS]
            + [reasons[name] for name in DIMENSIONS]
        )
        key_counts["available" if is_hex64(evidence_key) else "unavailable"] += 1
        key_rows.append(
            [task]
            + [(components[name] or "unknown") for name in EVIDENCE_KEY_COMPONENTS]
            + [evidence_key, key_reason]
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
        + EVIDENCE_KEY_COMPONENTS
        + ["evidence_key", "evidence_key_reason"]
    )
    with open(opts["evidence_keys_out"], "w", encoding="utf-8", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(key_header)
        writer.writerows(key_rows)

    admitted, refusals = admission_result(key_observations)

    # Binding census, derived from the rows actually written.  `executable` is
    # the `artifact` component (the compiled object the proof is about).
    binding_counts = {name: 0 for name in EVIDENCE_KEY_COMPONENTS}
    for key_row in key_rows:
        for index, name in enumerate(EVIDENCE_KEY_COMPONENTS):
            if is_hex64(key_row[1 + index]):
                binding_counts[name] += 1
    total = len(key_rows)
    census = [
        (label, binding_counts[component])
        for label, component in (
            ("statement", "statement"),
            ("executable", "artifact"),
            ("certificate", "certificate"),
            ("kernel", "kernel"),
            ("transcript", "transcript"),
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
    print(f"evidence_key_admitted {len(admitted)} refused {len(refusals)}")
    print(
        "bindings: "
        + " ".join(f"{label}={count}/{total}" for label, count in census)
    )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
