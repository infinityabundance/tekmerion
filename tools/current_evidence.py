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

Usage:
    python3 tools/current_evidence.py --check
    python3 tools/current_evidence.py --out /tmp/current-identity-audit.json
    python3 tools/current_evidence.py --self-test

`--out` also records `engine_manifest_sha256` from the frozen engine descriptor
(`research/sealed/frozen.json`, or `--frozen PATH`), so the audit names the exact
kernel environment alongside the `replay_sha256` transcript digest.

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
SCHEMA = "tekmerion.current-identity-audit.v1"
HEX64 = re.compile(r"^[0-9a-f]{64}$")


class ResolveError(Exception):
    pass


def is_sha256(value) -> bool:
    return isinstance(value, str) and bool(HEX64.match(value))


def engine_manifest_from_doc(doc) -> str | None:
    """Return the frozen descriptor's `manifest_sha256`, or None if unusable.

    A missing field, a non-string, or anything that is not a 64-hex digest is
    unusable: the kernel environment cannot be named, so no engine binding can
    be recorded.
    """
    if not isinstance(doc, dict):
        return None
    manifest = doc.get("manifest_sha256")
    if not isinstance(manifest, str):
        return None
    manifest = manifest.strip().lower()
    return manifest if is_sha256(manifest) else None


def load_engine_manifest(path: Path) -> str:
    """Read the frozen engine descriptor and return its `manifest_sha256`."""
    try:
        data = path.read_bytes()
    except OSError as exc:
        raise ResolveError(f"cannot read frozen descriptor {path}: {exc}") from exc
    try:
        doc = json.loads(data)
    except json.JSONDecodeError as exc:
        raise ResolveError(f"frozen descriptor {path} is not valid JSON: {exc}") from exc
    manifest = engine_manifest_from_doc(doc)
    if manifest is None:
        raise ResolveError(
            f"frozen descriptor {path} has no valid manifest_sha256"
        )
    return manifest


def audit_engine_matches(doc: dict, expected: str) -> tuple[bool, str]:
    """Require the audit's engine manifest to equal the current frozen manifest."""
    recorded = (doc.get("engine_manifest_sha256") or "").strip().lower()
    if not recorded:
        return (
            False,
            "the audit records no engine_manifest_sha256; regenerate it with "
            "tools/current_evidence.py --out",
        )
    if not is_sha256(recorded):
        return False, f"audit engine_manifest_sha256 is malformed: {recorded!r}"
    if recorded != expected.strip().lower():
        return (
            False,
            f"audit engine_manifest_sha256={recorded} is stale "
            f"(current {expected})",
        )
    return True, ""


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
    engine_manifest_sha256: str = "",
) -> dict:
    tasks = []
    missing = []
    for task in sorted(accepted):
        row = current.get(task)
        if row is None:
            missing.append(task)
            continue
        tasks.append(
            {
                "task": task,
                "arch": task.split(".")[0],
                "answer_sha256": row["answer_sha256"],
                "source": "research/receipts/xcii25-dependency-closed-replay.json",
            }
        )
    return {
        "schema": SCHEMA,
        "generated_by": "tools/current_evidence.py",
        "replay_sha256": replay_sha256,
        "engine_manifest_sha256": engine_manifest_sha256,
        "note": (
            "answer_sha256 is the accepted/current identity after folding the validated "
            "identity-rebinding extensions over the base replay rows; it is not a fresh emission"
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

    # Kernel-environment binding (T11.57.1.3): the audit records the manifest and
    # freshness is a refusal on absence, malformation, or mismatch.
    engine = "f" * 64
    doc = audit(cur, ["t.a", "t.b"], "e" * 64, engine)
    check("engine manifest recorded", doc["engine_manifest_sha256"] == engine)
    check(
        "matching engine manifest accepted",
        audit_engine_matches(doc, engine)[0] is True,
    )
    check(
        "missing engine manifest refused",
        audit_engine_matches({}, engine)[0] is False,
    )
    check(
        "malformed engine manifest refused",
        audit_engine_matches({"engine_manifest_sha256": "XYZ"}, engine)[0] is False,
    )
    check(
        "stale engine manifest refused",
        audit_engine_matches({"engine_manifest_sha256": "a" * 64}, engine)[0]
        is False,
    )
    check(
        "frozen descriptor without manifest_sha256 rejected",
        engine_manifest_from_doc({"schema": "sealed-engine-freeze/v1"}) is None,
    )
    check(
        "frozen descriptor with malformed manifest_sha256 rejected",
        engine_manifest_from_doc({"manifest_sha256": "XYZ"}) is None,
    )
    with tempfile.TemporaryDirectory() as tmp:
        no_manifest = Path(tmp) / "frozen.json"
        no_manifest.write_text('{"schema": "sealed-engine-freeze/v1"}')
        try:
            load_engine_manifest(no_manifest)
            loaded_rejected = False
        except ResolveError:
            loaded_rejected = True
    check("loader refuses descriptor with no manifest_sha256", loaded_rejected)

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
        engine_manifest = load_engine_manifest(args.frozen) if args.out else ""
    except ResolveError as exc:
        print(f"RESOLVE_ERROR {exc}", file=sys.stderr)
        return 2

    current, events, rejections = resolve(replay)
    doc = audit(current, accepted, replay_digest, engine_manifest)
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
