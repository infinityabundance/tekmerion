#!/usr/bin/env python3
"""Tests for the residual-directed invariant placement prototype (T11.90.6).

Development-only.  Standard library only.  No network, no cargo, no HOL.

Run from the repository root:

    python3 -m unittest discover -s dev/invariant_placement -p 'test_*.py'

or:

    python3 -m unittest dev/invariant_placement/test_placement.py -v
"""

from __future__ import annotations

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import demo  # noqa: E402
import placement  # noqa: E402
from placement import (  # noqa: E402
    Affine,
    I,
    Invariant,
    SelectionRefused,
    UnknownInstruction,
    check_obligations,
    residual,
    select_cut,
    symbolic_state,
)


class ClassACutTests(unittest.TestCase):
    def setUp(self) -> None:
        self.model = demo.class_a_program()

    def test_old_cut_contributions_equal(self) -> None:
        res = residual(self.model.program, self.model.old_cut, self.model.invariant)
        self.assertTrue(res.contributions_equal)
        self.assertEqual(res.difference, res.high - res.expected)
        self.assertEqual(res.monomials, 5)

    def test_old_cut_residual_nonzero(self) -> None:
        res = residual(self.model.program, self.model.old_cut, self.model.invariant)
        self.assertFalse(res.difference.is_zero())
        self.assertGreater(res.monomials, 0)

    def test_later_cut_contributions_distinct(self) -> None:
        res = residual(self.model.program, self.model.later_cut, self.model.invariant)
        self.assertFalse(res.contributions_equal)
        self.assertNotEqual(res.low, res.high)

    def test_later_cut_residual_zero(self) -> None:
        res = residual(self.model.program, self.model.later_cut, self.model.invariant)
        self.assertTrue(res.difference.is_zero())
        self.assertEqual(res.monomials, 0)

    def test_selection_selects_later_cut(self) -> None:
        result = select_cut(self.model.program, self.model.invariant)
        self.assertEqual(result.selected.cut, self.model.later_cut)
        self.assertEqual(result.selected.monomials, 0)
        self.assertFalse(result.selected.contributions_equal)

    def test_old_cut_refused_as_equal(self) -> None:
        result = select_cut(self.model.program, self.model.invariant)
        statuses = {uid: status for uid, _label, status in result.evaluated}
        self.assertIn("a13b == a14b", statuses[self.model.old_cut])


class PathInterceptionTests(unittest.TestCase):
    def setUp(self) -> None:
        self.model = demo.class_a_program()

    def test_epilogue_cuts_intercept_all_paths(self) -> None:
        prog = self.model.program
        for cut in (self.model.old_cut, self.model.later_cut):
            self.assertTrue(prog.intercepts_all(cut, prog.entry_uid, prog.exit_uid))

    def test_cut_before_loop_refused(self) -> None:
        prog = self.model.program
        before_loop = prog.find("mov", "R13", "X0")
        self.assertFalse(prog.intercepts_all(before_loop, prog.entry_uid, prog.exit_uid))
        with self.assertRaises(SelectionRefused):
            select_cut(prog, self.model.invariant, candidates=[before_loop])

    def test_cut_after_exit_refused(self) -> None:
        prog = self.model.program
        with self.assertRaises(SelectionRefused):
            select_cut(prog, self.model.invariant, candidates=[prog.end_uid])

    def test_negative_control_refused(self) -> None:
        program, invariant, candidates = demo.negative_control()
        for cut in candidates:
            self.assertFalse(program.intercepts_all(cut, program.entry_uid, program.exit_uid))
        with self.assertRaises(SelectionRefused):
            select_cut(program, invariant, candidates=candidates)


class DeterminismTests(unittest.TestCase):
    def test_deterministic_tie_break(self) -> None:
        model = demo.class_a_program()
        first = select_cut(model.program, model.invariant)
        second = select_cut(model.program, model.invariant)
        self.assertEqual(first.selected.cut, second.selected.cut)

        # Several cuts (later body, exit, halt) have a zero residual; the
        # selected one must be the lowest uid among them.
        zero_cuts = []
        for cut in model.program.points():
            if not model.program.intercepts_all(
                cut, model.program.entry_uid, model.program.exit_uid
            ):
                continue
            res = residual(model.program, cut, model.invariant)
            if res.monomials == 0 and not res.contributions_equal:
                zero_cuts.append(cut)
        self.assertGreater(len(zero_cuts), 1, "tie-break needs a real tie")
        self.assertEqual(first.selected.cut, min(zero_cuts))


class UnknownInstructionTests(unittest.TestCase):
    def _program(self) -> placement.Program:
        return placement.Program(
            [
                (
                    "e",
                    [
                        I("mov", "R13", "L13"),
                        I("frobnicate", "R13"),
                        I("halt"),
                    ],
                )
            ],
            entry_block="e",
            seeds={"R13": "L13", "R14": "L14", "R15": "L15"},
        )

    def test_unknown_instruction_refused(self) -> None:
        program = self._program()
        after_unknown = program.find("halt")
        with self.assertRaises(UnknownInstruction):
            residual(program, after_unknown, Invariant("x", "R13", "R14", "R15"))

    def test_unknown_instruction_refused_by_selector(self) -> None:
        program = self._program()
        after_unknown = program.find("halt")
        with self.assertRaises(UnknownInstruction):
            select_cut(
                program,
                Invariant("x", "R13", "R14", "R15"),
                candidates=[after_unknown],
            )


class InterpreterTests(unittest.TestCase):
    def test_affine_algebra(self) -> None:
        a = Affine.symbol("a")
        b = Affine.symbol("b")
        self.assertEqual((a + b) - b, a)
        self.assertTrue((a - a).is_zero())
        self.assertEqual((a + a).terms, (("a", 2),))
        self.assertEqual(Affine.symbol("a", 0), Affine.constant(0))
        self.assertEqual(a.scale(3).terms, (("a", 3),))
        self.assertEqual((a + Affine.constant(2)).num_monomials(), 2)

    def test_mov_add_adc_sub_sbb_mul(self) -> None:
        program = placement.Program(
            [
                (
                    "e",
                    [
                        I("mov", "R1", "A"),
                        I("add", "R1", "B"),
                        I("adc", "R2", "C"),
                        I("sub", "R3", "D"),
                        I("sbb", "R4", "E"),
                        I("mul", "R5", "R6", "X", "Y"),
                        I("halt"),
                    ],
                )
            ],
            entry_block="e",
            seeds={"A": "A", "B": "B", "C": "C", "D": "D", "E": "E"},
        )
        regs, _carry = symbolic_state(program, program.find("halt"))
        self.assertEqual(regs["R1"], Affine.symbol("A") + Affine.symbol("B"))
        self.assertEqual(regs["R2"], Affine.symbol("C") + Affine.symbol("cf_1"))
        self.assertEqual(regs["R3"], -Affine.symbol("D"))
        self.assertEqual(
            regs["R4"], -Affine.symbol("E") - Affine.symbol("cf_3")
        )
        self.assertEqual(regs["R5"], Affine.symbol("mulLo_5"))
        self.assertEqual(regs["R6"], Affine.symbol("mulHi_5"))


class ObligationTests(unittest.TestCase):
    def test_four_obligations(self) -> None:
        model = demo.class_a_program()
        result = select_cut(model.program, model.invariant)
        obligations = check_obligations(
            model.program, model.invariant, result.selected.cut
        )
        names = [o.name for o in obligations]
        self.assertEqual(
            names, ["initialisation", "preservation", "exit", "termination"]
        )
        by_name = {o.name: o for o in obligations}
        self.assertEqual(by_name["initialisation"].status, "holds")
        self.assertEqual(by_name["preservation"].status, "holds")
        self.assertEqual(by_name["exit"].status, "holds")
        self.assertEqual(by_name["termination"].status, "structural")


if __name__ == "__main__":
    unittest.main()
