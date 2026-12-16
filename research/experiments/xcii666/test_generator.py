#!/usr/bin/env python3
"""Unit tests for the XCII.666 fresh-seed cmadd mutation generator helpers.

Run: ``python3 research/experiments/xcii666/test_generator.py``
"""

import sys
import unittest
from pathlib import Path

HERE = Path(__file__).resolve()
REPO = HERE.parents[3]
sys.path.insert(0, str(HERE.parent))
import generate_cmadd_variants as gv  # noqa: E402


class CmaddGeneratorTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.original_source = gv.ORIGINAL_SRC.read_text()
        cls.frozen_query = gv.FROZEN_QUERY.read_text()

    def test_frozen_layout_tokens(self):
        self.assertEqual(gv.parse_frozen_layout(self.frozen_query), (0x80, 0x7E))

    def test_generated_original_query_is_identical(self):
        self.assertEqual(
            gv.generate_cmadd_query(self.frozen_query, 0x80, 0x7E),
            self.frozen_query,
        )

    def test_generated_query_changes_only_layout_numerals(self):
        query = gv.generate_cmadd_query(self.frozen_query, 0x81, 0x7F)
        changed = [
            (a, b)
            for a, b in zip(self.frozen_query.splitlines(), query.splitlines())
            if a != b
        ]
        self.assertEqual(len(changed), 2)
        self.assertEqual(gv.parse_frozen_layout(query), (0x81, 0x7F))
        # Entry pc + 0x1 is untouched, and so is every non-layout line.
        self.assertIn("read RIP s = word(pc + 0x1)", query)
        self.assertNotIn("word(pc + 0x7e)", query)
        self.assertIn("word(pc + 0x7f)", query)

    def test_register_permutations_are_five_sound_non_identity(self):
        specs = list(gv.register_permutation_specs(self.original_source, 6661))
        self.assertEqual(len(specs), 5)
        original_lines = self.original_source.splitlines()
        for spec in specs:
            meta = spec["meta"]
            roles = meta["role_map"]
            self.assertNotEqual(roles, gv.ORIGINAL_FREE)
            self.assertEqual(sorted(roles.values()), sorted(gv.FREE_REGS))
            self.assertEqual(set(roles), set(gv.FREE_ROLES))
            for reg in roles.values():
                self.assertNotIn(reg, gv.FIXED_ABI.values())
            self.assertEqual(
                meta["alias_map"]["ishort"], gv.ALIAS32[roles["i"]])
            self.assertEqual(
                meta["alias_map"]["hshort"], gv.ALIAS32[roles["h"]])
            changed_lines = {c["line"] for c in meta["changed_define_lines"]}
            mutated_lines = spec["source"].splitlines()
            self.assertEqual(len(mutated_lines), len(original_lines))
            changed_actual = {
                i + 1
                for i, (a, b) in enumerate(zip(original_lines, mutated_lines))
                if a != b
            }
            self.assertEqual(changed_actual, changed_lines)
            for lineno in changed_lines:
                self.assertRegex(
                    mutated_lines[lineno - 1], r"^#define (i|h|r|hshort|ishort) ")
            # Fixed ABI role defines remain literal.
            for role, reg in gv.FIXED_ABI.items():
                self.assertIn(f"#define {role} {reg}", spec["source"])

    def test_identity_register_assignment_refused(self):
        with self.assertRaises(RuntimeError):
            gv.rewrite_cmadd_source(self.original_source, dict(gv.ORIGINAL_FREE))

    def test_substitution_helper_finds_xor_site(self):
        import subprocess
        proc = subprocess.run(
            ["/usr/bin/gcc", "-E", f"-I{gv.INCLUDE}", str(gv.ORIGINAL_SRC)],
            capture_output=True)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        items = gv.am.parse(gv.am.clean_preprocessed(proc.stdout.decode()))
        sites = gv.am.substitution_sites(items)
        self.assertEqual(len(sites), 1)
        self.assertEqual(sites[0]["kind"], "xor_to_mov")
        self.assertEqual(sites[0]["original"].strip(), "xor r11, r11")

    def test_fresh_seeds_and_experiment_tag(self):
        self.assertEqual(gv.EXPERIMENT, "XCII.666")
        self.assertEqual(gv.TAG, "xcii666")
        self.assertEqual(
            (gv.SEED_REGISTER, gv.SEED_REORDER, gv.SEED_SUBSTITUTION),
            (6661, 6662, 6663),
        )
        prior_seeds = {464, 4641, 4661, 5331, 5332, 5333, 5334,
                       6551, 6552, 6553, 6641, 6642, 6643}
        self.assertFalse(
            {gv.SEED_REGISTER, gv.SEED_REORDER, gv.SEED_SUBSTITUTION}
            & prior_seeds)
        self.assertEqual(
            len({gv.SEED_REGISTER, gv.SEED_REORDER, gv.SEED_SUBSTITUTION}), 3)

    def test_prior_manifests_are_both_loaded_for_dedupe(self):
        sources, per_manifest = gv.load_prior_digest_sources()
        self.assertEqual(set(per_manifest), {"prior-xcii655", "prior-xcii664"})
        self.assertEqual(len(per_manifest["prior-xcii655"]), 18)
        self.assertEqual(len(per_manifest["prior-xcii664"]), 12)
        self.assertEqual(len(sources), 30)
        digests = gv.load_prior_digests()
        self.assertEqual(len(digests), 30)
        self.assertIn(
            "9b60132d2d5603c44581dfd9e817113d93cbb6f716179694c4aba493d1d5fe9d",
            digests)
        self.assertIn(
            "08eda8bdc68861844f094756a2d4e23c151de61ca8a80133e8f0074635706560",
            digests)
        self.assertNotIn(
            "88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1",
            digests)
        self.assertEqual(
            sources["08eda8bdc68861844f094756a2d4e23c151de61ca8a80133e8f0074635706560"],
            {"prior-xcii664"})

    def test_schedule_target_is_twenty(self):
        self.assertEqual(gv.REORDER_TARGET, 20)
        self.assertEqual(gv.REORDER_CANDIDATE_TARGET, 200)

    def test_baseline_answer_contract_unchanged(self):
        self.assertEqual(
            gv.EXPECTED_BASELINE_ANSWER_SHA256,
            "316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4",
        )
        self.assertEqual(gv.EXPECTED_BASELINE_ANSWER_BYTES, 249701)

    def test_exhaustive_controls_are_five_and_one(self):
        specs = list(gv.register_permutation_specs(self.original_source, 6661))
        self.assertEqual(len(specs), 5)
        import subprocess
        proc = subprocess.run(
            ["/usr/bin/gcc", "-E", f"-I{gv.INCLUDE}", str(gv.ORIGINAL_SRC)],
            capture_output=True)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        items = gv.am.parse(gv.am.clean_preprocessed(proc.stdout.decode()))
        subst_specs = list(gv.instruction_substitution_specs(
            gv.am.render(items), 6663))
        self.assertEqual(len(subst_specs), 1)


if __name__ == "__main__":
    unittest.main(verbosity=2)
