#!/usr/bin/env python3
"""Tests for tools/dev_jail.sh (T11.112.4 proof-tree isolation wrapper).

The wrapper runs a command with the default-denied proof roots replaced by
empty directories inside an unprivileged namespace.  These tests verify that a
command inside the wrapper sees the proof roots empty and proof paths absent
(fail closed), that the selector still reproduces the frozen manifest from the
committed digest snapshot without unlocking, and that the canonical host tree
remains mode 000 and the exposure log stays unchanged afterward.
"""

from __future__ import annotations

import hashlib
import json
import os
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WRAPPER = ROOT / "tools/dev_jail.sh"
SELECTOR = ROOT / "tools/select_sealed_targets.py"
FROZEN_SHA256 = "4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605"
PROOF_ROOTS = [
    ".bench/s2n-bignum/arm/proofs",
    ".bench/s2n-bignum/x86/proofs",
    ".bench/ml_files",
]
EXPOSURE_LOG = ROOT / "research/axis-a/proof-consultations.jsonl"


class DevJailTests(unittest.TestCase):
    def host_modes(self) -> dict[str, str]:
        modes = {}
        for rel in PROOF_ROOTS:
            path = ROOT / rel
            try:
                st = os.lstat(path)
            except FileNotFoundError:
                continue
            modes[rel] = f"{stat.S_IMODE(st.st_mode):04o}"
        return modes

    def exposure_text(self) -> str:
        if not EXPOSURE_LOG.is_file():
            return ""
        return EXPOSURE_LOG.read_text(encoding="utf-8")

    def require_backend(self) -> None:
        completed = subprocess.run(
            [str(WRAPPER), "--check"],
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=False,
        )
        if completed.returncode != 0:
            self.skipTest(
                "dev_jail isolation backend unavailable on this host: "
                + completed.stdout.strip()
                + " "
                + completed.stderr.strip()
            )
        self.assertIn("dev_jail: backend=", completed.stdout)
        self.assertNotIn("backend=none", completed.stdout)

    def test_check_reports_a_working_backend(self) -> None:
        self.require_backend()

    def test_command_inside_jail_sees_proof_roots_empty_and_host_stays_locked(self) -> None:
        self.require_backend()
        before_modes = self.host_modes()
        before_log = self.exposure_text()
        script = r"""
import os, sys
roots = sys.argv[1:]
imported = []
for rel in roots:
    path = os.path.join(os.getcwd(), rel)
    if not os.path.exists(path):
        imported.append([rel, "absent"])
        continue
    try:
        entries = os.listdir(path)
    except PermissionError:
        imported.append([rel, "unreadable"])
        continue
    imported.append([rel, "empty" if entries == [] else "entries:" + str(entries)])
print("ROOTS " + repr(imported))
target = os.path.join(os.getcwd(), ".bench/s2n-bignum/arm/proofs/base.ml")
try:
    with open(target, "rb") as handle:
        handle.read(1)
    print("OPEN_OK")
except OSError as exc:
    print("OPEN_BLOCKED " + type(exc).__name__)
"""
        completed = subprocess.run(
            [
                str(WRAPPER),
                "--without-proofs",
                "--",
                sys.executable,
                "-c",
                script,
                *PROOF_ROOTS,
            ],
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(
            completed.returncode,
            0,
            f"wrapper failed: {completed.stdout}\n{completed.stderr}",
        )
        self.assertIn("OPEN_BLOCKED", completed.stdout)
        self.assertNotIn("OPEN_OK", completed.stdout)
        self.assertNotIn("entries:", completed.stdout)
        self.assertIn("'.bench/s2n-bignum/arm/proofs', 'unreadable'", completed.stdout)
        self.assertIn(".bench/ml_files', 'unreadable'", completed.stdout)
        self.assertEqual(
            self.host_modes(), before_modes, "host proof-root modes changed"
        )
        for rel, mode in before_modes.items():
            self.assertEqual(mode, "0000", f"{rel} was not locked on the host")
        self.assertEqual(self.exposure_text(), before_log, "exposure log changed")

    def test_selector_in_jail_reproduces_the_frozen_manifest_without_unlock(self) -> None:
        self.require_backend()
        before_log = self.exposure_text()
        with tempfile.TemporaryDirectory() as tmp:
            out = os.path.join(tmp, "targets.json")
            completed = subprocess.run(
                [
                    str(WRAPPER),
                    "--without-proofs",
                    "--",
                    sys.executable,
                    str(SELECTOR),
                    "--out",
                    out,
                ],
                cwd=ROOT,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(
                completed.returncode,
                0,
                f"selector in jail failed: {completed.stdout}\n{completed.stderr}",
            )
            digest = hashlib.sha256(Path(out).read_bytes()).hexdigest()
            self.assertEqual(digest, FROZEN_SHA256)
        self.assertEqual(self.exposure_text(), before_log, "exposure log changed")
        manifest = json.loads(
            (ROOT / "research/sealed/targets.json").read_text(encoding="utf-8")
        )
        self.assertEqual(len(manifest["targets"]), 12)


if __name__ == "__main__":
    unittest.main()
