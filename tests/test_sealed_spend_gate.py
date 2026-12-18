#!/usr/bin/env python3
"""Tests for the T11.118.4 plan-only spend routing gate and spend abort path.

All fixtures live under temporary directories.  No proof file, proof tree or
real reserve ledger is read except the small committed JSON/OTS archive files
copied into a temporary fixture for the apply_spend refusal test.
"""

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

APPLY_SPEND = REPO / "research/sealed/reserve3/apply_spend.py"


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def load_apply_spend():
    spec = importlib.util.spec_from_file_location("reserve3_apply_spend", APPLY_SPEND)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class FakeRepo:
    def __init__(self, root: Path) -> None:
        self.root = root
        (root / "target/release").mkdir(parents=True, exist_ok=True)
        (root / "tools").mkdir(parents=True, exist_ok=True)
        (root / "research/sealed").mkdir(parents=True, exist_ok=True)
        self.emitter = root / "target/release/emit"
        self.emitter.write_bytes(b"fake-frozen-emit")
        self.emitter_x86 = root / "target/release/emit_x86"
        self.emitter_x86.write_bytes(b"fake-frozen-emit-x86")
        self.jail = root / "tools/sealed_jail.sh"
        self.jail.write_text("#!/bin/sh\nexit 2\n", encoding="utf-8")
        self.frozen = root / "research/sealed/frozen.json"
        self.frozen.write_text(
            json.dumps(
                {
                    "engine_binaries": [
                        {
                            "name": "emit",
                            "path": "target/release/emit",
                            "sha256": sha256_bytes(self.emitter.read_bytes()),
                        },
                        {
                            "name": "emit_x86",
                            "path": "target/release/emit_x86",
                            "sha256": sha256_bytes(self.emitter_x86.read_bytes()),
                        },
                    ]
                }
            ),
            encoding="utf-8",
        )
        self.object = root / "obj.o"
        self.object.write_bytes(b"public-object")
        self.query = root / "query.txt"
        self.query.write_text("public query\n", encoding="utf-8")

    def target(self, task: str, arch: str, op: str) -> dict:
        return {
            "task": task,
            "arch": arch,
            "op": op,
            "object": str(self.object),
            "query": str(self.query),
        }


def completed(argv, rc=0, stdout="", stderr=""):
    return subprocess.CompletedProcess(args=argv, returncode=rc, stdout=stdout, stderr=stderr)


def plan_stdout(*, arch, task, op, route, rc=0):
    return (
        f"ROUTE_SELECTION basis=conclusion class={route}\n"
        f"ROUTE_REASON reason={route} limbs=6 last=1\n"
        f"PLAN_ONLY arch={arch} task={task} op={op} out=unwritten\n"
    )


class SealedSpendGateTests(unittest.TestCase):
    def test_plan_only_success_uses_frozen_jail_and_writes_no_answer(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = FakeRepo(Path(tmp))
            task = "arm.bignum_tomont_devfam.BIGNUM_TOMONT_DEVFAM_CORRECT"
            seen: dict[str, object] = {}

            def runner(argv, cwd, env):
                seen["argv"] = argv
                seen["env"] = env
                # The gate must hand the jail a fresh, unwritten answer path.
                self.assertFalse(Path(argv[6]).exists())
                return completed(
                    argv, stdout=plan_stdout(arch="arm", task=task, op="tomont", route="forward-mont")
                )

            result = gate.evaluate_plan_only_target(
                repo.target(task, "arm", "tomont"),
                repo=repo.root,
                frozen_json=repo.frozen,
                runner=runner,
            )
            self.assertTrue(result["ok"], result)
            self.assertEqual(result["expected_route"], "forward-mont")
            self.assertEqual(result["observed_route"], "forward-mont")
            self.assertEqual(result["routes"], ["forward-mont"])
            self.assertFalse(result["answer_written"])
            self.assertEqual(result["workdir_entries"], [])
            argv = seen["argv"]
            self.assertEqual(argv[0], str(repo.jail))
            self.assertEqual(argv[1], "--plan-only")
            self.assertEqual(argv[2], task)
            self.assertNotIn("TEKMERION_JAIL_SEALED_MANIFEST", seen["env"])
            self.assertNotIn("TEKMERION_JAIL_FREEZE_ATTESTATION", seen["env"])

    def test_cmul_expects_const_mul_mod_and_wrong_route_refuses(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = FakeRepo(Path(tmp))
            task = "x86.bignum_cmul_devfam.BIGNUM_CMUL_DEVFAM_CORRECT"
            target = repo.target(task, "x86", "cmul")

            good = gate.evaluate_plan_only_target(
                target,
                repo=repo.root,
                frozen_json=repo.frozen,
                runner=lambda argv, cwd, env: completed(
                    argv,
                    stdout=plan_stdout(arch="x86", task=task, op="cmul", route="const-mul-mod"),
                ),
            )
            self.assertTrue(good["ok"], good)
            self.assertEqual(good["expected_route"], "const-mul-mod")
            self.assertEqual(good["observed_route"], "const-mul-mod")

            wrong = gate.evaluate_plan_only_target(
                target,
                repo=repo.root,
                frozen_json=repo.frozen,
                runner=lambda argv, cwd, env: completed(
                    argv,
                    stdout=plan_stdout(arch="x86", task=task, op="cmul", route="forward-mont"),
                ),
            )
            self.assertFalse(wrong["ok"])
            self.assertIn("route-mismatch", wrong["reason"])

            wrong_tomont = gate.evaluate_plan_only_target(
                repo.target("arm.bignum_tomont_devfam.BIGNUM_TOMONT_DEVFAM_CORRECT", "arm", "tomont"),
                repo=repo.root,
                frozen_json=repo.frozen,
                runner=lambda argv, cwd, env: completed(
                    argv,
                    stdout=plan_stdout(
                        arch="arm",
                        task="arm.bignum_tomont_devfam.BIGNUM_TOMONT_DEVFAM_CORRECT",
                        op="tomont",
                        route="const-mul-mod",
                    ),
                ),
            )
            self.assertFalse(wrong_tomont["ok"])
            self.assertIn("route-mismatch", wrong_tomont["reason"])

    def test_refusal_on_nonzero_or_written_answer_or_summary_mismatch(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = FakeRepo(Path(tmp))
            task = "arm.bignum_tomont_devfam.BIGNUM_TOMONT_DEVFAM_CORRECT"
            target = repo.target(task, "arm", "tomont")

            nonzero = gate.evaluate_plan_only_target(
                target,
                repo=repo.root,
                frozen_json=repo.frozen,
                runner=lambda argv, cwd, env: completed(
                    argv,
                    rc=1,
                    stdout=plan_stdout(arch="arm", task=task, op="tomont", route="forward-mont"),
                    stderr="refused\n",
                ),
            )
            self.assertFalse(nonzero["ok"])
            self.assertEqual(nonzero["reason"], "jail-rc=1")

            def writes_answer(argv, cwd, env):
                Path(argv[6]).write_text("answer\n", encoding="utf-8")
                return completed(
                    argv,
                    stdout=plan_stdout(arch="arm", task=task, op="tomont", route="forward-mont"),
                )

            wrote = gate.evaluate_plan_only_target(
                target,
                repo=repo.root,
                frozen_json=repo.frozen,
                runner=writes_answer,
            )
            self.assertFalse(wrote["ok"])
            self.assertTrue(wrote["answer_written"])
            self.assertEqual(wrote["reason"], "plan-only-wrote-answer")

            bad_summary = gate.evaluate_plan_only_target(
                target,
                repo=repo.root,
                frozen_json=repo.frozen,
                runner=lambda argv, cwd, env: completed(
                    argv,
                    stdout=(
                        "ROUTE_SELECTION basis=conclusion class=forward-mont\n"
                        f"PLAN_ONLY arch=arm task={task} op=tomont out=written\n"
                    ),
                ),
            )
            self.assertFalse(bad_summary["ok"])
            self.assertIn("plan-only-summary-mismatch", bad_summary["reason"])

    def test_unknown_op_and_frozen_emitter_mismatch_refuse_before_running(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = FakeRepo(Path(tmp))
            calls = []
            runner = lambda argv, cwd, env: calls.append(argv) or completed(argv)  # noqa: E731

            unknown = gate.evaluate_plan_only_target(
                repo.target("arm.bignum_unknown_devfam.UNKNOWN_DEVFAM_CORRECT", "arm", "unknown"),
                repo=repo.root,
                frozen_json=repo.frozen,
                runner=runner,
            )
            self.assertFalse(unknown["ok"])
            self.assertIn("no-preregistered-route-for-op", unknown["reason"])
            self.assertEqual(calls, [])

            repo.emitter.write_bytes(b"tampered")
            mismatch = gate.evaluate_plan_only_target(
                repo.target("arm.bignum_tomont_devfam.BIGNUM_TOMONT_DEVFAM_CORRECT", "arm", "tomont"),
                repo=repo.root,
                frozen_json=repo.frozen,
                runner=runner,
            )
            self.assertFalse(mismatch["ok"])
            self.assertIn("frozen-emitter-mismatch", mismatch["reason"])
            self.assertEqual(calls, [])

    def test_refusal_aborts_spend_and_leaves_target_in_active_reserve(self) -> None:
        apply_spend = load_apply_spend()
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            axis = root / "research/axis-a"
            axis.mkdir(parents=True, exist_ok=True)
            (root / "research/sealed/reserve3").mkdir(parents=True, exist_ok=True)
            for name in (
                "sealed-reserve-v1.json",
                "sealed-reserve-v1.json.ots",
                "sealed-reserve-v2.json",
                "sealed-reserve-v2.json.ots",
                "sealed-reserve-v3.json",
                "sealed-reserve-v3.json.ots",
            ):
                shutil.copy2(REPO / "research/axis-a" / name, axis / name)
            shutil.copy2(axis / "sealed-reserve-v3.json", axis / "sealed-reserve.json")
            shutil.copy2(
                REPO / "research/axis-a/sealed-reserve-spent-pre-reserve3.json",
                axis / "sealed-reserve-spent.json",
            )
            shutil.copy2(
                REPO / "research/sealed/reserve3/preregistration.json",
                root / "research/sealed/reserve3/preregistration.json",
            )

            active_before = (axis / "sealed-reserve.json").read_bytes()
            spent_before = (axis / "sealed-reserve-spent.json").read_bytes()
            snapshot_path = axis / "sealed-reserve-spent-pre-reserve3.json"

            def refusing_gate(prereg_path, gate_root):
                raise gate.PlanGateRefused("route-mismatch: injected test refusal")

            with self.assertRaises(gate.PlanGateRefused):
                apply_spend.apply_spend(root, gate=refusing_gate)

            self.assertEqual((axis / "sealed-reserve.json").read_bytes(), active_before)
            self.assertEqual((axis / "sealed-reserve-spent.json").read_bytes(), spent_before)
            self.assertFalse(snapshot_path.exists())
            active_doc = json.loads(active_before.decode("utf-8"))
            spent_doc = json.loads(spent_before.decode("utf-8"))
            self.assertIn(apply_spend.TARGET, active_doc["tasks"])
            self.assertEqual(active_doc["size"], 33)
            self.assertNotIn(apply_spend.TARGET, spent_doc["spent"])

            # `--check-only` with an approving gate also writes nothing.
            summary = apply_spend.apply_spend(
                root,
                gate=lambda prereg_path, gate_root: {"ok": True, "results": []},
                check_only=True,
            )
            self.assertTrue(summary["plan_gate_ok"])
            self.assertFalse(summary["wrote"])
            self.assertEqual((axis / "sealed-reserve.json").read_bytes(), active_before)
            self.assertEqual((axis / "sealed-reserve-spent.json").read_bytes(), spent_before)
            self.assertFalse(snapshot_path.exists())

            # With approval the existing spend transition still works on the fixture.
            written = apply_spend.apply_spend(
                root, gate=lambda prereg_path, gate_root: {"ok": True, "results": []}
            )
            self.assertTrue(written["wrote"])
            active_after = json.loads((axis / "sealed-reserve.json").read_text(encoding="utf-8"))
            spent_after = json.loads((axis / "sealed-reserve-spent.json").read_text(encoding="utf-8"))
            self.assertEqual(active_after["size"], 32)
            self.assertNotIn(apply_spend.TARGET, active_after["tasks"])
            self.assertIn(apply_spend.TARGET, spent_after["spent"])
            self.assertTrue(snapshot_path.is_file())

    def test_jail_script_exposes_plan_only_and_route_support_sources(self) -> None:
        text = (REPO / "tools/sealed_jail.sh").read_text(encoding="utf-8")
        self.assertIn("--plan-only", text)
        self.assertIn("tools/bridge_fwd_mont.ml", text)
        self.assertIn("tools/bridge_cmul.ml", text)

    def test_real_public_tomont_plan_only_gate_if_release_emitter_present(self) -> None:
        emitter = REPO / "target/release/emit"
        if not emitter.is_file() or shutil.which("bwrap") is None:
            self.skipTest("release emitter or bubblewrap unavailable")
        report = gate.evaluate_preregistration_gate(
            REPO / "research/sealed/reserve3/preregistration.json",
            repo=REPO,
            frozen_json=REPO / "research/sealed/frozen.json",
        )
        self.assertTrue(report["ok"], report)
        self.assertEqual(len(report["results"]), 1)
        result = report["results"][0]
        self.assertEqual(result["expected_route"], "forward-mont")
        self.assertEqual(result["observed_route"], "forward-mont")
        self.assertFalse(result["answer_written"])
        self.assertEqual(result["workdir_entries"], [])


if __name__ == "__main__":
    unittest.main()
