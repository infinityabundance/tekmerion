#!/usr/bin/env python3
"""Append-only void of reserve3 attempt 1 and return of its target (T11.118.5).

The anchored attempt-1 preregistration and run-result bytes are never edited.
This tool writes a new deterministic void record and byte-exact versioned
snapshots, then (after the void record is OTS-stamped) restores the single
target to the active reserve and removes it from the live spent map while
retaining the attempt-1 record in the ledger's append-only history.

Two steps, because the void record must be OTS-stamped before the ledger can
cite its hash and stamped bytes must never be edited afterwards:

    python3 research/sealed/reserve3/attempt2/void_attempt1.py --write-record
    .bench/ots-venv/bin/ots stamp research/sealed/reserve3/void-attempt1.json
    .bench/ots-venv/bin/ots stamp research/axis-a/sealed-reserve-v4.json
    python3 research/sealed/reserve3/attempt2/void_attempt1.py --apply \
        --void-ots research/sealed/reserve3/void-attempt1.json.ots \
        --archive-ots research/axis-a/sealed-reserve-v4.json.ots
"""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
AXIS = ROOT / "research/axis-a"
ACTIVE = AXIS / "sealed-reserve.json"
SPENT = AXIS / "sealed-reserve-spent.json"
ARCHIVE_V4 = AXIS / "sealed-reserve-v4.json"
SPENT_SNAPSHOT = AXIS / "sealed-reserve-spent-reserve3-attempt1.json"
VOID_RECORD = ROOT / "research/sealed/reserve3/void-attempt1.json"
ANCHORED_PREREG = ROOT / "research/sealed/reserve3/preregistration.json"
ANCHORED_PREREG_OTS = ROOT / "research/sealed/reserve3/preregistration.json.ots"
ANCHORED_RESULT = ROOT / "research/sealed/reserve3/run-result.json"
QUERY = "research/sealed/reserve3/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt"
OBJECT = ".bench/s2n-bignum/arm/p384/bignum_tomont_p384.o"
TARGET = "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT"

EXPECTED_ACTIVE_SHA = "a8e59edb0fda5b13703bcd239f0628604059325bc47e494b0e45df14192b5624"
EXPECTED_ACTIVE_SIZE = 32
EXPECTED_ACTIVE_TASK_SHA = "91e34895673f97f77cefa8e9514b9f955a95ba2961a47ba16fff32489993fc42"
EXPECTED_SPENT_SHA = "a8c0fde6840958ee28b47f91c64e16b1684e00bf79eb5809c5868883d9c3a9f4"
EXPECTED_ANCHORED_PREREG_SHA = "6f68fa637f9878bbbbcb61b0cb02196a29ec930c6b324f03685d36c6cbf464f8"
EXPECTED_ANCHORED_PREREG_OTS_SHA = "b4acde9d8273deb092fb54c510d86abe16df2f06d3334fa8f2aebcf7201cf036"
EXPECTED_ANCHORED_RESULT_SHA = "31299e0af2f92deea71c2e2b8bd2565ca68ad6a8002c3df421886a805d1c861d"
RESTORED_TASK_SHA = "a75e896a59444f12fd27d9e76e78db370a78d8b9e8a44b8cb753b4276173a77a"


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


def canonical_json(doc: dict) -> bytes:
    return (json.dumps(doc, indent=2, sort_keys=True) + "\n").encode("utf-8")


def load_inputs() -> tuple[bytes, bytes, dict, dict]:
    active_raw = ACTIVE.read_bytes()
    spent_raw = SPENT.read_bytes()
    if sha256_bytes(active_raw) != EXPECTED_ACTIVE_SHA:
        raise SystemExit(f"void_attempt1: active reserve sha changed: {sha256_bytes(active_raw)}")
    if sha256_bytes(spent_raw) != EXPECTED_SPENT_SHA:
        raise SystemExit(f"void_attempt1: spent record sha changed: {sha256_bytes(spent_raw)}")
    if sha256_file(ANCHORED_PREREG) != EXPECTED_ANCHORED_PREREG_SHA:
        raise SystemExit("void_attempt1: anchored preregistration bytes changed")
    if sha256_file(ANCHORED_PREREG_OTS) != EXPECTED_ANCHORED_PREREG_OTS_SHA:
        raise SystemExit("void_attempt1: anchored preregistration OTS bytes changed")
    if sha256_file(ANCHORED_RESULT) != EXPECTED_ANCHORED_RESULT_SHA:
        raise SystemExit("void_attempt1: anchored run-result bytes changed")
    active = json.loads(active_raw.decode("utf-8"))
    spent = json.loads(spent_raw.decode("utf-8"))
    if active.get("size") != EXPECTED_ACTIVE_SIZE:
        raise SystemExit("void_attempt1: unexpected active reserve size")
    if active.get("sha256") != EXPECTED_ACTIVE_TASK_SHA:
        raise SystemExit("void_attempt1: unexpected active task-list digest")
    if TARGET in active.get("tasks", []):
        raise SystemExit("void_attempt1: target is already in the active reserve")
    if TARGET not in spent.get("spent", {}):
        raise SystemExit("void_attempt1: target is not in the spent record")
    if len(spent.get("spent", {})) != 8:
        raise SystemExit("void_attempt1: unexpected pre-void spent count")
    return active_raw, spent_raw, active, spent


def build_void_record() -> dict:
    active_raw, spent_raw, active, spent = load_inputs()
    result = json.loads(ANCHORED_RESULT.read_text(encoding="utf-8"))
    emission = result.get("emission", {})
    refusal_line = emission.get("refusal_line")
    if result.get("task") != TARGET or result.get("outcome_class") != "refused":
        raise SystemExit("void_attempt1: anchored run-result is not the attempt-1 refusal")
    if "not a bignum" not in str(refusal_line) or "BIGNUM_TOMONT_P384_CORRECT" not in str(refusal_line):
        raise SystemExit("void_attempt1: refusal line is not the op_of/CLI routing refusal")
    fingerprints = result.get("fingerprints", {})
    return {
        "schema": "tekmerion.sealed-reserve-void/v1",
        "generated_by": "research/sealed/reserve3/attempt2/void_attempt1.py",
        "generated_for": "T11.118.5 (XCII.750) append-only void of reserve3 attempt 1",
        "target": TARGET,
        "attempt": 1,
        "status": "voided",
        "statement": "second attempt; first refused at routing before the kernel",
        "reason": (
            "attempt 1 was refused before the kernel at op_of/CLI routing "
            "(the frozen emitter's task-id operation registry lacked the generic "
            "'tomont' token); only the object SHA-256 was computed; the object was "
            "not decoded, disassembled or copied; no answer and no kernel state "
            "were produced"
        ),
        "refusal": {
            "stage": "op_of/CLI routing",
            "refusal_line": refusal_line,
            "before_kernel": True,
            "emission_attempts": 1,
            "kernel_attempts": 0,
            "attempt_budget": 1,
            "object_sha256_computed": True,
            "object_decoded": False,
            "object_disassembled": False,
            "object_copied": False,
            "answer_emitted": False,
            "kernel_state": None,
        },
        "anchored_artifacts": {
            "preregistration": {
                "path": "research/sealed/reserve3/preregistration.json",
                "sha256": sha256_file(ANCHORED_PREREG),
                "edited": False,
            },
            "preregistration_ots": {
                "path": "research/sealed/reserve3/preregistration.json.ots",
                "sha256": sha256_file(ANCHORED_PREREG_OTS),
                "edited": False,
            },
            "run_result": {
                "path": "research/sealed/reserve3/run-result.json",
                "sha256": sha256_file(ANCHORED_RESULT),
                "edited": False,
            },
            "object": {
                "path": OBJECT,
                "sha256": fingerprints.get("object_sha256"),
            },
            "query": {
                "path": QUERY,
                "sha256": fingerprints.get("statement_sha256"),
            },
        },
        "pre_void_reserve": {
            "active_path": "research/axis-a/sealed-reserve.json",
            "active_file_sha256": sha256_bytes(active_raw),
            "active_size": active["size"],
            "active_task_list_sha256": active["sha256"],
            "spent_path": "research/axis-a/sealed-reserve-spent.json",
            "spent_record_sha256": sha256_bytes(spent_raw),
            "spent_count": len(spent.get("spent", {})),
            "target_in_active": False,
            "target_in_spent": True,
        },
        "reserve_effect": {
            "return_target_to_active_reserve": True,
            "target": TARGET,
            "active_size_after_void": 33,
            "active_task_list_sha256_after_void": RESTORED_TASK_SHA,
            "spent_count_after_void": 7,
            "archived_active_snapshot": "research/axis-a/sealed-reserve-v4.json",
            "archived_active_snapshot_sha256": sha256_bytes(active_raw),
            "archived_active_snapshot_task_list_sha256": active["sha256"],
            "archived_spent_snapshot": "research/axis-a/sealed-reserve-spent-reserve3-attempt1.json",
            "archived_spent_snapshot_sha256": sha256_bytes(spent_raw),
        },
        "append_only": True,
        "attempt1_record_retained": True,
        "note": (
            "The anchored attempt-1 preregistration and run-result bytes are not "
            "edited; this append-only record voids the spent status of attempt 1 "
            "and returns the target to the active reserve before attempt 2. The "
            "attempt-1 history remains in the spent ledger's voids/attempts lists."
        ),
    }


def write_record() -> None:
    active_raw, spent_raw, active, spent = load_inputs()
    if ARCHIVE_V4.exists() and ARCHIVE_V4.read_bytes() != active_raw:
        raise SystemExit("void_attempt1: existing v4 archive disagrees with active reserve")
    ARCHIVE_V4.write_bytes(active_raw)
    if SPENT_SNAPSHOT.exists() and SPENT_SNAPSHOT.read_bytes() != spent_raw:
        raise SystemExit("void_attempt1: existing spent snapshot disagrees with spent record")
    SPENT_SNAPSHOT.write_bytes(spent_raw)
    record = build_void_record()
    raw = canonical_json(record)
    VOID_RECORD.write_bytes(raw)
    print(f"wrote {VOID_RECORD.relative_to(ROOT).as_posix()}")
    print("void_record_sha256 " + sha256_bytes(raw))
    print(f"wrote {ARCHIVE_V4.relative_to(ROOT).as_posix()}")
    print("archived_v4_sha256 " + sha256_bytes(active_raw))
    print(f"wrote {SPENT_SNAPSHOT.relative_to(ROOT).as_posix()}")
    print("archived_spent_snapshot_sha256 " + sha256_bytes(spent_raw))


def apply(void_ots: Path, archive_ots: Path, *, check_only: bool = False) -> None:
    active_raw, spent_raw, active, spent = load_inputs()
    record_raw = VOID_RECORD.read_bytes()
    record = json.loads(record_raw.decode("utf-8"))
    if record.get("status") != "voided" or record.get("target") != TARGET:
        raise SystemExit("void_attempt1: void record is not the expected attempt-1 void")
    if not void_ots.is_file():
        raise SystemExit(f"void_attempt1: void OTS proof missing: {void_ots}")
    if not archive_ots.is_file():
        raise SystemExit(f"void_attempt1: archive v4 OTS proof missing: {archive_ots}")
    if ARCHIVE_V4.read_bytes() != active_raw:
        raise SystemExit("void_attempt1: v4 archive is not byte-identical to the active reserve")
    if SPENT_SNAPSHOT.read_bytes() != spent_raw:
        raise SystemExit("void_attempt1: spent snapshot is not byte-identical to the spent record")

    tasks = sorted(list(active["tasks"]) + [TARGET])
    if len(tasks) != 33 or reserve_digest(tasks) != RESTORED_TASK_SHA:
        raise SystemExit("void_attempt1: restored task list digest disagrees with v3")
    void_sha = sha256_bytes(record_raw)
    void_ots_sha = sha256_file(void_ots)
    archive_ots_sha = sha256_file(archive_ots)
    new_note = (
        active.get("note", "")
        + " Attempt 1 (T11.117.15 / xcii728) was voided before the kernel at "
        "op_of/CLI routing; only the object SHA-256 was computed, the object was "
        "not decoded/disassembled/copied, and no answer or kernel state was "
        "produced. The target "
        + TARGET
        + " is returned to the active reserve by the append-only void record "
        "research/sealed/reserve3/void-attempt1.json (sha256 "
        + void_sha
        + ", OTS sha256 "
        + void_ots_sha
        + "). The post-attempt-1 32-id active state is archived byte-identically "
        "as research/axis-a/sealed-reserve-v4.json (sha256 "
        + sha256_bytes(active_raw)
        + ") with its OTS proof research/axis-a/sealed-reserve-v4.json.ots (sha256 "
        + archive_ots_sha
        + "); the 8-id spent record is archived byte-identically as "
        "research/axis-a/sealed-reserve-spent-reserve3-attempt1.json (sha256 "
        + sha256_bytes(spent_raw)
        + ")."
    )
    active_doc = dict(active)
    active_doc.update(
        {
            "generated_for": "T11.118.5: attempt 1 voided append-only; target returned to active reserve before attempt 2",
            "size": len(tasks),
            "tasks": tasks,
            "sha256": reserve_digest(tasks),
            "note": new_note,
        }
    )
    new_active_raw = canonical_json(active_doc)
    new_active_sha = sha256_bytes(new_active_raw)

    void_entry = {
        "target": TARGET,
        "attempt": 1,
        "status": "voided",
        "preregistration": "research/sealed/reserve3/preregistration.json",
        "preregistration_sha256": record["anchored_artifacts"]["preregistration"]["sha256"],
        "run_result": "research/sealed/reserve3/run-result.json",
        "run_result_sha256": record["anchored_artifacts"]["run_result"]["sha256"],
        "void_record": "research/sealed/reserve3/void-attempt1.json",
        "void_record_sha256": void_sha,
        "void_record_ots": "research/sealed/reserve3/void-attempt1.json.ots",
        "void_record_ots_sha256": void_ots_sha,
        "reason": record["reason"],
        "returned_to_active_reserve": True,
    }
    spent_doc = json.loads(spent_raw.decode("utf-8"))
    spent_map = dict(spent_doc.get("spent", {}))
    spent_map.pop(TARGET)
    voids = list(spent_doc.get("voids", []))
    if not any(entry.get("attempt") == 1 and entry.get("target") == TARGET for entry in voids):
        voids.append(void_entry)
    attempts = list(spent_doc.get("attempts", []))
    if not any(entry.get("attempt") == 1 and entry.get("target") == TARGET for entry in attempts):
        attempts.append(
            {
                "attempt": 1,
                "target": TARGET,
                "status": "voided",
                "void_record": "research/sealed/reserve3/void-attempt1.json",
                "void_record_sha256": void_sha,
                "void_record_ots_sha256": void_ots_sha,
                "reason": record["reason"],
                "returned_to_active_reserve": True,
            }
        )
    spent_doc.update(
        {
            "schema": "tekmerion.sealed-reserve-spent/v1",
            "generated_for": "T11.118.5 (reserve3 attempt 1 voided; attempt 2 pending)",
            "run_label": "reserve3 (attempt 1 voided; T11.118.5)",
            "preregistration": "research/sealed/reserve3/preregistration.json",
            "active_size": len(tasks),
            "active_file_sha256": new_active_sha,
            "active_task_list_sha256": reserve_digest(tasks),
            "archived_v4": "research/axis-a/sealed-reserve-v4.json",
            "archived_v4_sha256": sha256_bytes(active_raw),
            "archived_v4_task_list_sha256": active["sha256"],
            "archived_v4_ots": "research/axis-a/sealed-reserve-v4.json.ots",
            "archived_v4_ots_sha256": archive_ots_sha,
            "archived_v4_spent_snapshot": "research/axis-a/sealed-reserve-spent-reserve3-attempt1.json",
            "archived_v4_spent_snapshot_sha256": sha256_bytes(spent_raw),
            "void_record": "research/sealed/reserve3/void-attempt1.json",
            "void_record_sha256": void_sha,
            "void_record_ots": "research/sealed/reserve3/void-attempt1.json.ots",
            "void_record_ots_sha256": void_ots_sha,
            "voids": voids,
            "attempts": attempts,
            "note": (
                "The disclosed-development-allowlist is separate and does not list these "
                "ids; sealed_preflight --spent-manifest checks that the active reserve is "
                "disjoint from both this spent set and the selected population. Reserve3 "
                "attempt 1 was voided append-only (refused before the kernel at op_of/CLI "
                "routing) and its target was returned to the active reserve; the live spent "
                "map accumulates the 4 reserve1 ids and 3 reserve2 ids (7 total) while "
                "preserving the voided attempt 1 in voids/attempts."
            ),
            "spent": dict(sorted(spent_map.items())),
        }
    )
    new_spent_raw = canonical_json(spent_doc)
    print("active_size", len(tasks))
    print("active_file_sha256", new_active_sha)
    print("active_task_list_sha256", reserve_digest(tasks))
    print("spent_record_sha256", sha256_bytes(new_spent_raw))
    print("spent_count", len(spent_map))
    print("void_record_sha256", void_sha)
    print("void_record_ots_sha256", void_ots_sha)
    print("wrote", str(not check_only).lower())
    if check_only:
        return
    ACTIVE.write_bytes(new_active_raw)
    SPENT.write_bytes(new_spent_raw)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write-record", action="store_true")
    parser.add_argument("--apply", action="store_true")
    parser.add_argument("--check-only", action="store_true")
    parser.add_argument("--void-ots", type=Path, default=VOID_RECORD.with_suffix(".json.ots"))
    parser.add_argument("--archive-ots", type=Path, default=ARCHIVE_V4.with_suffix(".json.ots"))
    args = parser.parse_args(argv)
    if args.write_record:
        write_record()
        return 0
    if args.apply:
        apply(args.void_ots, args.archive_ots, check_only=args.check_only)
        return 0
    parser.error("give --write-record or --apply")
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
