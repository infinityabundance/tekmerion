#!/usr/bin/env python3
"""Class-A schedule residual: invariant *placement* demo (T11.90.6, P0).

Development-only.  Builds a small abstract model of the reordered ``madd``
inner/outer epilogue from the XCII.483/XCII.492 receipt, shows that the old
proof cut makes the two carried words equal, that the cut after the promotion
``mov r14,r15`` makes them distinct, and that :func:`placement.select_cut`
selects the later cut.  A negative control shows a selection refused because no
candidate cut intercepts every required path.

Standard library only.  No network, no cargo, no HOL, no kernel.

Run from the repository root:

    python3 dev/invariant_placement/demo.py
"""

from __future__ import annotations

import sys
from dataclasses import dataclass
from pathlib import Path
from typing import List, Tuple

sys.path.insert(0, str(Path(__file__).resolve().parent))

import placement  # noqa: E402
from placement import (  # noqa: E402
    I,
    Invariant,
    PlacementError,
    SelectionRefused,
    check_obligations,
    residual,
    select_cut,
)


@dataclass
class Model:
    program: placement.Program
    invariant: Invariant
    old_cut: int
    later_cut: int


def class_a_program() -> Model:
    """The class-A reordered madd epilogue (000 / 016 / 041 shape).

    Emitted order from XCII.483 §5.2::

        ... mov r13,r14; add rsi,8; cmp r10,rdi; mov r14,r15; jb <outer_head>

    The old proof cut is at the outer test (after ``cmp r10,rdi``, before the
    promotion ``mov r14,r15``).  The later cut is after the promotion, before
    the loop branch.
    """
    blocks = [
        (
            "start",
            [
                I("mov", "R13", "X0"),
                I("mov", "R14", "X1"),
                I("mov", "R15", "X2"),
                I("jmp", target="outer_head", text="jmp outer_head"),
            ],
        ),
        (
            "outer_head",
            [
                # one inner-limb multiply-accumulate step; product words opaque
                I("mul", "R12", "R11", "R8", "R9"),
                I("add", "R13", "R12"),
                I("adc", "R14", "R11"),
                I("adc", "R15", 0),
                I("mov", "R13", "R14"),
                I("add", "rsi", 8),
                I("cmp", "r10", "rdi"),
                # ---- old proof cut is here: before the promotion ----
                I("mov", "R14", "R15"),
                # ---- later cut is here: after the promotion, before the branch ----
                I("jb", target="outer_head", text="jb outer_head"),
            ],
        ),
        (
            "exit",
            [
                I("sub", "R10", "R14"),
                I("sbb", "R11", "R13"),
                I("halt"),
            ],
        ),
    ]

    program = placement.Program(
        blocks,
        entry_block="outer_head",
        seeds={
            # loop-carried accumulator words and the loop counter
            "R13": "L13",
            "R14": "L14",
            "R15": "L15",
            "rsi": "RSI0",
        },
    )
    invariant = Invariant(
        name="class-A carried window",
        low_word="R13",       # a13b
        high_word="R14",      # a14b
        expected_high="R15",  # promotion source
    )
    old_cut = program.find("mov", "R14", "R15")
    later_cut = program.find("jb")
    return Model(program, invariant, old_cut, later_cut)


def negative_control() -> Tuple[placement.Program, Invariant, List[int]]:
    """Two disjoint exit branches; no interior cut intercepts both.

    ``entry`` branches to ``left`` or ``right``; each branch jumps to ``done``.
    The candidate cuts are the interior nodes of the two branches, so neither
    lies on *every* entry-to-exit path.
    """
    blocks = [
        ("entry", [I("cmp", "r10", "rdi"), I("jb", target="left", text="jb left")]),
        ("right", [I("add", "R13", "R14"), I("jmp", target="done", text="jmp done")]),
        ("left", [I("sub", "R13", "R14"), I("jmp", target="done", text="jmp done")]),
        ("done", [I("halt")]),
    ]
    program = placement.Program(
        blocks,
        entry_block="entry",
        seeds={"R13": "L13", "R14": "L14", "R15": "L15"},
    )
    invariant = Invariant(
        name="negative control",
        low_word="R13",
        high_word="R14",
        expected_high="R15",
    )
    candidates = [
        program.find("add", "R13", "R14"),
        program.find("sub", "R13", "R14"),
    ]
    return program, invariant, candidates


def _print_residuals(model: Model) -> None:
    print("== class-A model ==")
    print(
        "entry: n%d %s"
        % (model.program.entry_uid, model.program.label(model.program.entry_uid))
    )
    print(
        "exit:  n%d %s"
        % (model.program.exit_uid, model.program.label(model.program.exit_uid))
    )
    print(
        "invariant: a13b=%s, a14b=%s, expected high word=%s "
        "(carried window = RADIX*(a14b) + a13b; the residual below is the "
        "inner RADIX factor)"
        % (
            model.invariant.low_word,
            model.invariant.high_word,
            model.invariant.expected_high,
        )
    )
    print()
    old = residual(model.program, model.old_cut, model.invariant)
    print("old proof cut (before the promotion mov r14,r15)")
    print("  " + old.describe())
    print()
    later = residual(model.program, model.later_cut, model.invariant)
    print("later cut (after the promotion mov r14,r15)")
    print("  " + later.describe())
    print()


def _print_selection(model: Model) -> placement.PlacementResult:
    print("== cut evaluation (select_cut) ==")
    result = select_cut(model.program, model.invariant)
    for uid, label, status in result.evaluated:
        marker = "->" if uid == result.selected.cut else "  "
        print("%s n%-2d %-52s %s" % (marker, uid, label, status))
    print()
    print(
        "selected cut: n%d %s"
        % (result.selected.cut, result.selected.label)
    )
    print(
        "reason: fewest residual monomials (%d) among %d admissible cuts; "
        "ties broken by program order"
        % (
            result.selected.monomials,
            sum(1 for _u, _l, s in result.evaluated if s.startswith("admissible")),
        )
    )
    print()
    return result


def _print_obligations(model: Model, result: placement.PlacementResult) -> None:
    print("== obligations ==")
    for obligation in check_obligations(model.program, model.invariant, result.selected.cut):
        print("%-14s %-11s %s" % (obligation.name, obligation.status, obligation.detail))
    print()


def _print_negative_control() -> None:
    print("== negative control: no cut intercepts all paths ==")
    program, invariant, candidates = negative_control()
    for uid in candidates:
        print("candidate n%d %s" % (uid, program.label(uid)))
    try:
        select_cut(program, invariant, candidates=candidates)
    except SelectionRefused as exc:
        print("selection refused: %s" % (exc,))
    except PlacementError as exc:  # pragma: no cover - defensive
        print("selection refused (%s): %s" % (type(exc).__name__, exc))
    print()


def main() -> int:
    model = class_a_program()
    _print_residuals(model)
    result = _print_selection(model)
    if result.selected.cut != model.later_cut:
        print(
            "UNEXPECTED: selected n%d, expected the later cut n%d"
            % (result.selected.cut, model.later_cut)
        )
        return 1
    _print_obligations(model, result)
    _print_negative_control()

    print("== boundary ==")
    print(
        "development prototype over a hand-built abstract model derived from the "
        "XCII.483/XCII.492 receipt. It does not construct a proof, does not run the "
        "kernel and does not change coverage."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
