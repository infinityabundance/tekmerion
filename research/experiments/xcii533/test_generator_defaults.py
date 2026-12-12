#!/usr/bin/env python3
"""T11.91.1 — prove the parameterised generator preserves its defaults.

The generator was parameterised with ``--seed-register``, ``--seed-reorder``,
``--seed-substitution``, ``--out-root`` and ``--manifest``.  The no-argument
invocation must still reproduce ``research/experiments/xcii464/manifest.json``
byte-for-byte.  This test recomputes the seed-dependent content of the
committed manifest under the default seeds and compares it variant by variant
(source bytes and metadata).  It also checks that overriding a seed actually
changes the sequence, so the new knobs are wired, not decorative.

Run: ``python3 research/experiments/xcii533/test_generator_defaults.py``
(or ``python3 -m unittest`` from that directory).
"""

import hashlib
import importlib.util
import itertools
import json
import subprocess
import sys
import unittest
from pathlib import Path

HERE = Path(__file__).resolve()
REPO = HERE.parents[3]
GEN_PATH = REPO / "research/experiments/xcii464/generate_variants.py"
MANIFEST_PATH = REPO / "research/experiments/xcii464/manifest.json"

# Use the historical held-out seeds from the T11.91.1 brief.
HELD_OUT = {"register": 5331, "reorder": 5332, "substitution": 5333}


def load_generator():
    spec = importlib.util.spec_from_file_location("xcii464_generate_variants", GEN_PATH)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def sha256(text):
    return hashlib.sha256(text.encode()).hexdigest()


class DefaultsPreserveCommittedManifest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.gv = load_generator()
        cls.manifest = json.loads(MANIFEST_PATH.read_text())
        cls.variants = {
            op: [v for v in cls.manifest["operators"][op]["variants"]]
            for op in cls.manifest["operators_order"]
        }
        pre = subprocess.run(
            [cls.gv.GCC, "-E", f"-I{cls.gv.INCLUDE}", str(cls.gv.ORIGINAL_SRC)],
            capture_output=True, check=True,
        )
        cls.plain_text = cls.gv.am.clean_preprocessed(pre.stdout.decode(errors="replace"))

    def test_no_argument_defaults_are_historical(self):
        args = self.gv.parse_args([])
        self.assertEqual(args.seed_register, 464)
        self.assertEqual(args.seed_reorder, 4641)
        self.assertEqual(args.seed_substitution, 4661)
        self.assertIsNone(args.out_root)
        self.assertIsNone(args.manifest)
        self.assertIsNone(args.tag)
        self.assertEqual(args.experiment, "XCII.464")

    def test_default_paths_are_historical(self):
        gv = load_generator()
        gv.configure_paths()
        self.assertEqual(gv.BENCH, REPO / ".bench/xcii464")
        self.assertEqual(gv.S2N_OBJ_DIR, REPO / ".bench/s2n-bignum/x86/generic")
        self.assertEqual(gv.TAG, "xcii464")
        self.assertEqual(gv.MANIFEST, MANIFEST_PATH)

    def test_register_permutation_default_seed_matches_manifest(self):
        original_text = self.gv.ORIGINAL_SRC.read_text()
        specs = self.gv.register_permutation_specs(original_text, 464)
        for index, (spec, committed) in enumerate(zip(specs, self.variants["register_permutation"])):
            with self.subTest(index=index):
                self.assertEqual(spec["meta"]["canonical_perm_index"],
                                 committed["metadata"]["canonical_perm_index"])
                self.assertEqual(spec["meta"]["role_map"], committed["role_map"])
                self.assertEqual(sha256(spec["source"]), committed["source_sha256"])

    def test_schedule_reordering_default_seed_matches_manifest(self):
        specs = self.gv.schedule_reordering_specs(self.plain_text, 4641)
        for index, (spec, committed) in enumerate(zip(specs, self.variants["schedule_reordering"])):
            with self.subTest(index=index):
                self.assertEqual(spec["meta"], committed["metadata"])
                self.assertEqual(sha256(spec["source"]), committed["source_sha256"])

    def test_instruction_substitution_default_seed_matches_manifest(self):
        specs = self.gv.instruction_substitution_specs(self.plain_text, 4661)
        for index, (spec, committed) in enumerate(zip(specs, self.variants["instruction_substitution"])):
            with self.subTest(index=index):
                self.assertEqual(spec["meta"], committed["metadata"])
                self.assertEqual(sha256(spec["source"]), committed["source_sha256"])

    def test_seed_overrides_change_the_sequence(self):
        original_text = self.gv.ORIGINAL_SRC.read_text()
        default_first = next(self.gv.register_permutation_specs(original_text, 464))
        held_first = next(self.gv.register_permutation_specs(original_text, HELD_OUT["register"]))
        self.assertNotEqual(default_first["meta"]["canonical_perm_index"],
                            held_first["meta"]["canonical_perm_index"])

        default_reorder = self.gv.am.generate_reorders(
            self.gv.am.parse(self.plain_text), 4641, 50, self.gv.REORDER_WINDOW)
        held_reorder = self.gv.am.generate_reorders(
            self.gv.am.parse(self.plain_text), HELD_OUT["reorder"], 50, self.gv.REORDER_WINDOW)
        self.assertNotEqual([s["source"] for s in default_reorder],
                            [s["source"] for s in held_reorder])

        default_subst = self.gv.am.generate_substitutions(
            self.gv.am.parse(self.plain_text), 4661, 50)
        held_subst = self.gv.am.generate_substitutions(
            self.gv.am.parse(self.plain_text), HELD_OUT["substitution"], 50)
        self.assertNotEqual([s["source"] for s in default_subst],
                            [s["source"] for s in held_subst])


if __name__ == "__main__":
    unittest.main(verbosity=2)
