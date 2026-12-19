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
* current reproducibility is **source-bound**: the census records the SHA-256
  of the emitter *source tree* (`Cargo.toml`, `Cargo.lock`, every `src/**/*.rs`),
  so a rebuild with unchanged source does not erase recorded evidence and a
  source edit is an explicit `stale-emitter-source`;
* the two emission paths (`standard` vs `inlined_answer`) are recorded per row.

    historically_accepted    an official `OK` verdict exists in a frozen
                             official-eval CSV (the same receipts the ledger
                             guard scans).
    currently_reproducible   the accepted answer identity was *emitted in the
                             current run* and the emitted SHA-256 equals the
                             audit's `answer_sha256` **and** the recorded
                             emitter **source identity** equals the current
                             source tree.  The evidence is
                             `research/axis-a/current-emission.csv`, written
                             from `.bench/xcii39/nonregress.py` (standard path)
                             plus the `tests/xcii30_identity.rs` live path (the
                             four p25519 rows whose audited artefact is
                             `inlined_answer`, XCII.87).  The source identity is
                             a SHA-256 over the canonical sorted
                             `(path, sha256)` list for `Cargo.toml`, `Cargo.lock`
                             and every `src/**/*.rs` file: it records *the code
                             that produced the bytes*, not a compiler
                             byte-reproducibility claim.  A rebuild with
                             unchanged source keeps it, so a debug binary digest
                             change cannot invalidate historical evidence; a
                             source edit makes the cell `unknown` with
                             `stale-emitter-source`, never `yes`.  Rows that
                             predate the column keep the historical
                             binary-digest binding (`stale-emitter-digest`) and
                             are not silently reinterpreted.  A missing row is
                             `unknown` unless a validated construction record
                             (`research/axis-a/construction-records/`) records
                             `emitter_reproduces = false` against receipted
                             evidence: that is a known negative, so the cell is
                             `no`.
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
                             `construction = transplanted:*` row is `no`.  A
                             validated construction record (T11.68.8) records
                             *how* the answer was built: `method = hand-guided`
                             (or `templated`/`emitter`/`transplanted`) is `no`, and a record
                             that claims independence still needs the verified
                             withholding record, so a record never promotes the
                             cell by itself.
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
                             `no`.  For a row carrying a construction record the
                             conjunction also requires a recomputed bound
                             observation binding that record
                             (`construction_record_bound`); the record is
                             additive evidence and is never asserted without
                             the observation path.

Evidence key (T11.16.3 + T11.57.1.3 + T11.58 + T11.59.3 + T11.60.1).  A row
carries a layered identity graph, not one globally coupled digest:

    K_proof        = H(artifact, statement, certificate, semantics,
                       dependencies, target_manifest, kernel)
    K_construction = H(engine, configuration)
    K_observation  = H(K_proof, K_construction, observation_sha256,
                       transcript_sha256, verdict)
    K_collection   = H(domain, n, MerkleRoot(K_observation_1 .. K_observation_n))

`K_proof` binds only what makes the proof valid: the compiled-object SHA-256 (only
when artifact_bound == yes), the expected/current statement SHA-256 (only when
statement_bound == yes), the audited emitted-certificate SHA-256 (evidenced by the
recorded emission census, independent of the live emitter's current digest), the
ISA model digest, the canonical dependency-closure digest, the frozen target
manifest digest, and the **kernel** identity recorded at adjudication time.  The
**engine** is no longer a `K_proof` component: it is a property of the
construction, not of the theorem.  Identical
proof bytes adjudicated by two engine versions therefore share `K_proof` and
differ in `K_construction` (and so `K_observation`); a kernel change moves
`K_proof`.  `K_proof` never contains the replay-ledger digest or the transcript:
an unrelated append can change `K_collection` without moving any existing
`K_proof`.

The collection is an **ordered log** of observations in canonical task order
(duplicates preserved, order significant); it is not a set.  `K_collection` binds
the logarithm's length `n` together with the Merkle root, so the classic
odd-node duplication ambiguity cannot make `(A,B,C)` and `(A,B,C,C)` share an
identity even though both produce the same Merkle root.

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
not record the kernel/engine digest in force when it was adjudicated leaves those
components **unavailable**; the current freeze is never back-filled.  The
construction `configuration` component is the canonical digest of the recorded
construction recipe (arch, emission path, capture driver and exec constructor);
a historical row records none, so its `K_construction` is unavailable.

Admission has two explicit modes (T11.60.1.2):

    check_consistency   `--check-admission`.  Historical/partial schemas are
                        allowed; it proves only that the `K_proof` components a
                        table does carry recompute to one key per task.  A
                        partial identity is never a complete proof identity.
    admit_strict        `--admit-strict`.  Every mandatory component must be
                        present (`K_proof`, `K_construction` and both
                        `K_observation` inputs), the three keys recomputed from
                        them, and authenticity verified from the actual bytes.
                        A recorded transcript digest is not trusted merely
                        because it appears in JSON: the captured bytes must
                        hash to it.  A bound record must additionally carry an
                        `adjudication` event whose `CheckedVerdict` and
                        `answer_fed` digests name the certificate bytes; a
                        record whose transcript checked a different certificate
                        is refused even when every recorded hash was recomputed
                        (T11.61.2).  An empty table is refused (no
                        success-by-vacuity).

Key **consistency** is thus distinct from **authenticity**:
`--verify-authenticity` recomputes the artifact/statement/certificate digests
from the actual bytes where a path is available and reports `unknown` (never
`yes`) when the bytes are unavailable.  Validating every artifact listed in an
inventory is authentication of that inventory, not proof that the inventory is
complete; `--inventory-policy` declares the policy (`relative-to-recorded-
inventory`) and `--require-inventory-policy` refuses when it is undeclared.  The
components and keys are also written to `research/axis-a/evidence-keys.csv`.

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
                                         [--inventory-policy NAME]
                                         [--require-inventory-policy]
    python3 tools/evidence_dimensions.py --check-admission PATH
    python3 tools/evidence_dimensions.py --admit-strict PATH
    python3 tools/evidence_dimensions.py --check-emission PATH
    python3 tools/evidence_dimensions.py --check-withholding PATH
    python3 tools/evidence_dimensions.py --verify-authenticity PATH
    python3 tools/evidence_dimensions.py --admit-observation PATH
    python3 tools/evidence_dimensions.py --recompute-records DIR
    python3 tools/evidence_dimensions.py --bound-observations DIR
    python3 tools/evidence_dimensions.py --update-task TASK
                                            [--bound-observations DIR]
    python3 tools/evidence_dimensions.py --check-dimensions PATH
                                            [--authoritative-dimensions PATH]
    python3 tools/evidence_dimensions.py --check-construction-record PATH
    python3 tools/evidence_dimensions.py --check-bundle DIR MANIFEST
    python3 tools/evidence_dimensions.py --recompute-construction-record PATH
                                            --verdict FILE --answer FILE
                                            [--classification FILE]
                                            [--attach-evidence DIR MANIFEST]
                                            [--retire-evidence PATH
                                             --replacement PATH --reason TEXT]
                                            [--evidence-dimensions-out PATH]
                                            [--hand-choices-out PATH]
    python3 tools/evidence_dimensions.py --replay-events PATH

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
`--check-admission` is the **consistency** mode: it reads a table of
observations and exits non-zero when any task's observations do not share one
available `K_proof` key (or carry only a name, or supply a hash that does not
match its components).  Partial/historical schemas are allowed by design; the
result is not a proof identity.  `--admit-strict` is the **strict** mode: a CSV
table must supply every mandatory component and the byte sources for
transcript/artifact/certificate authenticity, and a directory of
`bound-observation/v1` records must re-hash every component from its bytes; an
empty table is refused.  A table of recorded digests with no bytes therefore
refuses in strict mode, while the captured records admit.
`--verify-authenticity` is the separate authenticity output: for a CSV table it
re-hashes the `artifact`, `statement` and `certificate` bytes wherever a path is
available and prints `yes`/`no`/`unknown` per task (unknown when the bytes are
unavailable); for a frozen JSON descriptor it re-hashes every recorded artifact.
`--admit-observation` reads one `bound-observation/v1` record (written by
`tools/re_adjudicate.py` after a real sealed capture), recomputes every
component from the bytes it names, re-derives the structured verdict and the
observation digest from the captured transcript, and admits the record only when
all seven `K_proof` components, both `K_construction` inputs and both
`K_observation` inputs are available and equal to the recorded values.  Since
T11.118.2 it also fails closed unless the bound answer is self-contained
against its public query and the committed allowlist (no unbound proof-local
identifiers).  `--admit-strict` enforces the same self-containment condition on
a strict CSV table's certificate and statement bytes.  It also
requires the record's `adjudication` block: the capture log is re-hashed and its
`CheckedVerdict.answer_sha256` and manifest `answer_fed` digest must equal the
certificate bytes' digest and the statement/object/task/adjudicator the record
names.  A tampered or stale record is refused; nothing is taken from a recorded
hash alone.
`--recompute-records DIR` re-derives every `bound-observation/v1` record in a
directory from its stored bytes and rewrites its `adjudication` block (built
from the record's committed capture log) and its `keys` block (`K_proof`,
`K_construction`, `K_observation`); the captured transcripts are never modified.
A record whose capture log does not bind its certificate is reported and left
untouched.  It is the controlled migration for a key-split or certificate-binding
change, not a re-capture.
`--bound-observations DIR` folds every recomputed `bound-observation/v1` record
into the production table.  The six shared components (artifact, statement,
certificate, semantics, dependencies, target manifest) must agree with the
historical row first; when they do, the record supplies the adjudication-time
kernel, engine, configuration, observation, transcript and verdict components,
and `K_proof` / `K_construction` / `K_observation` are recomputed from the
combined set.  A record that fails recomputation, or disagrees on a shared
component, is listed and left out; it never overrides the row.  Without this
option the table is the historical fold and kernel/engine/configuration remain
unrecorded.
`--check-emission` reads a current-emission table and exits non-zero
when any row is not currently reproducible against the recorded source
identity.  The current debug emitter binary digest and the current source
identity are printed as separate report lines; the binary digest is never
conflated with source reproducibility.
`--check-withholding` validates a withholding protocol document (the committed
one, or a synthetic fixture): every record must satisfy the hardened schema and
its receipt digest is recomputed from the receipt file.

T11.96.1 / T11.96.2.  `exposure` is a **required** field of a
`bound-observation/v1` record: one of `development-exposed`, `clean-object`,
`unknown`.  It travels with the observation so the evidence class is not kept
only in a separate decision file.  A record without it is refused
(`exposure:missing`); a value outside the set is refused (`exposure:invalid`).
The 256 benchmark observations predate the field and are grandfathered; the
requirement is enforced for the non-benchmark sealed-population observations
this contract was introduced for, and for every record the builder writes.
Only a `clean-object` target may carry the unqualified `sealed-capture-
adjudication` identity; a `development-exposed` target must say
`sealed-capture-adjudication/dev-exposed` and an `unknown` target
`sealed-capture-adjudication/unknown`.  A 'sealed' identity on any other
exposure class is refused.

T11.96.4.  A null `audit_identity_split.historical_audit_answer_sha256` or
`audit_identity_split.replay_answer_sha256` means **not applicable for this
record's class**: the sealed capture adjudicated an emitter-only answer, so the
historical-harness answer row does not exist for it.  It is not missing
evidence and is never back-filled with a fabricated digest.

T11.96.3 / T11.96.5.  `observation_denominator` reports the **current** state of
each task directory: a historical refusal beside a current observation is
superseded and is not counted as a current refusal, so the fold and
directory-wide strict admission agree on the refused count.  With the benchmark
population supplied it splits `benchmark A/256` from `extra B/N`; a bound
observation for a theorem that is not an `official_accepted` benchmark row is
reported in the extra population, never folded into the benchmark ratio.

T11.68.6.  Every generated cell is the output of a named policy.  The table
carries `construction_policy`, `admission_policy` and `reproducibility_policy`,
and a `policy_differences` column: for any dimension whose regenerated value
differs from the committed authoritative row (`--authoritative-dimensions`,
default `research/axis-a/evidence-dimensions.csv`), the difference is written as
JSON naming the dimension, the committed and regenerated values, the policy,
the committed row's own reason, the regenerated reason and whether it is a
negative-preservation violation.  Nothing is reclassified silently.
`--check-dimensions PATH` re-reads both tables and exits non-zero when a
committed `no` becomes `unknown`/`yes`, or a committed `yes` becomes `no`, and
the regenerated row records no such policy difference.  A `yes -> unknown`
transition is allowed (an unavailable input is honestly less certain).

T11.68.7.  Current revocation is derived by replaying an ordered lifecycle event
stream, `S_{k+1} = Apply(S_k, E_k)`, not by subtracting reinstatements from
supersessions.  `--replay-events PATH` validates a stream and prints each
task's final state; an illegal transition (for example a reinstatement of a task
that is not superseded) is refused.  The historical `events` and
`reinstatement_events` arrays are kept; a schema `/4` document carries the
ordered `lifecycle_events` stream, and an older document falls back to the
legacy subtraction only so it still loads.

T11.68.8.  A construction record (`research/axis-a/construction-records/`,
`--construction-records DIR`) is the authenticated description of *how* a
proof was built.  Every record is validated: the schema id, the bound task,
object, statement, certificate and conclusion, both candidate answers and the
one the record binds, the hand-chosen premises and terminal stitch facts, and
an evidence list whose files are re-hashed here.  A validated record with
`method = hand-guided` or `method = templated` derives
`independently_constructed = no` and keeps it there; `emitter_reproduces = false` derives `currently_reproducible = no` when
the emission census has no row; and a record on a row additionally requires a
recomputed bound observation for `currently_admissible`.  An optional
`agent_involvement` object is validated when present (string core fields,
non-empty historical/not-historical lists, optional `session`/`model` strings;
no invented identifiers).  The flag `--check-construction-record PATH`
validates one record and prints the two cells it selects.

T11.83.5 / T11.83.6.  `--check-bundle DIR MANIFEST` validates a tracked evidence
bundle from the filesystem alone, with no construction record.  Each required
artifact role (`answer.answer`, `object.o`, `statement.query.txt`,
`verdict.txt`, `sealed.transcript.xz`) must be present and bound to its
semantic anchor: the answer/object/statement file digests equal the manifest's
`digests` block, the `verdict.txt` `CheckedVerdict` line names those anchors, and
the decompressed `sealed.transcript.xz` equals `transcript.raw_sha256`.  A
missing role, a role whose digest differs from its anchor, a symlink resolving
outside the bundle, or a transcript mismatch is refused by name.

T11.72.7 / XCII.439.  `--recompute-construction-record PATH` rewrites a record
from evidence, never by hand.  A supplied `--verdict FILE` must carry a
`CheckedVerdict` whose `conclusion_sha256` equals the record's expected
conclusion and whose `answer_sha256` equals the sha256 of the supplied
`--answer FILE`; otherwise the tool refuses by name and leaves the record
byte-identical.  The per-item classification is read from `--classification`
(the XCII.438 §7.2 table or a JSON equivalent) or, when omitted, from an
existing `hand_choices.items` array or exactly one receipt in the record's
evidence that carries the table.  Each of the historical items is classified
`derived`, `no_longer_needed` or `still_hand_supplied`, and a `derived` item
must name an emitted lemma/fact that occurs in the answer text.  T11.77.1 /
XCII.442 adds `hand_choices.hand_authored_texts`: the emitter's hand-authored
sources, derived from the answer and the committed source (the
`PASS_CLOSE_TACTIC` for the decoded `VarArith::Madd` form), with its shape
selectors, `WORD_P64`, `lhand`/`rand`, `w`→`bw` and `nsum` decisions recorded
as `kind=decision` entries.  T11.103.8 / T11.104.16 extracts the routine-
independent arithmetic lemmas into `pass_close_primitives.rs`; the routine-
specific wrapper's cited region shrinks to its remaining lines, and the
reusable primitives are recorded separately with `routine_specific=false` so
they are documented honestly without being counted as routine-specific text.  `hand_choices.count` is recomputed as the number
of routine-specific, non-independently-derived texts used by the emitter plus
the number of `still_hand_supplied` items; a zero count with such a text
present is refused (`hand-authored-text-uncounted:<name>`).  The original
arrays remain as historical input and `hand_choices.migration` documents the
changed count basis.  The record is written atomically; the construction
`hand-choices.csv` ledger and the record's row in `evidence-dimensions.csv` are
regenerated (other rows are untouched).  `--evidence-dimensions-out` and
`--hand-choices-out` redirect those ledgers for tests.

Writes: research/axis-a/evidence-dimensions.csv (or `--out`) and
        research/axis-a/evidence-keys.csv (or `--evidence-keys-out`).
"""

from __future__ import annotations

import copy
import csv
import gzip
import hashlib
import json
import lzma
import os
import pathlib
import re
import shlex
import sys
import tempfile
from datetime import date

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
try:
    import current_evidence
except Exception:  # pragma: no cover - the resolver is committed beside this file
    current_evidence = None
try:
    import attempt_ledger as attempt_ledger_module
except Exception:  # pragma: no cover - committed beside this file
    attempt_ledger_module = None
try:
    import answer_self_containment
except Exception:  # pragma: no cover - committed beside this file
    answer_self_containment = None
try:
    import self_containment_status
except Exception:  # pragma: no cover - committed beside this file
    self_containment_status = None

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
# T11.68.8: a construction record describes *how* an accepted answer was built.
# It is additive evidence for a hand-guided proof: it makes the method explicit
# and keeps independence `no`; it never promotes a dimension the withholding
# protocol or the emission census did not establish.  Every record's evidence
# paths are re-hashed, so a negative is recorded only against committed bytes.
CONSTRUCTION_RECORDS = os.path.join(ROOT, "research", "axis-a", "construction-records")
# The ledger the recompute mode owns: one row per construction record with the
# per-item hand-choice totals.  `evidence-dimensions.csv` is regenerated for the
# record's row (never hand-edited); see `recompute_construction_record`.
HAND_CHOICES_LEDGER = os.path.join(CONSTRUCTION_RECORDS, "hand-choices.csv")
CONSTRUCTION_RECORD_SCHEMA = "tekmerion.construction-record/1"
CONSTRUCTION_METHODS = (
    "hand-guided",
    "templated",
    "emitter",
    "transplanted",
    "independent-synthesis",
)
# T11.72.7 / XCII.439: a construction record now carries the per-item state of
# every hand choice.  T11.77.1 / XCII.442 adds the hand-authored text inventory;
# the reported count is still_hand_supplied items plus routine-specific
# hand-authored texts.  The migration is documented in `hand_choices.migration`
# and enforced by `validate_construction_record`.
HAND_CHOICE_STATES = ("derived", "no_longer_needed", "still_hand_supplied")
HAND_CHOICE_ITEM_KINDS = ("premise", "terminal_stitch_fact")
HAND_CHOICE_MIGRATION_SCHEMA = "tekmerion.construction-record/1+hand-choice-items"
ATTEMPT_ACCOUNTING_SCHEMA = "tekmerion.attempt-accounting/v1"
HAND_AUTHORED_TEXT_KINDS = ("text", "decision")
HAND_AUTHORED_TEXT_FLAGS = (
    "routine_specific",
    "independently_derived",
    "used_by_emitter",
)
PASS_CLOSE_SOURCE = "src/tools/arith_derive/pass_close.rs"
# File lines in pass_close.rs after T11.103.8 / T11.104.16 extracted the
# routine-independent lemmas into PASS_CLOSE_PRIMITIVES_SOURCE.  The cited
# routine-specific text region is PASS_CLOSE_LINE_START..PASS_CLOSE_LINE_END
# and its line count is the difference (394 lines), down from the pre-extraction
# 791-line file / 624-line region.
PASS_CLOSE_LINES = 600
PASS_CLOSE_LINE_START = 67
PASS_CLOSE_LINE_END = 460
PASS_CLOSE_PRIMITIVES_SOURCE = "src/tools/arith_derive/pass_close_primitives.rs"
PASS_CLOSE_PRIMITIVES_SOURCE_LINES = 583
PASS_CLOSE_PRIMITIVES_LINE_START = 23
PASS_CLOSE_PRIMITIVES_LINE_END = 363
PASS_CLOSE_EMIT_CONDITION = (
    "src/tools/emit.rs:34360-34367 "
    "(Conclusion::VariableArith { form: VarArith::Madd, .. })"
)
OUT = os.path.join(ROOT, "research", "axis-a", "evidence-dimensions.csv")
EVIDENCE_KEYS = os.path.join(ROOT, "research", "axis-a", "evidence-keys.csv")
# T11.89.12: bound observations are the contemporaneous evidence that supplies
# the current-artifact certificate.  A targeted update folds them into one row
# without rewriting the historical table.
OBSERVATIONS = os.path.join(ROOT, "research", "axis-a", "observations")
# The admitted current-artifact answer and the superseded audited capture-time
# identity, named together so no record leaves the split implicit.
CURRENT_ARTIFACT_SUPERSESSION = os.path.join(
    ROOT, "research", "axis-a", "current-artifact-supersession.json"
)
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
    "xcii564-official-eval-demont.csv",
    "xcii569-official-eval-demont-p521.csv",
    "xcii571-official-eval-x86-demont.csv",
    "xcii584-official-eval-demont-p256k1.csv",
    "xcii592-official-eval-demont-sm2.csv",
    "xcii592-official-eval-mod-sm2-4.csv",
    "xcii592-official-eval-optneg-sm2.csv",
    "xcii592-official-eval-optneg-p25519.csv",
    "xcii593-official-eval-optneg-sm2.csv",
    "xcii594-official-eval-arm-m25519-4.csv",
    "xcii594-official-eval-arm-n256k1-4.csv",
    "xcii594-official-eval-arm-nsm2-4.csv",
    "xcii594-official-eval-x86-m25519-4.csv",
    "xcii594-official-eval-x86-n256k1-4.csv",
    "xcii594-official-eval-x86-nsm2-4.csv",
    "xcii636-official-eval-cmadd.csv",
    "xcii649-official-eval-demont-p256.csv",
    "xcii668-official-eval-demont-p384.csv",
    "xcii682-official-eval-demont-reserve2.csv",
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

# T11.68.6: every generated cell is the output of a named policy.  The policy
# name is written into the table so a regeneration that disagrees with the
# committed authoritative row records the disagreement, with the committed
# row's own reason, as data instead of silently reclassifying it.
DIMENSION_POLICIES = {
    "historically_accepted": "frozen-official-eval-v1",
    "valid_proof": "official-accepted-and-dependency-closed-v1",
    "currently_reproducible": "emission-census-v1",
    "dependency_closed": "dependency-closed-mask-1-2-3-v1",
    "artifact_bound": "artifact-binding-sha256-v1",
    "independently_constructed": "withholding-protocol-v1",
    "statement_bound": "specification-derived-statement-v1",
    "revoked": "ordered-evidence-lifecycle-v1",
    "currently_admissible": "reviewer-conjunction-v1",
}

# A policy note is the policy's definition, not a per-row measurement.  It is
# copied into a `policy_differences` entry when a regeneration disagrees with
# the authoritative row, so the difference names the rule that produced it.
POLICY_NOTES = {
    "frozen-official-eval-v1": (
        "historically_accepted is yes only when a frozen official-eval receipt "
        "carries an OK verdict for the task."
    ),
    "official-accepted-and-dependency-closed-v1": (
        "valid_proof is yes only when the row is official_accepted and the "
        "dependency-closed replay row for it is PASS."
    ),
    "emission-census-v1": (
        "currently_reproducible is yes only when the recorded emission row "
        "matches the audited answer AND its recorded emitter source identity "
        "equals the source tree measured right now; a missing row is unknown, "
        "not a known negative, and a recorded mismatch is no.  The source "
        "identity is what code was built, not a claim that a compiler rebuild "
        "is byte-reproducible.  A legacy row with no source identity keeps the "
        "historical binary-digest binding (stale-emitter-digest); a row with a "
        "source identity never consults the debug binary digest for this "
        "decision.  A validated construction record that records "
        "emitter_reproduces=false against receipted evidence is a recorded "
        "mismatch: no, not unknown."
    ),
    "dependency-closed-mask-1-2-3-v1": (
        "dependency_closed is yes only for a replay row that is PASS with "
        "axiom mask [1,2,3], nhyps 0 and nfrees 0."
    ),
    "artifact-binding-sha256-v1": (
        "artifact_bound is yes only when the bound object's live SHA-256 equals "
        "the recorded binding; a missing row or object is unknown."
    ),
    "withholding-protocol-v1": (
        "independently_constructed is yes only for a verified target-proof "
        "withholding record; a disclosed `transplanted:` construction is no, and "
        "a `generated` label with no withholding record is unknown.  A validated "
        "construction record records HOW the answer was built: method=hand-guided "
        "(or templated/emitter/transplanted) is no, and a record that claims independence "
        "still needs the verified withholding record.  The policy does not infer "
        "hand-guidance from a coverage row alone."
    ),
    "specification-derived-statement-v1": (
        "statement_bound is yes only for an expected conclusion digest derived "
        "from the specification with a recorded source and derivation command."
    ),
    "reviewer-conjunction-v1": (
        "currently_admissible is the three-valued AND of valid_proof, "
        "artifact_bound, statement_bound, dependencies_valid and not_revoked; it "
        "does not require a strict bound observation, so a row can be admissible "
        "without a recomputed K_observation.  For a row carrying a construction "
        "record, the conjunction additionally requires a recomputed bound "
        "observation binding that record (construction_record_bound): the record "
        "is additive and must be bound by the observation path, never asserted."
    ),
    "ordered-evidence-lifecycle-v1": (
        "revoked is derived by replaying the ordered lifecycle event stream "
        "S_{k+1}=Apply(S_k,E_k), not by set subtraction; a task is revoked only "
        "while its replayed state is superseded."
    ),
}

# T11.68.7: ordered lifecycle states and their only legal transitions.  The
# initial state is `proposed`; a historical OK verdict is an `accept` event, a
# recorded supersession is `supersede`, and a sealed re-admission is
# `reinstate`.  Replay is stateful, so a repeated lifecycle (accept -> supersede
# -> reinstate -> supersede) ends `superseded`, which set subtraction cannot see.
LIFECYCLE_STATES = ("proposed", "accepted", "superseded")
LIFECYCLE_TRANSITIONS = {
    "accept": ("proposed", "accepted"),
    "supersede": ("accepted", "superseded"),
    "reinstate": ("superseded", "accepted"),
}
LIFECYCLE_REQUIRED_FIELDS = (
    "task",
    "event",
    "previous_state",
    "new_state",
    "receipt",
    "policy",
)

# T11.69.5: a lifecycle event is authorised by its evidence, not by the
# presence of a receipt file.  The event identity binds the previous event, the
# artifact, the statement, the policy and the receipt's digest; the state map is
# keyed by `(task, artifact)` so two artifacts of one task never share state.
LIFECYCLE_EVENT_PREFIX = "lifecycle-event/v1\n"
LIFECYCLE_GENESIS = "0" * 64

# T11.69.3: the policy ids that may justify a recorded difference or authorise a
# lifecycle transition.  This is the *existing* set from `DIMENSION_POLICIES`
# plus the two lifecycle policies already committed in
# `research/receipts/supersession-events.json`; no new id is invented.  An id
# outside this registry is refused by name.
LIFECYCLE_POLICIES = (
    "supersession-on-reemission-failure-v1",
    "sealed-checked-verdict-reinstatement-v1",
)
POLICY_REGISTRY = frozenset(DIMENSION_POLICIES.values()) | frozenset(
    LIFECYCLE_POLICIES
)

# T11.69.3: a negative->positive promotion must cite an artefact this tool can
# re-check.  The three dimensions with a dedicated evidence path use it; every
# other dimension must cite a receipt file whose digest re-hashes.
DIMENSION_EVIDENCE_KIND = {
    "currently_admissible": "observation-record",
    "currently_reproducible": "emission-record",
    "independently_constructed": "construction-record",
}
DEFAULT_EVIDENCE_KIND = "receipt"
EVIDENCE_KINDS = (
    "observation-record",
    "emission-record",
    "construction-record",
    "receipt",
)

# A receipt that claims an artifact digest must agree with the event's.
RECEIPT_ARTIFACT_RE = re.compile(
    r"(?:artifact_sha256|object_sha256)\s*[=:]\s*([0-9a-fA-F]{64})"
)

EVIDENCE_KEY_COMPONENTS = [
    "artifact",
    "statement",
    "certificate",
    "semantics",
    "dependencies",
    "target_manifest",
    "kernel",
]

# The engine is a property of the construction, not of the theorem (T11.60.1.1).
CONSTRUCTION_COMPONENTS = ["engine", "configuration"]
OBSERVATION_INPUTS = [
    "proof_key",
    "construction_key",
    "observation_sha256",
    "transcript_sha256",
    "verdict",
]

# `K_proof` is the proof identity that must agree across observations of one
# task; `ledger`, the observation digest and the captured transcript are not
# inputs to it (T11.59.3.4).  They are reported alongside it so the separate
# construction, observation and collection layers are visible.
PROOF_KEY_COMPONENTS = EVIDENCE_KEY_COMPONENTS
COLLECTION_COMPONENTS = ["ledger", "observation_sha256", "transcript_sha256"]
CENSUS_COMPONENTS = (
    PROOF_KEY_COMPONENTS
    + CONSTRUCTION_COMPONENTS
    + COLLECTION_COMPONENTS
    + ["verdict"]
)
# Every input a complete observation identity needs.  A row missing any of these
# is a partial identity and can never be strictly admitted (T11.60.1.2).
STRICT_COMPONENTS = (
    PROOF_KEY_COMPONENTS
    + CONSTRUCTION_COMPONENTS
    + ["observation_sha256", "transcript_sha256", "verdict"]
)

# A row may record the construction-configuration digest under any of these
# names.  Historical rows record none, so `configuration` is unavailable and
# `K_construction` cannot be derived; the current recipe is never back-filled.
CONFIGURATION_ROW_FIELDS = (
    "configuration_sha256",
    "construction_configuration_sha256",
    "provenance_sha256",
)

# The frozen descriptor's inventory is authenticated as recorded; it is not
# independently shown to be exhaustive (T11.60.1.5).
INVENTORY_POLICY = "relative-to-recorded-inventory"
INVENTORY_POLICY_REASON = (
    "validating every artifact in the recorded inventory authenticates those "
    "artifacts; it is not proof that every required artifact was listed. The "
    "result is relative to the recorded inventory, not exhaustive closure."
)
SUPPORTED_INVENTORY_POLICIES = (INVENTORY_POLICY,)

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


def configuration_identity(source) -> str | None:
    """Canonical digest of the recorded construction recipe, or None.

    `K_construction` binds the engine together with *how* the answer was
    constructed.  The recipe is the stable, non-ephemeral part of the capture
    record: the architecture, the emission path, the capture driver actually in
    force (name + digest at capture time) and the exec constructor used.  Peak
    memory, timestamps and the scratch workdir path are deliberately excluded:
    they are run telemetry, not construction identity.

    `source` is either a bound-observation record (with `engine`, `kernel` and
    `certificate` sub-objects) or a flat mapping carrying `arch`,
    `emission_path` and the capture-driver/exec-constructor fields.  A source
    that names none of these has no configuration identity.
    """
    if not isinstance(source, dict):
        return None
    engine = source.get("engine") if isinstance(source.get("engine"), dict) else {}
    kernel = source.get("kernel") if isinstance(source.get("kernel"), dict) else {}
    certificate = (
        source.get("certificate") if isinstance(source.get("certificate"), dict) else {}
    )
    driver = (
        engine.get("capture_driver")
        if isinstance(engine.get("capture_driver"), dict)
        else {}
    )
    configuration = {
        "arch": source.get("arch"),
        "emission_path": source.get("emission_path", certificate.get("emission_path")),
        "capture_driver": {
            "name": driver.get("name"),
            "sha256_at_capture": driver.get("sha256_at_capture"),
        },
        "exec_ctor": source.get("exec_ctor", kernel.get("exec_ctor")),
        "exec_ctor_retried": source.get(
            "exec_ctor_retried", kernel.get("exec_ctor_retried")
        ),
    }
    # T11.118.7: only records that bind the attempt ledger carry these keys, so
    # historical records keep their existing configuration identity unchanged.
    for name in (
        "exec_ctor_switch_kind",
        "exec_ctor_automatic_retry",
        "exec_ctor_manual_switch",
        "exec_ctor_hand_choice",
        "exec_ctor_hand_choice_count",
    ):
        value = source.get(name, kernel.get(name))
        if value is not None:
            configuration[name] = value
    if all(
        configuration[name] in (None, "")
        for name in ("arch", "emission_path", "exec_ctor")
    ) and not any(configuration["capture_driver"].values()):
        return None
    return current_evidence.canonical_json_sha256(configuration) if current_evidence else None


def inventory_policy_declared(policy) -> bool:
    """True only for a declared, supported dependency-inventory policy."""
    return isinstance(policy, str) and policy.strip() in SUPPORTED_INVENTORY_POLICIES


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


EMITTER_SOURCE_FILES = ("Cargo.toml", "Cargo.lock")
EMITTER_SOURCE_PREFIX = "emitter-source-identity/v1\n"


def emitter_source_files(root: str = ROOT) -> list[str]:
    """Canonical, sorted repo-relative paths that define the emitter source."""
    paths = [
        name
        for name in EMITTER_SOURCE_FILES
        if os.path.isfile(os.path.join(root, name))
    ]
    source_root = os.path.join(root, "src")
    if os.path.isdir(source_root):
        for dirpath, dirnames, filenames in os.walk(source_root):
            dirnames.sort()
            for filename in sorted(filenames):
                if filename.endswith(".rs"):
                    full = os.path.join(dirpath, filename)
                    paths.append(
                        os.path.relpath(full, root).replace(os.sep, "/")
                    )
    return sorted(set(paths))


def emitter_source_identity(root: str = ROOT) -> str:
    """SHA-256 of the emitter **source tree** that produced the emitted bytes.

    This is a *source identity*: a canonical, sorted list of `(path, sha256)`
    for `Cargo.toml`, `Cargo.lock` and every `src/**/*.rs` file, hashed under an
    explicit domain tag.  It answers "what code was built", not "can a compiler
    rebuild the same binary bytes".  Two builds of the same source share this
    identity even when their binary digests differ; a source edit changes it
    even when no binary has been rebuilt yet.
    """
    entries = [
        (rel, file_sha256(os.path.join(root, rel)))
        for rel in emitter_source_files(root)
    ]
    material = EMITTER_SOURCE_PREFIX + json.dumps(
        entries, sort_keys=True, separators=(",", ":")
    )
    return hashlib.sha256(material.encode("utf-8")).hexdigest()


def current_emission_dimension(
    task: str,
    audit_row: dict | None,
    emission: dict[str, dict[str, str]],
    emitter_cache: dict[str, str | None],
    construction_entry: dict | None = None,
    source_identity: str | None = None,
):
    """Current emission evidence, bound to the emitter **source** identity.

    Reads `research/axis-a/current-emission.csv` with columns
    `task, emission_path, emitted_sha256, audit_sha256, matches, command,
    compiler_revision, emitter_sha256, emitter_bytes_sha256,
    emitter_source_sha256`.

    The recorded observations must be self-consistent (`matches = yes`, the
    emitted hash well formed and equal to the audit's `answer_sha256`); a
    disagreement is `no`.  Even when they agree, the cell is `unknown` — not
    `yes` — unless the row's recorded source identity equals the current source
    tree.  A source edit makes the cell `stale-emitter-source`; a rebuild with
    unchanged source keeps the identity and so keeps the decision.  The debug
    binary digest (`emitter_sha256` / `emitter_bytes_sha256`) stays recorded and
    is reported separately, but is **not** consulted when a source identity is
    present.  A legacy row with no `emitter_source_sha256` keeps the historical
    binary-digest binding (`stale-emitter-digest`) so it is not silently
    reinterpreted.

    A missing emission row is `unknown` (an absence of evidence) unless a
    validated construction record records `emitter_reproduces = false` against
    receipted evidence: that is a *known* negative, so the cell is `no`.
    """
    row = emission.get(task)
    if row is None:
        if construction_entry is not None:
            record = construction_entry["record"]
            emitter_reproduces = record.get("emitter_reproduces")
            where = f"construction-record:{construction_entry['path']}"
            if emitter_reproduces is False:
                attempts = _construction_evidence_paths(
                    construction_entry, "emitter-attempt"
                )
                return (
                    "no",
                    f"{where}:emitter_reproduces=false;evidence="
                    + ",".join(attempts),
                )
            if emitter_reproduces is True:
                # XCII.439: the record may reproduce a sealed answer that is not
                # the audited identity.  The dimension asks whether the *audited*
                # answer was re-emitted, so a different emitter answer is still a
                # known negative, named by both digests.
                emitter_answer = str(
                    (record.get("certificate") or {}).get("answer_sha256") or ""
                ).strip().lower()
                audited = str(
                    (audit_row or {}).get("answer_sha256") or ""
                ).strip().lower()
                if (
                    is_hex64(emitter_answer)
                    and is_hex64(audited)
                    and emitter_answer != audited
                ):
                    return (
                        "no",
                        f"{where}:emitter_reproduces=true:emitted={emitter_answer}:"
                        f"audited={audited}:exact-audited-answer-not-re-emitted",
                    )
                if is_hex64(emitter_answer):
                    return (
                        "unknown",
                        f"{where}:emitter_reproduces=true;no-current-emission-row",
                    )
                return (
                    "unknown",
                    f"{where}:emitter_reproduces=true;answer-unrecorded",
                )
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

    # T11.89.17 source binding: a row that records the source identity is
    # decided by whether that source is the one measured now.  A rebuild with
    # unchanged source leaves this identity fixed, so it no longer erases
    # historical evidence; a source edit is an honest `unknown`.  The debug
    # binary digest is not consulted here (it is reported separately).  Rows
    # that predate the column keep the historical binary-digest binding below.
    recorded_source = (row.get("emitter_source_sha256") or "").strip().lower()
    if recorded_source:
        if not is_hex64(recorded_source):
            return "unknown", f"emitter-source-digest-malformed:{recorded_source!r}"
        current_source = source_identity or emitter_source_identity()
        if recorded_source != current_source:
            return (
                "unknown",
                f"stale-emitter-source:recorded={recorded_source}:"
                f"current={current_source}",
            )
        return "yes", ""

    # T11.16.4 legacy revision binding: a row with no source identity must still
    # name the emitter binary that is built right now.  This fallback is kept so
    # historical rows are not silently reinterpreted under the new policy.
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


def certificate_evidence(task: str, audit_row: dict | None, emission_row: dict | None):
    """The audited answer digest evidenced by the *recorded* emission census.

    Returns `(digest, reason)`.  This is the `K_proof` certificate component:
    the audited answer identity, evidenced by a recorded emission row that says
    `matches = yes` and whose emitted digest equals both the recorded audit
    digest and the audit's `answer_sha256`.  It deliberately does **not** depend
    on the live emitter binary: whether the *current* build re-emits the same
    bytes is the separate `currently_reproducible` dimension (T11.16.4).  A
    drift in the live emitter makes that dimension `unknown`; it does not
    rewrite the certificate of a proof recorded earlier.
    """
    row = emission_row or {}
    if not row:
        return None, "certificate-no-recorded-emission-row"
    marks = (row.get("matches") or "").strip()
    got = (row.get("emitted_sha256") or "").strip().lower()
    want = (row.get("audit_sha256") or "").strip().lower()
    audit_sha = ((audit_row or {}).get("answer_sha256") or "").strip().lower()
    if marks != "yes":
        return None, f"certificate-recorded-emission-mismatch:{marks}"
    if not is_hex64(got) or not is_hex64(want) or got != want:
        return None, "certificate-recorded-emission-digest-disagrees"
    if is_hex64(audit_sha) and got != audit_sha:
        return None, "certificate-recorded-emission-disagrees-with-audit"
    return (audit_sha or got), ""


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


#: Artifacts that are never honestly absent in a withholding record. The human
#: target proof exists and is withheld from the construction engine -- its
#: digest is bound in the record. Recording it as ``absent`` would mean there is
#: no proof to withhold, which is not a withholding record, so it is refused.
REQUIRED_PRESENT_ARTIFACTS = frozenset({"human_target_proof"})


def validate_withholding_record(
    record, protocol: dict, protocol_path: str = WITHHOLDING_PROTOCOL
):
    """Enforce every field of the withholding protocol (T11.18.3).

    Returns `(ok, reason)`.  A record is accepted only when it:

    * names the protocol id and version recorded in the protocol document;
    * names the task, verifier, run id and sealed-at time;
    * carries a non-empty `withheld` list that covers every artifact the
      protocol declares (`withheld_artifacts`); each item either binds an
      artifact name to a 64-hex SHA-256, or (protocol v2) marks an honestly
      absent artifact with `absent: true`, a non-empty `reason`, and no digest.
      The human target proof may never be recorded as absent;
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
        if not isinstance(artifact, str) or not artifact:
            return False, "withheld-item-missing-artifact"
        absent = item.get("absent")
        if absent is True:
            # Protocol v2: an honestly absent artifact (none was supplied). It
            # is accepted only when the artifact may be absent, a non-empty
            # reason is recorded, and no digest is claimed. A digest and
            # `absent` together are contradictory and refused.
            if artifact in REQUIRED_PRESENT_ARTIFACTS:
                return False, f"withheld-item-absent-not-permitted:{artifact}"
            if "sha256" in item:
                return False, f"withheld-item-absent-with-digest:{artifact}"
            reason = item.get("reason")
            if not isinstance(reason, str) or not reason.strip():
                return False, f"withheld-item-absent-without-reason:{artifact}"
        elif absent is not None and absent is not False:
            return False, f"withheld-item-bad-absent:{artifact}"
        else:
            digest = item.get("sha256")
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


def _repo_relative(path: str) -> str:
    """A path relative to the repository root when it lies inside it."""
    try:
        return os.path.relpath(os.path.abspath(path), ROOT)
    except ValueError:
        return path


def _resolve_construction_evidence(record_path: str, path: str) -> str:
    """Resolve a record's evidence path.

    Relative paths resolve against the record's own directory first (so a
    synthetic fixture and its evidence can live together in `/tmp`), then the
    repository root (the committed record names repo-relative paths).
    """
    if os.path.isabs(path):
        return path
    record_dir = os.path.dirname(os.path.abspath(record_path))
    for base in (record_dir, ROOT):
        candidate = os.path.join(base, path)
        if os.path.exists(candidate):
            return candidate
    return os.path.join(ROOT, path)


# ---------------------------------------------------------------------------
# T11.77.3 / XCII.441: a tracked evidence bundle for a construction record
# ---------------------------------------------------------------------------

EVIDENCE_BUNDLE_SCHEMA = "tekmerion.evidence-bundle/1"
EVIDENCE_BUNDLE_DIGESTS = (
    "object_sha256",
    "statement_file_sha256",
    "conclusion_sha256",
    "answer_sha256",
)

# T11.83.5: each required artifact role is a fixed file name whose bytes must
# hash to the manifest digest that names its semantic anchor.  Without this
# binding a manifest could describe an arbitrary file in `files` while keeping
# the expected anchors in `digests`, so the anchors would not bind the
# artifacts.  The verdict and transcript roles are bound to their own anchors
# (the parsed CheckedVerdict fields and `transcript.raw_sha256`).
EVIDENCE_BUNDLE_ROLE_ANCHORS = {
    "answer.answer": "answer_sha256",
    "object.o": "object_sha256",
    "statement.query.txt": "statement_file_sha256",
}
EVIDENCE_BUNDLE_REQUIRED_ROLES = (
    "answer.answer",
    "object.o",
    "statement.query.txt",
    "verdict.txt",
    "sealed.transcript.xz",
)
TRANSCRIPT_ROLE = "sealed.transcript.xz"


def _bundle_file_entry(name: str, sha256: str, size: int) -> dict:
    return {"name": name, "sha256": sha256, "bytes": size}


def _bundle_path_problem(name: str) -> str | None:
    """A bundle file name must be a plain relative name inside the bundle."""
    if not name or os.path.isabs(name):
        return f"evidence-bundle-file-name:{name!r}"
    normalised = os.path.normpath(name)
    if normalised != name or normalised.startswith(".."):
        return f"evidence-bundle-file-name:{name!r}"
    return None


def _bundle_relative_escape(root: str, name: str) -> str | None:
    """Refuse a bundle member that resolves, through symlinks, outside `root`."""
    root_real = os.path.realpath(root)
    candidate_real = os.path.realpath(os.path.join(root, name))
    try:
        inside = os.path.commonpath([root_real, candidate_real]) == root_real
    except ValueError:
        inside = False
    if not inside:
        return f"evidence-bundle-path-escape:{name}"
    return None


def _bundle_member_problems(root: str, files: list[dict]) -> list[str]:
    """Re-hash every manifest file entry; refuse an escape or a mismatch."""
    problems: list[str] = []
    for item in files:
        name = item["name"]
        escape = _bundle_relative_escape(root, name)
        if escape:
            problems.append(escape)
            continue
        candidate = os.path.join(root, name)
        if not os.path.isfile(candidate):
            problems.append(f"evidence-bundle-file-missing:{name}")
            continue
        actual_sha = file_sha256(candidate)
        if actual_sha != item["sha256"]:
            problems.append(
                "evidence-bundle-file-sha256-mismatch:"
                f"{name}:manifest={item['sha256']}:actual={actual_sha}"
            )
        actual_size = os.path.getsize(candidate)
        if actual_size != item["bytes"]:
            problems.append(
                "evidence-bundle-file-bytes-mismatch:"
                f"{name}:manifest={item['bytes']}:actual={actual_size}"
            )
    return problems


def _verdict_role_problems(
    root: str, entry: dict, digests: dict, record: dict | None
) -> list[str]:
    """Bind `verdict.txt` to its parsed CheckedVerdict anchors.

    The verdict file itself is the certificate identity: its `CheckedVerdict`
    line must name the manifest's answer/conclusion/object anchors.  When a
    construction record is supplied, the file digest must also equal the
    record's `recomputation.verdict_sha256` (the verdict identity the record
    already records) rather than inventing a new anchor.
    """
    path = os.path.join(root, "verdict.txt")
    if not os.path.isfile(path):
        # The member check reports the missing file; do not double-report.
        return []
    try:
        with open(path, "r", encoding="utf-8", errors="replace") as handle:
            text = handle.read()
    except OSError as exc:
        return [f"evidence-bundle-verdict-unreadable:{exc}"]
    parsed = parse_adjudication_event(text)
    if parsed is None:
        return ["evidence-bundle-verdict-unparseable:verdict.txt"]
    problems: list[str] = []
    for field in ("answer_sha256", "conclusion_sha256", "object_sha256"):
        got = str(parsed.get(field) or "").strip().lower()
        want = str(digests.get(field) or "").strip().lower()
        if got != want:
            problems.append(
                f"evidence-bundle-verdict-anchor-mismatch:{field}:"
                f"verdict={got}:manifest={want}"
            )
    if record is not None:
        recomputation = (
            record.get("recomputation")
            if isinstance(record.get("recomputation"), dict)
            else {}
        )
        record_verdict_sha = (
            str(recomputation.get("verdict_sha256") or "").strip().lower()
        )
        if is_hex64(record_verdict_sha) and entry["sha256"] != record_verdict_sha:
            problems.append(
                "evidence-bundle-verdict-disagrees-with-record:"
                f"file={entry['sha256']}:record={record_verdict_sha}"
            )
    return problems


def _transcript_role_problems(root: str, manifest: dict) -> list[str]:
    """Bind the decompressed `sealed.transcript.xz` to `transcript.raw_sha256`."""
    transcript = (
        manifest.get("transcript")
        if isinstance(manifest.get("transcript"), dict)
        else {}
    )
    raw_sha = str(transcript.get("raw_sha256") or "").strip().lower()
    if not is_hex64(raw_sha):
        return [f"evidence-bundle-transcript-raw-digest-absent:{TRANSCRIPT_ROLE}"]
    path = os.path.join(root, TRANSCRIPT_ROLE)
    if not os.path.isfile(path):
        # The member check reports the missing file; do not double-report.
        return []
    try:
        with lzma.open(path, "rb") as handle:
            raw = handle.read()
    except (lzma.LZMAError, EOFError, OSError) as exc:
        return [f"evidence-bundle-transcript-not-xz:{TRANSCRIPT_ROLE}:{exc}"]
    actual = hashlib.sha256(raw).hexdigest()
    if actual != raw_sha:
        return [
            "evidence-bundle-transcript-digest-mismatch:"
            f"{TRANSCRIPT_ROLE}:manifest={raw_sha}:actual={actual}"
        ]
    return []


def _bundle_role_problems(
    root: str, manifest: dict, shape: dict, record: dict | None = None
) -> list[str]:
    """Bind every required artifact role to its semantic anchor."""
    problems: list[str] = []
    files: dict[str, dict] = {item["name"]: item for item in shape["files"]}
    digests = shape["digests"]
    for role in EVIDENCE_BUNDLE_REQUIRED_ROLES:
        if role not in files:
            problems.append(f"evidence-bundle-required-role-missing:{role}")
    for role, anchor in EVIDENCE_BUNDLE_ROLE_ANCHORS.items():
        entry = files.get(role)
        if entry is None:
            continue  # already reported as a missing required role
        if entry["sha256"] != digests.get(anchor):
            problems.append(
                f"evidence-bundle-role-digest-mismatch:{role}:"
                f"file={entry['sha256']}:anchor={digests.get(anchor)}"
            )
    if "verdict.txt" in files:
        problems.extend(
            _verdict_role_problems(root, files["verdict.txt"], digests, record)
        )
    if TRANSCRIPT_ROLE in files:
        problems.extend(_transcript_role_problems(root, manifest))
    return problems


def _check_evidence_bundle_shape(
    document, label: str, problems: list[str]
) -> dict | None:
    """Validate the `files`/`digests` shape shared by manifest and record block."""
    if not isinstance(document, dict):
        problems.append(f"{label}-not-an-object")
        return None
    if str(document.get("schema") or "").strip() != EVIDENCE_BUNDLE_SCHEMA:
        problems.append(f"{label}-schema:{document.get('schema')!r}")
    if not str(document.get("created_utc") or "").strip():
        problems.append(f"{label}-created-utc-missing")

    files = document.get("files")
    normalised_files: list[dict] = []
    if not isinstance(files, list) or not files:
        problems.append(f"{label}-files-missing")
        files = []
    seen: set[str] = set()
    for index, item in enumerate(files):
        if not isinstance(item, dict):
            problems.append(f"{label}-files[{index}]-not-an-object")
            continue
        name = str(item.get("name") or "")
        name_problem = _bundle_path_problem(name)
        if name_problem:
            problems.append(f"{label}-files[{index}]-{name_problem}")
            continue
        if name in seen:
            problems.append(f"{label}-files[{index}]-duplicate:{name}")
            continue
        seen.add(name)
        digest = str(item.get("sha256") or "").strip().lower()
        if not is_hex64(digest):
            problems.append(f"{label}-files[{index}]-sha256-malformed:{name}")
            continue
        size = item.get("bytes")
        if isinstance(size, bool) or not isinstance(size, int) or size < 0:
            problems.append(f"{label}-files[{index}]-bytes:{size!r}")
            continue
        normalised_files.append(_bundle_file_entry(name, digest, size))

    digests = document.get("digests")
    normalised_digests: dict[str, str] = {}
    if not isinstance(digests, dict):
        problems.append(f"{label}-digests-missing")
        digests = {}
    for key in EVIDENCE_BUNDLE_DIGESTS:
        value = str(digests.get(key) or "").strip().lower()
        if not is_hex64(value):
            problems.append(f"{label}-digests-{key}-malformed")
        normalised_digests[key] = value
    normalised_files.sort(key=lambda item: item["name"])
    return {"files": normalised_files, "digests": normalised_digests}


def _read_evidence_manifest(manifest_path: str):
    """Read a manifest once; return (bytes, sha256, parsed document)."""
    with open(manifest_path, "rb") as handle:
        raw = handle.read()
    return raw, hashlib.sha256(raw).hexdigest(), json.loads(raw)


def _record_bundle_digest_problem(record: dict, digests: dict) -> str:
    """Compare the bundle's anchors with the record's own digests."""
    obj = record.get("object") if isinstance(record.get("object"), dict) else {}
    statement = (
        record.get("statement") if isinstance(record.get("statement"), dict) else {}
    )
    certificate = (
        record.get("certificate")
        if isinstance(record.get("certificate"), dict)
        else {}
    )
    pairs = (
        ("object_sha256", str(obj.get("sha256") or "")),
        ("statement_file_sha256", str(statement.get("frozen_sha256") or "")),
        ("conclusion_sha256", str(statement.get("expected_conclusion_sha256") or "")),
        ("answer_sha256", str(certificate.get("answer_sha256") or "")),
    )
    for key, record_value in pairs:
        if str(digests.get(key) or "") != record_value:
            return (
                f"evidence-bundle-digest-disagrees-with-record:{key}:"
                f"bundle={digests.get(key)}:record={record_value}"
            )
    certificate_conclusion = str(certificate.get("conclusion_sha256") or "")
    if str(digests.get("conclusion_sha256") or "") != certificate_conclusion:
        return (
            "evidence-bundle-digest-disagrees-with-certificate:conclusion_sha256:"
            f"bundle={digests.get('conclusion_sha256')}:record={certificate_conclusion}"
        )
    return ""


def evidence_bundle_block(record: dict, bundle_dir: str, manifest_path: str) -> dict:
    """Build a record `evidence_bundle` block from a manifest on disk.

    Raises `ValueError` with a named reason on any mismatch: a missing file, a
    file whose digest/size differs from the manifest, a manifest whose anchors
    differ from the record, or a manifest that lies outside the bundle.
    """
    problems: list[str] = []
    root = os.path.abspath(bundle_dir)
    if not os.path.isdir(root):
        raise ValueError(f"evidence-bundle-missing-directory:{_repo_relative(root)}")
    manifest_abs = os.path.abspath(manifest_path)
    if os.path.commonpath([root, manifest_abs]) != root:
        raise ValueError("evidence-bundle-manifest-outside-bundle")
    try:
        _raw, manifest_sha, manifest = _read_evidence_manifest(manifest_abs)
    except OSError as exc:
        raise ValueError(f"evidence-bundle-manifest-unreadable:{exc}") from exc
    except json.JSONDecodeError as exc:
        raise ValueError(f"evidence-bundle-manifest-invalid-json:{exc}") from exc
    shape = _check_evidence_bundle_shape(manifest, "evidence-bundle-manifest", problems)
    if problems or shape is None:
        raise ValueError(problems[0] if problems else "evidence-bundle-manifest-invalid")
    if str(manifest.get("task") or "").strip() != str(record.get("task") or "").strip():
        raise ValueError(
            "evidence-bundle-manifest-task-mismatch:"
            f"manifest={manifest.get('task')!r}:record={record.get('task')!r}"
        )
    digest_problem = _record_bundle_digest_problem(record, shape["digests"])
    if digest_problem:
        raise ValueError(digest_problem)
    bundle_problems = _bundle_role_problems(root, manifest, shape, record)
    bundle_problems.extend(_bundle_member_problems(root, shape["files"]))
    if bundle_problems:
        raise ValueError(bundle_problems[0])
    return {
        "schema": EVIDENCE_BUNDLE_SCHEMA,
        "root": _repo_relative(root),
        "manifest": os.path.relpath(manifest_abs, root),
        "manifest_sha256": manifest_sha,
        "created_utc": str(manifest.get("created_utc") or "").strip(),
        "files": shape["files"],
        "digests": shape["digests"],
    }


def _validate_evidence_bundle(record, record_path: str, problems: list[str]) -> None:
    """Validate a record's `evidence_bundle` block against the manifest on disk."""
    if not isinstance(record, dict):
        return
    bundle = record.get("evidence_bundle")
    if bundle is None:
        return
    if not isinstance(bundle, dict):
        problems.append("evidence-bundle-not-an-object")
        return
    root_name = str(bundle.get("root") or "").strip()
    manifest_name = str(bundle.get("manifest") or "").strip()
    if not root_name:
        problems.append("evidence-bundle-root-missing")
        return
    root = _resolve_construction_evidence(record_path, root_name)
    if not os.path.isdir(root):
        problems.append(f"evidence-bundle-root-missing:{root_name}")
        return
    if not manifest_name:
        problems.append("evidence-bundle-manifest-missing")
        return
    claimed_manifest_sha = str(bundle.get("manifest_sha256") or "").strip().lower()
    if not is_hex64(claimed_manifest_sha):
        problems.append("evidence-bundle-manifest-sha256-malformed")
        return
    manifest_abs = os.path.join(root, manifest_name)
    if os.path.commonpath([os.path.abspath(root), os.path.abspath(manifest_abs)]) != os.path.abspath(root):
        problems.append("evidence-bundle-manifest-outside-bundle")
        return
    if not os.path.isfile(manifest_abs):
        problems.append(f"evidence-bundle-manifest-missing:{manifest_name}")
        return
    actual_manifest_sha = file_sha256(manifest_abs)
    if actual_manifest_sha != claimed_manifest_sha:
        problems.append(
            "evidence-bundle-manifest-sha256-mismatch:"
            f"claimed={claimed_manifest_sha}:actual={actual_manifest_sha}"
        )
        return
    try:
        with open(manifest_abs, "r", encoding="utf-8") as handle:
            manifest = json.load(handle)
    except (OSError, json.JSONDecodeError) as exc:
        problems.append(f"evidence-bundle-manifest-unreadable:{exc}")
        return
    manifest_problems: list[str] = []
    manifest_shape = _check_evidence_bundle_shape(
        manifest, "evidence-bundle-manifest", manifest_problems
    )
    problems.extend(manifest_problems)
    if manifest_problems or manifest_shape is None:
        return
    block_problems: list[str] = []
    block_shape = _check_evidence_bundle_shape(
        bundle, "evidence-bundle-block", block_problems
    )
    problems.extend(block_problems)
    if block_problems or block_shape is None:
        return
    if block_shape != manifest_shape:
        problems.append("evidence-bundle-block-disagrees-with-manifest")
        return
    if str(manifest.get("task") or "").strip() != str(record.get("task") or "").strip():
        problems.append("evidence-bundle-manifest-task-mismatch")
    digest_problem = _record_bundle_digest_problem(record, manifest_shape["digests"])
    if digest_problem:
        problems.append(digest_problem)
    problems.extend(_bundle_role_problems(root, manifest, manifest_shape, record))
    problems.extend(_bundle_member_problems(root, manifest_shape["files"]))


def check_bundle(bundle_dir: str, manifest_path: str) -> int:
    """`--check-bundle DIR MANIFEST`: validate a bundle from the filesystem alone.

    No construction record is consulted.  Every required artifact role must be
    present and hash to its manifest anchor, each file entry must re-hash and
    re-size, a symlink may not escape the bundle, and the decompressed transcript
    must equal `transcript.raw_sha256`.  A missing role, a role whose file
    digest differs from its anchor, a self-consistent description of a different
    file, an escaping symlink, or a transcript mismatch is refused by name.
    """
    root = os.path.abspath(bundle_dir)
    if not os.path.isdir(root):
        print(f"evidence_bundle {_repo_relative(root)}")
        print("refused 1")
        print(f"  refuse evidence-bundle-missing-directory:{_repo_relative(root)}")
        return 2
    manifest_abs = os.path.abspath(manifest_path)
    try:
        inside = os.path.commonpath([root, manifest_abs]) == root
    except ValueError:
        inside = False
    if not inside:
        print(f"evidence_bundle {_repo_relative(root)}")
        print("refused 1")
        print("  refuse evidence-bundle-manifest-outside-bundle")
        return 2
    try:
        _raw, manifest_sha, manifest = _read_evidence_manifest(manifest_abs)
    except OSError as exc:
        print(f"evidence_bundle {_repo_relative(root)}")
        print("refused 1")
        print(f"  refuse evidence-bundle-manifest-unreadable:{exc}")
        return 2
    except json.JSONDecodeError as exc:
        print(f"evidence_bundle {_repo_relative(root)}")
        print("refused 1")
        print(f"  refuse evidence-bundle-manifest-invalid-json:{exc}")
        return 2
    shape_problems: list[str] = []
    shape = _check_evidence_bundle_shape(
        manifest, "evidence-bundle-manifest", shape_problems
    )
    problems = list(shape_problems)
    if shape is not None:
        problems.extend(_bundle_role_problems(root, manifest, shape))
        problems.extend(_bundle_member_problems(root, shape["files"]))
    print(f"evidence_bundle {_repo_relative(root)}")
    print(f"  manifest {os.path.relpath(manifest_abs, root)} sha256 {manifest_sha}")
    if shape is not None:
        print(f"  files {len(shape['files'])}")
    if problems:
        print("refused 1")
        for problem in problems:
            print(f"  refuse {problem}")
        return 1
    print("admitted 1")
    return 0


def _hand_authored_text_counts(choices: dict):
    """Validate `hand_authored_texts` and return `(entries, counted, problems)`.

    Only a top-level `kind=text` entry that is `routine_specific`, used by the
    emitter and not independently derived is counted.  A `kind=decision` entry
    documents a choice inside a text and carries `part_of`, so it is never
    double-counted.  Every entry must name a `source` and at least one
    `evidence` pointer; an entry without either is refused by name.
    """
    entries = choices.get("hand_authored_texts") if isinstance(choices, dict) else None
    if entries is None:
        return [], [], []
    if not isinstance(entries, list):
        return [], [], ["hand-authored-texts-not-a-list"]

    problems: list[str] = []
    counted: list[dict] = []
    names: set[str] = set()
    for position, entry in enumerate(entries):
        if not isinstance(entry, dict):
            problems.append(f"hand-authored-texts[{position}]-not-an-object")
            continue
        name = str(entry.get("name") or "").strip()
        kind = str(entry.get("kind") or "text").strip()
        label = name or str(position)
        if not name:
            problems.append(f"hand-authored-texts[{position}]-name-missing")
        elif name in names:
            problems.append(f"hand-authored-text-duplicate:{name}")
        else:
            names.add(name)
        if kind not in HAND_AUTHORED_TEXT_KINDS:
            problems.append(f"hand-authored-text-kind:{label}:{kind!r}")
        if not str(entry.get("source") or "").strip():
            problems.append(f"hand-authored-text-missing-source:{label}")
        evidence = entry.get("evidence")
        if isinstance(evidence, str):
            evidence_values = [evidence.strip()] if evidence.strip() else []
        elif isinstance(evidence, list):
            evidence_values = [
                str(value).strip() for value in evidence if str(value).strip()
            ]
        else:
            evidence_values = []
        if not evidence_values:
            problems.append(f"hand-authored-text-missing-evidence:{label}")
        for flag in HAND_AUTHORED_TEXT_FLAGS:
            if not isinstance(entry.get(flag), bool):
                problems.append(
                    f"hand-authored-text-{flag.replace('_', '-')}-not-a-boolean:{label}"
                )
        if (
            kind == "text"
            and entry.get("routine_specific") is True
            and entry.get("independently_derived") is False
            and entry.get("used_by_emitter") is True
        ):
            counted.append(entry)
    return entries, counted, problems


def _manual_switch_hand_choice_count(choices: dict, problems: list[str]) -> int:
    value = choices.get("manual_switch_hand_choices", 0)
    if isinstance(value, bool) or not isinstance(value, int) or value < 0:
        problems.append(f"hand-choices-manual-switch-hand-choices:{value!r}")
        return 0
    return value


def _validate_attempt_accounting(record: dict, choices: dict, problems: list[str]) -> None:
    """Validate optional construction-record attempt accounting (T11.118.7).

    A manual execution-constructor switch is a hand choice.  When a record
    carries `attempt_accounting`, every attempt must name its constructor, rc,
    reason, switch classification and transcript disposition; a manual switch
    must set `hand_choice=true` and be counted in both
    `attempt_accounting.manual_switch_hand_choice_count` and
    `hand_choices.manual_switch_hand_choices`.
    """
    accounting = record.get("attempt_accounting")
    if accounting is None:
        declared = choices.get("manual_switch_hand_choices", 0)
        if isinstance(declared, int) and not isinstance(declared, bool) and declared > 0:
            problems.append("attempt-accounting-missing-for-manual-switch-hand-choice")
        return
    if not isinstance(accounting, dict):
        problems.append("attempt-accounting-not-an-object")
        return
    if accounting.get("schema") != ATTEMPT_ACCOUNTING_SCHEMA:
        problems.append(f"attempt-accounting-schema:{accounting.get('schema')!r}")
    if not str(accounting.get("default_exec_ctor") or "").strip():
        problems.append("attempt-accounting-default-exec-ctor-missing")
    attempts = accounting.get("attempts")
    if not isinstance(attempts, list) or not attempts:
        problems.append("attempt-accounting-attempts-missing-or-empty")
        attempts = []
    switch_kinds = (
        attempt_ledger_module.SWITCH_KINDS
        if attempt_ledger_module is not None
        else ("default", "automatic_retry", "manual_switch")
    )
    statuses = (
        attempt_ledger_module.STATUSES
        if attempt_ledger_module is not None
        else ("failed", "passing", "unknown")
    )
    manual_switch_count = 0
    for position, attempt in enumerate(attempts, 1):
        label = f"attempt-accounting-attempts[{position - 1}]"
        if not isinstance(attempt, dict):
            problems.append(f"{label}-not-an-object")
            continue
        index = attempt.get("attempt_index")
        if isinstance(index, bool) or not isinstance(index, int) or index != position:
            problems.append(f"{label}-index:{index!r}")
        if not str(attempt.get("constructor") or "").strip():
            problems.append(f"{label}-constructor-missing")
        switch_kind = str(attempt.get("switch_kind") or "").strip()
        if switch_kind not in switch_kinds:
            problems.append(f"{label}-switch-kind:{switch_kind!r}")
        if not str(attempt.get("switch_reason") or "").strip():
            problems.append(f"{label}-switch-reason-missing")
        automatic = attempt.get("automatic_retry")
        manual = attempt.get("manual_switch")
        hand = attempt.get("hand_choice")
        for name, value in (
            ("automatic_retry", automatic),
            ("manual_switch", manual),
            ("hand_choice", hand),
        ):
            if not isinstance(value, bool):
                problems.append(f"{label}-{name}-not-a-boolean")
        if isinstance(automatic, bool) and automatic != (switch_kind == "automatic_retry"):
            problems.append(f"{label}-automatic-retry-disagrees-with-switch-kind")
        if isinstance(manual, bool) and manual != (switch_kind == "manual_switch"):
            problems.append(f"{label}-manual-switch-disagrees-with-switch-kind")
        if isinstance(manual, bool) and isinstance(hand, bool) and manual != hand:
            problems.append(f"{label}-manual-switch-without-hand-choice")
        if manual:
            manual_switch_count += 1
            expected_kind = (
                attempt_ledger_module.HAND_CHOICE_KIND
                if attempt_ledger_module is not None
                else "exec-ctor-manual-switch"
            )
            if str(attempt.get("hand_choice_kind") or "").strip() != expected_kind:
                problems.append(f"{label}-hand-choice-kind:{attempt.get('hand_choice_kind')!r}")
        status = str(attempt.get("status") or "").strip()
        if status not in statuses:
            problems.append(f"{label}-status:{status!r}")
        kernel_rc = attempt.get("kernel_rc")
        if isinstance(kernel_rc, bool) or not isinstance(kernel_rc, int):
            problems.append(f"{label}-kernel-rc:{kernel_rc!r}")
        adjudicator_rc = attempt.get("adjudicator_rc")
        if adjudicator_rc is not None and (
            isinstance(adjudicator_rc, bool) or not isinstance(adjudicator_rc, int)
        ):
            problems.append(f"{label}-adjudicator-rc:{adjudicator_rc!r}")
        if not str(attempt.get("reason") or "").strip():
            problems.append(f"{label}-reason-missing")
        retained = attempt.get("transcript_retained")
        if not isinstance(retained, bool):
            problems.append(f"{label}-transcript-retained-not-a-boolean")
        elif retained:
            if not is_hex64(str(attempt.get("transcript_sha256") or "").strip().lower()):
                problems.append(f"{label}-transcript-sha256-malformed")
            if not str(attempt.get("transcript") or "").strip():
                problems.append(f"{label}-transcript-missing")
        else:
            if not str(attempt.get("transcript_unavailable_reason") or "").strip():
                problems.append(f"{label}-transcript-unavailable-reason-missing")
    declared = accounting.get("manual_switch_hand_choice_count")
    if isinstance(declared, bool) or not isinstance(declared, int) or declared < 0:
        problems.append(f"attempt-accounting-manual-switch-count:{declared!r}")
    else:
        if declared != manual_switch_count:
            problems.append(
                f"attempt-accounting-manual-switch-count:{declared}!=manual-switches={manual_switch_count}"
            )
        hand_count = choices.get("manual_switch_hand_choices", 0)
        if manual_switch_count > 0:
            if accounting.get("hand_choice_accounted") is not True:
                problems.append("attempt-accounting-manual-switch-not-accounted")
            if hand_count != manual_switch_count:
                problems.append(
                    "attempt-accounting-hand-choices-manual-switch-count:"
                    f"{hand_count}!={manual_switch_count}"
                )
    if not isinstance(accounting.get("hand_choice_accounted"), bool):
        problems.append("attempt-accounting-hand-choice-accounted-not-a-boolean")


def _validate_hand_choice_items(
    choices: dict, problems: list[str], text_count: int = 0
) -> None:
    """Validate the per-item hand-choice classification (T11.72.7).

    The migration keeps the original `premises` and `terminal_stitch_facts`
    arrays as historical input and adds `items`, one object per historical
    entry.  The reported `count` is the number of `still_hand_supplied` items
    plus the number of routine-specific hand-authored texts (T11.77.1) plus
    any manual execution-constructor switch hand choices (T11.118.7); when
    `items` is absent, the legacy rule
    (`count == len(premises) + len(terminal_stitch_facts) + text_count +
    manual_switch_hand_choices`) applies.
    """
    manual_count = _manual_switch_hand_choice_count(choices, problems)
    items = choices.get("items")
    if items is None:
        if "count" in choices:
            premises = choices.get("premises")
            terminal = choices.get("terminal_stitch_facts")
            if isinstance(premises, list) and isinstance(terminal, list):
                expected = len(premises) + len(terminal) + text_count + manual_count
                if choices.get("count") != expected:
                    problems.append(
                        f"hand-choices-count:{choices.get('count')!r}-is-not-{expected}"
                    )
        return
    if not isinstance(items, list):
        problems.append("hand-choices-items-not-a-list")
        return

    premises = choices.get("premises") if isinstance(choices.get("premises"), list) else []
    terminal = (
        choices.get("terminal_stitch_facts")
        if isinstance(choices.get("terminal_stitch_facts"), list)
        else []
    )
    expected_keys = {("premise", index) for index in range(len(premises))}
    expected_keys |= {
        ("terminal_stitch_fact", index) for index in range(len(terminal))
    }
    seen: set[tuple[str, int]] = set()
    still = 0
    for position, item in enumerate(items):
        if not isinstance(item, dict):
            problems.append(f"hand-choices-items[{position}]-not-an-object")
            continue
        item_id = str(item.get("id") or "").strip()
        kind = str(item.get("kind") or "").strip()
        state = str(item.get("state") or "").strip()
        evidence = str(item.get("evidence") or "").strip()
        choice = str(item.get("choice") or "").strip()
        index = item.get("index")
        if not item_id:
            problems.append(f"hand-choices-items[{position}]-id-missing")
        if kind not in HAND_CHOICE_ITEM_KINDS:
            problems.append(f"hand-choices-items[{position}]-kind:{kind!r}")
        if state not in HAND_CHOICE_STATES:
            problems.append(f"hand-choices-items[{position}]-state:{state!r}")
        elif state == "still_hand_supplied":
            still += 1
        if not choice:
            problems.append(f"hand-choices-items[{position}]-choice-missing")
        if not evidence:
            problems.append(f"hand-choices-items[{position}]-evidence-missing")
        if isinstance(index, bool) or not isinstance(index, int) or index < 0:
            problems.append(f"hand-choices-items[{position}]-index:{index!r}")
            continue
        key = (kind, index)
        if key in seen:
            problems.append(f"hand-choices-items[{position}]-duplicate:{kind}:{index}")
        else:
            seen.add(key)
        historical = premises if kind == "premise" else terminal
        if 0 <= index < len(historical):
            if choice != str(historical[index]):
                problems.append(
                    f"hand-choices-items[{item_id or position}]-choice-disagrees-with-"
                    f"{kind}[{index}]"
                )
    for kind, index in sorted(expected_keys - seen):
        problems.append(f"hand-choices-items-missing:{kind}:{index}")
    for kind, index in sorted(seen - expected_keys):
        problems.append(f"hand-choices-items-extra:{kind}:{index}")
    if "still_hand_supplied" in choices and choices.get("still_hand_supplied") != still:
        problems.append(
            f"hand-choices-still-hand-supplied:{choices.get('still_hand_supplied')!r}-is-not-{still}"
        )
    if (
        "routine_specific_hand_authored_texts" in choices
        and choices.get("routine_specific_hand_authored_texts") != text_count
    ):
        problems.append(
            "hand-choices-routine-specific-hand-authored-texts:"
            f"{choices.get('routine_specific_hand_authored_texts')!r}-is-not-{text_count}"
        )
    if "count" in choices and choices.get("count") != still + text_count + manual_count:
        problems.append(
            f"hand-choices-count:{choices.get('count')!r}-is-not-{still}+{text_count}+{manual_count}"
        )


def _validate_recomputation(recomputation, choices, problems: list[str]) -> None:
    """Validate the record of the recompute run (digests, states, count)."""
    if not isinstance(recomputation, dict):
        problems.append("recomputation-not-an-object")
        return
    for name in ("verdict_file", "answer_file"):
        if not str(recomputation.get(name) or "").strip():
            problems.append(f"recomputation-{name}-missing")
    for name in ("verdict_sha256", "answer_sha256"):
        if not is_hex64(str(recomputation.get(name) or "")):
            problems.append(f"recomputation-{name}-malformed")
    states = recomputation.get("states")
    items = choices.get("items") if isinstance(choices, dict) else None
    if not isinstance(states, dict) or any(
        state not in states for state in HAND_CHOICE_STATES
    ):
        problems.append("recomputation-states-missing")
        return
    if any(
        isinstance(states[state], bool)
        or not isinstance(states[state], int)
        or states[state] < 0
        for state in HAND_CHOICE_STATES
    ):
        problems.append("recomputation-states-not-non-negative-integers")
        return
    if isinstance(items, list) and sum(states[state] for state in HAND_CHOICE_STATES) != len(
        items
    ):
        problems.append("recomputation-states-do-not-sum-to-the-item-count")
    _entries, counted, _text_problems = _hand_authored_text_counts(
        choices if isinstance(choices, dict) else {}
    )
    text_count = len(counted)
    manual_count = 0
    if isinstance(choices, dict):
        candidate = choices.get("manual_switch_hand_choices", 0)
        if isinstance(candidate, int) and not isinstance(candidate, bool) and candidate >= 0:
            manual_count = candidate
    if isinstance(choices, dict) and choices.get("count") != (
        states["still_hand_supplied"] + text_count + manual_count
    ):
        problems.append("recomputation-count-disagrees-with-hand-choices-count")
    if recomputation.get("count") != choices.get("count"):
        problems.append("recomputation-count-disagrees-with-the-record-count")
    if (
        isinstance(recomputation.get("hand_authored_texts"), int)
        and recomputation["hand_authored_texts"] != text_count
    ):
        problems.append("recomputation-hand-authored-texts-disagree-with-the-inventory")


def validate_construction_record(record, record_path: str) -> list[str]:
    """Enforce every field of a `tekmerion.construction-record/1` document.

    Returns a list of problems (empty when valid).  The record must bind the
    task, object, statement, certificate, conclusion and method; name an
    evidence list whose files re-hash to the recorded digests; record both
    candidate answers and which one it binds; and state the hand-chosen facts.
    A record that claims independence for a non-independent method is refused
    (the withholding protocol is the only path to `yes`).
    """
    problems: list[str] = []
    if not isinstance(record, dict):
        return ["not-an-object"]
    if str(record.get("schema") or "").strip() != CONSTRUCTION_RECORD_SCHEMA:
        problems.append(f"schema:{record.get('schema')!r}")
    task = str(record.get("task") or "").strip()
    if not task:
        problems.append("task-missing")
    method = str(record.get("method") or "").strip()
    if method not in CONSTRUCTION_METHODS:
        problems.append(f"method:{method!r}")
    independent = record.get("independently_constructed")
    if not isinstance(independent, bool):
        problems.append("independently_constructed-not-a-boolean")
    emitter = record.get("emitter_reproduces")
    if not isinstance(emitter, bool):
        problems.append("emitter_reproduces-not-a-boolean")

    obj = record.get("object")
    if not isinstance(obj, dict):
        problems.append("object-missing")
        obj = {}
    if not is_hex64(str(obj.get("sha256") or "")):
        problems.append("object-sha256-malformed")

    statement = record.get("statement")
    if not isinstance(statement, dict):
        problems.append("statement-missing")
        statement = {}
    for name in ("frozen_sha256", "expected_conclusion_sha256"):
        if not is_hex64(str(statement.get(name) or "")):
            problems.append(f"statement-{name}-malformed")

    certificate = record.get("certificate")
    if not isinstance(certificate, dict):
        problems.append("certificate-missing")
        certificate = {}
    for name in ("answer_sha256", "conclusion_sha256"):
        if not is_hex64(str(certificate.get(name) or "")):
            problems.append(f"certificate-{name}-malformed")
    expected_conclusion = str(statement.get("expected_conclusion_sha256") or "")
    certificate_conclusion = str(certificate.get("conclusion_sha256") or "")
    if is_hex64(expected_conclusion) and is_hex64(certificate_conclusion):
        if expected_conclusion != certificate_conclusion:
            problems.append("certificate-conclusion-disagrees-with-expected-statement")

    sealed = record.get("sealed_verdict")
    if sealed is not None:
        if not isinstance(sealed, dict):
            problems.append("sealed-verdict-not-an-object")
            sealed = {}
        for name in ("theorem", "status"):
            if not str(sealed.get(name) or "").strip():
                problems.append(f"sealed-verdict-{name}-missing")
        sealed_digests = {}
        for name in ("answer_sha256", "conclusion_sha256", "object_sha256"):
            value = str(sealed.get(name) or "")
            if not is_hex64(value):
                problems.append(f"sealed-verdict-{name}-malformed")
            sealed_digests[name] = value
        if is_hex64(certificate_conclusion) and is_hex64(
            sealed_digests["conclusion_sha256"]
        ):
            if sealed_digests["conclusion_sha256"] != certificate_conclusion:
                problems.append("sealed-verdict-conclusion-disagrees-with-certificate")
        object_sha = str(obj.get("sha256") or "")
        if is_hex64(object_sha) and is_hex64(sealed_digests["object_sha256"]):
            if sealed_digests["object_sha256"] != object_sha:
                problems.append("sealed-verdict-object-disagrees-with-record")

    binding = record.get("answer_binding")
    if not isinstance(binding, dict):
        problems.append("answer-binding-missing")
        binding = {}
    harness_answer = str(binding.get("harness_answer_sha256") or "")
    sealed_answer = str(binding.get("sealed_verdict_answer_sha256") or "")
    if not is_hex64(harness_answer):
        problems.append("answer-binding-harness-answer-malformed")
    if not is_hex64(sealed_answer):
        problems.append("answer-binding-sealed-answer-malformed")
    binds = str(binding.get("binds") or "").strip()
    if binds not in (
        "harness_answer_sha256",
        "sealed_verdict_answer_sha256",
        "certificate",
    ):
        problems.append(f"answer-binding-binds:{binds!r}")
    elif binds in ("harness_answer_sha256", "sealed_verdict_answer_sha256"):
        if str(binding.get(binds) or "") != str(certificate.get("answer_sha256") or ""):
            problems.append("certificate-answer-does-not-match-the-bound-answer")
    else:  # binds == certificate
        if str(certificate.get("answer_sha256") or "") not in (
            harness_answer,
            sealed_answer,
        ):
            problems.append("certificate-answer-is-neither-recorded-answer")
    differ = binding.get("differ")
    if not isinstance(differ, bool) or differ != (harness_answer != sealed_answer):
        problems.append("answer-binding-differ-flag-disagrees-with-the-digests")

    evidence = record.get("evidence")
    if not isinstance(evidence, list) or not evidence:
        problems.append("evidence-missing")
        evidence = []
    receipt_seen = False
    emitter_attempt_seen = False
    for index, item in enumerate(evidence):
        if not isinstance(item, dict):
            problems.append(f"evidence[{index}]-not-an-object")
            continue
        kind = str(item.get("kind") or "").strip()
        path = str(item.get("path") or "").strip()
        claimed = str(item.get("sha256") or "").strip().lower()
        if not kind:
            problems.append(f"evidence[{index}]-kind-missing")
        if kind == "receipt":
            receipt_seen = True
        if kind == "emitter-attempt":
            emitter_attempt_seen = True
        if not path:
            problems.append(f"evidence[{index}]-path-missing")
            continue
        if not is_hex64(claimed):
            problems.append(f"evidence[{index}]-sha256-malformed:{path}")
            continue
        resolved = _resolve_construction_evidence(record_path, path)
        if not os.path.isfile(resolved):
            problems.append(f"evidence[{index}]-missing:{path}")
            continue
        actual = file_sha256(resolved)
        if actual != claimed:
            problems.append(
                f"evidence[{index}]-sha256-mismatch:{path}:claimed={claimed}:actual={actual}"
            )
    if not receipt_seen:
        problems.append("evidence-receipt-missing")
    if emitter is False and not emitter_attempt_seen:
        problems.append("emitter-reproduces-false-without-emitter-attempt-evidence")

    choices = record.get("hand_choices")
    if not isinstance(choices, dict):
        problems.append("hand-choices-missing")
    else:
        if not str(choices.get("summary") or "").strip():
            problems.append("hand-choices-summary-missing")
        for name in ("premises", "terminal_stitch_facts"):
            items = choices.get(name)
            if not isinstance(items, list) or not items:
                problems.append(f"hand-choices-{name}-missing")
        who = choices.get("chosen_by")
        if not isinstance(who, dict) or not str(who.get("as_recorded") or "").strip():
            problems.append("hand-choices-chosen-by-missing")
        if not str(choices.get("chosen_at") or "").strip():
            problems.append("hand-choices-chosen-at-missing")
        _entries, counted, text_problems = _hand_authored_text_counts(choices)
        problems.extend(text_problems)
        text_count = len(counted)
        if text_count > 0 and choices.get("count") == 0:
            problems.append(f"hand-authored-text-uncounted:{counted[0]['name']}")
        _validate_hand_choice_items(choices, problems, text_count)
        _validate_attempt_accounting(record, choices, problems)

    claims = record.get("claims")
    if not isinstance(claims, dict):
        problems.append("claims-missing")
    else:
        if not isinstance(claims.get("independently_constructed"), bool):
            problems.append("claims-independently-constructed-not-a-boolean")
        if not isinstance(claims.get("emitter_reproduced"), bool):
            problems.append("claims-emitter-reproduced-not-a-boolean")
        elif isinstance(emitter, bool) and claims.get("emitter_reproduced") is not emitter:
            problems.append(
                "claims-emitter-reproduced-disagrees-with-emitter_reproduces"
            )
        if not str(claims.get("statement") or "").strip():
            problems.append("claims-statement-missing")

    # A true reproduction claim must be tied to the sealed verdict it came from;
    # otherwise a bare flag edit could claim a reproduction with the old answer.
    if emitter is True:
        if not isinstance(record.get("sealed_verdict"), dict):
            problems.append("emitter-reproduces-true-without-sealed-verdict")
        else:
            sealed_answer = str(
                record["sealed_verdict"].get("answer_sha256") or ""
            ).strip().lower()
            certificate_answer = str(certificate.get("answer_sha256") or "").strip().lower()
            if (
                is_hex64(sealed_answer)
                and is_hex64(certificate_answer)
                and sealed_answer != certificate_answer
            ):
                problems.append(
                    "emitter-reproduces-true-sealed-answer-disagrees-with-certificate"
                )

    recomputation = record.get("recomputation")
    if recomputation is not None:
        _validate_recomputation(recomputation, choices, problems)

    agent_involvement = record.get("agent_involvement")
    if agent_involvement is not None:
        if not isinstance(agent_involvement, dict):
            problems.append("agent-involvement-not-an-object")
        else:
            for name in ("human_direction", "subagent_or_agent_assistance"):
                value = agent_involvement.get(name)
                if name not in agent_involvement:
                    problems.append(f"agent-involvement-{name}-missing")
                elif not isinstance(value, str) or not value.strip():
                    problems.append(f"agent-involvement-{name}-malformed")
            for name in ("recorded_historically", "not_recorded_historically"):
                value = agent_involvement.get(name)
                if not isinstance(value, list) or not value:
                    problems.append(f"agent-involvement-{name}-missing-or-empty")
                else:
                    for index, item in enumerate(value):
                        if not isinstance(item, str) or not item.strip():
                            problems.append(
                                f"agent-involvement-{name}[{index}]-malformed"
                            )
            for name in ("session", "model"):
                if name in agent_involvement:
                    value = agent_involvement[name]
                    if not isinstance(value, str) or not value.strip():
                        problems.append(f"agent-involvement-{name}-malformed")

    _validate_evidence_bundle(record, record_path, problems)

    # A record may say "other than no" only for an independent-synthesis claim;
    # that claim is still decided by the withholding protocol, never by the
    # record alone.
    if independent is True and method != "independent-synthesis":
        problems.append("independence-claimed-with-non-independent-method")
    return problems


def load_construction_records(directory: str = CONSTRUCTION_RECORDS):
    """Read and validate every construction record in a directory.

    Returns `(by_task, problems)`.  `by_task` maps a task to
    `{record, path, sha256}` only for a record that validates; an invalid record
    is listed and never used, so a broken record cannot silently change a
    dimension.
    """
    by_task: dict[str, dict] = {}
    problems: list[tuple[str, str]] = []
    if not directory:
        return by_task, problems
    if not os.path.isdir(directory):
        problems.append((directory, "construction-records-directory-missing"))
        return by_task, problems
    for name in sorted(os.listdir(directory)):
        if not name.endswith(".json") or name == "schema.json":
            continue
        path = os.path.join(directory, name)
        try:
            with open(path, "rb") as handle:
                data = handle.read()
        except OSError as exc:
            problems.append((name, f"unreadable:{exc}"))
            continue
        try:
            record = json.loads(data)
        except json.JSONDecodeError as exc:
            problems.append((name, f"invalid-json:{exc}"))
            continue
        issues = validate_construction_record(record, path)
        if issues:
            problems.append((name, ";".join(issues)))
            continue
        task = str(record["task"]).strip()
        if task in by_task:
            problems.append((name, f"duplicate-construction-record:{task}"))
            continue
        by_task[task] = {
            "record": record,
            "path": _repo_relative(path),
            "sha256": hashlib.sha256(data).hexdigest(),
        }
    return by_task, problems


def construction_record_binding_problem(
    entry: dict, artifact_bindings: dict, expected: dict
) -> str:
    """Cross-check a record against the committed binding tables.

    A record is evidence only while its object, statement and conclusion agree
    with the independent bindings the table already uses.  It never overrides
    them.
    """
    record = entry["record"]
    task = str(record["task"]).strip()
    artifact_row = artifact_bindings.get(task)
    if not artifact_row:
        return "no-artifact-binding-row"
    recorded_object = str(artifact_row.get("object_sha256") or "").strip().lower()
    if recorded_object != str(record["object"]["sha256"]).strip().lower():
        return "object-sha256-disagrees-with-artifact-bindings"
    expected_row = expected.get(task)
    if not expected_row:
        return "no-expected-statement-row"
    recorded_conclusion = (
        str(expected_row.get("expected_statement_sha256") or "").strip().lower()
    )
    if recorded_conclusion != str(
        record["statement"]["expected_conclusion_sha256"]
    ).strip().lower():
        return "conclusion-disagrees-with-expected-statements"
    return ""


def _construction_evidence_paths(entry: dict, kind: str) -> list[str]:
    items = entry["record"].get("evidence") or []
    return [
        str(item.get("path"))
        for item in items
        if isinstance(item, dict) and item.get("kind") == kind
    ]


def check_construction_record(path: str, protocol_path: str = WITHHOLDING_PROTOCOL) -> int:
    """`--check-construction-record`: validate one record and derive its cells.

    Prints the bound fields and the two dimensions the record selects
    (`independently_constructed`, `currently_reproducible`).  A record whose
    evidence bytes do not re-hash, whose digests disagree, or which claims
    independence for a non-independent method is refused (rc=1).
    """
    try:
        with open(path, "rb") as handle:
            data = handle.read()
    except OSError as exc:
        print(f"construction_record {path}")
        print("refused 1")
        print(f"  refuse unreadable: {exc}")
        return 2
    try:
        record = json.loads(data)
    except json.JSONDecodeError as exc:
        print(f"construction_record {path}")
        print("refused 1")
        print(f"  refuse invalid-json: {exc}")
        return 2
    issues = validate_construction_record(record, path)
    task = str((record or {}).get("task") or "?").strip() if isinstance(record, dict) else "?"
    print(f"construction_record {task}")
    print(f"  path {_repo_relative(path)}")
    print(f"  sha256 {hashlib.sha256(data).hexdigest()}")
    if issues:
        print("refused 1")
        for issue in issues:
            print(f"  refuse {issue}")
        return 1
    entry = {
        "record": record,
        "path": _repo_relative(path),
        "sha256": hashlib.sha256(data).hexdigest(),
    }
    protocol = load_json(protocol_path) if os.path.exists(protocol_path) else {}
    independent, independent_reason = independence_dimension(
        task, {}, protocol, protocol_path, construction_entry=entry
    )
    audit_doc = load_json(AUDIT) if os.path.exists(AUDIT) else {"tasks": []}
    audit_row = next(
        (
            item
            for item in audit_doc.get("tasks", [])
            if isinstance(item, dict) and str(item.get("task")) == task
        ),
        None,
    )
    reproducible, reproducible_reason = current_emission_dimension(
        task, audit_row, {}, {}, construction_entry=entry
    )
    binding = record["answer_binding"]
    print(f"  method {record['method']}")
    print(f"  object_sha256 {record['object']['sha256']}")
    print(f"  statement_frozen_sha256 {record['statement']['frozen_sha256']}")
    print(
        "  expected_conclusion_sha256 "
        + record["statement"]["expected_conclusion_sha256"]
    )
    print(f"  answer_sha256 {record['certificate']['answer_sha256']}")
    print(f"  conclusion_sha256 {record['certificate']['conclusion_sha256']}")
    print(
        "  answer_binding differs="
        + ("true" if binding["differ"] else "false")
        + " binds="
        + str(binding["binds"])
    )
    print(f"  emitter_reproduces "
        + ("yes" if record["emitter_reproduces"] else "no"))
    bundle = record.get("evidence_bundle")
    if isinstance(bundle, dict):
        print(
            f"  evidence_bundle {bundle.get('root')}/{bundle.get('manifest')} "
            f"sha256={bundle.get('manifest_sha256')} "
            f"files={len(bundle.get('files') or [])}"
        )
    print(f"  independently_constructed {independent} {independent_reason}")
    print(f"  currently_reproducible {reproducible} {reproducible_reason}")
    choices = record["hand_choices"]
    items = choices.get("items")
    if isinstance(items, list):
        counts = {
            state: sum(1 for item in items if item.get("state") == state)
            for state in HAND_CHOICE_STATES
        }
        entries, counted_texts, _text_problems = _hand_authored_text_counts(choices)
        print(f"  hand_choices_count {choices.get('count')}")
        print(
            "  hand_choices_items "
            + str(len(items))
            + f" derived={counts['derived']}"
            + f" no_longer_needed={counts['no_longer_needed']}"
            + f" still_hand_supplied={counts['still_hand_supplied']}"
        )
        print(
            "  hand_authored_texts "
            + str(len(entries))
            + f" routine_specific={len(counted_texts)}"
        )
        for entry in entries:
            print(
                "    hand_authored_text "
                f"{entry.get('name')} kind={entry.get('kind')} "
                f"source={entry.get('source')} lines={entry.get('lines')} "
                f"keyed_on={entry.get('keyed_on')} "
                f"routine_specific={str(entry.get('routine_specific')).lower()}"
            )
    print(f"  hand_premises {len(choices['premises'])}")
    print(
        "  hand_terminal_stitch_facts "
        + str(len(choices["terminal_stitch_facts"]))
    )
    manual_switches = choices.get("manual_switch_hand_choices", 0)
    if manual_switches:
        print(f"  hand_manual_switch_choices {manual_switches}")
    accounting = record.get("attempt_accounting")
    if isinstance(accounting, dict):
        print(
            "  attempt_accounting "
            f"attempts={len(accounting.get('attempts') or [])} "
            f"manual_switch_hand_choice_count={accounting.get('manual_switch_hand_choice_count')} "
            f"hand_choice_accounted={str(accounting.get('hand_choice_accounted')).lower()}"
        )
    print("admitted 1")
    return 0


# ---------------------------------------------------------------------------
# T11.72.7 / XCII.439: recompute a construction record from evidence
# ---------------------------------------------------------------------------

CLASSIFICATION_ROW_RE = re.compile(
    r"^\|\s*([PT]\d+)\s*\|(.*?)\|(.*?)\|(.*?)\|\s*$", re.MULTILINE
)
MARKER_RE = re.compile(r"`([^`]+)`")


def _atomic_write_text(path: str, text: str) -> None:
    directory = os.path.dirname(os.path.abspath(path)) or "."
    descriptor, temporary = tempfile.mkstemp(
        prefix=".recompute-", suffix=".tmp", dir=directory
    )
    try:
        with os.fdopen(descriptor, "w", encoding="utf-8", newline="") as handle:
            handle.write(text)
        os.replace(temporary, path)
    except Exception:
        try:
            os.unlink(temporary)
        except OSError:
            pass
        raise


def _atomic_write_json(path: str, document) -> None:
    _atomic_write_text(
        path, json.dumps(document, indent=2, ensure_ascii=False) + "\n"
    )


def _atomic_write_csv(path: str, header: list[str], rows: list[list]) -> None:
    import io

    buffer = io.StringIO()
    writer = csv.writer(buffer)
    writer.writerow(header)
    writer.writerows(rows)
    _atomic_write_text(path, buffer.getvalue())


def _parse_checked_verdict_file(path: str):
    """Return the last `CheckedVerdict` event in a supplied verdict file."""
    with open(path, "r", encoding="utf-8", errors="replace") as handle:
        text = handle.read()
    event = parse_adjudication_event(text)
    if event is None:
        raise ValueError(f"verdict:no-checked-verdict:{_repo_relative(path)}")
    return event


def _mask_ids(value) -> list[int]:
    return [int(found) for found in re.findall(r"\d+", str(value or ""))]


def _strip_markdown(text: str) -> str:
    text = re.sub(r"\*\*(.*?)\*\*", r"\1", text.strip())
    return text.replace("`", "").strip()


def _parse_hand_choice_classification(
    path: str, task: str, premises: list, terminal: list
):
    """Parse the per-item classification from a receipt table or a JSON file.

    The receipt is the XCII.438 §7.2 table: `| id | old choice | recomputation |
    evidence pointer |`.  A JSON classification may carry the same rows as
    `{"items": [{"id", "state", "evidence"}, ...]}`.  The state words are the
    receipt's; the tool never maps an unknown state to a count.
    """
    with open(path, "r", encoding="utf-8", errors="replace") as handle:
        text = handle.read()
    if path.lower().endswith(".json"):
        try:
            document = json.loads(text)
        except json.JSONDecodeError as exc:
            raise ValueError(f"classification:invalid-json:{exc}") from exc
        raw_rows = document.get("items") if isinstance(document, dict) else None
        if not isinstance(raw_rows, list):
            raise ValueError("classification:json-no-items")
        rows = []
        for raw in raw_rows:
            if not isinstance(raw, dict):
                raise ValueError("classification:json-item-not-an-object")
            rows.append(
                {
                    "id": raw.get("id"),
                    "state": raw.get("state"),
                    "evidence": raw.get("evidence"),
                }
            )
    else:
        if task and task not in text:
            raise ValueError(f"classification:receipt-does-not-name-task:{task}")
        rows = []
        for match in CLASSIFICATION_ROW_RE.finditer(text):
            ident = match.group(1).strip().upper()
            state_text = _strip_markdown(match.group(3)).lower()
            if "no longer needed" in state_text:
                state = "no_longer_needed"
            elif "derived" in state_text:
                state = "derived"
            elif "still hand" in state_text:
                state = "still_hand_supplied"
            else:
                raise ValueError(
                    f"classification:unknown-state:{ident}:{state_text!r}"
                )
            rows.append(
                {
                    "id": ident,
                    "state": state,
                    "evidence": match.group(4).strip(),
                    "receipt_choice": _strip_markdown(match.group(2)),
                }
            )
    if not rows:
        raise ValueError(f"classification:no-items:{_repo_relative(path)}")

    items = []
    seen = set()
    for row in rows:
        ident = str(row.get("id") or "").strip().upper()
        if not ident:
            raise ValueError("classification:item-id-missing")
        if ident in seen:
            raise ValueError(f"classification:duplicate-item:{ident}")
        seen.add(ident)
        premise = re.fullmatch(r"P(\d+)", ident)
        terminal_fact = re.fullmatch(r"T(\d+)", ident)
        if premise:
            kind, index, historical = "premise", int(premise.group(1)), premises
        elif terminal_fact:
            kind = "terminal_stitch_fact"
            index, historical = int(terminal_fact.group(1)) - 1, terminal
        else:
            raise ValueError(f"classification:unknown-item-id:{ident}")
        if index < 0 or index >= len(historical):
            raise ValueError(f"classification:index-out-of-range:{ident}")
        state = str(row.get("state") or "").strip()
        if state not in HAND_CHOICE_STATES:
            raise ValueError(f"classification:unknown-state:{ident}:{state!r}")
        evidence = str(row.get("evidence") or "").strip()
        if not evidence:
            raise ValueError(f"classification:evidence-missing:{ident}")
        item = {
            "id": ident,
            "kind": kind,
            "index": index,
            "choice": historical[index],
            "state": state,
            "evidence": evidence,
        }
        if "receipt_choice" in row:
            item["receipt_choice"] = row["receipt_choice"]
        items.append(item)

    expected = {("premise", index) for index in range(len(premises))}
    expected |= {
        ("terminal_stitch_fact", index) for index in range(len(terminal))
    }
    got = {(item["kind"], item["index"]) for item in items}
    missing = sorted(expected - got)
    extra = sorted(got - expected)
    if missing:
        raise ValueError(f"classification:missing-items:{missing}")
    if extra:
        raise ValueError(f"classification:extra-items:{extra}")
    items.sort(key=lambda item: (0 if item["kind"] == "premise" else 1, item["index"]))
    return items


def _answer_markers(evidence: str, answer_text: str):
    """The backticked lemma/fact names in an evidence pointer, split by presence."""
    tokens = []
    for token in MARKER_RE.findall(evidence or ""):
        token = token.strip()
        if token and token not in tokens:
            tokens.append(token)
    present = [token for token in tokens if token in answer_text]
    absent = [token for token in tokens if token not in answer_text]
    return present, absent


def _find_classification_receipt(record: dict, record_path: str):
    """Find exactly one receipt in the record's evidence with an item table."""
    candidates = []
    for item in record.get("evidence") or []:
        if not isinstance(item, dict) or item.get("kind") != "receipt":
            continue
        path = str(item.get("path") or "").strip()
        if not path:
            continue
        resolved = _resolve_construction_evidence(record_path, path)
        try:
            with open(resolved, "r", encoding="utf-8", errors="replace") as handle:
                text = handle.read()
        except OSError:
            continue
        if CLASSIFICATION_ROW_RE.search(text):
            candidates.append(resolved)
    return candidates[0] if len(candidates) == 1 else None


def _hand_authored_text_inventory(answer_text: str) -> list[dict]:
    """Return the hand-authored texts the emitter applied to this answer.

    XCII.438 compiled `PASS_CLOSE_TACTIC` into the x86 emitter and the emitter
    splices it only for the decoded `VarArith::Madd` form (T11.77.1).  The
    emitted answer carries the closing's markers, so the inventory is
    evidence-driven: if the closing is absent from the answer, no entry is
    emitted.  The source line counts are pinned to the committed sources; a
    changed source refuses until the inventory is re-receipted.

    T11.103.8 / T11.104.16: the routine-independent arithmetic lemmas live in
    `pass_close_primitives.rs`.  `PASS_CLOSE_TACTIC` records only the remaining
    routine-specific wrapper region (lines PASS_CLOSE_LINE_START..END), and the
    extracted primitives are a separate `kind=text` entry with
    `routine_specific=false`: they are documented honestly, are not claimed to
    be independently derived, and do not add to the routine-specific count.
    """
    for source, expected_lines, label in (
        (PASS_CLOSE_SOURCE, PASS_CLOSE_LINES, "hand-authored-text-source"),
        (
            PASS_CLOSE_PRIMITIVES_SOURCE,
            PASS_CLOSE_PRIMITIVES_SOURCE_LINES,
            "hand-authored-primitives-source",
        ),
    ):
        source_path = os.path.join(ROOT, source)
        if not os.path.isfile(source_path):
            raise ValueError(f"{label}-missing:{source}")
        with open(source_path, "rb") as handle:
            lines = sum(1 for _ in handle)
        if lines != expected_lines:
            raise ValueError(
                f"{label}-lines-mismatch:{source}:{lines}!={expected_lines}"
            )
    if "MADD_PASS_CARRIES" not in answer_text or "findshape" not in answer_text:
        return []

    def decision(
        name: str,
        source: str,
        part_of: str,
        line_start: int,
        line_end: int,
        evidence: str,
    ) -> dict:
        return {
            "name": name,
            "kind": "decision",
            "part_of": part_of,
            "source": source,
            "lines": line_end - line_start + 1,
            "line_start": line_start,
            "line_end": line_end,
            "keyed_on": "VarArith::Madd",
            "routine_specific": True,
            "independently_derived": False,
            "used_by_emitter": True,
            "emit_condition": PASS_CLOSE_EMIT_CONDITION,
            "evidence": [evidence],
        }

    return [
        {
            "name": "PASS_CLOSE_TACTIC",
            "kind": "text",
            "source": PASS_CLOSE_SOURCE,
            "lines": PASS_CLOSE_LINE_END - PASS_CLOSE_LINE_START + 1,
            "line_start": PASS_CLOSE_LINE_START,
            "line_end": PASS_CLOSE_LINE_END,
            "keyed_on": "VarArith::Madd",
            "routine_specific": True,
            "independently_derived": False,
            "used_by_emitter": True,
            "emit_condition": PASS_CLOSE_EMIT_CONDITION,
            "evidence": [PASS_CLOSE_SOURCE, PASS_CLOSE_EMIT_CONDITION],
        },
        {
            "name": "PASS_CLOSE_PRIMITIVES",
            "kind": "text",
            "source": PASS_CLOSE_PRIMITIVES_SOURCE,
            "lines": (
                PASS_CLOSE_PRIMITIVES_LINE_END
                - PASS_CLOSE_PRIMITIVES_LINE_START
                + 1
            ),
            "line_start": PASS_CLOSE_PRIMITIVES_LINE_START,
            "line_end": PASS_CLOSE_PRIMITIVES_LINE_END,
            "keyed_on": "reusable",
            "routine_specific": False,
            "independently_derived": False,
            "used_by_emitter": True,
            "emit_condition": PASS_CLOSE_EMIT_CONDITION,
            "evidence": [
                PASS_CLOSE_PRIMITIVES_SOURCE,
                PASS_CLOSE_EMIT_CONDITION,
            ],
        },
        decision(
            "PASS_CLOSE_SHAPE_SELECTORS",
            PASS_CLOSE_SOURCE,
            "PASS_CLOSE_TACTIC",
            110,
            163,
            f"{PASS_CLOSE_SOURCE}:110-163 (findshape and the shape predicates)",
        ),
        decision(
            "PASS_CLOSE_WORD_P64",
            PASS_CLOSE_PRIMITIVES_SOURCE,
            "PASS_CLOSE_PRIMITIVES",
            350,
            363,
            f"{PASS_CLOSE_PRIMITIVES_SOURCE}:350-363 (WORD_P64 primitive)",
        ),
        decision(
            "PASS_CLOSE_LHAND_RAND",
            PASS_CLOSE_SOURCE,
            "PASS_CLOSE_TACTIC",
            101,
            106,
            f"{PASS_CLOSE_SOURCE}:101-106 (lhand/rand term extraction)",
        ),
        {
            "name": "PASS_CLOSE_W_TO_BW_RENAME",
            "kind": "decision",
            "part_of": "PASS_CLOSE_TACTIC",
            "source": PASS_CLOSE_SOURCE,
            "lines": 2,
            "keyed_on": "VarArith::Madd",
            "routine_specific": True,
            "independently_derived": False,
            "used_by_emitter": True,
            "emit_condition": PASS_CLOSE_EMIT_CONDITION,
            "evidence": [
                f"{PASS_CLOSE_SOURCE}:67,269 (goal variable w; read base bw)"
            ],
        },
        decision(
            "PASS_CLOSE_NSUM_BRIDGE",
            PASS_CLOSE_SOURCE,
            "PASS_CLOSE_TACTIC",
            300,
            309,
            f"{PASS_CLOSE_SOURCE}:300-309 (nsum bridge)",
        ),
    ]


def _regenerate_hand_choices_ledger(directory: str, out_path: str) -> None:
    header = [
        "task",
        "emitter_reproduces",
        "count",
        "historical_premises",
        "historical_terminal_stitch_facts",
        "derived",
        "no_longer_needed",
        "still_hand_supplied",
        "routine_specific_hand_authored_texts",
        "item_count",
        "record_sha256",
    ]
    rows = []
    for name in sorted(os.listdir(directory)):
        if not name.endswith(".json") or name == "schema.json":
            continue
        path = os.path.join(directory, name)
        with open(path, "rb") as handle:
            data = handle.read()
        try:
            record = json.loads(data)
        except json.JSONDecodeError:
            continue
        choices = record.get("hand_choices")
        if not isinstance(choices, dict):
            continue
        items = choices.get("items")
        _entries, counted, _text_problems = _hand_authored_text_counts(choices)
        if isinstance(items, list):
            counts = {
                state: sum(1 for item in items if item.get("state") == state)
                for state in HAND_CHOICE_STATES
            }
            item_count = len(items)
            count = choices.get("count")
        else:
            counts = {state: 0 for state in HAND_CHOICE_STATES}
            item_count = ""
            count = choices.get("count")
        rows.append(
            [
                str(record.get("task") or ""),
                str(record.get("emitter_reproduces")).lower(),
                count,
                len(choices.get("premises") or []),
                len(choices.get("terminal_stitch_facts") or []),
                counts["derived"],
                counts["no_longer_needed"],
                counts["still_hand_supplied"],
                len(counted),
                item_count,
                hashlib.sha256(data).hexdigest(),
            ]
        )
    _atomic_write_csv(out_path, header, rows)


def _update_evidence_dimensions_row(record_path: str, out_path: str) -> tuple[str, str, str]:
    """Regenerate the record's row in the evidence-dimension table.

    Only the two cells a construction record can select are recomputed: the
    exact-audited-answer reproduction cell and independence.  Every other row
    is left byte-identical, so a run does not rewrite an unrelated emitter
    census.  Returns `(task, before_reproducible, after_reproducible)`.
    """
    with open(record_path, "rb") as handle:
        data = handle.read()
    record = json.loads(data)
    task = str(record.get("task") or "").strip()
    entry = {
        "record": record,
        "path": _repo_relative(record_path),
        "sha256": hashlib.sha256(data).hexdigest(),
    }
    with open(out_path, "r", encoding="utf-8", newline="") as handle:
        reader = csv.DictReader(handle)
        fieldnames = list(reader.fieldnames or [])
        rows = list(reader)
    target = next((row for row in rows if row.get("task") == task), None)
    if target is None:
        raise ValueError(f"ledger:no-row-for-task:{task}")

    audit_doc = load_json(AUDIT) if os.path.exists(AUDIT) else {"tasks": []}
    audit = {
        str(item.get("task")): item
        for item in audit_doc.get("tasks", [])
        if isinstance(item, dict)
    }
    emission = load_csv_map(CURRENT_EMISSION)
    protocol = load_json(WITHHOLDING_PROTOCOL) if os.path.exists(WITHHOLDING_PROTOCOL) else {}
    emitter_cache = emitter_cache_for({task})

    before = (target.get("currently_reproducible") or "").strip()
    before_independent = (target.get("independently_constructed") or "").strip()
    reproducible, reproducible_reason = current_emission_dimension(
        task, audit.get(task), emission, emitter_cache, entry
    )
    independent, independent_reason = independence_dimension(
        task, {}, protocol, construction_entry=entry
    )
    target["currently_reproducible"] = reproducible
    target["currently_reproducible_reason"] = reproducible_reason
    target["independently_constructed"] = independent
    target["independently_constructed_reason"] = independent_reason

    # A changed cell is data: record the difference and its policy, exactly as
    # the full generator does.  An unchanged value leaves the column alone.
    differences = []
    raw = (target.get("policy_differences") or "").strip()
    if raw:
        try:
            parsed = json.loads(raw)
            if isinstance(parsed, list):
                differences = parsed
        except json.JSONDecodeError:
            differences = []
    for dimension, old, new, reason in (
        ("currently_reproducible", before, reproducible, reproducible_reason),
        (
            "independently_constructed",
            before_independent,
            independent,
            independent_reason,
        ),
    ):
        if not old or old == new:
            continue
        policy = DIMENSION_POLICIES[dimension]
        differences = [
            item
            for item in differences
            if not (isinstance(item, dict) and item.get("dimension") == dimension)
        ]
        differences.append(
            {
                "dimension": dimension,
                "committed": old,
                "regenerated": new,
                "policy": policy,
                "authoritative_reason": "",
                "generated_reason": reason,
                "note": POLICY_NOTES.get(policy, ""),
                "regression": negative_preservation_violation(old, new),
            }
        )
    target["policy_differences"] = (
        json.dumps(differences, sort_keys=True, separators=(",", ":"))
        if differences
        else ""
    )

    _atomic_write_csv(
        out_path,
        fieldnames,
        [[row.get(name, "") for name in fieldnames] for row in rows],
    )
    return task, before, reproducible


def recompute_construction_record(
    path: str,
    verdict_path: str,
    answer_path: str,
    classification_path: str | None = None,
    *,
    evidence_dimensions_out: str | None = None,
    hand_choices_out: str | None = None,
    attach_evidence: tuple[str, str] | None = None,
    retire_evidence: tuple[str, str, str] | None = None,
) -> int:
    """`--recompute-construction-record PATH`: rewrite a record from evidence.

    The sealed verdict and the emitter-only answer are mandatory and are
    checked before anything is written: the `CheckedVerdict` conclusion must
    equal the record's expected conclusion and its `answer_sha256` must equal
    the sha256 of the supplied answer.  A mismatch is refused by name and the
    record is left byte-identical.

    The per-item classification is read from the receipt named by
    `--classification` (the XCII.438 §7.2 table) or a JSON equivalent; when it
    is omitted, an existing `hand_choices.items` array or exactly one receipt
    in the record's evidence carrying the table is used.  `hand_choices.count`
    is recomputed as the number of `still_hand_supplied` items.  Derived items
    must name at least one emitted lemma/fact that occurs in the answer text.
    The record is written atomically, the construction `hand-choices.csv`
    ledger is regenerated, and the record's row in `evidence-dimensions.csv` is
    regenerated (the other rows are left untouched).

    `--attach-evidence DIR MANIFEST` (T11.77.3) adds an `evidence_bundle`
    block.  Every file named by the manifest is re-hashed and re-sized, and the
    manifest's object/statement/conclusion/answer anchors must equal the
    record's own digests; any mismatch refuses by name.  An existing block is
    dropped when no bundle is attached, so a recompute can never leave a stale
    bundle behind.

    `--retire-evidence PATH --replacement PATH --reason TEXT` (XCII.479)
    retires one evidence entry whose recorded `path` equals PATH and replaces it
    in place with an `observation` entry pointing at REPLACEMENT, carrying
    REPLACEMENT's recomputed sha256 and TEXT as the entry's `role`.  It refuses
    (rc=2, record byte-identical) when PATH is not an evidence entry of the
    record, when REPLACEMENT is missing or unreadable, or when TEXT is empty.
    This is the general way to supersede stale evidence: the replacement bytes
    are hashed here, never typed, and the rest of the evidence list is
    preserved.
    """
    try:
        with open(path, "rb") as handle:
            raw = handle.read()
    except OSError as exc:
        print(f"recompute: refused unreadable-record: {exc}")
        return 2
    try:
        record = json.loads(raw)
    except json.JSONDecodeError as exc:
        print(f"recompute: refused invalid-json: {exc}")
        return 2
    if not isinstance(record, dict):
        print("recompute: refused record:not-an-object")
        return 2
    task = str(record.get("task") or "").strip()

    try:
        verdict = _parse_checked_verdict_file(verdict_path)
    except (OSError, ValueError) as exc:
        print(f"recompute: refused {exc}")
        return 1
    try:
        with open(answer_path, "rb") as handle:
            answer_bytes = handle.read()
    except OSError as exc:
        print(f"recompute: refused answer-unreadable: {exc}")
        return 2
    answer_sha = hashlib.sha256(answer_bytes).hexdigest()

    statement = record.get("statement") if isinstance(record.get("statement"), dict) else {}
    certificate = (
        record.get("certificate") if isinstance(record.get("certificate"), dict) else {}
    )
    expected_conclusion = str(
        statement.get("expected_conclusion_sha256") or ""
    ).strip().lower()
    verdict_conclusion = str(verdict.get("conclusion_sha256") or "").strip().lower()
    verdict_answer = str(verdict.get("answer_sha256") or "").strip().lower()
    if not is_hex64(verdict_conclusion):
        print("recompute: refused verdict:conclusion-malformed")
        return 1
    if verdict_conclusion != expected_conclusion:
        print(
            "recompute: refused verdict:conclusion-mismatch:"
            f"verdict={verdict_conclusion}:record={expected_conclusion}"
        )
        return 1
    if not is_hex64(verdict_answer):
        print("recompute: refused verdict:answer-malformed")
        return 1
    if verdict_answer != answer_sha:
        print(
            "recompute: refused verdict:answer-mismatch:"
            f"verdict={verdict_answer}:answer={answer_sha}"
        )
        return 1
    certificate_conclusion = str(certificate.get("conclusion_sha256") or "").strip().lower()
    if certificate_conclusion != expected_conclusion:
        print("recompute: refused record:certificate-conclusion-disagrees-with-expected")
        return 1
    record_object = str((record.get("object") or {}).get("sha256") or "").strip().lower()
    verdict_object = str(verdict.get("object_sha256") or "").strip().lower()
    if is_hex64(verdict_object) and is_hex64(record_object) and verdict_object != record_object:
        print(
            "recompute: refused verdict:object-mismatch:"
            f"verdict={verdict_object}:record={record_object}"
        )
        return 1

    choices = record.get("hand_choices")
    if not isinstance(choices, dict):
        print("recompute: refused record:hand-choices-missing")
        return 1
    premises = choices.get("premises")
    terminal = choices.get("terminal_stitch_facts")
    if not isinstance(premises, list) or not isinstance(terminal, list):
        print("recompute: refused record:hand-choices-arrays-missing")
        return 1

    source = {"path": "", "sha256": ""}
    items = choices.get("items")
    if classification_path is not None:
        try:
            items = _parse_hand_choice_classification(
                classification_path, task, premises, terminal
            )
        except (OSError, json.JSONDecodeError, ValueError) as exc:
            print(f"recompute: refused {exc}")
            return 1
        source = {
            "path": _repo_relative(classification_path),
            "sha256": file_sha256(classification_path),
        }
    elif not (isinstance(items, list) and items):
        candidate = _find_classification_receipt(record, path)
        if candidate is None:
            print("recompute: refused classification:no-classification-source")
            return 1
        try:
            items = _parse_hand_choice_classification(candidate, task, premises, terminal)
        except (OSError, json.JSONDecodeError, ValueError) as exc:
            print(f"recompute: refused {exc}")
            return 1
        source = {"path": _repo_relative(candidate), "sha256": file_sha256(candidate)}
    if not isinstance(items, list) or not items:
        print("recompute: refused classification:no-items")
        return 1

    answer_text = answer_bytes.decode("utf-8", errors="replace")
    for item in items:
        present, absent = _answer_markers(str(item.get("evidence") or ""), answer_text)
        item["markers"] = {"present": present, "absent": absent}
        if item.get("state") == "derived" and not present:
            print(
                "recompute: refused classification:derived-evidence-not-in-answer:"
                + str(item.get("id"))
            )
            return 1
    counts = {
        state: sum(1 for item in items if item.get("state") == state)
        for state in HAND_CHOICE_STATES
    }
    still_count = counts["still_hand_supplied"]
    if sum(counts.values()) != len(items):
        print("recompute: refused classification:unclassified-item")
        return 1
    try:
        hand_authored_texts = _hand_authored_text_inventory(answer_text)
    except (OSError, ValueError) as exc:
        print(f"recompute: refused {exc}")
        return 1
    _entries, counted_texts, text_problems = _hand_authored_text_counts(
        {"hand_authored_texts": hand_authored_texts}
    )
    if text_problems:
        for problem in text_problems:
            print(f"recompute: refused {problem}")
        return 1
    text_count = len(counted_texts)
    manual_count = 0
    raw_manual = choices.get("manual_switch_hand_choices", 0)
    if isinstance(raw_manual, int) and not isinstance(raw_manual, bool) and raw_manual >= 0:
        manual_count = raw_manual
    else:
        print(f"recompute: refused manual_switch_hand_choices:{raw_manual!r}")
        return 1
    count = still_count + text_count + manual_count

    previous = {
        "emitter_reproduces": record.get("emitter_reproduces"),
        "hand_choices_count": choices.get("count"),
        "certificate_answer_sha256": certificate.get("answer_sha256"),
    }
    existing_recomputation = record.get("recomputation")
    if isinstance(existing_recomputation, dict) and isinstance(
        existing_recomputation.get("previous"), dict
    ):
        # The first recompute records the pre-recompute state (XCII.439).
        # Later recomputes keep that historical `previous` rather than
        # chaining their own state into it.
        previous = existing_recomputation["previous"]

    new = copy.deepcopy(record)
    new["emitter_reproduces"] = True
    new["independently_constructed"] = False

    new_certificate = dict(certificate)
    new_certificate["answer_sha256"] = answer_sha
    new_certificate["conclusion_sha256"] = expected_conclusion
    new_certificate["answer_source"] = (
        f"the emitter-only answer {_repo_relative(answer_path)} (sha256 {answer_sha}), "
        "sealed by the XCII.438 CheckedVerdict"
    )
    new["certificate"] = new_certificate

    previous_sealed = (
        record.get("sealed_verdict")
        if isinstance(record.get("sealed_verdict"), dict)
        else {}
    )
    new_sealed = {
        "theorem": str(verdict.get("theorem") or ""),
        "status": "CHECKED",
        "hyp": int(str(verdict.get("hyp") or "0")),
        "frees": int(str(verdict.get("frees") or "0")),
        "axiom_mask": _mask_ids(verdict.get("axiom_mask")),
        "answer_sha256": verdict_answer,
        "conclusion_sha256": verdict_conclusion,
        "object_sha256": verdict_object or record_object,
        "source": "research/receipts/xcii438-emitter-closing.md",
    }
    # The CheckedVerdict line does not carry the kernel/adjudicator exit codes;
    # the sealed run records them separately.  Preserve the recorded codes when
    # the supplied verdict file does not repeat them.
    for name, source_name in (
        ("kernel_rc", "kernel_exit"),
        ("adjudicator_rc", "adjudicator_exit"),
    ):
        if verdict.get(source_name) is not None:
            new_sealed[name] = int(verdict[source_name])
        elif previous_sealed.get(name) is not None:
            new_sealed[name] = previous_sealed[name]
    new["sealed_verdict"] = new_sealed

    binding = dict(record.get("answer_binding") or {})
    harness_answer = str(binding.get("harness_answer_sha256") or "").strip().lower()
    if not is_hex64(harness_answer):
        harness_answer = str(certificate.get("answer_sha256") or "").strip().lower()
    binding["harness_answer_sha256"] = harness_answer
    binding["sealed_verdict_answer_sha256"] = answer_sha
    binding["emitter_answer_sha256"] = answer_sha
    binding["differ"] = harness_answer != answer_sha
    binding["binds"] = "sealed_verdict_answer_sha256"
    binding["note"] = (
        "The historical harness answer and the XCII.438 emitter-only answer are both "
        "recorded; the certificate binds the sealed verdict's answer, which is the "
        "sha256 of the supplied emitter answer. They differ, so `differ` is true; no "
        "reader has to infer which answer the record is about."
    )
    new["answer_binding"] = binding

    evidence = list(record.get("evidence") or [])
    receipt_rel = "research/receipts/xcii438-emitter-closing.md"
    receipt_sha = file_sha256(os.path.join(ROOT, receipt_rel))
    receipt_entry = next(
        (
            item
            for item in evidence
            if isinstance(item, dict) and item.get("path") == receipt_rel
        ),
        None,
    )
    if receipt_entry is None:
        evidence.append(
            {
                "kind": "receipt",
                "path": receipt_rel,
                "sha256": receipt_sha,
                "role": (
                    "the sealed emitter-only CheckedVerdict and the item-by-item "
                    "hand-choice recomputation (XCII.438)"
                ),
            }
        )
    else:
        # The receipt is append-only and may be corrected by an erratum; the
        # recompute is what keeps the record's cited digest current.
        receipt_entry["sha256"] = receipt_sha
    for item in evidence:
        if isinstance(item, dict) and item.get("path") == (
            "research/receipts/xcii405-madd-emitter.md"
        ):
            item["role"] = (
                "historical: before XCII.438 the live emitter's candidate returned no "
                "CheckedVerdict; superseded by XCII.438 for the reproduction claim"
            )
    if retire_evidence is not None:
        retire_path, replacement_path, retire_reason = retire_evidence
        if not str(retire_reason or "").strip():
            print("recompute: refused retire-evidence:reason-missing")
            return 2
        target = os.path.normpath(str(retire_path))
        replacement_rel = _repo_relative(replacement_path)
        index = next(
            (
                position
                for position, item in enumerate(evidence)
                if isinstance(item, dict)
                and os.path.normpath(str(item.get("path") or "")) == target
            ),
            None,
        )
        if index is None:
            print(f"recompute: refused retire-evidence:path-not-in-record:{retire_path}")
            return 2
        replacement_abs = (
            replacement_path
            if os.path.isabs(replacement_path)
            else os.path.join(ROOT, replacement_path)
        )
        if not os.path.isfile(replacement_abs):
            print(
                "recompute: refused retire-evidence:replacement-missing:"
                f"{replacement_path}"
            )
            return 2
        evidence[index] = {
            "kind": "observation",
            "path": replacement_rel,
            "sha256": file_sha256(replacement_abs),
            "role": str(retire_reason).strip(),
        }
    new["evidence"] = evidence

    new_choices = dict(choices)
    new_choices["count"] = count
    new_choices["still_hand_supplied"] = still_count
    new_choices["routine_specific_hand_authored_texts"] = text_count
    new_choices["count_basis"] = (
        "hand_authored_texts (routine_specific, used_by_emitter, not "
        "independently_derived) + items (still_hand_supplied)"
    )
    new_choices["items"] = items
    new_choices["hand_authored_texts"] = hand_authored_texts
    new_choices["migration"] = {
        "schema": HAND_CHOICE_MIGRATION_SCHEMA,
        "note": (
            "The original 18 choices remain in premises and terminal_stitch_facts "
            "as historical input. `items` carries the per-item recomputation: "
            "each historical choice is classified derived, no_longer_needed or "
            "still_hand_supplied with an evidence pointer. `count` is "
            "routine-specific hand-authored texts (not independently derived) "
            "plus still_hand_supplied items; `recomputed_count` is the item-only "
            "still_hand_supplied count."
        ),
        "historical_count": len(premises) + len(terminal),
        "recomputed_count": still_count,
        "hand_authored_texts": text_count,
        "reported_count": count,
        "states": list(HAND_CHOICE_STATES),
    }
    new_choices["summary"] = (
        "XCII.438 recomputes the 18 historical choices item by item: "
        f"{counts['derived']} are derived by the current emitter, "
        f"{counts['no_longer_needed']} are no longer needed, and {still_count} are "
        "still hand-supplied. XCII.442 adds the hand-authored text inventory: "
        f"{text_count} routine-specific hand-authored text(s) are used by the "
        f"emitter and not independently derived, so the reported count is {count} "
        f"({text_count} text(s) + {still_count} still-hand-supplied item(s)). The "
        "12 premises and 6 terminal stitch facts remain in the historical arrays; "
        "`items` carries the per-item state and the emitted lemma/fact evidence "
        "pointer. `count` is not the historical array length."
    )
    new["hand_choices"] = new_choices

    claims = dict(record.get("claims") or {})
    claims["independently_constructed"] = False
    claims["emitter_reproduced"] = True
    claims["statement"] = (
        "This construction is NOT independently constructed. The current emitter "
        "reproduces a sealed CheckedVerdict for the same statement (XCII.438) and "
        "the emitted answer is byte-identical to the supplied answer, so "
        "emitter_reproduced is true; but the closing and the inlined lemma library "
        "are hand-authored emitter texts, so independence stays false and no "
        "withholding record exists."
    )
    new["claims"] = claims

    new["recomputation"] = {
        "mode": "tools/evidence_dimensions.py --recompute-construction-record",
        "verdict_file": _repo_relative(verdict_path),
        "verdict_sha256": file_sha256(verdict_path),
        "answer_file": _repo_relative(answer_path),
        "answer_sha256": answer_sha,
        "classification_source": source,
        "previous": previous,
        "states": counts,
        "still_hand_supplied": still_count,
        "hand_authored_texts": text_count,
        "count": count,
        "recomputed_at": date.today().isoformat(),
        "recomputed_by": "T11.72.7 / XCII.439 + T11.77.1 / XCII.442 recompute agent session",
    }

    if attach_evidence is not None:
        bundle_dir, manifest_path = attach_evidence
        try:
            block = evidence_bundle_block(new, bundle_dir, manifest_path)
        except (OSError, ValueError) as exc:
            print(f"recompute: refused {exc}")
            return 1
        new["evidence_bundle"] = block
    elif "evidence_bundle" in new:
        del new["evidence_bundle"]
        print("recompute: dropped stale evidence_bundle (no --attach-evidence)")

    problems = validate_construction_record(new, path)
    if problems:
        print("recompute: refused record:the recomputed record does not validate")
        for problem in problems:
            print(f"  refuse {problem}")
        return 1

    _atomic_write_json(path, new)
    print(f"recompute: wrote {_repo_relative(path)}")
    print(f"  task {task}")
    print(f"  emitter_reproduces true")
    print(
        "  hand_choices_count "
        f"{count} = {text_count} routine-specific hand-authored text(s) + "
        f"{still_count} still_hand_supplied of {len(items)} historical items "
        f"(derived={counts['derived']}, "
        f"no_longer_needed={counts['no_longer_needed']})"
    )
    for entry in hand_authored_texts:
        if entry.get("kind") == "text":
            print(
                "  hand_authored_text "
                f"{entry.get('name')} source={entry.get('source')} "
                f"lines={entry.get('lines')} keyed_on={entry.get('keyed_on')} "
                f"routine_specific={str(entry.get('routine_specific')).lower()}"
            )
    print(f"  verdict_answer_sha256 {verdict_answer}")
    print(f"  answer_sha256 {answer_sha}")
    if attach_evidence is not None:
        block = new["evidence_bundle"]
        print(
            f"  evidence_bundle {block['root']}/{block['manifest']} "
            f"sha256={block['manifest_sha256']} files={len(block['files'])}"
        )

    ledger_out = hand_choices_out or HAND_CHOICES_LEDGER
    _regenerate_hand_choices_ledger(CONSTRUCTION_RECORDS, ledger_out)
    print(f"  wrote {_repo_relative(ledger_out)}")

    dimensions_out = evidence_dimensions_out or OUT
    try:
        ledger_task, before, after = _update_evidence_dimensions_row(
            path, dimensions_out
        )
    except (OSError, ValueError, json.JSONDecodeError) as exc:
        print(f"recompute: refused ledger-regeneration: {exc}", file=sys.stderr)
        return 1
    print(f"  wrote {_repo_relative(dimensions_out)} ({ledger_task} "
          f"currently_reproducible {before}->{after})")
    return 0


def independence_dimension(
    task: str,
    coverage_row: dict,
    protocol: dict,
    protocol_path: str = WITHHOLDING_PROTOCOL,
    construction_entry: dict | None = None,
):
    """Target-proof withholding evidence; never `construction = generated`.

    Order is deliberate and fail-closed:

    1. a disclosed `construction = transplanted:*` row is `no` by definition;
    2. a validated construction record is `no` unless it claims independence:
       `hand-guided`, `emitter` and `transplanted` are constructions of the
       answer, not evidence of an independent one.  A record that claims
       independence still needs a verified withholding record, so the record
       can never promote the cell by itself;
    3. otherwise a record that passes the hardened validator (T11.18.3) makes
       it `yes`; no record is `unknown`, an invalid record is `no`.  A Boolean
       `verified = true` alone is never enough.
    """
    construction = (coverage_row.get("construction") or "").strip()
    if construction.startswith("transplanted:"):
        return "no", TRANSPLANTED_REASON
    if construction_entry is not None:
        record = construction_entry["record"]
        where = f"construction-record:{construction_entry['path']}"
        method = str(record.get("method") or "").strip()
        if record.get("independently_constructed") is True:
            if method != "independent-synthesis":
                return "no", f"{where}:claims-independence-with-method={method}"
            records = (protocol or {}).get("records", {})
            entry = records.get(task) if isinstance(records, dict) else None
            if entry is None:
                return "no", f"{where}:claims-independence-without-withholding-record"
            ok, reason = validate_withholding_record(entry, protocol, protocol_path)
            if ok:
                return "yes", ""
            return "no", f"{where}:withholding-record-invalid:{reason}"
        return "no", f"{where}:method={method}:not-independently-constructed"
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


def evidence_assessment(subject: str, policy: str, verdict: str, evidence: list) -> dict:
    """The reviewer's `EvidenceAssessment { subject, policy, verdict, evidence }`.

    T11.69.4: the historical assessment and the stricter observation assessment
    are separate objects.  One is never derived from the other, so a change in
    one cannot silently rewrite the other.
    """
    return {
        "subject": subject,
        "policy": policy,
        "verdict": verdict,
        "evidence": list(evidence),
    }


def observation_denominator(directory: str, benchmark_tasks=None) -> dict | None:
    """Count observation task directories exactly as they stand on disk.

    A directory's **current** state is its `observation.json` when present, else
    its `refusal.json`; a historical refusal that sits beside a current
    observation is superseded and is not counted as a current refusal.  This is
    what makes the fold and directory-wide strict admission agree on the refused
    count (T11.96.5); counting the superseded refusal as well produced the
    spurious `34 refused` beside strict admission's `33`.

    `total` is every task directory that carries either file.  When
    `benchmark_tasks` is supplied, the counts are split into the
    `official_accepted` benchmark population and the extra (non-benchmark)
    observations (T11.96.3): an extra observation is a theorem admitted as a
    bound observation but not a benchmark row.
    """
    if not directory or not os.path.isdir(directory):
        return None
    admitted = 0
    refused = 0
    total = 0
    split = benchmark_tasks is not None
    benchmark = frozenset(benchmark_tasks or ())
    benchmark_admitted = benchmark_refused = benchmark_total = 0
    extra_admitted = extra_refused = extra_total = 0
    for name in sorted(os.listdir(directory)):
        task_dir = os.path.join(directory, name)
        if not os.path.isdir(task_dir):
            continue
        observation_path = os.path.join(task_dir, "observation.json")
        refusal_path = os.path.join(task_dir, "refusal.json")
        has_observation = os.path.isfile(observation_path)
        has_refusal = os.path.isfile(refusal_path)
        if not has_observation and not has_refusal:
            continue
        total += 1
        task = name
        if has_observation:
            admitted += 1
            try:
                task = str(load_json(observation_path).get("task") or name)
            except (OSError, json.JSONDecodeError, AttributeError, TypeError):
                task = name
        else:
            refused += 1
            try:
                task = str(load_json(refusal_path).get("task") or name)
            except (OSError, json.JSONDecodeError, AttributeError, TypeError):
                task = name
        if split:
            in_benchmark = task in benchmark
            if in_benchmark:
                benchmark_total += 1
                if has_observation:
                    benchmark_admitted += 1
                else:
                    benchmark_refused += 1
            else:
                extra_total += 1
                if has_observation:
                    extra_admitted += 1
                else:
                    extra_refused += 1
    if not total:
        return None
    return {
        "admitted": admitted,
        "refused": refused,
        "total": total,
        "split": split,
        "benchmark_admitted": benchmark_admitted,
        "benchmark_refused": benchmark_refused,
        "benchmark_total": benchmark_total,
        "extra_admitted": extra_admitted,
        "extra_refused": extra_refused,
        "extra_total": extra_total,
        # Backwards-compatible names: the "historical" population is the
        # benchmark population when a split is requested.
        "historical_admitted": benchmark_admitted if split else admitted,
        "historical_total": benchmark_total if split else total,
    }


def denominator_line(counts: dict | None) -> str:
    if not counts:
        return "observation_denominator unavailable"
    line = (
        f"{counts['admitted']} admitted, {counts['refused']} refused, "
        f"of {counts['total']}"
    )
    if counts.get("split"):
        return (
            line
            + f" (benchmark {counts['benchmark_admitted']}/{counts['benchmark_total']}, "
            f"extra {counts['extra_admitted']}/{counts['extra_total']})"
        )
    return (
        line
        + f" (historical {counts['historical_admitted']}/{counts['historical_total']})"
    )


# ---------------------------------------------------------------------------
# Ordered evidence lifecycle (T11.68.7)
# ---------------------------------------------------------------------------


def _schema_version(document) -> int:
    """The trailing integer of `tekmerion.supersession-events/<n>`, else 0."""
    schema = str((document or {}).get("schema") or "")
    try:
        return int(schema.rsplit("/", 1)[1])
    except (IndexError, ValueError):
        return 0


def _legacy_lifecycle_states(document) -> dict[tuple[str, str], str]:
    """Backward-compatible `/3` derivation: `events` minus reinstatements.

    Kept only so a document that predates the ordered stream still loads.  It
    is the set subtraction the ordered stream replaces; a schema `/4` document
    without `lifecycle_events` is refused instead of silently using it.  The
    result uses the same `(task, artifact)` key shape as the replayed stream;
    the legacy derivation names no artifact, so the key's artifact is empty.
    """
    reinstated = {
        event["task"]
        for event in (document.get("reinstatement_events") or [])
        if isinstance(event, dict) and event.get("event") == "reinstated"
    }
    states: dict[tuple[str, str], str] = {}
    for event in document.get("events") or []:
        if not isinstance(event, dict):
            continue
        task = (event.get("task") or "").strip()
        if not task:
            continue
        states[(task, "")] = "accepted" if task in reinstated else "superseded"
    return states


def lifecycle_event_identity(
    previous_event: str,
    artifact_sha256: str,
    statement_sha256: str,
    policy: str,
    receipt_sha256: str,
) -> str:
    """H(previous_event, artifact, statement, policy, receipt) (T11.69.5)."""
    material = LIFECYCLE_EVENT_PREFIX + json.dumps(
        {
            "previous_event": previous_event,
            "artifact": artifact_sha256,
            "statement": statement_sha256,
            "policy": policy,
            "receipt": receipt_sha256,
        },
        sort_keys=True,
        separators=(",", ":"),
    ) + "\n"
    return text_sha256(material)


def _load_artifact_identities(path: str):
    """Read the committed expected identities `(task, object_path) -> sha256`.

    The committed table is keyed by task; a lifecycle fixture may list two rows
    for one task (two artifacts), so the map is keyed by `(task, object_path)`
    and a single-row task is also reachable by task alone.
    """
    by_pair: dict[tuple[str, str], str] = {}
    by_task: dict[str, list[tuple[str, str]]] = {}
    for row in read_csv_rows(path) if os.path.exists(path) else []:
        task = (row.get("task") or "").strip()
        object_path = (row.get("object_path") or "").strip()
        digest = (row.get("object_sha256") or "").strip().lower()
        if not task or not is_hex64(digest):
            continue
        by_pair[(task, object_path)] = digest
        by_task.setdefault(task, []).append((object_path, digest))
    return by_pair, by_task


def _expected_artifact_identity(
    task: str, artifact: str, by_pair, by_task
) -> str:
    """The committed expected digest for one event's artifact, or `""`."""
    if (task, artifact) in by_pair:
        return by_pair[(task, artifact)]
    candidates = by_task.get(task) or []
    if len(candidates) == 1 and (not artifact or candidates[0][0] == artifact):
        return candidates[0][1]
    return ""


def _receipt_artifact_claim(text: str) -> str:
    """The artifact digest a receipt claims, if it claims one."""
    matches = RECEIPT_ARTIFACT_RE.findall(text or "")
    return matches[-1].lower() if matches else ""


def replay_lifecycle_events(
    document,
    document_path: str = EVENTS,
    verify_receipts: bool = True,
    artifacts_path: str = ARTIFACTS,
):
    """Replay an ordered lifecycle event stream: `S_{k+1} = Apply(S_k, E_k)`.

    Returns `(states, problems)`: `states` is keyed by `(task, artifact)` and
    maps each artifact to its final state (`accepted` or `superseded`);
    `problems` lists every structural, evidence or transition violation.

    T11.69.5.  A transition is authorised by *evidence*, not by a receipt file
    existing.  Each event must name its `artifact` and `artifact_sha256`; the
    digest is checked against the artifact bytes (when present) and against the
    committed expected identity in `artifacts_path`; a receipt that claims an
    artifact digest must agree; the `policy` must be in `POLICY_REGISTRY`; a
    statement identity must be available (the event's `statement_sha256`, else
    the committed `expected-statements.csv` row).  Only then is the event's
    identity `H(previous_event, artifact, statement, policy, receipt)` computed
    and the state advanced.  Two artifacts of one task therefore keep separate
    states and separate event chains.

    A schema `/4` document must carry `lifecycle_events`; an older document is
    read with the legacy subtraction so it still loads.  The historical
    `events` / `reinstatement_events` arrays are never rewritten.
    """
    problems: list[str] = []
    if not isinstance(document, dict):
        return {}, ["document-not-an-object"]
    stream = document.get("lifecycle_events")
    if stream is None:
        if _schema_version(document) >= 4:
            return {}, ["lifecycle-events-missing-for-schema-4"]
        return _legacy_lifecycle_states(document), []
    if not isinstance(stream, list):
        return {}, ["lifecycle-events-not-a-list"]

    by_pair, by_task = _load_artifact_identities(artifacts_path)
    expected_rows = load_csv_map(EXPECTED_STATEMENTS)
    states: dict[tuple[str, str], str] = {}
    last_identity: dict[tuple[str, str], str] = {}
    for index, event in enumerate(stream):
        chain = f"event[{index}]"
        if not isinstance(event, dict):
            problems.append(f"{chain}:not-an-object")
            continue
        missing = [
            field
            for field in LIFECYCLE_REQUIRED_FIELDS
            if not str(event.get(field) or "").strip()
        ]
        if missing:
            problems.append(f"{chain}:missing-fields:" + ",".join(missing))
            continue
        task = str(event["task"]).strip()
        kind = str(event["event"]).strip()
        previous = str(event["previous_state"]).strip()
        new = str(event["new_state"]).strip()
        receipt = str(event["receipt"]).strip()
        policy = str(event["policy"]).strip()
        artifact = str(event.get("artifact") or "").strip()
        artifact_sha = str(event.get("artifact_sha256") or "").strip().lower()
        key = (task, artifact)
        if kind not in LIFECYCLE_TRANSITIONS:
            problems.append(f"{chain}:{task}:unknown-event:{kind}")
            continue
        if policy not in POLICY_REGISTRY:
            problems.append(f"{chain}:{task}:unknown-policy:{policy}")
            continue
        if not artifact:
            problems.append(f"{chain}:{task}:artifact-missing")
            continue
        if not is_hex64(artifact_sha):
            problems.append(f"{chain}:{task}:artifact-sha256-malformed")
            continue
        expected_artifact = _expected_artifact_identity(
            task, artifact, by_pair, by_task
        )
        if not expected_artifact:
            problems.append(f"{chain}:{task}:no-committed-artifact-identity:{artifact}")
            continue
        if artifact_sha != expected_artifact:
            problems.append(
                f"{chain}:{task}:artifact-digest-disagrees-with-bound-record:"
                f"event={artifact_sha}:committed={expected_artifact}"
            )
            continue
        if os.path.isfile(_resolve_path(artifact)):
            actual = file_sha256(_resolve_path(artifact))
            if actual != artifact_sha:
                problems.append(
                    f"{chain}:{task}:artifact-bytes-disagree:"
                    f"recorded={artifact_sha}:actual={actual}"
                )
                continue
        resolved = _resolve_receipt(document_path, receipt)
        if verify_receipts and not os.path.isfile(resolved):
            problems.append(f"{chain}:{task}:receipt-missing:{receipt}")
            continue
        receipt_sha = file_sha256(resolved) if os.path.isfile(resolved) else ""
        if os.path.isfile(resolved):
            try:
                with open(resolved, "r", encoding="utf-8", errors="replace") as h:
                    receipt_text = h.read()
            except OSError:
                receipt_text = ""
            claimed = _receipt_artifact_claim(receipt_text)
            if claimed and claimed != artifact_sha:
                problems.append(
                    f"{chain}:{task}:artifact-digest-disagrees-with-receipt:"
                    f"event={artifact_sha}:receipt={claimed}"
                )
                continue
        statement_sha = str(event.get("statement_sha256") or "").strip().lower()
        if not is_hex64(statement_sha):
            statement_sha = (
                (expected_rows.get(task) or {}).get("expected_statement_sha256") or ""
            ).strip().lower()
        if not is_hex64(statement_sha):
            problems.append(f"{chain}:{task}:no-statement-identity")
            continue
        expected_previous, expected_new = LIFECYCLE_TRANSITIONS[kind]
        current = states.get(key, "proposed")
        if previous != current:
            problems.append(
                f"{chain}:{task}:previous-state-mismatch:"
                f"declared={previous}:current={current}"
            )
            continue
        if (previous, new) != (expected_previous, expected_new):
            problems.append(
                f"{chain}:{task}:illegal-transition:{kind}:{previous}->{new}"
            )
            continue
        previous_identity = last_identity.get(key, LIFECYCLE_GENESIS)
        declared_previous_identity = str(
            event.get("previous_event") or ""
        ).strip().lower()
        if declared_previous_identity and declared_previous_identity != previous_identity:
            problems.append(
                f"{chain}:{task}:previous-event-mismatch:"
                f"declared={declared_previous_identity}:expected={previous_identity}"
            )
            continue
        identity = lifecycle_event_identity(
            previous_identity, artifact_sha, statement_sha, policy, receipt_sha
        )
        event["resolved_receipt"] = resolved
        event["receipt_sha256"] = receipt_sha
        event["artifact_sha256"] = artifact_sha
        event["statement_sha256"] = statement_sha
        event["previous_event"] = previous_identity
        event["identity"] = identity
        event["policy"] = policy
        states[key] = new
        last_identity[key] = identity
    return states, problems


def check_lifecycle(path: str, artifacts_path: str = ARTIFACTS) -> int:
    """`--replay-events`: validate one lifecycle event stream and replay it."""
    if not os.path.exists(path):
        print(f"lifecycle events not found: {path}")
        return 1
    document = load_json(path)
    states, problems = replay_lifecycle_events(
        document, document_path=path, artifacts_path=artifacts_path
    )
    # A task's artifacts may disagree; print each only when it is unambiguous.
    by_task: dict[str, list[tuple[str, str]]] = {}
    for (task, artifact), state in sorted(states.items()):
        by_task.setdefault(task, []).append((artifact, state))
    for task in sorted(by_task):
        entries = by_task[task]
        if len(entries) == 1:
            print(f"  {task}: {entries[0][1]}")
        else:
            for artifact, state in sorted(entries):
                print(f"  {task} [{artifact}]: {state}")
    stream = document.get("lifecycle_events")
    print(f"schema {document.get('schema') or '-'}")
    print(f"events {len(stream) if isinstance(stream, list) else 0}")
    print(
        "accepted_states "
        + str(sum(1 for state in states.values() if state == "accepted"))
    )
    print(
        "superseded_states "
        + str(sum(1 for state in states.values() if state == "superseded"))
    )
    if problems:
        for problem in problems:
            print(f"  refuse {problem}")
        print(f"refused {len(problems)}")
        return 1
    print("refused 0")
    return 0


# ---------------------------------------------------------------------------
# Negative-preservation policy differences (T11.68.6)
# ---------------------------------------------------------------------------


def negative_preservation_violation(committed: str, regenerated: str) -> bool:
    """A regeneration may not erase a known negative or a positive.

    The rule is asymmetric on purpose: `yes -> unknown` is allowed (a run with
    an unavailable input is honestly less certain), but a committed `no` may not
    become `unknown` or `yes` (that promotes or erases a known negative), and a
    committed `yes` may not become `no` (that demotes a positive).
    """
    committed = (committed or "").strip()
    regenerated = (regenerated or "").strip()
    return (committed == "no" and regenerated in ("unknown", "yes")) or (
        committed == "yes" and regenerated == "no"
    )


def policy_differences_for_row(
    task: str,
    values: dict[str, str],
    reasons: dict[str, str],
    authoritative_row,
    evidence_by_dimension: dict[str, dict | None] | None = None,
) -> list[dict]:
    """The difference between this row and the committed authoritative row.

    Returns one entry per dimension whose regenerated value differs from the
    authoritative value.  The entry names the policy that produced the
    regenerated value, carries the committed row's own reason verbatim and the
    regenerated reason, and marks whether the difference is a negative-
    preservation violation.  T11.69.3: a negative->positive promotion also
    carries the cited `evidence` artefact the generator could establish.
    """
    evidence_by_dimension = evidence_by_dimension or {}
    if not authoritative_row:
        return []
    differences: list[dict] = []
    for name in DIMENSIONS:
        committed = (authoritative_row.get(name) or "").strip()
        regenerated = values[name]
        if not committed or committed == regenerated:
            continue
        policy = DIMENSION_POLICIES[name]
        entry = {
            "dimension": name,
            "committed": committed,
            "regenerated": regenerated,
            "policy": policy,
            "authoritative_reason": (
                authoritative_row.get(f"{name}_reason") or ""
            ).strip(),
            "generated_reason": reasons.get(name, ""),
            "note": POLICY_NOTES.get(policy, ""),
            "regression": negative_preservation_violation(committed, regenerated),
        }
        evidence = evidence_by_dimension.get(name)
        if evidence:
            entry["evidence"] = evidence
        differences.append(entry)
    return differences


def recorded_policy_dimensions(row: dict[str, str]):
    """Parse a regenerated row's `policy_differences` column.

    Returns `(by_dimension, problems)`.  `by_dimension` maps a dimension to the
    entry the column records; `problems` names malformed content (non-JSON,
    non-list, non-object entries, or a dimension outside `DIMENSIONS`).  The
    policy id and the cited evidence are validated separately against the
    authoritative row, where the committed and regenerated values are known.
    """
    blob = (row.get("policy_differences") or "").strip()
    if not blob:
        return {}, []
    try:
        entries = json.loads(blob)
    except json.JSONDecodeError:
        return {}, ["malformed-policy-differences"]
    if not isinstance(entries, list):
        return {}, ["policy-differences-not-a-list"]
    by_dimension: dict[str, dict] = {}
    problems: list[str] = []
    for entry in entries:
        if not isinstance(entry, dict):
            problems.append("policy-difference-not-an-object")
            continue
        name = (entry.get("dimension") or "").strip()
        if name not in DIMENSIONS:
            problems.append(f"unknown-dimension:{name or '-'}")
            continue
        by_dimension[name] = entry
    return by_dimension, problems


def _evidence_path(path) -> str | None:
    if not path:
        return None
    resolved = path if os.path.isabs(path) else os.path.join(ROOT, path)
    if os.path.isdir(resolved):
        candidate = os.path.join(resolved, "observation.json")
        return candidate if os.path.isfile(candidate) else None
    return resolved if os.path.isfile(resolved) else None


def _evidence_digest(path: str, claimed, require: bool):
    """(ok, reason) for a cited artefact's recorded digest."""
    claimed = str(claimed or "").strip().lower()
    if not claimed:
        return (False, "sha256-missing") if require else (True, "")
    if not is_hex64(claimed):
        return False, "sha256-malformed"
    actual = file_sha256(path)
    if actual != claimed:
        return False, f"sha256-mismatch:claimed={claimed}:actual={actual}"
    return True, ""


def _validate_observation_evidence(evidence: dict, subject: str):
    """The record must exist, re-hash, strictly admit, and name the subject."""
    path = _evidence_path(evidence.get("path"))
    if path is None:
        return False, "observation-record-unavailable"
    ok, why = _evidence_digest(path, evidence.get("sha256"), require=True)
    if not ok:
        return False, why
    try:
        record = load_json(path)
    except (OSError, json.JSONDecodeError) as exc:
        return False, f"observation-record-unreadable:{exc}"
    problems, _recomputed = recompute_bound_observation(record)
    if problems:
        return False, "observation-record-not-admitted:" + problems[0]
    task = str(record.get("task") or "").strip()
    if subject and task != subject:
        return False, f"observation-subject({task})-disagrees-with({subject})"
    return True, ""


def _validate_emission_evidence(evidence: dict, subject: str):
    """An emission row for the subject that binds the emitted answer to the audit."""
    path = _evidence_path(evidence.get("path"))
    if path is None:
        return False, "emission-record-unavailable"
    if evidence.get("sha256"):
        ok, why = _evidence_digest(path, evidence.get("sha256"), require=False)
        if not ok:
            return False, why
    row = None
    try:
        if path.lower().endswith(".json"):
            document = load_json(path)
            rows = document.get("rows") if isinstance(document, dict) else document
            if isinstance(rows, list):
                row = next(
                    (r for r in rows if str((r or {}).get("task") or "") == subject),
                    None,
                )
            elif isinstance(rows, dict):
                row = rows.get(subject)
            elif isinstance(document, dict) and "task" not in document:
                row = document
        else:
            row = next(
                (
                    r
                    for r in read_csv_rows(path)
                    if (r.get("task") or "").strip() == subject
                ),
                None,
            )
    except (OSError, json.JSONDecodeError) as exc:
        return False, f"emission-record-unreadable:{exc}"
    if not row:
        return False, "no-emission-record-for-subject"
    if (row.get("matches") or "").strip().lower() != "yes":
        return False, "emission-not-matching"
    emitted = (row.get("emitted_sha256") or "").strip().lower()
    audited = (row.get("audit_sha256") or "").strip().lower()
    if not is_hex64(emitted) or not is_hex64(audited):
        return False, "emission-digests-malformed"
    if emitted != audited:
        return False, "emission-does-not-bind-the-answer"
    return True, ""


def _validate_construction_evidence(evidence: dict, subject: str):
    """The construction record must validate and name the subject."""
    path = _evidence_path(evidence.get("path"))
    if path is None:
        return False, "construction-record-unavailable"
    if evidence.get("sha256"):
        ok, why = _evidence_digest(path, evidence.get("sha256"), require=False)
        if not ok:
            return False, why
    try:
        record = load_json(path)
    except (OSError, json.JSONDecodeError) as exc:
        return False, f"construction-record-unreadable:{exc}"
    problems = validate_construction_record(record, path)
    if problems:
        return False, "construction-record-invalid:" + problems[0]
    task = str(record.get("task") or "").strip()
    if subject and task != subject:
        return False, f"construction-subject({task})-disagrees-with({subject})"
    return True, ""


def _validate_receipt_evidence(evidence: dict, subject: str):
    path = _evidence_path(evidence.get("path"))
    if path is None:
        return False, "receipt-unavailable"
    return _evidence_digest(path, evidence.get("sha256"), require=True)


EVIDENCE_VALIDATORS = {
    "observation-record": _validate_observation_evidence,
    "emission-record": _validate_emission_evidence,
    "construction-record": _validate_construction_evidence,
    "receipt": _validate_receipt_evidence,
}


def validate_promotion_evidence(dimension: str, entry: dict, subject: str):
    """Validate the cited artefact for a negative->positive promotion.

    The expected kind is fixed per dimension; the citation must name that kind
    and the artefact must re-check against the committed bytes.  A policy name
    and a reason are never enough.  Returns `(ok, reason)`.
    """
    kind = DIMENSION_EVIDENCE_KIND.get(dimension, DEFAULT_EVIDENCE_KIND)
    evidence = entry.get("evidence")
    if not isinstance(evidence, dict):
        return False, "uncited-evidence"
    declared = str(evidence.get("kind") or "").strip()
    if declared != kind:
        return False, f"evidence-kind({declared or '-'})-is-not({kind})"
    validator = EVIDENCE_VALIDATORS[kind]
    return validator(evidence, subject)


def validate_policy_transition(
    subject: str, dimension: str, committed: str, regenerated: str, entry: dict
):
    """Validate one recorded `policy_differences` entry.  Returns (ok, reason)."""
    policy = str(entry.get("policy") or "").strip()
    if not policy:
        return False, "policy-missing"
    if policy not in POLICY_REGISTRY:
        return False, f"unknown-policy:{policy}"
    expected_policy = DIMENSION_POLICIES.get(dimension)
    if expected_policy and policy != expected_policy:
        return False, f"policy({policy})-is-not-the-{dimension}-policy({expected_policy})"
    reason = str(entry.get("note") or entry.get("generated_reason") or "").strip()
    if not reason:
        return False, "reason-missing"
    if regenerated == "yes" and committed != "yes":
        ok, why = validate_promotion_evidence(dimension, entry, subject)
        if not ok:
            return False, f"uncited-promotion:{why}"
    return True, ""


def check_dimension_preservation(authoritative_path: str, regenerated_path: str) -> int:
    """`--check-dimensions`: row-by-row negative preservation.

    Compares every regenerated dimension against the committed authoritative
    table.  Exits non-zero when a committed `no` becomes `unknown`/`yes`, or a
    committed `yes` becomes `no`, and the regenerated row records no
    `policy_differences` entry naming that dimension.  A recorded difference is
    allowed only if its policy id is in the registry and, for a
    negative->positive promotion, it cites an artefact that re-checks.  A bare
    column edit is therefore refused, and so is a fabricated policy.
    """
    authoritative = load_csv_map(authoritative_path)
    regenerated = load_csv_map(regenerated_path)
    if not authoritative:
        print(f"refusing: authoritative dimension table not found: {authoritative_path}")
        return 2
    if not regenerated:
        print(f"refusing: regenerated dimension table not found: {regenerated_path}")
        return 2

    problems: list[str] = []
    checked = 0
    recorded_count = 0
    allowed_transitions = 0
    for task in sorted(authoritative):
        committed_row = authoritative[task]
        if task not in regenerated:
            problems.append(f"{task}:missing-regenerated-row")
            continue
        regenerated_row = regenerated[task]
        recorded, recorded_problems = recorded_policy_dimensions(regenerated_row)
        for problem in recorded_problems:
            problems.append(f"{task}:{problem}")
        for name in DIMENSIONS:
            committed = (committed_row.get(name) or "").strip()
            if not committed:
                continue
            value = (regenerated_row.get(name) or "").strip()
            checked += 1
            if committed == value:
                continue
            entry = recorded.get(name)
            if entry is not None:
                ok, why = validate_policy_transition(
                    task, name, committed, value, entry
                )
                if not ok:
                    problems.append(
                        f"{task}:{name}:{committed}->{value}:{why}"
                    )
                    continue
                recorded_count += 1
                print(
                    "policy-difference "
                    f"{task} {name} {committed}->{value} "
                    f"policy={entry.get('policy')} "
                    f"regression={bool(entry.get('regression'))}"
                )
                continue
            if negative_preservation_violation(committed, value):
                problems.append(
                    f"{task}:{name}:{committed}->{value}:no-policy-difference"
                )
            else:
                allowed_transitions += 1

    print(f"rows {len(authoritative)}")
    print(f"dimensions_checked {checked}")
    print(f"policy_differences_recorded {recorded_count}")
    print(f"allowed_transitions {allowed_transitions}")
    if problems:
        for problem in problems:
            print(f"  refuse {problem}")
        print(f"policy_regressions {len(problems)}")
        return 1
    print("policy_regressions 0")
    return 0


# ---------------------------------------------------------------------------
# Typed evidence key (T11.16.3)
# ---------------------------------------------------------------------------

KEY_MATERIAL_PREFIX = "evidence-proof-key/v2\n"
CONSTRUCTION_KEY_PREFIX = "evidence-construction-key/v1\n"
OBSERVATION_KEY_PREFIX = "evidence-observation-key/v2\n"
COLLECTION_KEY_PREFIX = "evidence-collection-key/v1\n"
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
    certificate_sha: str | None,
    certificate_reason: str,
    replay: dict[str, dict],
    dependency: str,
    ledger: str,
    target_manifest: str,
    root: str = ROOT,
):
    """Return (components dict, reasons dict) for one task.

    Each per-evidence component is a 64-hex digest or `None` (unavailable).  A
    component is populated from the evidence that establishes it; the
    certificate is evidenced by the recorded emission census (see
    `certificate_evidence`), not by the live emitter's current digest, so a
    stale live emitter makes `currently_reproducible` `unknown` without erasing
    the certificate of a proof recorded earlier.

    `ledger` is collection metadata (the digest of the replay-ledger bytes
    actually parsed) and is **not** an input to `K_proof`.  `target_manifest`
    (the SHA-256 of `research/sealed/targets.json`) and the kernel identity are
    `K_proof` components.  `engine` and `configuration` are the construction
    layer, not `K_proof`: they are populated only from a digest the row recorded
    **at adjudication time**, and a historical row that records none leaves them
    unavailable (`not-recorded-at-adjudication`) rather than silently borrowing
    the current freeze or recipe.  `observation_sha256` is the structured
    verdict; `transcript_sha256` is the actual captured execution record and is
    unavailable when the row records no capture.  `certificate_sha` is the
    audited answer identity evidenced by the recorded emission census; the live
    emitter's current digest is a separate dimension (see
    `certificate_evidence`).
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

    if is_hex64(certificate_sha or ""):
        components["certificate"] = certificate_sha.strip().lower()
        reasons["certificate"] = ""
    else:
        components["certificate"] = None
        reasons["certificate"] = certificate_reason or f"certificate-unavailable:{reproducible}"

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

    configuration = None
    if current_evidence is not None:
        configuration = current_evidence.row_recorded_identity(
            row, CONFIGURATION_ROW_FIELDS
        )
    if is_hex64(configuration or ""):
        components["configuration"] = configuration
        reasons["configuration"] = ""
    else:
        components["configuration"] = None
        reasons["configuration"] = "not-recorded-at-adjudication"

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
    """`K_proof`: SHA-256 over the seven proof components, or `unknown`.

    The engine, the replay ledger and the transcript are deliberately excluded;
    the engine belongs to the construction layer and the other two to the
    collection/observation layers (T11.59.3.4, T11.60.1.1).  A missing component
    — including an unrecorded kernel — makes the key unavailable rather than
    partial.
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


def compute_construction_key(components: dict[str, str | None], reasons=None):
    """`K_construction`: H(engine, configuration), or `unknown`.

    The engine is a construction property, so two engine versions over identical
    proof bytes share `K_proof` and differ here.  Both inputs must be available:
    a historical row that records neither leaves the construction key
    unavailable rather than borrowing the current freeze.
    """
    inputs = tuple(
        (name, components.get(name)) for name in CONSTRUCTION_COMPONENTS
    )
    missing = [name for name, value in inputs if not is_hex64(value or "")]
    if missing:
        detail = []
        for name in missing:
            reason = (reasons or {}).get(name) or "unavailable"
            detail.append(f"{name}={reason}")
        return "unknown", "unavailable-components:" + ",".join(detail)
    material = CONSTRUCTION_KEY_PREFIX + "".join(
        f"{name}={value}\n" for name, value in inputs
    )
    return text_sha256(material), ""


def compute_observation_key(components: dict[str, str | None], reasons=None):
    """`K_observation`: H(K_proof, K_construction, observation, transcript, verdict).

    All five inputs must be available.  A historical row records no captured
    transcript and no construction recipe, so its observation key is `unknown`
    rather than a key over the ledger or the structured verdict alone.  The
    construction key may be supplied pre-computed as `construction_key`, or
    derived from `engine` + `configuration`.
    """
    construction_key = components.get("construction_key")
    construction_reason = "unavailable"
    if not is_hex64(construction_key or ""):
        construction_key, construction_reason = compute_construction_key(
            components, reasons
        )
        components["construction_key"] = (
            construction_key if is_hex64(construction_key) else None
        )
    inputs = (
        ("proof_key", components.get("proof_key")),
        ("construction_key", construction_key),
        ("observation_sha256", components.get("observation_sha256")),
        ("transcript_sha256", components.get("transcript_sha256")),
        ("verdict", components.get("verdict")),
    )
    missing = [name for name, value in inputs if not is_hex64(value or "")]
    if missing:
        detail = []
        for name in missing:
            if name == "construction_key":
                detail.append(f"{name}={construction_reason}")
            else:
                reason = (reasons or {}).get(name) or "unavailable"
                detail.append(f"{name}={reason}")
        return "unknown", "unavailable-inputs:" + ",".join(detail)
    material = OBSERVATION_KEY_PREFIX + "".join(
        f"{name}={value}\n" for name, value in inputs
    )
    return text_sha256(material), ""


def merkle_root(observation_keys):
    """Merkle root over the ordered observation keys.

    Returns `(root, reason)`.  A collection with any unavailable observation key
    has no root: a partial collection is not a collection identity.  Odd levels
    duplicate their last node so the root is deterministic for any length.  That
    duplication makes the root **not injective** in the length (`(A,B,C)` and
    `(A,B,C,C)` share a root), which is why the collection identity below also
    binds `n` (T11.60.1.3).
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


def collection_identity(observation_keys):
    """`K_collection = H(domain, n, MerkleRoot)`, or `unknown`.

    The collection type is an **ordered log** of observations in canonical task
    order: order and multiplicity are both significant, so it is neither a set
    nor an unordered multiset, and the same observation appearing twice is a
    different collection.  Binding `n` alongside the root defeats the odd-node
    duplication ambiguity in the Merkle tree itself.
    """
    keys = list(observation_keys)
    root, reason = merkle_root(keys)
    if not is_hex64(root or ""):
        return "unknown", reason
    material = (
        COLLECTION_KEY_PREFIX
        + "domain=ordered-log\n"
        + f"n={len(keys)}\n"
        + f"root={root}\n"
    )
    return text_sha256(material), ""


def check_consistency(rows: list[dict[str, str]]):
    """Consistency of `K_proof` across observations: partial schemas allowed.

    This is the `--check-admission` mode.  `rows` are dicts with `task`, an
    optional `evidence_key`, and the components the table carries.  The rule is
    fail closed (T11.59.3.1):

    * an **empty table** is refused (`empty-table`): no success by vacuity;
    * a row that supplies a well-formed `evidence_key` but no components is
      refused with `key-without-components`;
    * when components are present the key is recomputed from exactly those
      components (in canonical order) and compared to the supplied key; a
      mismatch is refused with `key-components-mismatch`;
    * a row with no available component is a name-only match and is refused;
    * every observation of one task must then share the same recomputed key.

    A checker table declares its own binding schema by its columns.  The
    production path supplies the seven `K_proof` components; a legacy
    five-component observation table still recomputes a meaningful (narrower)
    key from the components it carries.  That narrower key is a **consistency**
    proof only: a partial identity is never a complete proof identity, which is
    what `admit_strict` enforces.
    """
    if not rows:
        return [], [("(table)", "empty-table")]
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


# Backwards-compatible name: the old `admission_result` is the consistency mode.
admission_result = check_consistency


def _bytes_digest(path, encoding=None):
    """SHA-256 of the bytes at `path` (gzip-decoded when `encoding == gzip`)."""
    full = _resolve_path(path) if isinstance(path, str) else None
    if full is None or not os.path.isfile(full):
        return None
    try:
        with open(full, "rb") as handle:
            data = handle.read()
        if (encoding or "").strip().lower() == "gzip":
            data = gzip.decompress(data)
    except (OSError, gzip.BadGzipFile, EOFError):
        return None
    return hashlib.sha256(data).hexdigest()


def admit_strict(rows: list[dict[str, str]]):
    """Strict admission of a table: complete identity, recomputed, bytes verified.

    Unlike `check_consistency`, every mandatory component must be present: the
    seven `K_proof` components, both `K_construction` inputs and both remaining
    `K_observation` inputs (`observation_sha256`, `transcript_sha256`,
    `verdict`).  All three keys are recomputed and compared to any supplied
    value, and the **bytes** of the artifact, certificate, statement file and
    transcript are re-hashed and compared to their recorded digests.  A digest
    that appears only in JSON is never trusted on its own; a row without a byte
    source stays unavailable.  An empty table is refused.

    Returns `(admitted, refusals)` like `check_consistency`.
    """
    if not rows:
        return [], [("(table)", "empty-table")]
    admitted: list[str] = []
    refusals: list[tuple[str, str]] = []
    for row in rows:
        task = row.get("task", "")
        missing = [name for name in STRICT_COMPONENTS if not is_hex64(row.get(name))]
        if missing:
            refusals.append((task, "partial-identity:missing:" + ",".join(missing)))
            continue

        # Recompute the three identities from the components themselves.
        proof_key, proof_reason = compute_evidence_key(row)
        supplied_proof = (row.get("proof_key") or row.get("evidence_key") or "").strip().lower()
        if not is_hex64(proof_key):
            refusals.append((task, "K_proof-unavailable:" + proof_reason))
            continue
        if is_hex64(supplied_proof) and supplied_proof != proof_key:
            refusals.append(
                (
                    task,
                    f"K_proof-components-mismatch:supplied={supplied_proof}:recomputed={proof_key}",
                )
            )
            continue

        construction_key, construction_reason = compute_construction_key(row)
        supplied_construction = (row.get("construction_key") or "").strip().lower()
        if not is_hex64(construction_key):
            refusals.append(
                (task, "K_construction-unavailable:" + construction_reason)
            )
            continue
        if is_hex64(supplied_construction) and supplied_construction != construction_key:
            refusals.append(
                (
                    task,
                    "K_construction-components-mismatch:"
                    f"supplied={supplied_construction}:recomputed={construction_key}",
                )
            )
            continue

        observation_components = dict(row)
        observation_components["proof_key"] = proof_key
        observation_components["construction_key"] = construction_key
        observation_key, observation_reason = compute_observation_key(
            observation_components
        )
        supplied_observation = (row.get("observation_key") or "").strip().lower()
        if not is_hex64(observation_key):
            refusals.append(
                (task, "K_observation-unavailable:" + observation_reason)
            )
            continue
        if is_hex64(supplied_observation) and supplied_observation != observation_key:
            refusals.append(
                (
                    task,
                    "K_observation-components-mismatch:"
                    f"supplied={supplied_observation}:recomputed={observation_key}",
                )
            )
            continue

        # Authenticity: re-hash the bytes each component is about.  The
        # statement component is a derived term, so the table must also name the
        # specification file it was derived from and that file's digest.
        byte_checks = (
            ("artifact", row.get("artifact_path"), None, row.get("artifact")),
            (
                "certificate",
                row.get("certificate_path"),
                None,
                row.get("certificate"),
            ),
            (
                "statement",
                row.get("statement_path"),
                None,
                row.get("statement_file_sha256"),
            ),
            (
                "transcript",
                row.get("transcript_path"),
                row.get("transcript_encoding"),
                row.get("transcript_sha256"),
            ),
        )
        refusal = ""
        for label, path, encoding, recorded in byte_checks:
            if not path:
                refusal = f"authenticity-unavailable:{label}:no-byte-path"
                break
            recorded = (recorded or "").strip().lower()
            if not is_hex64(recorded):
                refusal = f"authenticity-unavailable:{label}:digest-unrecorded"
                break
            actual = _bytes_digest(path, encoding)
            if actual is None:
                refusal = f"authenticity-unavailable:{label}:bytes-unreadable:{path}"
                break
            if actual != recorded:
                refusal = (
                    f"authenticity-mismatch:{label}:recorded={recorded}:actual={actual}"
                )
                break
        if refusal:
            refusals.append((task, refusal))
            continue
        # T11.118.2: an answer is not admissible unless it is self-contained
        # against the public query and the committed allowlist.  This re-reads
        # the same certificate/statement bytes already hashed above.
        containment_refusal = _self_containment_refusal(
            task, row.get("certificate_path"), row.get("statement_path")
        )
        if containment_refusal:
            refusals.append((task, containment_refusal))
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
        "expected_statements": EXPECTED_STATEMENTS,
        "semantics_root": SEMANTICS_ROOT,
        "check_admission": None,
        "admit_strict": None,
        "recompute_records": None,
        "inventory_policy": None,
        "require_inventory_policy": False,
        "check_emission": None,
        "refresh_emission": None,
        "check_withholding": None,
        "verify_authenticity": None,
        "admit_observation": None,
        "bound_observations": None,
        "update_task": None,
        "check_dimensions": None,
        "authoritative_dimensions": OUT,
        "construction_records": CONSTRUCTION_RECORDS,
        "check_construction_record": None,
        "check_bundle": None,
        "recompute_construction_record": None,
        "attach_evidence": None,
        "retire_evidence": None,
        "replacement": None,
        "reason": None,
        "verdict": None,
        "answer": None,
        "classification": None,
        "evidence_dimensions_out": None,
        "hand_choices_out": None,
        "replay_events": None,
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
        elif key == "--expected-statements":
            opts["expected_statements"] = argv[i + 1]
            i += 2
        elif key == "--semantics-root":
            opts["semantics_root"] = argv[i + 1]
            i += 2
        elif key == "--check-admission":
            opts["check_admission"] = argv[i + 1]
            i += 2
        elif key == "--admit-strict":
            opts["admit_strict"] = argv[i + 1]
            i += 2
        elif key == "--recompute-records":
            opts["recompute_records"] = argv[i + 1]
            i += 2
        elif key == "--inventory-policy":
            opts["inventory_policy"] = argv[i + 1]
            i += 2
        elif key == "--require-inventory-policy":
            opts["require_inventory_policy"] = True
            i += 1
        elif key == "--check-emission":
            opts["check_emission"] = argv[i + 1]
            i += 2
        elif key == "--refresh-emission":
            opts["refresh_emission"] = argv[i + 1]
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
        elif key == "--update-task":
            opts["update_task"] = argv[i + 1]
            i += 2
        elif key == "--check-dimensions":
            opts["check_dimensions"] = argv[i + 1]
            i += 2
        elif key == "--construction-records":
            opts["construction_records"] = argv[i + 1]
            i += 2
        elif key == "--check-construction-record":
            opts["check_construction_record"] = argv[i + 1]
            i += 2
        elif key == "--check-bundle":
            if i + 2 >= len(argv):
                raise SystemExit("--check-bundle requires DIR and MANIFEST")
            opts["check_bundle"] = (argv[i + 1], argv[i + 2])
            i += 3
        elif key == "--recompute-construction-record":
            opts["recompute_construction_record"] = argv[i + 1]
            i += 2
        elif key == "--attach-evidence":
            if i + 2 >= len(argv):
                raise SystemExit("--attach-evidence requires DIR and MANIFEST")
            opts["attach_evidence"] = (argv[i + 1], argv[i + 2])
            i += 3
        elif key == "--retire-evidence":
            opts["retire_evidence"] = argv[i + 1]
            i += 2
        elif key == "--replacement":
            opts["replacement"] = argv[i + 1]
            i += 2
        elif key == "--reason":
            opts["reason"] = argv[i + 1]
            i += 2
        elif key == "--verdict":
            opts["verdict"] = argv[i + 1]
            i += 2
        elif key == "--answer":
            opts["answer"] = argv[i + 1]
            i += 2
        elif key == "--classification":
            opts["classification"] = argv[i + 1]
            i += 2
        elif key == "--evidence-dimensions-out":
            opts["evidence_dimensions_out"] = argv[i + 1]
            i += 2
        elif key == "--hand-choices-out":
            opts["hand_choices_out"] = argv[i + 1]
            i += 2
        elif key == "--authoritative-dimensions":
            opts["authoritative_dimensions"] = argv[i + 1]
            i += 2
        elif key == "--replay-events":
            opts["replay_events"] = argv[i + 1]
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
    """`--check-admission`: the consistency mode, explicitly labelled."""
    rows = read_csv_rows(path)
    print(
        "admission_mode consistency "
        "(partial/historical schemas allowed; not a strict proof identity)"
    )
    admitted, refusals = check_consistency(rows)
    print(f"observations {len(rows)}")
    print(f"admitted {len(admitted)}")
    for task in admitted:
        print(f"  admit {task}")
    print(f"refused {len(refusals)}")
    for task, reason in refusals:
        print(f"  refuse {task}: {reason}")
    return 0 if not refusals else 1


def check_admission_strict(path: str) -> int:
    """`--admit-strict`: complete identity, recomputed, authenticity verified."""
    if os.path.isdir(path) or os.path.basename(path) == "observation.json":
        return check_bound_observations_strict(path)
    print(
        "admission_mode strict "
        "(every mandatory component present, recomputed, bytes verified)"
    )
    rows = read_csv_rows(path)
    admitted, refusals = admit_strict(rows)
    print(f"observations {len(rows)}")
    print(f"admitted {len(admitted)}")
    for task in admitted:
        print(f"  admit {task}")
    print(f"refused {len(refusals)}")
    for task, reason in refusals:
        print(f"  refuse {task}: {reason}")
    return 0 if not refusals else 1


BOUND_OBSERVATION_SCHEMA = "bound-observation/v1"
# T11.96.1: `exposure` is a required field of a bound observation because the
# evidence class must travel with the record, not only in a separate decision
# file.  An invalid value is always refused.
BOUND_OBSERVATION_EXPOSURES = ("development-exposed", "clean-object", "unknown")
# T11.96.2: only a `clean-object` target may carry the unqualified "sealed"
# label; a development-exposed or unknown target must qualify it.
SEALED_OBSERVATION_IDENTITY = "sealed-capture-adjudication"
EXPOSURE_IDENTITY_QUALIFIER = {
    "development-exposed": "dev-exposed",
    "unknown": "unknown",
}


def _benchmark_tasks() -> frozenset:
    """Tasks in the `official_accepted` benchmark ledger, cached per process.

    The 256 benchmark observations predate the exposure contract and this tool
    may not rewrite them, so their missing `exposure` is grandfathered.  The
    contract is enforced for the non-benchmark sealed-population observations
    it was introduced for (T11.96.1).
    """
    cached = globals().get("_BENCHMARK_TASKS_CACHE")
    if cached is not None:
        return cached
    tasks = set()
    try:
        with open(COVERAGE, "r", encoding="utf-8", newline="") as handle:
            for row in csv.DictReader(handle):
                if row.get("status") == "official_accepted":
                    tasks.add(row.get("task", ""))
    except OSError:
        tasks = set()
    frozen = frozenset(tasks)
    globals()["_BENCHMARK_TASKS_CACHE"] = frozen
    return frozen


def exposure_problem(record: dict, require: bool = True) -> str:
    """Return a refusal reason when `exposure` is missing or invalid.

    `require=False` grandfathers a legacy record that predates the field; an
    invalid value is always refused.
    """
    exposure = record.get("exposure")
    if exposure is None:
        if require:
            return (
                "exposure:missing: bound-observation/v1 requires exposure "
                "(" + ", ".join(BOUND_OBSERVATION_EXPOSURES) + ")"
            )
        return ""
    if not isinstance(exposure, str) or exposure not in BOUND_OBSERVATION_EXPOSURES:
        return (
            f"exposure:invalid:{exposure!r}: allowed "
            + ", ".join(BOUND_OBSERVATION_EXPOSURES)
        )
    ledger = record.get("exposure_record")
    if ledger is not None and (not isinstance(ledger, str) or not ledger.strip()):
        return "exposure:exposure_record-empty"
    return ""


def identity_exposure_problem(record: dict, exposure) -> str:
    """Refuse a 'sealed' identity unless the exposure is `clean-object`.

    A `development-exposed` or `unknown` target may not claim the unqualified
    `sealed-capture-adjudication` label; it must carry the matching qualifier
    (T11.96.2).  A legacy record with no exposure is not relabelled here.
    """
    if exposure is None:
        return ""
    identity = (record.get("observation") or {}).get("identity")
    if not isinstance(identity, str) or not identity:
        return "identity:missing"
    if exposure == "clean-object":
        if identity in (
            SEALED_OBSERVATION_IDENTITY,
            SEALED_OBSERVATION_IDENTITY + "/clean-object",
        ):
            return ""
        return f"identity:{identity!r}:claims-stronger-than-clean-object"
    qualifier = EXPOSURE_IDENTITY_QUALIFIER[exposure]
    expected = f"{SEALED_OBSERVATION_IDENTITY}/{qualifier}"
    if identity == SEALED_OBSERVATION_IDENTITY:
        return (
            "identity:sealed-capture-adjudication-with-exposure:"
            f"{exposure}: a sealed identity is only allowed when "
            "exposure == clean-object"
        )
    if identity != expected:
        return f"identity:{identity!r}:expected:{expected!r}:exposure:{exposure}"
    return ""


VERDICT_LINE_RE = re.compile(r"^===VERDICT=== (.+)$", re.MULTILINE)
# The authoritative adjudication event is the capture log written by
# `tools/sealed_capture.sh`: the sealed manifest, the exec constructor and the
# adjudicator's own `CheckedVerdict` line.  The kernel transcript alone does not
# carry the certificate digest (the kernel checks the statement, not the answer
# bytes that produced it), so the certificate digest is parsed from this event
# and bound to the record (T11.61.2).
CHECKED_VERDICT_RE = re.compile(r"^CheckedVerdict (.+)$", re.MULTILINE)
# Historical capture logs printed `sealed: ADMITTED:`; from T11.105.1 a fresh
# kernel verdict prints `sealed: CHECKED:`.  Both forms parse identically.
SEALED_VERDICT_RE = re.compile(
    r"^sealed: (?:ADMITTED|CHECKED): kernel rc=(-?\d+), adjudicator rc=(-?\d+)$",
    re.MULTILINE,
)
ADMITTED_RE = SEALED_VERDICT_RE
CHECKED_VERDICT_FIELDS = {
    "theorem": re.compile(r"\btheorem=(\S+)"),
    "conclusion_sha256": re.compile(r"\bconclusion_sha256=([0-9a-fA-F]{64})\b"),
    "answer_sha256": re.compile(r"\banswer_sha256=([0-9a-fA-F]{64})\b"),
    "object_sha256": re.compile(r"\bobject_sha256=([0-9a-fA-F]{64})\b"),
    "hyp": re.compile(r"\bhyp=(\S+)"),
    "frees": re.compile(r"\bfrees=(\S+)"),
    "axiom_mask": re.compile(r"\bmask=\[([0-9,\s]+)\]"),
    "source": re.compile(r"\bsource=(\S+)"),
}


def _record_path(path):
    if not isinstance(path, str) or not path.strip():
        return None
    return path if os.path.isabs(path) else os.path.join(ROOT, path)


def _self_containment_problems(task, certificate_path, statement_path):
    """Fail-closed self-containment check over an answer/query byte pair.

    T11.118.2 admission condition: an answer is admissible only when every
    identifier resolves to the answer itself, the public query, or the
    committed allowlist.  A missing module, unreadable file or scanner error is
    a refusal, never a pass.

    T11.119.4 also consults the committed existing-row strict status: a task
    classified ``pending_repair_unbound`` there cannot pass strict admission
    even if bytes were later altered to look self-contained, until the status
    report is regenerated.  Unknown (new) tasks are governed by the live scan.
    """
    if answer_self_containment is None:
        return ["self_containment:module-unavailable"]
    if not isinstance(task, str) or not task:
        return ["self_containment:task-missing"]
    answer_path = _record_path(certificate_path)
    query_path = _record_path(statement_path)
    if answer_path is None:
        return ["self_containment:certificate-path-missing"]
    if query_path is None:
        return ["self_containment:statement-path-missing"]
    try:
        problems, _scanned = answer_self_containment.check_answer_files(
            pathlib.Path(ROOT),
            task,
            pathlib.Path(answer_path),
            pathlib.Path(query_path),
        )
    except Exception as exc:  # fail closed on any checker defect
        return [f"self_containment:scan-failed:{type(exc).__name__}:{exc}"]
    problems = list(problems or [])
    if self_containment_status is None:
        problems.append("self_containment:status-module-unavailable")
    else:
        try:
            status_problem = self_containment_status.strict_gate_problem(
                task, root=ROOT
            )
        except Exception as exc:  # fail closed on any status-gate defect
            status_problem = (
                f"self_containment:status-gate-failed:{type(exc).__name__}:{exc}"
            )
        if status_problem:
            problems.append(status_problem)
    return problems


def _self_containment_refusal(task, certificate_path, statement_path):
    problems = _self_containment_problems(task, certificate_path, statement_path)
    return "; ".join(problems)


def answer_self_containment_problems(record):
    """Self-containment problems for one `bound-observation/v1` record."""
    if not isinstance(record, dict):
        return ["self_containment:record-not-an-object"]
    certificate = record.get("certificate") or {}
    statement = record.get("statement") or {}
    if not isinstance(certificate, dict) or not isinstance(statement, dict):
        return ["self_containment:certificate-or-statement-not-an-object"]
    return _self_containment_problems(
        record.get("task"), certificate.get("path"), statement.get("path")
    )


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
    """Parse the single `===VERDICT===` line of a captured kernel transcript.

    Duplicate or conflicting verdict lines are ambiguous and return None so a
    forged second line cannot override an earlier failing line.
    """
    matches = VERDICT_LINE_RE.findall(text)
    if len(matches) != 1:
        return None
    fields = {}
    for part in matches[0].split():
        if "=" in part:
            key, value = part.split("=", 1)
            fields[key] = value
    return fields


def _last_manifest_value(text: str, name: str):
    """The last `name=value` line of a sealed manifest, or None."""
    value = None
    prefix = name + "="
    for line in text.splitlines():
        if line.startswith(prefix):
            value = line[len(prefix):].strip()
    return value


def parse_adjudication_event(text: str):
    """Parse the authoritative adjudication event from a capture log.

    The event is the sealed manifest together with the adjudicator's
    `CheckedVerdict` line.  `answer_fed` is the answer copy the adjudicator was
    handed and `CheckedVerdict ... answer_sha256` is the digest the adjudicator
    consumed; both must exist and agree.  Returns a dict, or None when the log
    has no `CheckedVerdict` line or more than one (ambiguous/forged).
    """
    matches = CHECKED_VERDICT_RE.findall(text)
    if len(matches) != 1:
        return None
    line = matches[0]
    parsed = {"checked_verdict": line}
    for name, pattern in CHECKED_VERDICT_FIELDS.items():
        found = pattern.search(line)
        if found:
            parsed[name] = found.group(1)
    verdicts = SEALED_VERDICT_RE.findall(text)
    if verdicts:
        parsed["kernel_exit"] = int(verdicts[-1][0])
        parsed["adjudicator_exit"] = int(verdicts[-1][1])
    for name in (
        "task",
        "kernel",
        "adjudicator",
        "answer_fed",
        "statement",
        "object",
        "expected_statement_sha256",
        "expected_object_sha256",
    ):
        value = _last_manifest_value(text, name)
        if value is not None:
            parsed[f"manifest_{name}"] = value
    for name in (
        "answer_fed",
        "adjudicator",
        "statement",
        "object",
    ):
        value = parsed.get(f"manifest_{name}")
        if value is not None:
            digest = re.search(r"sha256=([0-9a-fA-F]{64})\b", value)
            if digest:
                parsed[f"manifest_{name}_sha256"] = digest.group(1)
    return parsed


def adjudication_event_entry(
    rel_path: str,
    text: str,
    *,
    task: str,
    certificate_sha: str,
    statement_sha: str,
    artifact_sha: str,
    statement_file_sha: str,
    adjudicator_sha: str,
):
    """Build the record's adjudication binding from the capture-log text.

    Returns `(entry, problems)`.  `entry` is only usable when `problems` is
    empty: the manifest's `answer_fed` digest, the adjudicator's
    `CheckedVerdict.answer_sha256` and the certificate bytes must name one
    digest, and the event must name the same statement, object, task and
    adjudicator as the record.  Nothing is taken from a recorded hash alone:
    the caller verifies `entry['sha256']` against the actual gzip bytes.
    """
    problems: list[str] = []
    checked_matches = CHECKED_VERDICT_RE.findall(text)
    if len(checked_matches) > 1:
        return None, [
            f"adjudication:ambiguous-checked-verdict-lines:{len(checked_matches)}"
        ]
    banners = SEALED_VERDICT_RE.findall(text)
    if len(banners) > 1:
        return None, [f"adjudication:ambiguous-sealed-banner:{len(banners)}"]
    parsed = parse_adjudication_event(text)
    if parsed is None:
        return None, ["adjudication:no-checked-verdict-line"]
    cert = (certificate_sha or "").strip().lower()
    if not is_hex64(cert):
        problems.append(f"adjudication:certificate-digest-unavailable:{cert!r}")
    checks = (
        ("answer_sha256", parsed.get("answer_sha256", "").lower(), cert),
        (
            "answer_fed_sha256",
            parsed.get("manifest_answer_fed_sha256", "").lower(),
            cert,
        ),
        (
            "conclusion_sha256",
            parsed.get("conclusion_sha256", "").lower(),
            (statement_sha or "").lower(),
        ),
        (
            "object_sha256",
            parsed.get("object_sha256", "").lower(),
            (artifact_sha or "").lower(),
        ),
        (
            "expected_statement_sha256",
            parsed.get("manifest_expected_statement_sha256", "").lower(),
            (statement_sha or "").lower(),
        ),
        (
            "expected_object_sha256",
            parsed.get("manifest_expected_object_sha256", "").lower(),
            (artifact_sha or "").lower(),
        ),
        (
            "statement_file_sha256",
            parsed.get("manifest_statement_sha256", "").lower(),
            (statement_file_sha or "").lower(),
        ),
        ("task", parsed.get("manifest_task"), task),
        ("source", parsed.get("source"), task),
        (
            "adjudicator_sha256",
            parsed.get("manifest_adjudicator_sha256", "").lower(),
            (adjudicator_sha or "").lower(),
        ),
    )
    for label, got, want in checks:
        if got != want:
            problems.append(
                f"adjudication:{label}-mismatch:event={got!r}:record={want!r}"
            )
    if parsed.get("hyp") != "0" or parsed.get("frees") != "0":
        problems.append(
            "adjudication:not-closed:"
            f"hyp={parsed.get('hyp')!r}:frees={parsed.get('frees')!r}"
        )
    mask = re.sub(r"\s+", "", parsed.get("axiom_mask") or "")
    if mask != "1,2,3":
        problems.append(f"adjudication:axiom-mask:{mask!r}")
    if parsed.get("kernel_exit") != 0 or parsed.get("adjudicator_exit") != 0:
        problems.append(
            "adjudication:nonzero-exit:"
            f"kernel={parsed.get('kernel_exit')!r}:"
            f"adjudicator={parsed.get('adjudicator_exit')!r}"
        )
    data = text.encode("utf-8")
    entry = {
        "path": rel_path,
        "encoding": "gzip",
        "bytes": len(data),
        "sha256": text_sha256(text),
        "task": task,
        "answer_sha256": cert,
        "conclusion_sha256": (statement_sha or "").lower(),
        "object_sha256": (artifact_sha or "").lower(),
        "statement_file_sha256": (statement_file_sha or "").lower(),
        "adjudicator_sha256": (adjudicator_sha or "").lower(),
        "kernel_path": parsed.get("manifest_kernel", ""),
        "adjudicator_exit": parsed.get("adjudicator_exit"),
        "kernel_exit": parsed.get("kernel_exit"),
        "checked_verdict": parsed.get("checked_verdict", ""),
    }
    return entry, problems


def _adjudication_source_path(record: dict):
    """The capture-log path a record names, or the sibling of its transcript."""
    adjudication = record.get("adjudication")
    if isinstance(adjudication, dict) and adjudication.get("path"):
        return _record_path(adjudication.get("path"))
    transcript = record.get("transcript") or {}
    transcript_path = _record_path(transcript.get("path"))
    if transcript_path:
        candidate = os.path.join(os.path.dirname(transcript_path), "capture.log.gz")
        if os.path.isfile(candidate):
            return candidate
    return None


def _rel_to_root(path: str) -> str:
    absolute = os.path.abspath(path)
    if absolute == ROOT or absolute.startswith(ROOT + os.sep):
        return os.path.relpath(absolute, ROOT)
    return absolute


def _record_adjudicator_sha(record: dict) -> str:
    engine = record.get("engine") or {}
    doc = engine.get("doc") or {} if isinstance(engine, dict) else {}
    for entry in doc.get("engine_binaries") or []:
        if isinstance(entry, dict) and entry.get("name") == "adjudicate":
            return (entry.get("sha256") or "").strip().lower()
    return ""


def build_adjudication_for_record(record: dict):
    """Read a record's capture log and build its adjudication binding.

    Returns `(entry, problems)`.  A missing log, or an event that does not name
    the record's certificate, statement, object, statement file and adjudicator,
    is reported; the record is not silently given a binding.
    """
    path = _adjudication_source_path(record)
    if path is None or not os.path.isfile(path):
        return None, [f"capture-log-unavailable:{path!r}"]
    try:
        with open(path, "rb") as handle:
            raw = handle.read()
        text = gzip.decompress(raw).decode("utf-8", "replace")
    except (OSError, gzip.BadGzipFile, EOFError) as exc:
        return None, [f"capture-log-unreadable:{exc}"]
    statement = record.get("statement") or {}
    certificate = record.get("certificate") or {}
    artifact = record.get("artifact") or {}
    return adjudication_event_entry(
        _rel_to_root(path),
        text,
        task=record.get("task") or "",
        certificate_sha=(certificate.get("sha256") or "").strip().lower(),
        statement_sha=(statement.get("expected_statement_sha256") or "")
        .strip()
        .lower(),
        artifact_sha=(artifact.get("sha256") or "").strip().lower(),
        statement_file_sha=(statement.get("file_sha256") or "").strip().lower(),
        adjudicator_sha=_record_adjudicator_sha(record),
    )


def recompute_bound_observation(
    record: dict,
    check_recorded_keys: bool = True,
    require_exposure: bool | None = None,
):
    """Recompute every component of one bound observation from its bytes.

    Returns `(problems, recomputed)`.  `problems` is empty only when each of
    the seven `K_proof` components, both `K_construction` inputs, both remaining
    `K_observation` inputs and all three keys agree with what is recorded.  The
    transcript's own verdict line is also required to name the bound statement,
    artifact, mask, hypothesis count and free-variable count: the structured
    verdict is never taken on trust.  The `adjudication` event is required too:
    its recorded bytes are re-hashed, and its `CheckedVerdict.answer_sha256` and
    manifest `answer_fed` digest must equal the certificate component (T11.61.2).

    `check_recorded_keys=False` skips only the comparison against the record's
    stored `keys` block; every byte and every component is still recomputed.
    `--recompute-records` uses it to migrate records across a key-split change
    without re-running a proof.

    `require_exposure` controls the required `exposure` field (T11.96.1): `None`
    derives it from the benchmark ledger (legacy benchmark rows are grandfathered,
    non-benchmark records are required to carry it), `True` always requires it and
    `False` grandfathers it; an invalid value is always refused.  The
    `observation.identity` must not claim `sealed-capture-adjudication` unless the
    exposure is `clean-object` (T11.96.2).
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
    # T11.96.1/T11.96.2: exposure travels with the record, and a 'sealed'
    # identity is only allowed for a clean-object target.  Legacy benchmark
    # observations (which this tool may not rewrite) are grandfathered; every
    # non-benchmark record must carry an exposure.
    if require_exposure is None:
        require_exposure = task not in _benchmark_tasks()
    exposure = record.get("exposure")
    exposure_issue = exposure_problem(record, require=require_exposure)
    if exposure_issue:
        problems.append(exposure_issue)
    else:
        identity_issue = identity_exposure_problem(record, exposure)
        if identity_issue:
            problems.append(identity_issue)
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

    # T11.118.2: the permanent admission condition.  An answer is not admissible
    # unless it is self-contained against its public query and the committed
    # allowlist; unbound proof-local identifiers or unreadable bytes fail closed.
    for containment_problem in answer_self_containment_problems(record):
        problems.append(containment_problem)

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

    engine_live: list[tuple[str, str, str]] = []
    # T11.90.1: current-engine freshness is a *separate* cell from historical
    # observation validity.  The observation records the engine that produced
    # it; whether the current freeze still carries those bytes is reported as
    # `engine_freeze_match` and never erases K_construction or K_observation.
    engine_freeze_match: dict = {
        "value": "unknown",
        "recorded_cargo_lock_sha256": None,
        "current_cargo_lock_sha256": None,
        "recorded_dependency_closure": None,
        "current_dependency_closure": None,
        "cargo_lock_match": False,
        "dependency_closure_match": False,
        "reason": "current_evidence-unavailable",
    }
    if current_evidence is None:
        problems.append("current_evidence-unavailable")
        components["engine"] = None
        components["kernel"] = None
    else:
        engine = record.get("engine") or {}
        engine_doc = engine.get("doc")
        engine_doc_readable = isinstance(engine_doc, dict) and bool(engine_doc)
        if not engine_doc_readable:
            # An engine descriptor that cannot be read is an internal defect:
            # there is nothing to recompute the identity from.  This refuses;
            # it is not a freshness question.
            problems.append("engine:doc-unreadable")
            engine_doc = {}
            engine_freeze_match["reason"] = "engine-doc-unreadable"
        # The engine is construction provenance, not a proof component.  The
        # identity is recomputed from the recorded engine document (which binds
        # the binaries it names).  Whether those binaries are still the bytes on
        # disk is reported separately as `engine_live_bytes`, because a rebuilt
        # engine over identical proof bytes must not change K_proof
        # (T11.60.1.1).
        for index, entry in enumerate(engine_doc.get("engine_binaries") or []):
            label = f"engine.binaries[{index}]"
            if not isinstance(entry, dict) or not all(
                field in entry for field in ("path", "bytes", "sha256", "present")
            ):
                problems.append(f"{label}:incomplete-record")
                continue
            if entry.get("present") is not True:
                problems.append(f"{label}:recorded-absent")
                continue
            recorded = (entry.get("sha256") or "").strip().lower()
            if not is_hex64(recorded):
                problems.append(f"{label}:digest-unrecorded:{recorded!r}")
                continue
            full = _record_path(entry["path"])
            if full is None or not os.path.isfile(full):
                engine_live.append((label, "unknown", f"bytes-unavailable:{entry['path']}"))
                continue
            actual = file_sha256(full)
            if actual == recorded:
                engine_live.append((label, "yes", ""))
            else:
                engine_live.append(
                    (label, "no", f"recorded={recorded}:actual={actual}")
                )
        # The recorded Cargo.lock is capture-time provenance.  The file on disk
        # today is *current* engine state, not the bytes the observation
        # recorded, so we verify the record's internal shape (a present record
        # with a well-formed digest) and never re-hash the live lock.  Whether
        # the recorded engine still matches the current freeze is the separate,
        # non-fatal `engine_freeze_match` cell below (T11.90.1).
        cargo_lock_entry = engine_doc.get("cargo_lock")
        recorded_lock = ""
        if engine_doc_readable:
            if not isinstance(cargo_lock_entry, dict):
                problems.append("engine.cargo_lock:not-an-object")
            else:
                if not all(
                    field in cargo_lock_entry
                    for field in ("path", "bytes", "sha256", "present")
                ):
                    problems.append("engine.cargo_lock:incomplete-record")
                if cargo_lock_entry.get("present") is not True:
                    problems.append("engine.cargo_lock:recorded-absent")
                recorded_lock = (
                    (cargo_lock_entry.get("sha256") or "").strip().lower()
                )
                if not is_hex64(recorded_lock):
                    problems.append(
                        "engine.cargo_lock:digest-unrecorded:"
                        f"{recorded_lock!r}"
                    )
                    recorded_lock = ""
        closure = engine_doc.get("dependency_closure")
        if engine_doc_readable:
            if not isinstance(closure, list):
                problems.append("engine.dependency_closure:malformed")
                closure = None
            engine_freeze_match["recorded_cargo_lock_sha256"] = (
                recorded_lock or None
            )
            engine_freeze_match["recorded_dependency_closure"] = closure
            if isinstance(frozen_doc, dict):
                frozen_lock = (
                    (frozen_doc.get("cargo_lock") or {}).get("sha256") or ""
                ).strip().lower()
                frozen_closure = frozen_doc.get("dependency_closure")
                engine_freeze_match["current_cargo_lock_sha256"] = frozen_lock or None
                engine_freeze_match["current_dependency_closure"] = frozen_closure
                lock_match = bool(recorded_lock) and recorded_lock == frozen_lock
                closure_match = (
                    isinstance(closure, list) and closure == frozen_closure
                )
                engine_freeze_match["cargo_lock_match"] = lock_match
                engine_freeze_match["dependency_closure_match"] = closure_match
                if lock_match and closure_match:
                    engine_freeze_match["value"] = "yes"
                    engine_freeze_match["reason"] = ""
                else:
                    engine_freeze_match["value"] = "no"
                    engine_freeze_match["reason"] = (
                        "engine-freeze-mismatch:"
                        f"cargo_lock recorded={recorded_lock or 'unavailable'}:"
                        f"current={frozen_lock or 'unavailable'}"
                        + (
                            ""
                            if closure_match
                            else ";dependency_closure=differs"
                        )
                    )
            else:
                engine_freeze_match["reason"] = "frozen-descriptor-unreadable"
        try:
            engine_sha = current_evidence.engine_identity_from_doc(engine_doc)
        except Exception as exc:  # pragma: no cover - defensive
            engine_sha = None
            problems.append(f"engine:identity-error:{exc}")
        recorded_engine = (engine.get("identity_sha256") or "").strip().lower()
        if not is_hex64(engine_sha or ""):
            problems.append("engine:identity-unavailable")
        elif not is_hex64(recorded_engine):
            problems.append("engine:identity-sha256-missing")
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

        # The construction configuration is provenance of *how* the answer was
        # built: the armed recipe (arch, emission path, capture driver, exec
        # constructor).  It is not a proof component; it is the second input of
        # K_construction together with the engine (T11.60.1.1).
        configuration_sha = configuration_identity(record)
        recorded_configuration = (
            (record.get("configuration") or {}).get("sha256")
            if isinstance(record.get("configuration"), dict)
            else record.get("configuration_sha256")
        )
        if not is_hex64(configuration_sha or ""):
            problems.append("configuration:identity-unavailable")
        else:
            recorded_configuration = (recorded_configuration or "").strip().lower()
            if recorded_configuration and recorded_configuration != configuration_sha:
                problems.append(
                    "configuration:identity-mismatch:"
                    f"recorded={recorded_configuration}:recomputed={configuration_sha}"
                )
        components["configuration"] = (
            configuration_sha if is_hex64(configuration_sha or "") else None
        )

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

    # T11.61.2: the adjudication event must bind the certificate digest the
    # adjudicator consumed.  The certificate file, the event's
    # `CheckedVerdict.answer_sha256` and its `answer_fed` manifest digest must
    # all name one digest; a record whose transcript checked different
    # certificate bytes is refused even when every recorded hash was recomputed.
    adjudication = record.get("adjudication") or {}
    adjudication_text = None
    if not isinstance(adjudication, dict) or not adjudication:
        problems.append("adjudication:not-recorded")
    else:
        adjudication_path = _record_path(adjudication.get("path"))
        if adjudication_path is None or not os.path.isfile(adjudication_path):
            problems.append(
                f"adjudication:bytes-unavailable:{adjudication.get('path')!r}"
            )
        else:
            try:
                with open(adjudication_path, "rb") as handle:
                    raw = handle.read()
                if (adjudication.get("encoding") or "") == "gzip":
                    raw = gzip.decompress(raw)
                adjudication_text = raw.decode("utf-8", "replace")
                actual_len = len(raw)
                actual_sha = hashlib.sha256(raw).hexdigest()
            except (OSError, gzip.BadGzipFile, EOFError) as exc:
                problems.append(f"adjudication:unreadable:{exc}")
            else:
                if adjudication.get("bytes") != actual_len:
                    problems.append(
                        "adjudication:bytes-mismatch:"
                        f"recorded={adjudication.get('bytes')!r}:actual={actual_len}"
                    )
                recorded = (adjudication.get("sha256") or "").strip().lower()
                if recorded != actual_sha:
                    problems.append(
                        "adjudication:sha256-mismatch:"
                        f"recorded={recorded}:actual={actual_sha}"
                    )
    if adjudication_text is not None:
        parsed = parse_adjudication_event(adjudication_text)
        cert_component = components.get("certificate")
        recorded_answer = (adjudication.get("answer_sha256") or "").strip().lower()
        if not is_hex64(recorded_answer):
            problems.append(
                f"adjudication:answer-digest-unrecorded:{recorded_answer!r}"
            )
        elif cert_component and recorded_answer != cert_component:
            problems.append(
                "adjudication:answer-digest-disagrees-with-certificate:"
                f"recorded={recorded_answer}:certificate={cert_component}"
            )
        if parsed is None:
            problems.append("adjudication:no-checked-verdict-line")
        else:
            mask = re.sub(r"\s+", "", parsed.get("axiom_mask") or "")
            checks = (
                (
                    "answer_sha256",
                    parsed.get("answer_sha256", "").lower(),
                    cert_component,
                ),
                (
                    "answer_fed_sha256",
                    parsed.get("manifest_answer_fed_sha256", "").lower(),
                    cert_component,
                ),
                (
                    "conclusion_sha256",
                    parsed.get("conclusion_sha256", "").lower(),
                    components.get("statement"),
                ),
                (
                    "object_sha256",
                    parsed.get("object_sha256", "").lower(),
                    components.get("artifact"),
                ),
                (
                    "expected_statement_sha256",
                    parsed.get("manifest_expected_statement_sha256", "").lower(),
                    components.get("statement"),
                ),
                (
                    "expected_object_sha256",
                    parsed.get("manifest_expected_object_sha256", "").lower(),
                    components.get("artifact"),
                ),
                (
                    "statement_file_sha256",
                    parsed.get("manifest_statement_sha256", "").lower(),
                    (statement.get("file_sha256") or "").strip().lower(),
                ),
                ("task", parsed.get("manifest_task"), task),
                ("source", parsed.get("source"), task),
                (
                    "adjudicator_sha256",
                    parsed.get("manifest_adjudicator_sha256", "").lower(),
                    _record_adjudicator_sha(record),
                ),
            )
            for name, got, want in checks:
                if got != want:
                    problems.append(
                        f"adjudication:{name}-mismatch:event={got!r}:record={want!r}"
                    )
            if parsed.get("hyp") != "0" or parsed.get("frees") != "0":
                problems.append(
                    "adjudication:not-closed:"
                    f"hyp={parsed.get('hyp')!r}:frees={parsed.get('frees')!r}"
                )
            if mask != "1,2,3":
                problems.append(f"adjudication:axiom-mask:{mask!r}")
            if (
                parsed.get("kernel_exit") != 0
                or parsed.get("adjudicator_exit") != 0
            ):
                problems.append(
                    "adjudication:nonzero-exit:"
                    f"kernel={parsed.get('kernel_exit')!r}:"
                    f"adjudicator={parsed.get('adjudicator_exit')!r}"
                )
            recorded_kernel = adjudication.get("kernel_path")
            if recorded_kernel and parsed.get("manifest_kernel") != recorded_kernel:
                problems.append(
                    "adjudication:kernel-path-mismatch:"
                    f"event={parsed.get('manifest_kernel')!r}:"
                    f"record={recorded_kernel!r}"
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
    construction_key, construction_reason = compute_construction_key(components)
    components["construction_key"] = (
        construction_key if is_hex64(construction_key) else None
    )
    observation_key, observation_reason = compute_observation_key(components)
    keys = record.get("keys") or {}
    recorded_proof = (keys.get("K_proof") or "").strip().lower()
    recorded_construction_key = (keys.get("K_construction") or "").strip().lower()
    recorded_observation_key = (keys.get("K_observation") or "").strip().lower()
    if not is_hex64(proof_key):
        problems.append(f"K_proof:unavailable:{proof_reason}")
    elif check_recorded_keys and recorded_proof != proof_key:
        problems.append(
            f"K_proof:mismatch:recorded={recorded_proof}:recomputed={proof_key}"
        )
    if not is_hex64(construction_key):
        problems.append(f"K_construction:unavailable:{construction_reason}")
    elif check_recorded_keys and recorded_construction_key != construction_key:
        problems.append(
            "K_construction:mismatch:"
            f"recorded={recorded_construction_key}:recomputed={construction_key}"
        )
    if not is_hex64(observation_key):
        problems.append(f"K_observation:unavailable:{observation_reason}")
    elif check_recorded_keys and recorded_observation_key != observation_key:
        problems.append(
            "K_observation:mismatch:"
            f"recorded={recorded_observation_key}:recomputed={observation_key}"
        )

    recomputed = {
        "task": task,
        "components": components,
        "K_proof": proof_key,
        "K_construction": construction_key,
        "K_observation": observation_key,
        "proof_reason": proof_reason,
        "construction_reason": construction_reason,
        "observation_reason": observation_reason,
        "engine_live_bytes": engine_live,
        "engine_freeze_match": engine_freeze_match,
    }
    return problems, recomputed


def current_artifact_supersession(record, task, components, emission, audit):
    """Whether a bound record may supply the certificate for the current artifact.

    This is deliberately narrow.  The historical row must have **no**
    certificate (the audited answer is not reproduced by the current emitter,
    so `certificate_evidence` returned `None`); the emission census must record a
    different current emission (`matches = no`); the bound record must bind
    exactly that current emission as its certificate; and the historical audit
    digest must agree on both sides.  Anything else is a contradiction and
    leaves the record unused.
    """
    if not isinstance(record, dict):
        return False
    if record.get("certificate_origin") != "current-emission":
        return False
    if is_hex64(components.get("certificate") or ""):
        return False
    census = emission.get(task) or {}
    if (census.get("matches") or "").strip() != "no":
        return False
    census_emitted = (census.get("emitted_sha256") or "").strip().lower()
    census_audit = (census.get("audit_sha256") or "").strip().lower()
    if not is_hex64(census_emitted) or not is_hex64(census_audit):
        return False
    if census_emitted == census_audit:
        return False
    audited = ((audit or {}).get("answer_sha256") or "").strip().lower()
    if is_hex64(audited) and census_audit != audited:
        return False
    certificate = record.get("certificate") or {}
    bound_certificate = (certificate.get("sha256") or "").strip().lower()
    if bound_certificate != census_emitted:
        return False
    if (certificate.get("audit_answer_sha256") or "").strip().lower() != census_audit:
        return False
    supersedes = record.get("certificate_supersedes") or {}
    if (supersedes.get("current_emission_sha256") or "").strip().lower() != census_emitted:
        return False
    if (
        supersedes.get("historical_audit_answer_sha256") or ""
    ).strip().lower() != census_audit:
        return False
    return True


def _project_row(generated_header, row, committed_header):
    """Project a generated row onto the committed table's column schema.

    The committed `evidence-dimensions.csv` may predate the policy/assessment
    columns the current generator emits.  A targeted update must not change the
    header or any other row, so only the named task's row is rewritten and only
    in the columns the committed table already carries.
    """
    record = dict(zip(generated_header, row))
    return [record.get(name, "") for name in committed_header]


def apply_update_task(opts, task, generated_header, out_row, key_record) -> int:
    """`--update-task TASK`: write exactly one folded row into the table.

    The caller has already folded the full evidence state (audit, emission
    census and, when supplied, bound observations) for this task.  Only the
    named task's line is replaced; the header, every other line and the file's
    line endings are copied byte-for-byte, so the other historical rows are
    never touched.  When the fold superseded an unreproduced audited
    certificate, a `current-artifact-supersession.json` record is generated
    from the bound observation and the census, naming both digests and the
    claim explicitly.
    """
    import io

    path = opts["out"]
    with open(path, "rb") as handle:
        raw = handle.read()
    terminator = "\r\n" if b"\r\n" in raw else "\n"
    text = raw.decode("utf-8")
    lines = text.split(terminator)
    if not lines or not lines[0].strip():
        print(f"refusing: {path} has no header", file=sys.stderr)
        return 2
    committed_header = next(csv.reader([lines[0]]))
    if "task" not in committed_header:
        print(f"refusing: {path} has no task column", file=sys.stderr)
        return 2
    task_index = committed_header.index("task")
    target_index = None
    for index, line in enumerate(lines):
        if index == 0 or not line:
            continue
        fields = next(csv.reader([line]), [])
        if len(fields) > task_index and fields[task_index] == task:
            target_index = index
            break
    if target_index is None:
        print(f"refusing: {task} is not a row in {path}", file=sys.stderr)
        return 2

    before = dict(
        zip(committed_header, next(csv.reader([lines[target_index]]), []))
    )
    projected = _project_row(generated_header, out_row, committed_header)
    buffer = io.StringIO()
    csv.writer(buffer, lineterminator="").writerow(projected)
    lines[target_index] = buffer.getvalue()
    _atomic_write_text(path, terminator.join(lines))
    after = dict(zip(committed_header, projected))

    supersedes = key_record.get("supersedes") if key_record.get(
        "certificate_superseded"
    ) else None
    if isinstance(supersedes, dict):
        historical = (supersedes.get("historical_audit_answer_sha256") or "").strip().lower()
        current = (supersedes.get("current_emission_sha256") or "").strip().lower()
        certificate = (key_record.get("components") or {}).get("certificate")
        if is_hex64(historical) and is_hex64(current):
            document = {
                "schema": "tekmerion.current-artifact-supersession/1",
                "generated_by": "tools/evidence_dimensions.py --update-task",
                "current_artifact_supersession": {
                    "claim": supersedes.get("claim")
                    or "E11.60.1-current-artifact",
                    "task": task,
                    "historical_audit_answer_sha256": historical,
                    "current_emission_sha256": current,
                    "emission_row_matches": supersedes.get("emission_row_matches")
                    or "no",
                    "observation": key_record.get("observation_path"),
                    "observation_sha256": key_record.get("observation_sha256"),
                    "admitted_certificate_sha256": certificate,
                    "proof_key": key_record.get("proof_key"),
                    "currently_reproducible": key_record.get("reproducible"),
                    "currently_reproducible_reason": key_record.get(
                        "reproducible_reason"
                    ),
                    "reason": supersedes.get("reason"),
                },
                "note": (
                    "Current-artifact supersession only: the historical audited "
                    "answer remains the audited capture-time identity, while the "
                    "current emission was re-adjudicated against the same "
                    "approved statement and object. Coverage is unchanged and no "
                    "benchmark row is added."
                ),
            }
            _atomic_write_json(CURRENT_ARTIFACT_SUPERSESSION, document)
            print(f"wrote {_repo_relative(CURRENT_ARTIFACT_SUPERSESSION)}")

    print(f"updated {_repo_relative(path)}")
    print(f"  task {task}")
    for name in (
        "evidence_key",
        "currently_reproducible",
        "currently_admissible",
        "independently_constructed",
    ):
        print(f"  {name}: {before.get(name)!r} -> {after.get(name)!r}")
    components = key_record.get("components") or {}
    print("  evidence-key components:")
    for name in PROOF_KEY_COMPONENTS:
        print(f"    {name}={components.get(name) or 'unavailable'}")
    print(f"    proof_key={key_record.get('proof_key')}")
    print(f"    construction_key={key_record.get('construction_key')}")
    print(f"    observation_key={key_record.get('observation_key')}")
    return 0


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
        recomputed["record"] = record
        recomputed["path"] = _repo_relative(path)
        recomputed["sha256"] = file_sha256(path)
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
    print(f"  K_construction {recomputed['K_construction']}")
    print(f"  K_observation {recomputed['K_observation']}")
    live = recomputed.get("engine_live_bytes") or []
    if live:
        print(
            "  engine_live_bytes "
            + ",".join(f"{name}={status}" for name, status, _r in live)
        )
    freeze = recomputed.get("engine_freeze_match") or {}
    if freeze:
        print(
            "  engine_freeze_match "
            f"{freeze.get('value') or 'unknown'} "
            f"cargo_lock={freeze.get('recorded_cargo_lock_sha256') or 'unavailable'}"
            f"/{freeze.get('current_cargo_lock_sha256') or 'unavailable'}"
        )
    print("admitted 1")
    return 0


def check_bound_observations_strict(path: str) -> int:
    """`--admit-strict DIR|RECORD`: strict admission over bound observations.

    Each record is recomputed from the bytes it names (artifact, statement file,
    certificate, semantics model, dependency counts, target manifest, engine
    binaries, HOL entry/library/scripts, the captured transcript).  All seven
    `K_proof` components, both `K_construction` inputs and both remaining
    `K_observation` inputs must be present and the three keys must reproduce.
    The record's `adjudication` block must also bind the certificate digest the
    capture transcript consumed; a record without it, or one whose event names
    different certificate bytes, is refused.  An empty directory is refused.

    T11.69.8 / T11.96.3: the population is reported exactly as it stands on disk --
    every task directory with an `observation.json` or a `refusal.json` is counted --
    and the summary is split into the `official_accepted` benchmark rows and the
    extra (non-benchmark) observations, so a population-2 theorem is never folded
    into the benchmark ratio.
    """
    refusal_only: list[tuple[str, str]] = []
    if os.path.isdir(path):
        entries = []
        for name in sorted(os.listdir(path)):
            task_dir = os.path.join(path, name)
            candidate = os.path.join(task_dir, "observation.json")
            if os.path.isfile(candidate):
                entries.append((name, candidate))
            elif os.path.isfile(os.path.join(task_dir, "refusal.json")):
                reason = ""
                label = name
                try:
                    refusal = load_json(os.path.join(task_dir, "refusal.json")) or {}
                    reason = str(refusal.get("reason") or "")
                    label = str(refusal.get("task") or name)
                except (OSError, json.JSONDecodeError):
                    reason = ""
                refusal_only.append((label, reason))
        if not entries and not refusal_only:
            print(
                "admission_mode strict "
                "(every mandatory component present, recomputed, bytes verified)"
            )
            print("observations 0")
            print("admitted 0")
            print("refused 1")
            print("  refuse (table): empty-table")
            return 1
    else:
        entries = [(os.path.basename(os.path.dirname(path)) or path, path)]

    admitted: list[str] = []
    refusals: list[tuple[str, str]] = []
    engine_live_no = 0
    engine_live_unknown = 0
    engine_freeze_yes = 0
    engine_freeze_no = 0
    engine_freeze_unknown = 0
    for label, record_path in entries:
        try:
            with open(record_path, "r", encoding="utf-8") as handle:
                record = json.load(handle)
        except (OSError, json.JSONDecodeError) as exc:
            refusals.append((label, f"unreadable:{exc}"))
            continue
        task = record.get("task", label) if isinstance(record, dict) else label
        problems, recomputed = recompute_bound_observation(record)
        for _name, status, _reason in recomputed.get("engine_live_bytes") or []:
            if status == "no":
                engine_live_no += 1
            elif status == "unknown":
                engine_live_unknown += 1
        freeze_value = (recomputed.get("engine_freeze_match") or {}).get("value")
        if freeze_value == "yes":
            engine_freeze_yes += 1
        elif freeze_value == "no":
            engine_freeze_no += 1
        else:
            engine_freeze_unknown += 1
        if problems:
            refusals.append((task, "; ".join(problems[:3])))
        else:
            admitted.append(task)

    total = len(entries) + len(refusal_only)
    refused = len(refusals) + len(refusal_only)
    benchmark = _benchmark_tasks()
    benchmark_admitted = sum(1 for task in admitted if task in benchmark)
    extra_admitted = len(admitted) - benchmark_admitted
    benchmark_refused = sum(
        1 for task, _reason in refusals if task in benchmark
    ) + sum(1 for task, _reason in refusal_only if task in benchmark)
    extra_refused = refused - benchmark_refused
    print(
        "admission_mode strict "
        "(every mandatory component present, recomputed, bytes verified)"
    )
    print(f"observations {total}")
    print(f"admitted {len(admitted)}")
    for task in admitted:
        print(f"  admit {task}")
    print(f"refused {refused}")
    for task, reason in refusals:
        print(f"  refuse {task}: {reason}")
    for task, reason in refusal_only:
        print(f"  refuse {task}: recorded-refusal:{reason or '-'}")
    print(
        f"denominator {len(admitted)} admitted, {refused} refused, of {total} "
        f"(benchmark {benchmark_admitted}/{benchmark_admitted + benchmark_refused}, "
        f"extra {extra_admitted}/{extra_admitted + extra_refused})"
    )
    print(
        "engine_live_bytes "
        f"mismatch={engine_live_no} unknown={engine_live_unknown} "
        "(construction pin retained; not a K_proof input)"
    )
    print(
        "engine_freeze_match "
        f"yes={engine_freeze_yes} no={engine_freeze_no} "
        f"unknown={engine_freeze_unknown} "
        "(current freshness; historical validity unaffected)"
    )
    return 0 if not refusals else 1


def recompute_records(directory: str) -> int:
    """`--recompute-records DIR`: re-derive every record from its bytes.

    The `adjudication` block is rebuilt from the record's capture log and the
    `keys` block (`K_proof`, `K_construction`, `K_observation`) is recomputed.
    The captured kernel transcript, answers, statements and every other recorded
    field are left byte-identical.  A record whose bytes no longer reproduce, or
    whose adjudication event does not bind its certificate, is reported and left
    untouched: the migration never fabricates a binding or a key.
    """
    if not os.path.isdir(directory):
        print(f"refusing: not a directory: {directory}")
        return 2
    total = 0
    updated = 0
    rebound = 0
    failed: list[tuple[str, str]] = []
    for name in sorted(os.listdir(directory)):
        record_path = os.path.join(directory, name, "observation.json")
        if not os.path.isfile(record_path):
            continue
        total += 1
        try:
            with open(record_path, "r", encoding="utf-8") as handle:
                record = json.load(handle)
        except (OSError, json.JSONDecodeError) as exc:
            failed.append((name, f"unreadable:{exc}"))
            continue
        adjudication, adjudication_problems = build_adjudication_for_record(record)
        if adjudication_problems:
            failed.append(
                (record.get("task", name), "; ".join(adjudication_problems[:3]))
            )
            continue
        had_adjudication = bool(record.get("adjudication"))
        record["adjudication"] = adjudication
        problems, recomputed = recompute_bound_observation(
            record, check_recorded_keys=False
        )
        if problems:
            failed.append((record.get("task", name), "; ".join(problems[:3])))
            continue
        keys = record.get("keys") if isinstance(record.get("keys"), dict) else {}
        keys["K_proof"] = recomputed["K_proof"]
        keys["K_construction"] = recomputed["K_construction"]
        keys["K_observation"] = recomputed["K_observation"]
        record["keys"] = keys
        temporary = record_path + ".tmp"
        with open(temporary, "w", encoding="utf-8") as handle:
            json.dump(record, handle, indent=1, sort_keys=True)
            handle.write("\n")
        os.replace(temporary, record_path)
        updated += 1
        if not had_adjudication:
            rebound += 1

    print(f"records {total}")
    print(f"recomputed {updated}")
    print(f"adjudication_bound {rebound}")
    print(f"failed {len(failed)}")
    for task, reason in failed:
        print(f"  failed {task}: {reason}")
    return 0 if not failed else 1


def check_emission(path: str) -> int:
    rows = read_csv_rows(path)
    tasks = {row.get("task", "") for row in rows}
    cache = emitter_cache_for(tasks)
    source_identity = emitter_source_identity()
    not_reproducible = 0
    for row in rows:
        task = row.get("task", "")
        value, reason = current_emission_dimension(
            task, {}, {task: row}, cache, source_identity=source_identity
        )
        if value != "yes":
            not_reproducible += 1
            print(f"  {task}: currently_reproducible={value} reason={reason}")
    # The binary digest and the source identity are separate reports.  The
    # decision above is source-bound; the debug binary digest is shown for
    # information and never used to invalidate a source-matched row.
    print(f"emitter_source_sha256 {source_identity}")
    for arch in sorted(cache):
        print(f"emitter_binary_sha256 {arch}={cache[arch] or 'missing'}")
    print(f"rows {len(rows)}")
    print(f"currently_reproducible_yes {len(rows) - not_reproducible}")
    print(f"currently_reproducible_not_yes {not_reproducible}")
    return 0 if not_reproducible == 0 else 1


def refresh_emission(path: str, construction_records_dir: str = CONSTRUCTION_RECORDS) -> int:
    """Recompute only the emission dimension in a committed table (T11.96.6).

    A full `evidence_dimensions.py` run re-derives every cell, including the
    construction/observation keys, which move when the live engine is not the
    frozen engine.  That is a policy event, not an emission refresh.  This mode
    keeps every other cell byte-for-byte and rewrites **only**
    `currently_reproducible` and `currently_reproducible_reason` from the
    current census and the current emitter source identity.

    The input is measured: nothing is typed.  Rows whose emission is unchanged
    are left alone, so the diff is exactly the rows the census moved.
    """
    import io

    with open(path, "rb") as handle:
        raw = handle.read()
    terminator = "\r\n" if b"\r\n" in raw else "\n"
    text = raw.decode("utf-8")
    lines = text.split(terminator)
    if not lines or not lines[0].strip():
        print(f"refusing: {path} has no header", file=sys.stderr)
        return 2
    header = next(csv.reader([lines[0]]))
    for name in ("task", "currently_reproducible", "currently_reproducible_reason"):
        if name not in header:
            print(f"refusing: {path} has no {name!r} column", file=sys.stderr)
            return 2
    task_index = header.index("task")
    value_index = header.index("currently_reproducible")
    reason_index = header.index("currently_reproducible_reason")

    emission = load_csv_map(CURRENT_EMISSION)
    audit_doc = load_json(AUDIT) if os.path.exists(AUDIT) else {"tasks": []}
    audit = {
        str(item.get("task")): item
        for item in audit_doc.get("tasks", [])
        if isinstance(item, dict)
    }
    construction_records, construction_problems = load_construction_records(
        construction_records_dir
    )
    for name, problem in construction_problems:
        print(f"  construction-record {name}: {problem}")

    parsed = []
    tasks = set()
    for index in range(1, len(lines)):
        if not lines[index]:
            parsed.append(None)
            continue
        fields = next(csv.reader([lines[index]]), [])
        if len(fields) <= task_index:
            parsed.append(None)
            continue
        parsed.append(fields)
        tasks.add(fields[task_index])

    cache = emitter_cache_for(tasks)
    source_identity = emitter_source_identity()

    changed = 0
    for index, fields in enumerate(parsed, start=1):
        if fields is None:
            continue
        while len(fields) <= max(value_index, reason_index):
            fields.append("")
        task = fields[task_index]
        value, reason = current_emission_dimension(
            task,
            audit.get(task),
            emission,
            cache,
            construction_records.get(task),
            source_identity=source_identity,
        )
        if fields[value_index] == value and fields[reason_index] == reason:
            continue
        fields[value_index] = value
        fields[reason_index] = reason
        buffer = io.StringIO()
        csv.writer(buffer, lineterminator="").writerow(fields)
        lines[index] = buffer.getvalue()
        changed += 1

    _atomic_write_text(path, terminator.join(lines))
    print(f"refreshed {_repo_relative(path)}")
    print(f"  rows {len(tasks)}")
    print(f"  changed {changed}")
    print(f"  emitter_source_sha256 {source_identity}")
    return 0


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


def check_authenticity(
    path: str, policy=None, require_policy: bool = False
) -> int:
    """Recompute digests from bytes; never infer authenticity from a hash alone.

    A CSV table is checked per row (artifact, statement, certificate).  A JSON
    descriptor is checked artifact by artifact.  The result is a distinct output
    from key consistency: `yes` only when every checked byte set matches, `no`
    on a mismatch, `unknown` when the bytes are unavailable.  For a frozen
    descriptor the inventory policy is printed; `require_policy=True` refuses an
    undeclared policy (T11.60.1.5).
    """
    if path.lower().endswith(".json"):
        if require_policy and not inventory_policy_declared(policy):
            print(
                "refusing: the dependency-inventory policy is undeclared; pass "
                f"--inventory-policy {INVENTORY_POLICY} to authenticate a recorded "
                "inventory (it is not exhaustive closure)"
            )
            return 2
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
        declared = policy if inventory_policy_declared(policy) else "undeclared"
        print(f"inventory_policy {declared}")
        print(
            "inventory_scope "
            + (
                INVENTORY_POLICY_REASON
                if inventory_policy_declared(policy)
                else "no policy declared: validating the recorded artifacts is not "
                "proof that the inventory is complete"
            )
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
        "a" * 64,
        "",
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
        "b" * 64,
        "",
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
    check("key is unavailable when the kernel is unbound", key_a == "unknown")
    check(
        "key reason names the unbound kernel",
        "kernel" in reason_a and "engine" not in reason_a,
    )

    # A row that does record adjudication-time digests binds them.
    bound_row = dict(
        row_a,
        engine_sha256="2" * 64,
        kernel_environment_sha256="3" * 64,
        configuration_sha256="5" * 64,
    )
    comps_bound, reasons_bound = evidence_components(
        task_a,
        bindings,
        "yes",
        expected,
        "yes",
        {"answer_sha256": "a" * 64},
        "yes",
        "a" * 64,
        "",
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
    check(
        "the engine is not a K_proof component",
        "engine" not in PROOF_KEY_COMPONENTS,
    )

    # T11.60.1.1: identical proof bytes under two engine versions share K_proof
    # and differ in K_construction / K_observation; a kernel change moves K_proof.
    engine_a = "2" * 64
    engine_b = "6" * 64
    kernel_x = "3" * 64
    kernel_y = "4" * 64
    base_components = {
        name: "8" * 64 for name in PROOF_KEY_COMPONENTS
    }
    base_components.update(
        {
            "kernel": kernel_x,
            "engine": engine_a,
            "configuration": "7" * 64,
            "observation_sha256": "9" * 64,
            "transcript_sha256": "a" * 64,
            "verdict": "b" * 64,
        }
    )
    engine_b_components = dict(base_components, engine=engine_b)
    kernel_y_components = dict(base_components, kernel=kernel_y)
    proof_a, _ = compute_evidence_key(base_components)
    proof_engine_b, _ = compute_evidence_key(engine_b_components)
    proof_kernel_y, _ = compute_evidence_key(kernel_y_components)
    construction_a, _ = compute_construction_key(base_components)
    construction_engine_b, _ = compute_construction_key(engine_b_components)
    observation_a, _ = compute_observation_key(dict(base_components, proof_key=proof_a))
    observation_engine_b, _ = compute_observation_key(
        dict(engine_b_components, proof_key=proof_engine_b)
    )
    check(
        "identical proof bytes under two engine versions share K_proof",
        proof_a == proof_engine_b,
    )
    check(
        "two engine versions differ in K_construction",
        construction_a != construction_engine_b,
    )
    check(
        "two engine versions differ in K_observation",
        observation_a != observation_engine_b,
    )
    check("a kernel change changes K_proof", proof_a != proof_kernel_y)
    check(
        "a kernel change leaves K_construction fixed",
        compute_construction_key(kernel_y_components)[0] == construction_a,
    )

    different_ledger, _ = evidence_components(
        task_a,
        bindings,
        "yes",
        expected,
        "yes",
        {"answer_sha256": "a" * 64},
        "yes",
        "a" * 64,
        "",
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
        "a" * 64,
        "",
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
        "kernel": "7" * 64,
        "engine": "7" * 64,
        "configuration": "7" * 64,
    }
    other_proof, _ = compute_evidence_key(other)
    other_observation, _ = compute_observation_key(
        dict(
            other,
            proof_key=other_proof,
            observation_sha256="8" * 64,
            transcript_sha256="8" * 64,
            verdict="8" * 64,
        )
    )
    root_one, _ = merkle_root([observation_key])
    root_two, _ = merkle_root([observation_key, other_observation])
    check(
        "appending an unrelated observation leaves K_proof unchanged",
        compute_evidence_key(comps_transcript, reasons_transcript)[0] == proof_key,
    )
    check("appending an unrelated observation changes only K_collection", root_one != root_two)

    # T11.60.1.3: the collection binds its length.  Odd-node duplication makes
    # the bare Merkle root of (A,B,C) and (A,B,C,C) collide, so the collection
    # identity must still separate them.
    a_key, b_key, c_key = "1" * 64, "2" * 64, "3" * 64
    tri_root, _ = merkle_root([a_key, b_key, c_key])
    quad_root, _ = merkle_root([a_key, b_key, c_key, c_key])
    tri_collection, _ = collection_identity([a_key, b_key, c_key])
    quad_collection, _ = collection_identity([a_key, b_key, c_key, c_key])
    reversed_collection, _ = collection_identity([b_key, a_key, c_key])
    check(
        "odd-node duplication makes the bare Merkle root collide",
        tri_root == quad_root,
    )
    check(
        "(A,B,C) and (A,B,C,C) have different collection identities",
        tri_collection != quad_collection,
    )
    check(
        "the collection is an ordered log, not a set",
        collection_identity([a_key, b_key, c_key])[0]
        != reversed_collection,
    )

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

    # T11.60.1.2: no success by vacuity, and a partial identity is never a
    # complete proof identity.
    admitted_keys, refusals = check_consistency([])
    check(
        "an empty table is refused in consistency mode",
        admitted_keys == [] and refusals and refusals[0][1] == "empty-table",
    )
    admitted_keys, refusals = admit_strict([])
    check(
        "an empty table is refused in strict mode",
        admitted_keys == [] and refusals and refusals[0][1] == "empty-table",
    )
    partial = {
        "task": "t",
        **{name: "b" * 64 for name in ("artifact", "statement", "certificate", "semantics", "dependencies")},
    }
    partial_key, _ = compute_evidence_key(partial)
    partial_row = dict(partial, evidence_key=partial_key)
    admitted_keys, refusals = check_consistency([partial_row])
    check(
        "a partial component set passes consistency (historical/partial schemas allowed)",
        admitted_keys == ["t"] and refusals == [],
    )
    admitted_keys, refusals = admit_strict([partial_row])
    check(
        "a partial identity is refused in strict mode",
        admitted_keys == []
        and refusals
        and refusals[0][1].startswith("partial-identity"),
    )

    # T11.60.1.4: strict admission re-hashes the captured transcript bytes.
    with tempfile.TemporaryDirectory() as tmp:
        def write_bytes(name, data):
            path = os.path.join(tmp, name)
            with open(path, "wb") as handle:
                handle.write(data)
            return path, hashlib.sha256(data).hexdigest()

        artifact_path, artifact_sha = write_bytes("object.o", b"compiled-object")
        certificate_path, certificate_sha = write_bytes(
            "answer.fed", b"(fun g -> g)\n"
        )
        statement_path, statement_file_sha = write_bytes(
            "statement.txt", b"`!x. x = x`\n"
        )
        transcript_path, _compressed_sha = write_bytes(
            "transcript.gz", gzip.compress(b"captured transcript")
        )
        transcript_sha = hashlib.sha256(b"captured transcript").hexdigest()
        strict_row = {
            "task": "t",
            "artifact": artifact_sha,
            "statement": "c" * 64,
            "certificate": certificate_sha,
            "semantics": "d" * 64,
            "dependencies": "e" * 64,
            "target_manifest": "f" * 64,
            "kernel": "0" * 64,
            "engine": "1" * 64,
            "configuration": "2" * 64,
            "observation_sha256": "3" * 64,
            "transcript_sha256": transcript_sha,
            "verdict": "4" * 64,
            "artifact_path": artifact_path,
            "certificate_path": certificate_path,
            "statement_path": statement_path,
            "statement_file_sha256": statement_file_sha,
            "transcript_path": transcript_path,
            "transcript_encoding": "gzip",
        }
        strict_row["proof_key"], _ = compute_evidence_key(strict_row)
        strict_row["evidence_key"] = strict_row["proof_key"]
        strict_row["construction_key"], _ = compute_construction_key(strict_row)
        strict_row["observation_key"], _ = compute_observation_key(dict(strict_row))
        admitted_keys, refusals = admit_strict([strict_row])
        check(
            "a complete, byte-verified observation is strictly admitted",
            admitted_keys == ["t"] and refusals == [],
        )

        tampered = dict(strict_row, transcript_sha256="9" * 64)
        tampered["observation_key"], _ = compute_observation_key(dict(tampered))
        admitted_keys, refusals = admit_strict([tampered])
        check(
            "strict refuses a transcript digest its bytes do not match",
            admitted_keys == []
            and any("authenticity-mismatch:transcript" in r for _t, r in refusals),
        )

        no_bytes = dict(strict_row)
        del no_bytes["transcript_path"]
        no_bytes["observation_key"], _ = compute_observation_key(dict(no_bytes))
        admitted_keys, refusals = admit_strict([no_bytes])
        check(
            "strict refuses a recorded transcript digest with no captured bytes",
            admitted_keys == []
            and any("authenticity-unavailable:transcript" in r for _t, r in refusals),
        )

    # T11.61.2: the adjudication event binds the certificate digest.  A valid
    # record is admitted; replacing the answer bytes and recomputing every
    # recorded hash while retaining the old successful transcript is refused.
    def _synthetic_bound_fixture(root):
        task = "arm.test.T_CORRECT"
        theorem = "T_CORRECT"
        statement_term = "a" * 64

        def write(name, data):
            path = os.path.join(root, name)
            parent = os.path.dirname(path)
            if parent:
                os.makedirs(parent, exist_ok=True)
            with open(path, "wb") as handle:
                handle.write(data)
            return path, hashlib.sha256(data).hexdigest(), len(data)

        sem_path, sem_sha, sem_bytes = write("arm/proofs/base.ml", b"semantics")
        obj_path, obj_sha, obj_bytes = write("object.o", b"compiled-object")
        answer_bytes = b"(fun g -> g)\n"
        query_bytes = b"`!x. x = x`\n"
        stmt_path, stmt_file_sha, stmt_bytes = write("statement.txt", query_bytes)
        cert_path, cert_sha, cert_bytes = write("answer.fed", answer_bytes)
        emit_path, emit_sha, emit_bytes = write("emitted.answer", answer_bytes)
        adj_path, adj_sha, adj_bytes = write("adjudicate", b"adjudicator")
        runner_path, runner_sha, runner_bytes = write("sealed.exe", b"runner")
        hol_path, hol_sha, hol_bytes = write("hol.sh", b"hol")
        lib_path, lib_sha, lib_bytes = write("hol_lib.cmxa", b"lib")
        kscript_path, kscript_sha, kscript_bytes = write("sealed.ml", b"script")
        targets_path, targets_sha, targets_bytes = write("targets.json", b"targets")
        cargo_path, cargo_sha, cargo_bytes = write("Cargo.lock", b"lock")

        closure = [{"name": "tekmerion", "version": "0.4.1"}]
        frozen_doc = {
            "manifest_sha256": targets_sha,
            "cargo_lock": {
                "path": cargo_path,
                "bytes": cargo_bytes,
                "sha256": cargo_sha,
                "present": True,
            },
            "dependency_closure": closure,
        }
        frozen_path = os.path.join(root, "frozen.json")
        with open(frozen_path, "w", encoding="utf-8") as handle:
            json.dump(frozen_doc, handle)
        expected_path = os.path.join(root, "expected-statements.csv")
        with open(expected_path, "w", encoding="utf-8", newline="") as handle:
            writer = csv.writer(handle)
            writer.writerow(
                ["task", "statement_source", "expected_statement_sha256", "derivation"]
            )
            writer.writerow([task, "spec", statement_term, "cmd"])

        engine_binaries = [
            {
                "name": "adjudicate",
                "path": adj_path,
                "bytes": adj_bytes,
                "sha256": adj_sha,
                "present": True,
                "role": "verdict-adjudicator",
            },
            {
                "name": "sealed",
                "path": runner_path,
                "bytes": runner_bytes,
                "sha256": runner_sha,
                "present": True,
            },
        ]
        cargo_lock = {
            "path": cargo_path,
            "bytes": cargo_bytes,
            "sha256": cargo_sha,
            "present": True,
        }
        engine_doc = {
            "engine_binaries": engine_binaries,
            "cargo_lock": cargo_lock,
            "dependency_closure": closure,
        }
        engine_sha = current_evidence.engine_identity_from_doc(engine_doc)
        kernel_doc = {
            "hol": {
                "entry_point": {
                    "path": hol_path,
                    "bytes": hol_bytes,
                    "sha256": hol_sha,
                    "present": True,
                },
                "library": [
                    {
                        "path": lib_path,
                        "bytes": lib_bytes,
                        "sha256": lib_sha,
                        "present": True,
                    }
                ],
            },
            "kernel_library": [
                {
                    "path": kscript_path,
                    "bytes": kscript_bytes,
                    "sha256": kscript_sha,
                    "present": True,
                }
            ],
        }
        kernel_sha = current_evidence.kernel_identity_from_doc(kernel_doc)

        verdict_text = (
            f"===VERDICT=== status=checked theorem={theorem} "
            f"conclusion_sha256={statement_term} hyp=0 frees=0 "
            f"axiom_mask=1,2,3 object_sha256={obj_sha}\n"
            "===RESIDUAL===\n===CLOSED===\n===END===\n"
        )
        raw_transcript = verdict_text.encode("utf-8")
        transcript_path = os.path.join(root, "verdict.transcript.gz")
        with open(transcript_path, "wb") as handle:
            handle.write(gzip.compress(raw_transcript, 9))

        capture_text = (
            "===SEALED MANIFEST===\n"
            f"task={task}\n"
            f"kernel={root}/hol\n"
            f"adjudicator={adj_path} sha256={adj_sha}\n"
            f"answer={cert_path} sha256={cert_sha}\n"
            f"answer_fed={root}/fed/answer.fed sha256={cert_sha}\n"
            f"statement={stmt_path} sha256={stmt_file_sha}\n"
            f"object={obj_path} sha256={obj_sha}\n"
            f"expected_statement_sha256={statement_term}\n"
            f"expected_object_sha256={obj_sha}\n"
            "===END MANIFEST===\n"
            "===EXEC CTOR=== ctor=ARM_MK_EXEC_RULE retried=0\n"
            f"CheckedVerdict theorem={theorem} "
            f"conclusion_sha256={statement_term} answer_sha256={cert_sha} "
            f"object_sha256={obj_sha} hyp=0 frees=0 mask=[1, 2, 3] "
            f"source={task}\n"
            "sealed: CHECKED: kernel rc=0, adjudicator rc=0\n"
        )
        capture_path = os.path.join(root, "capture.log.gz")
        with open(capture_path, "wb") as handle:
            handle.write(gzip.compress(capture_text.encode("utf-8"), 9))

        verdict = {
            "status": "checked",
            "theorem": theorem,
            "conclusion_sha256": statement_term,
            "object_sha256": obj_sha,
            "axiom_mask_ids": list(FOUNDATIONAL_MASK),
            "nhyps": 0,
            "nfrees": 0,
            "adjudicator_exit": 0,
            "kernel_exit": 0,
        }
        verdict["sha256"] = current_evidence.verdict_identity(verdict)
        observation = {
            "task": task,
            "status": "checked",
            "answer_sha256": cert_sha,
            "axiom_mask_ids": list(FOUNDATIONAL_MASK),
            "nhyps": 0,
            "nfrees": 0,
            "arch": "arm",
            "identity": "sealed-capture-adjudication",
        }
        observation["sha256"] = current_evidence.observation_identity(observation)
        record = {
            "schema": BOUND_OBSERVATION_SCHEMA,
            "task": task,
            "arch": "arm",
            "exposure": "clean-object",
            "exposure_record": "research/axis-a/construction-exposure.json",
            "artifact": {
                "path": obj_path,
                "bytes": obj_bytes,
                "sha256": obj_sha,
                "present": True,
                "role": "compiled-object",
            },
            "statement": {
                "path": stmt_path,
                "bytes": stmt_bytes,
                "sha256": stmt_file_sha,
                "file_sha256": stmt_file_sha,
                "present": True,
                "expected_statement_sha256": statement_term,
                "source": "spec",
            },
            "certificate": {
                "path": cert_path,
                "bytes": cert_bytes,
                "sha256": cert_sha,
                "present": True,
                "emitted": {
                    "path": emit_path,
                    "bytes": emit_bytes,
                    "sha256": emit_sha,
                    "present": True,
                },
                "emission_path": "standard",
                "audit_answer_sha256": cert_sha,
                "origin": "audited",
            },
            "semantics": {
                "path": sem_path,
                "bytes": sem_bytes,
                "sha256": sem_sha,
                "present": True,
            },
            "dependencies": {
                "axiom_mask_ids": list(FOUNDATIONAL_MASK),
                "nhyps": 0,
                "nfrees": 0,
                "sha256": _dependency_closure_digest(FOUNDATIONAL_MASK, 0, 0),
            },
            "target_manifest": {
                "path": targets_path,
                "bytes": targets_bytes,
                "sha256": targets_sha,
                "present": True,
            },
            "engine": {
                "identity_sha256": engine_sha,
                "doc": engine_doc,
                "capture_driver": {
                    "name": "sealed_capture",
                    "role": "capture-driver",
                    "in_identity": False,
                    "path": "tools/sealed_capture.sh",
                    "bytes": 1,
                    "sha256": "b" * 64,
                    "present": True,
                    "sha256_at_capture": "b" * 64,
                },
            },
            "kernel": {
                "identity_sha256": kernel_sha,
                "doc": kernel_doc,
                "exec_ctor": "ARM_MK_EXEC_RULE",
                "exec_ctor_retried": False,
                "exec_ctor_attempts": 1,
            },
            "transcript": {
                "path": transcript_path,
                "encoding": "gzip",
                "bytes": len(raw_transcript),
                "sha256": hashlib.sha256(raw_transcript).hexdigest(),
                "verdict_line": parse_verdict_line(verdict_text),
            },
            "verdict": verdict,
            "observation": observation,
        }
        record["configuration"] = {"sha256": configuration_identity(record)}
        entry, entry_problems = adjudication_event_entry(
            capture_path,
            capture_text,
            task=task,
            certificate_sha=cert_sha,
            statement_sha=statement_term,
            artifact_sha=obj_sha,
            statement_file_sha=stmt_file_sha,
            adjudicator_sha=adj_sha,
        )
        record["adjudication"] = entry
        problems, recomputed = recompute_bound_observation(
            record, check_recorded_keys=False
        )
        record["keys"] = {
            "K_proof": recomputed.get("K_proof"),
            "K_construction": recomputed.get("K_construction"),
            "K_observation": recomputed.get("K_observation"),
        }
        observation_dir = os.path.join(root, "observations", "t")
        os.makedirs(observation_dir, exist_ok=True)
        record_path = os.path.join(observation_dir, "observation.json")
        with open(record_path, "w", encoding="utf-8") as handle:
            json.dump(record, handle, indent=1, sort_keys=True)
        return (
            record,
            record_path,
            os.path.dirname(observation_dir),
            entry_problems,
            problems,
        )

    with tempfile.TemporaryDirectory() as tmp:
        saved_frozen = FROZEN
        saved_expected = EXPECTED_STATEMENTS
        try:
            globals()["FROZEN"] = os.path.join(tmp, "frozen.json")
            globals()["EXPECTED_STATEMENTS"] = os.path.join(
                tmp, "expected-statements.csv"
            )
            record, record_path, obs_root, entry_problems, build_problems = (
                _synthetic_bound_fixture(tmp)
            )
            check(
                "a bound record builds from the adjudication event",
                entry_problems == [] and build_problems == [],
            )
            problems, _ = recompute_bound_observation(record)
            check(
                "a record whose adjudication event binds its certificate is admitted",
                problems == [],
            )

            # T11.105.1: the historical `sealed: ADMITTED:` line and the new
            # `sealed: CHECKED:` line parse to the same exit codes.
            for label, banner in (
                ("ADMITTED", "sealed: ADMITTED: kernel rc=0, adjudicator rc=0\n"),
                ("CHECKED", "sealed: CHECKED: kernel rc=0, adjudicator rc=0\n"),
            ):
                parsed_banner = parse_adjudication_event(
                    "CheckedVerdict theorem=T_CORRECT source=arm.test.T_CORRECT\n"
                    + banner
                )
                check(
                    f"the {label} sealed verdict line parses its exit codes",
                    parsed_banner is not None
                    and parsed_banner.get("kernel_exit") == 0
                    and parsed_banner.get("adjudicator_exit") == 0,
                )

            # T11.96.1: exposure is required and validated.  A non-benchmark
            # record without it is refused; an invalid value is refused too.
            no_exposure = json.loads(json.dumps(record))
            no_exposure.pop("exposure", None)
            problems, _ = recompute_bound_observation(no_exposure)
            check(
                "a bound observation without exposure is refused",
                any(problem.startswith("exposure:missing") for problem in problems),
            )
            bad_exposure = json.loads(json.dumps(record))
            bad_exposure["exposure"] = "maybe-clean"
            problems, _ = recompute_bound_observation(bad_exposure)
            check(
                "an invalid exposure value is refused",
                any(problem.startswith("exposure:invalid:") for problem in problems),
            )

            # T11.96.2: a 'sealed' identity is allowed only for a clean-object
            # target; an exposed target must carry the matching qualifier.
            exposed_sealed = json.loads(json.dumps(record))
            exposed_sealed["exposure"] = "development-exposed"
            problems, _ = recompute_bound_observation(exposed_sealed)
            check(
                "a sealed identity with a development-exposed target is refused",
                any(
                    problem.startswith(
                        "identity:sealed-capture-adjudication-with-exposure:"
                    )
                    for problem in problems
                ),
            )
            exposed_qualified = json.loads(json.dumps(record))
            exposed_qualified["exposure"] = "development-exposed"
            exposed_qualified["observation"]["identity"] = (
                SEALED_OBSERVATION_IDENTITY + "/dev-exposed"
            )
            exposed_qualified["observation"]["sha256"] = (
                current_evidence.observation_identity(
                    exposed_qualified["observation"]
                )
            )
            check(
                "a qualified dev-exposed identity passes the exposure rule",
                identity_exposure_problem(
                    exposed_qualified, exposed_qualified["exposure"]
                )
                == "",
            )
            check(
                "a clean-object target may keep the sealed identity",
                identity_exposure_problem(record, "clean-object") == "",
            )

            # T11.90.1: historical observation validity and current-engine
            # freshness are separate.  The fixture records the 0.4.1 engine; a
            # version-only freeze bump (0.5.1) must report engine_freeze_match=no
            # yet leave K_proof/K_construction/K_observation available, while an
            # internal identity mismatch, a missing identity digest or an
            # unreadable engine document still refuses.
            problems_current, rec_current = recompute_bound_observation(record)
            check(
                "a current-engine observation reports engine_freeze_match yes",
                problems_current == []
                and (rec_current.get("engine_freeze_match") or {}).get("value")
                == "yes",
            )
            frozen_path = os.path.join(tmp, "frozen.json")
            with open(frozen_path, "rb") as handle:
                original_frozen_bytes = handle.read()
            bumped = json.loads(original_frozen_bytes)
            bumped["cargo_lock"]["sha256"] = "f" * 64
            bumped["dependency_closure"] = [
                {"name": "tekmerion", "version": "0.5.1"}
            ]
            with open(frozen_path, "w", encoding="utf-8") as handle:
                json.dump(bumped, handle)
            try:
                problems_hist, rec_hist = recompute_bound_observation(record)
                check(
                    "a 0.4.1 observation stays historically valid under a 0.5.1 freeze",
                    problems_hist == [],
                )
                check(
                    "a historical observation reports engine_freeze_match no",
                    (rec_hist.get("engine_freeze_match") or {}).get("value")
                    == "no",
                )
                check(
                    "a version-only freeze change keeps K_construction",
                    is_hex64(rec_hist.get("K_construction") or "")
                    and rec_hist.get("K_construction")
                    == rec_current.get("K_construction"),
                )
                check(
                    "a version-only freeze change keeps K_observation",
                    is_hex64(rec_hist.get("K_observation") or "")
                    and rec_hist.get("K_observation")
                    == rec_current.get("K_observation"),
                )
                check(
                    "a version-only freeze change keeps K_proof",
                    rec_hist.get("K_proof") == rec_current.get("K_proof"),
                )
                mismatched_identity = copy.deepcopy(record)
                mismatched_identity["engine"]["identity_sha256"] = "a" * 64
                problems_bad_identity, _ = recompute_bound_observation(
                    mismatched_identity
                )
                check(
                    "a mismatched internal engine identity is refused despite the freeze split",
                    any(
                        problem.startswith("engine:identity-mismatch")
                        for problem in problems_bad_identity
                    ),
                )
                missing_doc = copy.deepcopy(record)
                missing_doc["engine"].pop("doc", None)
                problems_no_doc, _ = recompute_bound_observation(missing_doc)
                check(
                    "a missing engine document is refused",
                    any(
                        problem.startswith("engine:doc-unreadable")
                        for problem in problems_no_doc
                    ),
                )
                no_identity = copy.deepcopy(record)
                no_identity["engine"].pop("identity_sha256", None)
                problems_no_identity, _ = recompute_bound_observation(no_identity)
                check(
                    "a missing engine identity_sha256 is refused",
                    any(
                        problem.startswith("engine:identity-sha256-missing")
                        for problem in problems_no_identity
                    ),
                )
            finally:
                with open(frozen_path, "wb") as handle:
                    handle.write(original_frozen_bytes)

            # Certificate substitution: replace the answer bytes and recompute
            # every recorded hash, including the adjudication field, while the
            # old transcript/event bytes stay.  Only the event's own digest can
            # catch this; strict admission must refuse it.
            substituted = json.loads(json.dumps(record))
            new_answer = b"substituted-answer"
            with open(record["certificate"]["path"], "wb") as handle:
                handle.write(new_answer)
            new_sha = hashlib.sha256(new_answer).hexdigest()
            substituted["certificate"]["sha256"] = new_sha
            substituted["certificate"]["bytes"] = len(new_answer)
            substituted["certificate"]["emitted"]["sha256"] = new_sha
            substituted["certificate"]["emitted"]["bytes"] = len(new_answer)
            substituted["observation"]["answer_sha256"] = new_sha
            substituted["observation"]["sha256"] = (
                current_evidence.observation_identity(substituted["observation"])
            )
            substituted["adjudication"]["answer_sha256"] = new_sha
            components = {
                "artifact": substituted["artifact"]["sha256"],
                "statement": substituted["statement"]["expected_statement_sha256"],
                "certificate": new_sha,
                "semantics": substituted["semantics"]["sha256"],
                "dependencies": substituted["dependencies"]["sha256"],
                "target_manifest": substituted["target_manifest"]["sha256"],
                "kernel": substituted["kernel"]["identity_sha256"],
            }
            proof_key, _ = compute_evidence_key(components)
            construction_key, _ = compute_construction_key(
                {
                    "engine": substituted["engine"]["identity_sha256"],
                    "configuration": substituted["configuration"]["sha256"],
                }
            )
            observation_key, _ = compute_observation_key(
                {
                    "proof_key": proof_key,
                    "construction_key": construction_key,
                    "observation_sha256": substituted["observation"]["sha256"],
                    "transcript_sha256": substituted["transcript"]["sha256"],
                    "verdict": substituted["verdict"]["sha256"],
                }
            )
            substituted["keys"] = {
                "K_proof": proof_key,
                "K_construction": construction_key,
                "K_observation": observation_key,
            }
            problems, _ = recompute_bound_observation(substituted)
            check(
                "a substituted certificate with recomputed record hashes is refused",
                any(
                    problem.startswith("adjudication:answer")
                    or problem.startswith("adjudication:answer_fed")
                    for problem in problems
                ),
            )
            bad_dir = os.path.join(tmp, "observations_bad", "t")
            os.makedirs(bad_dir, exist_ok=True)
            with open(
                os.path.join(bad_dir, "observation.json"), "w", encoding="utf-8"
            ) as handle:
                json.dump(substituted, handle, indent=1, sort_keys=True)
            import contextlib
            import io

            buffer = io.StringIO()
            with contextlib.redirect_stdout(buffer):
                rc = check_bound_observations_strict(
                    os.path.join(tmp, "observations_bad")
                )
            check(
                "strict admission refuses the substituted certificate",
                rc == 1 and "refused 1" in buffer.getvalue(),
            )

            # Restore the original answer bytes so the unmodified record (which
            # points at the same path) still admits through the same code path.
            with open(record["certificate"]["path"], "wb") as handle:
                handle.write(b"(fun g -> g)\n")

            # The unsubstituted record still admits through the same path.
            buffer = io.StringIO()
            with contextlib.redirect_stdout(buffer):
                rc = check_bound_observations_strict(obs_root)
            check(
                "strict admission admits the unmodified record",
                rc == 0 and "admitted 1" in buffer.getvalue(),
            )

            # The same refusal covers a substituted compiled object: the
            # transcript and adjudication event still name the old object.
            substituted_object = json.loads(json.dumps(record))
            new_object = b"substituted-compiled-object"
            with open(record["artifact"]["path"], "wb") as handle:
                handle.write(new_object)
            substituted_object["artifact"]["sha256"] = hashlib.sha256(
                new_object
            ).hexdigest()
            substituted_object["artifact"]["bytes"] = len(new_object)
            problems, _ = recompute_bound_observation(substituted_object)
            check(
                "a substituted compiled object with recomputed hashes is refused",
                any("object" in problem for problem in problems),
            )

            # Historical-binary manifest self-test (T11.61.2).
            try:
                import preserve_binaries
            except Exception:  # pragma: no cover - the tool is committed beside this file
                preserve_binaries = None
            if preserve_binaries is not None:
                store = os.path.join(tmp, ".bench", "historical-binaries")
                os.makedirs(store, exist_ok=True)
                blob = b"historical-constructor"
                blob_sha = hashlib.sha256(blob).hexdigest()
                preserved = os.path.join(store, blob_sha)
                with open(preserved, "wb") as handle:
                    handle.write(blob)
                manifest = os.path.join(tmp, "construction-binaries.csv")
                header = preserve_binaries.MANIFEST_COLUMNS

                def write_manifest(rows):
                    with open(manifest, "w", encoding="utf-8", newline="") as handle:
                        writer = csv.writer(handle)
                        writer.writerow(header)
                        writer.writerows(rows)

                base_row = [
                    "emit",
                    "arm",
                    blob_sha,
                    len(blob),
                    "available-here",
                    "1",
                    "",
                    "yes",
                    "yes",
                    "preserved",
                ]
                # Column order: role, arch, identity, size, source, records,
                # preserved_path, available, retrievable, note.
                base_row[6] = os.path.join(".bench", "historical-binaries", blob_sha)
                write_manifest([base_row])
                ok, problems = preserve_binaries.validate_manifest(
                    manifest, root=tmp, store=store
                )
                check("a valid historical-binary manifest validates", ok,)
                check(
                    "the manifest validator reports no problems for valid rows",
                    problems == [],
                )
                tampered = list(base_row)
                write_manifest([tampered])
                with open(preserved, "wb") as handle:
                    handle.write(b"changed")
                ok, _problems = preserve_binaries.validate_manifest(
                    manifest, root=tmp, store=store
                )
                check("a changed preserved binary fails the manifest", not ok)

                missing = list(base_row)
                os.remove(preserved)
                write_manifest([missing])
                ok, _problems = preserve_binaries.validate_manifest(
                    manifest, root=tmp, store=store
                )
                check("a claimed preservation with missing bytes fails", not ok)

                dishonest = list(base_row)
                dishonest[7] = "no"
                dishonest[8] = "yes"
                write_manifest([dishonest])
                ok, _problems = preserve_binaries.validate_manifest(
                    manifest, root=tmp, store=store
                )
                check(
                    "a row that is unavailable but claims retrievable bytes fails",
                    not ok,
                )

                malformed = list(base_row)
                malformed[2] = "not-a-digest"
                write_manifest([malformed])
                ok, _problems = preserve_binaries.validate_manifest(
                    manifest, root=tmp, store=store
                )
                check("a malformed identity fails the manifest", not ok)
            else:
                check("the historical-binary manifest validator is available", False)
        finally:
            globals()["FROZEN"] = saved_frozen
            globals()["EXPECTED_STATEMENTS"] = saved_expected

    # T11.96.3/T11.96.5: the denominator reports the current state of each task
    # directory.  A superseded historical refusal beside a current observation
    # is not a current refusal, so the fold agrees with directory-wide strict
    # admission; and benchmark rows are split from extra observations.
    with tempfile.TemporaryDirectory() as tmp:
        def make_state(name, task, observation, refusal):
            directory = os.path.join(tmp, name)
            os.makedirs(directory, exist_ok=True)
            if observation:
                with open(
                    os.path.join(directory, "observation.json"), "w", encoding="utf-8"
                ) as handle:
                    json.dump({"task": task}, handle)
            if refusal:
                with open(
                    os.path.join(directory, "refusal.json"), "w", encoding="utf-8"
                ) as handle:
                    json.dump(
                        {"task": task, "reason": "no-audited-answer-identity"},
                        handle,
                    )

        make_state("a_obs", "arm.a.OBS", True, False)
        make_state("a_ref", "arm.a.REF", False, True)
        make_state("a_both", "arm.a.BOTH", True, True)
        counts = observation_denominator(tmp)
        check(
            "a superseded refusal beside an observation is not a current refusal",
            counts is not None
            and counts["admitted"] == 2
            and counts["refused"] == 1
            and counts["total"] == 3,
        )
        split = observation_denominator(
            tmp, benchmark_tasks={"arm.a.OBS", "arm.a.REF"}
        )
        check(
            "the denominator splits benchmark rows from extra observations",
            split is not None
            and split["benchmark_admitted"] == 1
            and split["benchmark_refused"] == 1
            and split["benchmark_total"] == 2
            and split["extra_admitted"] == 1
            and split["extra_refused"] == 0
            and split["extra_total"] == 1,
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

    missing_kernel = {
        name: "a" * 64 for name in EVIDENCE_KEY_COMPONENTS if name != "kernel"
    }
    check(
        "a missing component makes the key unavailable",
        compute_evidence_key(missing_kernel)[0] == "unknown",
    )
    malformed_kernel = {
        name: ("XYZ" if name == "kernel" else "a" * 64)
        for name in EVIDENCE_KEY_COMPONENTS
    }
    check(
        "a malformed component makes the key unavailable",
        compute_evidence_key(malformed_kernel)[0] == "unknown",
    )

    # T11.60.1.5: the dependency-inventory policy is explicit; an undeclared
    # policy is refused rather than silently treated as exhaustive closure.
    check(
        "the recorded-inventory policy is declared",
        inventory_policy_declared(INVENTORY_POLICY),
    )
    check(
        "an undeclared or unsupported inventory policy is refused",
        not inventory_policy_declared(None)
        and not inventory_policy_declared("exhaustive-closure"),
    )

    # Protocol v2: an honestly absent pre-proved theorem is recorded, while an
    # absent human proof, a digest+absent contradiction, a malformed proof
    # digest and a forged receipt digest all remain refused.
    with tempfile.TemporaryDirectory() as tmp:
        receipt_path = os.path.join(tmp, "receipt.md")
        with open(receipt_path, "wb") as handle:
            handle.write(b"sealed pilot receipt")
        good_receipt_sha = file_sha256(receipt_path)
        proto_v2 = {
            "protocol": "target-proof-withholding",
            "version": 2,
            "withheld_artifacts": [
                "human_target_proof",
                "preproved_equivalent_theorem",
            ],
        }

        def w_record(withheld, receipt_sha=good_receipt_sha):
            return {
                "task": "arm.test.T_CORRECT",
                "protocol": proto_v2["protocol"],
                "protocol_version": proto_v2["version"],
                "withheld": withheld,
                "verifier": "self-test",
                "run_id": "self-test-run",
                "receipt": receipt_path,
                "receipt_sha256": receipt_sha,
                "sealed_at": "2025-01-01T00:00:00Z",
                "verified": True,
            }

        human = {"artifact": "human_target_proof", "sha256": "a" * 64}
        absent_equiv = {
            "artifact": "preproved_equivalent_theorem",
            "absent": True,
            "reason": "no pre-proved equivalent theorem was supplied",
        }
        fixture_protocol = os.path.join(tmp, "protocol.json")

        ok, _ = validate_withholding_record(
            w_record([human, absent_equiv]), proto_v2, fixture_protocol
        )
        check("an absent pre-proved theorem with a reason is accepted", ok)

        ok, reason = validate_withholding_record(
            w_record(
                [
                    {"artifact": "human_target_proof", "absent": True, "reason": "none"},
                    absent_equiv,
                ]
            ),
            proto_v2,
            fixture_protocol,
        )
        check(
            "an absent human proof is refused (it must be present)",
            not ok and "absent-not-permitted" in reason,
        )

        ok, reason = validate_withholding_record(
            w_record(
                [
                    human,
                    {
                        "artifact": "preproved_equivalent_theorem",
                        "sha256": "a" * 64,
                        "absent": True,
                        "reason": "contradiction",
                    },
                ]
            ),
            proto_v2,
            fixture_protocol,
        )
        check(
            "a digest plus absent is refused",
            not ok and "absent-with-digest" in reason,
        )

        ok, reason = validate_withholding_record(
            w_record(
                [{"artifact": "human_target_proof", "sha256": "deadbeef"}, absent_equiv]
            ),
            proto_v2,
            fixture_protocol,
        )
        check(
            "a forged (malformed) proof digest is still refused",
            not ok and "bad-digest" in reason,
        )

        ok, reason = validate_withholding_record(
            w_record([human, absent_equiv], receipt_sha="b" * 64),
            proto_v2,
            fixture_protocol,
        )
        check(
            "a forged receipt digest is still refused",
            not ok and "receipt-sha256-mismatch" in reason,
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
    # Explicit fixture-root overrides (defaults are the committed paths).
    globals()["FROZEN"] = opts["frozen"]
    globals()["EXPECTED_STATEMENTS"] = opts["expected_statements"]
    globals()["SEMANTICS_ROOT"] = opts["semantics_root"]

    if opts["self_test"]:
        return self_test()
    if opts["check_admission"] is not None:
        return check_admission(opts["check_admission"])
    if opts["admit_strict"] is not None:
        return check_admission_strict(opts["admit_strict"])
    if opts["recompute_records"] is not None:
        return recompute_records(opts["recompute_records"])
    if opts["check_emission"] is not None:
        return check_emission(opts["check_emission"])
    if opts["refresh_emission"] is not None:
        return refresh_emission(
            opts["refresh_emission"], opts["construction_records"]
        )
    if opts["check_withholding"] is not None:
        return check_withholding(opts["check_withholding"])
    if opts["verify_authenticity"] is not None:
        return check_authenticity(
            opts["verify_authenticity"],
            opts["inventory_policy"],
            opts["require_inventory_policy"],
        )
    if opts["admit_observation"] is not None:
        return check_bound_observation(opts["admit_observation"])
    if opts["check_dimensions"] is not None:
        return check_dimension_preservation(
            opts["authoritative_dimensions"], opts["check_dimensions"]
        )
    if opts["check_construction_record"] is not None:
        return check_construction_record(opts["check_construction_record"])
    if opts["check_bundle"] is not None:
        bundle_dir, manifest_path = opts["check_bundle"]
        return check_bundle(bundle_dir, manifest_path)
    if opts["recompute_construction_record"] is not None:
        if not opts["verdict"]:
            print(
                "refusing: --recompute-construction-record requires --verdict FILE",
                file=sys.stderr,
            )
            return 2
        if not opts["answer"]:
            print(
                "refusing: --recompute-construction-record requires --answer FILE",
                file=sys.stderr,
            )
            return 2
        retire_evidence = None
        if opts["retire_evidence"] is not None:
            if not opts["replacement"] or not opts["reason"]:
                print(
                    "refusing: --retire-evidence requires --replacement PATH "
                    "and --reason TEXT",
                    file=sys.stderr,
                )
                return 2
            retire_evidence = (
                opts["retire_evidence"],
                opts["replacement"],
                opts["reason"],
            )
        return recompute_construction_record(
            opts["recompute_construction_record"],
            opts["verdict"],
            opts["answer"],
            opts["classification"],
            evidence_dimensions_out=opts["evidence_dimensions_out"],
            hand_choices_out=opts["hand_choices_out"],
            attach_evidence=opts["attach_evidence"],
            retire_evidence=retire_evidence,
        )
    if opts["replay_events"] is not None:
        return check_lifecycle(opts["replay_events"], opts["artifacts"])

    inventory_policy = opts["inventory_policy"]
    if opts["require_inventory_policy"] and not inventory_policy_declared(
        inventory_policy
    ):
        print(
            "refusing: the dependency-inventory policy is undeclared; pass "
            f"--inventory-policy {INVENTORY_POLICY}",
            file=sys.stderr,
        )
        return 2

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
    if opts["update_task"] is not None:
        target = opts["update_task"]
        committed = load_csv_map(opts["out"])
        if target not in committed:
            print(
                f"refusing: {target} is not a row in {opts['out']}",
                file=sys.stderr,
            )
            return 2
        accepted = [row for row in accepted if row["task"] == target]
        if not accepted:
            print(
                f"refusing: {target} is not an official_accepted task",
                file=sys.stderr,
            )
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
    if opts["update_task"] is not None:
        # Targeted fold: the committed audit may be stale with respect to the
        # current emitter — that is exactly the split this mode records — so
        # the resolver freshness gate is deliberately not applied.  The audit
        # answer identity and the replay rows still come from committed bytes.
        replay = {row["task"]: row for row in replay_base["rows"]}
    elif not opts["require_resolver"]:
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
    events_doc = load_json(EVENTS)
    # T11.68.7: current status is derived by replaying the ordered lifecycle
    # stream, not by `events` minus `reinstatement_events`.  The historical
    # arrays stay in the file as evidence; only the replay decides what is
    # currently superseded.  An invalid stream is refused before anything is
    # written.
    lifecycle_states, lifecycle_problems = replay_lifecycle_events(
        events_doc, artifacts_path=opts["artifacts"]
    )
    if lifecycle_problems:
        print(
            "refusing: the supersession event stream is invalid: "
            + "; ".join(lifecycle_problems[:5]),
            file=sys.stderr,
        )
        return 1
    artifact_bindings = load_csv_map(opts["artifacts"])
    emission = load_csv_map(CURRENT_EMISSION)
    expected = load_csv_map(EXPECTED_STATEMENTS)
    protocol = load_json(WITHHOLDING_PROTOCOL) if os.path.exists(WITHHOLDING_PROTOCOL) else {}
    # T11.68.6: the committed authoritative table is read-only input.  It is
    # loaded before the output is written so a row whose regenerated value
    # differs can carry the difference (and the committed reason) as data.
    authoritative = load_csv_map(opts["authoritative_dimensions"])
    # T11.68.8: construction records describe how an answer was built.  Every
    # record is validated (evidence bytes re-hashed) and cross-checked against
    # the committed binding tables before it may change a cell.  A broken record
    # is reported and ignored, never silently trusted.
    construction_records, construction_problems = load_construction_records(
        opts["construction_records"]
    )

    event_tasks = {
        task
        for (task, _artifact), state in lifecycle_states.items()
        if state == "superseded"
    }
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
    source_identity = emitter_source_identity()

    bound_observations_dir = opts["bound_observations"]
    if bound_observations_dir is None and opts["update_task"] is not None:
        bound_observations_dir = OBSERVATIONS
    bound_observations, bound_unavailable = load_bound_observations(
        bound_observations_dir
    )
    bound_used = 0
    bound_superseded = 0
    out_rows = []
    key_records = []
    key_observations = []
    counts = {name: {"yes": 0, "no": 0, "unknown": 0} for name in DIMENSIONS}
    key_counts = {"available": 0, "unavailable": 0}
    emitted_rows = set()
    policy_rows = 0
    policy_regressions = 0
    promotion_problems: list[str] = []
    for row in accepted:
        task = row["task"]
        if task in emission:
            emitted_rows.add(task)

        historically = "yes" if task in ok else "no"
        hist_reason = "" if historically == "yes" else "no-OK-row-in-frozen-verdict-receipts"

        construction_entry = construction_records.get(task)
        if construction_entry is not None:
            binding_problem = construction_record_binding_problem(
                construction_entry, artifact_bindings, expected
            )
            if binding_problem:
                construction_problems.append(
                    (construction_entry["path"], binding_problem)
                )
                construction_entry = None

        reproducible, repro_reason = current_emission_dimension(
            task,
            audit.get(task),
            emission,
            emitters,
            construction_entry,
            source_identity=source_identity,
        )
        certificate_sha, certificate_reason = certificate_evidence(
            task, audit.get(task), emission.get(task)
        )
        dependency, dep_reason = dependency_dimension(task, replay)
        artifact, artifact_reason = artifact_binding(task, artifact_bindings)
        independent, indep_reason = independence_dimension(
            task, row, protocol, construction_entry=construction_entry
        )
        statement, statement_reason = statement_dimension(task, expected)

        revoked_bool = task in event_tasks
        revoked = "yes" if revoked_bool else "no"
        revoked_reason = (
            "replayed-lifecycle-state=superseded" if revoked_bool else ""
        )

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

        # The reviewer's conjunction is evaluated twice, from independent
        # evidence: the weaker historical fold (the five historical conjuncts)
        # and the stricter observation fold (which additionally requires a bound
        # observation when a construction record is present).  T11.69.4 keeps
        # both; the strict verdict is the table's `currently_admissible` column
        # and the historical verdict is reported beside it, never substituted.
        historical_conjuncts = [
            ("valid_proof", valid_proof),
            ("artifact_bound", artifact),
            ("statement_bound", statement),
            ("dependencies_valid", dependency),
            ("not_revoked", "no" if revoked_bool else "yes"),
        ]
        historical_admissible = and3(historical_conjuncts)
        conjuncts = list(historical_conjuncts)
        # A recorded construction is additive evidence: to admit the row the
        # observation path must bind it.  Without a recomputed bound observation
        # the record is unbound and the row is not currently admissible.
        if construction_entry is not None:
            conjuncts.append(
                (
                    "construction_record_bound",
                    "yes" if task in bound_observations else "no",
                )
            )
        admissible = and3(conjuncts)
        admissible_reason = ""
        if admissible != "yes":
            admissible_reason = ";".join(
                f"{name}={value}" for name, value in conjuncts if value != "yes"
            )
            if construction_entry is not None and task not in bound_observations:
                admissible_reason += (
                    ";construction-record-not-bound-by-observation:"
                    + construction_entry["path"]
                )

        components, component_reasons = evidence_components(
            task,
            artifact_bindings,
            artifact,
            expected,
            statement,
            audit.get(task),
            reproducible,
            certificate_sha,
            certificate_reason,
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
        certificate_superseded = False
        if bound is not None:
            shared = (
                "artifact",
                "statement",
                "certificate",
                "semantics",
                "dependencies",
                "target_manifest",
            )
            mismatch = []
            for name in shared:
                if name == "certificate":
                    continue
                if bound["components"].get(name) != components.get(name):
                    mismatch.append(name)
            bound_certificate = bound["components"].get("certificate")
            if bound_certificate != components.get("certificate"):
                if current_artifact_supersession(
                    bound.get("record"), task, components, emission, audit.get(task)
                ):
                    components["certificate"] = bound_certificate
                    component_reasons["certificate"] = (
                        "current-artifact-certificate-supersedes-unreproduced-audit"
                    )
                    certificate_superseded = True
                    bound_superseded += 1
                else:
                    mismatch.append("certificate")
            if mismatch:
                bound_unavailable.append(
                    (task, "components-disagree:" + ",".join(mismatch))
                )
            else:
                for name in ("engine", "kernel", "configuration"):
                    components[name] = bound["components"].get(name)
                    component_reasons[name] = ""
                for name in ("observation_sha256", "transcript_sha256", "verdict"):
                    components[name] = bound["components"].get(name)
                    component_reasons[name] = ""
                bound_used += 1
        proof_key, key_reason = compute_evidence_key(components, component_reasons)
        if certificate_superseded and is_hex64(proof_key):
            # Keep the historical proof identity distinct: this key is for the
            # current artifact with the current certificate (claim E11.60.1),
            # and the reason says so in the evidence table.
            key_reason = (
                "certificate-superseded-by-current-artifact-observation:"
                + (components.get("certificate") or "")
            )
        components["proof_key"] = proof_key if is_hex64(proof_key) else None
        construction_key, construction_key_reason = compute_construction_key(
            components, component_reasons
        )
        components["construction_key"] = (
            construction_key if is_hex64(construction_key) else None
        )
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
        # T11.68.6: record every difference from the committed authoritative row
        # as data.  A forbidden transition (no->unknown/yes, yes->no) is allowed
        # only because it is named here with its policy and reason.
        # T11.68.6 / T11.69.3: record every difference from the committed
        # authoritative row as data, citing the artefact that justifies a
        # negative->positive promotion.  A promotion without a re-checkable
        # citation is refused rather than written.
        evidence_by_dimension: dict[str, dict] = {}
        if task in bound_observations:
            observation_record = bound_observations[task]
            evidence_by_dimension["currently_admissible"] = {
                "kind": "observation-record",
                "path": observation_record.get("path") or "",
                "sha256": observation_record.get("sha256") or "",
            }
        emission_row = emission.get(task)
        if emission_row is not None:
            emitted = (emission_row.get("emitted_sha256") or "").strip().lower()
            audited = (emission_row.get("audit_sha256") or "").strip().lower()
            if (
                (emission_row.get("matches") or "").strip().lower() == "yes"
                and is_hex64(emitted)
                and emitted == audited
            ):
                evidence_by_dimension["currently_reproducible"] = {
                    "kind": "emission-record",
                    "path": _repo_relative(CURRENT_EMISSION),
                    "sha256": file_sha256(CURRENT_EMISSION),
                }
        if construction_entry is not None:
            evidence_by_dimension["independently_constructed"] = {
                "kind": "construction-record",
                "path": construction_entry["path"],
                "sha256": construction_entry["sha256"],
            }
        policy_differences = policy_differences_for_row(
            task,
            values,
            reasons,
            authoritative.get(task),
            evidence_by_dimension,
        )
        for entry in policy_differences:
            valid, why = validate_policy_transition(
                task,
                entry["dimension"],
                entry["committed"],
                entry["regenerated"],
                entry,
            )
            if not valid:
                promotion_problems.append(
                    f"{task}:{entry['dimension']}:"
                    f"{entry['committed']}->{entry['regenerated']}:{why}"
                )
        if policy_differences:
            policy_rows += 1
            policy_regressions += sum(
                1 for entry in policy_differences if entry.get("regression")
            )
        # T11.69.4: both assessments, side by side and keyed by policy.  The
        # historical evidence list never mentions the construction record or a
        # bound observation, so the strict evidence cannot rewrite it.
        historical_evidence = [
            {"kind": "official-eval", "verdict": historically},
            {"kind": "dependency-replay", "verdict": dependency},
            {"kind": "artifact-binding", "verdict": artifact},
            {"kind": "expected-statement", "verdict": statement},
            {
                "kind": "lifecycle-replay",
                "verdict": "revoked" if revoked_bool else "not-revoked",
            },
        ]
        strict_evidence = list(historical_evidence)
        if construction_entry is not None:
            strict_evidence.append(
                {
                    "kind": "construction-record",
                    "path": construction_entry["path"],
                    "sha256": construction_entry["sha256"],
                }
            )
        if task in bound_observations:
            strict_evidence.append(
                {
                    "kind": "bound-observation",
                    "path": bound_observations[task].get("path") or "",
                    "sha256": bound_observations[task].get("sha256") or "",
                }
            )
        assessments = {
            "historical": evidence_assessment(
                task, "historical", historical_admissible, historical_evidence
            ),
            "strict": evidence_assessment(
                task, "strict", admissible, strict_evidence
            ),
        }
        # T11.90.1: current-engine freshness is reported in its own cell.  It is
        # derived from the task's admitted bound observation when one exists and
        # is never an input to K_proof, K_construction or K_observation.  A
        # historical `no` (the observation recorded an older engine) leaves the
        # evidence key intact; only an internal inconsistency refuses the record.
        engine_freeze_value = "unknown"
        if bound is not None:
            engine_freeze_value = (
                (bound.get("engine_freeze_match") or {}).get("value") or "unknown"
            )
        out_rows.append(
            [task, proof_key, key_reason]
            + [values[name] for name in DIMENSIONS]
            + [reasons[name] for name in DIMENSIONS]
            + [
                DIMENSION_POLICIES["independently_constructed"],
                DIMENSION_POLICIES["currently_admissible"],
                DIMENSION_POLICIES["currently_reproducible"],
                (
                    json.dumps(policy_differences, sort_keys=True, separators=(",", ":"))
                    if policy_differences
                    else ""
                ),
                json.dumps(assessments, sort_keys=True, separators=(",", ":")),
                engine_freeze_value,
            ]
        )
        key_counts["available" if is_hex64(proof_key) else "unavailable"] += 1
        key_records.append(
            {
                "task": task,
                "components": components,
                "proof_key": proof_key,
                "proof_reason": key_reason,
                "construction_key": construction_key,
                "construction_key_reason": construction_key_reason,
                "observation_key": observation_key,
                "observation_key_reason": observation_key_reason,
                "certificate_superseded": certificate_superseded,
                "supersedes": (
                    (bound or {}).get("record", {}).get("certificate_supersedes")
                ),
                "observation_path": (bound or {}).get("path"),
                "observation_sha256": (bound or {}).get("sha256"),
                "reproducible": reproducible,
                "reproducible_reason": repro_reason,
            }
        )

    if promotion_problems:
        print(
            "refusing: a negative->positive promotion cites no valid evidence:",
            file=sys.stderr,
        )
        for problem in promotion_problems[:20]:
            print(f"  refuse {problem}", file=sys.stderr)
        return 1

    ordered = sorted(key_records, key=lambda record: record["task"])
    collection_key, collection_reason = collection_identity(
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
                record["construction_key"],
                record["observation_key"],
                collection_key,
                record["proof_key"],
                record["proof_reason"],
                record["construction_key_reason"],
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
        + [
            "construction_policy",
            "admission_policy",
            "reproducibility_policy",
            "policy_differences",
            "assessments",
            "engine_freeze_match",
        ]
    )
    if opts["update_task"] is not None:
        if not out_rows or not key_records:
            print(
                f"refusing: the fold produced no row for {opts['update_task']}",
                file=sys.stderr,
            )
            return 1
        if len(out_rows) != 1:
            print(
                f"refusing: the fold produced {len(out_rows)} rows for "
                f"{opts['update_task']}; a targeted update writes exactly one",
                file=sys.stderr,
            )
            return 1
        return apply_update_task(
            opts, opts["update_task"], header, out_rows[0], key_records[0]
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
            "construction_key",
            "observation_key",
            "collection_key",
            "evidence_key",
            "evidence_key_reason",
            "construction_key_reason",
            "observation_key_reason",
        ]
    )
    with open(opts["evidence_keys_out"], "w", encoding="utf-8", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(key_header)
        writer.writerows(key_rows)

    admitted, refusals = check_consistency(key_observations)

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
            ("kernel", "kernel"),
            ("engine", "engine"),
            ("configuration", "configuration"),
            ("ledger", "ledger"),
            ("observation", "observation_sha256"),
            ("transcript", "transcript_sha256"),
            ("verdict", "verdict"),
        )
    ]

    construction_available = sum(
        1 for record in ordered if is_hex64(record["construction_key"])
    )
    statement_unknown = [
        record["task"]
        for record in ordered
        if not is_hex64(record["components"].get("statement") or "")
    ]
    certificate_unknown = [
        record["task"]
        for record in ordered
        if not is_hex64(record["components"].get("certificate") or "")
    ]
    transplanted = {
        row["task"]
        for row in accepted
        if (row.get("construction") or "").strip().startswith("transplanted:")
    }

    print(f"wrote {opts['out']}")
    print(f"wrote {opts['evidence_keys_out']}")
    print(f"rows {len(out_rows)}")
    print(
        "observation_denominator "
        + denominator_line(
            observation_denominator(
                os.path.join(ROOT, "research", "axis-a", "observations"),
                benchmark_tasks={row["task"] for row in accepted},
            )
        )
    )
    print(f"current_emission_rows {len(emitted_rows)}")
    print(
        f"policy_differences {policy_rows} rows "
        f"{policy_regressions} negative-preservation"
    )
    print(
        f"construction_records {len(construction_records)} "
        f"invalid {len(construction_problems)}"
    )
    for name, why in construction_problems:
        print(f"  refuse construction-record {name}: {why}")
    for name in DIMENSIONS:
        c = counts[name]
        print(f"{name}: yes={c['yes']} no={c['no']} unknown={c['unknown']}")
    print(f"evidence_key: available={key_counts['available']} unavailable={key_counts['unavailable']}")
    print(
        f"proof_key: available={key_counts['available']} "
        f"unavailable={key_counts['unavailable']}"
    )
    print(
        f"construction_key: available={construction_available} "
        f"unavailable={len(ordered) - construction_available}"
    )
    print(
        f"observation_key: available={observation_available} "
        f"unavailable={len(ordered) - observation_available}"
    )
    print(
        f"collection_key: {collection_key} reason={collection_reason or '-'} "
        f"n={len(ordered)} type=ordered-log"
    )
    print(f"evidence_key_admitted {len(admitted)} refused {len(refusals)}")
    print(
        "inventory_policy "
        + (inventory_policy if inventory_policy_declared(inventory_policy) else "undeclared")
    )
    print(f"statement_unknown {len(statement_unknown)}: {','.join(statement_unknown) or '-'}")
    print(
        f"certificate_unavailable {len(certificate_unknown)} "
        f"transplanted {len(transplanted)} "
        f"sets_equal={set(certificate_unknown) == transplanted} "
        f"subset_of_transplanted={set(certificate_unknown) <= transplanted}"
    )
    print(
        f"bound_observations: used={bound_used} "
        f"unavailable={len(bound_unavailable)} "
        f"current_artifact_superseded={bound_superseded}"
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
