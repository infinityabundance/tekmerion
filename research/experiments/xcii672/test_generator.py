#!/usr/bin/env python3
"""Unit tests for the XCII.672 fresh-seed madd generator helpers.

Run: ``python3 research/experiments/xcii672/test_generator.py``
"""

import sys
import unittest
from pathlib import Path

HERE = Path(__file__).resolve()
REPO = HERE.parents[3]
sys.path.insert(0, str(HERE.parent))
import generate_madd_variants as gm  # noqa: E402


class MaddGeneratorTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.frozen_query = gm.FROZEN_QUERY.read_text()

    def test_frozen_layout_tokens(self):
        self.assertEqual(gm.parse_frozen_layout(self.frozen_query), (0x8F, 0x84))

    def test_generated_original_query_is_identical(self):
        self.assertEqual(gm.generate_madd_query(self.frozen_query, 0x8F, 0x84),
                         self.frozen_query)

    def test_generated_query_changes_only_layout_numerals(self):
        query = gm.generate_madd_query(self.frozen_query, 0x91, 0x86)
        changed = [(a, b) for a, b in zip(self.frozen_query.splitlines(),
                                          query.splitlines()) if a != b]
        self.assertEqual(len(changed), 2)
        self.assertEqual(gm.parse_frozen_layout(query), (0x91, 0x86))
        self.assertIn("word(pc + 0xa)", query)
        self.assertNotIn("word (pc + 0x84)", query)
        self.assertIn("word (pc + 0x86)", query)

    def test_original_layout_matches_frozen_query(self):
        layout = gm.derive_layout(gm.ORIGINAL_OBJ)
        self.assertEqual(layout["ret_full"], 0x92)
        self.assertEqual(layout["ret_stripped"], 0x8E)
        self.assertEqual(layout["text_size"], 0x93)
        self.assertEqual(layout["span"], 0x8F)
        self.assertEqual(layout["exit_label"], 0x84)

    def test_fresh_seed_and_experiment(self):
        self.assertEqual(gm.EXPERIMENT, "XCII.672")
        self.assertEqual(gm.TAG, "xcii672")
        self.assertEqual(gm.SEED_REORDER, 6721)
        self.assertNotIn(gm.SEED_REORDER, gm.PRIOR_MADD_SEEDS)
        self.assertNotIn(gm.SEED_REORDER, gm.PRIOR_CMADD_SEEDS)
        self.assertEqual(gm.PRIOR_MADD_SEEDS,
                         {464, 4641, 4661, 5331, 5332, 5333, 5334, 5335, 5336,
                          6692})

    def test_prior_manifests_loaded_for_dedupe(self):
        sources, per_manifest = gm.load_prior_digest_sources()
        self.assertEqual(
            set(per_manifest),
            {"prior-xcii464-manifest", "prior-xcii533-variant",
             "prior-xcii534-generator", "prior-xcii548-generator",
             "prior-xcii669-generator", "prior-xcii669-variant"})
        self.assertEqual(len(per_manifest["prior-xcii464-manifest"]), 150)
        self.assertEqual(len(per_manifest["prior-xcii533-variant"]), 150)
        self.assertEqual(len(per_manifest["prior-xcii534-generator"]), 50)
        self.assertEqual(len(per_manifest["prior-xcii548-generator"]), 148)
        self.assertEqual(len(per_manifest["prior-xcii669-generator"]), 20)
        self.assertEqual(len(per_manifest["prior-xcii669-variant"]), 47)
        self.assertEqual(len(sources), 481)
        digests = gm.load_prior_digests()
        self.assertEqual(len(digests), 481)
        self.assertNotIn(gm.EXPECTED_ORIGINAL_OBJ_SHA256, digests)

    def test_target_and_candidate_budget(self):
        self.assertEqual(gm.REORDER_TARGET, 20)
        self.assertEqual(gm.REORDER_CANDIDATE_TARGET, 200)
        self.assertEqual(gm.REORDER_WINDOW, 3)

    def test_baseline_answer_contract(self):
        self.assertEqual(
            gm.EXPECTED_BASELINE_ANSWER_SHA256,
            "ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927",
        )
        self.assertEqual(gm.EXPECTED_BASELINE_ANSWER_BYTES, 169177)

    def test_capped_emitter_command(self):
        cmd = gm.capped_emitter_command("obj.o", "query.txt", "out.answer")
        self.assertEqual(cmd[0], str(gm.CAP_TOOL))
        self.assertIn("--timeout", cmd)
        self.assertIn("8G", cmd)
        self.assertEqual(cmd[cmd.index("--") + 1], str(gm.EMIT))
        self.assertIn("--task", cmd)
        self.assertEqual(cmd[cmd.index("--task") + 1],
                         "x86.bignum_madd.BIGNUM_MADD_CORRECT")
        self.assertEqual(cmd[cmd.index("--mode") + 1], "answer")
        self.assertTrue(gm.LEDGER.is_absolute())

    def test_schedule_candidates_are_sound_and_change_source(self):
        import subprocess
        proc = subprocess.run(
            [gm.gv.GCC, "-E", f"-I{gm.INCLUDE}", str(gm.ORIGINAL_SRC)],
            capture_output=True)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        plain = gm.am.clean_preprocessed(proc.stdout.decode())
        specs = list(gm.schedule_reordering_specs(plain, gm.SEED_REORDER,
                                                  gm.REORDER_WINDOW, 10))
        self.assertGreaterEqual(len(specs), 1)
        self.assertGreaterEqual(sum(1 for s in specs if s["source"] != plain), 1)
        for spec in specs:
            self.assertEqual(spec["meta"]["operator"], "schedule_reordering")
            self.assertEqual(spec["meta"]["seed"], gm.SEED_REORDER)
            self.assertIn("source_diff", spec["meta"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
