#!/usr/bin/env python3
"""Build the deterministic reserve3 preregistration bytes (T11.117.15).

No timestamp and no self-hash are written.  Repeated runs on unchanged inputs
are byte-identical.  Run after the freeze commit exists and after ``guard
--attest`` has written ``freeze-attestation.json``.

Usage:
    python3 research/sealed/reserve3/build_preregistration.py --write
"""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent
TASK = "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT"
WITNESS = "arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT"
IMAGE_MANIFEST = ROOT / "research/sealed/sealed-clean/manifest.arm.json"
IMAGE_META = ROOT / "research/sealed/sealed-clean/meta.arm.ml"
ALLOWLIST = ROOT / "research/sealed/sealed-clean/allowlist.json"
V4_REGISTRY = ROOT / "research/sealed/reserve-populations-v4.json"
V4_ELIGIBILITY = ROOT / "research/sealed/reserve-populations-v4-eligibility.json"
V4_CONTRACTS = ROOT / "research/axis-a/reserve-target-contracts-v4.json"
V4_WITNESS_SNAPSHOT = ROOT / "research/sealed/reserve-populations-v4-witnesses.json"
WITNESS_TABLE = ROOT / "research/axis-a/reserve-shape-witnesses.json"
RESERVE = ROOT / "research/axis-a/sealed-reserve.json"
SPENT = ROOT / "research/axis-a/sealed-reserve-spent.json"
PROBLEMS = ROOT / ".bench/problems.json"


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def rel(path: Path) -> str:
    return path.resolve().relative_to(ROOT.resolve()).as_posix()


def build() -> dict:
    targets = json.loads((HERE / "targets.json").read_text(encoding="utf-8"))
    queries = json.loads((HERE / "queries.json").read_text(encoding="utf-8"))
    guard = json.loads((HERE / "guard-manifest.json").read_text(encoding="utf-8"))
    manifests = json.loads((HERE / "harness-manifest-jail.json").read_text(encoding="utf-8"))
    frozen = json.loads((HERE / "frozen.json").read_text(encoding="utf-8"))
    attestation = json.loads((HERE / "freeze-attestation.json").read_text(encoding="utf-8"))
    image = json.loads(IMAGE_MANIFEST.read_text(encoding="utf-8"))
    reserve = json.loads(RESERVE.read_text(encoding="utf-8"))
    spent = json.loads(SPENT.read_text(encoding="utf-8"))
    eligibility = json.loads(V4_ELIGIBILITY.read_text(encoding="utf-8"))

    if targets.get("targets", [{}])[0].get("task") != TASK:
        raise SystemExit("reserve3: targets.json does not name the single target")
    if guard.get("sealed_ids") != [TASK]:
        raise SystemExit("reserve3: guard manifest sealed_ids disagree")
    if [t.get("task") for t in manifests.get("tasks", [])] != [TASK]:
        raise SystemExit("reserve3: jail manifest tasks disagree")
    freeze_commit = guard["freeze_commit"]
    if attestation.get("freeze_commit") != freeze_commit:
        raise SystemExit("reserve3: attestation freeze_commit disagrees")
    if attestation.get("source_commit") != freeze_commit:
        raise SystemExit("reserve3: attestation source_commit disagrees")
    if attestation.get("freeze_tag") != guard["freeze_tag"]:
        raise SystemExit("reserve3: attestation freeze_tag disagrees")

    target = targets["targets"][0]
    query_entry = next(row for row in queries["targets"] if row["task"] == TASK)
    helper_files = [
        {"path": row["path"], "sha256": row["sha256"]}
        for row in image.get("image_files", [])
        if row["path"].startswith("lib/")
    ]
    frozen_engines = {
        row["name"]: {"path": row["path"], "sha256": row["sha256"], "profile": row["profile"]}
        for row in frozen.get("engine_binaries", [])
        if isinstance(row, dict) and row.get("name")
    }
    v4_row = next(
        row for row in eligibility.get("rows", []) if row.get("task") == TASK
    )

    preflight_command = (
        "TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t1111715/sessions.jsonl "
        "tools/cap.sh --timeout 600 8G -- python3 tools/sealed_preflight.py "
        "--preregistration research/sealed/reserve3/preregistration.json "
        "--manifest research/sealed/reserve3/harness-manifest-jail.json "
        "--guards research/sealed/reserve3/guard-manifest.json "
        "--freeze research/sealed/reserve3/frozen.json "
        f"--receipts-at {freeze_commit} "
        "--stamp research/sealed/reserve3/preflight-stamp.json "
        "--spent-manifest research/axis-a/sealed-reserve-spent.json"
    )
    emission_command = (
        "mkdir -p .bench/t1111715/emission && "
        "TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t1111715/sessions.jsonl "
        "TEKMERION_JAIL_SEALED_MANIFEST=/mnt/1tb_kingston/Tekmerion/research/sealed/reserve3/guard-manifest.json "
        "TEKMERION_JAIL_FREEZE_ATTESTATION=/mnt/1tb_kingston/Tekmerion/research/sealed/reserve3/freeze-attestation.json "
        "tools/cap.sh --timeout 900 16G -- tools/sealed_jail.sh "
        f"{TASK} arm .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o "
        f"research/sealed/reserve3/queries/{TASK}.txt "
        ".bench/t1111715/emission/answer.txt .bench/t1111715/emission"
    )
    cold_capture_command = (
        "TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t1111715/sessions.jsonl "
        "tools/cap.sh --timeout 1200 16G -- python3 tools/sealed_clean_capture.py "
        f"--mode cold --task {TASK} --arch arm "
        f"--statement research/sealed/reserve3/queries/{TASK}.txt "
        "--object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o "
        "--answer .bench/t1111715/emission/answer.txt "
        "--image-dir .bench/sealed-clean/arm/image "
        "--sealed-manifest research/sealed/reserve3/harness-manifest-jail.json "
        "--workdir .bench/t1111715/cold "
        "--mc-name bignum_tomont_p384_mc --exec-name BIGNUM_TOMONT_P384_EXEC "
        "--cap 16G --timeout 900"
    )

    return {
        "schema": "tekmerion-sealed-reserve3-preregistration/v1",
        "generated_for": "T11.117.15 (XCII.728) first cold protected single-target reserve spend",
        "generated_by": "research/sealed/reserve3/build_preregistration.py",
        "status": "preregistered-before-spend-and-preflight",
        "harness_repo_root": str(ROOT),
        "selected_task_ids": [TASK],
        "selected_count": 1,
        "max_targets": 1,
        "claim_class": "templated",
        "claim_class_detail": (
            "templated, not discovered: the constructor route is the templated "
            "forward-Montgomery route witnessed on private routines; no algorithmic "
            "discovery claim is made and no coverage claim is made unless admitted."
        ),
        "modulus": {
            "symbol": "p_384",
            "real_public_modulus": True,
            "like_modulus": False,
            "note": "real public NIST P-384 modulus p_384; no '-like' surrogate",
        },
        "generator_exposure": {
            "statement": (
                "The generator/constructor was written without reading or "
                "disassembling the upstream tomont_p384 source or objects; it uses "
                "the private tomont development-corpus routines "
                "(arm.bignum_tomont_real_p384 and the private tomont family) of the "
                "same public query shape. The upstream proof tree was never read, "
                "listed or hashed; the public object bytes are hashed only for "
                "manifest integrity, as in the existing reserve protocols."
            ),
            "read_upstream_source": False,
            "disassembled_upstream_object": False,
            "private_routines": [
                WITNESS,
                "arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT",
                "x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT",
            ],
            "independently_constructed": False,
        },
        "execution_mode": {
            "mode": "cold",
            "capture_mode": "cold",
            "fork_server_used": False,
            "preloaded_mont_help": False,
            "extra_modules": [],
            "one_heavy_process_at_a_time": True,
            "memory_cap": "16G",
        },
        "targets": [
            {
                "task": TASK,
                "arch": target["arch"],
                "op": target["op"],
                "family": target["family"],
                "query_shape_class": target["query_shape_class"],
                "object": target["object"],
                "object_sha256": target["object_sha256"],
                "query": target["query"],
                "query_sha256": target["query_sha256"],
                "modulus_symbol": "p_384",
                "real_public_modulus": True,
                "like_modulus": False,
            }
        ],
        "population_status": {
            "v4_registry_assigned_population": "B",
            "v4_registry_not_migrated": True,
            "v4_eligibility_report_v4_eligible": bool(v4_row.get("v4_eligible")),
            "v4_matching_witnesses": v4_row.get("v4_matching_witnesses", []),
            "protocol_basis": (
                "T11.117.15 single-target preregistered cold protected spend under "
                "decision 0004's separate preregistration path; the frozen v4 "
                "assignment snapshot is not edited or silently migrated."
            ),
        },
        "attempt_budget": {
            "max_attempts": 1,
            "spent_targets_planned": [TASK],
            "one_target_only": True,
            "stopping_rule": (
                "Exactly one emission attempt with the frozen engine inside the "
                "sealed jail; only if an answer is emitted, exactly one cold kernel "
                "replay of that same target under the sealed-clean image. No retry, "
                "no second target, no modified target-specific constructor; any "
                "refusal, residual, crash or cap is the recorded result and stops."
            ),
        },
        "no_target_specific_constructor_modification": {
            "allowed": False,
            "statement": (
                "No target-specific constructor modification is allowed before, "
                "during or after this single attempt; the frozen engine bytes are "
                "pinned below and a failure is recorded, never retried with an edit."
            ),
        },
        "exact_commands": {
            "preflight": preflight_command,
            "emission": emission_command,
            "cold_capture": cold_capture_command,
            "adjudication": (
                "internal to tools/sealed_clean_capture.py --mode cold using "
                "target/release/adjudicate with the transcript, answer and object digests"
            ),
        },
        "preflight_expectations": {
            "preflight_gates_expected_ok": [
                "blindness",
                "freeze_identity",
                "jail_selftest",
                "digest_pins",
                "reserve",
            ],
            "blindness_relaxations_required": {
                "op_relaxation": ["tomont"],
                "task_id_relaxation_kind": "publicly-enumerated-reserve",
                "task_ids": [TASK],
            },
            "freeze_commit_is_immutable_sha": freeze_commit,
            "selected_count": 1,
            "active_reserve_before_spend_size": reserve["size"],
            "active_reserve_after_spend_size": 32,
            "spent_count_after_spend": len(spent.get("spent", {})) + 1,
            "active_reserve_disjoint_from_selected_after_spend": True,
            "leaks_expected": 0,
        },
        "relaxations": [
            {
                "kind": "public-reserve-enumeration-op-relaxation",
                "ops": ["tomont"],
                "reason": (
                    "The selected op token 'tomont' is already named in "
                    "research/receipts/** because the reserve is publicly "
                    "enumerated by design. No blindness claim is made."
                ),
            },
            {
                "kind": "publicly-enumerated-reserve",
                "reason": (
                    "The protected reserve ids are publicly enumerated in "
                    "research/receipts/xcii599-reserve.md and "
                    "research/axis-a/sealed-reserve.json, so the single selected "
                    "task id is already named under research/receipts/**. This "
                    "relaxation covers exactly that preregistered id. This is a "
                    "protected, development-excluded reserve run, NOT a "
                    "blind/independent-synthesis claim."
                ),
                "tasks": [TASK],
            },
        ],
        "blindness_check": {
            "corpus": f"git:{freeze_commit}:research/receipts",
            "finding": (
                "Not blind. The reserve is publicly enumerated in "
                "research/axis-a/sealed-reserve.json and research/receipts/, which "
                "name the selected id and the op token 'tomont'."
            ),
            "needles": "the single selected task id and the op token 'tomont'",
            "selected_ops_named": ["tomont"],
            "selected_task_ids_named": [TASK],
            "selected_task_ids_relaxed": [TASK],
            "selected_task_ids_unrelaxed": [],
        },
        "reserve": {
            "active_path": "research/axis-a/sealed-reserve.json",
            "active_file_sha256": sha256(RESERVE),
            "active_size": reserve["size"],
            "active_task_list_sha256": reserve["sha256"],
            "schema": reserve["schema"],
            "seed": reserve["seed"],
            "seed_sha256": reserve["seed_sha256"],
            "pre_spend_spent_count": len(spent.get("spent", {})),
        },
        "reserve_spend": {
            "planned_spent_ids": [TASK],
            "planned_active_size": 32,
            "archive": "research/axis-a/sealed-reserve-v3.json",
            "archive_ots": "research/axis-a/sealed-reserve-v3.json.ots",
            "spent_record": "research/axis-a/sealed-reserve-spent.json",
            "run_label": "reserve3 (T11.117.15 / XCII.728)",
            "applied_after_preregistration_fixed_and_anchored": True,
            "applied_before_preflight": True,
        },
        "digests": {
            "targets_sha256": sha256(HERE / "targets.json"),
            "queries_sha256": sha256(HERE / "queries.json"),
            "problems_sha256": sha256(PROBLEMS),
            "harness_manifest_sha256": sha256(HERE / "harness-manifest.json"),
            "harness_manifest_jail_sha256": sha256(HERE / "harness-manifest-jail.json"),
            "guard_manifest_sha256": sha256(HERE / "guard-manifest.json"),
            "frozen_json_sha256": sha256(HERE / "frozen.json"),
            "freeze_attestation_sha256": sha256(HERE / "freeze-attestation.json"),
            "v4_registry_sha256": sha256(V4_REGISTRY),
            "v4_eligibility_sha256": sha256(V4_ELIGIBILITY),
            "v4_target_contracts_sha256": sha256(V4_CONTRACTS),
            "v4_witness_snapshot_sha256": sha256(V4_WITNESS_SNAPSHOT),
            "witness_table_sha256": sha256(WITNESS_TABLE),
            "active_reserve_file_sha256_at_preregistration": sha256(RESERVE),
            "active_reserve_task_list_sha256_at_preregistration": reserve["sha256"],
            "active_reserve_size_at_preregistration": reserve["size"],
            "spent_record_sha256_at_preregistration": sha256(SPENT),
        },
        "freeze_identity": {
            "kind": "commit-sha",
            "commit": freeze_commit,
            "freeze_tag": freeze_commit,
            "attestation": {
                "path": "research/sealed/reserve3/freeze-attestation.json",
                "sha256": sha256(HERE / "freeze-attestation.json"),
                "tools_tree_digest": attestation["tools_tree_digest"],
                "emitters": {
                    arch: {"path": value["path"], "sha256": value["sha256"]}
                    for arch, value in attestation["emitters"].items()
                },
            },
        },
        "frozen_engine": {
            "frozen_json_path": "research/sealed/reserve3/frozen.json",
            "frozen_json_sha256": sha256(HERE / "frozen.json"),
            "engine_binaries": frozen_engines,
            "guard_binary": {"path": "target/release/guard", "sha256": sha256(ROOT / "target/release/guard")},
            "adjudicator_binary": {
                "path": "target/release/adjudicate",
                "sha256": sha256(ROOT / "target/release/adjudicate"),
            },
        },
        "sealed_clean_image": {
            "arch": "arm",
            "image_dir": ".bench/sealed-clean/arm/image",
            "manifest_path": "research/sealed/sealed-clean/manifest.arm.json",
            "manifest_sha256": sha256(IMAGE_MANIFEST),
            "freeze_digest": image["freeze_digest"],
            "meta_path": "research/sealed/sealed-clean/meta.arm.ml",
            "meta_sha256": sha256(IMAGE_META),
            "allowlist_path": "research/sealed/sealed-clean/allowlist.json",
            "allowlist_sha256": sha256(ALLOWLIST),
            "helper_library_files": helper_files,
            "cold_loader_source": {
                "path": "tools/sealed_clean_cold_main.ml",
                "sha256": sha256(ROOT / "tools/sealed_clean_cold_main.ml"),
            },
            "capture_driver": {
                "path": "tools/sealed_clean_capture.py",
                "sha256": sha256(ROOT / "tools/sealed_clean_capture.py"),
            },
            "verdict_producer": {
                "path": "tools/w1_hol_capture.ml",
                "sha256": sha256(ROOT / "tools/w1_hol_capture.ml"),
            },
            "library_trust_guard": {
                "path": "tools/library_trust_guard.py",
                "sha256": sha256(ROOT / "tools/library_trust_guard.py"),
            },
            "jail_wrapper": {
                "path": "tools/sealed_jail.sh",
                "sha256": sha256(ROOT / "tools/sealed_jail.sh"),
            },
        },
        "v4_artifacts": {
            "registry": {"path": "research/sealed/reserve-populations-v4.json", "sha256": sha256(V4_REGISTRY)},
            "eligibility": {
                "path": "research/sealed/reserve-populations-v4-eligibility.json",
                "sha256": sha256(V4_ELIGIBILITY),
            },
            "target_contracts": {
                "path": "research/axis-a/reserve-target-contracts-v4.json",
                "sha256": sha256(V4_CONTRACTS),
            },
            "witness_snapshot": {
                "path": "research/sealed/reserve-populations-v4-witnesses.json",
                "sha256": sha256(V4_WITNESS_SNAPSHOT),
            },
            "witness_table": {
                "path": "research/axis-a/reserve-shape-witnesses.json",
                "sha256": sha256(WITNESS_TABLE),
            },
        },
        "outcome_policy": {
            "outcomes": ["accepted", "refused", "residual", "exhausted"],
            "closed": (
                "closed only when the cold kernel replay yields a CheckedVerdict "
                "(status=checked, hyp=0, frees=0, axiom_mask=1,2,3) accepted by the "
                "independent adjudicator; then the existing sanctioned record path "
                "(admission/ledger) may be followed only if every gate passed."
            ),
            "otherwise": (
                "record the actual verdict/residual/outcome, attempt count 1, "
                "fingerprints and commands honestly in the spent ledger/receipt; "
                "no coverage claim."
            ),
            "attempt_count_must_be_recorded": True,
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
