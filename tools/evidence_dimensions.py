#!/usr/bin/env python3
"""Generate the six-dimension evidence table for the accepted Axis A answers.

T10.6.3 (new): six independent evidence dimensions per accepted answer, each
derived from committed files, none hand-edited.

    historically_accepted   an official `OK` verdict exists in a frozen
                            official-eval CSV (the same receipts the ledger
                            guard scans).
    currently_reproducible  the audited answer identity is present in the
                            XCII.22 audit and the XCII.25 replay with the same
                            `answer_sha256`, and the replay row records that the
                            identity was reused (`reused-byte-identical`) or
                            re-run (`re-run`, `rerun-current`), so the current
                            tree's artefact is bound to that identity.
                            XCII.87 confirms the four ARM p25519 rows on the
                            current tree explicitly.
    dependency_closed       the XCII.25 replay row is PASS with the standard
                            axiom mask, zero hypotheses, registry 3, axioms 3.
    artifact_bound          the proof is bound to the exact executable
                            artefact it is about.  `yes` only when a row in
                            `research/axis-a/artifact-bindings.csv` names an
                            object whose recorded SHA-256 equals the current
                            `sha256sum` on disk.  `no` on a hash mismatch;
                            `unknown` only when the table row or the object is
                            absent.  The reason for every non-`yes` is written
                            to the `artifact_bound_reason` column and in
                            `research/receipts/xcii90-artifact-binding.md`.
    independently_constructed
                            the coverage ledger's `construction` column says
                            `generated:<receipt>` (yes) or
                            `transplanted:<receipt>` (no).  Construction
                            provenance is the authoritative record.
    currently_admissible    the current ledger admits the row: status
                            `official_accepted`, a solver label, a provenance
                            class, a construction record, and a dependency-closed
                            replay.  Superseded rows are never admissible.

Usage: python3 tools/evidence_dimensions.py
Writes: research/axis-a/evidence-dimensions.csv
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
    "currently_reproducible",
    "dependency_closed",
    "artifact_bound",
    "independently_constructed",
    "currently_admissible",
]

REPLAY_IDENTITIES = {"re-run", "reused-byte-identical", "rerun-current"}


def load_json(path: str):
    with open(path, "r", encoding="utf-8") as handle:
        return json.load(handle)


def load_artifact_bindings() -> dict[str, dict[str, str]]:
    """The committed proof-to-object SHA-256 table, keyed by task."""
    if not os.path.exists(ARTIFACTS):
        return {}
    with open(ARTIFACTS, "r", encoding="utf-8", newline="") as handle:
        return {row["task"]: row for row in csv.DictReader(handle)}


def file_sha256(path: str) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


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
    return "yes", "sha256-match"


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


def main() -> int:
    with open(COVERAGE, "r", encoding="utf-8", newline="") as handle:
        coverage = list(csv.DictReader(handle))

    accepted = [row for row in coverage if row["status"] == "official_accepted"]
    superseded = {row["task"] for row in coverage if row["status"] == "superseded"}
    accepted.sort(key=lambda row: row["task"])

    audit = {
        entry["task"]: entry
        for entry in load_json(AUDIT)["tasks"]
    }
    replay = {
        row["task"]: row
        for row in load_json(REPLAY)["rows"]
    }
    events = load_json(EVENTS).get("events", [])
    artifact_bindings = load_artifact_bindings()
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
    for row in accepted:
        task = row["task"]

        historically = "yes" if task in ok else "no"

        a = audit.get(task)
        r = replay.get(task)
        identity_bound = (
            a is not None
            and r is not None
            and a.get("answer_sha256")
            and a.get("answer_sha256") == r.get("answer_sha256")
            and r.get("identity") in REPLAY_IDENTITIES
        )
        reproducible = "yes" if identity_bound else "unknown"

        dependency_closed = (
            "yes"
            if (
                r is not None
                and r.get("status") == "PASS"
                and r.get("axiom_mask_standard") is True
                and r.get("nhyps") == 0
                and r.get("session_registry_size") == 3
                and r.get("session_axioms_count") == 3
            )
            else ("no" if r is not None else "unknown")
        )

        artifact, artifact_reason = artifact_binding(task, artifact_bindings)

        construction = row.get("construction", "")
        if construction.startswith("generated:research/receipts/"):
            independent = "yes"
        elif construction.startswith("transplanted:research/receipts/"):
            independent = "no"
        else:
            independent = "unknown"

        labelled = (
            row["solver"] in {"solver-free", "solver-assisted"}
            and row["provenance"] in {"structural", "ported", "mixed"}
            and (
                construction.startswith("generated:research/receipts/")
                or construction.startswith("transplanted:research/receipts/")
                or construction == "unrecorded"
            )
        )
        admissible = (
            "yes"
            if (
                row["status"] == "official_accepted"
                and task not in superseded
                and labelled
                and dependency_closed == "yes"
            )
            else "no"
        )

        values = {
            "historically_accepted": historically,
            "currently_reproducible": reproducible,
            "dependency_closed": dependency_closed,
            "artifact_bound": artifact,
            "independently_constructed": independent,
            "currently_admissible": admissible,
        }
        for name in DIMENSIONS:
            if values[name] not in counts[name]:
                print(f"refusing: {task} {name}={values[name]!r}", file=sys.stderr)
                return 1
            counts[name][values[name]] += 1
        out_rows.append(
            [task] + [values[name] for name in DIMENSIONS] + [artifact_reason]
        )

    with open(OUT, "w", encoding="utf-8", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(["task"] + DIMENSIONS + ["artifact_bound_reason"])
        writer.writerows(out_rows)

    print(f"wrote {OUT}")
    print(f"rows {len(out_rows)}")
    for name in DIMENSIONS:
        c = counts[name]
        print(f"{name}: yes={c['yes']} no={c['no']} unknown={c['unknown']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
