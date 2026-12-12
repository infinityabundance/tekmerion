#!/usr/bin/env python3
"""T11.93.2 — the XCII.533 sweep must refuse a changed identity or stale freeze.

Run: ``python3 research/experiments/xcii533/test_freeze_refusal.py``

The per-dimension (seed / population / kernel / configuration / budget) and
acceptance tests live in ``research/experiments/test_experiment_identity.py``;
this file runs them for XCII.533 and adds:

* the two-phase (blended) record tests — a row assigned to the wrong phase id is
  refused, and the phase counts reconcile (87/63 attempted, 77+10 / 48+15);
* the end-to-end ``run_sweep.py`` refusals (missing freeze, blended freeze).

XCII.533 was run in two phases around the freeze, so phase 1 and phase 2 have
different ``experiment_id``s.  The single 125/150 checked total is a blend.
"""

import json
import subprocess
import sys
import tempfile
import unittest
from copy import deepcopy
from pathlib import Path

HERE = Path(__file__).resolve()
REPO = HERE.parents[3]
ENGINE_DIR = HERE.parent

sys.path.insert(0, str(HERE.parent.parent))
from test_experiment_identity import (  # noqa: E402,F401
    DeclaredConfiguration,
    Xcii533Identity,
)
sys.path.insert(0, str(ENGINE_DIR))
import freeze_run as x533_freeze  # noqa: E402

PHASE1 = "554fd911a12cadcb2e4e9aa5ae26d2e6ed0cdec9377d885d0572fe6706841c62"
PHASE2 = "b9b4fb15f7e375bcd13882e7cdb76679bbafdb1d474c7d2153291dadcc3fc20f"
FREEZE = REPO / "research/experiments/xcii533/sweep-freeze.json"
MANIFEST = REPO / "research/experiments/xcii533/variant-manifest.json"
_PHASE_SPEC = json.loads(
    (REPO / "research/experiments/xcii533/phases.json").read_text())["phases"]


class BlendedPhases(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.freeze = json.loads(FREEZE.read_text())
        cls.manifest = json.loads(MANIFEST.read_text())

    def test_the_two_ids_and_counts_reconcile(self):
        self.assertTrue(self.freeze["blended"])
        self.assertEqual(self.freeze["experiment_ids"],
                         {"phase1": PHASE1, "phase2": PHASE2})
        # Phase 1 differs from phase 2 only in emitter and pass_close.
        phases = {p["phase"]: p["identity"] for p in self.freeze["phases"]}
        diff = [k for k in phases[1] if phases[1][k] != phases[2][k]]
        self.assertEqual(diff, ["emitter_sha256", "pass_close_sha256"])

        counts = x533_freeze.check_manifest(self.freeze, self.manifest)
        self.assertEqual(counts, {
            1: {"attempted": 87, "checked": 77, "failed": 10},
            2: {"attempted": 63, "checked": 48, "failed": 15},
        })
        self.assertEqual(sum(c["attempted"] for c in counts.values()), 150)
        self.assertEqual(sum(c["checked"] for c in counts.values()), 125)
        self.assertEqual(sum(c["failed"] for c in counts.values()), 25)

    def test_rows_are_stamped_by_phase(self):
        by_phase = {"phase1": 0, "phase2": 0}
        for row in self.manifest["variants"]:
            if row["experiment_id"] == PHASE1:
                by_phase["phase1"] += 1
            elif row["experiment_id"] == PHASE2:
                by_phase["phase2"] += 1
            else:
                self.fail(f"row {row['operator']} {row['index']} has unknown id")
        self.assertEqual(by_phase, {"phase1": 87, "phase2": 63})
        self.assertNotIn("experiment_id", self.manifest)  # no single id

    def test_a_row_assigned_to_the_wrong_phase_is_refused(self):
        manifest = deepcopy(self.manifest)
        row = next(r for r in manifest["variants"]
                   if r["operator"] == "register_permutation")
        self.assertEqual(row["experiment_id"], PHASE1)
        row["experiment_id"] = PHASE2  # a phase-2 id on a phase-1 row
        with self.assertRaises(x533_freeze.FreezeError) as ctx:
            x533_freeze.check_manifest(self.freeze, manifest)
        message = str(ctx.exception)
        self.assertIn("register_permutation", message)
        self.assertIn("phase 1", message)

    def test_a_phase2_row_with_the_phase1_id_is_refused(self):
        manifest = deepcopy(self.manifest)
        row = next(r for r in manifest["variants"]
                   if r["operator"] == "schedule_reordering" and r["index"] == 49)
        self.assertEqual(row["experiment_id"], PHASE2)
        row["experiment_id"] = PHASE1
        with self.assertRaises(x533_freeze.FreezeError) as ctx:
            x533_freeze.check_manifest(self.freeze, manifest)
        self.assertIn("schedule_reordering", str(ctx.exception))

    def test_a_row_outside_every_range_is_refused(self):
        manifest = deepcopy(self.manifest)
        manifest["variants"].append({
            "operator": "schedule_reordering", "index": 99,
            "kernel_status": "checked", "experiment_id": PHASE2,
        })
        with self.assertRaises(x533_freeze.FreezeError) as ctx:
            x533_freeze.check_manifest(self.freeze, manifest)
        self.assertIn("outside every phase range", str(ctx.exception))

    def test_a_count_mismatch_is_refused(self):
        freeze = deepcopy(self.freeze)
        # Keep the phase sum consistent but move one row from failed to checked;
        # the manifest still says 77/10, so reconciliation refuses.
        freeze["phases"][0]["counts"]["checked"] = 78
        freeze["phases"][0]["counts"]["failed"] = 9
        with self.assertRaises(x533_freeze.FreezeError) as ctx:
            x533_freeze.check_manifest(freeze, self.manifest)
        self.assertIn("phase_counts", str(ctx.exception))

    def test_a_missing_phase_identity_is_refused(self):
        freeze = deepcopy(self.freeze)
        freeze["phases"][0]["experiment_id"] = "0" * 64
        with self.assertRaises(x533_freeze.FreezeError) as ctx:
            x533_freeze.check_manifest(freeze, self.manifest)
        self.assertIn("does not hash its identity", str(ctx.exception))

    def test_phase1_marks_reconstructed_components(self):
        """Phase 1 inherits every non-overridden component from phase 2."""
        phase1 = self.freeze["phases"][0]
        overrides = set(_PHASE_SPEC[0]["overrides"])
        reconstructed = set(phase1["reconstructed"])
        self.assertTrue(reconstructed)
        self.assertEqual(reconstructed, set(phase1["identity"]) - overrides)
        self.assertTrue(all(phase1["reconstructed"].values()))
        # The two contemporaneously captured values are not marked.
        self.assertNotIn("emitter_sha256", reconstructed)
        self.assertNotIn("pass_close_sha256", reconstructed)

    def test_an_unknown_reconstructed_component_is_refused(self):
        freeze = deepcopy(self.freeze)
        freeze["phases"][0]["reconstructed"]["not_a_component"] = True
        with self.assertRaises(x533_freeze.FreezeError) as ctx:
            x533_freeze.check_manifest(freeze, self.manifest)
        self.assertIn("unknown components reconstructed", str(ctx.exception))


class SweepRefusals(unittest.TestCase):
    def _run(self, freeze_file):
        return subprocess.run(
            [sys.executable, str(ENGINE_DIR / "run_sweep.py"),
             "--deadline-epoch", "9999999999",
             "--freeze-file", str(freeze_file)],
            cwd=str(REPO), capture_output=True, text=True,
        )

    def test_sweep_main_refuses_missing_freeze(self):
        """End-to-end: run_sweep.py exits non-zero before touching any variant."""
        with tempfile.TemporaryDirectory() as tmp:
            proc = self._run(Path(tmp) / "absent.json")
        self.assertEqual(proc.returncode, 2, proc.stderr)
        self.assertIn("REFUSING TO START", proc.stderr)

    def test_sweep_refuses_a_blended_freeze(self):
        """A blended record cannot start a fresh single-engine run."""
        proc = self._run(FREEZE)
        self.assertEqual(proc.returncode, 2, proc.stderr)
        self.assertIn("blended", proc.stderr)


if __name__ == "__main__":
    unittest.main(verbosity=2)
