#!/usr/bin/env python3
"""Deterministic instruction layout for the width-general montmul constructor.

Promoted from the XCII.632 scratch helper `.bench/xcii632/gen_layout.py` with
the import path made repository-relative.  The layout is derived only from
the committed instruction builder ``tools/dev_corpus_mont.py`` (no scratch
``.bench`` input, no human proof).

The 1-based instruction numbering matches the generated ARM assembly for the
synthetic constant family ``C = 2**32 + (2*n + 1)``.
"""

from __future__ import annotations

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
TOOLS = ROOT / "tools"
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

import dev_corpus_mont as d  # noqa: E402


def layout(n, m, C):
    """Return ``(ins, cells, row_start, last_top, rounds)`` for width ``n``."""
    ins = d.build_montmul_instructions(n, m, C)
    # 1-based instruction list; header constants: 6 + 2n, then T=0.
    idx = 6 + 2 * n + 1
    cells = {}
    row_start = {}
    for i in range(n):
        rs = idx
        row_start[i] = rs
        # ldr b (rs), mov x9 (rs+1)
        cs = rs + 2
        for j in range(n):
            cell_start = cs + 9 * j
            cells[(i, j)] = dict(
                start=cell_start,
                mul=cell_start + 1,
                umulh=cell_start + 2,
                A1=cell_start + 3,
                B1=cell_start + 4,
                A2=cell_start + 5,
                B2=cell_start + 6,
                movT=cell_start + 7,
                movc=cell_start + 8,
            )
        idx = rs + 2 + 9 * n + 1
    last_top = idx - 1
    red_prologue = last_top + 1
    rs = red_prologue + 1
    rounds = []
    for i in range(n):
        r = dict(
            round_start=rs,
            qmul=rs,
            lomul=rs + 1,
            himul=rs + 2,
            subs=rs + 3,
            sbcshi=rs + 4,
        )
        r["last_sbcs"] = rs + 3 + (2 * n - i - 1)
        r["adc5"] = r["last_sbcs"] + 1
        r["add0"] = r["last_sbcs"] + 2
        r["last_add"] = r["add0"] + (n - i - 1)
        r["top1"] = r["last_add"] + 1
        r["top2"] = r["last_add"] + 2
        r["top3"] = r["last_add"] + 3
        rounds.append(r)
        rs = r["top3"] + 1
    return ins, cells, row_start, last_top, rounds
