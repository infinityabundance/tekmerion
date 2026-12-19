#!/usr/bin/env python3
"""Tests for tools/math_state_snapshot.py (T11.118.10).

Standard library only.  No network, HOL, kernel build or human proof file is
opened.  The fixture kernel fingerprint is explicitly synthetic; the tests
exercise the snapshot trust fence, content-addressed immutable layers,
branch/rollback/diff/merge with assumption/dependency checks, proof-carrying
deterministic replay, tier policy, periodic cold-vs-restored firing control and
adversarial isolation/tamper refusals.

Run:
    python3 -m unittest tests.test_math_state_snapshot -v
"""

from __future__ import annotations

import copy
import hashlib
import importlib.util
import json
import os
import shutil
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TOOL = REPO / "tools" / "math_state_snapshot.py"


def load_tool():
    spec = importlib.util.spec_from_file_location("math_state_snapshot_tool", TOOL)
    module = importlib.util.module_from_spec(spec)
    assert spec is not None and spec.loader is not None
    sys.modules["math_state_snapshot_tool"] = module
    spec.loader.exec_module(module)
    return module


ms = load_tool()


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def write_readonly(path: Path, data: bytes) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    if path.exists():
        os.chmod(path, 0o644)
    path.write_bytes(data)
    os.chmod(path, 0o444)


class SnapshotTestBase(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = Path(tempfile.mkdtemp(prefix="mathsnap-test-"))
        self.addCleanup(lambda: shutil.rmtree(self.tmp, ignore_errors=True))
        self.store = ms.SnapshotStore(self.tmp / "store")
        self.witness, self.layers = ms.make_demo_fixture(
            self.store, entries_per_layer=3
        )
        self.fp = self.witness["kernel_fingerprint"]
        self.semantic_context = copy.deepcopy(ms.DEMO_SEMANTIC_CONTEXT)
        self.knowledge_policy = copy.deepcopy(ms.DEMO_KNOWLEDGE_POLICY_DEVELOPMENT)
        self.tier_scope = {
            "tier": "development",
            "trusted_run_id": "run-dev-1",
            "store_scope": "persisted",
            "task_id": "task-dev",
            "worker_id": "worker-dev",
        }
        self.assumptions, self.dependencies = ms.demo_assumptions_and_dependencies()
        self.scratch_parent = self.tmp / "scratch"

    def witness_for(self, layers, assumptions, dependencies):
        witness = copy.deepcopy(self.witness)
        witness["state_digest"] = ms.initial_state_digest(
            layers, assumptions, dependencies
        )
        return witness

    def create(self, **overrides):
        kwargs = {
            "layers": copy.deepcopy(self.layers),
            "semantic_context": copy.deepcopy(self.semantic_context),
            "knowledge_policy": copy.deepcopy(self.knowledge_policy),
            "tier_scope": copy.deepcopy(self.tier_scope),
            "assumptions": copy.deepcopy(self.assumptions),
            "dependencies": copy.deepcopy(self.dependencies),
        }
        kwargs.update(overrides)
        if "witness" not in overrides:
            kwargs["witness"] = self.witness_for(
                kwargs["layers"], kwargs["assumptions"], kwargs["dependencies"]
            )
        return self.store.create_snapshot(**kwargs)

    def restore(self, digest, **overrides):
        kwargs = {
            "current_kernel_fingerprint": copy.deepcopy(self.fp),
            "semantic_context": copy.deepcopy(self.semantic_context),
            "knowledge_policy": copy.deepcopy(self.knowledge_policy),
            "tier": "development",
            "trusted_run_id": "run-dev-1",
            "task_id": "task-dev",
            "worker_id": "worker-dev",
            "isolation": {
                "env": {},
                "scratch_parent": str(self.scratch_parent),
            },
        }
        kwargs.update(overrides)
        return self.store.restore(digest, **kwargs)

    def seal_scope(
        self,
        tier: str = "sealed",
        *,
        run_id: str = "run-1",
        task_id: str = "task-sealed",
        worker_id: str = "worker-1",
        store_scope: str = "ephemeral-same-run",
    ):
        return {
            "tier": tier,
            "trusted_run_id": run_id,
            "store_scope": store_scope,
            "task_id": task_id,
            "worker_id": worker_id,
        }

    def base_with_requires(self):
        layers = copy.deepcopy(self.layers)
        layers["construction"]["requires"] = {
            "assumptions": ["A"],
            "dependencies": ["D"],
        }
        assumptions = [ms.assumption_entry("A", {"assumption": "A"})]
        dependencies = [ms.dependency_entry("D", {"dependency": "D"})]
        return layers, assumptions, dependencies


class PolicyAndCreationTests(SnapshotTestBase):
    def test_policy_layers_and_committed_image_pins(self) -> None:
        self.assertEqual(
            self.store.layers,
            [
                "foundational",
                "semantic",
                "structural",
                "relational",
                "algebraic",
                "dsfb",
                "mathematical-knowledge",
                "construction",
                "adjudication",
            ],
        )
        self.assertEqual(len(self.store.prohibited.theorem_names), 118)
        for arch in ("arm", "x86"):
            pins = self.store.image_pins(arch)
            self.assertEqual(len(pins["manifest_sha256"]), 64)
            self.assertEqual(len(pins["image_freeze_digest"]), 64)
        result = ms.validate_policy_cli()
        self.assertTrue(result["ok"])
        self.assertEqual(result["layer_count"], 9)
        self.assertIn("sealed", result["tiers"])
        self.assertEqual(result["prohibited_theorem_names"], 118)

    def test_create_content_addressed_immutable_layers(self) -> None:
        made = self.create()
        digest = made["snapshot_digest"]
        manifest = made["manifest"]
        self.assertEqual(digest, sha256_bytes(ms.canonical_json_bytes(manifest)))
        snap_file = self.tmp / "store" / "snapshots" / f"{digest}.json"
        self.assertTrue(snap_file.is_file())
        self.assertEqual(stat.S_IMODE(snap_file.stat().st_mode), 0o444)
        transition_file = self.tmp / "store" / "transitions" / f"{digest}.json"
        self.assertTrue(transition_file.is_file())
        self.assertEqual(stat.S_IMODE(transition_file.stat().st_mode), 0o444)
        self.assertEqual(len(list((self.tmp / "store" / "objects").glob("*.json"))), 9)
        verified = self.store.verify_snapshot(digest)
        self.assertEqual(verified["chain_length"], 1)
        self.assertEqual(
            verified["layers"]["foundational"]["entries"]["kernel_fingerprint"], self.fp
        )
        self.assertEqual(verified["manifest"]["creation"]["source"], "kernel_replay")
        self.assertEqual(
            verified["manifest"]["creation"]["image_freeze_digest"],
            self.store.image_pins("arm")["image_freeze_digest"],
        )

    def test_creation_refuses_development_session_deletion_and_target_flags(self) -> None:
        for flag in (
            "development_session_deletion",
            "target_specific_knowledge",
            "prohibited_knowledge_included",
        ):
            witness = copy.deepcopy(self.witness)
            witness[flag] = True
            with self.assertRaises(ms.SnapshotRefusal) as ctx:
                self.create(witness=witness)
            self.assertIn(
                ctx.exception.reason,
                {"creation-witness-flag", "prohibited-creation-flag"},
            )
        layers = copy.deepcopy(self.layers)
        layers["adjudication"]["entries"]["development_session_deletion"] = True
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.create(layers=layers)
        self.assertEqual(ctx.exception.reason, "prohibited-creation-flag")
        layers = copy.deepcopy(self.layers)
        layers["construction"]["entries"]["target_specific_proofs"] = True
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.create(layers=layers)
        self.assertEqual(ctx.exception.reason, "prohibited-creation-flag")

    def test_creation_refuses_prohibited_theorem_names_and_tokens(self) -> None:
        for payload, reasons in (
            ("DEV_B64_EQ", {"prohibited-theorem-name"}),
            ("Mont_help", {"prohibited-module-name"}),
            ("dev_moduli.ml", {"prohibited-module-name", "prohibited-file-name"}),
            ("Marshal.from_string", {"prohibited-token"}),
            (
                "TEKMERION_PRELOADED_IMAGE_MARKER_V1",
                {"prohibited-token", "prohibited-file-name"},
            ),
        ):
            layers = copy.deepcopy(self.layers)
            layers["mathematical-knowledge"]["entries"]["bad"] = payload
            with self.assertRaises(ms.SnapshotRefusal) as ctx:
                self.create(layers=layers)
            self.assertIn(ctx.exception.reason, reasons, payload)
        witness = copy.deepcopy(self.witness)
        witness["note"] = "prohibited theorem DEV_B64_EQ"
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.create(witness=witness)
        self.assertEqual(ctx.exception.reason, "prohibited-theorem-name")

    def test_creation_refuses_wrong_image_pins_source_and_build_inputs(self) -> None:
        witness = copy.deepcopy(self.witness)
        witness["manifest_sha256"] = "0" * 64
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.create(witness=witness)
        self.assertEqual(ctx.exception.reason, "creation-image-pin-mismatch")
        witness = copy.deepcopy(self.witness)
        witness["image_freeze_digest"] = "0" * 64
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.create(witness=witness)
        self.assertEqual(ctx.exception.reason, "creation-image-pin-mismatch")
        witness = copy.deepcopy(self.witness)
        witness["build_inputs"]["toolchain"] = "tampered"
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.create(witness=witness)
        self.assertEqual(ctx.exception.reason, "creation-build-inputs-digest-mismatch")
        witness = copy.deepcopy(self.witness)
        witness["build_inputs"]["toolchain"] = "tampered"
        witness["build_inputs_digest"] = sha256_bytes(
            ms.canonical_json_bytes(witness["build_inputs"])
        )
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.create(witness=witness)
        self.assertEqual(ctx.exception.reason, "creation-build-inputs-pin-mismatch")
        witness = copy.deepcopy(self.witness)
        witness["source"] = "development_session"
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.create(witness=witness)
        self.assertEqual(ctx.exception.reason, "creation-source-refused")
        witness = copy.deepcopy(self.witness)
        witness["protocol"] = "forged"
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.create(witness=witness)
        self.assertEqual(ctx.exception.reason, "creation-witness-protocol")

    def test_creation_requires_kernel_fingerprint_and_state_digest_binding(self) -> None:
        layers = copy.deepcopy(self.layers)
        del layers["foundational"]["entries"]["kernel_fingerprint"]
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.create(layers=layers)
        self.assertEqual(ctx.exception.reason, "foundational-fingerprint-missing")
        layers = copy.deepcopy(self.layers)
        layers["foundational"]["entries"]["kernel_fingerprint"]["constants"] += 1
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.create(layers=layers)
        self.assertEqual(ctx.exception.reason, "foundational-fingerprint-mismatch")
        witness = copy.deepcopy(self.witness)
        witness["kernel_fingerprint"]["axioms_sha256"] = "not-hex"
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.create(witness=witness)
        self.assertEqual(ctx.exception.reason, "kernel-fingerprint-digest")
        witness = copy.deepcopy(self.witness)
        witness["state_digest"] = "0" * 64
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.create(witness=witness)
        self.assertEqual(ctx.exception.reason, "creation-state-digest-mismatch")

    def test_creation_requires_approved_witness_and_layer_requires_declarations(self) -> None:
        witness = copy.deepcopy(self.witness)
        witness["source"] = "approved_deterministic_build"
        made = self.create(witness=witness)
        self.assertEqual(made["manifest"]["creation"]["source"], "approved_deterministic_build")
        layers, assumptions, dependencies = self.base_with_requires()
        made = self.create(
            layers=layers, assumptions=assumptions, dependencies=dependencies
        )
        self.assertEqual(made["manifest"]["assumptions"], assumptions)
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.create(layers=layers, assumptions=assumptions, dependencies=[])
        self.assertEqual(ctx.exception.reason, "layer-requires-missing-dependency")
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.create(layers=layers, assumptions=[], dependencies=dependencies)
        self.assertEqual(ctx.exception.reason, "layer-requires-missing-assumption")


class RestoreAndTamperTests(SnapshotTestBase):
    def test_restore_verifies_and_records_kernel_fingerprint(self) -> None:
        digest = self.create()["snapshot_digest"]
        seen = {}

        def obligation(verdict):
            seen.update(verdict)
            self.assertEqual(
                verdict["kernel_fingerprint"], self.fp
            )
            self.assertEqual(
                verdict["definitions_table_digest"],
                self.fp["definitions_table_digest"],
            )
            self.assertTrue(verdict["kernel_fingerprint_verified_before_obligation"])
            self.assertTrue(verdict["parent_state_unchanged"])

        out_path = self.tmp / "verdict.json"
        verdict = self.restore(digest, obligation=obligation, write_verdict=out_path)
        self.assertEqual(verdict["status"], "restored")
        self.assertTrue(verdict["obligation_started"])
        self.assertEqual(verdict["kernel_fingerprint"], self.fp)
        self.assertEqual(verdict["definitions_table_digest"], self.fp["definitions_table_digest"])
        self.assertEqual(seen["snapshot_digest"], digest)
        written = json.loads(out_path.read_text(encoding="utf-8"))
        self.assertEqual(written["kernel_fingerprint"], self.fp)
        self.assertEqual(written["snapshot_digest"], digest)
        self.assertEqual(verdict["isolation"]["environment"], "clean")
        self.assertTrue(verdict["isolation"]["scratch"])

    def test_restore_refuses_kernel_fingerprint_mismatch_before_obligation(self) -> None:
        digest = self.create()["snapshot_digest"]
        called = {"n": 0}

        def obligation(_verdict):
            called["n"] += 1

        for field, delta in (
            ("constants", 1),
            ("axioms", 1),
            ("definitions", 1),
            ("constants_sha256", "0" * 64),
            ("axioms_sha256", "0" * 64),
            ("definitions_table_digest", "0" * 64),
        ):
            fp = copy.deepcopy(self.fp)
            if isinstance(fp[field], int):
                fp[field] += delta
            else:
                fp[field] = delta
            with self.assertRaises(ms.SnapshotRefusal) as ctx:
                self.restore(
                    digest,
                    current_kernel_fingerprint=fp,
                    obligation=obligation,
                )
            self.assertEqual(ctx.exception.reason, "kernel-fingerprint-mismatch")
            self.assertEqual(called["n"], 0)

    def test_restore_refuses_modified_snapshot_layer_manifest_and_transition(self) -> None:
        made = self.create()
        digest = made["snapshot_digest"]
        # Tamper snapshot bytes.
        snap_file = self.tmp / "store" / "snapshots" / f"{digest}.json"
        os.chmod(snap_file, 0o644)
        raw = snap_file.read_bytes()
        snap_file.write_bytes(raw + b" ")
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.restore(digest)
        self.assertIn(ctx.exception.reason, {"snapshot-writable", "snapshot-hash-mismatch"})
        # Restore readonly tampered bytes: hash mismatch.
        os.chmod(snap_file, 0o444)
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.restore(digest)
        self.assertEqual(ctx.exception.reason, "snapshot-hash-mismatch")
        # Restore the original bytes for the following transition checks.
        write_readonly(snap_file, raw)
        # Tamper a layer object in a fresh store.
        tmp2 = Path(tempfile.mkdtemp(prefix="mathsnap-test-tamper-", dir=str(self.tmp)))
        store2 = ms.SnapshotStore(tmp2 / "store")
        witness2, layers2 = ms.make_demo_fixture(store2, entries_per_layer=2)
        made2 = store2.create_snapshot(
            layers2,
            witness=witness2,
            semantic_context=self.semantic_context,
            knowledge_policy=self.knowledge_policy,
            tier_scope=self.tier_scope,
            assumptions=self.assumptions,
            dependencies=self.dependencies,
        )
        layer_digest = made2["layer_digests"]["semantic"]
        layer_file = tmp2 / "store" / "objects" / f"{layer_digest}.json"
        os.chmod(layer_file, 0o644)
        layer_file.write_bytes(layer_file.read_bytes() + b"\n")
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            store2.verify_snapshot(made2["snapshot_digest"])
        self.assertIn(ctx.exception.reason, {"layer-object-writable", "layer-object-hash-mismatch"})
        os.chmod(layer_file, 0o444)
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            store2.verify_snapshot(made2["snapshot_digest"])
        self.assertEqual(ctx.exception.reason, "layer-object-hash-mismatch")
        # Transition removal / writable / proof tamper.
        transition_file = self.tmp / "store" / "transitions" / f"{digest}.json"
        os.chmod(transition_file, 0o644)
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.restore(digest)
        self.assertEqual(ctx.exception.reason, "transition-writable")
        os.chmod(transition_file, 0o444)
        transition_file.unlink()
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.restore(digest)
        self.assertEqual(ctx.exception.reason, "transition-missing")

    def test_forged_snapshot_and_forged_witness_refused(self) -> None:
        made = self.create()
        digest = made["snapshot_digest"]
        manifest = copy.deepcopy(made["manifest"])
        # Forge a new root snapshot with changed semantic layer content while
        # keeping the trusted creation witness (state_digest binding catches it).
        old_digest = manifest["layers"]["semantic"]["digest"]
        content, _raw = self.store._load_layer_by_digest(old_digest, "semantic")
        content = copy.deepcopy(content)
        content["entries"]["forged"] = {"value": "changed"}
        raw = ms.canonical_json_bytes(content)
        new_layer_digest = sha256_bytes(raw)
        write_readonly(self.tmp / "store" / "objects" / f"{new_layer_digest}.json", raw)
        manifest["layers"]["semantic"] = {
            "digest": new_layer_digest,
            "schema": ms.LAYER_SCHEMA,
            "bytes": len(raw),
        }
        forged_digest = sha256_bytes(ms.canonical_json_bytes(manifest))
        write_readonly(
            self.tmp / "store" / "snapshots" / f"{forged_digest}.json",
            ms.canonical_json_bytes(manifest),
        )
        transition = {
            "protocol": ms.TRANSITION_PROTOCOL,
            "version": ms.TRANSITION_VERSION,
            "schema": ms.TRANSITION_SCHEMA,
            "kind": "create",
            "rule": "create-root/v1",
            "before": None,
            "inputs": [],
            "snapshot_digest": forged_digest,
        }
        write_readonly(
            self.tmp / "store" / "transitions" / f"{forged_digest}.json",
            ms.canonical_json_bytes(transition),
        )
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.restore(forged_digest)
        self.assertEqual(ctx.exception.reason, "creation-state-digest-mismatch")

        # Forge a snapshot with a modified witness image pin (witness_digest
        # and snapshot digest recomputed consistently) -> pinned image check.
        witness = copy.deepcopy(self.witness)
        witness["manifest_sha256"] = "f" * 64
        manifest2 = copy.deepcopy(made["manifest"])
        manifest2["creation"]["witness"] = witness
        manifest2["creation"]["manifest_sha256"] = witness["manifest_sha256"]
        manifest2["creation"]["witness_digest"] = sha256_bytes(
            ms.canonical_json_bytes(witness)
        )
        forged2 = sha256_bytes(ms.canonical_json_bytes(manifest2))
        write_readonly(
            self.tmp / "store" / "snapshots" / f"{forged2}.json",
            ms.canonical_json_bytes(manifest2),
        )
        transition2 = dict(transition)
        transition2["snapshot_digest"] = forged2
        write_readonly(
            self.tmp / "store" / "transitions" / f"{forged2}.json",
            ms.canonical_json_bytes(transition2),
        )
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.restore(forged2)
        self.assertEqual(ctx.exception.reason, "creation-image-pin-mismatch")
        # Forge a snapshot with a modified dependency declaration while keeping
        # the trusted witness -> the witness state_digest binding refuses it.
        manifest3 = copy.deepcopy(made["manifest"])
        deps = copy.deepcopy(manifest3["dependencies"])
        deps[0]["digest"] = "a" * 64
        manifest3["dependencies"] = deps
        forged3 = sha256_bytes(ms.canonical_json_bytes(manifest3))
        write_readonly(
            self.tmp / "store" / "snapshots" / f"{forged3}.json",
            ms.canonical_json_bytes(manifest3),
        )
        transition3 = dict(transition)
        transition3["snapshot_digest"] = forged3
        write_readonly(
            self.tmp / "store" / "transitions" / f"{forged3}.json",
            ms.canonical_json_bytes(transition3),
        )
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.restore(forged3)
        self.assertEqual(ctx.exception.reason, "creation-state-digest-mismatch")
        # Original snapshot still verifies (forgery did not corrupt it).
        self.assertEqual(self.restore(digest)["snapshot_digest"], digest)

    def test_restore_refuses_cross_policy_and_cross_task(self) -> None:
        digest = self.create()["snapshot_digest"]
        seen = {"n": 0}

        def obligation(_verdict):
            seen["n"] += 1

        policy = copy.deepcopy(self.knowledge_policy)
        policy["mode"] = "production"
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.restore(digest, knowledge_policy=policy, obligation=obligation)
        self.assertEqual(ctx.exception.reason, "knowledge-policy-mismatch")
        context = copy.deepcopy(self.semantic_context)
        context["id"] = "different-context"
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.restore(digest, semantic_context=context, obligation=obligation)
        self.assertEqual(ctx.exception.reason, "semantic-context-mismatch")
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.restore(digest, task_id="task-other", obligation=obligation)
        self.assertEqual(ctx.exception.reason, "cross-task-restore-refused")
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.restore(digest, tier="production", obligation=obligation)
        self.assertEqual(ctx.exception.reason, "tier-mismatch")
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.restore(digest, worker_id="worker-other", obligation=obligation)
        self.assertEqual(ctx.exception.reason, "cross-worker-restore-refused")
        self.assertEqual(seen["n"], 0)


class BranchRollbackDiffMergeTests(SnapshotTestBase):
    def test_branch_is_cheap_and_diff_reports_layer_changes(self) -> None:
        base = self.create()["snapshot_digest"]
        objects_before = {
            p.name for p in (self.tmp / "store" / "objects").glob("*.json")
        }
        parent_content = copy.deepcopy(
            self.store.verify_snapshot(base)["layers"]["construction"]
        )
        content = copy.deepcopy(parent_content)
        content["entries"]["new_fact"] = {"value": 42}
        branch = self.store.fork_snapshot(
            base, layer_changes={"construction": content}
        )
        branch_digest = branch["snapshot_digest"]
        branched = self.store.branch_snapshot(
            base, layer_changes={"construction": content}
        )
        self.assertEqual(branched["snapshot_digest"], branch_digest)
        objects_after = {
            p.name for p in (self.tmp / "store" / "objects").glob("*.json")
        }
        # Only one new layer object is written; other layers are shared.
        self.assertEqual(len(objects_after - objects_before), 1)
        self.assertEqual(
            self.store.verify_snapshot(branch_digest)["manifest"]["parent"], base
        )
        self.assertEqual(
            self.store.verify_snapshot(branch_digest)["manifest"]["layers"]["semantic"],
            self.store.verify_snapshot(base)["manifest"]["layers"]["semantic"],
        )
        diff = self.store.diff(base, branch_digest)
        self.assertEqual(diff["changed_layers"], ["construction"])
        self.assertTrue(diff["layers"]["semantic"]["status"] == "same")
        changed = diff["layers"]["construction"]["changes"]
        self.assertTrue(any("new_fact" in item["path"] for item in changed))
        self.assertTrue(diff["metadata_equal"]["semantic_context"])
        self.assertTrue(diff["assumptions"]["equal"])

    def test_branch_refuses_invalid_layer_and_missing_declarations(self) -> None:
        base = self.create()["snapshot_digest"]
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.store.branch_snapshot(base, layer_changes={})
        self.assertEqual(ctx.exception.reason, "branch-empty-changes")
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.store.branch_snapshot(base, layer_changes={"no-such-layer": {"a": 1}})
        self.assertEqual(ctx.exception.reason, "branch-layer-name")
        content = copy.deepcopy(
            self.store.verify_snapshot(base)["layers"]["construction"]
        )
        content["requires"] = {"assumptions": ["UNDECLARED"], "dependencies": []}
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.store.branch_snapshot(base, layer_changes={"construction": content})
        self.assertEqual(ctx.exception.reason, "layer-requires-missing-assumption")

    def test_rollback_and_ancestor_check(self) -> None:
        base = self.create()["snapshot_digest"]
        content = copy.deepcopy(
            self.store.verify_snapshot(base)["layers"]["construction"]
        )
        content["entries"]["temporary"] = {"value": True}
        branch = self.store.branch_snapshot(
            base, layer_changes={"construction": content}
        )["snapshot_digest"]
        rolled = self.store.rollback(branch, base)
        rolled_digest = rolled["snapshot_digest"]
        replayed = self.store.deterministic_replay(rolled_digest)
        self.assertEqual(replayed["manifest"]["parent"], branch)
        self.assertEqual(
            replayed["manifest"]["layers"], self.store.verify_snapshot(base)["manifest"]["layers"]
        )
        self.assertNotIn("temporary", replayed["layers"]["construction"]["entries"])
        self.assertEqual(len(replayed["replayed_snapshots"]), 3)
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.store.rollback(base, branch)
        self.assertEqual(ctx.exception.reason, "rollback-not-ancestor")

    def test_merge_disjoint_changes_and_requires(self) -> None:
        layers, assumptions, dependencies = self.base_with_requires()
        base = self.create(
            layers=layers, assumptions=assumptions, dependencies=dependencies
        )["snapshot_digest"]
        base_content = copy.deepcopy(
            self.store.verify_snapshot(base)["layers"]["construction"]
        )
        left_content = copy.deepcopy(base_content)
        left_content["entries"]["left_fact"] = {"value": "L"}
        right_content = copy.deepcopy(base_content)
        right_content["entries"]["right_fact"] = {"value": "R"}
        left = self.store.branch_snapshot(
            base,
            layer_changes={"construction": left_content},
            assumptions=assumptions,
            dependencies=dependencies,
        )["snapshot_digest"]
        right = self.store.branch_snapshot(
            base,
            layer_changes={"construction": right_content},
            assumptions=assumptions,
            dependencies=dependencies,
        )["snapshot_digest"]
        merged = self.store.merge(base, left, right)
        merged_digest = merged["snapshot_digest"]
        replayed = self.store.deterministic_replay(merged_digest)
        entries = replayed["layers"]["construction"]["entries"]
        self.assertEqual(entries["left_fact"], {"value": "L"})
        self.assertEqual(entries["right_fact"], {"value": "R"})
        self.assertEqual(replayed["manifest"]["assumptions"], assumptions)
        self.assertEqual(replayed["manifest"]["dependencies"], dependencies)
        self.assertEqual(replayed["sidecar"]["kind"], "merge")
        # Restore still verifies after merge.
        self.assertEqual(self.restore(merged_digest)["status"], "restored")

    def test_merge_conflicts_and_assumption_dependency_incompatibility(self) -> None:
        layers, assumptions, dependencies = self.base_with_requires()
        base = self.create(
            layers=layers, assumptions=assumptions, dependencies=dependencies
        )["snapshot_digest"]
        base_content = copy.deepcopy(
            self.store.verify_snapshot(base)["layers"]["construction"]
        )
        left_content = copy.deepcopy(base_content)
        left_content["entries"]["conflict"] = {"value": "L"}
        right_content = copy.deepcopy(base_content)
        right_content["entries"]["conflict"] = {"value": "R"}
        left = self.store.branch_snapshot(
            base,
            layer_changes={"construction": left_content},
            assumptions=assumptions,
            dependencies=dependencies,
        )["snapshot_digest"]
        right = self.store.branch_snapshot(
            base,
            layer_changes={"construction": right_content},
            assumptions=assumptions,
            dependencies=dependencies,
        )["snapshot_digest"]
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.store.merge(base, left, right)
        self.assertEqual(ctx.exception.reason, "merge-conflict")

        # Assumption conflict: same name, different digest on two branches.
        left_assumptions = assumptions + [
            ms.assumption_entry("X", {"version": 1})
        ]
        right_assumptions = assumptions + [
            ms.assumption_entry("X", {"version": 2})
        ]
        left2 = self.store.branch_snapshot(
            base,
            layer_changes={"construction": left_content},
            assumptions=left_assumptions,
            dependencies=dependencies,
        )["snapshot_digest"]
        right2 = self.store.branch_snapshot(
            base,
            layer_changes={"construction": right_content},
            assumptions=right_assumptions,
            dependencies=dependencies,
        )["snapshot_digest"]
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.store.merge(base, left2, right2)
        self.assertEqual(ctx.exception.reason, "merge-assumption-conflict")

        # Dependency conflict.
        left_deps = dependencies + [ms.dependency_entry("E", {"version": 1})]
        right_deps = dependencies + [ms.dependency_entry("E", {"version": 2})]
        left3 = self.store.branch_snapshot(
            base,
            layer_changes={"construction": left_content},
            assumptions=assumptions,
            dependencies=left_deps,
        )["snapshot_digest"]
        right3 = self.store.branch_snapshot(
            base,
            layer_changes={"construction": right_content},
            assumptions=assumptions,
            dependencies=right_deps,
        )["snapshot_digest"]
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.store.merge(base, left3, right3)
        self.assertEqual(ctx.exception.reason, "merge-dependency-conflict")

        # A branch that still requires dependency D but omits its declaration
        # is refused at branch creation.
        content_bad = copy.deepcopy(base_content)
        content_bad["requires"] = {"assumptions": ["A"], "dependencies": ["D"]}
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.store.branch_snapshot(
                base,
                layer_changes={"construction": content_bad},
                assumptions=assumptions,
                dependencies=[],
            )
        self.assertEqual(ctx.exception.reason, "layer-requires-missing-dependency")

        # Removing a layer requirement and its declaration on one side is
        # compatible and propagates through the three-way merge.
        removed_content = copy.deepcopy(base_content)
        removed_content["requires"] = {"assumptions": ["A"], "dependencies": []}
        removed_decl = [d for d in dependencies if d["id"] != "D"]
        left4 = self.store.branch_snapshot(
            base,
            layer_changes={"construction": removed_content},
            assumptions=assumptions,
            dependencies=removed_decl,
        )["snapshot_digest"]
        right4 = self.store.branch_snapshot(
            base,
            layer_changes={"construction": copy.deepcopy(base_content)},
            assumptions=assumptions,
            dependencies=dependencies,
        )["snapshot_digest"]
        merged4 = self.store.merge(base, left4, right4)
        restored4 = self.store.verify_snapshot(merged4["snapshot_digest"])
        self.assertEqual(
            restored4["layers"]["construction"]["requires"]["dependencies"], []
        )
        self.assertEqual(
            [d["id"] for d in restored4["manifest"]["dependencies"]], []
        )
        self.assertEqual(self.restore(merged4["snapshot_digest"])["status"], "restored")


class ReplayAndTransitionTests(SnapshotTestBase):
    def test_deterministic_replay_chain_and_tampered_transition(self) -> None:
        base = self.create()["snapshot_digest"]
        content = copy.deepcopy(
            self.store.verify_snapshot(base)["layers"]["construction"]
        )
        content["entries"]["branch"] = {"value": 1}
        branch = self.store.branch_snapshot(
            base, layer_changes={"construction": content}
        )["snapshot_digest"]
        left = branch
        right_content = copy.deepcopy(content)
        right_content["entries"]["right"] = {"value": 2}
        right = self.store.branch_snapshot(
            base, layer_changes={"construction": right_content}
        )["snapshot_digest"]
        merged = self.store.merge(base, left, right)["snapshot_digest"]
        replay1 = self.store.deterministic_replay(merged)
        replay2 = self.store.deterministic_replay(merged)
        self.assertEqual(
            replay1["manifest"], replay2["manifest"]
        )
        self.assertEqual(
            replay1["snapshot_digest"], merged
        )
        self.assertEqual(replay1["sidecar"]["kind"], "merge")
        self.assertEqual(len(replay1["replayed_snapshots"]), 4)
        # Two independent replays produce identical state digests.
        state1 = self.store.state_digest(merged, replay1["manifest"], replay1["layers"])
        state2 = self.store.state_digest(merged, replay2["manifest"], replay2["layers"])
        self.assertEqual(state1, state2)
        # Tamper the branch transition's layer_replaced digest.
        sidecar_file = self.tmp / "store" / "transitions" / f"{branch}.json"
        sidecar = json.loads(sidecar_file.read_text(encoding="utf-8"))
        sidecar["layer_replaced"]["construction"] = (
            self.store.verify_snapshot(base)["manifest"]["layers"]["construction"]["digest"]
        )
        write_readonly(sidecar_file, ms.canonical_json_bytes(sidecar))
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.store.verify_snapshot(branch)
        self.assertIn(
            ctx.exception.reason,
            {"branch-layer-mismatch", "branch-replay-mismatch"},
        )
        # Restore of the merge that descends from the tampered branch is also
        # refused (parent contamination).
        with self.assertRaises(ms.SnapshotRefusal):
            self.restore(merged)

    def test_parent_state_mutation_refused(self) -> None:
        digest = self.create()["snapshot_digest"]
        calls = {"n": 0}
        original = self.store._store_fingerprint
        seq = {"n": 0}

        def flapping_fingerprint():
            seq["n"] += 1
            return f"fingerprint-{seq['n']}"

        self.store._store_fingerprint = flapping_fingerprint
        try:
            with self.assertRaises(ms.SnapshotRefusal) as ctx:
                self.restore(
                    digest,
                    obligation=lambda _v: calls.__setitem__("n", calls["n"] + 1),
                )
        finally:
            self.store._store_fingerprint = original
        self.assertEqual(ctx.exception.reason, "parent-state-mutated")
        self.assertEqual(calls["n"], 0)
        self.assertEqual(self.restore(digest)["status"], "restored")


class TierAndFiringControlTests(SnapshotTestBase):
    def test_sealed_admitted_reserve_ephemeral_same_run_only(self) -> None:
        sealed_kp = copy.deepcopy(ms.DEMO_KNOWLEDGE_POLICY_SEALED)
        for tier in ("admitted", "reserve", "sealed"):
            scope = self.seal_scope(tier)
            with self.assertRaises(ms.SnapshotRefusal) as ctx:
                self.create(
                    knowledge_policy=sealed_kp,
                    tier_scope=dict(scope, store_scope="persisted"),
                )
            self.assertEqual(ctx.exception.reason, "persisted-snapshot-refused-for-tier")
            made = self.create(
                knowledge_policy=sealed_kp,
                tier_scope=scope,
            )
            digest = made["snapshot_digest"]
            verdict = self.store.restore(
                digest,
                current_kernel_fingerprint=self.fp,
                semantic_context=self.semantic_context,
                knowledge_policy=sealed_kp,
                tier=tier,
                trusted_run_id="run-1",
                task_id="task-sealed",
                worker_id="worker-1",
                isolation={"env": {}, "scratch_parent": str(self.scratch_parent)},
            )
            self.assertEqual(verdict["status"], "restored")
            # Different trusted run refuses the persisted earlier-run snapshot.
            with self.assertRaises(ms.SnapshotRefusal) as ctx:
                self.store.restore(
                    digest,
                    current_kernel_fingerprint=self.fp,
                    semantic_context=self.semantic_context,
                    knowledge_policy=sealed_kp,
                    tier=tier,
                    trusted_run_id="run-2",
                    task_id="task-sealed",
                    worker_id="worker-1",
                    isolation={"env": {}, "scratch_parent": str(self.scratch_parent)},
                )
            self.assertEqual(ctx.exception.reason, "earlier-run-snapshot-refused")
            # Cross-task and cross-worker refused.
            with self.assertRaises(ms.SnapshotRefusal) as ctx:
                self.store.restore(
                    digest,
                    current_kernel_fingerprint=self.fp,
                    semantic_context=self.semantic_context,
                    knowledge_policy=sealed_kp,
                    tier=tier,
                    trusted_run_id="run-1",
                    task_id="task-other",
                    worker_id="worker-1",
                    isolation={"env": {}, "scratch_parent": str(self.scratch_parent)},
                )
            self.assertEqual(ctx.exception.reason, "cross-task-restore-refused")
            with self.assertRaises(ms.SnapshotRefusal) as ctx:
                self.store.restore(
                    digest,
                    current_kernel_fingerprint=self.fp,
                    semantic_context=self.semantic_context,
                    knowledge_policy=sealed_kp,
                    tier=tier,
                    trusted_run_id="run-1",
                    task_id="task-sealed",
                    worker_id="worker-other",
                    isolation={"env": {}, "scratch_parent": str(self.scratch_parent)},
                )
            self.assertEqual(ctx.exception.reason, "cross-worker-restore-refused")
            # Tier mismatch refused.
            other_tier = "reserve" if tier != "reserve" else "sealed"
            with self.assertRaises(ms.SnapshotRefusal) as ctx:
                self.store.restore(
                    digest,
                    current_kernel_fingerprint=self.fp,
                    semantic_context=self.semantic_context,
                    knowledge_policy=sealed_kp,
                    tier=other_tier,
                    trusted_run_id="run-1",
                    task_id="task-sealed",
                    worker_id="worker-1",
                    isolation={"env": {}, "scratch_parent": str(self.scratch_parent)},
                )
            self.assertEqual(ctx.exception.reason, "tier-mismatch")

    def test_development_persisted_snapshot_refused_in_sealed_tier(self) -> None:
        digest = self.create()["snapshot_digest"]
        # A development persisted snapshot cannot be restored as sealed
        # (cross-policy / tier); the same is true with a sealed policy because
        # the snapshot's bound policy does not match.
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.store.restore(
                digest,
                current_kernel_fingerprint=self.fp,
                semantic_context=self.semantic_context,
                knowledge_policy=ms.DEMO_KNOWLEDGE_POLICY_SEALED,
                tier="sealed",
                trusted_run_id="run-1",
                task_id="task-dev",
                worker_id="worker-dev",
                isolation={"env": {}, "scratch_parent": str(self.scratch_parent)},
            )
        self.assertEqual(ctx.exception.reason, "tier-mismatch")

    def test_cold_replay_allowed_and_persisted_snapshot_used_false(self) -> None:
        seen = {}
        verdict = self.restore(
            None,
            cold_replay=True,
            tier="sealed",
            knowledge_policy=ms.DEMO_KNOWLEDGE_POLICY_SEALED,
            task_id="task-sealed",
            worker_id="worker-1",
            obligation=lambda v: seen.update(v),
        )
        self.assertEqual(verdict["status"], "cold_replay")
        self.assertFalse(verdict["persisted_snapshot_used"])
        self.assertTrue(verdict["obligation_started"])
        self.assertEqual(seen["status"], "cold_replay")
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.restore(
                None,
                cold_replay=False,
                tier="sealed",
                knowledge_policy=ms.DEMO_KNOWLEDGE_POLICY_SEALED,
                task_id="task-sealed",
                worker_id="worker-1",
            )
        self.assertEqual(ctx.exception.reason, "cold-replay-required")

    def test_firing_control_periodic_and_fail_closed(self) -> None:
        digest = self.create()["snapshot_digest"]
        control = ms.FiringControl(interval=2)
        first = self.restore(digest, firing_control=control)
        self.assertFalse(first["firing_control"]["fired"])
        second = self.restore(digest, firing_control=control)
        self.assertTrue(second["firing_control"]["fired"])
        self.assertTrue(second["firing_control"]["match"])
        self.assertEqual(
            second["firing_control"]["restored_state_digest"],
            second["firing_control"]["cold_state_digest"],
        )
        third = self.restore(digest, firing_control=control)
        self.assertFalse(third["firing_control"]["fired"])
        # Injected cold-vs-restored mismatch fails closed before obligation.
        calls = {"n": 0}

        def bad_cold(_store, _digest):
            state = self.store.cold_replay_state(digest)
            state["kernel_fingerprint"] = dict(
                state["kernel_fingerprint"], constants=999
            )
            return state

        bad = ms.FiringControl(interval=1, cold_provider=bad_cold)
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.restore(
                digest,
                firing_control=bad,
                obligation=lambda _v: calls.__setitem__("n", calls["n"] + 1),
            )
        self.assertEqual(ctx.exception.reason, "firing-control-mismatch")
        self.assertTrue(bad.failed_closed)
        self.assertEqual(calls["n"], 0)
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.restore(digest, firing_control=bad)
        self.assertEqual(ctx.exception.reason, "firing-control-failed-closed")
        # Cold provider exception also fails closed.
        def broken_cold(_store, _digest):
            raise RuntimeError("cold replay unavailable")

        broken = ms.FiringControl(interval=1, cold_provider=broken_cold)
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.restore(digest, firing_control=broken)
        self.assertEqual(ctx.exception.reason, "firing-control-cold-failed")
        self.assertTrue(broken.failed_closed)


class IsolationAndAdversarialTests(SnapshotTestBase):
    def test_environment_prohibitions(self) -> None:
        digest = self.create()["snapshot_digest"]
        calls = {"n": 0}
        for env, reason in (
            ({"LD_PRELOAD": "/tmp/x.so"}, "prohibited-env"),
            ({"TEKMERION_PRELOADED_IMAGE": "1"}, "prohibited-env"),
            ({"SAFE": "value Marshal.from_string"}, "prohibited-env-value-token"),
            ({"SAFE": "new_axiom"}, "prohibited-env-value-token"),
            ({"SAFE": "mont_help.image"}, "prohibited-env-value-token"),
        ):
            with self.assertRaises(ms.SnapshotRefusal) as ctx:
                self.restore(
                    digest,
                    isolation={
                        "env": env,
                        "scratch_parent": str(self.scratch_parent),
                    },
                    obligation=lambda _v: calls.__setitem__("n", calls["n"] + 1),
                )
            self.assertEqual(ctx.exception.reason, reason)
        self.assertEqual(calls["n"], 0)

    def test_inherited_fd_refused_and_os_fd_detection(self) -> None:
        digest = self.create()["snapshot_digest"]
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.restore(
                digest,
                isolation={
                    "env": {},
                    "inherited_fds": [0, 1, 2, 9],
                    "scratch_parent": str(self.scratch_parent),
                },
            )
        self.assertEqual(ctx.exception.reason, "inherited-fd")
        verdict = self.restore(
            digest,
            isolation={
                "env": {},
                "inherited_fds": [0, 1, 2],
                "scratch_parent": str(self.scratch_parent),
            },
        )
        self.assertEqual(verdict["isolation"]["inherited_fds_check"], "passed")
        # OS-level check in a clean subprocess: close_fds=True gives only
        # 0,1,2; passing an extra pipe fd must be refused by the same checker.
        code = (
            "import importlib.util,sys\n"
            f"spec=importlib.util.spec_from_file_location('m',{str(TOOL)!r})\n"
            "m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)\n"
            "try:\n"
            "    m.check_open_fd_set(m.detect_open_fds())\n"
            "    print('fds_clean:', m.detect_open_fds())\n"
            "except m.SnapshotRefusal as exc:\n"
            "    print('REFUSED reason=' + exc.reason, file=sys.stderr)\n"
            "    raise SystemExit(3)\n"
        )
        clean = subprocess.run(
            [sys.executable, "-c", code],
            capture_output=True,
            text=True,
            close_fds=True,
            timeout=30,
        )
        self.assertEqual(clean.returncode, 0, clean.stderr)
        self.assertIn("fds_clean: [0, 1, 2]", clean.stdout)
        read_fd, write_fd = os.pipe()
        try:
            inherited = subprocess.run(
                [sys.executable, "-c", code],
                capture_output=True,
                text=True,
                close_fds=True,
                pass_fds=(read_fd,),
                timeout=30,
            )
        finally:
            os.close(read_fd)
            os.close(write_fd)
        self.assertEqual(inherited.returncode, 3)
        self.assertIn("inherited-fd", inherited.stderr)

    def test_temp_directory_isolation(self) -> None:
        digest = self.create()["snapshot_digest"]
        # Non-0700 scratch dir.
        bad_mode = self.tmp / "bad_mode"
        bad_mode.mkdir(mode=0o755)
        os.chmod(bad_mode, 0o755)
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.restore(
                digest,
                isolation={
                    "env": {},
                    "scratch_dir": str(bad_mode),
                    "scratch_parent": str(self.scratch_parent),
                },
            )
        self.assertEqual(ctx.exception.reason, "scratch-not-0700")
        # Non-empty scratch dir.
        nonempty = self.tmp / "nonempty"
        nonempty.mkdir(mode=0o700)
        (nonempty / "stale").write_text("x", encoding="utf-8")
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.restore(
                digest,
                isolation={
                    "env": {},
                    "scratch_dir": str(nonempty),
                    "scratch_parent": str(self.scratch_parent),
                },
            )
        self.assertEqual(ctx.exception.reason, "scratch-not-fresh")
        # Symlink scratch dir.
        link = self.tmp / "scratch-link"
        os.symlink(str(bad_mode), link)
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.restore(
                digest,
                isolation={
                    "env": {},
                    "scratch_dir": str(link),
                    "scratch_parent": str(self.scratch_parent),
                },
            )
        self.assertEqual(ctx.exception.reason, "scratch-symlink")
        # Scratch directory inside a frozen image path.
        frozen = self.tmp / "frozen_image"
        frozen.mkdir(mode=0o700)
        inside = frozen / "scratch"
        inside.mkdir(mode=0o700)
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.restore(
                digest,
                isolation={
                    "env": {},
                    "scratch_dir": str(inside),
                    "frozen_image_paths": [str(frozen)],
                    "scratch_parent": str(self.scratch_parent),
                },
            )
        self.assertEqual(ctx.exception.reason, "scratch-inside-frozen-image")
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.restore(
                digest,
                isolation={
                    "env": {},
                    "frozen_image_paths": [str(frozen)],
                    "scratch_parent": str(frozen),
                },
            )
        self.assertEqual(ctx.exception.reason, "temp-inside-frozen-image")
        # Shared temp dir with a different worker is refused.
        active = ms.create_fresh_scratch(
            self.tmp, worker_id="worker-1", frozen_paths=[]
        )
        try:
            with self.assertRaises(ms.SnapshotRefusal) as ctx:
                self.restore(
                    digest,
                    isolation={
                        "env": {},
                        "scratch_dir": str(active),
                        "scratch_parent": str(self.scratch_parent),
                    },
                )
            self.assertEqual(ctx.exception.reason, "shared-temp-dir")
        finally:
            ms.purge_scratch(active, worker_id="worker-1")

    def test_worker_and_task_isolation_and_cross_run_development(self) -> None:
        digest = self.create()["snapshot_digest"]
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.restore(digest, worker_id="worker-other")
        self.assertEqual(ctx.exception.reason, "cross-worker-restore-refused")
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.restore(digest, trusted_run_id="run-other")
        self.assertEqual(ctx.exception.reason, "earlier-run-snapshot-refused")
        with self.assertRaises(ms.SnapshotRefusal) as ctx:
            self.restore(digest, task_id=None)
        self.assertEqual(ctx.exception.reason, "cross-task-restore-refused")

    def test_no_human_proof_paths_referenced_and_exposure_log_zero(self) -> None:
        source = TOOL.read_text(encoding="utf-8")
        for forbidden in (
            ".bench/s2n-bignum/",
            "/proofs",
            ".bench/ml_files",
            ".bench/toplevel-thms",
        ):
            self.assertNotIn(forbidden, source)
        log_path = REPO / "research/axis-a/proof-consultations.jsonl"
        if log_path.exists():
            self.assertEqual(len(log_path.read_text(encoding="utf-8").splitlines()), 0)


class BenchmarkTests(SnapshotTestBase):
    def test_benchmark_schema_measurements_and_honest_scope(self) -> None:
        workdir = self.tmp / "bench"
        report = ms.run_benchmark(workdir, iterations=3, entries_per_layer=2)
        self.assertEqual(report["schema"], ms.BENCH_SCHEMA)
        self.assertEqual(report["fixture"]["layers"], 9)
        self.assertEqual(
            report["fixture"]["kernel_fingerprint_origin"],
            "synthetic-prototype-fixture-not-a-hol-kernel-run",
        )
        timings = report["timings_ms"]
        for key in (
            "restore_full_fence",
            "store_startup:image_pin_verify",
            "cold_rebuild_create",
            "branch",
            "diff",
            "merge",
            "deterministic_replay",
            "verify_snapshot",
        ):
            self.assertGreater(timings[key]["median_ms"], 0.0)
            self.assertEqual(timings[key]["iterations"], 3 if key != "merge" else 3)
        overhead = report["restoration_overhead"]
        self.assertGreater(overhead["cold_vs_restored_speedup_multiplier"], 0.0)
        self.assertGreater(overhead["restore_over_cold_ratio"], 0.0)
        self.assertTrue(report["firing_control"]["match"])
        scope = report["honest_scope"]
        self.assertFalse(scope["hol_kernel_speedup_claimed"])
        self.assertFalse(scope["coverage_reserve_admission_claimed"])
        self.assertFalse(scope["kernel_state_serialization_implemented"])
        self.assertTrue(scope["kernel_fingerprint_is_synthetic_fixture"])
        summary = report["restore_verdict_summary"]
        self.assertEqual(summary["status"], "restored")
        self.assertEqual(summary["kernel_fingerprint"], self.fp)
        self.assertTrue(summary["parent_state_unchanged"])
        self.assertTrue(summary["kernel_fingerprint_verified_before_obligation"])


if __name__ == "__main__":
    unittest.main()
