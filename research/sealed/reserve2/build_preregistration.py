#!/usr/bin/env python3
"""Build the reserve2 preregistration bytes before spend/preflight (XCII.679).

Assembles the preregistered selection, expected checks, honest blindness check,
publicly-enumerated-reserve relaxations, digests of every sealed artifact, and
the freeze identity at the immutable commit 84b59dba7e3a9e0da6092d7e91d288789f340dd4.

Deterministic: no timestamp is written; repeated runs on unchanged inputs are
byte-identical.

Usage:
    python3 research/sealed/reserve2/build_preregistration.py --write
"""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent
RESERVE = ROOT / "research/axis-a/sealed-reserve.json"
CLASSIFICATION = ROOT / "research/experiments/xcii678/reserve-classification.json"
PROBLEMS = ROOT / ".bench/problems.json"
FREEZE_COMMIT = "84b59dba7e3a9e0da6092d7e91d288789f340dd4"
SELECTED_IDS = [
    "x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT",
    "x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT",
    "x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT",
]
SELECTION_RULE = (
    "Among active reserve ids classified in-scope for a frozen constructor by "
    "public query shape alone, take all sorted by task id, up to 4 targets; "
    "if none, do not spend."
)


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def build() -> dict:
    reserve_raw = RESERVE.read_bytes()
    reserve = json.loads(reserve_raw.decode("utf-8"))
    targets = json.loads((HERE / "targets.json").read_text(encoding="utf-8"))
    queries = json.loads((HERE / "queries.json").read_text(encoding="utf-8"))
    attestation = json.loads((HERE / "freeze-attestation.json").read_text(encoding="utf-8"))
    classification_doc = json.loads(CLASSIFICATION.read_text(encoding="utf-8"))
    target_rows = targets["targets"]
    selected_ops = sorted({row["op"] for row in target_rows})

    return {
        "schema": "tekmerion-sealed-reserve2-preregistration/v1",
        "generated_for": "xcii679 / T11.109.1 (reserve2 jailed reserve run)",
        "status": "preregistered-before-spend-and-preflight",
        "harness_repo_root": str(ROOT),
        "selection_rule": {
            "rule": SELECTION_RULE,
            "max_targets": 4,
            "ordering": "selected ids sorted by task id",
            "selector": "research/sealed/reserve2/select_reserve2.py",
            "classification": "research/experiments/xcii678/classify_reserve.py",
            "classification_path": "research/experiments/xcii678/reserve-classification.json",
            "classification_sha256": sha256(CLASSIFICATION),
            "classification_counts": classification_doc["counts"],
            "written_before_any_engine_run": True,
        },
        "reserve": {
            "active_path": "research/axis-a/sealed-reserve.json",
            "active_file_sha256": hashlib.sha256(reserve_raw).hexdigest(),
            "active_size": reserve["size"],
            "active_task_list_sha256": reserve["sha256"],
            "schema": reserve["schema"],
            "seed": reserve["seed"],
            "seed_sha256": reserve["seed_sha256"],
            "note": (
                "At selection and preregistration time the active reserve had 36 ids "
                "(after the reserve1 spend). It is archived byte-identically as "
                "research/axis-a/sealed-reserve-v2.json after this preregistration is "
                "fixed and OTS-anchored, before preflight; the 3 selected ids are then "
                "spent and the active list becomes 33 ids."
            ),
        },
        "targets": [
            {
                "task": row["task"],
                "arch": row["arch"],
                "op": row["op"],
                "family": row["family"],
                "query_shape_class": row.get("query_shape_class"),
                "object_sha256": row["object_sha256"],
                "spec_sha256": row["spec_sha256"],
            }
            for row in target_rows
        ],
        "selected_task_ids": SELECTED_IDS,
        "selected_ops": selected_ops,
        "expected_checks": {
            "preflight_gates_expected_ok": [
                "blindness",
                "freeze_identity",
                "jail_selftest",
                "digest_pins",
                "reserve",
            ],
            "blindness_relaxations_required": {
                "op_relaxation": ["deamont"],
                "task_id_relaxation_kind": "publicly-enumerated-reserve",
                "task_ids": SELECTED_IDS,
            },
            "freeze_commit_is_immutable_sha": FREEZE_COMMIT,
            "selected_count": len(SELECTED_IDS),
            "active_reserve_after_spend_size": 33,
            "active_reserve_disjoint_from_selected_after_spend": True,
            "target_shape_class": "fixed_width_x86_demont_inverse_mod",
            "frozen_constructor_support": (
                "registered fixed-width MontgomeryReduction shape on x86 "
                "(constructor proven at x86 demont p256/p384/p384_alt)"
            ),
            "outcome_policy": (
                "Record each target's verbatim sealed-results row and outcome "
                "(proved/refused/crashed) without suppression or retry; no kernel check "
                "is performed in this run and no coverage/synthesis claim is made "
                "merely from an emitter outcome."
            ),
        },
        "blindness_check": {
            "corpus": f"git:{FREEZE_COMMIT}:research/receipts",
            "exit_code": 1,
            "finding": (
                "Not blind. The reserve is publicly enumerated in "
                "research/axis-a/sealed-reserve.json, research/axis-a/sealed-reserve.md, "
                "and research/receipts/xcii599-reserve.md lists all 40 reserve ids, so "
                "all 3 selected task ids and the op token 'deamont' are named under "
                "research/receipts/** at the immutable commit. This is a protected, "
                "development-excluded evaluation reserve run, not a blind or "
                "independent-synthesis claim."
            ),
            "needles": "the 3 selected task ids and the op token 'deamont'",
            "result_line": "RECEIPT_NAMES_SELECTED ['deamont', 'x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT', 'x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT', 'x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT']",
            "selected_ops_named": ["deamont"],
            "selected_task_ids_named": SELECTED_IDS,
            "selected_task_ids_relaxed": SELECTED_IDS,
            "selected_task_ids_unrelaxed": [],
            "task_id_relaxation_note": (
                "The 3 selected task ids are covered by an explicit task-id-level "
                "relaxation (kind publicly-enumerated-reserve) because the reserve ids "
                "are publicly enumerated in research/receipts/xcii599-reserve.md and "
                "research/axis-a/sealed-reserve.json. This is a protected, "
                "development-excluded reserve run, not a blind/independent-synthesis claim."
            ),
            "saved_output": "research/sealed/reserve2/blindness-check-prefreeze.txt",
        },
        "relaxations": [
            {
                "kind": "public-reserve-enumeration-op-relaxation",
                "ops": ["deamont"],
                "reason": (
                    "The selected op token is already named in research/receipts/** "
                    "because the reserve is publicly enumerated by design. No claim of "
                    "blindness is made."
                ),
            },
            {
                "kind": "publicly-enumerated-reserve",
                "reason": (
                    "The reserve ids are publicly enumerated in "
                    "research/receipts/xcii599-reserve.md and "
                    "research/axis-a/sealed-reserve.json, so the 3 selected task ids "
                    "are already named under research/receipts/**. This task-id-level "
                    "relaxation covers exactly those 3 preregistered ids. This is a "
                    "protected, development-excluded reserve run, NOT a "
                    "blind/independent-synthesis claim."
                ),
                "tasks": SELECTED_IDS,
            },
        ],
        "digests": {
            "targets_sha256": sha256(HERE / "targets.json"),
            "queries_sha256": sha256(HERE / "queries.json"),
            "problems_sha256": sha256(PROBLEMS),
            "harness_manifest_sha256": sha256(HERE / "harness-manifest.json"),
            "harness_manifest_jail_sha256": sha256(HERE / "harness-manifest-jail.json"),
            "guard_manifest_sha256": sha256(HERE / "guard-manifest.json"),
            "frozen_json_sha256": sha256(HERE / "frozen.json"),
            "freeze_attestation_sha256": sha256(HERE / "freeze-attestation.json"),
            "active_reserve_file_sha256_at_preregistration": hashlib.sha256(reserve_raw).hexdigest(),
            "active_reserve_task_list_sha256_at_preregistration": reserve["sha256"],
            "active_reserve_size_at_preregistration": reserve["size"],
        },
        "freeze_identity": {
            "kind": "commit-sha",
            "commit": FREEZE_COMMIT,
            "freeze_tag": FREEZE_COMMIT,
            "note": (
                "Immutable commit SHA at dispatch (branch staging, no tag created). "
                "Live release emitters were verified by byte-reproducible rebuild "
                "(tools/repro_build.sh) and match target/release/{emit,emit_x86}."
            ),
            "attestation": {
                "path": "research/sealed/reserve2/freeze-attestation.json",
                "sha256": sha256(HERE / "freeze-attestation.json"),
                "tools_tree_digest": attestation["tools_tree_digest"],
                "emitters": {
                    arch: {"path": value["path"], "sha256": value["sha256"]}
                    for arch, value in attestation["emitters"].items()
                },
                "verify_line": (
                    "ATTESTATION_VERIFIED path=research/sealed/reserve2/freeze-attestation.json "
                    f"freeze_tag={FREEZE_COMMIT} source_commit={FREEZE_COMMIT} "
                    f"tools_tree_digest={attestation['tools_tree_digest']} emitters=arm,x86"
                ),
            },
        },
        "engine_build": {
            "repro_command": (
                "TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii678/sessions.jsonl "
                "REPRO_WORKDIR=/mnt/1tb_kingston/Tekmerion/.bench/xcii678/repro-build "
                "tools/repro_build.sh"
            ),
            "repro_result": "repro_build: RESULT REPRODUCIBLE (all emitters byte-identical)",
            "guard_build": (
                "TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii678/sessions.jsonl "
                "tools/cap.sh --timeout 1800 8G -- cargo build --locked --offline --release --bin guard"
            ),
            "emitters": {
                arch: {
                    "path": value["path"],
                    "sha256": value["sha256"],
                }
                for arch, value in attestation["emitters"].items()
            },
            "frozen_json_command": (
                "TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii678/sessions.jsonl "
                "tools/cap.sh --timeout 300 8G -- python3 tools/freeze_sealed_engine.py "
                "--out research/sealed/reserve2/frozen.json"
            ),
        },
        "reserve_spend": {
            "planned_spent_ids": SELECTED_IDS,
            "planned_active_size": 33,
            "archive": "research/axis-a/sealed-reserve-v2.json",
            "archive_ots": "research/axis-a/sealed-reserve-v2.json.ots",
            "spent_record": "research/axis-a/sealed-reserve-spent.json",
            "run_label": "reserve2 (xcii679 / T11.109.1)",
            "applied_after_preregistration_fixed_and_anchored": True,
            "applied_before_preflight": True,
        },
        "record_rule": {
            "preregistration_bytes_fixed_before_preflight": True,
            "preregistration_hashed_and_ots_anchored_before_preflight": True,
            "spend_applied_after_preregistration_anchor_before_preflight": True,
            "receipt_written_after_run": True,
        },
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args(argv)
    text = json.dumps(build(), indent=2, sort_keys=True) + "\n"
    if args.write:
        destination = HERE / "preregistration.json"
        destination.write_text(text, encoding="utf-8")
        print(f"wrote {destination.relative_to(ROOT).as_posix()}")
    print("preregistration_sha256 " + hashlib.sha256(text.encode("utf-8")).hexdigest())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
