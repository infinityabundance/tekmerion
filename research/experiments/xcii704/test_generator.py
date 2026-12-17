#!/usr/bin/env python3
"""Unit tests for the XCII.704 fresh seed-6923 cmadd register generator helpers.

Run: ``python3 research/experiments/xcii704/test_generator.py``
"""

import hashlib
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve()
REPO = HERE.parents[3]
sys.path.insert(0, str(HERE.parent))
import generate_cmadd_variants as gv  # noqa: E402


class FreshCmaddGeneratorTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.original_source = gv.ORIGINAL_SRC.read_text()
        cls.frozen_query = gv.FROZEN_QUERY.read_text()
        proc = subprocess.run(
            ["/usr/bin/gcc", "-E", f"-I{gv.INCLUDE}", str(gv.ORIGINAL_SRC)],
            capture_output=True)
        if proc.returncode != 0:
            raise RuntimeError(proc.stderr.decode())
        cls.plain_text = gv.am.clean_preprocessed(proc.stdout.decode())

    def test_frozen_layout_and_query_determinism(self):
        self.assertEqual(gv.parse_query_layout(self.frozen_query), (0x80, 0x1, 0x7E))
        self.assertEqual(gv.parse_frozen_layout(self.frozen_query), (0x80, 0x7E))
        self.assertEqual(
            gv.generate_cmadd_query(self.frozen_query, 0x80, 0x7E),
            self.frozen_query,
        )
        query = gv.generate_cmadd_query(self.frozen_query, 0x82, 0x7F,
                                        entry_label=2,
                                        maychange_add_regs=["R14"])
        self.assertEqual(gv.parse_query_layout(query), (0x82, 0x2, 0x7F))
        changed = [
            i + 1 for i, (a, b) in enumerate(zip(
                self.frozen_query.splitlines(), query.splitlines())) if a != b
        ]
        self.assertEqual(changed, [2, 6, 10, 15])
        self.assertIn("read RIP s = word(pc + 0x2)", query)
        self.assertNotIn("read RIP s = word(pc + 0x1)", query)
        self.assertIn("word(pc + 0x7f)", query)
        self.assertIn("MAYCHANGE [RIP; RAX; RDI; RCX; RDX; R9; R10; R11; RBX; R14]", query)
        self.assertIn("(MAYCHANGE [RIP; RAX; RDI; RCX; RDX; R9; R10; R11; RBX; R14] ,,", query)
        # Deterministic output and no other term changes.
        self.assertEqual(query, gv.generate_cmadd_query(
            self.frozen_query, 0x82, 0x7F, entry_label=2,
            maychange_add_regs=["R14"]))
        self.assertEqual(
            query.replace("(word pc,0x82)", "(word pc,0x80)")
                 .replace("word(pc + 0x2)", "word(pc + 0x1)")
                 .replace("word(pc + 0x7f)", "word(pc + 0x7e)")
                 .replace("MAYCHANGE [RIP; RAX; RDI; RCX; RDX; R9; R10; R11; RBX; R14]",
                          "MAYCHANGE [RIP; RAX; RDI; RCX; RDX; R9; R10; R11; RBX]"),
            self.frozen_query)
        # Adding an already-allowed register changes nothing.
        self.assertEqual(
            query, gv.generate_cmadd_query(
                self.frozen_query, 0x82, 0x7F, entry_label=2,
                maychange_add_regs=["R14", "R10", "RBX"]))
        with self.assertRaises(RuntimeError):
            gv.generate_cmadd_query(self.frozen_query, 0x80, 0x7E,
                                    maychange_add_regs=["bad;reg"])

    def test_exact_layout_decodes_original_and_wide_push_entry(self):
        layout = gv.derive_layout(gv.ORIGINAL_OBJ)
        self.assertEqual(layout["ret_full"], 0x83)
        self.assertEqual(layout["ret_stripped"], 0x7F)
        self.assertEqual(layout["span"], 0x80)
        self.assertEqual(layout["entry_label"], 1)
        self.assertEqual(layout["exit_label"], 0x7E)
        self.assertEqual(layout["epilogue_pop_count"], 1)
        self.assertEqual(layout["epilogue_pops"], ["pop"])

        pool = gv.decode_register_pool(self.original_source, gv.ORIGINAL_OBJ)
        item = next(x for x in gv.fresh_register_assignments(pool)
                    if x["save_slot"] == "r12")
        text, _ = gv.rewrite_cmadd_register_source(
            self.original_source, item["role_map"], item["save_slot"])
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            src = tmp / "variant.S"
            obj = tmp / "variant.o"
            src.write_text(text)
            ok, err = gv.gv.assemble(src, obj)
            self.assertTrue(ok, err)
            layout = gv.derive_layout(obj)
            self.assertEqual(layout["epilogue_pop_count"], 1)
            self.assertEqual(layout["ret_stripped"], 0x81)
            self.assertEqual(layout["span"], 0x82)
            self.assertEqual(layout["entry_label"], 2)
            self.assertEqual(layout["exit_label"], 0x7F)

    def test_fresh_seed_6923_and_prior_disjointness(self):
        self.assertEqual(gv.EXPERIMENT, "XCII.704")
        self.assertEqual(gv.TAG, "xcii704")
        self.assertEqual(gv.SEED_REGISTER, 6923)
        self.assertNotIn(gv.SEED_REGISTER, gv.PRIOR_SEEDS)
        for prior in (464, 4641, 4661, 5331, 5334, 5335, 5336,
                      6551, 6553, 6641, 6663, 6691, 6692, 6721,
                      6911, 6912, 6921, 6922):
            self.assertIn(prior, gv.PRIOR_SEEDS)

    def test_register_pool_is_widened_and_decoded_from_object(self):
        pool = gv.decode_register_pool(self.original_source, gv.ORIGINAL_OBJ)
        self.assertEqual(
            pool["allocatable_pool"],
            ["rbx", "r10", "r11", "r12", "r13", "r14", "r15"],
        )
        self.assertEqual(pool["caller_saved_pool"], ["r10", "r11"])
        self.assertEqual(
            pool["callee_saved_pool"], ["rbx", "r12", "r13", "r14", "r15"])
        self.assertEqual(pool["save_slot_capacity"], 1)
        self.assertEqual(pool["safe_assignments_total"], 30)
        fresh = gv.fresh_register_assignments(pool)
        self.assertEqual(len(fresh), 24)
        for item in fresh:
            roles = item["role_map"]
            self.assertEqual(sorted(roles.values()),
                             sorted(["r10", "r11", item["save_slot"]]))
            self.assertIn(item["save_slot"], {"r12", "r13", "r14", "r15"})
            self.assertNotEqual(roles, gv.ORIGINAL_FREE)
            self.assertNotEqual(set(roles.values()), {"r10", "r11", "rbx"})
            for reg in roles.values():
                self.assertNotIn(reg, gv.FIXED_ABI.values())

    def test_register_rewrite_rebinds_define_alias_and_save_slot(self):
        pool = gv.decode_register_pool(self.original_source, gv.ORIGINAL_OBJ)
        spec = next(gv.register_permutation_specs(
            self.original_source, gv.SEED_REGISTER, pool))
        roles = spec["meta"]["role_map"]
        save = spec["meta"]["save_slot"]
        text = spec["source"]
        for role in ("i", "h", "r"):
            self.assertIn(f"#define {role} {roles[role]}", text)
        self.assertIn(f"#define ishort {gv.alias32(roles['i'])}", text)
        self.assertIn(f"#define hshort {gv.alias32(roles['h'])}", text)
        self.assertIn(f"CFI_PUSH({save})", text)
        self.assertIn(f"CFI_POP({save})", text)
        self.assertNotIn("CFI_PUSH(rbx)", text)
        self.assertNotIn("CFI_POP(rbx)", text)
        for role, reg in gv.FIXED_ABI.items():
            self.assertIn(f"#define {role} {reg}", text)
        changed_fields = {c["field"] for c in spec["meta"]["changed_lines"]}
        self.assertIn("CFI_PUSH", changed_fields)
        self.assertIn("CFI_POP", changed_fields)
        self.assertTrue(any(f.startswith("define:") for f in changed_fields))
        self.assertGreaterEqual(len(changed_fields), 3)

    def test_register_rewrite_refusals(self):
        with self.assertRaises(RuntimeError):
            gv.rewrite_cmadd_register_source(
                self.original_source, dict(gv.ORIGINAL_FREE), "rbx")
        with self.assertRaises(RuntimeError):
            gv.rewrite_cmadd_register_source(
                self.original_source, {"i": "rdi", "h": "r10", "r": "r11"},
                "rbx")
        with self.assertRaises(RuntimeError):
            gv.rewrite_cmadd_register_source(
                self.original_source, {"i": "r12", "h": "r13", "r": "r10"},
                "r12")
        with self.assertRaises(RuntimeError):
            gv.rewrite_cmadd_register_source(
                self.original_source, {"i": "r12", "h": "r10", "r": "r11"},
                "r13")
        with self.assertRaises(RuntimeError):
            gv.rewrite_cmadd_register_source(
                self.original_source, {"i": "rbp", "h": "r10", "r": "r11"},
                "rbp")
        with self.assertRaises(RuntimeError):
            gv.rewrite_cmadd_register_source(
                self.original_source, {"i": "r12", "h": "r12", "r": "r11"},
                "r12")

    def test_statement_adaptation_entry_and_maychange_for_variant(self):
        pool = gv.decode_register_pool(self.original_source, gv.ORIGINAL_OBJ)
        item = next(x for x in gv.fresh_register_assignments(pool)
                    if x["save_slot"] == "r13")
        text, _ = gv.rewrite_cmadd_register_source(
            self.original_source, item["role_map"], item["save_slot"])
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            src = tmp / "variant.S"
            obj = tmp / "variant.o"
            src.write_text(text)
            ok, err = gv.gv.assemble(src, obj)
            self.assertTrue(ok, err)
            layout = gv.derive_layout(obj)
        added = sorted({str(r).upper() for r in item["role_map"].values()}
                       | {str(item["save_slot"]).upper()})
        query = gv.generate_cmadd_query(
            self.frozen_query, layout["span"], layout["exit_label"],
            entry_label=layout["entry_label"], maychange_add_regs=added)
        self.assertEqual(gv.parse_query_layout(query), (0x82, 0x2, 0x7F))
        _, names = gv.parse_maychange_register_list(query)
        for original in ("RIP", "RAX", "RDI", "RCX", "RDX", "R9", "R10", "R11", "RBX"):
            self.assertIn(original, names)
        self.assertIn("R13", names)
        self.assertEqual(gv.generate_cmadd_query(
            self.frozen_query, layout["span"], layout["exit_label"],
            entry_label=layout["entry_label"], maychange_add_regs=added), query)

    def test_seed_6923_selects_eight_fresh_distinct_prior_disjoint_objects(self):
        pool = gv.decode_register_pool(self.original_source, gv.ORIGINAL_OBJ)
        prior_digests = gv.load_prior_digests()
        original_sha = gv.sha256_file(gv.ORIGINAL_OBJ)
        specs = list(gv.register_permutation_specs(
            self.original_source, gv.SEED_REGISTER, pool))
        selected = []
        seen = set()
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            for idx, spec in enumerate(specs):
                if len(selected) >= 8:
                    break
                src = tmp / f"v{idx:03d}.S"
                obj = tmp / f"v{idx:03d}.o"
                src.write_text(spec["source"])
                ok, err = gv.gv.assemble(src, obj)
                self.assertTrue(ok, err)
                digest = hashlib.sha256(obj.read_bytes()).hexdigest()
                if digest == original_sha or digest in prior_digests or digest in seen:
                    continue
                seen.add(digest)
                selected.append({
                    "candidate_index": spec["meta"]["candidate_index"],
                    "role_map": spec["meta"]["role_map"],
                    "save_slot": spec["meta"]["save_slot"],
                    "object_sha256": digest,
                })
        self.assertEqual(len(selected), 8)
        self.assertEqual(len({s["object_sha256"] for s in selected}), 8)
        for item in selected:
            self.assertNotIn(item["object_sha256"], prior_digests)
        # Deterministic selection order for the same fresh seed.
        again = list(gv.register_permutation_specs(
            self.original_source, gv.SEED_REGISTER, pool))
        self.assertEqual(
            [s["meta"]["role_map"] for s in specs[:11]],
            [s["meta"]["role_map"] for s in again[:11]],
        )

    def test_prior_manifest_version_reproduces_prior_digest_and_is_deduped(self):
        prior_digests = gv.load_prior_digests()
        text, _ = gv.rewrite_cmadd_register_source(
            self.original_source,
            {"i": "r11", "h": "r10", "r": "rbx"}, "rbx")
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            src = tmp / "variant.S"
            obj = tmp / "variant.o"
            src.write_text(text)
            ok, err = gv.gv.assemble(src, obj)
            self.assertTrue(ok, err)
            digest = hashlib.sha256(obj.read_bytes()).hexdigest()
        self.assertEqual(
            digest,
            "9b60132d2d5603c44581dfd9e817113d93cbb6f716179694c4aba493d1d5fe9d",
        )
        self.assertIn(digest, prior_digests)

    def test_all_prior_manifests_loaded_including_xcii691_692_703(self):
        paths = gv.prior_manifest_paths()
        sources, per_file, metadata = gv.load_prior_digest_sources(paths)
        self.assertEqual(len(metadata), len(paths))
        self.assertTrue(all("xcii704" not in str(p) for p in paths))
        for expected in (
            "research/experiments/xcii691/generator-manifest.json",
            "research/experiments/xcii691/variant-manifest.json",
            "research/experiments/xcii692/generator-manifest.json",
            "research/experiments/xcii692/variant-manifest.json",
            "research/experiments/xcii703/reemit-manifest.json",
            "research/experiments/xcii703/variant-manifest.json",
            "research/experiments/xcii655/generator-manifest.json",
            "research/experiments/xcii666/generator-manifest.json",
            "research/experiments/xcii669/generator-manifest.json",
            "research/experiments/xcii672/generator-manifest.json",
        ):
            self.assertIn(expected, per_file)
        self.assertGreaterEqual(len(per_file), 34)
        self.assertGreaterEqual(len(sources), 635)
        self.assertEqual(gv.load_prior_digests(paths), set(sources))
        # The selected XCII.691/XCII.692 register objects are prior digests, so
        # the fresh seed population cannot reuse them.
        for rel_path in (
            "research/experiments/xcii691/generator-manifest.json",
            "research/experiments/xcii692/generator-manifest.json",
        ):
            manifest = json.loads((REPO / rel_path).read_text())
            for variant in manifest["operators"]["register_permutation"]["variants"]:
                self.assertIn(variant["object_sha256"], sources)

    def test_baseline_answer_contract_and_frozen_engine_unchanged(self):
        self.assertEqual(
            gv.EXPECTED_BASELINE_ANSWER_SHA256,
            "316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4",
        )
        self.assertEqual(gv.EXPECTED_BASELINE_ANSWER_BYTES, 249701)
        self.assertEqual(
            gv.EXPECTED_EMITTER_SHA256,
            "7c916d3214292b61481e46d2f8bbd2f5568ca350cda5babe3b5fa9175b3bb425",
        )
        self.assertEqual(
            gv.EXPECTED_FROZEN_JSON_SHA256,
            "144f28c7dc86ccd0ffbbee8a7f9298e0e665aa3c465c18083db29264364a2f4d",
        )
        self.assertEqual(
            gv.EXPECTED_CARGO_LOCK_SHA256,
            "1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1",
        )
        state = gv.verify_frozen()
        self.assertTrue(state["match"])
        self.assertEqual(
            state["frozen_json_sha256"], gv.EXPECTED_FROZEN_JSON_SHA256)

    def test_targets_and_dedupe_scope(self):
        self.assertEqual(gv.REGISTER_TARGET, 8)
        paths = gv.prior_manifest_paths()
        self.assertTrue(all("xcii704" not in str(p) for p in paths))

    def test_refusal_classification(self):
        self.assertEqual(gv.classify_refusal(""), "none")
        self.assertEqual(
            gv.classify_refusal("REFUSED at close: something"),
            "refused-at-close")
        self.assertEqual(
            gv.classify_refusal("REFUSED by structure: bad"),
            "refused-by-structure")


if __name__ == "__main__":
    unittest.main(verbosity=2)
