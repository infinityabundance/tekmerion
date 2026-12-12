#!/usr/bin/env python3
"""T11.93.2 — the XCII.534 sweep must refuse a changed identity or stale freeze.

Run: ``python3 research/experiments/xcii534/test_freeze_refusal.py``

The per-dimension (seed / population / kernel / configuration / budget) and
acceptance tests live in ``research/experiments/test_experiment_identity.py``;
this file runs them for XCII.534 and adds the end-to-end ``run_sweep.py``
refusal.
"""

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve()
REPO = HERE.parents[3]
ENGINE_DIR = HERE.parent

sys.path.insert(0, str(HERE.parent.parent))
from test_experiment_identity import (  # noqa: E402,F401
    DeclaredConfiguration,
    Xcii534Identity,
)


class SweepRefusesMissingFreeze(unittest.TestCase):
    def test_sweep_main_refuses_missing_freeze(self):
        """End-to-end: run_sweep.py exits non-zero before touching any variant."""
        with tempfile.TemporaryDirectory() as tmp:
            missing = Path(tmp) / "absent.json"
            proc = subprocess.run(
                [sys.executable, str(ENGINE_DIR / "run_sweep.py"),
                 "--deadline-epoch", "9999999999",
                 "--freeze-file", str(missing)],
                cwd=str(REPO), capture_output=True, text=True,
            )
        self.assertEqual(proc.returncode, 2, proc.stderr)
        self.assertIn("REFUSING TO START", proc.stderr)


if __name__ == "__main__":
    unittest.main(verbosity=2)
