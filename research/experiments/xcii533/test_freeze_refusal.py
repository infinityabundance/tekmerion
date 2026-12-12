#!/usr/bin/env python3
"""T11.92.1 — the sweep must refuse to start when the freeze is missing or stale.

Run: ``python3 research/experiments/xcii533/test_freeze_refusal.py``
(or ``python3 -m unittest`` from that directory).
"""

import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve()
REPO = HERE.parents[3]
ENGINE_DIR = HERE.parent


def load_module(name, filename):
    spec = importlib.util.spec_from_file_location(name, ENGINE_DIR / filename)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


freeze_run = load_module("xcii533_freeze_run", "freeze_run.py")


class FreezeRefusal(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.path = Path(self.tmp.name) / "sweep-freeze.json"
        # Compute the live record once; reading the 150 MB emitter per test is
        # wasteful and unnecessary.
        self.live = freeze_run.compute_freeze(REPO)

    def tearDown(self):
        self.tmp.cleanup()

    def _write_tampered(self, **overrides):
        data = dict(self.live)
        data.update(overrides)
        self.path.write_text(json.dumps(data))

    def test_missing_freeze_refuses(self):
        with self.assertRaises(freeze_run.FreezeError):
            freeze_run.check_freeze(self.path, REPO)

    def test_matching_freeze_passes(self):
        freeze_run.write_freeze(self.path, REPO)
        frozen = freeze_run.check_freeze(self.path, REPO)
        self.assertEqual(frozen["emitter_sha256"], self.live["emitter_sha256"])
        self.assertEqual(frozen["seeds"], self.live["seeds"])

    def test_emitter_digest_mismatch_refuses(self):
        self._write_tampered(emitter_sha256="0" * 64)
        with self.assertRaises(freeze_run.FreezeError) as ctx:
            freeze_run.check_freeze(self.path, REPO)
        self.assertIn("emitter_sha256", str(ctx.exception))

    def test_pass_close_digest_mismatch_refuses(self):
        self._write_tampered(pass_close_sha256="0" * 64)
        with self.assertRaises(freeze_run.FreezeError) as ctx:
            freeze_run.check_freeze(self.path, REPO)
        self.assertIn("pass_close_sha256", str(ctx.exception))

    def test_git_revision_mismatch_refuses(self):
        self._write_tampered(git_revision="0" * 40)
        with self.assertRaises(freeze_run.FreezeError) as ctx:
            freeze_run.check_freeze(self.path, REPO)
        self.assertIn("git_revision", str(ctx.exception))

    def test_sweep_main_refuses_missing_freeze(self):
        """End-to-end: run_sweep.py exits non-zero before touching any variant."""
        missing = Path(self.tmp.name) / "absent.json"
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
