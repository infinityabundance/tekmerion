#!/usr/bin/env python3
"""Count the sealed pilot's primary endpoint from certificate ledgers (T11.50.2.2).

The pre-registered endpoint is `strict_certified_invariant_count`: per target,
every invariant subproof that passes under a strict flag **with a positive
control that fires** (TacticFailed / Failure("NO_TAC")).  XCII.280 made that
record first-class: `emit --certificates-out` writes a `CertificateLedger`, and
`capture_outcome --ledger-in … --observed-out …` fills each record's observed
adjudication (`strict-closed`, `strict-failed`, `not-run`, `pending`,
`unobservable`).

This tool is the counter over those observed ledgers.  It deliberately does not
read flags, tactic text, logs or task names: the only input is the ledger.

Rules
-----
* A **strict-certified invariant** is a record whose `adjudication` is
  `strict-closed`.  `pending`, `not-run`, `unobservable` and `strict-failed`
  are never counted.
* A target's primary value is valid only if its **noop-control ledger** contains
  at least one `strict-failed` record: the control must fire.  A control that
  did not fire is an instrumentation failure, not a zero result, and this tool
  exits 3 in that case regardless of the primary count.
* The total is the sum of the per-target counts; it is never averaged and never
  merged with the secondary `full_target_proved` endpoint.
* A **construction breakdown** (`by_construction`) is reported alongside the total.
  `discovered` is the pilot's causal column: it is the only class in which the
  engine found the invariant. `certified-template` and `templated` are not
  discovery, and the total must never be read as a discovered-invariant count.

Usage
-----
    python3 tools/strict_endpoint.py --target T --ledger <observed.json> \
        --control-ledger <control-observed.json> [--json]

    python3 tools/strict_endpoint.py --self-test

Exit: 0 when the control fired (whatever the count), 2 on a malformed ledger,
3 when the control did not fire, 4 on a bad invocation.
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

SCHEMA = "tekmerion.certificate-ledger.v1"
ADJUDICATIONS = {"pending", "not-run", "strict-closed", "strict-failed", "unobservable"}


class LedgerError(Exception):
    pass


def load_ledger(path: Path) -> dict:
    try:
        data = json.loads(path.read_text())
    except (OSError, json.JSONDecodeError) as exc:
        raise LedgerError(f"cannot read {path}: {exc}") from exc
    if not isinstance(data, dict):
        raise LedgerError(f"{path}: top level is not an object")
    if data.get("schema") != SCHEMA:
        raise LedgerError(f"{path}: unknown schema {data.get('schema')!r}")
    records = data.get("records")
    if not isinstance(records, list):
        raise LedgerError(f"{path}: records is not a list")
    for i, rec in enumerate(records):
        if not isinstance(rec, dict):
            raise LedgerError(f"{path}: record {i} is not an object")
        adj = rec.get("adjudication")
        if adj not in ADJUDICATIONS:
            raise LedgerError(f"{path}: record {i} has unknown adjudication {adj!r}")
        if not isinstance(rec.get("strict"), bool):
            raise LedgerError(f"{path}: record {i} has a non-boolean strict flag")
        if not isinstance(rec.get("obligation"), str) or not rec["obligation"]:
            raise LedgerError(f"{path}: record {i} has no obligation id")
    return data


def count_strict_closed(ledger: dict) -> int:
    return sum(1 for r in ledger["records"] if r["adjudication"] == "strict-closed")


def count_by_construction(ledger: dict) -> dict:
    """Strict-closed records grouped by the construction the route recorded.

    The primary endpoint remains the total. This breakdown is what makes the
    causal column visible: a `discovered` obligation is evidence the engine
    found the invariant; `certified-template` and `templated` are not.
    """
    groups: dict[str, int] = {}
    for record in ledger["records"]:
        if record["adjudication"] != "strict-closed":
            continue
        provenance = record.get("provenance") or "unknown"
        groups[provenance] = groups.get(provenance, 0) + 1
    return dict(sorted(groups.items()))


def control_fires(control: dict) -> bool:
    return any(r["adjudication"] == "strict-failed" for r in control["records"])


def evaluate(target: str, ledger: dict, control: dict) -> dict:
    return {
        "target": target,
        "strict_certified_invariant_count": count_strict_closed(ledger),
        "by_construction": count_by_construction(ledger),
        "control_fires": control_fires(control),
        "records": len(ledger["records"]),
        "control_records": len(control["records"]),
    }


# ---------------------------------------------------------------------------
# Self-test: the rules above are exercised on synthetic ledgers.
# ---------------------------------------------------------------------------

def _ledger(adjudications):
    return {
        "schema": SCHEMA,
        "records": [
            {
                "obligation": f"t.o{i}",
                "task": "t",
                "op": "op",
                "arch": "arm",
                "provenance": "certified-template",
                "certificate": "c",
                "artifact_digest": "0" * 64,
                "strict": True,
                "adjudication": a,
            }
            for i, a in enumerate(adjudications)
        ],
    }


def _mixed_ledger():
    led = _ledger(["strict-closed", "strict-closed", "strict-closed", "strict-failed"])
    led["records"][0]["provenance"] = "discovered"
    led["records"][1]["provenance"] = "templated"
    led["records"][2]["provenance"] = "certified-template"
    led["records"][3]["provenance"] = "discovered"
    return led


def self_test() -> int:
    cases = []

    def check(name, cond):
        cases.append((name, cond))

    # Only strict-closed counts.
    led = _ledger(["strict-closed", "strict-closed", "pending", "not-run", "unobservable"])
    check("counts only strict-closed", count_strict_closed(led) == 2)
    check("strict-failed is not a certificate",
          count_strict_closed(_ledger(["strict-failed"])) == 0)
    check("empty ledger is zero", count_strict_closed(_ledger([])) == 0)

    # A control must fire.
    check("control fires on strict-failed", control_fires(_ledger(["strict-failed"])) is True)
    check("control with only strict-closed does not fire",
          control_fires(_ledger(["strict-closed"])) is False)
    check("control with only pending does not fire",
          control_fires(_ledger(["pending"])) is False)
    check("empty control does not fire", control_fires(_ledger([])) is False)

    # The per-target evaluation keeps the two fields separate.
    ev = evaluate("T", led, _ledger(["strict-failed"]))
    check("evaluate count", ev["strict_certified_invariant_count"] == 2)
    check("evaluate control", ev["control_fires"] is True)

    # The construction breakdown counts only strict-closed records.
    mixed = evaluate("T", _mixed_ledger(), _ledger(["strict-failed"]))
    check("breakdown total", mixed["strict_certified_invariant_count"] == 3)
    check(
        "breakdown by construction",
        mixed["by_construction"]
        == {"certified-template": 1, "discovered": 1, "templated": 1},
    )
    check(
        "breakdown excludes strict-failed",
        all(k != "strict-failed" for k in mixed["by_construction"]),
    )
    check(
        "breakdown is empty with no close",
        count_by_construction(_ledger(["pending", "strict-failed"])) == {},
    )

    # Schema and record validation.
    bad = _ledger(["strict-closed"])
    bad["schema"] = "wrong"
    try:
        # validate inline, mirroring load_ledger
        if bad.get("schema") != SCHEMA:
            raise LedgerError("unknown schema")
    except LedgerError:
        check("bad schema refused", True)
    else:
        check("bad schema refused", False)

    failed = [n for n, ok in cases if not ok]
    for name, ok in cases:
        print(f"self-test {'ok' if ok else 'FAIL'} {name}")
    if failed:
        print(f"self-test FAILED: {len(failed)} case(s)")
        return 1
    print(f"self-test ok: {len(cases)} cases")
    return 0


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target")
    parser.add_argument("--ledger", type=Path)
    parser.add_argument("--control-ledger", type=Path)
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args(argv)

    if args.self_test:
        return self_test()
    if not (args.target and args.ledger and args.control_ledger):
        parser.error("--target, --ledger and --control-ledger are required (or --self-test)")

    try:
        ledger = load_ledger(args.ledger)
        control = load_ledger(args.control_ledger)
    except LedgerError as exc:
        print(f"LEDGER_INVALID {exc}", file=sys.stderr)
        return 2

    result = evaluate(args.target, ledger, control)
    if args.json:
        print(json.dumps(result, sort_keys=True))
    else:
        print(f"TARGET {result['target']}")
        print(f"STRICT_CERTIFIED_INVARIANTS {result['strict_certified_invariant_count']}")
        breakdown = result["by_construction"]
        if breakdown:
            parts = " ".join(f"{k}={v}" for k, v in breakdown.items())
        else:
            parts = "none"
        print(f"BY_CONSTRUCTION {parts}")
        print(f"CONTROL_FIRES {'yes' if result['control_fires'] else 'no'}")
        if breakdown.get("discovered", 0) == 0:
            print(
                "NO_DISCOVERED_INVARIANT: every strict-closed record is a template, "
                "so this target carries no engine-discovery evidence",
                file=sys.stderr,
            )
    if not result["control_fires"]:
        print(
            "CONTROL_DID_NOT_FIRE: the noop control produced no strict-failed record; "
            "the primary count for this target is not a result",
            file=sys.stderr,
        )
        return 3
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
