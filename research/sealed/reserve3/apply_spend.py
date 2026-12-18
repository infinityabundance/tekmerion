#!/usr/bin/env python3
"""Apply the single-target reserve3 spend after anchoring (T11.117.15).

Sequence enforced:
  * the active 33-task reserve must be byte-identically archived as
    ``research/axis-a/sealed-reserve-v3.json`` with its ``.ots`` present;
  * the fixed preregistration must select exactly the single tomont target;
  * **T11.118.4:** the preregistered plan-only routing gate must pass on the
    target's public query through the frozen jail/emitter path before anything
    is written; any refusal aborts the spend and leaves the active reserve and
    spent ledger untouched;
  * the pre-spend 7-id spent record is archived byte-identically as
    ``research/axis-a/sealed-reserve-spent-pre-reserve3.json`` so frozen v1-v4
    registries stay byte-verifiable after the active list shrinks;
  * the active reserve is reduced to 32 ids and the spent ledger gains the
    single spent id.  No second target is spent.

Run only once, after preregistration anchoring and before preflight.  Use
``--check-only`` to run the validation and plan-only gate without writing any
reserve/spent file.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
TOOLS = ROOT / "tools"
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))
import sealed_spend_gate  # noqa: E402

TARGET = "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT"
EXPECTED_ACTIVE_SHA = "656c65d939f2285dfcbba7e9a5c725376daa4358d5454fbed3d936149dd5105b"
EXPECTED_ACTIVE_SIZE = 33
EXPECTED_ACTIVE_TASK_SHA = "a75e896a59444f12fd27d9e76e78db370a78d8b9e8a44b8cb753b4276173a77a"


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def reserve_digest(tasks: list[str]) -> str:
    material = "".join(task + "\n" for task in sorted(tasks))
    return hashlib.sha256(material.encode("utf-8")).hexdigest()


def apply_spend(root: Path = ROOT, gate=None, *, check_only: bool = False) -> dict:  # noqa: C901
    axis = root / "research/axis-a"
    active_path = axis / "sealed-reserve.json"
    archive_v1 = axis / "sealed-reserve-v1.json"
    archive_v1_ots = axis / "sealed-reserve-v1.json.ots"
    archive_v2 = axis / "sealed-reserve-v2.json"
    archive_v2_ots = axis / "sealed-reserve-v2.json.ots"
    archive_v3 = axis / "sealed-reserve-v3.json"
    archive_v3_ots = axis / "sealed-reserve-v3.json.ots"
    spent_path = axis / "sealed-reserve-spent.json"
    spent_snapshot = axis / "sealed-reserve-spent-pre-reserve3.json"
    prereg_path = root / "research/sealed/reserve3/preregistration.json"

    active_raw = active_path.read_bytes()
    active_sha = sha256_bytes(active_raw)
    if active_sha != EXPECTED_ACTIVE_SHA:
        raise SystemExit(f"active reserve sha changed unexpectedly: {active_sha}")
    active = json.loads(active_raw.decode("utf-8"))
    if active["size"] != EXPECTED_ACTIVE_SIZE:
        raise SystemExit(f"active reserve size changed unexpectedly: {active['size']}")
    if active["sha256"] != EXPECTED_ACTIVE_TASK_SHA:
        raise SystemExit("active reserve task-list digest changed unexpectedly")
    if not archive_v3.is_file() or archive_v3.read_bytes() != active_raw:
        raise SystemExit("sealed-reserve-v3.json is not byte-identical to the active reserve")
    if not archive_v3_ots.is_file():
        raise SystemExit("sealed-reserve-v3.json.ots must exist before the spend")
    prereg = json.loads(prereg_path.read_text(encoding="utf-8"))
    if prereg.get("selected_task_ids") != [TARGET]:
        raise SystemExit(f"preregistered selection disagrees: {prereg.get('selected_task_ids')}")

    # T11.118.4: plan-only routing gate on the target's public query, before
    # any reserve or spent-ledger write.  A refusal propagates and leaves the
    # target in the active reserve.
    if gate is None:
        gate_report = sealed_spend_gate.require_preregistration_gate(
            prereg_path, repo=root, frozen_json=root / "research/sealed/frozen.json"
        )
    else:
        gate_report = gate(prereg_path, root)
    if isinstance(gate_report, dict) and gate_report.get("ok") is False:
        raise sealed_spend_gate.PlanGateRefused(
            str(gate_report.get("reason") or "plan-gate-refused"), gate_report
        )

    old_spent_raw = spent_path.read_bytes()

    tasks = list(active["tasks"])
    if TARGET not in tasks:
        raise SystemExit("selected id missing from active reserve")
    remaining = sorted(task for task in tasks if task != TARGET)
    if len(remaining) != EXPECTED_ACTIVE_SIZE - 1:
        raise SystemExit("remaining count unexpected")
    task_list_sha = reserve_digest(remaining)

    v1_sha = sha256_bytes(archive_v1.read_bytes())
    v1_ots_sha = sha256_bytes(archive_v1_ots.read_bytes())
    v2_sha = sha256_bytes(archive_v2.read_bytes())
    v2_ots_sha = sha256_bytes(archive_v2_ots.read_bytes())
    v3_sha = sha256_bytes(active_raw)
    v3_ots_sha = sha256_bytes(archive_v3_ots.read_bytes())

    new_note = (
        "Protected, development-excluded evaluation reserve. The guard refuses every id "
        "here in every mode (develop, sealed-eval and spent), and tools/sealed_preflight.py "
        "fails if any id leaks into the disclosed allow-list, a spent manifest or a selected "
        "population. The original 40-task v1 reserve is archived byte-identically as "
        f"research/axis-a/sealed-reserve-v1.json (file sha256 {v1_sha}, task-list sha256 "
        "d3b7af68c4fb9177aaf2fc2a2a7123ec89edbba5a546e8f2f82865b33b4f4ba8) with its OTS "
        f"proof as research/axis-a/sealed-reserve-v1.json.ots (sha256 {v1_ots_sha}). "
        "The 4 ids spent by the preregistered reserve1 jailed run (T11.105.14 / xcii641) "
        "are arm.bignum_deamont_p256.BIGNUM_DEAMONT_P256_CORRECT, "
        "arm.bignum_emontredc.BIGNUM_EMONTREDC_CORRECT, "
        "x86.bignum_amontmul.BIGNUM_AMONTMUL_CORRECT, "
        "x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT. The 36-task reserve was archived "
        "byte-identically as research/axis-a/sealed-reserve-v2.json "
        f"(file sha256 {v2_sha}, task-list sha256 "
        "56312e98684d76c2304e0c94dbb0d9dbb2399938412c4d6d46aaad5f99ab59ac) with its OTS "
        f"proof as research/axis-a/sealed-reserve-v2.json.ots (sha256 {v2_ots_sha}). "
        "The 3 ids spent by the preregistered reserve2 jailed run (T11.109.1 / xcii679) "
        "are x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT, "
        "x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT, "
        "x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT. The 33-task reserve "
        "was archived byte-identically as research/axis-a/sealed-reserve-v3.json "
        f"(file sha256 {v3_sha}, task-list sha256 {EXPECTED_ACTIVE_TASK_SHA}) with its OTS "
        f"proof as research/axis-a/sealed-reserve-v3.json.ots (sha256 {v3_ots_sha}) before "
        "the reserve3 cold protected spend. The single id spent by the preregistered "
        "reserve3 cold run (T11.117.15 / xcii728) is "
        + TARGET
        + "; it is recorded in research/axis-a/sealed-reserve-spent.json and removed "
        f"from this active list (32 remaining)."
    )
    active_doc = dict(active)
    active_doc.update(
        {
            "generated_for": "T11.117.15; spent in xcii728 reserve3 cold run",
            "size": len(remaining),
            "tasks": remaining,
            "sha256": task_list_sha,
            "note": new_note,
        }
    )
    new_active_raw = (json.dumps(active_doc, indent=2) + "\n").encode("utf-8")
    new_active_sha = sha256_bytes(new_active_raw)

    spent_doc = json.loads(old_spent_raw.decode("utf-8"))
    spent_map = dict(spent_doc.get("spent", {}))
    spent_map[TARGET] = (
        "Spent by the preregistered reserve3 cold protected run (T11.117.15 / "
        "research/sealed/reserve3/preregistration.json). Removed from the active "
        "33-task reserve after archiving v3 byte-identically."
    )
    spent_doc.update(
        {
            "schema": "tekmerion.sealed-reserve-spent/v1",
            "generated_for": "T11.117.15 (reserve3 cold protected spend)",
            "run_label": "reserve3 (T11.117.15)",
            "preregistration": "research/sealed/reserve3/preregistration.json",
            "active_size": len(remaining),
            "active_file_sha256": new_active_sha,
            "active_task_list_sha256": task_list_sha,
            "archived_v3": "research/axis-a/sealed-reserve-v3.json",
            "archived_v3_sha256": v3_sha,
            "archived_v3_task_list_sha256": EXPECTED_ACTIVE_TASK_SHA,
            "archived_v3_ots": "research/axis-a/sealed-reserve-v3.json.ots",
            "archived_v3_ots_sha256": v3_ots_sha,
            "pre_reserve3_spent_snapshot": "research/axis-a/sealed-reserve-spent-pre-reserve3.json",
            "pre_reserve3_spent_snapshot_sha256": sha256_bytes(old_spent_raw),
            "note": (
                "The disclosed-development-allowlist is separate and does not list these "
                "ids; sealed_preflight --spent-manifest checks that the active reserve is "
                "disjoint from both this spent set and the selected population. Spent map "
                "accumulates the 4 reserve1 ids, 3 reserve2 ids and 1 reserve3 id (8 total)."
            ),
            "spent": dict(sorted(spent_map.items())),
        }
    )
    new_spent_raw = (json.dumps(spent_doc, indent=2, sort_keys=True) + "\n").encode("utf-8")

    summary = {
        "active_size": len(remaining),
        "active_file_sha256": new_active_sha,
        "active_task_list_sha256": task_list_sha,
        "spent_record_sha256": sha256_bytes(new_spent_raw),
        "spent_count": len(spent_map),
        "spent_ids": TARGET,
        "plan_gate_ok": True,
        "wrote": not check_only,
    }
    if check_only:
        return summary

    spent_snapshot.write_bytes(old_spent_raw)
    if spent_snapshot.read_bytes() != old_spent_raw:
        raise SystemExit("pre-spend spent snapshot is not byte-identical")

    active_path.write_bytes(new_active_raw)
    spent_path.write_bytes(new_spent_raw)
    return summary


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--check-only",
        action="store_true",
        help="validate and run the plan-only routing gate without writing reserve state",
    )
    args = parser.parse_args(argv)
    try:
        summary = apply_spend(ROOT, check_only=args.check_only)
    except sealed_spend_gate.PlanGateRefused as exc:
        raise SystemExit(f"apply_spend refused: {exc.reason}")
    print("active_size", summary["active_size"])
    print("active_file_sha256", summary["active_file_sha256"])
    print("active_task_list_sha256", summary["active_task_list_sha256"])
    print("spent_record_sha256", summary["spent_record_sha256"])
    print("spent_count", summary["spent_count"])
    print("spent_ids", summary["spent_ids"])
    print("plan_gate_ok", str(summary["plan_gate_ok"]).lower())
    print("wrote", str(summary["wrote"]).lower())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
