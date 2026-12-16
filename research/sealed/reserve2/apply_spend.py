#!/usr/bin/env python3
"""Apply the reserve2 spend after archiving v2 and anchoring the preregistration.

Sequence enforced by this script:
  * the current active 36-task reserve must be archived byte-identically as
    research/axis-a/sealed-reserve-v2.json with its .ots present;
  * the fixed preregistration must exist and select the 3 ids to spend;
  * the active reserve is reduced to 33 ids with recomputed size/sha256/note;
  * research/axis-a/sealed-reserve-spent.json accumulates the 3 new spent ids
    alongside the 4 reserve1 spent ids and records both archives.

No production source or historical receipt is touched. Run only once after
preregistration anchoring and before preflight.
"""

from __future__ import annotations

import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
AXIS = ROOT / "research/axis-a"
ACTIVE = AXIS / "sealed-reserve.json"
ARCHIVE_V2 = AXIS / "sealed-reserve-v2.json"
ARCHIVE_V2_OTS = AXIS / "sealed-reserve-v2.json.ots"
ARCHIVE_V1 = AXIS / "sealed-reserve-v1.json"
ARCHIVE_V1_OTS = AXIS / "sealed-reserve-v1.json.ots"
SPENT = AXIS / "sealed-reserve-spent.json"
PREREG = ROOT / "research/sealed/reserve2/preregistration.json"

EXPECTED_ACTIVE_SHA = "8699a2a0dada0c3c667a85049fec9c265cfe9186e2dfbe9a7dcdc8604fe1dcf7"
EXPECTED_ACTIVE_SIZE = 36
EXPECTED_SELECTED = [
    "x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT",
    "x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT",
    "x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT",
]


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def reserve_digest(tasks: list[str]) -> str:
    return hashlib.sha256(("".join(task + "\n" for task in sorted(tasks))).encode("utf-8")).hexdigest()


def main() -> int:
    active_raw = ACTIVE.read_bytes()
    active_sha = sha256_bytes(active_raw)
    if active_sha != EXPECTED_ACTIVE_SHA:
        raise SystemExit(f"active reserve sha changed unexpectedly: {active_sha}")
    active = json.loads(active_raw.decode("utf-8"))
    if active["size"] != EXPECTED_ACTIVE_SIZE:
        raise SystemExit(f"active reserve size changed unexpectedly: {active['size']}")
    if ARCHIVE_V2.read_bytes() != active_raw:
        raise SystemExit("sealed-reserve-v2.json is not byte-identical to the active reserve")
    if not ARCHIVE_V2_OTS.is_file():
        raise SystemExit("sealed-reserve-v2.json.ots must exist before the spend")
    prereg = json.loads(PREREG.read_text(encoding="utf-8"))
    selected = sorted(prereg["selected_task_ids"])
    if selected != EXPECTED_SELECTED:
        raise SystemExit(f"preregistered selection disagrees: {selected}")

    tasks = list(active["tasks"])
    if any(task not in tasks for task in selected):
        raise SystemExit("selected id missing from active reserve")
    remaining = sorted(task for task in tasks if task not in set(selected))
    if len(remaining) != EXPECTED_ACTIVE_SIZE - len(selected):
        raise SystemExit("remaining count unexpected")
    task_list_sha = reserve_digest(remaining)
    v1_sha = sha256_bytes(ARCHIVE_V1.read_bytes())
    v1_ots_sha = sha256_bytes(ARCHIVE_V1_OTS.read_bytes())
    v2_sha = sha256_bytes(active_raw)
    v2_ots_sha = sha256_bytes(ARCHIVE_V2_OTS.read_bytes())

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
        "x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT. The current 36-task active list "
        "was archived byte-identically as research/axis-a/sealed-reserve-v2.json "
        f"(file sha256 {v2_sha}, task-list sha256 "
        "56312e98684d76c2304e0c94dbb0d9dbb2399938412c4d6d46aaad5f99ab59ac) with its OTS "
        f"proof as research/axis-a/sealed-reserve-v2.json.ots (sha256 {v2_ots_sha}) before "
        "the reserve2 spend. The 3 ids spent by the preregistered reserve2 jailed run "
        "(T11.109.1 / xcii679) are "
        + ", ".join(selected)
        + "; they are recorded in research/axis-a/sealed-reserve-spent.json and removed "
        f"from this active list (33 remaining)."
    )
    active_doc = dict(active)
    active_doc.update(
        {
            "generated_for": "T11.109.1; spent in xcii679 reserve2 run",
            "size": len(remaining),
            "tasks": remaining,
            "sha256": task_list_sha,
            "note": new_note,
        }
    )
    new_active_raw = (json.dumps(active_doc, indent=2) + "\n").encode("utf-8")
    new_active_sha = sha256_bytes(new_active_raw)

    spent_doc = json.loads(SPENT.read_text(encoding="utf-8"))
    spent_map = dict(spent_doc.get("spent", {}))
    for task in selected:
        spent_map[task] = (
            "Spent by the preregistered reserve2 jailed run (xcii679 / T11.109.1; "
            "research/sealed/reserve2/preregistration.json). Removed from the active "
            "36-task reserve after archiving v2 byte-identically."
        )
    spent_doc.update(
        {
            "schema": "tekmerion.sealed-reserve-spent/v1",
            "generated_for": "xcii679 / T11.109.1 (reserve2 jailed reserve run)",
            "run_label": "reserve2 (xcii679 / T11.109.1)",
            "preregistration": "research/sealed/reserve2/preregistration.json",
            "active_size": len(remaining),
            "active_file_sha256": new_active_sha,
            "active_task_list_sha256": task_list_sha,
            "archived_v2": "research/axis-a/sealed-reserve-v2.json",
            "archived_v2_sha256": v2_sha,
            "archived_v2_ots": "research/axis-a/sealed-reserve-v2.json.ots",
            "archived_v2_ots_sha256": v2_ots_sha,
            "note": (
                "The disclosed-development-allowlist is separate and does not list these "
                "ids; sealed_preflight --spent-manifest checks that the active reserve is "
                "disjoint from both this spent set and the selected population. Spent map "
                "accumulates the 4 reserve1 ids and the 3 reserve2 ids (7 total)."
            ),
            "spent": dict(sorted(spent_map.items())),
        }
    )
    new_spent_raw = (json.dumps(spent_doc, indent=2, sort_keys=True) + "\n").encode("utf-8")

    ACTIVE.write_bytes(new_active_raw)
    SPENT.write_bytes(new_spent_raw)
    print("active_size", len(remaining))
    print("active_file_sha256", new_active_sha)
    print("active_task_list_sha256", task_list_sha)
    print("spent_record_sha256", sha256_bytes(new_spent_raw))
    print("spent_count", len(spent_map))
    print("spent_ids", ",".join(selected))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
