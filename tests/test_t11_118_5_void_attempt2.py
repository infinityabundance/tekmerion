#!/usr/bin/env python3
"""Tests for T11.118.5: append-only attempt-1 void, reserve return, attempt-2
preregistration/anchor/preflight, and the actual cold attempt result."""

from __future__ import annotations

import hashlib
import importlib.util
import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TOOLS = REPO / "tools"
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))
import sealed_spend_gate as gate  # noqa: E402

TASK = "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT"
ATTEMPT2 = REPO / "research/sealed/reserve3/attempt2"
PREREG = ATTEMPT2 / "preregistration.json"
PREREG_OTS = ATTEMPT2 / "preregistration.json.ots"
RUN_RESULT = ATTEMPT2 / "run-result.json"
PREFLIGHT_STAMP = ATTEMPT2 / "preflight-stamp.json"
VOID = REPO / "research/sealed/reserve3/void-attempt1.json"
VOID_OTS = REPO / "research/sealed/reserve3/void-attempt1.json.ots"
OLD_PREREG = REPO / "research/sealed/reserve3/preregistration.json"
OLD_PREREG_OTS = REPO / "research/sealed/reserve3/preregistration.json.ots"
OLD_RESULT = REPO / "research/sealed/reserve3/run-result.json"
ACTIVE = REPO / "research/axis-a/sealed-reserve.json"
SPENT = REPO / "research/axis-a/sealed-reserve-spent.json"
ARCHIVE_V4 = REPO / "research/axis-a/sealed-reserve-v4.json"
ARCHIVE_V5 = REPO / "research/axis-a/sealed-reserve-v5.json"
SPENT_ATTEMPT1 = REPO / "research/axis-a/sealed-reserve-spent-reserve3-attempt1.json"
SPENT_PRE_ATTEMPT2 = REPO / "research/axis-a/sealed-reserve-spent-pre-reserve3-attempt2.json"
FROZEN = REPO / "research/sealed/frozen.json"
APPLY_SPEND = ATTEMPT2 / "apply_spend_attempt2.py"
OTS = REPO / ".bench/ots-venv/bin/ots"

OLD_EMIT = "0bdff6fbebb542eae060d216069e9d1161430303013222ea79dc56431b72a142"
NEW_EMIT = "3c644e6b5f40afc3dfd06f9e0d722de81569f5a013f32dc52a09d3088292e6d9"
NEW_EMIT_X86 = "ab32d706686c5b8bdc25f706f6a4deb4c53e8de71a19ada3eb8394f7d904b5c1"


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def load_apply_spend():
    spec = importlib.util.spec_from_file_location("reserve3_attempt2_apply_spend", APPLY_SPEND)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def ots_file_hash(path: Path) -> str | None:
    if not OTS.is_file():
        return None
    proc = subprocess.run(
        [str(OTS), "info", str(path)], capture_output=True, text=True, check=False
    )
    for line in proc.stdout.splitlines():
        if line.startswith("File sha256 hash:"):
            return line.split(":", 1)[1].strip()
    return None


class VoidAttempt1Tests(unittest.TestCase):
    def test_anchored_attempt1_files_are_byte_unchanged_and_voided(self) -> None:
        self.assertEqual(
            sha256_file(OLD_PREREG),
            "6f68fa637f9878bbbbcb61b0cb02196a29ec930c6b324f03685d36c6cbf464f8",
        )
        self.assertEqual(
            sha256_file(OLD_PREREG_OTS),
            "b4acde9d8273deb092fb54c510d86abe16df2f06d3334fa8f2aebcf7201cf036",
        )
        self.assertEqual(
            sha256_file(OLD_RESULT),
            "31299e0af2f92deea71c2e2b8bd2565ca68ad6a8002c3df421886a805d1c861d",
        )
        void = json.loads(VOID.read_text(encoding="utf-8"))
        self.assertEqual(void["schema"], "tekmerion.sealed-reserve-void/v1")
        self.assertEqual(void["target"], TASK)
        self.assertEqual(void["attempt"], 1)
        self.assertEqual(void["status"], "voided")
        self.assertEqual(void["statement"], "second attempt; first refused at routing before the kernel")
        reason = void["reason"]
        self.assertIn("refused before the kernel at op_of/CLI routing", reason)
        self.assertIn("only the object SHA-256 was computed", reason)
        self.assertIn("not decoded, disassembled or copied", reason)
        self.assertIn("no answer and no kernel state", reason)
        refusal = void["refusal"]
        self.assertTrue(refusal["before_kernel"])
        self.assertEqual(refusal["stage"], "op_of/CLI routing")
        self.assertEqual(refusal["emission_attempts"], 1)
        self.assertEqual(refusal["kernel_attempts"], 0)
        self.assertTrue(refusal["object_sha256_computed"])
        self.assertFalse(refusal["object_decoded"])
        self.assertFalse(refusal["object_disassembled"])
        self.assertFalse(refusal["object_copied"])
        self.assertFalse(refusal["answer_emitted"])
        self.assertIsNone(refusal["kernel_state"])
        anchored = void["anchored_artifacts"]
        self.assertFalse(anchored["preregistration"]["edited"])
        self.assertFalse(anchored["run_result"]["edited"])
        self.assertEqual(anchored["preregistration"]["sha256"], sha256_file(OLD_PREREG))
        self.assertEqual(anchored["preregistration_ots"]["sha256"], sha256_file(OLD_PREREG_OTS))
        self.assertEqual(anchored["run_result"]["sha256"], sha256_file(OLD_RESULT))
        self.assertTrue(VOID_OTS.is_file() and VOID_OTS.stat().st_size > 0)
        if OTS.is_file():
            self.assertEqual(ots_file_hash(VOID_OTS), sha256_file(VOID))

    def test_void_returned_target_and_versioned_snapshots_are_consistent(self) -> None:
        active = json.loads(ACTIVE.read_text(encoding="utf-8"))
        spent = json.loads(SPENT.read_text(encoding="utf-8"))
        void = json.loads(VOID.read_text(encoding="utf-8"))
        self.assertEqual(active["size"], 32)
        self.assertEqual(len(active["tasks"]), 32)
        self.assertNotIn(TASK, active["tasks"])
        self.assertEqual(active["sha256"], "91e34895673f97f77cefa8e9514b9f955a95ba2961a47ba16fff32489993fc42")
        self.assertEqual(len(spent["spent"]), 8)
        self.assertIn(TASK, spent["spent"])
        self.assertFalse(set(active["tasks"]) & set(spent["spent"]))
        self.assertEqual(spent["active_size"], 32)
        self.assertEqual(spent["active_file_sha256"], sha256_file(ACTIVE))
        self.assertEqual(spent["active_task_list_sha256"], active["sha256"])
        self.assertEqual(spent["original_size"], 40)
        self.assertEqual(spent["original_size"], spent["active_size"] + len(spent["spent"]))
        # The append-only void history and both attempts remain recorded.
        self.assertEqual(len(spent["voids"]), 1)
        entry = spent["voids"][0]
        self.assertEqual(entry["attempt"], 1)
        self.assertEqual(entry["target"], TASK)
        self.assertTrue(entry["returned_to_active_reserve"])
        self.assertEqual(entry["void_record_sha256"], sha256_file(VOID))
        self.assertEqual(entry["void_record_ots_sha256"], sha256_file(VOID_OTS))
        self.assertEqual(entry["preregistration_sha256"], sha256_file(OLD_PREREG))
        self.assertEqual(entry["run_result_sha256"], sha256_file(OLD_RESULT))
        self.assertEqual(
            [(row["attempt"], row["status"]) for row in spent["attempts"]],
            [(1, "voided"), (2, "spent")],
        )
        # Versioned snapshots are byte-exact and retain the prior states.
        self.assertEqual(sha256_file(ARCHIVE_V4), spent["archived_v4_sha256"])
        self.assertEqual(sha256_file(ARCHIVE_V5), spent["archived_v5_sha256"])
        v4 = json.loads(ARCHIVE_V4.read_text(encoding="utf-8"))
        self.assertEqual(v4["size"], 32)
        self.assertNotIn(TASK, v4["tasks"])
        v5 = json.loads(ARCHIVE_V5.read_text(encoding="utf-8"))
        self.assertEqual(v5["size"], 33)
        self.assertIn(TASK, v5["tasks"])
        self.assertEqual(v5["sha256"], "a75e896a59444f12fd27d9e76e78db370a78d8b9e8a44b8cb753b4276173a77a")
        self.assertEqual(v5["sha256"], void["reserve_effect"]["active_task_list_sha256_after_void"])
        self.assertEqual(sha256_file(SPENT_ATTEMPT1), spent["archived_v4_spent_snapshot_sha256"])
        self.assertEqual(
            sha256_file(SPENT_PRE_ATTEMPT2),
            spent["pre_reserve3_attempt2_spent_snapshot_sha256"],
        )
        prior_spent = json.loads(SPENT_ATTEMPT1.read_text(encoding="utf-8"))
        self.assertEqual(len(prior_spent["spent"]), 8)
        self.assertIn(TASK, prior_spent["spent"])
        pre_attempt2 = json.loads(SPENT_PRE_ATTEMPT2.read_text(encoding="utf-8"))
        self.assertEqual(len(pre_attempt2["spent"]), 7)
        self.assertNotIn(TASK, pre_attempt2["spent"])
        self.assertEqual(len(pre_attempt2["voids"]), 1)


class Attempt2PreregistrationAndResultTests(unittest.TestCase):
    def test_preregistration_pins_new_freeze_and_void_and_is_ots_anchored(self) -> None:
        prereg = json.loads(PREREG.read_text(encoding="utf-8"))
        frozen = json.loads(FROZEN.read_text(encoding="utf-8"))
        self.assertEqual(prereg["attempt_number"], 2)
        self.assertEqual(prereg["statement"], "second attempt; first refused at routing before the kernel")
        self.assertEqual(prereg["selected_task_ids"], [TASK])
        self.assertEqual(prereg["selected_count"], 1)
        self.assertTrue(prereg["one_target_only"])
        self.assertEqual(prereg["claim_class"], "templated")
        self.assertTrue(prereg["modulus"]["real_public_modulus"])
        self.assertFalse(prereg["modulus"]["like_modulus"])
        self.assertEqual(prereg["modulus"]["symbol"], "p_384")
        self.assertFalse(prereg["generator_exposure"]["read_upstream_source"])
        self.assertFalse(prereg["generator_exposure"]["disassembled_upstream_object"])
        self.assertEqual(prereg["execution_mode"]["mode"], "cold")
        self.assertFalse(prereg["execution_mode"]["fork_server_used"])
        self.assertFalse(prereg["execution_mode"]["preloaded_mont_help"])
        self.assertEqual(prereg["execution_mode"]["extra_modules"], [])
        self.assertEqual(prereg["execution_mode"]["memory_cap"], "2G")
        self.assertEqual(prereg["attempt_budget"]["max_attempts"], 1)
        self.assertIn("No retry", prereg["attempt_budget"]["stopping_rule"])
        self.assertIn("second attempt; the first was refused at routing before the kernel", prereg["attempt_budget"]["stopping_rule"].lower())
        attempt = prereg["attempt"]
        self.assertEqual(attempt["previous_attempt"], 1)
        self.assertEqual(attempt["previous_attempt_status"], "voided")
        self.assertTrue(attempt["previous_attempt_refused_before_kernel"])
        self.assertEqual(attempt["void_record"]["sha256"], sha256_file(VOID))
        self.assertEqual(attempt["void_record"]["ots_sha256"], sha256_file(VOID_OTS))
        # New post-XCII.748 freeze pins, never the old attempt-1 digests.
        frozen_by_name = {
            row["name"]: row for row in frozen["engine_binaries"] if isinstance(row, dict)
        }
        self.assertEqual(prereg["digests"]["frozen_json_sha256"], sha256_file(FROZEN))
        self.assertEqual(
            prereg["digests"]["frozen_json_sha256"],
            "38d6a0087251e865fb71dedda4eba52dc6b776f82f4dbafc88d4c75b452ca4e6",
        )
        self.assertEqual(prereg["frozen_engine"]["engine_binaries"]["emit"]["sha256"], NEW_EMIT)
        self.assertEqual(prereg["frozen_engine"]["engine_binaries"]["emit_x86"]["sha256"], NEW_EMIT_X86)
        self.assertEqual(frozen_by_name["emit"]["sha256"], NEW_EMIT)
        self.assertEqual(frozen_by_name["emit_x86"]["sha256"], NEW_EMIT_X86)
        self.assertNotEqual(prereg["frozen_engine"]["engine_binaries"]["emit"]["sha256"], OLD_EMIT)
        self.assertEqual(prereg["freeze_identity"]["commit"], "2ce4f8db7933adf61b8c1176d6f5b3849c5fe8d1")
        self.assertEqual(
            prereg["freeze_identity"]["attestation"]["sha256"],
            sha256_file(ATTEMPT2 / "freeze-attestation.json"),
        )
        self.assertEqual(
            prereg["digests"]["guard_manifest_sha256"],
            sha256_file(ATTEMPT2 / "guard-manifest.json"),
        )
        self.assertEqual(
            prereg["digests"]["harness_manifest_jail_sha256"],
            sha256_file(ATTEMPT2 / "harness-manifest-jail.json"),
        )
        self.assertEqual(prereg["digests"]["void_record_sha256"], sha256_file(VOID))
        self.assertEqual(prereg["digests"]["void_record_ots_sha256"], sha256_file(VOID_OTS))
        self.assertTrue(PREREG_OTS.is_file() and PREREG_OTS.stat().st_size > 0)
        if OTS.is_file():
            self.assertEqual(ots_file_hash(PREREG_OTS), sha256_file(PREREG))
        # The anchored attempt-1 files remain untouched.
        self.assertEqual(prereg["digests"]["attempt1_preregistration_sha256"], sha256_file(OLD_PREREG))
        self.assertEqual(prereg["digests"]["attempt1_run_result_sha256"], sha256_file(OLD_RESULT))

    def test_preflight_stamp_all_gates_ok(self) -> None:
        stamp = json.loads(PREFLIGHT_STAMP.read_text(encoding="utf-8"))
        self.assertTrue(stamp["ok"])
        self.assertEqual(stamp["failures"], [])
        for name in ("blindness", "freeze_identity", "jail_selftest", "digest_pins", "reserve"):
            self.assertTrue(stamp["checks"][name]["ok"], name)
        self.assertEqual(stamp["checks"]["reserve"]["reserve_size"], 32)
        self.assertEqual(stamp["checks"]["reserve"]["leaks"], {})
        self.assertEqual(
            stamp["digests"]["frozen_json"], sha256_file(FROZEN)
        )

    def test_attempt2_result_is_capped_honest_and_clean(self) -> None:
        result = json.loads(RUN_RESULT.read_text(encoding="utf-8"))
        prereg = json.loads(PREREG.read_text(encoding="utf-8"))
        self.assertEqual(result["attempt_number"], 2)
        self.assertEqual(result["statement"], "second attempt; first refused at routing before the kernel")
        self.assertFalse(result["coverage_claim"])
        self.assertEqual(result["admission"], "not-admitted")
        self.assertEqual(result["outcome_class"], "capped")
        self.assertEqual(result["kernel_verdict"], "capped")
        self.assertIn("allocation failure during minor GC", result["residual"])
        self.assertEqual(result["attempts"]["budget"], 1)
        self.assertEqual(result["attempts"]["used"], 1)
        self.assertEqual(result["attempts"]["emission_attempts"], 1)
        self.assertEqual(result["attempts"]["kernel_replays_started"], 1)
        self.assertTrue(result["attempts"]["cap_fired"])
        self.assertEqual(result["attempts"]["cap_limit"], "2G")
        emission = result["emission"]
        self.assertEqual(emission["rc"], 0)
        self.assertTrue(emission["answer_emitted"])
        self.assertIn("class=forward-mont", emission["route_selection"])
        self.assertEqual(emission["answer_sha256"], "7ea3fd163afe0a851103596345e246c5e269c0b3d35767270839529a30bdb901")
        self.assertEqual(emission["answer_bytes"], 428057)
        cold = result["cold_capture"]
        self.assertEqual(cold["rc"], 5)
        self.assertEqual(cold["kernel_rc"], 134)
        self.assertEqual(cold["kernel_verdict"], "capped")
        self.assertTrue(cold["cap"]["fired"])
        self.assertEqual(cold["cap"]["limit"], "2G")
        self.assertEqual(cold["cap"]["inner_rc"], 134)
        self.assertGreater(cold["cap"]["inner_max_process_vmhwm_kb"], 1_800_000)
        self.assertEqual(cold["mode"], "cold")
        self.assertFalse(cold["fork_server_used"])
        self.assertFalse(cold["preloaded_mont_help"])
        self.assertEqual(cold["extra_modules"], [])
        self.assertEqual(
            cold["isolation"]["isolation_kernel_state_constants_sha256"],
            "f9d0346a600504633ada69d094786b90c43d018c4a4d1119886a7b1411e2cd8e",
        )
        self.assertEqual(
            cold["isolation"]["isolation_kernel_state_axioms_sha256"],
            "5098ca5623fcb547ddb6c799d3c6a1a29f2a3e2635891cbaaa1511f15b6bf023",
        )
        self.assertEqual(
            cold["isolation"]["isolation_kernel_state_definitions_sha256"],
            "ccd18f006bfee0d1cf56ada032cb8705e2c28769c1f6de6acbcdc60908c18417",
        )
        self.assertEqual(result["proof_exposure_log_lines"], 0)
        self.assertEqual(
            result["fingerprints"]["preregistration_sha256"], sha256_file(PREREG)
        )
        self.assertEqual(
            result["fingerprints"]["preregistration_ots_sha256"], sha256_file(PREREG_OTS)
        )
        self.assertEqual(
            result["fingerprints"]["preflight_stamp_sha256"], sha256_file(PREFLIGHT_STAMP)
        )
        self.assertEqual(
            result["spent_ledger_effect"]["active_file_sha256"], sha256_file(ACTIVE)
        )
        self.assertEqual(
            result["spent_ledger_effect"]["spent_record_sha256"], sha256_file(SPENT)
        )
        self.assertEqual(result["fingerprints"]["engine_emit_sha256"], prereg["frozen_engine"]["engine_binaries"]["emit"]["sha256"])

    def test_apply_spend_attempt2_gate_refusal_aborts_and_approval_matches_live_state(self) -> None:
        apply_spend = load_apply_spend()
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            axis = root / "research/axis-a"
            attempt2 = root / "research/sealed/reserve3/attempt2"
            void_dir = root / "research/sealed/reserve3"
            axis.mkdir(parents=True)
            attempt2.mkdir(parents=True)
            # Pre-attempt-2 state: restored 33-id active (v5) and 7-id spent.
            shutil.copy2(ARCHIVE_V5, axis / "sealed-reserve.json")
            shutil.copy2(ARCHIVE_V5, axis / "sealed-reserve-v5.json")
            shutil.copy2(REPO / "research/axis-a/sealed-reserve-v5.json.ots", axis / "sealed-reserve-v5.json.ots")
            shutil.copy2(SPENT_PRE_ATTEMPT2, axis / "sealed-reserve-spent.json")
            shutil.copy2(VOID, void_dir / "void-attempt1.json")
            shutil.copy2(VOID_OTS, void_dir / "void-attempt1.json.ots")
            shutil.copy2(PREREG, attempt2 / "preregistration.json")
            snapshot = axis / "sealed-reserve-spent-pre-reserve3-attempt2.json"
            active_before = (axis / "sealed-reserve.json").read_bytes()
            spent_before = (axis / "sealed-reserve-spent.json").read_bytes()

            def refusing_gate(prereg_path, gate_root):
                raise gate.PlanGateRefused("route-mismatch: injected test refusal")

            with self.assertRaises(gate.PlanGateRefused):
                apply_spend.apply_spend(root, gate=refusing_gate)
            self.assertEqual((axis / "sealed-reserve.json").read_bytes(), active_before)
            self.assertEqual((axis / "sealed-reserve-spent.json").read_bytes(), spent_before)
            self.assertFalse(snapshot.exists())
            active_doc = json.loads(active_before.decode("utf-8"))
            self.assertIn(TASK, active_doc["tasks"])
            self.assertEqual(active_doc["size"], 33)

            summary = apply_spend.apply_spend(
                root,
                gate=lambda prereg_path, gate_root: {"ok": True, "results": []},
                check_only=True,
            )
            self.assertTrue(summary["plan_gate_ok"])
            self.assertFalse(summary["wrote"])
            self.assertEqual((axis / "sealed-reserve.json").read_bytes(), active_before)
            self.assertEqual((axis / "sealed-reserve-spent.json").read_bytes(), spent_before)
            self.assertFalse(snapshot.exists())

            written = apply_spend.apply_spend(
                root, gate=lambda prereg_path, gate_root: {"ok": True, "results": []}
            )
            self.assertTrue(written["wrote"])
            self.assertEqual(written["attempt"], 2)
            active_after = (axis / "sealed-reserve.json").read_bytes()
            spent_after = (axis / "sealed-reserve-spent.json").read_bytes()
            self.assertEqual(active_after, ACTIVE.read_bytes())
            self.assertEqual(spent_after, SPENT.read_bytes())
            self.assertTrue(snapshot.is_file())
            active_doc_after = json.loads(active_after.decode("utf-8"))
            spent_doc_after = json.loads(spent_after.decode("utf-8"))
            self.assertEqual(active_doc_after["size"], 32)
            self.assertNotIn(TASK, active_doc_after["tasks"])
            self.assertIn(TASK, spent_doc_after["spent"])
            self.assertEqual(
                [(row["attempt"], row["status"]) for row in spent_doc_after["attempts"]],
                [(1, "voided"), (2, "spent")],
            )


if __name__ == "__main__":
    unittest.main()
