#!/usr/bin/env python3
"""Tests for the preloaded Mont_help image (T11.112.6).

These tests are deterministic and do not run HOL Light: they check the
committed generator/emitter determinism, the committed image/semantic-table
pins, the axiom-mask/no-new-axiom invariants, and the generated loader source.
The full real-kernel build and two-build byte identity are receipt evidence
(XCII.706), not a unit test (one real load is ~620 s).

Run from the repository root:

    python3 -m unittest tests.test_mont_help_preloaded_image -v
"""

from __future__ import annotations

import hashlib
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
MONT = REPO / "research/dev-corpus/mont"
GEN = MONT / "gen_mont_help_image.py"
BUILD = MONT / "build_mont_help_image.sh"
IMAGE = MONT / "mont_help.image"
SEMANTICS = MONT / "mont_help_image.semantics.txt"
DIGEST = MONT / "mont_help_image.digest"
SOURCES = [
    REPO / "research/dev-corpus/shared/mont_telescopes.ml",
    MONT / "mont_help_extra.ml",
    MONT / "mont_help_widths.ml",
]
THEOREM_RE = re.compile(r"(?m)^let\s+([A-Za-z0-9_]+)\s*=\s*(?:prove|TAUT)\b")


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def digests(path: Path) -> dict[str, str]:
    out: dict[str, str] = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        if "=" in line:
            key, value = line.split("=", 1)
            out[key] = value
    return out


def committed_theorem_names() -> list[str]:
    names: list[str] = []
    for path in SOURCES:
        names.extend(THEOREM_RE.findall(path.read_text(encoding="utf-8")))
    return names


class MontHelpPreloadedImageTests(unittest.TestCase):
    def test_committed_image_and_semantics_pinned(self) -> None:
        self.assertTrue(IMAGE.is_file())
        self.assertTrue(SEMANTICS.is_file())
        self.assertTrue(DIGEST.is_file())
        self.assertLess(IMAGE.stat().st_size, 8_388_608)
        info = digests(DIGEST)
        self.assertEqual(info["format"], "tekmerion-mont-help-image/v1")
        self.assertEqual(info["image_bytes"], str(IMAGE.stat().st_size))
        self.assertEqual(info["image_sha256"], sha256_file(IMAGE))
        self.assertEqual(info["semantics_sha256"], sha256_file(SEMANTICS))
        self.assertEqual(info["theorems"], "118")
        input_lines = [
            line
            for line in DIGEST.read_text(encoding="utf-8").splitlines()
            if line.startswith("input=")
        ]
        self.assertGreaterEqual(len(input_lines), 6)
        for line in input_lines:
            body = line[len("input=") :]
            rel, sha = body.split(" sha256=", 1)
            path = REPO / rel
            self.assertTrue(path.is_file(), rel)
            self.assertEqual(sha, sha256_file(path), rel)

    def test_semantics_table_covers_all_bindings_and_basic_axioms_only(self) -> None:
        text = SEMANTICS.read_text(encoding="utf-8")
        self.assertTrue(text.startswith("MONT_HELP_SEMANTICS_V1\n"))
        lines = text.splitlines()
        thm_lines = [line for line in lines if line.startswith("thm=")]
        names = [line.split(" ", 1)[0][len("thm=") :] for line in thm_lines]
        self.assertEqual(len(names), 118)
        self.assertEqual(len(set(names)), 118)
        self.assertEqual(names, committed_theorem_names())
        for line in thm_lines:
            m = re.match(
                r"^thm=(\w+) mask=([0-9,]*|) hyps=(\d+) "
                r"concl_sha256=([0-9a-f]{64}) hyps_sha256=([0-9a-f]{64})$",
                line,
            )
            self.assertIsNotNone(m, line)
            assert m is not None
            mask = [x for x in m.group(2).split(",") if x]
            self.assertTrue(set(mask) <= {"1", "2", "3"}, line)
        axioms = sorted(line for line in lines if line.startswith("axiom="))
        self.assertEqual(
            [a.split(":", 1)[0] for a in axioms],
            ["axiom=1", "axiom=2", "axiom=3"],
        )
        self.assertNotIn("new_axiom", text)

    def test_emitter_is_deterministic_and_matches_committed_inputs(self) -> None:
        info = digests(DIGEST)
        image_abs = str(IMAGE.resolve())
        with tempfile.TemporaryDirectory() as tmp:
            t = Path(tmp)
            for mode in ("gen", "check"):
                a = t / f"{mode}_a.ml"
                b = t / f"{mode}_b.ml"
                for out in (a, b):
                    res = subprocess.run(
                        [sys.executable, str(GEN), mode, "--out", str(out)],
                        capture_output=True,
                        text=True,
                        check=False,
                    )
                    self.assertEqual(res.returncode, 0, res.stderr)
                self.assertEqual(a.read_bytes(), b.read_bytes(), mode)
            loader_a = t / "loader_a.ml"
            loader_b = t / "loader_b.ml"
            for out in (loader_a, loader_b):
                res = subprocess.run(
                    [
                        sys.executable,
                        str(GEN),
                        "loader",
                        "--out",
                        str(out),
                        "--image",
                        image_abs,
                        "--sha256",
                        info["image_sha256"],
                    ],
                    capture_output=True,
                    text=True,
                    check=False,
                )
                self.assertEqual(res.returncode, 0, res.stderr)
            self.assertEqual(loader_a.read_bytes(), loader_b.read_bytes())
            loader = loader_a.read_text(encoding="utf-8")
            gen = (t / "gen_a.ml").read_text(encoding="utf-8")
            check = (t / "check_a.ml").read_text(encoding="utf-8")
            names = committed_theorem_names()
            self.assertEqual(gen.count("\n  (\""), 118)
            self.assertEqual(check.count("\n  (\""), 118)
            for name in names:
                self.assertIn(f'("{name}", {name})', gen)
                self.assertIn(f'("{name}", {name})', check)
                self.assertIn(f'let {name} : thm = mont_help_assoc_internal "{name}";;', loader)
            self.assertIn(f'let mont_help_image_sha256 = "{info["image_sha256"]}";;', loader)
            self.assertIn(f'let mont_help_image_path = "{image_abs}";;', loader)
            for text in (gen, check, loader):
                self.assertNotIn(".bench", text)
                self.assertNotIn("proofs/", text)
                self.assertNotIn("new_axiom", text)
            self.assertNotIn("prove(", loader)
            self.assertNotIn("TAUT", loader)
            # The non-theorem helper definitions stay verbatim from committed source.
            for needle in (
                "let r_add_tm = `(+) : real -> real -> real`;;",
                "let mont_val w = mk_comb(r_of_num_tm, mk_comb(val_tm, w));;",
                "let mk_acc_lhs pos k =",
            ):
                self.assertIn(needle, loader)

    def test_build_script_syntax_and_caps(self) -> None:
        res = subprocess.run(
            ["bash", "-n", str(BUILD)], capture_output=True, text=True, check=False
        )
        self.assertEqual(res.returncode, 0, res.stderr)
        text = BUILD.read_text(encoding="utf-8")
        self.assertIn("tools/cap.sh", text)
        self.assertIn("--use-image", text)
        self.assertIn("mont_help_image.digest", text)
        self.assertNotIn("new_axiom", text)
        # The original unoptimised helper build stays available for comparison.
        self.assertTrue((MONT / "build_mont_help.sh").is_file())

    def test_committed_sources_introduce_no_axioms(self) -> None:
        for path in SOURCES + [MONT / "dev_moduli.ml"]:
            text = path.read_text(encoding="utf-8")
            self.assertNotIn("new_axiom", text, str(path))


if __name__ == "__main__":
    unittest.main()
