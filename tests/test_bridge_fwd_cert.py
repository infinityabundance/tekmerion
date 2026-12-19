#!/usr/bin/env python3
"""Structural tests for the T11.123.9 generic bridge arithmetic fix.

Run with:
    python3 -m unittest tests.test_bridge_fwd_cert -v

These checks are fast and need no HOL Light.  They verify that:
  * the standalone certificate block exists and is bounded/generic;
  * general INT_ARITH_TAC on bridge implications is reachable only through
    the guarded helper, never directly at a call site;
  * the diagnostic prefixes and threshold are present;
  * the T11.123.1/T11.122.2 diagnosis harness anchors still match the bridge
    source exactly once each (so traces cannot silently drift).
"""

from __future__ import annotations

import importlib.util
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BRIDGE_FWD = ROOT / "tools" / "bridge_fwd_mont.ml"
DIAGNOSIS = ROOT / "tools" / "tomont_memory_diagnosis.py"
SELFTEST = ROOT / "tests" / "bridge_fwd_cert_selftest.sh"
SHIM = ROOT / "tests" / "bridge_fwd_cert_shim.ml"
DRIVER = ROOT / "tests" / "bridge_fwd_cert_selftest_driver.ml"


def load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


TMD = load_module("tomont_memory_diagnosis", DIAGNOSIS)


def extract_block(text: str) -> str:
    m = re.search(
        r"\(\* BEGIN FWD_CERT_STANDALONE \*\)(.*?)\(\* END FWD_CERT_STANDALONE \*\)",
        text,
        re.S,
    )
    if not m:
        raise AssertionError("FWD_CERT_STANDALONE block not found")
    return m.group(1)


def strip_ocaml_comments(text: str) -> str:
    prev = None
    cur = text
    while prev != cur:
        prev = cur
        cur = re.sub(r"\(\*.*?\*\)", "", cur, flags=re.S)
    return cur


def strip_ocaml_strings(text: str) -> str:
    return re.sub(r'"(?:\\.|[^"\\])*"', '""', text)


class BridgeFwdCertStructural(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.text = BRIDGE_FWD.read_text(encoding="utf-8")
        cls.block = extract_block(cls.text)
        cls.code = strip_ocaml_strings(strip_ocaml_comments(cls.block))

    def test_markers_unique(self):
        self.assertEqual(self.text.count("(* BEGIN FWD_CERT_STANDALONE *)"), 1)
        self.assertEqual(self.text.count("(* END FWD_CERT_STANDALONE *)"), 1)
        self.assertEqual(self.text.count("(* BEGIN FWD_LP_STANDALONE *)"), 1)
        self.assertEqual(self.text.count("(* END FWD_LP_STANDALONE *)"), 1)
        begin = self.text.index("(* BEGIN FWD_CERT_STANDALONE *)")
        end = self.text.index("(* END FWD_CERT_STANDALONE *)")
        lp_begin = self.text.index("(* BEGIN FWD_LP_STANDALONE *)")
        lp_end = self.text.index("(* END FWD_LP_STANDALONE *)")
        self.assertLess(begin, lp_begin)
        self.assertLess(lp_begin, lp_end)
        self.assertLess(lp_end, end)

    def test_guard_threshold_and_diagnostics(self):
        self.assertIn("let fwd_int_arith_guard_limit = 8", self.code)
        self.assertIn("FWD_ARITH_GUARD", self.block)
        self.assertIn("FWD_CERT_NOMATCH", self.block)
        self.assertRegex(
            self.block,
            r"refusing general INT_ARITH_TAC for %s on %d assumptions \(limit %d\)",
        )

    def test_general_int_arith_only_behind_guard(self):
        # Within the block, the implication prover must be the guarded helper
        # and the only other INT_ARITH_TAC is the closed FWD_NOT_NEG_GE lemma.
        self.assertEqual(self.code.count("INT_ARITH_TAC"), 2)
        guarded = re.search(
            r"let fwd_guarded_int_arith\b(.*?);;", self.block, re.S
        )
        self.assertIsNotNone(guarded)
        self.assertIn(
            "prove(bridge_mk_imps ths goal, INT_ARITH_TAC)", guarded.group(1)
        )
        self.assertIn(
            "~(&0 <= --G - &1) <=> (&0 <= G)", self.block
        )
        # No prove(bridge_mk_imps ...) anywhere outside the guarded helper.
        without_guarded = self.text.replace(guarded.group(0), "")
        self.assertNotIn("prove(bridge_mk_imps", without_guarded)
        self.assertEqual(
            self.text.count("prove(bridge_mk_imps ths goal, INT_ARITH_TAC)"), 1
        )

    def test_certificate_block_is_generic(self):
        # No target/modulus/atom branch in executable code (comments may
        # mention the historical witness).
        for word in (
            "tomont",
            "p384",
            "p_384",
            "bitval",
            "X25",
            "bignum",
            "register",
        ):
            self.assertNotIn(word.lower(), self.code.lower(), word)
        self.assertIn("fwd_cert_lp_feasible", self.code)
        self.assertIn("fwd_cert_nonneg", self.code)
        self.assertIn("fwd_linear_cert_prove", self.code)
        self.assertIn("fwd_prove_imps", self.code)
        self.assertIn("max_iterations = 20000", self.code)
        # Kernel-derived rules named in the certificate replay.
        for rule in (
            "INT_SUB_LE",
            "INT_LT_DISCRETE",
            "INT_LE_MUL",
            "INT_LE_ADD",
            "INT_LE_ANTISYM",
            "INT_RING",
            "INT_LE_CONV",
        ):
            self.assertIn(rule, self.code, rule)

    def test_bridge_call_sites_route_through_dispatcher(self):
        after = self.text[self.text.index("(* END FWD_CERT_STANDALONE *)") :]
        self.assertNotIn("INT_ARITH_TAC", after)
        for label in (
            "fwd_val_hi_le",
            "fwd_prove_bound",
            "fwd_forced_eqs",
            "fwd_try_force_atom",
            "fwd_try_force_bound",
            "update_tbl_eq",
            "fwd_final_certificate",
        ):
            self.assertIn(f'fwd_prove_imps "{label}"', after, label)

    def test_trace_harness_anchors_match_once(self):
        pairs = [("PROVE_BOUND", TMD.PROVE_BOUND_OLD, TMD.PROVE_BOUND_NEW)]
        pairs += [("PROPAGATE", TMD.PROPAGATE_OLD, TMD.PROPAGATE_NEW)]
        pairs += list(TMD.SOLVE_TRACE_PATCHES)
        self.assertEqual(
            self.text.count(TMD.PROVE_BOUND_OLD), 1, "PROVE_BOUND_OLD"
        )
        self.assertEqual(self.text.count(TMD.PROPAGATE_OLD), 1, "PROPAGATE_OLD")
        for what, old, new in TMD.SOLVE_TRACE_PATCHES:
            self.assertEqual(self.text.count(old), 1, what)
        for what, anchor, replacement in TMD.BRIDGE_STAGE_PATCHES:
            self.assertEqual(self.text.count(anchor), 1, what)
            self.assertIn(anchor, replacement, what)

    def test_selftest_assets(self):
        self.assertTrue(SELFTEST.is_file())
        self.assertTrue(SHIM.is_file())
        self.assertTrue(DRIVER.is_file())
        script = SELFTEST.read_text(encoding="utf-8")
        self.assertIn("BEGIN FWD_CERT_STANDALONE", script)
        self.assertIn("END FWD_CERT_STANDALONE", script)
        self.assertIn("BRIDGE_FWD_CERT_OK", script)
        self.assertIn("tools/cap.sh", script)
        self.assertIn("LINE_EDITOR=env", script)
        driver = DRIVER.read_text(encoding="utf-8")
        for token in (
            "fwd_cert_lp_feasible",
            "fwd_guarded_int_arith",
            "fwd_prove_imps",
            "fwd_int_arith_guard_limit",
            "FWD_ARITH_GUARD",
            "FWD_CERT_NOMATCH",
            "BRIDGE_FWD_CERT_OK",
        ):
            self.assertIn(token, driver, token)
        shim = SHIM.read_text(encoding="utf-8")
        for token in (
            "fwd_zero",
            "fwd_one",
            "bridge_int_lit",
            "bridge_lf_of_term",
            "bridge_mk_imps",
            "BRIDGE_INT_LE",
        ):
            self.assertIn(token, shim, token)


if __name__ == "__main__":
    unittest.main()
