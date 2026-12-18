#!/usr/bin/env python3
"""Deterministic tests for the instruction-effect and prefix simulation cache (T11.116.5).

These tests do not run HOL Light and do not start the fork server.  They check:

* decode-once keyed by instruction bytes + architecture, reuse across routines;
* unchanged-prefix simulation reuse and exact canonical equivalence with the
  uncached path;
* changed bytes/architecture/context-digest misses;
* corrupt, tampered, schema-poisoned and symlinked cache entries refused;
* immutable entries and namespace identity;
* sealed-mode cross-task/task-specific reuse and prohibited-provenance refusals;
* the CLI measurement path and its deterministic equivalence/hit-rate report.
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
import instruction_sim_cache as cache_mod  # type: ignore

from instruction_sim_cache import (  # type: ignore
    CAP_EFFECT,
    CAP_PREFIX,
    KIND_EFFECT,
    KIND_PREFIX,
    CacheContext,
    CacheRefusal,
    Instruction,
    InstructionSimCache,
    CacheStats,
    canonical_effect,
    canonical_json,
    decode_instruction_effect,
    initial_state,
    simulate_uncached,
    state_digest,
)

TOOL = TOOLS / "instruction_sim_cache.py"
ARM_ADD = REPO / "tests/fixtures/bench/s2n-bignum/arm/generic/bignum_add.o"
X86_ADD = REPO / "tests/fixtures/bench/s2n-bignum/x86/generic/bignum_add.o"


def context(seed: str = "1") -> CacheContext:
    return CacheContext(
        semantics_digest=hashlib.sha256(f"semantics-{seed}".encode()).hexdigest(),
        decoder_digest=hashlib.sha256(f"decoder-{seed}".encode()).hexdigest(),
        environment_digest=hashlib.sha256(f"environment-{seed}".encode()).hexdigest(),
        algorithm_digest=hashlib.sha256(f"algorithm-{seed}".encode()).hexdigest(),
    )


def make_instruction(raw: bytes, mnemonic: str = "add", operands=("x0", "x0", "x1")) -> Instruction:
    return Instruction(0, raw, mnemonic, tuple(operands))


def entry_path(cache: InstructionSimCache, kind: str, key: str) -> Path:
    return cache.entries_dir / f"{kind}-{key}.json"


def read_entry(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def write_entry_rewrite_hashes(path: Path, entry: dict) -> None:
    entry = dict(entry)
    entry.pop("entry_sha256", None)
    entry["payload_sha256"] = hashlib.sha256(
        canonical_json(entry["payload"]).encode("utf-8")
    ).hexdigest()
    entry["entry_sha256"] = hashlib.sha256(
        canonical_json(entry).encode("utf-8")
    ).hexdigest()
    os.chmod(path, 0o600)
    path.write_text(canonical_json(entry) + "\n", encoding="utf-8")


class InstructionSimCacheTests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory(prefix="tekmerion-sim-cache-")
        self.root = Path(self.tmp.name)

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def make_cache(
        self,
        *,
        mode: str = "development",
        task_id: str = "task-a",
        ctx: CacheContext | None = None,
        root: Path | None = None,
    ) -> InstructionSimCache:
        return InstructionSimCache(
            root or (self.root / "cache"),
            context=ctx or context(),
            mode=mode,
            task_id=task_id,
        )

    def test_effect_cache_hit_miss_and_decode_once(self) -> None:
        cache = self.make_cache()
        instr_a = make_instruction(b"\x8b\x01\x00\x00", "add", ("x0", "x0", "x1"))
        instr_b = make_instruction(b"\xaa\x1f\x03\xe6", "mov", ("x12", "xzr"))
        instr_c = make_instruction(b"\xcb\x02\x00\x00", "sub", ("x0", "x0", "x2"))
        calls = []

        def decoder(arch: str, raw: bytes):
            calls.append((arch, raw))
            return decode_instruction_effect(
                arch, "add" if raw == instr_a.raw_bytes else "mov",
                ("x0", "x0", "x1") if raw == instr_a.raw_bytes else ("x12", "xzr"),
            )

        # First routine: both instructions miss and are decoded once each.
        state1_cached = cache.simulate_routine(
            "arm", [instr_a, instr_b], decoder=decoder, store_prefixes=False
        )
        self.assertEqual(len(calls), 2)
        self.assertEqual(cache.stats.effect_misses, 2)
        self.assertEqual(cache.stats.effect_decoder_calls, 2)

        # Second routine shares instr_b bytes but starts with a new instruction:
        # instr_c misses, instr_b hits without decoding.
        state2_cached = cache.simulate_routine(
            "arm", [instr_c, instr_b], decoder=decoder, store_prefixes=False
        )
        self.assertEqual(len(calls), 3)
        self.assertEqual(cache.stats.effect_hits, 1)
        self.assertEqual(cache.stats.effect_misses, 3)
        self.assertGreater(CacheStats.rates(cache.stats.snapshot())["effect_hit_rate"], 0)

        # Exact canonical equivalence to the uncached path.
        self.assertEqual(
            canonical_json(state1_cached),
            canonical_json(simulate_uncached("arm", [instr_a, instr_b], decoder)),
        )
        self.assertEqual(
            canonical_json(state2_cached),
            canonical_json(simulate_uncached("arm", [instr_c, instr_b], decoder)),
        )

        # Keys are deterministic and bound to bytes + architecture.
        key1, material1 = cache.effect_key("arm", instr_a.raw_bytes)
        key2, material2 = cache.effect_key("arm", instr_a.raw_bytes)
        self.assertEqual(key1, key2)
        self.assertEqual(material1, material2)
        stat_key_misses = cache.stats.effect_misses
        self.assertIsNotNone(cache.get_effect("arm", instr_a.raw_bytes))
        self.assertEqual(cache.stats.effect_hits, 2)
        # Architecture is part of the key: same bytes on x86 is a miss.
        self.assertIsNone(cache.get_effect("x86", instr_a.raw_bytes))
        self.assertEqual(cache.stats.effect_misses, stat_key_misses + 1)
        # Changed bytes are a miss.
        self.assertIsNone(cache.get_effect("arm", b"\x00\x00\x00\x00"))
        # The shared x86 instruction bytes hit only for x86.
        cache.put_effect("x86", b"\x48\x01\xd8", {"registers": ["rax"], "writes_flags": True})
        self.assertIsNotNone(cache.get_effect("x86", b"\x48\x01\xd8"))
        self.assertIsNone(cache.get_effect("arm", b"\x48\x01\xd8"))

    def test_prefix_reuse_is_unchanged_and_matches_uncached_bytes(self) -> None:
        cache = self.make_cache()
        prefix = [
            make_instruction(b"\x01\x00\x00\x00"),
            make_instruction(b"\x02\x00\x00\x00"),
        ]
        routine_a = prefix + [make_instruction(b"\x03\x00\x00\x00")]
        routine_b = prefix + [make_instruction(b"\x04\x00\x00\x00")]
        changed = [
            make_instruction(b"\x01\x00\x00\x00"),
            make_instruction(b"\x99\x00\x00\x00"),
            make_instruction(b"\x03\x00\x00\x00"),
        ]
        cached_a = cache.simulate_routine("arm", routine_a)
        cached_b = cache.simulate_routine("arm", routine_b)
        self.assertEqual(cache.stats.prefix_steps_reused, 2)
        self.assertEqual(cache.stats.prefix_routine_hits, 1)
        self.assertEqual(
            canonical_json(cached_a),
            canonical_json(simulate_uncached("arm", routine_a)),
        )
        self.assertEqual(
            canonical_json(cached_b),
            canonical_json(simulate_uncached("arm", routine_b)),
        )
        # A changed second instruction must not reuse the two-instruction prefix.
        before_reused = cache.stats.prefix_steps_reused
        cached_changed = cache.simulate_routine("arm", changed)
        self.assertEqual(
            canonical_json(cached_changed),
            canonical_json(simulate_uncached("arm", changed)),
        )
        self.assertEqual(cache.stats.prefix_steps_reused, before_reused + 1)

        # The first prefix key is byte-deterministic; changed bytes change key.
        initial_digest = state_digest(initial_state("arm"))
        key_a, _ = cache.prefix_key(
            "arm", b"\x01\x00\x00\x00\x02\x00\x00\x00", 2, initial_digest
        )
        key_b, _ = cache.prefix_key(
            "arm", b"\x01\x00\x00\x00\x99\x00\x00\x00", 2, initial_digest
        )
        self.assertNotEqual(key_a, key_b)

        # A changed context also misses every prefix key.
        other_ctx = context("other")
        other = InstructionSimCache(
            self.root / "cache",
            context=other_ctx,
            mode="development",
            task_id="task-a",
        )
        self.assertIsNone(
            other.get_prefix(
                "arm", b"\x01\x00\x00\x00\x02\x00\x00\x00", 2, initial_digest
            )
        )

    def test_context_digest_invalidation_is_a_miss(self) -> None:
        raw = b"\x8b\x01\x00\x00"
        base = context("base")
        cache = self.make_cache(ctx=base)
        cache.put_effect("arm", raw, {"registers": ["x0"], "writes_flags": True})
        self.assertIsNotNone(cache.get_effect("arm", raw))
        # Every bound digest invalidates the key: semantics, decoder, environment,
        # algorithm.
        for field_name in (
            "semantics_digest",
            "decoder_digest",
            "environment_digest",
            "algorithm_digest",
        ):
            digests = base.as_dict()
            digests[field_name] = hashlib.sha256(
                f"changed-{field_name}".encode()
            ).hexdigest()
            other = InstructionSimCache(
                self.root / "cache",
                context=cache_mod.context_from_digests(digests),
                mode="development",
                task_id="task-a",
            )
            self.assertIsNone(
                other.get_effect("arm", raw), f"{field_name} did not invalidate"
            )

    def test_corrupt_tampered_and_poisoned_entries_are_refused(self) -> None:
        raw = b"\x8b\x01\x00\x00"
        effect = {"registers": ["x0"], "writes_flags": True}
        cache = self.make_cache()
        cache.put_effect("arm", raw, effect)
        key, _ = cache.effect_key("arm", raw)
        path = entry_path(cache, KIND_EFFECT, key)

        # Idempotent re-store leaves the immutable entry untouched.
        self.assertFalse(cache.put_effect("arm", raw, effect))
        with self.assertRaises(CacheRefusal) as raised:
            cache.put_effect("arm", raw, {"registers": ["x1"], "writes_flags": True})
        self.assertEqual(raised.exception.reason, "immutable-entry-conflict")

        # Malformed JSON is refused, not silently missed.
        original = path.read_text(encoding="utf-8")
        os.chmod(path, 0o600)
        path.write_text("{not-json", encoding="utf-8")
        with self.assertRaises(CacheRefusal) as raised:
            cache.get_effect("arm", raw)
        self.assertEqual(raised.exception.reason, "malformed-entry")
        path.write_text(original, encoding="utf-8")
        os.chmod(path, 0o444)

        # Payload tamper without changing entry hash -> entry-hash-mismatch.
        entry = read_entry(path)
        tampered = copy.deepcopy(entry)
        tampered["payload"]["effect"]["writes_flags"] = False
        os.chmod(path, 0o600)
        path.write_text(canonical_json(tampered) + "\n", encoding="utf-8")
        with self.assertRaises(CacheRefusal) as raised:
            cache.get_effect("arm", raw)
        self.assertEqual(raised.exception.reason, "entry-hash-mismatch")

        # Payload tamper with recomputed entry hash but stale payload hash.
        tampered = copy.deepcopy(entry)
        tampered["payload"]["effect"]["writes_flags"] = False
        tampered.pop("entry_sha256", None)
        tampered["entry_sha256"] = hashlib.sha256(
            canonical_json(tampered).encode("utf-8")
        ).hexdigest()
        path.write_text(canonical_json(tampered) + "\n", encoding="utf-8")
        with self.assertRaises(CacheRefusal) as raised:
            cache.get_effect("arm", raw)
        self.assertEqual(raised.exception.reason, "payload-hash-mismatch")

        # Poisoned provenance with all hashes recomputed -> prohibited-provenance.
        poisoned = copy.deepcopy(entry)
        poisoned["provenance"]["tags"] = ["target-certificate"]
        write_entry_rewrite_hashes(path, poisoned)
        with self.assertRaises(CacheRefusal) as raised:
            cache.get_effect("arm", raw)
        self.assertEqual(raised.exception.reason, "prohibited-provenance")

        # Wrong schema version with recomputed hash -> schema-version-mismatch.
        wrong_schema = copy.deepcopy(entry)
        wrong_schema["schema_version"] = 999
        write_entry_rewrite_hashes(path, wrong_schema)
        with self.assertRaises(CacheRefusal) as raised:
            cache.get_effect("arm", raw)
        self.assertEqual(raised.exception.reason, "schema-version-mismatch")

        # Symlinked entry is refused fail-closed.
        path.unlink()
        link_target = self.root / "elsewhere.json"
        link_target.write_text(original, encoding="utf-8")
        path.symlink_to(link_target)
        with self.assertRaises(CacheRefusal) as raised:
            cache.get_effect("arm", raw)
        self.assertEqual(raised.exception.reason, "symlink-refused")

        # A corrupt prefix entry is refused too (never silently recomputed).
        prefix_cache = self.make_cache(task_id="prefix-corrupt")
        prefix = [make_instruction(b"\x01\x00\x00\x00")]
        prefix_cache.simulate_routine("arm", prefix)
        initial_digest = state_digest(initial_state("arm"))
        pkey, _ = prefix_cache.prefix_key(
            "arm", b"\x01\x00\x00\x00", 1, initial_digest
        )
        ppath = entry_path(prefix_cache, KIND_PREFIX, pkey)
        os.chmod(ppath, 0o600)
        ppath.write_text("{}", encoding="utf-8")
        with self.assertRaises(CacheRefusal) as raised:
            prefix_cache.get_prefix(
                "arm", b"\x01\x00\x00\x00", 1, initial_digest
            )
        self.assertEqual(raised.exception.reason, "entry-schema-mismatch")

    def test_namespace_identity_is_immutable(self) -> None:
        cache = self.make_cache(task_id="task-a")
        self.assertEqual(cache.namespace, "task-task-a")
        identity = cache.namespace_dir / ".namespace.json"
        entry = read_entry(identity)
        entry["task_id"] = "task-other"
        os.chmod(identity, 0o600)
        identity.write_text(canonical_json(entry) + "\n", encoding="utf-8")
        with self.assertRaises(CacheRefusal) as raised:
            self.make_cache(task_id="task-a")
        self.assertEqual(raised.exception.reason, "namespace-identity-mismatch")

        # Sealed mode refuses a shared namespace outright.
        with self.assertRaises(CacheRefusal) as raised:
            InstructionSimCache(
                self.root / "sealed",
                context=context(),
                mode="sealed",
                task_id="task-a",
                namespace="shared",
            )
        self.assertEqual(raised.exception.reason, "sealed-namespace-refused")

    def test_sealed_policy_refuses_cross_task_and_prohibited_reuse(self) -> None:
        raw = b"\x8b\x01\x00\x00"
        effect = {"registers": ["x0"], "writes_flags": True}
        task_a = self.make_cache(mode="sealed", task_id="sealed-a")
        task_b = self.make_cache(mode="sealed", task_id="sealed-b")
        task_a.put_effect("arm", raw, effect)
        key, _ = task_a.effect_key("arm", raw)
        source_path = entry_path(task_a, KIND_EFFECT, key)
        cross_path = entry_path(task_b, KIND_EFFECT, key)
        shutil.copyfile(source_path, cross_path)
        with self.assertRaises(CacheRefusal) as raised:
            task_b.get_effect("arm", raw)
        self.assertEqual(raised.exception.reason, "sealed-cross-task-reuse")

        # A development-scoped entry copied into a sealed namespace is refused.
        dev = self.make_cache(mode="development", task_id="sealed-b")
        dev.put_effect("arm", raw, effect)
        shutil.copyfile(entry_path(dev, KIND_EFFECT, key), cross_path)
        with self.assertRaises(CacheRefusal) as raised:
            task_b.get_effect("arm", raw)
        self.assertEqual(raised.exception.reason, "sealed-cross-task-reuse")

        # Prohibited task-specific provenance inside a sealed-scoped entry is
        # refused even when the scope/hashes are recomputed.
        valid = read_entry(source_path)
        for tag in ("target-certificate", "obstruction", "dev-hint"):
            poisoned = copy.deepcopy(valid)
            poisoned["scope"]["task_id"] = "sealed-b"
            poisoned["scope"]["namespace"] = "task-sealed-b"
            poisoned["provenance"]["tags"] = [tag]
            write_entry_rewrite_hashes(cross_path, poisoned)
            with self.assertRaises(CacheRefusal) as raised:
                task_b.get_effect("arm", raw)
            self.assertEqual(raised.exception.reason, "prohibited-provenance")

        # A wrong sealed provenance source is refused.  For an effect entry,
        # sealed mode requires source approved-decoder; task-local-simulation is
        # the prefix source.
        poisoned = copy.deepcopy(valid)
        poisoned["scope"]["task_id"] = "sealed-b"
        poisoned["scope"]["namespace"] = "task-sealed-b"
        poisoned["provenance"]["source"] = "task-local-simulation"
        write_entry_rewrite_hashes(cross_path, poisoned)
        with self.assertRaises(CacheRefusal) as raised:
            task_b.get_effect("arm", raw)
        self.assertEqual(raised.exception.reason, "sealed-provenance-refused")

        # Sealed task-local reuse within the same task still works.
        self.assertIsNotNone(task_a.get_effect("arm", raw))

    def test_cli_measure_real_objects_reports_equivalence_and_hits(self) -> None:
        workdir = self.root / "measure"
        out = self.root / "report.json"
        proc = subprocess.run(
            [
                sys.executable,
                str(TOOL),
                "measure",
                "--objects",
                str(ARM_ADD),
                str(X86_ADD),
                "--workdir",
                str(workdir),
                "--mode",
                "development",
                "--task-id",
                "t1111165-test",
                "--passes",
                "2",
                "--out",
                str(out),
            ],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        report = json.loads(out.read_text(encoding="utf-8"))
        self.assertTrue(report["equivalence_ok"])
        self.assertEqual(len(report["objects"]), 2)
        for obj in report["objects"]:
            self.assertTrue(obj["equal_to_uncached"])
            self.assertEqual(
                obj["cached_state_sha256"], obj["uncached_state_sha256"]
            )
        pass1 = report["passes"][0]
        self.assertGreater(pass1["stats"]["effect_lookups"], 0)
        self.assertGreater(pass1["stats"]["effect_hits"], 0)
        self.assertGreater(pass1["stats"]["prefix_entries_written"], 0)
        pass2 = report["passes"][1]
        self.assertEqual(pass2["rates"]["prefix_routine_hit_rate"], 1.0)
        self.assertEqual(pass2["rates"]["prefix_step_reuse_rate"], 1.0)
        self.assertEqual(pass2["stats"]["effect_lookups"], 0)
        self.assertEqual(pass2["stats"]["prefix_steps_reused"], 116)

    def test_sealed_cli_measure_works_task_local(self) -> None:
        workdir = self.root / "sealed_measure"
        proc = subprocess.run(
            [
                sys.executable,
                str(TOOL),
                "measure",
                "--objects",
                str(ARM_ADD),
                "--workdir",
                str(workdir),
                "--mode",
                "sealed",
                "--task-id",
                "t1111165-sealed",
                "--passes",
                "1",
            ],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        report = json.loads(proc.stdout)
        self.assertTrue(report["equivalence_ok"])
        self.assertEqual(report["mode"], "sealed")
        self.assertEqual(len(report["objects"]), 1)

    def test_effect_model_matches_known_shapes(self) -> None:
        self.assertEqual(
            canonical_effect(decode_instruction_effect("arm", "adds", ("x8", "x8", "x9"))),
            {
                "registers": ["x8"],
                "writes_flags": True,
                "writes_memory": False,
                "control_flow": False,
            },
        )
        self.assertEqual(
            canonical_effect(decode_instruction_effect("arm", "ldr", ("x7", "[x3, x6, lsl #3]"))),
            {
                "registers": ["x7"],
                "writes_flags": False,
                "writes_memory": False,
                "control_flow": False,
            },
        )
        self.assertEqual(
            canonical_effect(decode_instruction_effect("arm", "str", ("x7", "[x1, x6, lsl #3]"))),
            {
                "registers": [],
                "writes_flags": False,
                "writes_memory": True,
                "control_flow": False,
            },
        )
        self.assertEqual(
            canonical_effect(decode_instruction_effect("x86", "adcq", ("rax", "qword ptr [r9]"))),
            {
                "registers": ["rax"],
                "writes_flags": True,
                "writes_memory": False,
                "control_flow": False,
            },
        )
        self.assertEqual(
            canonical_effect(decode_instruction_effect("x86", "mov", ("qword ptr [rsi]", "rax"))),
            {
                "registers": [],
                "writes_flags": False,
                "writes_memory": True,
                "control_flow": False,
            },
        )
        self.assertEqual(
            canonical_effect(decode_instruction_effect("x86", "push", ("rbx",))),
            {
                "registers": ["rsp"],
                "writes_flags": False,
                "writes_memory": True,
                "control_flow": False,
            },
        )
        with self.assertRaises(cache_mod.UnsupportedInstruction):
            decode_instruction_effect("arm", "made_up_op", ("x0",))


if __name__ == "__main__":
    unittest.main()
