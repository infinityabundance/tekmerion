#!/usr/bin/env python3
"""Tests for T11.89.17: the emitter source identity and its dimension.

The evidence-identity flaw XCII.487 found was that `currently_reproducible` was
bound to the *debug emitter binary digest*, so any rebuild invalidated all
recorded rows even when the emitted bytes were unchanged.  The fix binds the
dimension to a **source identity** instead: a SHA-256 over the canonical sorted
`(path, sha256)` list for `Cargo.toml`, `Cargo.lock` and every `src/**/*.rs`.

Run directly:

    python3 tests/test_evidence_source_identity.py

or with the stdlib runner:

    python3 -m unittest tests.test_evidence_source_identity
"""

from __future__ import annotations

import os
import sys
import tempfile
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "tools"))

import emission_census  # noqa: E402
import evidence_dimensions as ed  # noqa: E402


def write(root: str, rel: str, data: str) -> str:
    path = os.path.join(root, rel)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as handle:
        handle.write(data)
    return path


def synthetic_tree(root: str) -> None:
    write(root, "Cargo.toml", '[package]\nname = "emit"\n')
    write(root, "Cargo.lock", 'version = 3\n')
    write(root, "src/lib.rs", "pub fn emitted() -> u8 { 1 }\n")
    write(root, "src/bin/emit.rs", "fn main() {}\n")


class SourceIdentityTests(unittest.TestCase):
    def test_source_identity_is_well_formed(self):
        with tempfile.TemporaryDirectory() as root:
            synthetic_tree(root)
            identity = ed.emitter_source_identity(root)
            self.assertTrue(ed.is_hex64(identity))

    def test_a_source_digest_change_moves_the_identity(self):
        # (a) a changed `src/*.rs` digest changes the source identity.
        with tempfile.TemporaryDirectory() as root:
            synthetic_tree(root)
            before = ed.emitter_source_identity(root)
            write(root, "src/lib.rs", "pub fn emitted() -> u8 { 2 }\n")
            after = ed.emitter_source_identity(root)
            self.assertNotEqual(before, after)

    def test_b_a_rebuild_with_unchanged_source_does_not_move_identity(self):
        # (b) a rebuild (new mtime, new binary bytes) with unchanged source
        # leaves the source identity fixed.
        with tempfile.TemporaryDirectory() as root:
            synthetic_tree(root)
            before = ed.emitter_source_identity(root)
            # "Rebuild": rewrite the same source (new mtime) and drop a fresh
            # binary outside `src/`.  Neither may move the source identity.
            write(root, "src/lib.rs", "pub fn emitted() -> u8 { 1 }\n")
            write(root, "target/debug/emit", "ELF-but-a-different-build")
            after = ed.emitter_source_identity(root)
            self.assertEqual(before, after)

    def test_c_matching_source_identity_and_match_is_yes(self):
        # (c) a row with the measured source identity and `matches=yes` is yes.
        # The recorded binary digest deliberately differs from the live cache
        # digest: a rebuild must not move the decision when the source is equal.
        digest = "a" * 64
        row = {
            "task": "arm.synthetic.SYNTHETIC_CORRECT",
            "emission_path": "standard",
            "emitted_sha256": digest,
            "audit_sha256": digest,
            "matches": "yes",
            "emitter_sha256": "b" * 64,
            "emitter_bytes_sha256": "b" * 64,
            "emitter_source_sha256": ed.emitter_source_identity(),
        }
        for rebuilt_binary in (None, "b" * 64, "d" * 64):
            cache = {} if rebuilt_binary is None else {"arm": rebuilt_binary}
            value, reason = ed.current_emission_dimension(
                row["task"], {}, {row["task"]: row}, cache
            )
            self.assertEqual(value, "yes")
            self.assertEqual(reason, "")

    def test_d_stale_source_identity_is_unknown(self):
        # (d) a row whose source identity differs from the measured tree is
        # unknown, and the reason names both identities.
        digest = "a" * 64
        stale = "c" * 64
        row = {
            "task": "arm.synthetic.SYNTHETIC_CORRECT",
            "emission_path": "standard",
            "emitted_sha256": digest,
            "audit_sha256": digest,
            "matches": "yes",
            "emitter_sha256": "b" * 64,
            "emitter_bytes_sha256": "b" * 64,
            "emitter_source_sha256": stale,
        }
        value, reason = ed.current_emission_dimension(
            row["task"], {}, {row["task"]: row}, {}
        )
        self.assertEqual(value, "unknown")
        self.assertTrue(reason.startswith("stale-emitter-source:"), reason)
        self.assertIn(f"recorded={stale}", reason)
        self.assertIn(
            f"current={ed.emitter_source_identity()}", reason
        )

    def test_legacy_row_without_source_identity_keeps_binary_binding(self):
        # A historical row with no source identity is not silently
        # reinterpreted: it keeps the binary-digest fallback.
        digest = "a" * 64
        row = {
            "task": "arm.synthetic.SYNTHETIC_CORRECT",
            "emission_path": "standard",
            "emitted_sha256": digest,
            "audit_sha256": digest,
            "matches": "yes",
            "emitter_sha256": "b" * 64,
            "emitter_bytes_sha256": "b" * 64,
        }
        value, reason = ed.current_emission_dimension(
            row["task"], {}, {row["task"]: row}, {"arm": "d" * 64}
        )
        self.assertEqual(value, "unknown")
        self.assertTrue(reason.startswith("stale-emitter-digest:"), reason)

    def test_census_appends_source_column_last(self):
        self.assertEqual(
            emission_census.COLUMNS[-1], "emitter_source_sha256"
        )
        self.assertEqual(
            emission_census.COLUMNS[:9],
            [
                "task",
                "emission_path",
                "emitted_sha256",
                "audit_sha256",
                "matches",
                "command",
                "compiler_revision",
                "emitter_sha256",
                "emitter_bytes_sha256",
            ],
        )


if __name__ == "__main__":
    unittest.main(verbosity=2)
