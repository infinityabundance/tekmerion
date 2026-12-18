#!/usr/bin/env python3
"""Deterministic synthetic fixtures for the product-lattice recogniser (T11.116.21).

Generates small private development-corpus assembly fixtures under
``research/dev-corpus/product-lattice/`` (ARM64 and x86_64 Intel syntax).  They
are deterministic: ``--check`` verifies the committed bytes.

The positive fixtures compute complete product/square lattices with distinct
schedules and register allocations; the negative/ fixtures are structurally
invalid or semantically wrong shapes used to exercise typed refusal.

Usage:
    python3 tools/product_lattice_fixtures.py
    python3 tools/product_lattice_fixtures.py --check
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path
from typing import Dict, Iterable, List, Optional, Sequence, Set, Tuple

ROOT_DEFAULT = Path(__file__).resolve().parent.parent
DEFAULT_OUT = Path("research/dev-corpus/product-lattice")


def _arm_header(symbol: str, comments: Sequence[str]) -> List[str]:
    lines = [f"// {c}" for c in comments]
    lines += [
        "",
        ".text",
        ".balign 4",
        f".globl {symbol}",
        f".type {symbol}, %function",
        f"{symbol}:",
    ]
    return lines


def _arm_footer(symbol: str) -> List[str]:
    return [
        "ret",
        f".size {symbol}, .-{symbol}",
        "",
        '.section .note.GNU-stack,"",%progbits',
        "",
    ]


def _xref(ptr: str, off: int) -> str:
    return f"[{ptr}]" if off == 0 else f"[{ptr}, #0x{off:x}]"


def _x86_mem(ptr: str, off: int) -> str:
    return f"[{ptr}]" if off == 0 else f"[{ptr}+{off}]"


def _arm_store_all(out_ptr: str, regs: Sequence[str]) -> List[str]:
    lines: List[str] = []
    i = 0
    while i + 1 < len(regs):
        lines.append(f"stp {regs[i]}, {regs[i + 1]}, {_xref(out_ptr, 8 * i)}")
        i += 2
    if i < len(regs):
        lines.append(f"str {regs[i]}, {_xref(out_ptr, 8 * i)}")
    return lines


def arm_schoolbook(
    symbol: str,
    n: int,
    alloc: str = "A",
    swap_roles: bool = False,
    omit: Optional[Set[Tuple[int, int]]] = None,
    duplicate: Optional[Set[Tuple[int, int]]] = None,
    omit_umulh: Optional[Set[Tuple[int, int]]] = None,
) -> str:
    """Row-major schoolbook product; ``alloc`` selects a register map.

    Pairs are (outer_row, inner_col).  With swap_roles the outer row iterates
    over input A instead of input B (transposed schedule).
    """
    omit = omit or set()
    duplicate = duplicate or set()
    omit_umulh = omit_umulh or set()
    if alloc == "A":
        out_ptr, a_ptr, b_ptr = "x0", "x1", "x2"
        t_regs = [f"x{10 + i}" for i in range(2 * n)]
        a_reg, b_reg, lo, hi, carry = "x4", "x5", "x6", "x7", "x8"
    else:
        out_ptr, a_ptr, b_ptr = "x1", "x2", "x0"
        t_regs = [f"x{16 + i}" for i in range(2 * n)]
        a_reg, b_reg, lo, hi, carry = "x3", "x4", "x5", "x6", "x8"

    lines = _arm_header(
        symbol,
        [
            f"Private synthetic schoolbook product (n={n}, alloc={alloc}, swap={swap_roles}).",
            "z[0..2n-1] = a*b (full 2n-limb product) or structural negative variant.",
        ],
    )
    for r in t_regs:
        lines.append(f"mov {r}, xzr")
    for outer in range(n):
        if not swap_roles:
            lines.append(f"ldr {b_reg}, {_xref(b_ptr, 8 * outer)}")
        else:
            lines.append(f"ldr {a_reg}, {_xref(a_ptr, 8 * outer)}")
        lines.append(f"mov {carry}, xzr")
        for inner in range(n):
            if (outer, inner) in omit:
                continue
            if not swap_roles:
                lines.append(f"ldr {a_reg}, {_xref(a_ptr, 8 * inner)}")
            else:
                lines.append(f"ldr {b_reg}, {_xref(b_ptr, 8 * inner)}")
            lines.append(f"mul {lo}, {a_reg}, {b_reg}")
            if (outer, inner) not in omit_umulh:
                lines.append(f"umulh {hi}, {a_reg}, {b_reg}")
            if (outer, inner) in duplicate:
                lines.append(f"mul {lo}, {a_reg}, {b_reg}")
                if (outer, inner) not in omit_umulh:
                    lines.append(f"umulh {hi}, {a_reg}, {b_reg}")
            lines.append(f"adds {lo}, {lo}, {carry}")
            lines.append(f"adcs {hi}, {hi}, xzr")
            lines.append(f"adds {lo}, {lo}, {t_regs[outer + inner]}")
            lines.append(f"adcs {hi}, {hi}, xzr")
            lines.append(f"mov {t_regs[outer + inner]}, {lo}")
            lines.append(f"mov {carry}, {hi}")
        lines.append(f"mov {t_regs[outer + n]}, {carry}")
    lines += _arm_store_all(out_ptr, t_regs)
    lines += _arm_footer(symbol)
    return "\n".join(lines)


def arm_comba(symbol: str, n: int) -> str:
    out_ptr, a_ptr, b_ptr = "x0", "x1", "x2"
    carry_lo, carry_hi = "x10", "x11"
    acc0, acc1, acc2 = "x12", "x13", "x14"
    a_reg, b_reg, lo, hi = "x4", "x5", "x6", "x7"
    lines = _arm_header(
        symbol,
        [
            f"Private synthetic Comba diagonal-major product (n={n}).",
            "z[0..2n-1] = a*b; diagonal terms accumulated before carry export.",
        ],
    )
    lines.append(f"mov {carry_lo}, xzr")
    lines.append(f"mov {carry_hi}, xzr")
    for k in range(2 * n - 1):
        lines.append(f"mov {acc0}, {carry_lo}")
        lines.append(f"mov {acc1}, {carry_hi}")
        lines.append(f"mov {acc2}, xzr")
        lo_i = max(0, k - n + 1)
        hi_i = min(n - 1, k)
        for i in range(lo_i, hi_i + 1):
            j = k - i
            lines.append(f"ldr {a_reg}, {_xref(a_ptr, 8 * i)}")
            lines.append(f"ldr {b_reg}, {_xref(b_ptr, 8 * j)}")
            lines.append(f"mul {lo}, {a_reg}, {b_reg}")
            lines.append(f"umulh {hi}, {a_reg}, {b_reg}")
            lines.append(f"adds {acc0}, {acc0}, {lo}")
            lines.append(f"adcs {acc1}, {acc1}, {hi}")
            lines.append(f"adc {acc2}, {acc2}, xzr")
        lines.append(f"str {acc0}, {_xref(out_ptr, 8 * k)}")
        lines.append(f"mov {carry_lo}, {acc1}")
        lines.append(f"mov {carry_hi}, {acc2}")
    lines.append(f"str {carry_lo}, {_xref(out_ptr, 8 * (2 * n - 1))}")
    lines += _arm_footer(symbol)
    return "\n".join(lines)


def arm_independent_carry(symbol: str, n: int = 3) -> str:
    if n != 3:
        raise SystemExit("independent-carry fixture generator is fixed at n=3")
    out_ptr, a_ptr, b_ptr = "x0", "x1", "x2"
    a_reg, b_reg, lo, hi, carry = "x3", "x4", "x5", "x6", "x7"
    rows = [[f"x{9 + r * (n + 1) + j}" for j in range(n + 1)] for r in range(n)]
    t_regs = [f"x{21 + k}" for k in range(2 * n)]
    lines = _arm_header(
        symbol,
        [
            f"Private synthetic independent-carry product (n={n}).",
            "Each row computes a disjoint partial accumulator; rows are merged",
            "into the output only after the last product.",
        ],
    )
    for r in range(n):
        for reg in rows[r]:
            lines.append(f"mov {reg}, xzr")
    for r in range(n):
        lines.append(f"ldr {b_reg}, {_xref(b_ptr, 8 * r)}")
        lines.append(f"mov {carry}, xzr")
        for j in range(n):
            lines.append(f"ldr {a_reg}, {_xref(a_ptr, 8 * j)}")
            lines.append(f"mul {lo}, {a_reg}, {b_reg}")
            lines.append(f"umulh {hi}, {a_reg}, {b_reg}")
            lines.append(f"adds {lo}, {lo}, {carry}")
            lines.append(f"adcs {hi}, {hi}, xzr")
            lines.append(f"adds {lo}, {lo}, {rows[r][j]}")
            lines.append(f"adcs {hi}, {hi}, xzr")
            lines.append(f"mov {rows[r][j]}, {lo}")
            lines.append(f"mov {carry}, {hi}")
        lines.append(f"mov {rows[r][n]}, {carry}")
    for reg in t_regs:
        lines.append(f"mov {reg}, xzr")
    for r in range(n):
        lines.append(f"adds {t_regs[r]}, {t_regs[r]}, {rows[r][0]}")
        for pos in range(r + 1, 2 * n):
            off = pos - r
            src = rows[r][off] if off <= n else "xzr"
            lines.append(f"adcs {t_regs[pos]}, {t_regs[pos]}, {src}")
    lines += _arm_store_all(out_ptr, t_regs)
    lines += _arm_footer(symbol)
    return "\n".join(lines)


INTERLEAVED_ORDER_N3 = [
    (0, 0), (2, 2), (0, 1), (2, 1), (1, 0),
    (1, 2), (0, 2), (2, 0), (1, 1),
]


def _arm_add_word_at(
    lines: List[str],
    lo: str,
    hi: str,
    t_regs: Sequence[str],
    k: int,
    n: int,
) -> None:
    lines.append(f"adds {t_regs[k]}, {t_regs[k]}, {lo}")
    lines.append(f"adcs {t_regs[k + 1]}, {t_regs[k + 1]}, {hi}")
    for pos in range(k + 2, 2 * n):
        lines.append(f"adcs {t_regs[pos]}, {t_regs[pos]}, xzr")


def arm_interleaved(symbol: str, n: int = 3) -> str:
    if n != 3:
        raise SystemExit("interleaved fixture generator is fixed at n=3")
    out_ptr, a_ptr, b_ptr = "x0", "x1", "x2"
    t_regs = [f"x{10 + i}" for i in range(2 * n)]
    a_reg, b_reg, lo, hi = "x4", "x5", "x6", "x7"
    lines = _arm_header(
        symbol,
        [
            f"Private synthetic interleaved product (n={n}).",
            "Products are issued in a non-row/non-diagonal order and each term",
            "is immediately folded into the shared accumulator with carry export.",
        ],
    )
    for r in t_regs:
        lines.append(f"mov {r}, xzr")
    for i, j in INTERLEAVED_ORDER_N3:
        lines.append(f"ldr {a_reg}, {_xref(a_ptr, 8 * i)}")
        lines.append(f"ldr {b_reg}, {_xref(b_ptr, 8 * j)}")
        lines.append(f"mul {lo}, {a_reg}, {b_reg}")
        lines.append(f"umulh {hi}, {a_reg}, {b_reg}")
        _arm_add_word_at(lines, lo, hi, t_regs, i + j, n)
    lines += _arm_store_all(out_ptr, t_regs)
    lines += _arm_footer(symbol)
    return "\n".join(lines)


def arm_square(
    symbol: str,
    n: int = 3,
    double_cross: bool = True,
    ordered: bool = False,
    omit: Optional[Set[Tuple[int, int]]] = None,
) -> str:
    if n != 3:
        raise SystemExit("square fixture generator is fixed at n=3")
    omit = omit or set()
    out_ptr, x_ptr = "x0", "x1"
    t_regs = [f"x{10 + i}" for i in range(2 * n)]
    a_reg, b_reg, lo, hi = "x4", "x5", "x6", "x7"
    lines = _arm_header(
        symbol,
        [
            f"Private synthetic square product (n={n}, doubled={double_cross}, ordered={ordered}).",
            "Diagonal terms appear once and cross terms are doubled.",
        ],
    )
    for r in t_regs:
        lines.append(f"mov {r}, xzr")
    if ordered:
        terms = [(i, j) for i in range(n) for j in range(n)]
    else:
        terms = [(i, j) for i in range(n) for j in range(i, n)]
    for i, j in terms:
        if (i, j) in omit:
            continue
        lines.append(f"ldr {a_reg}, {_xref(x_ptr, 8 * i)}")
        lines.append(f"ldr {b_reg}, {_xref(x_ptr, 8 * j)}")
        lines.append(f"mul {lo}, {a_reg}, {b_reg}")
        lines.append(f"umulh {hi}, {a_reg}, {b_reg}")
        if ordered:
            reps = 1
        elif i == j:
            reps = 1
        else:
            reps = 2 if double_cross else 1
        for _ in range(reps):
            _arm_add_word_at(lines, lo, hi, t_regs, i + j, n)
    lines += _arm_store_all(out_ptr, t_regs)
    lines += _arm_footer(symbol)
    return "\n".join(lines)


def x86_schoolbook(symbol: str, n: int = 3) -> str:
    out_ptr, a_ptr, b_ptr = "rdi", "rsi", "rcx"
    t_regs = [f"r{10 + i}" for i in range(2 * n)]
    lines = [
        f"// Private synthetic x86_64 schoolbook product (n={n}).",
        "// z[0..2n-1] = a*b (full 2n-limb product), System V pointers.",
        "",
        ".intel_syntax noprefix",
        ".text",
        ".balign 16",
        f".globl {symbol}",
        f".type {symbol}, @function",
        f"{symbol}:",
        "endbr64",
    ]
    for r in t_regs:
        lines.append(f"mov {r}, 0")
    for outer in range(n):
        lines.append(f"mov r8, {_x86_mem(b_ptr, 8 * outer)}")
        lines.append("mov r9, 0")
        for inner in range(n):
            k = outer + inner
            lines.append(f"mov rax, {_x86_mem(a_ptr, 8 * inner)}")
            lines.append("mul r8")
            lines.append("add rax, r9")
            lines.append("adc rdx, 0")
            lines.append(f"add rax, {t_regs[k]}")
            lines.append("adc rdx, 0")
            lines.append(f"mov {t_regs[k]}, rax")
            lines.append("mov r9, rdx")
        lines.append(f"mov {t_regs[outer + n]}, r9")
    for idx, reg in enumerate(t_regs):
        lines.append(f"mov {_x86_mem(out_ptr, 8 * idx)}, {reg}")
    lines += [
        "ret",
        f".size {symbol}, .-{symbol}",
        "",
        '.section .note.GNU-stack,"",@progbits',
        "",
    ]
    return "\n".join(lines)


def _simple_diagonal_only() -> str:
    symbol = "product_neg_diagonal_only"
    out_ptr, a_ptr, b_ptr = "x0", "x1", "x2"
    t_regs = [f"x{10 + i}" for i in range(6)]
    lines = _arm_header(
        symbol,
        [
            "Negative fixture: only diagonal products a_i*b_i (non-rectangular).",
        ],
    )
    for r in t_regs:
        lines.append(f"mov {r}, xzr")
    for i in range(3):
        lines.append(f"ldr x4, {_xref(a_ptr, 8 * i)}")
        lines.append(f"ldr x5, {_xref(b_ptr, 8 * i)}")
        lines.append("mul x6, x4, x5")
        lines.append("umulh x7, x4, x5")
        _arm_add_word_at(lines, "x6", "x7", t_regs, 2 * i, 3)
    lines += _arm_store_all(out_ptr, t_regs)
    lines += _arm_footer(symbol)
    return "\n".join(lines)


def _simple_mixed_families() -> str:
    symbol = "product_neg_mixed_families"
    lines = _arm_header(
        symbol,
        ["Negative fixture: products mix three input limb families."],
    )
    for i in range(2):
        lines.append(f"ldr x4, {_xref('x1', 8 * i)}")
        lines.append(f"ldr x5, {_xref('x2', 8 * i)}")
        lines.append(f"ldr x6, {_xref('x3', 8 * i)}")
        lines.append(f"mul x7, x4, x5")
        lines.append(f"umulh x8, x4, x5")
    lines += [
        "ldr x4, [x1]",
        "ldr x6, [x3]",
        "mul x7, x4, x6",
        "umulh x8, x4, x6",
        "ret",
        f".size {symbol}, .-{symbol}",
    ]
    return "\n".join(lines) + "\n"


def _simple_noncontiguous() -> str:
    symbol = "product_neg_noncontiguous"
    out_ptr, a_ptr, b_ptr = "x0", "x1", "x2"
    lines = _arm_header(
        symbol,
        ["Negative fixture: input family loads skip limb 0 (indices 1,2)."],
    )
    for i, off in enumerate((8, 16)):
        lines.append(f"ldr x{4 + i}, {_xref(a_ptr, off)}")
        lines.append(f"ldr x{6 + i}, {_xref(b_ptr, off)}")
    lines += [
        "mul x9, x4, x6",
        "umulh x10, x4, x6",
        "mul x11, x5, x7",
        "umulh x12, x5, x7",
        f"stp x9, x10, {_xref(out_ptr, 0)}",
        f"stp x11, x12, {_xref(out_ptr, 16)}",
        "ret",
        f".size {symbol}, .-{symbol}",
    ]
    return "\n".join(lines) + "\n"


def _simple_adversarial_comment() -> str:
    symbol = "product_neg_comment_claims_product"
    lines = _arm_header(
        symbol,
        [
            "Negative/adversarial fixture: comment claims a full schoolbook",
            "product of a and b, but only one product pair is computed.",
        ],
    )
    for i in range(3):
        lines.append(f"ldr x{4 + i}, {_xref('x1', 8 * i)}")
        lines.append(f"ldr x{7 + i}, {_xref('x2', 8 * i)}")
    lines += [
        "mul x11, x4, x7",
        "umulh x12, x4, x7",
        f"stp x11, x12, {_xref('x0', 0)}",
        "ret",
        f".size {symbol}, .-{symbol}",
    ]
    return "\n".join(lines) + "\n"


def build_fixtures() -> Dict[str, str]:
    fixtures: Dict[str, str] = {}
    # Positive synthetic cross-schedule / cross-allocation / cross-arch.
    fixtures["schoolbook_arm_n3.S"] = arm_schoolbook("product_schoolbook_arm_n3", 3, "A")
    fixtures["schoolbook_arm_n3_altreg.S"] = arm_schoolbook(
        "product_schoolbook_arm_n3_altreg", 3, "B", swap_roles=True
    )
    fixtures["schoolbook_arm_n4.S"] = arm_schoolbook("product_schoolbook_arm_n4", 4, "A")
    fixtures["comba_arm_n3.S"] = arm_comba("product_comba_arm_n3", 3)
    fixtures["independent_carry_arm_n3.S"] = arm_independent_carry(
        "product_independent_carry_arm_n3", 3
    )
    fixtures["interleaved_arm_n3.S"] = arm_interleaved("product_interleaved_arm_n3", 3)
    fixtures["schoolbook_x86_n3.S"] = x86_schoolbook("product_schoolbook_x86_n3", 3)
    fixtures["square_arm_n3.S"] = arm_square("product_square_arm_n3", 3)
    fixtures["square_ordered_arm_n3.S"] = arm_square(
        "product_square_ordered_arm_n3", 3, ordered=True
    )
    # Negative / adversarial fixtures (committed as dev-corpus fixtures).
    neg = "negative/"
    fixtures[neg + "malformed_missing_operand.S"] = "\n".join(
        _arm_header("product_neg_malformed", ["Negative: mul with missing operand."])
        + ["ldr x4, [x1]", "ldr x5, [x2]", "mul x6, x4", "ret"]
    ) + "\n"
    fixtures[neg + "unsupported_mnemonic.S"] = "\n".join(
        _arm_header("product_neg_unsupported", ["Negative: unsupported mnemonic."])
        + ["ldr x4, [x1]", "frobnicate x4, x5", "ret"]
    ) + "\n"
    fixtures[neg + "unaligned_load.S"] = "\n".join(
        _arm_header("product_neg_unaligned", ["Negative: unaligned limb load."])
        + ["ldr x4, [x1, #0x4]", "ret"]
    ) + "\n"
    fixtures[neg + "no_lattice_product.S"] = "\n".join(
        _arm_header(
            "product_neg_constant_mult",
            ["Negative: constant multiplier, no limb-limb product."],
        )
        + [
            "ldr x4, [x1]",
            "ldr x5, [x1, #0x8]",
            "ldr x6, [x1, #0x10]",
            "mov x7, #0x3",
            "mul x8, x4, x7",
            "umulh x9, x4, x7",
            "mul x8, x5, x7",
            "umulh x9, x5, x7",
            "mul x8, x6, x7",
            "umulh x9, x6, x7",
            "ret",
        ]
    ) + "\n"
    fixtures[neg + "incomplete_missing_term.S"] = arm_schoolbook(
        "product_neg_incomplete_missing_term", 3, "A", omit={(2, 2)}
    )
    fixtures[neg + "duplicate_term.S"] = arm_schoolbook(
        "product_neg_duplicate_term", 3, "A", duplicate={(2, 2)}
    )
    fixtures[neg + "missing_high_half.S"] = arm_schoolbook(
        "product_neg_missing_high_half", 3, "A", omit_umulh={(1, 1)}
    )
    fixtures[neg + "diagonal_only.S"] = _simple_diagonal_only()
    fixtures[neg + "mixed_families.S"] = _simple_mixed_families()
    fixtures[neg + "noncontiguous_family.S"] = _simple_noncontiguous()
    fixtures[neg + "square_missing_double.S"] = arm_square(
        "product_neg_square_missing_double", 3, double_cross=False
    )
    fixtures[neg + "position_conflict.S"] = "\n".join(
        _arm_header(
            "product_neg_position_conflict",
            ["Negative: hi product word accumulated at the lo position."],
        )
        + [
            "ldr x4, [x1]",
            "ldr x5, [x2]",
            "mul x6, x4, x5",
            "umulh x7, x4, x5",
            "mov x10, xzr",
            "adds x10, x10, x6",
            "adds x10, x10, x7",
            f"str x10, {_xref('x0', 0)}",
            "ret",
        ]
    ) + "\n"
    fixtures[neg + "square_missing_cross.S"] = arm_square(
        "product_neg_square_missing_cross", 3, omit={(1, 2)}
    )
    fixtures[neg + "adversarial_comment.S"] = _simple_adversarial_comment()
    return fixtures


def main(argv: Sequence[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--root", default=str(ROOT_DEFAULT))
    ap.add_argument("--out-dir", default=DEFAULT_OUT.as_posix())
    ap.add_argument("--check", action="store_true")
    args = ap.parse_args(argv[1:])
    root = Path(args.root).resolve()
    out_dir = root / args.out_dir
    fixtures = build_fixtures()
    stale = []
    for rel, content in sorted(fixtures.items()):
        target = out_dir / rel
        data = content.encode("utf-8")
        if args.check:
            if not target.is_file() or target.read_bytes() != data:
                stale.append(rel)
        else:
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
    if args.check:
        if stale:
            print(
                "product_lattice_fixtures: STALE: " + ", ".join(stale),
                file=sys.stderr,
            )
            return 1
        print(f"product_lattice_fixtures: OK ({len(fixtures)} fixtures)")
        return 0
    print(f"product_lattice_fixtures: wrote {len(fixtures)} fixtures under {args.out_dir}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
