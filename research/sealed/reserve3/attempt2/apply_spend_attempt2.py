#!/usr/bin/env python3
"""Apply the single-target reserve3 attempt-2 spend after anchoring (T11.118.5).

Sequence enforced:
  * attempt 1 is voided append-only (void record + OTS) and the target is back
    in the 33-id active reserve;
  * the attempt-2 preregistration is fixed, anchored and selects exactly the
    single tomont target;
  * the plan-only routing gate passes on the target's public query through the
    frozen jail/emitter path before anything is written;
  * the restored 33-id active reserve is archived byte-identically as
    ``research/axis-a/sealed-reserve-v5.json`` with its ``.ots`` present;
  * the pre-spend 7-id spent record is archived byte-identically as
    ``research/axis-a/sealed-reserve-spent-pre-reserve3-attempt2.json``;
  * the active reserve is reduced to 32 ids and the spent ledger gains the id
    again with attempt-2 metadata while retaining the attempt-1 void history.
    No second target is spent.

Run only once, after preregistration anchoring and before preflight.  Use
``--check-only`` to run validation and the plan-only gate without writing.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
TOOLS = ROOT / "tools"
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))
import sealed_spend_gate  # noqa: E402

TARGET = "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT"
PREREG_REL = "research/sealed/reserve3/attempt2/preregistration.json"
VOID_RECORD_REL = "research/sealed/reserve3/void-attempt1.json"
VOID_OTS_REL = "research/sealed/reserve3/void-attempt1.json.ots"


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def reserve_digest(tasks: list[str]) -> str:
    return sha256_bytes("".join(task + "\n" for task in sorted(tasks)).encode("utf-8"))


def apply_spend(root: Path = ROOT, gate=None, *, check_only: bool = False) -> dict:  # noqa: C901
    axis = root / "research/axis-a"
    active_path = axis / "sealed-reserve.json"
    archive_v5 = axis / "sealed-reserve-v5.json"
    archive_v5_ots = axis / "sealed-reserve-v5.json.ots"
    spent_path = axis / "sealed-reserve-spent.json"
    spent_snapshot = axis / "sealed-reserve-spent-pre-reserve3-attempt2.json"
    prereg_path = root / PREREG_REL
    void_path = root / VOID_RECORD_REL
    void_ots = root / VOID_OTS_REL

    active_raw = active_path.read_bytes()
    active_sha = sha256_bytes(active_raw)
    active = json.loads(active_raw.decode("utf-8"))
    prereg = json.loads(prereg_path.read_text(encoding="utf-8"))
    if prereg.get("selected_task_ids") != [TARGET]:
        raise SystemExit(f"attempt2 preregistration selection disagrees: {prereg.get('selected_task_ids')}")
    if prereg.get("attempt_number") != 2 or prereg.get("attempt", {}).get("attempt_number") != 2:
        raise SystemExit("attempt2 preregistration is not attempt number 2")
    expected_active_sha = prereg.get("reserve", {}).get("active_file_sha256")
    if active_sha != expected_active_sha:
        raise SystemExit(
            f"active reserve sha {active_sha} != preregistered {expected_active_sha}"
        )
    if active.get("size") != 33 or active.get("sha256") != prereg.get("reserve", {}).get("active_task_list_sha256"):
        raise SystemExit("active 33-id reserve task digest disagrees with the preregistration")
    if not archive_v5.is_file() or archive_v5.read_bytes() != active_raw:
        raise SystemExit("sealed-reserve-v5.json is not byte-identical to the active reserve")
    if not archive_v5_ots.is_file():
        raise SystemExit("sealed-reserve-v5.json.ots must exist before the attempt-2 spend")
    if not void_path.is_file() or not void_ots.is_file():
        raise SystemExit("attempt-1 void record and its OTS proof must exist before attempt 2")
    if sha256_file(void_path) != prereg.get("void_record", {}).get("sha256"):
        raise SystemExit("void record digest disagrees with the attempt-2 preregistration")
    if sha256_file(void_ots) != prereg.get("void_record", {}).get("ots_sha256"):
        raise SystemExit("void record OTS digest disagrees with the attempt-2 preregistration")
    if sha256_file(archive_v5) != prereg.get("reserve_spend", {}).get("archive_sha256"):
        raise SystemExit("v5 archive digest disagrees with the attempt-2 preregistration")

    # Plan-only routing gate on the target's public query, before any write.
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
    spent_doc_in = json.loads(old_spent_raw.decode("utf-8"))
    if TARGET in spent_doc_in.get("spent", {}):
        raise SystemExit("target is already spent before attempt 2")
    if len(spent_doc_in.get("spent", {})) != 7:
        raise SystemExit("unexpected pre-attempt-2 spent count")
    tasks = list(active["tasks"])
    if TARGET not in tasks:
        raise SystemExit("selected id missing from active reserve")
    remaining = sorted(task for task in tasks if task != TARGET)
    if len(remaining) != 32:
        raise SystemExit("remaining count unexpected")
    task_list_sha = reserve_digest(remaining)
    if task_list_sha != "91e34895673f97f77cefa8e9514b9f955a95ba2961a47ba16fff32489993fc42":
        raise SystemExit("remaining task-list digest unexpected")

    void_sha = sha256_file(void_path)
    void_ots_sha = sha256_file(void_ots)
    archive_v5_sha = sha256_bytes(active_raw)
    archive_v5_ots_sha = sha256_file(archive_v5_ots)
    new_note = (
        active.get("note", "")
        + " Attempt 2 (T11.118.5 / XCII.750; second attempt; first refused at "
        "routing before the kernel) is preregistered in "
        "research/sealed/reserve3/attempt2/preregistration.json. The returned "
        "33-id pre-attempt-2 active state is archived byte-identically as "
        "research/axis-a/sealed-reserve-v5.json (sha256 "
        + archive_v5_sha
        + ") with its OTS proof research/axis-a/sealed-reserve-v5.json.ots "
        "(sha256 "
        + archive_v5_ots_sha
        + "); the target "
        + TARGET
        + " is removed again from the active 33-task reserve (32 remaining) and "
        "recorded in research/axis-a/sealed-reserve-spent.json as spent by "
        "attempt 2 while the voided attempt 1 remains in voids/attempts."
    )
    active_doc = dict(active)
    active_doc.update(
        {
            "generated_for": "T11.118.5; reserve3 attempt 2 spent after attempt 1 was voided append-only",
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
        "Spent by the preregistered reserve3 attempt 2 cold protected run "
        "(T11.118.5 / XCII.750; second attempt; first refused at routing before "
        "the kernel; research/sealed/reserve3/attempt2/preregistration.json) after "
        "attempt 1 was voided append-only (research/sealed/reserve3/void-attempt1.json). "
        "Removed from the active 33-task reserve after archiving v5 byte-identically."
    )
    attempts = list(spent_doc.get("attempts", []))
    attempt2_entry = {
        "attempt": 2,
        "target": TARGET,
        "status": "spent",
        "preregistration": PREREG_REL,
        "preregistration_sha256": sha256_file(prereg_path),
        "void_record": VOID_RECORD_REL,
        "void_record_sha256": void_sha,
        "void_record_ots_sha256": void_ots_sha,
        "active_archive": "research/axis-a/sealed-reserve-v5.json",
        "active_archive_sha256": archive_v5_sha,
        "active_archive_ots_sha256": archive_v5_ots_sha,
        "refused_before_kernel_attempt1": True,
    }
    if not any(entry.get("attempt") == 2 and entry.get("target") == TARGET for entry in attempts):
        attempts.append(attempt2_entry)
    spent_doc.update(
        {
            "schema": "tekmerion.sealed-reserve-spent/v1",
            "generated_for": "T11.118.5 (reserve3 attempt 2 cold protected spend after attempt 1 void)",
            "run_label": "reserve3 attempt 2 (T11.118.5 / XCII.750)",
            "preregistration": PREREG_REL,
            "active_size": len(remaining),
            "active_file_sha256": new_active_sha,
            "active_task_list_sha256": task_list_sha,
            "archived_v5": "research/axis-a/sealed-reserve-v5.json",
            "archived_v5_sha256": archive_v5_sha,
            "archived_v5_task_list_sha256": active["sha256"],
            "archived_v5_ots": "research/axis-a/sealed-reserve-v5.json.ots",
            "archived_v5_ots_sha256": archive_v5_ots_sha,
            "pre_reserve3_attempt2_spent_snapshot": "research/axis-a/sealed-reserve-spent-pre-reserve3-attempt2.json",
            "pre_reserve3_attempt2_spent_snapshot_sha256": sha256_bytes(old_spent_raw),
            "void_record": VOID_RECORD_REL,
            "void_record_sha256": void_sha,
            "void_record_ots": VOID_OTS_REL,
            "void_record_ots_sha256": void_ots_sha,
            "voids": list(spent_doc.get("voids", [])),
            "attempts": attempts,
            "note": (
                "The disclosed-development-allowlist is separate and does not list these "
                "ids; sealed_preflight --spent-manifest checks that the active reserve is "
                "disjoint from both this spent set and the selected population. Spent map "
                "accumulates the 4 reserve1 ids, 3 reserve2 ids and 1 reserve3 attempt-2 id "
                "(8 total). Reserve3 attempt 1 was voided append-only and remains in "
                "voids/attempts; attempt 2 is the second attempt; first refused at routing "
                "before the kernel."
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
        "attempt": 2,
        "void_record_sha256": void_sha,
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
        raise SystemExit(f"apply_spend_attempt2 refused: {exc.reason}")
    print("active_size", summary["active_size"])
    print("active_file_sha256", summary["active_file_sha256"])
    print("active_task_list_sha256", summary["active_task_list_sha256"])
    print("spent_record_sha256", summary["spent_record_sha256"])
    print("spent_count", summary["spent_count"])
    print("spent_ids", summary["spent_ids"])
    print("attempt", summary["attempt"])
    print("void_record_sha256", summary["void_record_sha256"])
    print("plan_gate_ok", str(summary["plan_gate_ok"]).lower())
    print("wrote", str(summary["wrote"]).lower())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
