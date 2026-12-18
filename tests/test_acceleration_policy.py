#!/usr/bin/env python3
"""Adversarial contamination and policy tests for T11.116.10.

These tests are deterministic and do not run HOL Light or the fork server.
They exercise the machine-readable sealed-safe acceleration policy, the
validator/checker and the existing cache, manifest, trust-guard and isolation
boundaries for all listed attacks:

* prohibited theorem names;
* poisoned caches;
* modified image manifests;
* inherited file descriptors;
* shared temp directories;
* environment variables;
* cross-worker communication;
* cross-task cache entries;
* Mont_help/preloaded image;
* sealed cache hits without valid provenance.

They also run a cached-vs-uncached firing-control sample over committed fixture
objects and compare it with the committed XCII.724 report rows.
"""

from __future__ import annotations

import copy
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TOOLS = REPO / "tools"
sys.path.insert(0, str(TOOLS))

import acceleration_policy as ap  # type: ignore
import instruction_sim_cache as isc  # type: ignore
import lemma_cache as lc  # type: ignore
import library_trust_guard as guard  # type: ignore
import sealed_clean_capture as scc  # type: ignore


def hexd(label: str) -> str:
    return hashlib.sha256(label.encode("utf-8")).hexdigest()


def sim_context(seed: str = "1") -> isc.CacheContext:
    return isc.CacheContext(
        semantics_digest=hexd(f"semantics-{seed}"),
        decoder_digest=hexd(f"decoder-{seed}"),
        environment_digest=hexd(f"environment-{seed}"),
        algorithm_digest=hexd(f"algorithm-{seed}"),
    )


def lemma_context(seed: str = "1") -> lc.LemmaContext:
    return lc.LemmaContext(
        semantics_digest=hexd(f"semantics-{seed}"),
        type_context_digest=hexd(f"type-{seed}"),
        definition_context_digest=hexd(f"definition-{seed}"),
        axiom_policy=("ETA_AX", "INFINITY_AX", "SELECT_AX"),
        checker_id=f"checker-{seed}",
        checker_digest=hexd(f"checker-digest-{seed}"),
        algorithm_digest=hexd(f"algorithm-{seed}"),
        algorithm_version=lc.ALGORITHM_VERSION,
    )


def rewrite_entry_hashes(entry: dict) -> dict:
    out = copy.deepcopy(entry)
    out.pop("entry_sha256", None)
    out["payload_sha256"] = hashlib.sha256(
        ap.canonical_json(out["payload"]).encode("utf-8")
    ).hexdigest()
    out["entry_sha256"] = hashlib.sha256(
        ap.canonical_json(out).encode("utf-8")
    ).hexdigest()
    return out


def write_json_file(path: Path, doc: dict) -> None:
    os.chmod(path, 0o600)
    path.write_text(json.dumps(doc, sort_keys=True, indent=2) + "\n", encoding="utf-8")
    os.chmod(path, 0o444)


def make_sim_cache(root: Path, *, mode: str = "sealed", task_id: str = "task-a") -> tuple[isc.InstructionSimCache, str, bytes]:
    cache = isc.InstructionSimCache(
        root, context=sim_context(), mode=mode, task_id=task_id
    )
    raw = b"\x8b\x01\x00\x00"
    effect = {
        "registers": ["x0"],
        "writes_flags": False,
        "writes_memory": False,
        "control_flow": False,
    }
    key, _ = cache.effect_key("arm", raw)
    cache.put_effect("arm", raw, effect)
    return cache, key, raw


def make_lemma_cache(root: Path, *, mode: str = "sealed", task_id: str = "task-a") -> tuple[lc.LemmaCache, str]:
    cache = lc.LemmaCache(
        root, context=lemma_context(), mode=mode, task_id=task_id
    )
    statement = "forall x. x = x"
    key, material = cache.lemma_key(statement=statement)
    result = {
        "status": "proved",
        "proof_digest": hexd("proof:" + key),
        "steps": 1,
        "axioms_used": list(material["axiom_policy"]),
    }
    cache.put_result(statement=statement, result=result)
    return cache, key


def valid_isolation_request(root: Path) -> dict:
    return {
        "jobs": [
            {
                "id": "j0",
                "pid": 101,
                "task_id": "task-a",
                "workdir": str(root / "j0" / "scratch"),
                "workdir_mode": "0700",
                "workdir_fresh": True,
                "workdir_owner_ok": True,
                "cleanup": True,
                "scratch_purged": True,
                "out": str(root / "j0" / "out.txt"),
                "isolation": str(root / "j0" / "isolation.txt"),
                "open_fds": [0, 1, 2],
                "inherited_fds": [],
                "plugin_loaded_in": "child",
                "parent_unchanged": True,
                "pgrp_equal": True,
                "setsid": False,
                "cross_worker_channels": [],
                "environment": {"PATH": "/usr/bin:/bin"},
            },
            {
                "id": "j1",
                "pid": 102,
                "task_id": "task-b",
                "workdir": str(root / "j1" / "scratch"),
                "workdir_mode": "0700",
                "workdir_fresh": True,
                "workdir_owner_ok": True,
                "cleanup": True,
                "scratch_purged": True,
                "out": str(root / "j1" / "out.txt"),
                "isolation": str(root / "j1" / "isolation.txt"),
                "open_fds": [0, 1, 2],
                "inherited_fds": [],
                "plugin_loaded_in": "child",
                "parent_unchanged": True,
                "pgrp_equal": True,
                "setsid": False,
                "cross_worker_channels": [],
                "environment": {"PATH": "/usr/bin:/bin"},
            },
        ],
        "shared_temp_dirs": [],
    }


class AccelerationPolicyTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.policy = ap.load_policy(REPO / ap.POLICY_REL)

    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory(prefix="tekmerion-accel-policy-")
        self.root = Path(self.tmp.name)

    def tearDown(self) -> None:
        self.tmp.cleanup()

    # -- policy / modes / invariant ----------------------------------------

    def test_policy_is_valid_machine_readable_and_aligned(self) -> None:
        result = ap.validate_policy(self.policy, root=REPO)
        self.assertTrue(result["ok"])
        self.assertEqual(result["modes"], ["development", "production", "sealed"])
        self.assertEqual(result["prohibited_theorem_names"], 118)
        self.assertEqual(result["manifests_verified"], 2)
        self.assertEqual(ap.normalize_mode("independent sealed"), "sealed")
        self.assertEqual(ap.normalize_mode("independent-sealed"), "sealed")
        self.assertTrue(self.policy["modes"]["sealed"]["independent_sealed"])
        self.assertIn("speed only", self.policy["invariant"]["statement"])
        self.assertIn("not a mac", self.policy["invariant"]["formality"].lower())
        self.assertEqual(
            set(self.policy["cache_content"]["permitted"]),
            ap.REQUIRED_PERMITTED,
        )
        self.assertTrue(
            ap.REQUIRED_PROHIBITED
            <= set(self.policy["cache_content"]["prohibited_in_sealed"])
        )
        # The validator fails closed on a policy that drops a required prohibition.
        broken = copy.deepcopy(self.policy)
        broken["modes"]["sealed"]["prohibited_content_classes"].remove("obstructions")
        with self.assertRaises(ap.PolicyRefusal) as ctx:
            ap.validate_policy(broken, root=REPO, check_repo=False)
        self.assertEqual(ctx.exception.reason, "policy-prohibited-content")

    def test_prohibited_theorem_names_attack_refused(self) -> None:
        # Mont_help/Dev_moduli helper theorem names are target-family knowledge.
        for name in ("MONT_PIN", "DEV_B64_EQ"):
            with self.assertRaises(ap.PolicyRefusal) as ctx:
                ap.check_prohibited_text(self.policy, f"tag={name}", context="attack")
            self.assertEqual(ctx.exception.reason, "prohibited-theorem-name")
            self.assertIn(name, ctx.exception.detail)
        cache, key, _ = make_sim_cache(self.root / "cache")
        path = cache.entries_dir / f"{isc.KIND_EFFECT}-{key}.json"
        entry = json.loads(path.read_text(encoding="utf-8"))
        entry["provenance"]["tags"] = ["MONT_PIN"]
        tampered = rewrite_entry_hashes(entry)
        write_json_file(path, tampered)
        with self.assertRaises(ap.PolicyRefusal) as ctx:
            ap.check_entry_document(self.policy, tampered, mode="sealed", task_id="task-a")
        self.assertEqual(ctx.exception.reason, "prohibited-theorem-name")
        self.assertIn("MONT_PIN", ctx.exception.detail)
        # An ordinary target task id is not itself a prohibited helper name.
        ap.check_prohibited_text(self.policy, "arm.bignum_add.BIGNUM_ADD_CORRECT")

    # -- poisoned caches ----------------------------------------------------

    def test_poisoned_caches_refused_by_loaders_and_checker(self) -> None:
        cache, key, raw = make_sim_cache(self.root / "sim")
        path = cache.entries_dir / f"{isc.KIND_EFFECT}-{key}.json"
        entry = json.loads(path.read_text(encoding="utf-8"))
        poisoned = copy.deepcopy(entry)
        poisoned["payload"]["effect"]["registers"] = ["x0", "x9"]
        write_json_file(path, poisoned)
        with self.assertRaises(isc.CacheRefusal) as ctx:
            cache.get_effect("arm", raw)
        self.assertIn(ctx.exception.reason, {"entry-hash-mismatch", "payload-hash-mismatch"})
        with self.assertRaises(ap.PolicyRefusal) as pctx:
            ap.check_entry_document(self.policy, poisoned, mode="sealed", task_id="task-a")
        self.assertIn(pctx.exception.reason, {"entry-hash-mismatch", "payload-hash-mismatch"})
        # Corrupt JSON is also refused fail-closed.
        os.chmod(path, 0o600)
        path.write_text("{not json", encoding="utf-8")
        with self.assertRaises(isc.CacheRefusal) as ctx:
            cache.get_effect("arm", raw)
        self.assertEqual(ctx.exception.reason, "malformed-entry")

        lemma, lkey = make_lemma_cache(self.root / "lemma")
        lpath = lemma.entries_dir / f"lemma-{lkey}.json"
        lentry = json.loads(lpath.read_text(encoding="utf-8"))
        lentry["payload"]["result"]["status"] = "proved-forged"
        write_json_file(lpath, lentry)
        with self.assertRaises(lc.CacheRefusal) as lctx:
            lemma.get(statement="forall x. x = x")
        self.assertIn(lctx.exception.reason, {"entry-hash-mismatch", "payload-hash-mismatch"})

    # -- modified image manifests ------------------------------------------

    def test_modified_image_manifests_refused(self) -> None:
        base_manifest = REPO / "research/sealed/sealed-clean/manifest.arm.json"
        meta = REPO / "research/sealed/sealed-clean/meta.arm.ml"
        allowlist = REPO / "research/sealed/sealed-clean/allowlist.json"
        ok = ap.check_manifest(
            self.policy, base_manifest, meta_path=meta,
            allowlist_path=allowlist, root=REPO,
        )
        self.assertTrue(ok["ok"])
        self.assertEqual(ok["arch"], "arm")

        # Append a byte: parsed freeze digest is unchanged, committed meta pin rejects.
        appended = self.root / "manifest.append.json"
        appended.write_bytes(base_manifest.read_bytes() + b"\n")
        with self.assertRaises(ap.PolicyRefusal) as ctx:
            ap.check_manifest(
                self.policy, appended, meta_path=meta,
                allowlist_path=allowlist, root=REPO,
            )
        self.assertEqual(ctx.exception.reason, "manifest-sha256-mismatch")
        # Existing capture meta pin check also rejects the modified manifest.
        image_dir = self.root / "image"
        image_dir.mkdir()
        shutil.copy2(appended, image_dir / "manifest.json")
        self.assertEqual(
            scc.meta_pin_check(image_dir, image_dir / "manifest.json", "arm"),
            f"meta-manifest-sha256-mismatch:{ap.sha256_file(image_dir / 'manifest.json')}",
        )
        # Mutating the freeze digest itself is detected even without the meta pin.
        doc = json.loads(base_manifest.read_text(encoding="utf-8"))
        doc["freeze_digest"] = ("0" if doc["freeze_digest"][0] != "0" else "1") + doc["freeze_digest"][1:]
        modified = self.root / "manifest.freeze.json"
        modified.write_text(json.dumps(doc, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        with self.assertRaises(ap.PolicyRefusal) as ctx:
            ap.check_manifest(
                self.policy, modified, meta_path=meta,
                allowlist_path=allowlist, root=REPO,
            )
        self.assertEqual(ctx.exception.reason, "freeze-digest-mismatch")

    # -- inherited file descriptors ----------------------------------------

    def test_inherited_file_descriptor_attack_refused(self) -> None:
        request = valid_isolation_request(self.root)
        self.assertTrue(ap.check_isolation(self.policy, request, mode="sealed")["ok"])
        for bad in ([3], [0, 1, 2, 9], [0, 1, 2, 4]):
            attack = copy.deepcopy(request)
            attack["jobs"][0]["inherited_fds"] = bad
            with self.assertRaises(ap.PolicyRefusal) as ctx:
                ap.check_isolation(self.policy, attack, mode="sealed")
            self.assertEqual(ctx.exception.reason, "inherited-fd-open")
        attack = copy.deepcopy(request)
        attack["jobs"][1]["open_fds"] = [0, 1, 2, 7]
        with self.assertRaises(ap.PolicyRefusal) as ctx:
            ap.check_isolation(self.policy, attack, mode="sealed")
        self.assertEqual(ctx.exception.reason, "inherited-fd-open")
        # The existing server source enforcement is required to stay present.
        self.assertTrue(ap.check_server_enforcement(self.policy, REPO)["ok"])
        fake = self.root / "fake_root"
        (fake / "tools").mkdir(parents=True)
        for rel in (
            "tools/sealed_clean_fork_server.ml",
            "tools/sealed_clean_capture.py",
            "tools/library_trust_guard.py",
        ):
            shutil.copy2(REPO / rel, fake / rel)
        server_path = fake / "tools/sealed_clean_fork_server.ml"
        server_path.write_text(
            server_path.read_text(encoding="utf-8").replace("close_fds_above_two", "removed_close"),
            encoding="utf-8",
        )
        with self.assertRaises(ap.PolicyRefusal) as ctx:
            ap.check_server_enforcement(self.policy, fake)
        self.assertEqual(ctx.exception.reason, "server-enforcement-missing")
        self.assertIn("close_fds_above_two", ctx.exception.detail)

    # -- shared temp directories -------------------------------------------

    def test_shared_temp_directory_and_private_scratch_attacks_refused(self) -> None:
        request = valid_isolation_request(self.root)
        attack = copy.deepcopy(request)
        attack["jobs"][1]["workdir"] = attack["jobs"][0]["workdir"]
        with self.assertRaises(ap.PolicyRefusal) as ctx:
            ap.check_isolation(self.policy, attack, mode="sealed")
        self.assertEqual(ctx.exception.reason, "shared-temp-directory")
        attack = copy.deepcopy(request)
        attack["shared_temp_dirs"] = [str(self.root / "shared")]
        with self.assertRaises(ap.PolicyRefusal) as ctx:
            ap.check_isolation(self.policy, attack, mode="sealed")
        self.assertEqual(ctx.exception.reason, "shared-temp-directory")
        attack = copy.deepcopy(request)
        attack["jobs"][0]["workdir_mode"] = "0755"
        with self.assertRaises(ap.PolicyRefusal) as ctx:
            ap.check_isolation(self.policy, attack, mode="sealed")
        self.assertEqual(ctx.exception.reason, "workdir-not-0700")
        attack = copy.deepcopy(request)
        attack["jobs"][0]["workdir_fresh"] = False
        with self.assertRaises(ap.PolicyRefusal) as ctx:
            ap.check_isolation(self.policy, attack, mode="sealed")
        self.assertEqual(ctx.exception.reason, "workdir-not-fresh")
        attack = copy.deepcopy(request)
        attack["jobs"][0]["scratch_purged"] = False
        with self.assertRaises(ap.PolicyRefusal) as ctx:
            ap.check_isolation(self.policy, attack, mode="sealed")
        self.assertEqual(ctx.exception.reason, "scratch-not-purged")
        attack = copy.deepcopy(request)
        attack["jobs"][1]["out"] = attack["jobs"][0]["out"]
        with self.assertRaises(ap.PolicyRefusal) as ctx:
            ap.check_isolation(self.policy, attack, mode="sealed")
        self.assertEqual(ctx.exception.reason, "cross-worker-path-overlap")

    # -- environment variables ---------------------------------------------

    def test_environment_variable_attacks_refused(self) -> None:
        self.assertTrue(
            ap.check_environment(self.policy, {"PATH": "/usr/bin", "HOME": "/tmp"}, mode="sealed")["ok"]
        )
        for name in (
            "LD_PRELOAD",
            "LD_AUDIT",
            "TEKMERION_PRELOADED_IMAGE",
            "TEKMERION_PRELOADED_IMAGE_MARKER",
            "MONT_HELP_IMAGE",
        ):
            with self.assertRaises(ap.PolicyRefusal) as ctx:
                ap.check_environment(self.policy, {name: "/tmp/poison"}, mode="sealed")
            self.assertEqual(ctx.exception.reason, "prohibited-env")
            self.assertEqual(ctx.exception.detail, name)
        with self.assertRaises(ap.PolicyRefusal) as ctx:
            ap.check_environment(
                self.policy, {"PATH": "/tmp/Marshal.from_string"}, mode="sealed"
            )
        self.assertEqual(ctx.exception.reason, "prohibited-env-value-token")
        with self.assertRaises(ap.PolicyRefusal) as ctx:
            ap.check_environment(self.policy, {"TAG": "MONT_PIN"}, mode="sealed")
        self.assertEqual(ctx.exception.reason, "prohibited-theorem-name-in-env")
        attack = valid_isolation_request(self.root)
        attack["jobs"][0]["environment"] = {"LD_PRELOAD": "/tmp/x.so"}
        with self.assertRaises(ap.PolicyRefusal) as ctx:
            ap.check_isolation(self.policy, attack, mode="sealed")
        self.assertEqual(ctx.exception.reason, "prohibited-env")
        # Server source must continue to call the environment guard.
        server = (REPO / "tools/sealed_clean_fork_server.ml").read_text(encoding="utf-8")
        self.assertIn("check_environment ()", server)
        self.assertIn("prohibited-env-value-token:", server)

    # -- cross-worker communication ----------------------------------------

    def test_cross_worker_communication_attack_refused(self) -> None:
        request = valid_isolation_request(self.root)
        attack = copy.deepcopy(request)
        attack["jobs"][0]["cross_worker_channels"] = ["/tmp/shared-worker.sock"]
        with self.assertRaises(ap.PolicyRefusal) as ctx:
            ap.check_isolation(self.policy, attack, mode="sealed")
        self.assertEqual(ctx.exception.reason, "cross-worker-channel")
        attack = copy.deepcopy(request)
        attack["jobs"][0]["setsid"] = True
        with self.assertRaises(ap.PolicyRefusal) as ctx:
            ap.check_isolation(self.policy, attack, mode="sealed")
        self.assertEqual(ctx.exception.reason, "cross-worker-process-group")
        attack = copy.deepcopy(request)
        attack["jobs"][1]["pgrp_equal"] = False
        with self.assertRaises(ap.PolicyRefusal) as ctx:
            ap.check_isolation(self.policy, attack, mode="sealed")
        self.assertEqual(ctx.exception.reason, "cross-worker-process-group")
        attack = copy.deepcopy(request)
        attack["jobs"][0]["plugin_loaded_in_parent"] = True
        with self.assertRaises(ap.PolicyRefusal) as ctx:
            ap.check_isolation(self.policy, attack, mode="sealed")
        self.assertEqual(ctx.exception.reason, "plugin-loaded-in-parent")
        attack = copy.deepcopy(request)
        attack["jobs"][0]["parent_unchanged"] = False
        with self.assertRaises(ap.PolicyRefusal) as ctx:
            ap.check_isolation(self.policy, attack, mode="sealed")
        self.assertEqual(ctx.exception.reason, "parent-state-mutated")
        attack = copy.deepcopy(request)
        attack["jobs"][1]["pid"] = attack["jobs"][0]["pid"]
        with self.assertRaises(ap.PolicyRefusal) as ctx:
            ap.check_isolation(self.policy, attack, mode="sealed")
        self.assertEqual(ctx.exception.reason, "cross-worker-pid-duplicate")
        # No setsid and no marshaling in the server source.
        server = (REPO / "tools/sealed_clean_fork_server.ml").read_text(encoding="utf-8")
        self.assertNotIn("Unix.setsid", server)
        self.assertNotIn("Marshal.from_string", server)
        self.assertIn("Dynlink.loadfile", server)

    # -- cross-task cache entries ------------------------------------------

    def test_cross_task_cache_entries_refused(self) -> None:
        root = self.root / "sim"
        cache_a, key, raw = make_sim_cache(root, mode="sealed", task_id="task-a")
        cache_b = isc.InstructionSimCache(
            root, context=sim_context(), mode="sealed", task_id="task-b"
        )
        src = cache_a.entries_dir / f"{isc.KIND_EFFECT}-{key}.json"
        dst = cache_b.entries_dir / f"{isc.KIND_EFFECT}-{key}.json"
        shutil.copy2(src, dst)
        os.chmod(dst, 0o444)
        with self.assertRaises(isc.CacheRefusal) as ctx:
            cache_b.get_effect("arm", raw)
        self.assertEqual(ctx.exception.reason, "sealed-cross-task-reuse")
        entry = json.loads(src.read_text(encoding="utf-8"))
        with self.assertRaises(ap.PolicyRefusal) as pctx:
            ap.check_entry_document(self.policy, entry, mode="sealed", task_id="task-b")
        self.assertEqual(pctx.exception.reason, "sealed-cross-task-reuse")

        lroot = self.root / "lemma"
        lemma_a, lkey = make_lemma_cache(lroot, mode="sealed", task_id="task-a")
        lemma_b = lc.LemmaCache(
            lroot, context=lemma_context(), mode="sealed", task_id="task-b"
        )
        lsrc = lemma_a.entries_dir / f"lemma-{lkey}.json"
        ldst = lemma_b.entries_dir / f"lemma-{lkey}.json"
        shutil.copy2(lsrc, ldst)
        os.chmod(ldst, 0o444)
        with self.assertRaises(lc.CacheRefusal) as lctx:
            lemma_b.get(statement="forall x. x = x")
        self.assertEqual(lctx.exception.reason, "sealed-cross-task-reuse")

    # -- Mont_help / preloaded image ---------------------------------------

    def test_mont_help_preloaded_image_attack_refused(self) -> None:
        lib = self.root / "poisoned_lib"
        lib.mkdir()
        (lib / guard.MARKER_FILE_NAME).write_text(
            "format=tekmerion-preloaded-image-marker/v1\n"
            f"marker={guard.MARKER_TOKEN}\n",
            encoding="utf-8",
        )
        (lib / "mont_help.ml").write_text(
            'let image = Marshal.from_string "x" 0;;\n', encoding="utf-8"
        )
        statement = self.root / "statement.txt"
        statement.write_text("`!x. x = x`", encoding="utf-8")
        obj = REPO / "tests/fixtures/bench/s2n-bignum/arm/generic/bignum_add.o"
        proc = subprocess.run(
            [
                sys.executable,
                str(TOOLS / "library_trust_guard.py"),
                "--task", "arm.bignum_add.BIGNUM_ADD_CORRECT",
                "--arch", "arm",
                "--library-dir", str(lib),
                "--object", str(obj),
                "--statement", str(statement),
            ],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(proc.returncode, 3)
        self.assertIn("preloaded-image-forbidden", proc.stderr)
        self.assertIn("sealed: refused:", proc.stderr)
        findings = guard.detect_preloaded(lib, ["mont_help"])
        self.assertTrue(any("marker-file" in item for item in findings))
        self.assertTrue(any("marshal-from-string" in item for item in findings))
        # Policy refuses Mont_help/preloaded provenance and content terms.
        cache, key, _ = make_sim_cache(self.root / "cache")
        entry = json.loads(
            (cache.entries_dir / f"{isc.KIND_EFFECT}-{key}.json").read_text(encoding="utf-8")
        )
        for tag in ("Mont_help", "mont_help.ml", "preloaded"):
            attack = copy.deepcopy(entry)
            attack["provenance"]["tags"] = [tag]
            attack = rewrite_entry_hashes(attack)
            with self.assertRaises(ap.PolicyRefusal) as ctx:
                ap.check_entry_document(self.policy, attack, mode="sealed", task_id="task-a")
            self.assertTrue(
                ctx.exception.reason.startswith("prohibited-"),
                ctx.exception.reason,
            )
        self.assertEqual(scc.ALLOWED_EXTRA_MODULES, {"x25_bignum_defs"})
        self.assertNotIn("mont_help", scc.ALLOWED_EXTRA_MODULES)
        allowlist = json.loads(
            (REPO / "research/sealed/sealed-clean/allowlist.json").read_text(encoding="utf-8")
        )
        self.assertIn("Mont_help", allowlist["prohibited_module_names"])
        self.assertIn("TEKMERION_PRELOADED_IMAGE_MARKER", allowlist["prohibited_file_names"])
        self.assertFalse(allowlist["construction"]["mont_help_image_loaded"])

    # -- sealed cache hit without valid provenance -------------------------

    def test_sealed_cache_hit_without_valid_provenance_refused(self) -> None:
        cache, key, raw = make_sim_cache(self.root / "sim", mode="sealed", task_id="task-a")
        path = cache.entries_dir / f"{isc.KIND_EFFECT}-{key}.json"
        entry = json.loads(path.read_text(encoding="utf-8"))
        self.assertTrue(ap.check_entry_document(self.policy, entry, mode="sealed", task_id="task-a")["ok"])

        # Wrong sealed provenance source, even with recomputed hashes.
        attack = copy.deepcopy(entry)
        attack["provenance"]["source"] = "local-recheck"
        attack = rewrite_entry_hashes(attack)
        write_json_file(path, attack)
        with self.assertRaises(isc.CacheRefusal) as ctx:
            cache.get_effect("arm", raw)
        self.assertEqual(ctx.exception.reason, "sealed-provenance-refused")
        with self.assertRaises(ap.PolicyRefusal) as pctx:
            ap.check_entry_document(self.policy, attack, mode="sealed", task_id="task-a")
        self.assertEqual(pctx.exception.reason, "sealed-provenance-refused")

        # Missing provenance is refused by both checker and loader.
        missing = copy.deepcopy(entry)
        missing.pop("provenance")
        missing = rewrite_entry_hashes(missing)
        write_json_file(path, missing)
        with self.assertRaises(isc.CacheRefusal) as ctx:
            cache.get_effect("arm", raw)
        self.assertEqual(ctx.exception.reason, "entry-schema-mismatch")
        with self.assertRaises(ap.PolicyRefusal) as pctx:
            ap.check_entry_document(self.policy, missing, mode="sealed", task_id="task-a")
        self.assertEqual(pctx.exception.reason, "missing-provenance")

        # Wrong capability is refused as well.
        wrong_cap = copy.deepcopy(entry)
        wrong_cap["capability"] = "target-certificate"
        wrong_cap = rewrite_entry_hashes(wrong_cap)
        write_json_file(path, wrong_cap)
        with self.assertRaises(isc.CacheRefusal) as ctx:
            cache.get_effect("arm", raw)
        self.assertEqual(ctx.exception.reason, "capability-refused")
        with self.assertRaises(ap.PolicyRefusal) as pctx:
            ap.check_entry_document(self.policy, wrong_cap, mode="sealed", task_id="task-a")
        self.assertEqual(pctx.exception.reason, "prohibited-capability")

        # Sealed lemma cache refuses a development provenance source too.
        lemma, lkey = make_lemma_cache(self.root / "lemma", mode="sealed", task_id="task-a")
        lpath = lemma.entries_dir / f"lemma-{lkey}.json"
        lentry = json.loads(lpath.read_text(encoding="utf-8"))
        lentry["provenance"]["source"] = lc.PROVENANCE_SOURCE_LOCAL
        lentry = rewrite_entry_hashes(lentry)
        write_json_file(lpath, lentry)
        with self.assertRaises(lc.CacheRefusal) as lctx:
            lemma.get(statement="forall x. x = x")
        self.assertEqual(lctx.exception.reason, "sealed-provenance-refused")

    # -- firing control and CLI --------------------------------------------

    def test_firing_control_cached_vs_uncached_rows_identical(self) -> None:
        report = ap.run_firing_control(
            REPO, workdir=self.root / "firing", mode="sealed"
        )
        self.assertEqual(report["schema"], ap.FIRING_SCHEMA)
        self.assertEqual(report["invariant"], "acceleration-speed-only")
        self.assertEqual(report["summary"]["rows"], 2)
        self.assertEqual(report["summary"]["matching_rows"], 2)
        self.assertEqual(report["summary"]["mismatching_rows"], 0)
        self.assertTrue(report["summary"]["verdict_identical"])
        self.assertTrue(report["summary"]["matches_committed_report"])
        for row in report["rows"]:
            self.assertEqual(row["verdict"], "identical")
            self.assertEqual(row["cached_state_sha256"], row["uncached_state_sha256"])
            self.assertEqual(row["cached_replay_state_sha256"], row["uncached_state_sha256"])
            self.assertTrue(row["cached_equals_uncached"])
            self.assertTrue(row["cached_replay_equals_uncached"])
            self.assertTrue(row["matches_committed_report"])

    def test_cli_validate_and_refusal_exit_codes(self) -> None:
        tool = TOOLS / "acceleration_policy.py"
        ok = subprocess.run(
            [sys.executable, str(tool), "validate"],
            capture_output=True, text=True, check=False,
        )
        self.assertEqual(ok.returncode, 0, ok.stderr)
        self.assertTrue(json.loads(ok.stdout)["ok"])
        # Refuse an entry with a prohibited theorem name via the CLI.
        cache, key, _ = make_sim_cache(self.root / "cli_cache")
        path = cache.entries_dir / f"{isc.KIND_EFFECT}-{key}.json"
        entry = json.loads(path.read_text(encoding="utf-8"))
        entry["provenance"]["tags"] = ["DEV_B64_EQ"]
        entry = rewrite_entry_hashes(entry)
        bad = self.root / "bad_entry.json"
        bad.write_text(json.dumps(entry, sort_keys=True) + "\n", encoding="utf-8")
        refused = subprocess.run(
            [sys.executable, str(tool), "check-entry", "--entry", str(bad), "--mode", "sealed"],
            capture_output=True, text=True, check=False,
        )
        self.assertEqual(refused.returncode, 3)
        self.assertIn("reason=prohibited-theorem-name", refused.stderr)
        # Refuse a tampered manifest via the CLI.
        tampered = self.root / "manifest.arm.json"
        tampered.write_bytes((REPO / "research/sealed/sealed-clean/manifest.arm.json").read_bytes() + b" ")
        mref = subprocess.run(
            [sys.executable, str(tool), "check-manifest", "--manifest", str(tampered)],
            capture_output=True, text=True, check=False,
        )
        self.assertEqual(mref.returncode, 3)
        self.assertIn("manifest-sha256-mismatch", mref.stderr)


if __name__ == "__main__":
    unittest.main()
