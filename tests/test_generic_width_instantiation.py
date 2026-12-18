#!/usr/bin/env python3
"""Deterministic tests for T11.116.7 width-generic instantiation.

These tests do not run HOL Light. They verify that the repeated width-dependent
selection/correction family is proved once symbolically (no modulus/task/register
specialisation or width numerals inside the generic statements), that widths
4..9 are pure instantiations of those generic lemmas, that the generator is
deterministic, and that the committed kernel instantiation/refusal harness is
present and covers the expected refusal cases.

The kernel-checked instantiation/refusal run itself is executed by
research/dev-corpus/mont/run_generic_inst_check.sh under tools/cap.sh and is
recorded in research/receipts/xcii729-width-generic-instantiation.md.
"""

from __future__ import annotations

import hashlib
import re
import subprocess
import sys
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
MONT = REPO / "research/dev-corpus/mont"
EXTRA = MONT / "mont_help_extra.ml"
WIDTHS = MONT / "mont_help_widths.ml"
GEN = MONT / "gen_mont_help_widths.py"
HARNESS = MONT / "generic_inst_check.ml"
RUNNER = MONT / "run_generic_inst_check.sh"

B = 2**64


def block(source: str, start: str, end: str) -> str:
    a = source.index(start)
    b = source.index(end, a)
    return source[a:b]


def width_values(n: int) -> tuple[str, str, str]:
    r = str(B**n)
    c = str(0x100000000 + (2 * n + 1))
    p = str(int(r) - int(c))
    return r, c, p


class GenericWidthInstantiationTests(unittest.TestCase):
    def test_generic_lemmas_are_width_and_task_generic(self) -> None:
        text = EXTRA.read_text(encoding="utf-8")
        for name, nxt in (
            ("mont_coprime_shift", "let mont_coprime_r_pow2"),
            ("mont_coprime_r_pow2", "let mont_t_lt_2p_gen"),
            ("mont_t_lt_2p_gen", "let mont_select_mod_gen"),
            ("mont_select_mod_gen", "let mont_require_conv"),
            ("mont_correction_gen", "let mont_inst_correction"),
        ):
            body = block(text, f"let {name} = prove(", nxt)
            self.assertTrue(body.rstrip().endswith(";;"), name)
            # Generic statements are symbolic over R/C/P/AB/Q/Tv/...; they must
            # not contain concrete moduli, task ids, register names or long
            # width-derived numerals.
            for forbidden in (
                "p_25519",
                "p_256",
                "p_384",
                "p_521",
                "p_sm2",
                "p_dev_",
                "dev_",
                "bignum_",
                "X0",
                "X1",
                "montmul",
            ):
                self.assertNotIn(forbidden, body, (name, forbidden))
            self.assertIsNone(
                re.search(r"\b[0-9]{8,}\b", body), f"concrete numeral in {name}"
            )
        sel = block(text, "let mont_select_mod_gen = prove(", "let mont_require_conv")
        corr = block(text, "let mont_correction_gen = prove(", "let mont_inst_correction")
        for letter in ("R", "C", "P"):
            self.assertIn(f" {letter} ", sel)
            self.assertIn(f" {letter} ", corr)
        self.assertIn("coprime(C,R)", corr)
        self.assertIn("inverse_mod P R", corr)

    def test_widths_4_to_9_are_instantiations_not_reproofs(self) -> None:
        extra = EXTRA.read_text(encoding="utf-8")
        widths = WIDTHS.read_text(encoding="utf-8")
        r4, c4, p4 = width_values(4)
        n4_sel = block(extra, "let MONT_SELECT_MOD = mont_inst_select_mod", "let MONT_CONG_CANCEL")
        n4_corr = block(extra, "let MONT_CORRECTION_N4 = mont_inst_correction", "let SUM4_WORDLIST")
        for token in (r4, c4, p4, "mont_inst_select_mod"):
            self.assertIn(token, n4_sel)
        for token in (r4, c4, p4, "mont_inst_correction", "4"):
            self.assertIn(token, n4_corr)
        for n in range(5, 10):
            r, c, p = width_values(n)
            sel_head = f"let MONT_SELECT_MOD_N{n} =\n  mont_inst_select_mod"
            corr_head = f"let MONT_CORRECTION_N{n} =\n  mont_inst_correction"
            self.assertIn(sel_head, widths)
            self.assertIn(corr_head, widths)
            self.assertIn(f'mont_inst_select_mod "{r}" "{c}" "{p}"', widths)
            self.assertIn(f'mont_inst_correction "{r}" "{c}" "{p}" {n}', widths)
            self.assertNotIn(f"let MONT_SELECT_MOD_N{n} = prove(", widths)
            self.assertNotIn(f"let MONT_CORRECTION_N{n} = prove(", widths)
        # Only the eight remaining cheap helpers are proved per width (5 * 8).
        self.assertEqual(widths.count("= prove("), 40)
        self.assertLess(len(widths.splitlines()), 500)

    def test_generator_is_deterministic_and_matches_committed_output(self) -> None:
        res = subprocess.run(
            [sys.executable, str(GEN), "--check"],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(res.returncode, 0, res.stderr)
        before = hashlib.sha256(WIDTHS.read_bytes()).hexdigest()
        res2 = subprocess.run(
            [sys.executable, str(GEN), "--check"],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(res2.returncode, 0, res2.stderr)
        after = hashlib.sha256(WIDTHS.read_bytes()).hexdigest()
        self.assertEqual(before, after)
        self.assertIn("gen_mont_help_widths: OK", res.stdout)
        self.assertIn(f"sha256={before}", res.stdout)

    def test_refusal_harness_and_runner_are_present(self) -> None:
        self.assertTrue(HARNESS.is_file())
        self.assertTrue(RUNNER.is_file())
        self.assertTrue(RUNNER.stat().st_mode & 0o111)
        harness = HARNESS.read_text(encoding="utf-8")
        for needle in (
            "expect_refusal \"select P+C!=R\"",
            "expect_refusal \"select 0<P\"",
            "expect_refusal \"correction odd C\"",
            "expect_refusal \"correction radix\"",
            "expect_refusal \"correction width\"",
            "GENERIC_INST_CHECK_OK",
        ):
            self.assertIn(needle, harness)
        runner = RUNNER.read_text(encoding="utf-8")
        self.assertIn("tools/cap.sh", runner)
        self.assertIn("build_mont_help.sh", runner)
        self.assertIn("--timeout", runner)


if __name__ == "__main__":
    unittest.main()
