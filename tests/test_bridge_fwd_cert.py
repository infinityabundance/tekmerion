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


def extract_named_block(text: str, name: str) -> str:
    m = re.search(
        rf"\(\* BEGIN {name} \*\)(.*?)\(\* END {name} \*\)",
        text,
        re.S,
    )
    if not m:
        raise AssertionError(f"{name} block not found")
    return m.group(1)


def extract_block(text: str) -> str:
    return extract_named_block(text, "FWD_CERT_STANDALONE")


def extract_word_block(text: str) -> str:
    return extract_named_block(text, "FWD_WORD_STANDALONE")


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
        cls.word_block = extract_word_block(cls.text)
        cls.word_code = strip_ocaml_strings(strip_ocaml_comments(cls.word_block))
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
        # Kernel-derived rules named in the certificate replay and rounding.
        for rule in (
            "INT_SUB_LE",
            "INT_LT_DISCRETE",
            "INT_LE_MUL",
            "INT_LE_ADD",
            "INT_LE_ANTISYM",
            "INT_RING",
            "INT_LE_CONV",
            "INT_LT_RADD",
            "INT_LT_LMUL_EQ",
            "INT_LET_TRANS",
            "INT_REDUCE_CONV",
            "FWD_INT_LT_SUC_LE",
        ):
            self.assertIn(rule, self.code, rule)

    def test_integer_rounding_and_decide_are_generic(self):
        self.assertIn("FWD_INT_LT_SUC_LE", self.code)
        for name in (
            "fwd_lc_rref",
            "fwd_lc_contradiction",
            "fwd_lc_vaddc",
            "fwd_lc_row_limit",
            "fwd_lc_atom_limit",
            "fwd_lc_free_limit",
            "fwd_lc_constraint_limit",
            "fwd_lc_cell_limit",
            "fwd_cert_probe_binary",
        ):
            self.assertIn(name, self.code, name)
        self.assertIn("floor_num", self.code)
        self.assertIn("ceiling_num", self.code)
        self.assertIn("fwd_cert_interval_narrow", self.code)
        self.assertIn("fwd_cert_decide_atom", self.code)
        self.assertIn("fwd_cg_node", self.code)
        # Bounded CG closure: explicit cut/round budgets, no unbounded loop.
        self.assertIn("max_cuts = 64", self.code)
        self.assertIn("max_pairs = 512", self.code)
        self.assertIn("max_rounds = 3", self.code)
        # Decision outcomes are classified (decided/binary/uncertifiable/
        # infeasible), so the caller can refuse explicitly.
        for tag in ("decided", "binary", "uncertifiable", "infeasible"):
            self.assertIn(tag, self.block, tag)

    def test_failed_proof_reclaims_transient_heap_and_bounds_message(self):
        self.assertIn("fwd_reclaim_after_failure", self.block)
        self.assertIn("fwd_truncate_failure_message", self.block)
        self.assertIn("Gc.full_major ()", self.block)
        guarded = self.block[self.block.index("let fwd_guarded_int_arith"):]
        guarded = guarded[: guarded.index("let FWD_NOT_NEG_GE")]
        self.assertIn("fwd_reclaim_after_failure before", guarded)
        self.assertIn("fwd_truncate_failure_message s", guarded)
        self.assertIn("let fwd_failure_message_limit = 512", self.block)
        self.assertIn("let fwd_reclaim_growth_bytes = 32 * 1024 * 1024", self.block)

    def test_force_atom_decides_outside_and_never_probes(self):
        fn = self.text[self.text.index("let fwd_try_force_atom "):]
        fn = fn[: fn.index("let fwd_try_force_bound ")]
        self.assertIn("fwd_cert_decide_atom", fn)
        self.assertIn("try_val v", fn)
        self.assertNotIn("try_val fwd_zero", fn)
        self.assertNotIn("try_val fwd_one", fn)
        self.assertIn("FWD_UNCERTIFIABLE_ATOM", fn)
        self.assertIn("FWD_UNCERTIFIABLE_ATOM", self.text)
        self.assertIn("not decidable to 0/1", self.text)

    def test_bounded_binary_force_aggregate_is_generic_and_capped(self):
        for token in (
            "fwd_binary_probe_cap = 24",
            "fwd_binary_probe_rows = 24",
            "fwd_binary_probe_fuel = 6",
            "fwd_binary_probe_closure",
            "fwd_try_prove_binary_force",
            "fwd_cert_probe_binary",
            "fwd_extra_ineq_ths",
        ):
            self.assertIn(token, self.text, token)
        body = self.text[self.text.index("let fwd_try_prove_binary_force "):]
        body = body[: body.index("let fwd_try_force_bound ")]
        self.assertIn("fwd_cert_probe_binary", body)
        self.assertIn("Some v when Num.eq_num v fwd_zero -> [fwd_zero]", body)
        self.assertIn('fwd_prove_imps "fwd_binary_force"', body)
        self.assertNotIn("tomont", body.lower())
        self.assertNotIn("p384", body.lower())
        call = self.text[self.text.index("let try_probe_restart ()"):]
        call = call[: call.index("let uncertifiable ()")]
        self.assertIn("!binary_probe_left <= 0", call)
        self.assertIn("fwd_try_prove_binary_force", call)
        self.assertIn("decr binary_probe_left", call)
        self.assertIn("FWD_SPLIT_LIMIT", self.text)
        self.assertEqual(self.text.count("try_probe_restart ()"), 3)

    def test_bounded_proof_interval_contradiction_is_generic_and_capped(self):
        for token in (
            "fwd_cert_int_row_limit = 1024",
            "fwd_cert_int_atom_limit = 1024",
            "fwd_cert_int_fact_limit = 4096",
            "fwd_cert_int_round_limit = 16",
            "fwd_cert_int_plan",
            "fwd_cert_interval_contradiction",
            "fwd_cert_force_value_from_contradiction",
            "FWD_INT_PLAN_LIMIT",
        ):
            self.assertIn(token, self.text, token)
        block = self.block
        plan = block[block.index("let fwd_cert_int_plan "):]
        plan = plan[: plan.index("let fwd_cert_interval_contradiction ")]
        for token in (
            "fwd_cert_int_row_limit",
            "fwd_cert_int_atom_limit",
            "fwd_cert_int_fact_limit",
            "fwd_cert_int_round_limit",
            "FWD_INT_PLAN_LIMIT",
            "Num.ceiling_num",
            "Num.floor_num",
        ):
            self.assertIn(token, plan, token)
        contra = block[block.index("let fwd_cert_interval_contradiction "):]
        for token in (
            "fwd_prove_imps",
            "fwd_guarded_int_arith",
            "NOT_INTRO",
            "DISCH pin_eq_tm",
            "FWD_INT_PROOF_ID",
        ):
            self.assertIn(token, contra, token)
        word = self.word_block
        force = word[word.index("let fwd_cert_force_value_from_contradiction "):]
        for token in (
            "FWD_INT_BINARY_CASES",
            "DISJ_CASES",
            "Num.eq_num v fwd_zero",
            "Num.sub_num fwd_one v",
        ):
            self.assertIn(token, force, token)
        for forbidden in ("tomont", "p384", "carry_s", "385"):
            self.assertNotIn(forbidden, plan.lower())
            self.assertNotIn(forbidden, force.lower())
        body = self.text[self.text.index("let fwd_try_prove_binary_force "):]
        body = body[: body.index("let fwd_try_force_bound ")]
        self.assertIn("fwd_cert_interval_contradiction rows tbl target pin", body)
        self.assertIn("fwd_cert_force_value_from_contradiction", body)
        self.assertNotIn("tomont", body.lower())
        self.assertNotIn("p384", body.lower())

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
            "fwd_linear_contradiction",
            "fwd_binary_force",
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

    def test_linear_contradiction_is_bounded_and_fail_closed(self):
        self.assertIn("fwd_try_linear_contradiction", self.text)
        self.assertIn("let fwd_lc_cell_limit = 50000", self.code)
        self.assertIn("let fwd_lc_row_limit = 512", self.code)
        self.assertIn("let fwd_lc_atom_limit = 512", self.code)
        self.assertIn("let fwd_lc_free_limit = 128", self.code)
        self.assertIn("let fwd_lc_constraint_limit = 2048", self.code)
        # The contradiction attempt is only an optional pre-check; on failure
        # the original fail-closed refusal is preserved.
        self.assertIn(
            "match fwd_try_linear_contradiction rows_acc tbl_acc with", self.text
        )
        self.assertIn(
            "FWD_UNCERTIFIABLE_ATOM: residual not divisible by modulus after forcing",
            self.text,
        )
        self.assertIn("fwd_try_linear_contradiction !rows_acc !tbl_ref", self.text)

    def test_word_linearisation_structural(self):
        self.assertEqual(self.text.count("(* BEGIN FWD_WORD_STANDALONE *)"), 1)
        self.assertEqual(self.text.count("(* END FWD_WORD_STANDALONE *)"), 1)
        for rule in (
            "FWD_WC_TEL_2",
            "FWD_WC_TEL_3",
            "FWD_VAL_WORD_NOT_ZERO",
            "FWD_VAL_WORD_NOT_CONST",
            "FWD_VAL_WORD_AND_BINARY",
            "FWD_BITVAL_TRUE",
            "FWD_BITVAL_FALSE",
            "FWD_INT_QUOTIENT_NONNEG",
            "FWD_MASK_AND_EQ",
            "FWD_VAL_DIVMOD_SUBWORD",
            "FWD_VAL_SHL_LOW",
            "FWD_VAL_SUBWORD_JOIN_SPLIT",
            "FWD_VAL_WORD_SUB_ZERO",
            "FWD_VAL_USHR_HI_INT",
            "FWD_MASK_AND_WORD_SYM",
        ):
            self.assertIn(rule, self.word_code, rule)
        self.assertIn("let fwd_split_limit = 4", self.word_code)
        self.assertIn("fwd_split_plan", self.word_code)
        self.assertIn("fwd_word_op_shape", self.word_code)
        self.assertIn("fwd_is_word_const_tm", self.word_code)
        # Bounded split fallback and explicit symbolic refusal live outside the
        # word block in the linearisation driver.
        self.assertIn("FWD_SPLIT_LIMIT", self.text)
        self.assertIn("FWD_WORD_OP_REFUSED", self.text)
        self.assertIn("FWD_INT_BINARY_CASES", self.word_code)
        self.assertIn("FWD_UNCERTIFIABLE_ATOM", self.text)

    def test_bool_fact_rows_and_inequalities_are_threaded(self):
        self.assertIn("fwd_bool_fact_rows", self.text)
        self.assertIn("fwd_ineq_ths", self.text)
        self.assertIn("fwd_bool_ty", self.text)
        self.assertIn("fwd_int_ty", self.text)
        self.assertIn("fwd_extra_ineq_ths", self.text)
        self.assertIn("FWD_BITVAL_TRUE", self.text)
        self.assertIn("FWD_BITVAL_FALSE", self.text)

    def test_selftest_assets(self):
        self.assertTrue(SELFTEST.is_file())
        self.assertTrue(SHIM.is_file())
        self.assertTrue(DRIVER.is_file())
        script = SELFTEST.read_text(encoding="utf-8")
        self.assertIn("BEGIN FWD_CERT_STANDALONE", script)
        self.assertIn("END FWD_CERT_STANDALONE", script)
        self.assertIn("BEGIN FWD_WORD_STANDALONE", script)
        self.assertIn("END FWD_WORD_STANDALONE", script)
        self.assertIn('needs "Library/words.ml"', script)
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
            "fwd_cert_decide_atom",
            "fwd_reclaim_after_failure",
            "fwd_truncate_failure_message",
            "reclaim: helper triggers",
            "round: 2*x<=1",
            "round: 2*x<=3",
            "round: 2*x<=-1",
            "round: 2*x=1 equality contradiction",
            "round: 3*x=y",
            "decide: binary range",
            "decide: 3*x=y",
            "decide: non-binary range",
            "decide: 2*x=1 is infeasible",
            "FWD_WC_TEL_2",
            "FWD_VAL_WORD_NOT_CONST",
            "FWD_VAL_WORD_AND_BINARY",
            "FWD_MASK_AND_EQ",
            "FWD_VAL_SHL_LOW",
            "FWD_VAL_SUBWORD_JOIN_SPLIT",
            "word_op: not shape",
            "word_op: and_const_left",
            "word_op: symbolic and shape",
            "word_op: xor_and_self shape",
            "word_op: xor_const shape",
            "word_op: xor_symbolic shape",
            "word_op: shl shape",
            "word_op: ushr shape",
            "word_op: subword shape",
            "split: limit is 4",
            "split: 3 bit atoms plans split",
            "split: 5 bit atoms refused",
            "split: non-bit atoms plan none",
            "word: quotient_signed",
            "lc: limits positive",
            "lc: atom limit refuses",
            "lc: rref free/pivot split",
            "lc: infeasible box yields certificate",
            "lc: feasible box yields none",
            "lc: contradictory free bounds yield certificate",
            "lc: consistent free bounds yield none",
            "probe: x=1 forces 1 under 0..1 bounds",
            "probe: x=0 forces 0 under 0..1 bounds",
            "probe: free binary target has no forced value",
            "probe: non-binary bounds refused",
            "int_plan: limits positive",
            "int_plan: row limit refuses",
            "int_plan: infeasible pin yields contradiction plan",
            "int_plan: feasible pin yields no plan",
            "int_contra: infeasible pin yields negation theorem",
            "int_contra: hypotheses drawn from inputs",
            "int_contra: stamps bounded",
            "int_contra: feasible pin yields none",
            "int_force: derives forced binary value",
            "int_force: hypotheses drawn from inputs",
            "int_force: stamps bounded",
            "int_force: non-binary value refused",
        ):
            self.assertIn(token, driver, token)
        shim = SHIM.read_text(encoding="utf-8")
        for token in (
            "fwd_zero",
            "fwd_one",
            "bridge_int_lit",
            "bridge_lf_of_term",
            "bridge_lf_term",
            "bridge_mk_imps",
            "BRIDGE_INT_LE",
        ):
            self.assertIn(token, shim, token)


if __name__ == "__main__":
    unittest.main()
