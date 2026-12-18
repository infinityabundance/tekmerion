#!/usr/bin/env python3
"""Deterministic tests for the content-addressed lemma cache (T11.116.6).

These tests do not run HOL Light, do not start the fork server and do not read
human proof files.  They check:

* cache hit/miss and exact identity binding for every identity component;
* invalidation on statement, dependency, semantics/type/definition context,
  axiom policy, checker identity and algorithm/schema version changes;
* corrupt, tampered, poisoned, wrong-schema and symlinked entries refused;
* immutable namespace identity, sealed cross-task/development-cache refusals
  and prohibited provenance refusals;
* deterministic incremental impact reports (changed artifact and changed lemma);
* invalidated cache entries cannot satisfy admission;
* the CLI recheck/context/demo paths and the measured demo report.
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
from dataclasses import replace
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TOOLS = REPO / "tools"
sys.path.insert(0, str(TOOLS))
import lemma_cache as lc  # type: ignore

from lemma_cache import (  # type: ignore
    GRAPH_SCHEMA,
    PROTOCOL,
    REPORT_SCHEMA,
    CacheRefusal,
    LemmaCache,
    LemmaContext,
    build_identity_material,
    canonical_json,
    canonical_statement_digest,
    key_for_material,
    recheck_graph,
)

TOOL = TOOLS / "lemma_cache.py"


def hexd(label: str) -> str:
    return hashlib.sha256(label.encode("utf-8")).hexdigest()


def make_context(seed: str = "1") -> LemmaContext:
    return LemmaContext(
        semantics_digest=hexd(f"semantics-{seed}"),
        type_context_digest=hexd(f"type-{seed}"),
        definition_context_digest=hexd(f"definition-{seed}"),
        axiom_policy=("ETA_AX", "SELECT_AX", "INFINITY_AX"),
        checker_id=f"checker-{seed}",
        checker_digest=hexd(f"checker-digest-{seed}"),
        algorithm_digest=hexd(f"algorithm-{seed}"),
        algorithm_version="lemma-cache-incremental-v1",
    )


def make_result(material: dict, token: str = "ok") -> dict:
    proof = hashlib.sha256(
        ("proof:" + token + ":" + key_for_material(material)).encode("utf-8")
    ).hexdigest()
    return {
        "status": "proved",
        "proof_digest": proof,
        "steps": 1 + len(material["dependency_closure"]),
        "axioms_used": list(material["axiom_policy"]),
    }


def entry_path(cache: LemmaCache, key: str) -> Path:
    return cache.entries_dir / f"lemma-{key}.json"


def read_entry(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def write_entry(path: Path, entry: dict) -> None:
    os.chmod(path, 0o600)
    path.write_text(canonical_json(entry) + "\n", encoding="utf-8")
    os.chmod(path, 0o444)


def rewrite_hashes(entry: dict) -> dict:
    out = copy.deepcopy(entry)
    out.pop("entry_sha256", None)
    out["payload_sha256"] = hashlib.sha256(
        canonical_json(out["payload"]).encode("utf-8")
    ).hexdigest()
    out["entry_sha256"] = hashlib.sha256(
        canonical_json(out).encode("utf-8")
    ).hexdigest()
    return out


def small_graph() -> dict:
    return {
        "schema": GRAPH_SCHEMA,
        "nodes": [
            {"id": "A0", "kind": "artifact", "digest": hexd("artifact-0")},
            {"id": "A1", "kind": "artifact", "digest": hexd("artifact-1")},
            {
                "id": "L1",
                "kind": "lemma",
                "statement": "forall x. x = x",
                "depends_on": ["A0"],
            },
            {
                "id": "L2",
                "kind": "lemma",
                "statement": "forall x y. x = y ==> y = x",
                "depends_on": ["L1"],
            },
            {
                "id": "L3",
                "kind": "lemma",
                "statement": "forall x. x + 0 = x",
                "depends_on": [],
            },
            {
                "id": "O1",
                "kind": "obligation",
                "statement": "ensures add 0 x = x",
                "depends_on": ["A0", "L2"],
            },
            {
                "id": "O2",
                "kind": "obligation",
                "statement": "ensures sub x x = 0",
                "depends_on": ["A1"],
            },
        ],
    }


class LemmaCacheTests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory(prefix="tekmerion-lemma-cache-")
        self.root = Path(self.tmp.name)

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def make_cache(
        self,
        *,
        mode: str = "development",
        task_id: str = "task-a",
        ctx: LemmaContext | None = None,
        root: Path | None = None,
    ) -> LemmaCache:
        return LemmaCache(
            root or (self.root / "cache"),
            context=ctx or make_context(),
            mode=mode,
            task_id=task_id,
        )

    def test_cache_hit_miss_and_exact_identity_binding(self) -> None:
        cache = self.make_cache()
        statement = "forall x. x + 0 = x"
        dep = hexd("dependency-1")
        key, material = cache.lemma_key(
            statement=statement, dependencies=[dep]
        )
        self.assertEqual(material["statement_digest"], canonical_statement_digest(statement))
        self.assertEqual(material["dependency_closure"], [dep])
        self.assertEqual(material["protocol"], PROTOCOL)
        self.assertIsNone(cache.get(statement=statement, dependencies=[dep]))
        self.assertEqual(cache.stats.misses, 1)
        self.assertEqual(cache.stats.hits, 0)

        result = make_result(material)
        self.assertTrue(
            cache.put_result(
                statement=statement, dependencies=[dep], result=result
            )
        )
        payload = cache.get(statement=statement, dependencies=[dep])
        assert payload is not None
        self.assertEqual(payload["statement_digest"], material["statement_digest"])
        self.assertEqual(payload["result"]["proof_digest"], result["proof_digest"])
        self.assertEqual(cache.stats.hits, 1)

        # Idempotent re-store is allowed; conflicting immutable content is refused.
        self.assertFalse(
            cache.put_result(
                statement=statement, dependencies=[dep], result=result
            )
        )
        with self.assertRaises(CacheRefusal) as raised:
            cache.put_result(
                statement=statement,
                dependencies=[dep],
                result=make_result(material, token="different"),
            )
        self.assertEqual(raised.exception.reason, "immutable-entry-conflict")

        # Statement and dependency changes change the key and miss.
        key_stmt, _ = cache.lemma_key(
            statement="forall x. x + 1 = x", dependencies=[dep]
        )
        self.assertNotEqual(key_stmt, key)
        self.assertIsNone(
            cache.get(statement="forall x. x + 1 = x", dependencies=[dep])
        )
        key_dep, _ = cache.lemma_key(
            statement=statement, dependencies=[hexd("dependency-2")]
        )
        self.assertNotEqual(key_dep, key)
        self.assertIsNone(
            cache.get(statement=statement, dependencies=[hexd("dependency-2")])
        )

        # Each identity component independently invalidates the key.
        variants = {
            "semantics_digest": replace(
                cache.context, semantics_digest=hexd("changed-semantics")
            ),
            "type_context_digest": replace(
                cache.context, type_context_digest=hexd("changed-type")
            ),
            "definition_context_digest": replace(
                cache.context, definition_context_digest=hexd("changed-definition")
            ),
            "axiom_policy": replace(
                cache.context, axiom_policy=("CUT_AX", "ETA_AX")
            ),
            "checker_id": replace(cache.context, checker_id="other-checker"),
            "checker_digest": replace(
                cache.context, checker_digest=hexd("changed-checker")
            ),
            "algorithm_digest": replace(
                cache.context, algorithm_digest=hexd("changed-algorithm")
            ),
            "algorithm_version": replace(
                cache.context, algorithm_version="lemma-cache-v2"
            ),
        }
        for field_name, ctx_variant in variants.items():
            other = LemmaCache(
                self.root / "cache",
                context=ctx_variant,
                mode="development",
                task_id="task-a",
            )
            other_key, other_material = other.lemma_key(
                statement=statement, dependencies=[dep]
            )
            self.assertNotEqual(other_key, key, f"{field_name} did not change key")
            self.assertIsNone(
                other.get(statement=statement, dependencies=[dep]),
                f"{field_name} did not miss",
            )
            self.assertNotEqual(
                key_for_material(other_material),
                key_for_material(material),
                f"{field_name} did not change material",
            )

        # Schema version is bound into the key material too.
        next_schema_material = build_identity_material(
            canonical_statement_digest(statement),
            [dep],
            cache.context,
            schema_version=lc.SCHEMA_VERSION + 1,
        )
        self.assertNotEqual(
            key_for_material(next_schema_material), key
        )

    def test_corrupt_tampered_and_poisoned_entries_are_refused(self) -> None:
        cache = self.make_cache()
        statement = "forall x. x + 0 = x"
        dep = hexd("dep")
        key, material = cache.lemma_key(statement=statement, dependencies=[dep])
        result = make_result(material)
        cache.put_result(statement=statement, dependencies=[dep], result=result)
        path = entry_path(cache, key)
        original = path.read_text(encoding="utf-8")
        entry = read_entry(path)

        def restore() -> None:
            os.chmod(path, 0o600)
            path.write_text(original, encoding="utf-8")
            os.chmod(path, 0o444)

        def expect(reason: str) -> None:
            with self.assertRaises(CacheRefusal) as raised:
                cache.get(statement=statement, dependencies=[dep])
            self.assertEqual(raised.exception.reason, reason)

        # Malformed JSON.
        os.chmod(path, 0o600)
        path.write_text("{not-json", encoding="utf-8")
        expect("malformed-entry")
        restore()

        # Payload tamper without recomputing hashes.
        tampered = copy.deepcopy(entry)
        tampered["payload"]["result"]["status"] = "unproved"
        write_entry(path, tampered)
        expect("entry-hash-mismatch")
        restore()

        # Recomputed entry hash but stale payload hash.
        tampered = copy.deepcopy(entry)
        tampered["payload"]["result"]["steps"] = 99
        tampered.pop("entry_sha256", None)
        tampered["entry_sha256"] = hashlib.sha256(
            canonical_json(tampered).encode("utf-8")
        ).hexdigest()
        write_entry(path, tampered)
        expect("payload-hash-mismatch")
        restore()

        # Wrong schema version with all hashes recomputed.
        poisoned = copy.deepcopy(entry)
        poisoned["schema_version"] = 999
        write_entry(path, rewrite_hashes(poisoned))
        expect("schema-version-mismatch")
        restore()

        # Prohibited provenance term.
        poisoned = copy.deepcopy(entry)
        poisoned["provenance"]["tags"] = ["target-certificate"]
        write_entry(path, rewrite_hashes(poisoned))
        expect("prohibited-provenance")
        restore()

        # Wrong capability.
        poisoned = copy.deepcopy(entry)
        poisoned["capability"] = "generic-instruction-effect"
        write_entry(path, rewrite_hashes(poisoned))
        expect("capability-refused")
        restore()

        # Wrong provenance source in development mode.
        poisoned = copy.deepcopy(entry)
        poisoned["provenance"]["source"] = "sealed-task-local-recheck"
        write_entry(path, rewrite_hashes(poisoned))
        expect("provenance-source-refused")
        restore()

        # Payload statement digest mismatch with recomputed hashes.
        poisoned = copy.deepcopy(entry)
        poisoned["payload"]["statement_digest"] = hexd("different-statement")
        write_entry(path, rewrite_hashes(poisoned))
        expect("payload-mismatch")
        restore()

        # Key-material tamper with recomputed hashes.
        poisoned = copy.deepcopy(entry)
        poisoned["key_material"]["checker_id"] = "other-checker"
        write_entry(path, rewrite_hashes(poisoned))
        expect("key-material-mismatch")
        restore()

        # Non-canonical result (axiom outside policy) is refused on load.
        poisoned = copy.deepcopy(entry)
        poisoned["payload"]["result"]["axioms_used"] = ["OUTSIDE_AX"]
        write_entry(path, rewrite_hashes(poisoned))
        expect("payload-schema-mismatch")
        restore()

        # Symlinked entry is refused fail-closed.
        path.unlink()
        target = self.root / "elsewhere.json"
        target.write_text(original, encoding="utf-8")
        path.symlink_to(target)
        expect("symlink-refused")
        path.unlink()
        os.chmod(target, 0o600)
        target.write_text(original, encoding="utf-8")
        path.write_text(original, encoding="utf-8")
        os.chmod(path, 0o444)

        # Namespace identity tamper is refused on open.
        identity = cache.namespace_dir / ".namespace.json"
        identity_entry = read_entry(identity)
        identity_entry["task_id"] = "task-other"
        os.chmod(identity, 0o600)
        identity.write_text(canonical_json(identity_entry) + "\n", encoding="utf-8")
        with self.assertRaises(CacheRefusal) as raised:
            self.make_cache(task_id="task-a")
        self.assertEqual(raised.exception.reason, "namespace-identity-mismatch")

    def test_sealed_policy_refuses_cross_task_and_dev_entries(self) -> None:
        statement = "forall x. x + 0 = x"
        dep = hexd("dep")
        ctx = make_context()
        task_a = LemmaCache(
            self.root / "sealed", context=ctx, mode="sealed", task_id="sealed-a"
        )
        task_b = LemmaCache(
            self.root / "sealed", context=ctx, mode="sealed", task_id="sealed-b"
        )
        key, material = task_a.lemma_key(statement=statement, dependencies=[dep])
        task_a.put_result(statement=statement, dependencies=[dep], result=make_result(material))
        source_path = entry_path(task_a, key)
        cross_path = entry_path(task_b, key)

        # Cross-task sealed entry refused.
        shutil.copyfile(source_path, cross_path)
        with self.assertRaises(CacheRefusal) as raised:
            task_b.get(statement=statement, dependencies=[dep])
        self.assertEqual(raised.exception.reason, "sealed-cross-task-reuse")

        # Development-scoped entry copied into a sealed namespace refused.
        dev = LemmaCache(
            self.root / "dev", context=ctx, mode="development", task_id="sealed-b"
        )
        dev.put_result(statement=statement, dependencies=[dep], result=make_result(material))
        shutil.copyfile(entry_path(dev, key), cross_path)
        with self.assertRaises(CacheRefusal) as raised:
            task_b.get(statement=statement, dependencies=[dep])
        self.assertEqual(raised.exception.reason, "sealed-cross-task-reuse")

        # Development provenance copied with a rewritten sealed scope is refused
        # by the explicit sealed provenance source.
        dev_entry = read_entry(entry_path(dev, key))
        poisoned = copy.deepcopy(dev_entry)
        poisoned["scope"] = {
            "mode": "sealed",
            "namespace": "task-sealed-b",
            "task_id": "sealed-b",
        }
        write_entry(cross_path, rewrite_hashes(poisoned))
        with self.assertRaises(CacheRefusal) as raised:
            task_b.get(statement=statement, dependencies=[dep])
        self.assertEqual(raised.exception.reason, "sealed-provenance-refused")

        # Sealed task-local reuse still works.
        self.assertIsNotNone(task_a.get(statement=statement, dependencies=[dep]))

        # Sealed mode refuses a shared namespace outright.
        with self.assertRaises(CacheRefusal) as raised:
            LemmaCache(
                self.root / "sealed",
                context=ctx,
                mode="sealed",
                task_id="sealed-a",
                namespace="shared",
            )
        self.assertEqual(raised.exception.reason, "sealed-namespace-refused")

        # Development/production remain task-local; a foreign namespace is refused.
        with self.assertRaises(CacheRefusal) as raised:
            LemmaCache(
                self.root / "dev",
                context=ctx,
                mode="development",
                task_id="task-a",
                namespace="task-other",
            )
        self.assertEqual(raised.exception.reason, "namespace-outside-task")

    def test_incremental_impact_report_is_deterministic(self) -> None:
        graph = small_graph()
        ctx = make_context()

        def run_sequence(root: Path) -> tuple[dict, dict, dict, dict, list[str]]:
            calls: list[str] = []

            def rechecker(node, material):
                calls.append(node["id"])
                return make_result(material)

            cache = LemmaCache(
                root, context=ctx, mode="development", task_id="task-inc"
            )
            cold = recheck_graph(cache, graph, rechecker=rechecker)
            warm = recheck_graph(cache, graph, rechecker=rechecker)
            changed_graph = copy.deepcopy(graph)
            artifact = next(
                node for node in changed_graph["nodes"] if node["id"] == "A0"
            )
            artifact["digest"] = hexd("changed-artifact-0")
            inc_artifact = recheck_graph(
                cache,
                changed_graph,
                changed_ids=["A0"],
                rechecker=rechecker,
            )
            lemma_graph = copy.deepcopy(graph)
            lemma = next(
                node for node in lemma_graph["nodes"] if node["id"] == "L1"
            )
            lemma["statement"] = lemma["statement"] + " (* changed *)"
            lemma.pop("statement_digest", None)
            inc_lemma = recheck_graph(
                cache,
                lemma_graph,
                changed_ids=["L1"],
                rechecker=rechecker,
            )
            return cold, warm, inc_artifact, inc_lemma, calls

        cold1, warm1, art1, lem1, calls1 = run_sequence(self.root / "one")
        cold2, warm2, art2, lem2, calls2 = run_sequence(self.root / "two")

        self.assertEqual(canonical_json(cold1), canonical_json(cold2))
        self.assertEqual(canonical_json(warm1), canonical_json(warm2))
        self.assertEqual(canonical_json(art1), canonical_json(art2))
        self.assertEqual(canonical_json(lem1), canonical_json(lem2))
        self.assertEqual(calls1, calls2)
        self.assertEqual(art1["report_digest"], art2["report_digest"])
        self.assertEqual(lem1["report_digest"], lem2["report_digest"])

        self.assertEqual(cold1["schema"], REPORT_SCHEMA)
        self.assertEqual(cold1["counts"]["rechecker_calls"], 5)
        self.assertEqual(cold1["counts"]["reused"], 0)
        self.assertEqual(len(cold1["revalidated"]), 5)
        self.assertEqual(warm1["counts"]["rechecker_calls"], 0)
        self.assertEqual(warm1["counts"]["cache_hits"], 5)
        self.assertEqual(len(warm1["reused"]), 5)

        # Changed artifact A0 affects L1, L2 and O1; O2 and L3 are unaffected.
        self.assertEqual(art1["changed_nodes"], ["A0"])
        self.assertEqual(art1["affected_lemmas"], ["L1", "L2"])
        self.assertEqual(art1["affected_obligations"], ["O1"])
        self.assertEqual(art1["unaffected_lemmas"], ["L3"])
        self.assertEqual(art1["unaffected_obligations"], ["O2"])
        self.assertEqual(art1["counts"]["forced_revalidations"], 3)
        self.assertEqual(art1["counts"]["rechecker_calls"], 3)
        self.assertEqual(art1["counts"]["cache_hits"], 2)
        self.assertEqual(art1["counts"]["reused"], 2)
        self.assertEqual(art1["reused"], ["L3", "O2"])
        self.assertEqual(art1["revalidated"], ["L1", "L2", "O1"])
        self.assertTrue(art1["admission_ok"])

        # Changed lemma L1 affects L1, L2 and O1; O2 and L3 are unaffected.
        self.assertEqual(lem1["changed_nodes"], ["L1"])
        self.assertEqual(lem1["affected_lemmas"], ["L1", "L2"])
        self.assertEqual(lem1["affected_obligations"], ["O1"])
        self.assertEqual(lem1["unaffected_lemmas"], ["L3"])
        self.assertEqual(lem1["unaffected_obligations"], ["O2"])
        self.assertEqual(lem1["counts"]["rechecker_calls"], 3)
        self.assertEqual(lem1["counts"]["cache_hits"], 2)
        self.assertTrue(lem1["admission_ok"])

    def test_invalidated_cache_cannot_satisfy_admission(self) -> None:
        graph = small_graph()
        ctx_a = make_context("a")
        cache_a = LemmaCache(
            self.root / "cache", context=ctx_a, mode="development", task_id="task-admit"
        )
        cold = recheck_graph(cache_a, graph)
        self.assertTrue(cold["admission_ok"])
        self.assertEqual(cold["counts"]["rechecker_calls"], 5)

        # A new environment context has different keys; the old entries remain on
        # disk but cannot satisfy admission.
        ctx_b = replace(ctx_a, semantics_digest=hexd("semantics-b"))
        cache_b = LemmaCache(
            self.root / "cache", context=ctx_b, mode="development", task_id="task-admit"
        )
        statement = "forall x. x + 0 = x"
        self.assertIsNotNone(cache_a.get(statement=statement))
        self.assertIsNone(cache_b.get(statement=statement))
        with self.assertRaises(CacheRefusal) as raised:
            recheck_graph(cache_b, graph, allow_revalidate=False)
        self.assertEqual(raised.exception.reason, "admission-refused-cache-miss")

        # Revalidation under the new identity stores current entries; admission
        # then succeeds and only reuses valid current-key entries.
        refreshed = recheck_graph(cache_b, graph)
        self.assertTrue(refreshed["admission_ok"])
        self.assertEqual(refreshed["counts"]["rechecker_calls"], 5)
        admitted = recheck_graph(cache_b, graph, allow_revalidate=False)
        self.assertTrue(admitted["admission_ok"])
        self.assertEqual(admitted["counts"]["reused"], 5)
        self.assertEqual(admitted["counts"]["rechecker_calls"], 0)

        # An affected node cannot satisfy admission from cache even when its
        # current-key entry exists.
        with self.assertRaises(CacheRefusal) as raised:
            recheck_graph(
                cache_b,
                graph,
                changed_ids=["L3"],
                allow_revalidate=False,
            )
        self.assertEqual(raised.exception.reason, "admission-refused-affected-node")

        # A changed statement without a changed-id hint is a current-key miss.
        changed_graph = copy.deepcopy(graph)
        lemma = next(node for node in changed_graph["nodes"] if node["id"] == "L3")
        lemma["statement"] = lemma["statement"] + " (* changed *)"
        lemma.pop("statement_digest", None)
        with self.assertRaises(CacheRefusal) as raised:
            recheck_graph(cache_b, changed_graph, allow_revalidate=False)
        self.assertEqual(raised.exception.reason, "admission-refused-cache-miss")

        # A tampered current entry is refused during recheck, never reused.
        key, _ = cache_b.lemma_key(statement=statement)
        path = entry_path(cache_b, key)
        tampered = read_entry(path)
        tampered["payload"]["result"]["steps"] = 777
        write_entry(path, tampered)
        with self.assertRaises(CacheRefusal) as raised:
            recheck_graph(cache_b, graph, allow_revalidate=False)
        self.assertEqual(raised.exception.reason, "entry-hash-mismatch")
        with self.assertRaises(CacheRefusal) as raised:
            recheck_graph(cache_b, graph)
        self.assertEqual(raised.exception.reason, "entry-hash-mismatch")

    def test_cli_recheck_context_and_demo(self) -> None:
        # Context CLI prints real pinned sources.
        proc = subprocess.run(
            [sys.executable, str(TOOL), "context"],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        context_doc = json.loads(proc.stdout)
        self.assertIn("context", context_doc)
        ctx = lc.lemma_context_from_dict(context_doc["context"])
        self.assertGreaterEqual(len(ctx.axiom_policy), 1)

        graph_path = self.root / "graph.json"
        graph_path.write_text(json.dumps(small_graph()), encoding="utf-8")
        workdir = self.root / "recheck"
        out = self.root / "report.json"
        proc = subprocess.run(
            [
                sys.executable,
                str(TOOL),
                "recheck",
                "--graph",
                str(graph_path),
                "--workdir",
                str(workdir),
                "--mode",
                "development",
                "--task-id",
                "cli-test",
                "--out",
                str(out),
            ],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        report = json.loads(out.read_text(encoding="utf-8"))
        self.assertEqual(report["counts"]["rechecker_calls"], 5)
        self.assertTrue(report["admission_ok"])

        proc = subprocess.run(
            [
                sys.executable,
                str(TOOL),
                "recheck",
                "--graph",
                str(graph_path),
                "--workdir",
                str(workdir),
                "--mode",
                "development",
                "--task-id",
                "cli-test",
                "--admit-only",
            ],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        warm = json.loads(proc.stdout)
        self.assertEqual(warm["counts"]["reused"], 5)
        self.assertEqual(warm["counts"]["rechecker_calls"], 0)

        proc = subprocess.run(
            [
                sys.executable,
                str(TOOL),
                "recheck",
                "--graph",
                str(graph_path),
                "--workdir",
                str(workdir),
                "--mode",
                "development",
                "--task-id",
                "cli-test",
                "--changed",
                "L3",
                "--admit-only",
            ],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertNotEqual(proc.returncode, 0)
        self.assertIn("admission-refused-affected-node", proc.stderr)

        # Demo CLI on committed evidence/lemma records.
        demo_dir = self.root / "demo"
        demo_out = self.root / "demo-report.json"
        proc = subprocess.run(
            [
                sys.executable,
                str(TOOL),
                "demo",
                "--workdir",
                str(demo_dir),
                "--mode",
                "development",
                "--task-id",
                "cli-demo",
                "--out",
                str(demo_out),
            ],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        demo = json.loads(demo_out.read_text(encoding="utf-8"))
        self.assertEqual(demo["graph"]["obligations"], 279)
        self.assertEqual(demo["graph"]["lemmas"], 12)
        total = demo["graph"]["cached_obligations_and_lemmas"]
        self.assertEqual(total, 291)
        self.assertEqual(demo["scenarios"]["cold"]["counts"]["rechecker_calls"], total)
        self.assertEqual(demo["scenarios"]["warm"]["counts"]["rechecker_calls"], 0)
        self.assertEqual(demo["scenarios"]["warm"]["counts"]["reused"], total)
        artifact_dependents = demo["changes"]["artifact_dependents"]
        self.assertEqual(
            demo["scenarios"]["incremental_artifact"]["counts"]["rechecker_calls"],
            artifact_dependents,
        )
        self.assertEqual(
            demo["scenarios"]["incremental_artifact"]["counts"]["reused"],
            total - artifact_dependents,
        )
        self.assertEqual(
            demo["scenarios"]["incremental_lemma"]["counts"]["rechecker_calls"], 2
        )
        self.assertEqual(
            demo["scenarios"]["incremental_lemma"]["affected_lemmas"], 2
        )
        for name in ("cold", "warm", "incremental_artifact", "incremental_lemma"):
            self.assertTrue(demo["scenarios"][name]["admission_ok"])
        self.assertEqual(
            demo["reuse_savings"]["warm_rechecker_calls_avoided"], total
        )
        self.assertEqual(len(demo["deterministic_digest"]), 64)

        # The deterministic view is stable across a second fresh demo run.
        demo_dir2 = self.root / "demo2"
        proc2 = subprocess.run(
            [
                sys.executable,
                str(TOOL),
                "demo",
                "--workdir",
                str(demo_dir2),
                "--mode",
                "development",
                "--task-id",
                "cli-demo",
            ],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(proc2.returncode, 0, proc2.stderr)
        demo2 = json.loads(proc2.stdout)
        self.assertEqual(
            demo["deterministic_digest"], demo2["deterministic_digest"]
        )


if __name__ == "__main__":
    unittest.main()
