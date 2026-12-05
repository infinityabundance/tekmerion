#!/usr/bin/env python3
"""Generate the evidence-dimension table for the accepted Axis A answers.

T10.6.3 + T11.1.  Every cell is derived from a committed file; none is hand
edited.  T11.1 makes admissibility **fail closed**: it is the reviewer's
conjunction, not a label.

    historically_accepted    an official `OK` verdict exists in a frozen
                             official-eval CSV (the same receipts the ledger
                             guard scans).
    currently_reproducible   the accepted answer identity was *emitted in the
                             current run* and the emitted SHA-256 equals the
                             audit's `answer_sha256`.  The evidence is
                             `research/axis-a/current-emission.csv`, written by
                             `.bench/xcii39/nonregress.py` plus the
                             `tests/xcii30_identity.rs` live path for the four
                             p25519 rows whose audited artefact is
                             `inlined_answer` (XCII.87).  Audit/replay
                             agreement alone is *not* enough.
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
                             requires independent-construction *protocol*
                             evidence.  `construction = generated` is a
                             provenance label, not evidence of independence, so
                             it is not used.  With no protocol record the
                             cell is `unknown` and the reason names what would
                             establish it.
    statement_bound          the conclusion digest recorded at adjudication
                             matches the specification's expected statement
                             digest.  No per-task conclusion digest is recorded
                             yet, so the cell is `unknown` with the reason; it
                             is never defaulted to `yes`.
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

Value rule (three-valued AND): `currently_admissible` is `yes` only when every
conjunct is `yes`; `no` when any conjunct is `no`; otherwise `unknown` with the
reason list.  An `unknown` conjunct (statement binding, for every row today) is
an honest `unknown`, never coerced to `yes`.

Usage:
    python3 tools/evidence_dimensions.py [--out PATH]
                                         [--artifact-bindings PATH]

`--out` writes the table elsewhere (used for the control runs).
`--artifact-bindings` points the binding check at an alternate CSV (used by the
corruption control); it never mutates the committed table.

Writes: research/axis-a/evidence-dimensions.csv (or `--out`).
"""

from __future__ import annotations

import csv
import hashlib
import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

COVERAGE = os.path.join(ROOT, "research", "axis-a", "coverage.csv")
AUDIT = os.path.join(ROOT, "research", "receipts", "xcii22-provenance-audit.json")
REPLAY = os.path.join(ROOT, "research", "receipts", "xcii25-dependency-closed-replay.json")
EVENTS = os.path.join(ROOT, "research", "receipts", "supersession-events.json")
ARTIFACTS = os.path.join(ROOT, "research", "axis-a", "artifact-bindings.csv")
CURRENT_EMISSION = os.path.join(ROOT, "research", "axis-a", "current-emission.csv")
# Optional future inputs.  Their absence is the current, recorded state, not an
# error: statement binding and independent construction are `unknown` until a
# committed per-task record exists.
EXPECTED_STATEMENTS = os.path.join(ROOT, "research", "axis-a", "expected-statements.csv")
INDEPENDENCE_PROTOCOL = os.path.join(ROOT, "research", "protocols", "independent-construction.json")
OUT = os.path.join(ROOT, "research", "axis-a", "evidence-dimensions.csv")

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

REPLAY_IDENTITIES = {"re-run", "reused-byte-identical", "rerun-current"}
FOUNDATIONAL_MASK = [1, 2, 3]

STATEMENT_ABSENT_REASON = (
    "no-per-task-expected-statement-digest-recorded: T11.1.4 requires the "
    "adjudicated conclusion digest to equal the specification's expected "
    "statement digest, but no committed task->expected-statement-sha256 table "
    "and no per-task adjudicated conclusion digest exist yet (XCII.93 names the "
    "requirement only). Establish it with `research/axis-a/expected-statements.csv` "
    "{task,expected_statement_sha256,adjudicated_conclusion_sha256}."
)
INDEPENDENCE_ABSENT_REASON = (
    "no-independent-construction-protocol-evidence: `construction = generated` "
    "records who ran the emitter, not that a second constructor worked "
    "independently. Establish it with a preregistered protocol under "
    "`research/protocols/` and a receipt in which a second constructor/process "
    "that did not see the first derives the same answer, compared by identity."
)


def load_json(path: str):
    with open(path, "r", encoding="utf-8") as handle:
        return json.load(handle)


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


def is_hex64(value: str) -> bool:
    value = (value or "").strip().lower()
    return len(value) == 64 and all(c in "0123456789abcdef" for c in value)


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


def current_emission_dimension(
    task: str,
    audit_row: dict | None,
    emission: dict[str, dict[str, str]],
):
    """Current emission evidence, not audit/replay agreement.

    Reads `research/axis-a/current-emission.csv`:
    `task,emitted_sha256,audit_sha256,matches,command`.  `yes` only when the row
    exists, `matches = yes`, and the emitted hash is a well-formed SHA-256 that
    equals the audit's `answer_sha256`.
    """
    row = emission.get(task)
    if row is None:
        return "unknown", "no-current-emission-row"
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
    """The adjudicated conclusion digest vs the expected statement digest."""
    if not expected:
        return "unknown", STATEMENT_ABSENT_REASON
    row = expected.get(task)
    if row is None:
        return "unknown", "no-expected-statement-row"
    want = (row.get("expected_statement_sha256") or "").strip().lower()
    got = (row.get("adjudicated_conclusion_sha256") or "").strip().lower()
    if not is_hex64(want):
        return "unknown", f"expected-statement-sha256-malformed:{want!r}"
    if not is_hex64(got):
        return "unknown", f"adjudicated-conclusion-sha256-malformed:{got!r}"
    if got != want:
        return "no", f"conclusion-mismatch:adjudicated={got}:expected={want}"
    return "yes", ""


def independence_dimension(task: str, protocol: dict):
    """Independent-construction protocol evidence; never `construction`."""
    if not protocol:
        return "unknown", INDEPENDENCE_ABSENT_REASON
    entry = protocol.get("tasks", {}).get(task)
    if entry is None:
        return "unknown", "task-not-in-independent-construction-protocol"
    if entry.get("independent_construction") is True and entry.get("receipt"):
        return "yes", ""
    return "no", f"protocol-entry-not-independent:{entry!r}"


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
# Main
# ---------------------------------------------------------------------------


def parse_args(argv: list[str]):
    out = OUT
    artifacts = ARTIFACTS
    i = 0
    while i < len(argv):
        key = argv[i]
        if key == "--out":
            out = argv[i + 1]
            i += 2
        elif key == "--artifact-bindings":
            artifacts = argv[i + 1]
            i += 2
        else:
            raise SystemExit(f"unknown argument {key!r}")
    return out, artifacts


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


def main(argv: list[str]) -> int:
    out_path, artifacts_path = parse_args(argv)

    with open(COVERAGE, "r", encoding="utf-8", newline="") as handle:
        coverage = list(csv.DictReader(handle))

    accepted = [row for row in coverage if row["status"] == "official_accepted"]
    accepted.sort(key=lambda row: row["task"])

    audit = {entry["task"]: entry for entry in load_json(AUDIT)["tasks"]}
    replay = {row["task"]: row for row in load_json(REPLAY)["rows"]}
    events = load_json(EVENTS).get("events", [])
    artifact_bindings = load_csv_map(artifacts_path)
    emission = load_csv_map(CURRENT_EMISSION)
    expected = load_csv_map(EXPECTED_STATEMENTS)
    protocol = load_json(INDEPENDENCE_PROTOCOL) if os.path.exists(INDEPENDENCE_PROTOCOL) else {}

    event_tasks = {event["task"] for event in events}
    if event_tasks & {row["task"] for row in accepted}:
        print(
            "refusing: a superseded task is also marked accepted",
            file=sys.stderr,
        )
        return 1

    ok = official_ok_rows()

    out_rows = []
    counts = {name: {"yes": 0, "no": 0, "unknown": 0} for name in DIMENSIONS}
    emitted_rows = set()
    for row in accepted:
        task = row["task"]
        if task in emission:
            emitted_rows.add(task)

        historically = "yes" if task in ok else "no"
        hist_reason = "" if historically == "yes" else "no-OK-row-in-frozen-verdict-receipts"

        reproducible, repro_reason = current_emission_dimension(
            task, audit.get(task), emission
        )
        dependency, dep_reason = dependency_dimension(task, replay)
        artifact, artifact_reason = artifact_binding(task, artifact_bindings)
        independent, indep_reason = independence_dimension(task, protocol)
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
            [task]
            + [values[name] for name in DIMENSIONS]
            + [reasons[name] for name in DIMENSIONS]
        )

    header = ["task"] + DIMENSIONS + [f"{name}_reason" for name in DIMENSIONS]
    with open(out_path, "w", encoding="utf-8", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(header)
        writer.writerows(out_rows)

    print(f"wrote {out_path}")
    print(f"rows {len(out_rows)}")
    print(f"current_emission_rows {len(emitted_rows)}")
    for name in DIMENSIONS:
        c = counts[name]
        print(f"{name}: yes={c['yes']} no={c['no']} unknown={c['unknown']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
