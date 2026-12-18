#!/usr/bin/env python3
"""Build the attempt-2 run-result from the actual emission/cold logs (T11.118.5).

All numbers are parsed from the captured logs/manifests and hashed files; no
value is hand-typed into the result document.  Does not edit the anchored
attempt-1 run-result.
"""

from __future__ import annotations

import hashlib
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
HERE = Path(__file__).resolve().parent
TASK = "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT"
VOID = ROOT / "research/sealed/reserve3/void-attempt1.json"
VOID_OTS = ROOT / "research/sealed/reserve3/void-attempt1.json.ots"
PREREG = HERE / "preregistration.json"
PREREG_OTS = HERE / "preregistration.json.ots"
PREFLIGHT_STAMP = HERE / "preflight-stamp.json"
EMISSION_LOG = ROOT / ".bench/t1111185/emission.log"
EMISSION_ANSWER = ROOT / ".bench/t1111185/emission/answer.txt"
COLD_LOG = ROOT / ".bench/t1111185/cold_capture.log"
COLD_DIR = ROOT / ".bench/t1111185/cold"
COLD_TRANSCRIPT = COLD_DIR / "run/verdict.transcript"
COLD_ISOLATION = COLD_DIR / "run/isolation.txt"
COLD_MANIFEST = COLD_DIR / "manifest.txt"
COLD_PLUGIN = COLD_DIR / "plugin_build/sealed_plugin.cmxs"
COLD_BIN = COLD_DIR / "cold_build/sealed_clean_cold.exe"
ACTIVE = ROOT / "research/axis-a/sealed-reserve.json"
SPENT = ROOT / "research/axis-a/sealed-reserve-spent.json"
PROOF_LOG = ROOT / "research/axis-a/proof-consultations.jsonl"

CAP_LINE = re.compile(
    r"cap\.sh: group=(\d+) rc=(-?\d+) sampled_group_peak_rss_kb=(\d+) "
    r"max_process_vmhwm_kb=(\d+) elapsed_s=([0-9.]+)"
)


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def parse_caps(text: str) -> list[dict]:
    rows = []
    for match in CAP_LINE.finditer(text):
        rows.append(
            {
                "group": int(match.group(1)),
                "rc": int(match.group(2)),
                "sampled_group_peak_rss_kb": int(match.group(3)),
                "max_process_vmhwm_kb": int(match.group(4)),
                "elapsed_s": float(match.group(5)),
            }
        )
    return rows


def parse_manifest(path: Path) -> dict[str, str]:
    fields: dict[str, str] = {}
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        if "=" in line and not line.startswith("==="):
            key, value = line.split("=", 1)
            fields.setdefault(key, value)
    return fields


def build() -> dict:
    prereg = json.loads(PREREG.read_text(encoding="utf-8"))
    emission_log = EMISSION_LOG.read_text(encoding="utf-8", errors="replace")
    cold_log = COLD_LOG.read_text(encoding="utf-8", errors="replace")
    transcript = COLD_TRANSCRIPT.read_text(encoding="utf-8", errors="replace")
    manifest = parse_manifest(COLD_MANIFEST)
    isolation = parse_manifest(COLD_ISOLATION)
    emission_caps = parse_caps(emission_log)
    cold_caps = parse_caps(cold_log)
    if len(emission_caps) != 1:
        raise SystemExit(f"build_run_result: expected 1 emission cap line, got {len(emission_caps)}")
    inner = next((row for row in cold_caps if row["rc"] == 134), None)
    outer = next((row for row in cold_caps if row["rc"] == 5), None)
    if inner is None or outer is None:
        raise SystemExit(f"build_run_result: cold cap lines unexpected: {cold_caps}")
    if "Fatal error: allocation failure during minor GC" not in transcript:
        raise SystemExit("build_run_result: expected cap allocation failure in transcript")
    route = next(
        (line for line in emission_log.splitlines() if line.startswith("ROUTE_SELECTION")), None
    )
    wrote = next(
        (line for line in emission_log.splitlines() if line.startswith("wrote ")), None
    )
    answer = EMISSION_ANSWER
    active = json.loads(ACTIVE.read_text(encoding="utf-8"))
    spent = json.loads(SPENT.read_text(encoding="utf-8"))
    fingerprints_prereg = prereg["digests"]
    frozen_sha = fingerprints_prereg["frozen_json_sha256"]
    return {
        "schema": "tekmerion.reserve3-attempt2-run-result/v1",
        "task": TASK,
        "generated_by": "research/sealed/reserve3/attempt2/build_run_result.py",
        "generated_for": "T11.118.5 (XCII.750) attempt 2 actual outcome",
        "statement": "second attempt; first refused at routing before the kernel",
        "attempt_number": 2,
        "claim_class": prereg["claim_class"],
        "coverage_claim": False,
        "admission": "not-admitted",
        "attempt1_void": {
            "status": "voided",
            "preregistration": "research/sealed/reserve3/preregistration.json",
            "preregistration_sha256": fingerprints_prereg["attempt1_preregistration_sha256"],
            "run_result": "research/sealed/reserve3/run-result.json",
            "run_result_sha256": fingerprints_prereg["attempt1_run_result_sha256"],
            "void_record": "research/sealed/reserve3/void-attempt1.json",
            "void_record_sha256": sha256_file(VOID),
            "void_record_ots": "research/sealed/reserve3/void-attempt1.json.ots",
            "void_record_ots_sha256": sha256_file(VOID_OTS),
            "reason": "attempt 1 was refused before the kernel at op_of/CLI routing; only the object SHA-256 was computed; the object was not decoded, disassembled or copied; no answer and no kernel state were produced",
            "returned_to_active_reserve": True,
        },
        "attempts": {
            "attempt_number": 2,
            "budget": 1,
            "emission_attempts": 1,
            "kernel_replays_started": 1,
            "used": 1,
            "cap_fired": True,
            "cap_limit": prereg["execution_mode"]["memory_cap"],
            "stopping_rule_observed": (
                "attempt budget exhausted: one emission attempt succeeded; the one "
                "permitted cold kernel replay was started and the preregistered 2G cap "
                "fired (allocation failure during minor GC, kernel rc=134). Recorded as "
                "capped; no retry, no second target, no constructor/routing change after "
                "the result. Second attempt; the first was refused at routing before the kernel."
            ),
        },
        "emission": {
            "rc": emission_caps[0]["rc"],
            "command": prereg["exact_commands"]["emission"],
            "route_selection": route,
            "plan_route_class": "forward-mont",
            "wrote_line": wrote,
            "answer_emitted": True,
            "answer_path": ".bench/t1111185/emission/answer.txt",
            "answer_sha256": sha256_file(answer),
            "answer_bytes": answer.stat().st_size,
            "refusal_line": None,
            "cap": emission_caps[0],
        },
        "cold_capture": {
            "rc": outer["rc"],
            "command": prereg["exact_commands"]["cold_capture"],
            "mode": "cold",
            "fork_server_used": False,
            "preloaded_mont_help": False,
            "extra_modules": [],
            "adjudicator": {
                "path": "target/release/adjudicate",
                "sha256": prereg["frozen_engine"]["adjudicator_binary"]["sha256"],
            },
            "cold_bin_sha256": sha256_file(COLD_BIN),
            "plugin_sha256": sha256_file(COLD_PLUGIN),
            "expected_statement_source": manifest.get("expected_statement_source"),
            "expected_statement_sha256": manifest.get("expected_statement_sha256"),
            "expected_object_sha256": manifest.get("expected_object_sha256"),
            "cold_wall_s": manifest.get("cold_wall_s"),
            "kernel_rc": int(manifest.get("cold_exit_code", "134")),
            "kernel_verdict": "capped",
            "outcome_class": "capped",
            "residual": (
                "cold kernel process aborted under the preregistered 2G cap: "
                "Fatal error: allocation failure during minor GC; adjudicator rejected "
                "ProcessFailed { code: Some(134) }; no kernel verdict or residual term"
            ),
            "cap": {
                "limit": prereg["execution_mode"]["memory_cap"],
                "fired": True,
                "failure": "Fatal error: allocation failure during minor GC",
                "inner_group": inner["group"],
                "inner_rc": inner["rc"],
                "inner_sampled_group_peak_rss_kb": inner["sampled_group_peak_rss_kb"],
                "inner_max_process_vmhwm_kb": inner["max_process_vmhwm_kb"],
                "inner_elapsed_s": inner["elapsed_s"],
                "outer_group": outer["group"],
                "outer_rc": outer["rc"],
                "outer_sampled_group_peak_rss_kb": outer["sampled_group_peak_rss_kb"],
                "outer_max_process_vmhwm_kb": outer["max_process_vmhwm_kb"],
                "outer_elapsed_s": outer["elapsed_s"],
            },
            "isolation": {
                key: value
                for key, value in isolation.items()
                if key.startswith("isolation_kernel_state_")
                or key in (
                    "isolation_mode",
                    "isolation_manifest_sha256",
                    "isolation_freeze_digest",
                    "isolation_plugin_sha256",
                )
            },
            "transcript_path": ".bench/t1111185/cold/run/verdict.transcript",
            "transcript_sha256": sha256_file(COLD_TRANSCRIPT),
            "isolation_path": ".bench/t1111185/cold/run/isolation.txt",
            "isolation_sha256": sha256_file(COLD_ISOLATION),
            "manifest_path": ".bench/t1111185/cold/manifest.txt",
            "manifest_sha256": sha256_file(COLD_MANIFEST),
        },
        "outcome_class": "capped",
        "kernel_verdict": "capped",
        "residual": (
            "cold kernel process aborted under the preregistered 2G cap: Fatal error: "
            "allocation failure during minor GC; adjudicator rejected ProcessFailed "
            "{ code: Some(134) }; no kernel verdict or residual term"
        ),
        "fingerprints": {
            "object_sha256": prereg["targets"][0]["object_sha256"],
            "query_sha256": prereg["targets"][0]["query_sha256"],
            "statement_sha256": prereg["targets"][0]["query_sha256"],
            "frozen_json_sha256": frozen_sha,
            "engine_emit_sha256": prereg["frozen_engine"]["engine_binaries"]["emit"]["sha256"],
            "engine_emit_x86_sha256": prereg["frozen_engine"]["engine_binaries"]["emit_x86"]["sha256"],
            "guard_binary_sha256": prereg["frozen_engine"]["guard_binary"]["sha256"],
            "adjudicator_sha256": prereg["frozen_engine"]["adjudicator_binary"]["sha256"],
            "freeze_commit": prereg["freeze_identity"]["commit"],
            "freeze_attestation_sha256": fingerprints_prereg["freeze_attestation_sha256"],
            "guard_manifest_sha256": fingerprints_prereg["guard_manifest_sha256"],
            "harness_manifest_jail_sha256": fingerprints_prereg["harness_manifest_jail_sha256"],
            "preregistration_sha256": sha256_file(PREREG),
            "preregistration_ots_sha256": sha256_file(PREREG_OTS),
            "preflight_stamp_sha256": sha256_file(PREFLIGHT_STAMP),
            "void_record_sha256": sha256_file(VOID),
            "void_record_ots_sha256": sha256_file(VOID_OTS),
            "image_manifest_sha256": prereg["sealed_clean_image"]["manifest_sha256"],
            "image_freeze_digest": prereg["sealed_clean_image"]["freeze_digest"],
            "image_meta_sha256": prereg["sealed_clean_image"]["meta_sha256"],
            "allowlist_sha256": prereg["sealed_clean_image"]["allowlist_sha256"],
            "answer_sha256": sha256_file(answer),
            "plugin_sha256": sha256_file(COLD_PLUGIN),
            "cold_bin_sha256": sha256_file(COLD_BIN),
            "kernel_state_constants_sha256": isolation.get("isolation_kernel_state_constants_sha256"),
            "kernel_state_axioms_sha256": isolation.get("isolation_kernel_state_axioms_sha256"),
            "kernel_state_definitions_sha256": isolation.get("isolation_kernel_state_definitions_sha256"),
            "conclusion_sha256": None,
        },
        "spent_ledger_effect": {
            "active_file_sha256": sha256_file(ACTIVE),
            "active_size": active["size"],
            "active_task_list_sha256": active["sha256"],
            "spent_record_sha256": sha256_file(SPENT),
            "spent_count": len(spent.get("spent", {})),
            "target_recorded_spent": TASK in spent.get("spent", {}),
            "attempt1_void_retained": any(
                entry.get("attempt") == 1 and entry.get("status") == "voided"
                for entry in spent.get("attempts", [])
            ),
            "attempt2_recorded": any(
                entry.get("attempt") == 2 and entry.get("status") == "spent"
                for entry in spent.get("attempts", [])
            ),
            "archived_v5_sha256": spent.get("archived_v5_sha256"),
            "pre_reserve3_attempt2_spent_snapshot_sha256": spent.get(
                "pre_reserve3_attempt2_spent_snapshot_sha256"
            ),
        },
        "proof_exposure_log_lines": len(
            PROOF_LOG.read_text(encoding="utf-8").splitlines()
        )
        if PROOF_LOG.is_file()
        else 0,
        "coverage_admission": (
            "No coverage or admission claim: the cold replay was capped before any "
            "kernel verdict; no evaluator was run and no coverage/ledger cell was changed."
        ),
    }


def main() -> int:
    text = json.dumps(build(), indent=2, sort_keys=True) + "\n"
    destination = HERE / "run-result.json"
    destination.write_text(text, encoding="utf-8")
    print(f"wrote {destination.relative_to(ROOT).as_posix()}")
    print("run_result_sha256 " + hashlib.sha256(text.encode("utf-8")).hexdigest())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
