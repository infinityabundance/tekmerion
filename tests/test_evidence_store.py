#!/usr/bin/env python3
"""Focused tests for T11.126.7 compact evidence store (tools/evidence_store.py).

Run directly:

    python3 tests/test_evidence_store.py

or with the stdlib runner:

    python3 -m unittest tests.test_evidence_store -v
"""

from __future__ import annotations

import contextlib
import hashlib
import io
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))

import evidence_store as es  # noqa: E402


def noise(n: int, seed: str = "s") -> bytes:
    """Deterministic high-entropy bytes for compression/rollback tests."""
    out = bytearray()
    i = 0
    while len(out) < n:
        out.extend(hashlib.sha256(f"{seed}:{i}".encode()).digest())
        i += 1
    return bytes(out[:n])


def run_cli(argv: list[str]) -> tuple[int, str, str]:
    out = io.StringIO()
    err = io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        rc = es.main(argv)
    return rc, out.getvalue(), err.getvalue()


class EvidenceStoreTests(unittest.TestCase):
    def make_store(self, td: str) -> Path:
        return Path(td) / "store"

    def test_pack_get_roundtrip_byte_identical_all_shapes(self):
        with tempfile.TemporaryDirectory() as td:
            base = Path(td)
            files = {
                "empty.bin": b"",
                "small.txt": b"hello world\n",
                "multi.bin": noise(12000, "multi") + b"tail" * 500,
                "text.json": json.dumps(
                    {"a": [{"x": i, "y": i / 3.0} for i in range(50)], "ok": True},
                    indent=2,
                    sort_keys=True,
                ).encode()
                + b"\n",
            }
            store = self.make_store(td)
            for name, data in files.items():
                (base / name).write_bytes(data)
            rc, out, err = run_cli(
                [
                    "pack",
                    str(store),
                    *[str(base / name) for name in files],
                    "--workload",
                    "unit",
                    "--kind",
                    "fixture",
                    "--ref",
                    "receipt:test",
                    "--chunk-min",
                    "512",
                    "--chunk-avg-bits",
                    "9",
                    "--chunk-max",
                    "2048",
                ]
            )
            self.assertEqual(rc, 0, err)
            manifest, raw = es.load_manifest(store)
            self.assertIsNotNone(manifest)
            self.assertEqual(len(manifest["entries"]), len(files))
            for entry in manifest["entries"]:
                rid = entry["id"]
                out_path = base / ("restored-" + os.path.basename(rid))
                rc, out, err = run_cli(
                    ["get", str(store), "--id", rid, "--out", str(out_path)]
                )
                self.assertEqual(rc, 0, err)
                original = (base / Path(rid).name).read_bytes()
                self.assertEqual(out_path.read_bytes(), original)
                self.assertEqual(
                    hashlib.sha256(out_path.read_bytes()).hexdigest(), entry["sha256"]
                )
            # multi-chunk file confirms chunking really split the input
            multi = next(e for e in manifest["entries"] if e["id"].endswith("multi.bin"))
            self.assertGreater(len(multi["chunks"]), 1)
            self.assertEqual(sum(multi["chunk_sizes"]), multi["size"])
            report = es.verify_store(store)
            self.assertTrue(report["ok"], report["errors"])
            self.assertEqual(report["entries_checked"], len(files))
            # Idempotent re-pack (same metadata) does not change manifest bytes.
            rc, out, err = run_cli(
                [
                    "pack",
                    str(store),
                    str(base / "small.txt"),
                    "--workload",
                    "unit",
                    "--kind",
                    "fixture",
                    "--ref",
                    "receipt:test",
                    "--chunk-min",
                    "512",
                    "--chunk-avg-bits",
                    "9",
                    "--chunk-max",
                    "2048",
                ]
            )
            self.assertEqual(rc, 0, err)
            self.assertIn("present", out)
            _m2, raw2 = es.load_manifest(store)
            self.assertEqual(hashlib.sha256(raw2).hexdigest(), hashlib.sha256(raw).hexdigest())

    def test_dedup_and_stats(self):
        with tempfile.TemporaryDirectory() as td:
            base = Path(td)
            store = self.make_store(td)
            data = b"".join(
                f"record {i:06d} payload text payload text\n".encode() for i in range(600)
            )
            a = base / "a.bin"
            b = base / "b.bin"
            a.write_bytes(data)
            b.write_bytes(data)
            es.pack_paths(
                store,
                [str(a)],
                workload="w",
                kind="k",
                refs=["r1"],
                chunk_min=512,
                chunk_avg_bits=9,
                chunk_max=2048,
            )
            es.pack_paths(
                store,
                [str(b)],
                workload="w",
                kind="k",
                refs=["r1", "r2"],
                chunk_min=512,
                chunk_avg_bits=9,
                chunk_max=2048,
            )
            stats = es.stats_store(store)
            self.assertEqual(stats["input_bytes"], 2 * len(data))
            self.assertEqual(stats["unique_raw_chunk_bytes"], len(data))
            self.assertEqual(stats["dedup_saved_raw_bytes"], len(data))
            self.assertGreater(stats["shared_chunks"], 0)
            self.assertLess(stats["stored_object_bytes"], len(data))
            self.assertTrue(stats["within_commit_limit"])
            self.assertTrue(es.verify_store(store)["ok"])

    def test_verify_detects_object_corruption_and_get_fails_cleanly(self):
        with tempfile.TemporaryDirectory() as td:
            base = Path(td)
            store = self.make_store(td)
            src = base / "data.bin"
            src.write_bytes(noise(6000, "corrupt"))
            es.pack_paths(
                store,
                [str(src)],
                chunk_min=512,
                chunk_avg_bits=9,
                chunk_max=2048,
            )
            manifest, _raw = es.load_manifest(store)
            entry = manifest["entries"][0]
            digest = entry["chunks"][0]
            obj = es.object_path(store, digest, manifest["settings"]["codec"])
            blob = bytearray(obj.read_bytes())
            blob[len(blob) // 2] ^= 0x55
            obj.write_bytes(bytes(blob))
            report = es.verify_store(store)
            self.assertFalse(report["ok"])
            self.assertTrue(
                any(e["code"] in ("object-corrupt", "entry-integrity") for e in report["errors"]),
                report["errors"],
            )
            rc, _out, _err = run_cli(["verify", str(store)])
            self.assertEqual(rc, 1)
            out_path = base / "should_not_exist"
            rc, _out, err = run_cli(
                ["get", str(store), "--id", entry["id"], "--out", str(out_path)]
            )
            self.assertEqual(rc, 1)
            self.assertIn("object-corrupt", err)
            self.assertFalse(out_path.exists())
            self.assertEqual(
                [p.name for p in base.iterdir() if p.name.startswith(".should_not_exist")],
                [],
            )

    def test_verify_detects_truncated_missing_and_manifest_tamper(self):
        for mode in ("truncate", "missing", "manifest"):
            with self.subTest(mode=mode), tempfile.TemporaryDirectory() as td:
                base = Path(td)
                store = self.make_store(td)
                src = base / "data.bin"
                src.write_bytes(noise(4000, mode))
                es.pack_paths(
                    store, [str(src)], chunk_min=512, chunk_avg_bits=9, chunk_max=2048
                )
                manifest, _raw = es.load_manifest(store)
                entry = manifest["entries"][0]
                digest = entry["chunks"][0]
                obj = es.object_path(store, digest, manifest["settings"]["codec"])
                if mode == "truncate":
                    obj.write_bytes(b"")
                    report = es.verify_store(store)
                    self.assertFalse(report["ok"])
                elif mode == "missing":
                    obj.unlink()
                    report = es.verify_store(store)
                    self.assertFalse(report["ok"])
                    self.assertTrue(any(e["code"] == "missing-object" for e in report["errors"]))
                else:
                    manifest["entries"][0]["sha256"] = "0" * 64
                    (store / "manifest.json").write_bytes(es._manifest_bytes(manifest))
                    with self.assertRaises(es.EvidenceStoreError) as cm:
                        es.verify_store(store)
                    self.assertEqual(cm.exception.code, "bad-manifest")
                    rc, _out, err = run_cli(["verify", str(store)])
                    self.assertEqual(rc, 1)
                    self.assertIn("bad-manifest", err)

    def test_get_refuses_overwrite_and_oversized_output(self):
        with tempfile.TemporaryDirectory() as td:
            base = Path(td)
            store = self.make_store(td)
            src = base / "data.bin"
            data = noise(3000, "get")
            src.write_bytes(data)
            es.pack_paths(store, [str(src)], chunk_min=512, chunk_avg_bits=9, chunk_max=2048)
            manifest, _raw = es.load_manifest(store)
            entry = manifest["entries"][0]
            out_path = base / "out.bin"
            out_path.write_bytes(b"keep me")
            rc, _out, err = run_cli(
                ["get", str(store), "--id", entry["id"], "--out", str(out_path)]
            )
            self.assertEqual(rc, 2)
            self.assertIn("output-exists", err)
            self.assertEqual(out_path.read_bytes(), b"keep me")
            rc, _out, err = run_cli(
                ["get", str(store), "--id", entry["id"], "--out", str(out_path), "--force"]
            )
            self.assertEqual(rc, 0, err)
            self.assertEqual(out_path.read_bytes(), data)
            rc, _out, err = run_cli(
                [
                    "get",
                    str(store),
                    "--id",
                    entry["id"],
                    "--out",
                    str(base / "too_big.bin"),
                    "--max-output-bytes",
                    "100",
                ]
            )
            self.assertEqual(rc, 2)
            self.assertIn("oversized-output", err)
            self.assertFalse((base / "too_big.bin").exists())
            rc, _out, err = run_cli(
                [
                    "get",
                    str(store),
                    "--id",
                    entry["id"],
                    "--out",
                    str(base / "allowed.bin"),
                    "--max-output-bytes",
                    "100",
                    "--allow-large-output",
                ]
            )
            self.assertEqual(rc, 0, err)
            self.assertEqual((base / "allowed.bin").read_bytes(), data)

    def test_refusal_of_forbidden_paths_and_protected_writes(self):
        self.assertTrue(es.is_forbidden_path("/repo/.bench/ml_files/a", Path("/repo")))
        self.assertTrue(
            es.is_forbidden_path("/repo/.bench/s2n-bignum/job/proofs/p.correct", Path("/repo"))
        )
        self.assertTrue(
            es.is_forbidden_path(".bench/toplevel-thms/foo.ml", Path("/repo"))
        )
        self.assertTrue(
            es.is_forbidden_path(
                "/repo/research/axis-a/proof-consultations.jsonl", Path("/repo")
            )
        )
        self.assertFalse(es.is_forbidden_path("/repo/research/receipts/a.json", Path("/repo")))
        self.assertTrue(
            es.is_protected_write_path("/repo/research/axis-a/ledger.csv", Path("/repo"))
        )
        self.assertTrue(es.is_protected_write_path("/repo/research/receipts/a.ots", Path("/repo")))
        self.assertTrue(es.is_protected_write_path("/repo/research/sealed/frozen.json", Path("/repo")))

        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            store = root / "store"
            protected_inputs = [
                root / ".bench" / "ml_files" / "x.bin",
                root / ".bench" / "s2n-bignum" / "job" / "proofs" / "p.bin",
                root / ".bench" / "toplevel-thms" / "x.ml",
                root / "research" / "axis-a" / "proof-consultations.jsonl",
            ]
            for p in protected_inputs:
                p.parent.mkdir(parents=True, exist_ok=True)
                p.write_bytes(b"x")
                with mock.patch.object(es, "REPO_ROOT", root):
                    rc, _out, err = run_cli(["pack", str(store), str(p)])
                self.assertEqual(rc, 2, (p, err))
                self.assertIn("forbidden-path", err)
                self.assertFalse((store / "manifest.json").exists())
            # get refuses writing to protected repository state
            normal = root / "data.bin"
            normal.write_bytes(noise(1000, "p"))
            with mock.patch.object(es, "REPO_ROOT", root):
                es.pack_paths(store, [str(normal)], chunk_min=256, chunk_avg_bits=8, chunk_max=1024)
                manifest, _raw = es.load_manifest(store)
                entry = manifest["entries"][0]
                target = root / "research" / "axis-a" / "out.bin"
                target.parent.mkdir(parents=True, exist_ok=True)
                rc, _out, err = run_cli(
                    ["get", str(store), "--id", entry["id"], "--out", str(target)]
                )
            self.assertEqual(rc, 2)
            self.assertIn("protected-path", err)
            self.assertFalse(target.exists())

    def test_refusal_of_oversized_input_and_store_limits_with_rollback(self):
        with tempfile.TemporaryDirectory() as td:
            base = Path(td)
            store = self.make_store(td)
            src = base / "big.bin"
            src.write_bytes(noise(2000, "big"))
            rc, _out, err = run_cli(
                ["pack", str(store), str(src), "--max-input-bytes", "100"]
            )
            self.assertEqual(rc, 2)
            self.assertIn("oversized-input", err)
            self.assertFalse((store / "manifest.json").exists())

            # A compressed object over the per-file store limit is refused and
            # no partial object/manifest is left behind.
            rc, _out, err = run_cli(
                [
                    "pack",
                    str(store),
                    str(src),
                    "--chunk-min",
                    "128",
                    "--chunk-avg-bits",
                    "7",
                    "--chunk-max",
                    "512",
                    "--max-store-file-bytes",
                    "64",
                ]
            )
            self.assertEqual(rc, 2)
            self.assertIn("object-too-large", err)
            self.assertFalse((store / "manifest.json").exists())
            self.assertEqual(
                [p for p in store.rglob("*") if p.is_file()] if store.exists() else [], []
            )

            # A manifest over the limit is refused and created objects roll back.
            text = base / "text.txt"
            text.write_bytes(b"a" * 1000)
            rc, _out, err = run_cli(
                ["pack", str(store), str(text), "--max-store-file-bytes", "300"]
            )
            self.assertEqual(rc, 2)
            self.assertIn("manifest-too-large", err)
            self.assertFalse((store / "manifest.json").exists())
            self.assertEqual(
                [p for p in store.rglob("*") if p.is_file()] if store.exists() else [], []
            )

    def test_symlink_refused(self):
        with tempfile.TemporaryDirectory() as td:
            base = Path(td)
            store = self.make_store(td)
            real = base / "real.txt"
            real.write_bytes(b"hello")
            link = base / "link.txt"
            link.symlink_to(real)
            rc, _out, err = run_cli(["pack", str(store), str(link)])
            self.assertEqual(rc, 2)
            self.assertIn("symlink-refused", err)
            self.assertFalse((store / "manifest.json").exists())

    def test_manifest_determinism_id_conflict_and_settings_mismatch(self):
        with tempfile.TemporaryDirectory() as td:
            base = Path(td)
            src = base / "a.txt"
            src.write_bytes(b"content one\n" * 100)
            store1 = base / "store1"
            store2 = base / "store2"
            es.pack_paths(store1, [str(src)], chunk_min=512, chunk_avg_bits=9, chunk_max=2048)
            es.pack_paths(store2, [str(src)], chunk_min=512, chunk_avg_bits=9, chunk_max=2048)
            m1, raw1 = es.load_manifest(store1)
            m2, raw2 = es.load_manifest(store2)
            self.assertEqual(raw1, raw2)
            other = base / "other.txt"
            other.write_bytes(b"content two\n")
            rc, _out, err = run_cli(
                ["pack", str(store1), str(other), "--id", m1["entries"][0]["id"]]
            )
            self.assertEqual(rc, 2)
            self.assertIn("id-conflict", err)
            rc, _out, err = run_cli(
                ["pack", str(store1), str(src), "--codec", "xz"]
            )
            self.assertEqual(rc, 2)
            self.assertIn("settings-mismatch", err)

    def test_index_lookup_all_keys_and_stale_index_refusal(self):
        with tempfile.TemporaryDirectory() as td:
            base = Path(td)
            store = self.make_store(td)
            a = base / "a.bin"
            b = base / "b.bin"
            a.write_bytes(noise(5000, "lookup"))
            b.write_bytes(noise(6000, "lookup2"))
            es.pack_paths(
                store,
                [str(a)],
                workload="tomont",
                kind="dev",
                refs=["receipt:alpha", "receipt:beta"],
                chunk_min=512,
                chunk_avg_bits=9,
                chunk_max=2048,
            )
            es.pack_paths(
                store,
                [str(b)],
                workload="tomont",
                kind="dev",
                refs=["receipt:alpha"],
                chunk_min=512,
                chunk_avg_bits=9,
                chunk_max=2048,
            )
            built = es.build_index(store)
            self.assertLessEqual(built["index_bytes"], es.MAX_COMMITTED_BLOB_BYTES)
            manifest, _raw = es.load_manifest(store)
            ea = next(e for e in manifest["entries"] if e["id"].endswith("a.bin"))
            digest = ea["sha256"]
            chunk_digest = ea["chunks"][0]
            by_id = es.lookup_index(store, entry_id=ea["id"])
            self.assertEqual([r["id"] for r in by_id["results"]], [ea["id"]])
            by_sha = es.lookup_index(store, sha256=digest)
            self.assertEqual(by_sha["results"][0]["id"], ea["id"])
            by_path = es.lookup_index(store, path=str(a))
            self.assertEqual(by_path["results"][0]["id"], ea["id"])
            by_wl = es.lookup_index(store, workload="tomont")
            self.assertEqual(len(by_wl["results"]), 2)
            by_ref = es.lookup_index(store, ref="receipt:beta")
            self.assertEqual([r["id"] for r in by_ref["results"]], [ea["id"]])
            by_chunk = es.lookup_index(store, chunk_digest=chunk_digest)
            self.assertEqual([r["id"] for r in by_chunk["results"]], [ea["id"]])
            by_digest = es.lookup_index(store, digest=chunk_digest)
            self.assertEqual([r["id"] for r in by_digest["results"]], [ea["id"]])
            self.assertEqual(es.lookup_index(store, entry_id="missing")["results"], [])

            c = base / "c.bin"
            c.write_bytes(noise(1000, "lookup3"))
            es.pack_paths(store, [str(c)], chunk_min=512, chunk_avg_bits=9, chunk_max=2048)
            with self.assertRaises(es.EvidenceStoreError) as cm:
                es.lookup_index(store, entry_id=ea["id"])
            self.assertEqual(cm.exception.code, "stale-index")
            rc, _out, err = run_cli(["lookup", str(store), "--id", ea["id"]])
            self.assertEqual(rc, 1)
            self.assertIn("stale-index", err)
            es.build_index(store)
            rc, out, err = run_cli(["lookup", str(store), "--workload", "tomont"])
            self.assertEqual(rc, 0, err)
            self.assertEqual(len(json.loads(out)["results"]), 2)

    def test_streaming_summary_json_matches_naive_and_chunking_invariant(self):
        doc = {
            "schema": "x",
            "rows": [
                {"a": i, "b": float(i) / 2.0, "flag": i % 2 == 0, "none": None, "s": "v"}
                for i in range(40)
            ],
            "nested": {"arr": [1, 2, 3, 4], "deep": {"k": -7}},
            "empty_list": [],
            "empty_obj": {},
        }
        data = json.dumps(doc, indent=2, sort_keys=True).encode() + b"\n"

        def naive_counts(obj):
            counts = {
                "objects": 0,
                "arrays": 0,
                "numbers": 0,
                "strings": 0,
                "booleans": 0,
                "nulls": 0,
            }

            def walk(v):
                if isinstance(v, dict):
                    counts["objects"] += 1
                    for x in v.values():
                        walk(x)
                elif isinstance(v, list):
                    counts["arrays"] += 1
                    for x in v:
                        walk(x)
                elif isinstance(v, bool):
                    counts["booleans"] += 1
                elif v is None:
                    counts["nulls"] += 1
                elif isinstance(v, (int, float)):
                    counts["numbers"] += 1
                elif isinstance(v, str):
                    counts["strings"] += 1

            walk(obj)
            return counts

        expected = naive_counts(doc)
        outputs = []
        for block_size in (1, 3, 17, 4096, len(data)):
            blocks = [data[i : i + block_size] for i in range(0, len(data), block_size)]
            summary = es.JsonStreamSummaryParser(es.SummaryAccumulator()).run(blocks)
            outputs.append(summary)
            for k, v in expected.items():
                self.assertEqual(summary["counts"][k], v, (k, block_size))
        for summary in outputs[1:]:
            self.assertEqual(
                {k: v for k, v in summary.items() if k != "source"},
                {k: v for k, v in outputs[0].items() if k != "source"},
            )
        s = outputs[0]
        self.assertEqual(
            s["top_level_keys"], ["empty_list", "empty_obj", "nested", "rows", "schema"]
        )
        self.assertEqual(s["array_stats"]["rows"], {"arrays": 1, "total_elements": 40, "max_length": 40})
        self.assertEqual(s["array_stats"]["nested.arr"]["max_length"], 4)
        self.assertEqual(s["numeric_fields"]["rows[].a"]["max"], 39)
        self.assertEqual(s["numeric_fields"]["rows[].b"]["min"], 0.0)
        self.assertEqual(s["numeric_fields"]["rows[].b"]["max"], 19.5)
        self.assertEqual(s["numeric_fields"]["nested.deep.k"]["min"], -7)
        # rows[] has one repeated schema signature: the repeated key metadata
        # is deduplicated to a single definition with count 40.
        self.assertEqual(len(s["schemas"]["rows[]"]), 1)
        self.assertEqual(next(iter(s["schemas"]["rows[]"].values())), 40)

    def test_streaming_summary_handles_non_finite_and_rejects_bad_json(self):
        data = b'{"a":1,"inf":Infinity,"ninf":-Infinity,"nan":NaN,"arr":[1,2]}'
        s = es.JsonStreamSummaryParser(es.SummaryAccumulator()).run(
            [data[i : i + 2] for i in range(0, len(data), 2)]
        )
        self.assertEqual(s["counts"]["non_finite_numbers"], 3)
        self.assertEqual(s["numeric_fields"]["inf"]["max"], None)
        self.assertEqual(s["numeric_fields"]["inf"]["non_finite"], 1)
        self.assertEqual(s["numeric_fields"]["a"]["max"], 1)
        self.assertEqual(s["array_stats"]["arr"]["total_elements"], 2)
        for bad in (b'{"a":}', b'{"a":1,}', b"[1,]", b'{"a":1', b"garbage"):
            with self.subTest(bad=bad):
                with self.assertRaises(es.EvidenceStoreError) as cm:
                    es.JsonStreamSummaryParser(es.SummaryAccumulator()).run([bad])
                self.assertEqual(cm.exception.code, "json-stream-error")

    def test_streaming_summary_jsonl(self):
        lines = (
            b'{"elapsed_s": 0.0, "memory_current_bytes": 10, "memory_peak_bytes": 10}\n'
            b'{"elapsed_s": 1.0, "memory_current_bytes": 30, "memory_peak_bytes": 50}\n'
            b"\n"
            b'{"elapsed_s": 2.0, "memory_current_bytes": 20, "memory_peak_bytes": 60}\n'
        )
        chunks = [lines[i : i + 7] for i in range(0, len(lines), 7)]
        s = es.summarize_jsonl_blocks(chunks)
        self.assertEqual(s["format"], "jsonl")
        self.assertEqual(s["records"], 3)
        self.assertEqual(s["counts"]["objects"], 3)
        self.assertEqual(s["numeric_fields"]["memory_peak_bytes"]["max"], 60)
        self.assertEqual(s["numeric_fields"]["memory_peak_bytes"]["min"], 10)
        self.assertEqual(s["numeric_fields"]["memory_peak_bytes"]["count"], 3)
        self.assertEqual(s["numeric_fields"]["elapsed_s"]["last"], 2.0)
        self.assertEqual(s["peak_metrics"][0]["max"], 60)

    def test_analyze_from_store_and_corruption_failure(self):
        with tempfile.TemporaryDirectory() as td:
            base = Path(td)
            store = self.make_store(td)
            doc = {
                "meta": {"task": "synthetic"},
                "parsed": {
                    "markers": [
                        {"seq": i, "cg_peak_bytes": 100 + i * 10, "rss_kb": 5}
                        for i in range(30)
                    ],
                    "objects": [{"seq": 1, "hash": "abc"} for _ in range(10)],
                },
            }
            src = base / "trace.json"
            src.write_bytes(json.dumps(doc, indent=2, sort_keys=True).encode() + b"\n")
            es.pack_paths(
                store, [str(src)], chunk_min=512, chunk_avg_bits=9, chunk_max=2048
            )
            manifest, _raw = es.load_manifest(store)
            entry = manifest["entries"][0]
            from_path = es.analyze_source(path=str(src))
            from_store = es.analyze_source(store=str(store), entry_id=entry["id"])
            for key in (
                "top_level_keys",
                "counts",
                "array_stats",
                "numeric_fields",
                "peak_metrics",
                "schema_defs",
                "distinct_keys",
            ):
                self.assertEqual(from_store[key], from_path[key], key)
            self.assertEqual(from_store["source_sha256"], entry["sha256"])
            self.assertEqual(from_store["bytes_read"], entry["size"])
            self.assertEqual(
                from_store["numeric_fields"]["parsed.markers[].cg_peak_bytes"]["max"], 390
            )
            # Corrupt one object: analyze of the store entry refuses.
            obj = es.object_path(store, entry["chunks"][0], manifest["settings"]["codec"])
            blob = bytearray(obj.read_bytes())
            blob[0] ^= 0xFF
            obj.write_bytes(bytes(blob))
            with self.assertRaises(es.EvidenceStoreError) as cm:
                es.analyze_source(store=str(store), entry_id=entry["id"])
            self.assertIn(cm.exception.code, ("object-corrupt", "integrity-failure"))

    def test_analyze_oversized_input_and_cli_aliases(self):
        with tempfile.TemporaryDirectory() as td:
            p = Path(td) / "data.json"
            p.write_bytes(b'{"a": [1, 2, 3]}')
            rc, out, err = run_cli(["analyze", str(p), "--max-input-bytes", "3"])
            self.assertEqual(rc, 2)
            self.assertIn("oversized-input", err)
            rc, out, err = run_cli(["stream-summary", str(p)])
            self.assertEqual(rc, 0, err)
            summary = json.loads(out)
            self.assertEqual(summary["array_stats"]["a"]["total_elements"], 3)
            self.assertEqual(summary["source"]["path"], str(p))

    def test_stats_and_verify_fail_on_missing_object(self):
        with tempfile.TemporaryDirectory() as td:
            base = Path(td)
            store = self.make_store(td)
            p = base / "x.bin"
            p.write_bytes(noise(2000, "stats"))
            es.pack_paths(store, [str(p)], chunk_min=256, chunk_avg_bits=8, chunk_max=1024)
            manifest, _raw = es.load_manifest(store)
            entry = manifest["entries"][0]
            for d in entry["chunks"][:1]:
                es.object_path(store, d, manifest["settings"]["codec"]).unlink()
            rc, _out, err = run_cli(["stats", str(store)])
            self.assertEqual(rc, 1)
            self.assertIn("missing-object", err)
            report = es.verify_store(store)
            self.assertFalse(report["ok"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
