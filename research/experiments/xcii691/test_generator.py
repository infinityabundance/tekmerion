#!/usr/bin/env python3
"""Unit tests for the XCII.691 widened cmadd mutation generator helpers.

Run: ``python3 research/experiments/xcii691/test_generator.py``
"""

import hashlib
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve()
REPO = HERE.parents[3]
sys.path.insert(0, str(HERE.parent))
import generate_cmadd_variants as gv  # noqa: E402


class WidenedCmaddGeneratorTests(unittest.TestCase):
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
        self.assertEqual(gv.parse_frozen_layout(self.frozen_query), (0x80, 0x7E))
        self.assertEqual(
            gv.generate_cmadd_query(self.frozen_query, 0x80, 0x7E),
            self.frozen_query,
        )
        query = gv.generate_cmadd_query(self.frozen_query, 0x82, 0x7F)
        changed = [
            (a, b)
            for a, b in zip(self.frozen_query.splitlines(), query.splitlines())
            if a != b
        ]
        self.assertEqual(len(changed), 2)
        self.assertEqual(gv.parse_frozen_layout(query), (0x82, 0x7F))
        self.assertIn("read RIP s = word(pc + 0x1)", query)
        self.assertNotIn("word(pc + 0x7e)", query)
        self.assertIn("word(pc + 0x7f)", query)

    def test_exact_layout_decodes_original_and_epilogue(self):
        layout = gv.derive_layout(gv.ORIGINAL_OBJ)
        self.assertEqual(layout["ret_full"], 0x83)
        self.assertEqual(layout["ret_stripped"], 0x7F)
        self.assertEqual(layout["span"], 0x80)
        self.assertEqual(layout["exit_label"], 0x7E)
        self.assertEqual(layout["epilogue_pop_count"], 1)
        self.assertEqual(layout["epilogue_pops"], ["pop"])

    def test_fresh_seeds_and_prior_seed_disjointness(self):
        self.assertEqual(gv.EXPERIMENT, "XCII.691")
        self.assertEqual(gv.TAG, "xcii691")
        self.assertEqual((gv.SEED_REGISTER, gv.SEED_SUBSTITUTION), (6911, 6912))
        self.assertFalse(
            {gv.SEED_REGISTER, gv.SEED_SUBSTITUTION} & gv.PRIOR_SEEDS)
        self.assertNotEqual(gv.SEED_REGISTER, gv.SEED_SUBSTITUTION)
        for prior in (464, 4641, 4661, 5331, 5334, 5335, 5336,
                      6551, 6553, 6641, 6663, 6691, 6692, 6721):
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

    def test_assembled_register_variant_has_exact_two_byte_epilogue_layout(self):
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
            self.assertEqual(layout["exit_label"], 0x7F)
            query = gv.generate_cmadd_query(
                self.frozen_query, layout["span"], layout["exit_label"])
            self.assertEqual(gv.parse_frozen_layout(query), (0x82, 0x7F))
            changed = sum(
                1 for a, b in zip(self.frozen_query.splitlines(),
                                  query.splitlines()) if a != b)
            self.assertEqual(changed, 2)

    def test_prior_manifest_version_reproduces_prior_digest_and_is_deduped(self):
        # The prior five assignments over {r10,r11,rbx} must reproduce a prior
        # XCII.655 object digest and be recognised as a prior manifest entry.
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

    def test_substitution_catalogue_contains_all_required_forms(self):
        catalogue = gv.substitution_catalogue(self.plain_text)
        self.assertEqual(
            set(catalogue["forms"]),
            {"zeroing_idiom", "lea_add_arithmetic", "sub_neg_add", "test_and"},
        )
        for form in catalogue["forms"]:
            self.assertGreater(
                catalogue["forms"][form]["sound"], 0,
                f"form {form} unexpectedly has no sound candidate")
        sound_by_kind = {c["kind"]: c for c in catalogue["sound"]}
        for kind in ("xor_to_mov32", "mov32_zero_to_mov64",
                     "inc_to_lea", "sub_to_neg_add", "test_to_and"):
            self.assertIn(kind, sound_by_kind)
        sound_sites = sorted({c["index"] for c in catalogue["sound"]})
        self.assertEqual(len(sound_sites), 8)
        self.assertEqual(len(catalogue["sound"]), 13)
        self.assertEqual(len(catalogue["refused"]), 7)
        refused_reasons = {c["soundness_reason"] for c in catalogue["refused"]}
        self.assertIn("live-flags:CF", refused_reasons)
        self.assertTrue(any(r.startswith("live-flags:ZF") for r in refused_reasons))
        self.assertTrue(any(r.startswith("clobbered-register-live:")
                            for r in refused_reasons))

    def test_soundness_refuses_live_flag_and_live_clobber_rewrites(self):
        items = gv.am.parse(self.plain_text)
        by_index = {i: it for i, it in enumerate(items)}
        # add rax, h -> lea is refused because CF from the add reaches the next
        # adc across the loop backedge.
        add_idx = next(i for i, it in by_index.items()
                       if it["kind"] == "instr"
                       and it["text"].strip() == "add rax, r11")
        add_cand = {
            "id": "test:add", "form": "lea_add_arithmetic", "kind": "add_to_lea",
            "index": add_idx, "original": "add rax, r11",
            "replacement": ["        lea rax, [rax+r11]"],
            "required_dead_flags": sorted(gv.FLAGS), "clobbered_regs": [],
            "equivalence": "test",
        }
        ok, reason = gv.verify_substitution_candidate(items, add_cand)
        self.assertFalse(ok)
        self.assertIn("CF", reason)
        # dec rdi -> lea is refused because ZF feeds the following jz.
        dec_idx = next(i for i, it in by_index.items()
                       if it["kind"] == "instr"
                       and it["text"].strip() == "dec rdi")
        dec_cand = {
            "id": "test:dec", "form": "lea_add_arithmetic", "kind": "dec_to_lea",
            "index": dec_idx, "original": "dec rdi",
            "replacement": ["        lea rdi, [rdi-1]"],
            "required_dead_flags": sorted(gv.NON_CF_FLAGS), "clobbered_regs": [],
            "equivalence": "test",
        }
        ok, reason = gv.verify_substitution_candidate(items, dec_cand)
        self.assertFalse(ok)
        self.assertIn("ZF", reason)
        # sub rdi, rcx -> neg rcx; add rdi, rcx is refused because rcx is live.
        sub_idx = next(i for i, it in by_index.items()
                       if it["kind"] == "instr"
                       and it["text"].strip() == "sub rdi, rcx")
        sub_cand = {
            "id": "test:sub", "form": "sub_neg_add", "kind": "sub_to_neg_add",
            "index": sub_idx, "original": "sub rdi, rcx",
            "replacement": ["        neg rcx", "        add rdi, rcx"],
            "required_dead_flags": sorted(gv.FLAGS), "clobbered_regs": ["rcx"],
            "equivalence": "test",
        }
        ok, reason = gv.verify_substitution_candidate(items, sub_cand)
        self.assertFalse(ok)
        self.assertIn("clobbered-register-live:rcx", reason)
        # mov hshort, 0 -> xor is refused because CF is live in the tail.
        mov_idx = next(i for i, it in by_index.items()
                       if it["kind"] == "instr"
                       and it["text"].strip() == "mov r11d, 0")
        mov_cand = {
            "id": "test:mov", "form": "zeroing_idiom", "kind": "mov32_zero_to_xor",
            "index": mov_idx, "original": "mov r11d, 0",
            "replacement": ["        xor r11, r11"],
            "required_dead_flags": sorted(gv.FLAGS), "clobbered_regs": [],
            "equivalence": "test",
        }
        ok, reason = gv.verify_substitution_candidate(items, mov_cand)
        self.assertFalse(ok)
        self.assertIn("CF", reason)

    def test_substitution_specs_cover_eight_distinct_sound_sites(self):
        specs = list(gv.instruction_substitution_specs(
            self.plain_text, gv.SEED_SUBSTITUTION))
        self.assertEqual(len(specs), 13)
        primary_indices = [s["meta"]["index"] for s in specs[:8]]
        self.assertEqual(len(set(primary_indices)), 8)
        self.assertEqual(
            sorted(primary_indices),
            [12, 13, 28, 32, 38, 41, 42, 47],
        )
        forms = {s["meta"]["form"] for s in specs[:8]}
        self.assertEqual(
            forms,
            {"zeroing_idiom", "lea_add_arithmetic", "sub_neg_add", "test_and"},
        )
        for spec in specs:
            self.assertTrue(spec["meta"]["source_diff"])
            self.assertNotEqual(
                spec["source"], self.plain_text,
                "a substitution spec must change the source")

    def test_all_prior_manifests_are_loaded_for_dedupe(self):
        sources, per_file, metadata = gv.load_prior_digest_sources()
        self.assertEqual(len(per_file), 28)
        self.assertEqual(len(metadata), 40)
        self.assertEqual(len(sources), 555)
        self.assertTrue(all("xcii691" not in p for p in metadata))
        self.assertIn("research/experiments/xcii655/generator-manifest.json",
                      per_file)
        self.assertIn("research/experiments/xcii666/generator-manifest.json",
                      per_file)
        self.assertIn("research/experiments/xcii669/generator-manifest.json",
                      per_file)
        self.assertIn("research/experiments/xcii672/generator-manifest.json",
                      per_file)
        self.assertIn(
            "9b60132d2d5603c44581dfd9e817113d93cbb6f716179694c4aba493d1d5fe9d",
            sources)
        self.assertIn(
            "08eda8bdc68861844f094756a2d4e23c151de61ca8a80133e8f0074635706560",
            sources)
        self.assertTrue(
            any("xcii655" in p for p in
                sources["9b60132d2d5603c44581dfd9e817113d93cbb6f716179694c4aba493d1d5fe9d"]))
        self.assertEqual(gv.load_prior_digests(), set(sources))

    def test_baseline_answer_contract_unchanged(self):
        self.assertEqual(
            gv.EXPECTED_BASELINE_ANSWER_SHA256,
            "316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4",
        )
        self.assertEqual(gv.EXPECTED_BASELINE_ANSWER_BYTES, 249701)
        self.assertEqual(
            gv.EXPECTED_EMITTER_SHA256,
            "ce956482a7c5d2f76b12eb4bce0908f69e718d3dcc2621bd1ed84a4b299b6f2b",
        )

    def test_targets_and_dedupe_scope(self):
        self.assertEqual(gv.REGISTER_TARGET, 8)
        self.assertEqual(gv.SUBSTITUTION_TARGET, 8)
        paths = gv.prior_manifest_paths()
        self.assertTrue(all("xcii691" not in str(p) for p in paths))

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
