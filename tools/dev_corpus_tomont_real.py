#!/usr/bin/env python3
"""Private synthetic forward-Montgomery-conversion corpus with real reduction.

T11.115.2.  The previous private ``tomont`` corpus used ``p = 2^(64n) - 3`` so
the forward conversion collapsed to multiplication by 3.  This generator
builds target-class private routines whose machine arithmetic actually
multiplies by the multi-limb / shift residue of ``2^(64n)`` modulo the
modulus and reduces the product:

* ``p_tomont_real_p384`` (width 6): ``p = 2^384 - C`` with
  ``C = 2^128 + 2^96 - 2^32 + 1``.  ``2^384 MOD p = C`` (129 bits).  The
  routine computes ``T = C*a``, folds the high limbs by ``C*H`` and performs
  one conditional subtraction of ``p``.
* ``p_tomont_real_p521`` (width 9): ``p = 2^521 - 1``.  ``2^576 MOD p = 2^55``
  (56 bits).  The routine folds ``a`` modulo ``p``, multiplies the canonical
  value by ``2^55`` and folds/conditionally subtracts again.

The script is deterministic and uses only the Python standard library.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import random
import re
import subprocess
import sys
from pathlib import Path

MASK64 = (1 << 64) - 1
B = 1 << 64
HERE = Path(__file__).resolve().parent
OUT = HERE.parent / "research" / "dev-corpus" / "tomont-real"

# Target-like moduli.  C384 is the pseudo-Mersenne offset named by the task.
C384 = (1 << 128) + (1 << 96) - (1 << 32) + 1


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    return sha256_bytes(path.read_bytes())


def limbs_of(value: int, n: int) -> list[int]:
    return [(value >> (64 * i)) & MASK64 for i in range(n)]


def modulus_specs() -> list[dict]:
    p384 = (1 << 384) - C384
    p521 = (1 << 521) - 1
    return [
        {
            "class": "p384_like_multi_limb",
            "arch": "arm",
            "n": 6,
            "name": "p_tomont_real_p384",
            "modulus": p384,
            "R": 1 << 384,
            "residue": (1 << 384) % p384,
            "family": "tomont_real_p384_like",
            "C": C384,
            "C_limbs": limbs_of(C384, 3),
            "p_limbs": limbs_of(p384, 6),
            "symbol": "bignum_tomont_real_p384",
            "theorem": "P_TOMONT_REAL_P384_CORRECT",
            "exec_name": "P_TOMONT_REAL_P384_EXEC",
        },
        {
            "class": "p521_like_shift",
            "arch": "arm",
            "n": 9,
            "name": "p_tomont_real_p521",
            "modulus": p521,
            "R": 1 << 576,
            "residue": (1 << 576) % p521,
            "family": "tomont_real_p521_like",
            "C": None,
            "C_limbs": None,
            "p_limbs": limbs_of(p521, 9),
            "symbol": "bignum_tomont_real_p521",
            "theorem": "P_TOMONT_REAL_P521_CORRECT",
            "exec_name": "P_TOMONT_REAL_P521_EXEC",
        },
        {
            "class": "p384_like_multi_limb",
            "arch": "x86",
            "n": 6,
            "name": "p_tomont_real_p384",
            "modulus": p384,
            "R": 1 << 384,
            "residue": (1 << 384) % p384,
            "family": "tomont_real_p384_like",
            "C": C384,
            "C_limbs": limbs_of(C384, 3),
            "p_limbs": limbs_of(p384, 6),
            "symbol": "bignum_tomont_real_x86_p384",
            "theorem": "P_TOMONT_REAL_X86_P384_CORRECT",
            "exec_name": "P_TOMONT_REAL_X86_P384_EXEC",
        },
    ]


def histogram(items) -> dict:
    counts: dict[str, int] = {}
    for item in items:
        counts[item] = counts.get(item, 0) + 1
    return dict(sorted(counts.items()))


def mem(base: str, off: int) -> str:
    return f"[{base}]" if off == 0 else f"[{base}, #0x{off:x}]"


def load_constant(emit, reg: str, value: int) -> None:
    chunks = [(value >> (16 * k)) & 0xFFFF for k in range(4)]
    emit("movz", f"{reg}, #0x{chunks[0]:04x}, lsl #0", f"{reg} constant bits 0..15")
    for k in range(1, 4):
        emit("movk", f"{reg}, #0x{chunks[k]:04x}, lsl #{16 * k}", f"{reg} constant bits {16*k}..{16*k+15}")


# ---------------------------------------------------------------------------
# ARM p384-like routine: T=C*a, P=C*T_high, X=T_low+P, conditional subtract.
# ---------------------------------------------------------------------------


def arm_p384_instructions(spec: dict):
    ins = []

    def emit(mnemonic: str, operands: str, note: str = "") -> None:
        ins.append((mnemonic, operands, note))

    n = 6
    c_limbs = spec["C_limbs"]
    p_limbs = spec["p_limbs"]
    d = [f"x{2 + i}" for i in range(6)]          # x2..x7 input digits
    cregs = [f"x{8 + j}" for j in range(3)]      # x8..x10 C limbs
    T = [f"x{11 + i}" for i in range(9)]         # x11..x19 product/fold
    ph = [f"x{20 + j}" for j in range(3)]        # x20..x22 pending highs
    lo = "x23"
    cw = ["x24", "x25"]

    for i in range(n):
        emit("ldr", f"{d[i]}, {mem('x1', 8 * i)}", f"input limb {i}")
    for j, val in enumerate(c_limbs):
        load_constant(emit, cregs[j], val)

    def emit_product(digit_regs, len_digits, out_regs, prefix):
        """Emit schoolbook column accumulation.

        const_limbs are the p384 three-limb C constants.  A constant limb 1
        contributes the digit directly (no widening); other non-zero limbs
        use a mul/umulh pair, whose high part is held in ph[j] until the next
        column.  The carry word from a column with >= 2 terms is held in an
        alternating carry register and consumed as a term in the next column.
        """
        nd = len_digits
        nc = 3
        nonunit = [j for j in range(nc) if c_limbs[j] not in (0, 1)]
        prev_cw = None
        for k in range(len(out_regs)):
            old_terms = []
            if prev_cw is not None:
                old_terms.append((prev_cw, f"{prefix} carry from col{k-1}"))
            for j in nonunit:
                i_prev = (k - 1) - j
                if 0 <= i_prev < nd:
                    old_terms.append((ph[j], f"{prefix} high col{k-1} j{j}"))
            direct = []
            pairs = []
            for j in range(nc):
                i = k - j
                if 0 <= i < nd and c_limbs[j] != 0:
                    if c_limbs[j] == 1:
                        direct.append((digit_regs[i], f"{prefix} direct a{i}"))
                    else:
                        pairs.append((i, j))
            # Stream accumulator.  Old terms (including previous carry and
            # previous highs) are consumed before ph[j] is overwritten.
            acc_set = False
            t_count = 0
            cur_cw = None
            cw_init = False

            def add_term(reg, desc):
                nonlocal acc_set, t_count, cur_cw, cw_init
                if not acc_set:
                    emit("mov", f"{out_regs[k]}, {reg}", f"{prefix} col{k} start {desc}")
                    acc_set = True
                    t_count = 1
                    return
                if cur_cw is None:
                    cur_cw = cw[k % 2]
                    if cur_cw == prev_cw:
                        cur_cw = cw[(k + 1) % 2]
                if not cw_init:
                    emit("mov", f"{cur_cw}, xzr", f"{prefix} col{k} carry init")
                    cw_init = True
                emit("adds", f"{out_regs[k]}, {out_regs[k]}, {reg}", f"{prefix} col{k} add {desc}")
                emit("adc", f"{cur_cw}, {cur_cw}, xzr", f"{prefix} col{k} carry")
                t_count += 1

            for reg, desc in old_terms:
                add_term(reg, desc)
            for reg, desc in direct:
                add_term(reg, desc)
            for (i, j) in pairs:
                emit("mul", f"{lo}, {digit_regs[i]}, {cregs[j]}", f"{prefix} lo a{i}*c{j}")
                emit("umulh", f"{ph[j]}, {digit_regs[i]}, {cregs[j]}", f"{prefix} hi a{i}*c{j}")
                add_term(lo, f"{prefix} lo({i},{j})")
            if not acc_set:
                emit("mov", f"{out_regs[k]}, xzr", f"{prefix} col{k} zero")
                prev_cw = None
            else:
                prev_cw = cur_cw
        return prev_cw

    # ---- T = C * a: columns 0..7, carry word goes into T[8] ----
    final_cw = emit_product(d, 6, T[:8], "T")
    if final_cw is None:
        emit("mov", f"{T[8]}, xzr", "T top carry absent")
    else:
        emit("mov", f"{T[8]}, {final_cw}", "T limb 8 = carry word of column 7")

    # ---- P = C * H where H = T[6..8]; output fits five limbs P0..P4 ----
    # Reuse freed input registers x2..x6 as P0..P4.
    H = T[6:9]
    P = [f"x{2 + i}" for i in range(5)]
    p_carry = emit_product(H, 3, P, "P")
    # p_carry is the (mathematically zero) fifth carry word of C*H; keep a
    # named register alive for the proof's decoded rows, but it is not stored.

    # ---- X = T_low + P (6 limbs, P5 = 0); carry out is branch condition ----
    # Use x2..x7 as X limbs (overwrite P0..P4 in place, x7 = X5).
    X = [f"x{2 + i}" for i in range(6)]
    emit("adds", f"{X[0]}, {T[0]}, {P[0]}", "X limb 0 = T_low0 + P0")
    for i in range(1, 5):
        emit("adcs", f"{X[i]}, {T[i]}, {P[i]}", f"X limb {i} = T_low{i}+P{i}+carry")
    emit("adcs", f"{X[5]}, {T[5]}, xzr", "X limb 5 = T_low5 + carry")
    # Save the top carry condition (X >= 2^384) into x26 using a constant one.
    one = "x29"
    emit("movz", f"{one}, #0x0001, lsl #0", "constant one for flag save")
    emit("csel", "x26, x29, xzr, hs", "save carry-out of X = 1 if overflow")

    # ---- Load p limbs into x20..x25 (ph/lo/cw are dead now) ----
    pregs = ["x20", "x21", "x22", "x23", "x24", "x25"]
    for i, val in enumerate(p_limbs):
        load_constant(emit, pregs[i], val)

    # ---- D = X_low - p (6 limbs) ----
    D = [f"x{11 + i}" for i in range(6)]
    emit("subs", f"{D[0]}, {X[0]}, {pregs[0]}", "D0 = X0 - p0")
    for i in range(1, 6):
        emit("sbcs", f"{D[i]}, {X[i]}, {pregs[i]}", f"D{i} = X{i} - p{i} - borrow")

    # Select D (no borrow, carry set) or X (borrow, carry clear) into D regs.
    for i in range(6):
        emit("csel", f"{D[i]}, {D[i]}, {X[i]}, hs", f"Xsel{i} = no-borrow ? D{i} : X{i}")

    # ---- Z = X_low + C (6 limbs) ----
    Z = pregs  # reuse p registers x20..x25
    emit("adds", f"{Z[0]}, {X[0]}, {cregs[0]}", "Z0 = X0 + c0")
    emit("adcs", f"{Z[1]}, {X[1]}, {cregs[1]}", "Z1 = X1 + c1 + carry")
    emit("adcs", f"{Z[2]}, {X[2]}, {cregs[2]}", "Z2 = X2 + c2 + carry")
    for i in range(3, 6):
        emit("adcs", f"{Z[i]}, {X[i]}, xzr", f"Z{i} = X{i} + carry")

    # ---- Final select: if saved overflow flag != 0 then Z else Xsel ----
    emit("cmp", "x26, #0x0", "test saved overflow flag")
    W = X  # reuse x2..x7 for final output
    for i in range(6):
        emit("csel", f"{W[i]}, {Z[i]}, {D[i]}, ne", f"W{i} = overflow ? Z{i} : Xsel{i}")
    for i in range(6):
        emit("str", f"{W[i]}, {mem('x0', 8 * i)}", f"store result limb {i}")
    emit("ret", "")
    return ins


# ---------------------------------------------------------------------------
# ARM p521-like routine: fold a mod p, * 2^55 mod p, fold and select.
# ---------------------------------------------------------------------------


def arm_p521_instructions(spec: dict):
    """p521-like shift: direct 10-limb product a*2^55, fold at bit 521,
    one conditional subtract of p = 2^521-1.

    For any 9-limb a (a < 2^576), P = a*2^55 has 10 limbs.  Write
    P = L + H*2^521 with L < 2^521 and H < 2^110.  Since 2^521 = p + 1,
    P = L + H (mod p), and L + H < 2^521 + 2^110 < 2p, so one conditional
    subtraction yields the canonical residue.
    """
    ins = []

    def emit(mnemonic: str, operands: str, note: str = "") -> None:
        ins.append((mnemonic, operands, note))

    n = 9
    d = [f"x{2 + i}" for i in range(n)]
    p_limbs = spec["p_limbs"]
    c55 = 1 << 55
    c512 = 512

    for i in range(n):
        emit("ldr", f"{d[i]}, {mem('x1', 8 * i)}", f"input limb {i}")

    load_constant(emit, "x11", c55)
    load_constant(emit, "x12", c512)

    # P = a * 2^55 over 10 limbs, clean column-sum style.
    T = [f"x{18 + i}" for i in range(10)]
    lo = "x13"
    ph = "x14"
    cw = ["x15", "x16"]
    prev_cw = None
    for k in range(10):
        out = T[k]
        cur_cw = None
        cw_init = False
        acc_set = False

        def add_term(reg, desc):
            nonlocal acc_set, cur_cw, cw_init
            if not acc_set:
                emit("mov", f"{out}, {reg}", f"{desc} start")
                acc_set = True
                return
            if cur_cw is None:
                cur_cw = cw[k % 2]
                if cur_cw == prev_cw:
                    cur_cw = cw[(k + 1) % 2]
            if not cw_init:
                emit("mov", f"{cur_cw}, xzr", f"P col{k} carry init")
                cw_init = True
            emit("adds", f"{out}, {out}, {reg}", f"P col{k} add {desc}")
            emit("adc", f"{cur_cw}, {cur_cw}, xzr", f"P col{k} carry")

        if k > 0:
            if prev_cw is not None:
                add_term(prev_cw, f"P col{k} carry from col{k-1}")
            add_term(ph, f"P col{k} high col{k-1}")
        if k < n:
            emit("mul", f"{lo}, x{2 + k}, x11", f"P col{k} lo a{k}*c55")
            emit("umulh", f"{ph}, x{2 + k}, x11", f"P col{k} hi a{k}*c55")
            add_term(lo, f"P col{k} lo({k})")
        prev_cw = cur_cw
    # Final carry beyond limb 9 is mathematically zero; the machine's adc row
    # records it, and interval bounds pin it to zero.

    # Split at bit 521: T8 has low 9 bits plus (T8 >> 9) contributing to H.
    # hi_part = T8 >> 9 = umulh(T8, 2^55).
    emit("mul", "x13, x26, x11", "lo T8*c55")
    emit("umulh", "x14, x26, x11", "hi_part = T8 >> 9")
    emit("mul", "x15, x14, x12", "512*hi_part")
    emit("umulh", "x16, x14, x12", "high 512*hi_part (zero)")
    emit("subs", "x26, x26, x15", "L8 = T8 - 512*hi_part")

    # H = T9*2^55 + hi_part (two limbs H0=x15, H1=x16 after reuse).
    emit("mul", "x15, x27, x11", "lo T9*2^55")
    emit("umulh", "x16, x27, x11", "hi T9*2^55")
    emit("adds", "x15, x15, x14", "H0 = lo T9*2^55 + hi_part")
    emit("adc", "x16, x16, xzr", "H1 = hi T9*2^55 + carry")

    # S = L + H over the 9 low limbs T0..T8.
    emit("adds", f"{T[0]}, {T[0]}, x15", "S0 = L0 + H0")
    emit("adcs", f"{T[1]}, {T[1]}, x16", "S1 = L1 + H1 + carry")
    for i in range(2, 9):
        emit("adcs", f"{T[i]}, {T[i]}, xzr", f"S{i} = L{i} + carry")

    # D = S - p over 9 limbs; reuse x2..x10 for p limbs / D limbs.
    for i in range(9):
        load_constant(emit, f"x{2 + i}", p_limbs[i])
        if i == 0:
            emit("subs", f"x{2 + i}, {T[i]}, x{2 + i}", "D0 = S0 - p0")
        else:
            emit("sbcs", f"x{2 + i}, {T[i]}, x{2 + i}", f"D{i} = S{i} - p{i} - borrow")
    for i in range(9):
        emit("csel", f"{T[i]}, x{2 + i}, {T[i]}, hs",
             f"result{i} = no-borrow ? D{i} : S{i}")
    for i in range(9):
        emit("str", f"{T[i]}, {mem('x0', 8 * i)}", f"store result limb {i}")
    emit("ret", "")
    return ins


# ---------------------------------------------------------------------------
# x86_64 p384-like routine: T=C*a, P=C*H, X=T_low+P, fold, subtract.
# ---------------------------------------------------------------------------


def x86_p384_instructions(spec: dict):
    """x86_64 sibling of the p384-like fold routine.

    ABI (System V): rdi = z, rsi = a.  All six input limbs are loaded into
    registers before the first store, so the routine remains correct even if
    the input and output buffers overlap.  The output buffer z is used as
    scratch for T0..T5, then X0..X5, then the final result.
    """
    if spec["n"] != 6 or spec["C_limbs"] is None:
        raise SystemExit("x86 p384 generator requires n=6 with three C limbs")
    ins = [("endbr64", "", "CET landing pad (trimmed from the code constant)")]
    callee_saved = ["rbx", "rbp", "r12", "r13", "r14", "r15"]
    for r in callee_saved:
        ins.append(("push", r, "save callee-saved"))

    def emit(mnemonic: str, operands: str = "", note: str = "") -> None:
        ins.append((mnemonic, operands, note))

    def mov_imm(reg: str, value: int, note: str = "") -> None:
        emit("mov", f"{reg}, 0x{value:x}", note)

    c_limbs = spec["C_limbs"]
    p_limbs = spec["p_limbs"]

    # Load every input limb before any store.  a5 uses the input pointer as
    # its destination on the last load, freeing rsi for scratch afterwards.
    A = ["r12", "r13", "r14", "r15", "rcx"]
    for i in range(5):
        emit("mov", f"{A[i]}, [rsi+{8 * i}]", f"load input limb {i}")
    emit("mov", "rsi, [rsi+40]", "load input limb 5")
    A.append("rsi")

    # Register allocation for T = C * a:
    #   rbx = C0, rbp = C1, r8/r9 = pending highs c0/c1, rax:rdx = mul,
    #   r10 = column output, r11 = column carry, A[0..5] = input limbs.
    mov_imm("rbx", c_limbs[0], "C limb 0 constant")
    mov_imm("rbp", c_limbs[1], "C limb 1 constant")
    emit("mov", "r8, 0", "clear pending high c0")
    emit("mov", "r9, 0", "clear pending high c1")

    # ---- T = C * a: columns 0..7, carry from column 7 is T8 ----
    # Columns 6 and 7 reuse dead input registers A[0], A[1] for T6, T7;
    # T8 moves into A[2] (dead after column 5).
    for k in range(8):
        if k <= 5:
            out = "r10"
        elif k == 6:
            out = A[0]
        else:
            out = A[1]
        if k == 0:
            emit("mov", f"{out}, 0", "column 0 start")
        else:
            emit("mov", f"{out}, r11", f"column {k} carry-in")
        emit("mov", "r11, 0", f"column {k} carry accumulator reset")

        def add_term(reg: str, desc: str) -> None:
            emit("add", f"{out}, {reg}", desc)
            emit("adc", "r11, 0", f"column {k} carry accumulate")

        # Pending highs from products started in the previous column.
        for j, ph in ((0, "r8"), (1, "r9")):
            i_prev = (k - 1) - j
            if 0 <= i_prev <= 5:
                add_term(ph, f"high j{j} from column {k - 1}")
        # Direct C2 term (C2 == 1).
        i = k - 2
        if 0 <= i <= 5:
            add_term(A[i], f"direct a{i}*C2")
        # Widening products a_i * C_j for j = 0, 1.
        for j, (creg, ph) in ((0, ("rbx", "r8")), (1, ("rbp", "r9"))):
            i = k - j
            if 0 <= i <= 5:
                emit("mov", f"rax, {A[i]}", f"load a{i}")
                emit("mul", creg, f"a{i} * C{j}")
                emit("mov", f"{ph}, rdx", f"save high a{i}*C{j}")
                add_term("rax", f"lo a{i}*C{j}")
        if k <= 5:
            emit("mov", f"[rdi+{8 * k}], {out}", f"store T{k} to output scratch")
        if k == 7:
            emit("mov", f"{A[2]}, r11", "H2 = T8 carry from column 7")

    # ---- P = C * H and X = T_low + P, folding X limb by limb ----
    # H = [A[0], A[1], A[2]]; xhigh = rcx, tmp = r15, newh = rsi.
    emit("mov", "r8, 0", "clear pending high c0 for P")
    emit("mov", "r9, 0", "clear pending high c1 for P")
    emit("mov", "rcx, 0", "X carry initialise")
    H = [A[0], A[1], A[2]]
    for k in range(5):
        if k == 0:
            emit("mov", "r10, 0", "P column 0 start")
        else:
            emit("mov", "r10, r11", f"P column {k} carry-in")
        emit("mov", "r11, 0", f"P column {k} carry accumulator reset")

        def add_p(reg: str, desc: str) -> None:
            emit("add", f"r10, {reg}", desc)
            emit("adc", "r11, 0", f"P column {k} carry accumulate")

        for j, ph in ((0, "r8"), (1, "r9")):
            i_prev = (k - 1) - j
            if 0 <= i_prev <= 2:
                add_p(ph, f"P high j{j} from column {k - 1}")
        i = k - 2
        if 0 <= i <= 2:
            add_p(H[i], f"P direct H{i}*C2")
        for j, (creg, ph) in ((0, ("rbx", "r8")), (1, ("rbp", "r9"))):
            i = k - j
            if 0 <= i <= 2:
                emit("mov", f"rax, {H[i]}", f"load H{i}")
                emit("mul", creg, f"H{i} * C{j}")
                emit("mov", f"{ph}, rdx", f"save high H{i}*C{j}")
                add_p("rax", f"lo H{i}*C{j}")
        # X_k = T_k + P_k + previous X carry.
        emit("mov", f"r15, [rdi+{8 * k}]", f"load T{k}")
        emit("add", "r15, r10", f"T{k} + P{k}")
        emit("mov", "rsi, 0", "clear P-sum carry accumulator")
        emit("adc", "rsi, 0", f"capture T{k}+P{k} carry")
        emit("add", "r15, rcx", f"+ X carry into limb {k}")
        emit("adc", "rsi, 0", f"accumulate X limb {k} carry")
        emit("mov", f"[rdi+{8 * k}], r15", f"store X{k}")
        emit("mov", "rcx, rsi", f"update X carry after limb {k}")
    # X5 = T5 + carry; overflow beyond 2^384 is saved in r14 (H2 is dead).
    emit("mov", "r15, [rdi+40]", "load T5")
    emit("mov", "rsi, 0", "clear overflow capture")
    emit("add", "r15, rcx", "X5 = T5 + carry into limb 5")
    emit("adc", "rsi, 0", "capture overflow X >= 2^384")
    emit("mov", "[rdi+40], r15", "store X5")
    emit("mov", "r14, rsi", "save overflow flag ov")

    # ---- D = X - p (6 limbs) and borrow flag ----
    D = ["r12", "r13", "r15", "r10", "r11", "r8"]
    for i in range(6):
        emit("mov", f"{D[i]}, [rdi+{8 * i}]", f"load X{i}")
        mov_imm("r9", p_limbs[i], f"p limb {i}")
        if i == 0:
            emit("sub", f"{D[i]}, r9", "X0 - p0")
        else:
            emit("sbb", f"{D[i]}, r9", f"X{i} - p{i} - borrow")
    emit("mov", "rsi, 0", "clear borrow capture")
    emit("adc", "rsi, rsi", "borrow = 1 iff X < p")

    # ---- W = select(overflow, X+C, select(borrow, X, D)) ----
    emit("mov", "rbx, 0", "X+C carry initialise")
    for i in range(6):
        d = D[i]
        cval = c_limbs[i] if i < len(c_limbs) else 0
        emit("mov", f"rcx, [rdi+{8 * i}]", f"load X{i}")
        emit("mov", "rdx, rcx", f"Z{i} = X{i}")
        mov_imm("rbp", cval, f"C limb {i}")
        emit("add", "rdx, rbp", f"Z{i} + C{i}")
        emit("mov", "rax, 0", f"clear Z{i} carry accumulator")
        emit("adc", "rax, 0", f"capture Z{i} carry")
        emit("add", "rdx, rbx", f"+ X+C carry into limb {i}")
        emit("adc", "rax, 0", f"accumulate Z{i} carry")
        emit("test", "rsi, rsi", "borrow?")
        emit("cmovne", f"{d}, rcx", f"if X<p keep X{i}")
        emit("test", "r14, r14", "overflow?")
        emit("cmovne", f"{d}, rdx", f"if overflow use Z{i}")
        emit("mov", f"[rdi+{8 * i}], {d}", f"store result limb {i}")
        if i < 5:
            emit("mov", "rbx, rax", f"update X+C carry after limb {i}")

    for r in reversed(callee_saved):
        ins.append(("pop", r, "restore callee-saved"))
    ins.append(("ret", "", ""))
    return ins, callee_saved


# ---------------------------------------------------------------------------
# Assembly / query / simulator helpers (p384 first).
# ---------------------------------------------------------------------------


def render_arm(symbol: str, spec: dict, ins, task_note: str) -> str:
    n = spec["n"]
    lines = [
        "// Private synthesised forward-Montgomery-conversion development corpus.",
        f"// {task_note}: generated by tools/dev_corpus_tomont_real.py (do not edit).",
        "//",
        f"// z[0..{n-1}] := (2^{64 * n} * a) MOD {spec['name']}",
        f"// modulus = {spec['modulus']}",
        "// ABI: x0 = z, x1 = a.",
        "",
        ".text",
        ".balign 4",
        f".globl {symbol}",
        f".type {symbol}, %function",
        f"{symbol}:",
    ]
    for mnemonic, operands, note in ins:
        text = f"\t{mnemonic}"
        if operands:
            text += f"\t{operands}"
        if note:
            text += f"\t// {note}"
        lines.append(text)
    lines += [f".size {symbol}, .-{symbol}", "", '.section .note.GNU-stack,"",%progbits', ""]
    return "\n".join(lines)


def render_arm_query(spec: dict, executed: int) -> str:
    n = spec["n"]
    span = 4 * (executed + 1)
    exit_off = 4 * executed
    regs = "; ".join(f"X{i}" for i in range(1, 30))
    return (
        f"`!z x a pc.\n"
        f"        nonoverlapping (word pc,0x{span:x}) (z,8 * {n})\n"
        f"        ==> ensures arm\n"
        f"             (\\s. aligned_bytes_loaded s (word pc) {spec['symbol']}_mc /\\\n"
        f"                  read PC s = word pc /\\\n"
        f"                  C_ARGUMENTS [z; x] s /\\\n"
        f"                  bignum_from_memory (x,{n}) s = a)\n"
        f"             (\\s. read PC s = word (pc + 0x{exit_off:x}) /\\\n"
        f"                  bignum_from_memory (z,{n}) s =\n"
        f"                      (2 EXP {64 * n} * a) MOD {spec['name']})\n"
        f"             (MAYCHANGE [PC; {regs}] ,,\n"
        f"              MAYCHANGE [memory :> bytes(z,8 * {n})] ,,\n"
        f"              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`\n"
    )


def render_x86(symbol: str, spec: dict, ins, task_note: str) -> str:
    n = spec["n"]
    lines = [
        "// Private synthesised x86_64 forward-Montgomery-conversion development corpus.",
        f"// {task_note}: generated by tools/dev_corpus_tomont_real.py (do not edit).",
        "//",
        f"// z[0..{n-1}] := (2^{64 * n} * a) MOD {spec['name']}",
        f"// modulus = {spec['modulus']}",
        "// ABI (System V): rdi = z, rsi = a.",
        "",
        ".intel_syntax noprefix",
        ".text",
        ".balign 16",
        f".globl {symbol}",
        f".type {symbol}, @function",
        f"{symbol}:",
    ]
    for mnemonic, operands, note in ins:
        text = f"\t{mnemonic}"
        if operands:
            text += f"\t{operands}"
        if note:
            text += f"\t// {note}"
        lines.append(text)
    lines += [f".size {symbol}, .-{symbol}", "", '.section .note.GNU-stack,"",@progbits', ""]
    return "\n".join(lines)


def render_x86_query(spec: dict, symbol: str, entry: int, span: int, end: int) -> str:
    n = spec["n"]
    return (
        f"`!z x a pc.\n"
        f"        nonoverlapping (word pc,0x{span:x}) (z,8 * {n})\n"
        f"        ==> ensures x86\n"
        f"             (\\s. bytes_loaded s (word pc) (BUTLAST {symbol}_tmc) /\\\n"
        f"                  read RIP s = word (pc + 0x{entry:x}) /\\\n"
        f"                  C_ARGUMENTS [z; x] s /\\\n"
        f"                  bignum_from_memory (x,{n}) s = a)\n"
        f"             (\\s. read RIP s = word (pc + 0x{end:x}) /\\\n"
        f"                  bignum_from_memory (z,{n}) s =\n"
        f"                      (2 EXP {64 * n} * a) MOD {spec['name']})\n"
        f"             (MAYCHANGE [RIP; RAX; RBX; RCX; RDX; RSI; RDI; RBP; R8; R9; R10; R11;\n"
        f"                         R12; R13; R14; R15] ,,\n"
        f"              MAYCHANGE [memory :> bytes(z,8 * {n})] ,,\n"
        f"              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`\n"
    )


def disassemble_x86(obj: Path):
    out = subprocess.run(
        ["llvm-objdump", "-d", "--x86-asm-syntax=intel", str(obj)],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    decoded = []
    line_re = re.compile(r"^\s*([0-9a-f]+):\s+((?:[0-9a-f]{2}\s)+)\s*([a-z][a-z0-9.]*)\s*(.*)$")
    for line in out.splitlines():
        m = line_re.match(line)
        if not m:
            continue
        operands = m.group(4).strip()
        if "//" in operands:
            operands = operands.split("//", 1)[0].strip()
        decoded.append(
            {
                "address": int(m.group(1), 16),
                "bytes": len(m.group(2).split()),
                "mnemonic": m.group(3),
                "operands": operands,
            }
        )
    return decoded


def x86_layout(decoded):
    if not decoded or decoded[0]["mnemonic"] != "endbr64" or decoded[0]["bytes"] != 4:
        raise SystemExit("x86: object must start with 4-byte endbr64")
    index = 1
    while index < len(decoded) and decoded[index]["mnemonic"] == "push":
        index += 1
    first_core = index
    ret_index = None
    for i, step in enumerate(decoded):
        if step["mnemonic"] == "ret":
            ret_index = i
    if ret_index is None:
        raise SystemExit("x86: no ret")
    first_epi = ret_index
    j = ret_index - 1
    while j >= first_core and decoded[j]["mnemonic"] in ("pop", "leave", "nop"):
        first_epi = j
        j -= 1
    executed = first_epi - first_core
    if executed <= 0:
        raise SystemExit("x86: empty executed core")
    trim = decoded[0]["bytes"]
    untrimmed_end = decoded[first_epi]["address"]
    span = decoded[-1]["address"] + decoded[-1]["bytes"] - trim
    entry = decoded[first_core]["address"] - trim
    return {
        "entry": entry,
        "end": untrimmed_end - trim,
        "span": span,
        "executed": executed,
        "first_core": first_core,
        "first_epi": first_epi,
    }


def disassemble_arm(obj: Path):
    out = subprocess.run(["llvm-objdump", "-d", str(obj)], check=True, capture_output=True, text=True).stdout
    ins = []
    pat = re.compile(r"^\s*[0-9a-f]+:\s+[0-9a-f]+\s+([a-z][a-z0-9.]*)\s*(.*?)(?:\s*//.*)?$")
    for line in out.splitlines():
        m = pat.match(line)
        if m:
            operands = m.group(2).strip()
            if "#" in operands:
                # keep immediate spellings as clang prints them
                pass
            ins.append((m.group(1), operands))
    return ins


def parse_reg(tok: str) -> int | None:
    tok = tok.strip()
    m = re.fullmatch(r"x(\d+)", tok)
    if m:
        return int(m.group(1))
    if tok in ("xzr", "sp"):
        return None
    return None


def parse_imm(tok: str) -> int:
    tok = tok.strip()
    if tok.startswith("#"):
        tok = tok[1:]
    return int(tok, 0)


def split_operands(text: str):
    parts, depth, cur = [], 0, []
    for ch in text:
        if ch == "[":
            depth += 1
        elif ch == "]":
            depth -= 1
        if ch == "," and depth == 0:
            parts.append("".join(cur).strip())
            cur = []
        else:
            cur.append(ch)
    tail = "".join(cur).strip()
    if tail:
        parts.append(tail)
    return parts


def parse_mem_arm(tok: str):
    tok = tok.strip()
    assert tok.startswith("[") and tok.endswith("]"), tok
    pieces = [p.strip() for p in tok[1:-1].split(",")]
    base = pieces[0]
    off = int(pieces[1].lstrip("#"), 0) if len(pieces) > 1 else 0
    return base, off


def simulate_arm(instructions, n: int, a: int, in_ptr: int, out_ptr: int) -> int:
    mask = MASK64
    regs = {f"x{i}": 0 for i in range(31)}
    regs["x0"] = out_ptr
    regs["x1"] = in_ptr
    mem = {}
    for i in range(n):
        mem[in_ptr + 8 * i] = (a >> (64 * i)) & mask
    flags = {"C": 0, "Z": 0, "N": 0, "V": 0}

    def get(tok):
        tok = tok.strip()
        if tok in ("xzr", "wzr"):
            return 0
        if tok.startswith("x") and tok[1:].isdigit():
            return regs[tok]
        return parse_imm(tok)

    def setr(tok, value):
        tok = tok.strip()
        if tok in ("xzr", "wzr"):
            return
        if tok.startswith("x") and tok[1:].isdigit():
            regs[tok] = value & mask

    def cond_ok(cond):
        cond = cond.strip()
        if cond in ("hs", "cs"):
            return flags["C"] == 1
        if cond in ("lo", "cc"):
            return flags["C"] == 0
        if cond == "ne":
            return flags["Z"] == 0
        if cond == "eq":
            return flags["Z"] == 1
        if cond == "mi":
            return flags["N"] == 1
        if cond == "pl":
            return flags["N"] == 0
        raise SystemExit(f"simulator: unsupported cond {cond!r}")

    for mnemonic, operand_text in instructions:
        ops = split_operands(operand_text)
        if mnemonic in ("ret", "nop"):
            break
        if mnemonic in ("mov", "movz"):
            if mnemonic == "mov":
                if len(ops) == 2:
                    setr(ops[0], get(ops[1]))
                else:
                    raise SystemExit(f"mov operands {ops}")
            else:
                dst = ops[0]
                imm = parse_imm(ops[1])
                shift = 0
                if len(ops) > 2:
                    m = re.search(r"lsl\s+#(\d+)", ops[2])
                    if not m:
                        raise SystemExit(f"movz shift {ops}")
                    shift = int(m.group(1))
                setr(dst, imm << shift)
        elif mnemonic == "movk":
            dst = ops[0]
            imm = parse_imm(ops[1])
            shift = 0
            if len(ops) > 2:
                m = re.search(r"lsl\s+#(\d+)", ops[2])
                if not m:
                    raise SystemExit(f"movk shift {ops}")
                shift = int(m.group(1))
            cur = get(dst)
            cur &= ~(0xFFFF << shift)
            cur |= (imm & 0xFFFF) << shift
            setr(dst, cur)
        elif mnemonic == "ldr":
            base, off = parse_mem_arm(ops[1])
            setr(ops[0], mem.get(get(base) + off, 0))
        elif mnemonic == "str":
            base, off = parse_mem_arm(ops[1])
            mem[get(base) + off] = get(ops[0])
        elif mnemonic in ("adds", "adcs", "add", "adc"):
            dst = ops[0]
            lhs = get(ops[1])
            src = ops[2]
            rhs = get(src)
            cin = 1 if (mnemonic in ("adcs", "adc") and flags["C"]) else 0
            full = lhs + rhs + cin
            res = full & mask
            setr(dst, res)
            if mnemonic in ("adds", "adcs"):
                flags["C"] = 1 if full >> 64 else 0
                flags["Z"] = 1 if res == 0 else 0
                flags["N"] = 1 if res >> 63 else 0
        elif mnemonic in ("subs", "sbcs", "sub", "sbc"):
            dst = ops[0]
            lhs = get(ops[1])
            rhs = get(ops[2])
            bin_ = 1 if (mnemonic in ("sbcs", "sbc") and flags["C"] == 0) else 0
            full = lhs - rhs - bin_
            res = full & mask
            setr(dst, res)
            if mnemonic in ("subs", "sbcs"):
                flags["C"] = 1 if full >= 0 else 0  # C=not borrow
                flags["Z"] = 1 if res == 0 else 0
                flags["N"] = 1 if res >> 63 else 0
        elif mnemonic == "cmp":
            lhs = get(ops[0])
            rhs = get(ops[1])
            full = lhs - rhs
            res = full & mask
            flags["C"] = 1 if full >= 0 else 0
            flags["Z"] = 1 if res == 0 else 0
            flags["N"] = 1 if res >> 63 else 0
        elif mnemonic == "csel":
            cond = ops[3].strip()
            setr(ops[0], get(ops[1]) if cond_ok(cond) else get(ops[2]))
        elif mnemonic == "mul":
            setr(ops[0], get(ops[1]) * get(ops[2]))
        elif mnemonic == "umulh":
            prod = get(ops[1]) * get(ops[2])
            setr(ops[0], prod >> 64)
        elif mnemonic == "and":
            setr(ops[0], get(ops[1]) & get(ops[2]))
        elif mnemonic == "lsr":
            sh = parse_imm(ops[2])
            setr(ops[0], get(ops[1]) >> sh)
        elif mnemonic == "lsl":
            sh = parse_imm(ops[2])
            setr(ops[0], (get(ops[1]) << sh) & mask)
        else:
            raise SystemExit(f"ARM selfcheck: unsupported instruction {mnemonic!r}")
    return sum(mem.get(out_ptr + 8 * i, 0) << (64 * i) for i in range(n))


def selfcheck_arm(entries, out_dir: Path, trials: int) -> int:
    rng = random.Random(1152)
    failures = 0
    for entry in entries:
        if entry["arch"] != "arm":
            continue
        n = entry["n"]
        obj = out_dir / entry["object"]
        ins = disassemble_arm(obj)
        p = int(entry["modulus_decimal"])
        R = 1 << (64 * n)
        cases = [0, 1, 2, 3, p - 2, p - 1, p, p + 1, R - 1, R - 2, R // 2]
        cases = sorted({x for x in cases if 0 <= x < R})
        cases += [rng.randrange(0, R) for _ in range(trials)]
        ok = 0
        for a in cases:
            got = simulate_arm(ins, n, a, in_ptr=0x20000, out_ptr=0x10000)
            want = (R * a) % p
            if got == want:
                ok += 1
            else:
                failures += 1
                print(f"ARM {entry['symbol']} MISMATCH a={a:#x} got={got:#x} want={want:#x}")
                break
        print(f"tomont-real arm n={n} symbol={entry['symbol']} instructions={len(ins)} cases={len(cases)} ok={ok}")
    return 1 if failures else 0


def render_dev_moduli(specs) -> str:
    lines = [
        "(* T11.115.2 private development-corpus real forward-Montgomery moduli.",
        "   Generated by tools/dev_corpus_tomont_real.py. *)",
        "open Hol_lib;;",
        "",
    ]
    seen = set()
    for spec in specs:
        if spec["name"] in seen:
            continue
        seen.add(spec["name"])
        lines.append(f"let {spec['name']} = new_definition `{spec['name']} = {spec['modulus']}`;;")
    lines.append("")
    return "\n".join(lines)


def emit_arm(spec: dict, out_dir: Path, assemble: bool) -> dict:
    n = spec["n"]
    symbol = spec["symbol"]
    if spec["class"] == "p384_like_multi_limb":
        ins = arm_p384_instructions(spec)
    else:
        ins = arm_p521_instructions(spec)
    assert ins[-1][0] == "ret", ins[-1]
    executed = len(ins) - 1
    source = render_arm(symbol, spec, ins, "T11.115.2")
    s_path = out_dir / f"{symbol}.S"
    s_path.write_text(source)
    query = render_arm_query(spec, executed)
    q_path = out_dir / f"query_{symbol}.txt"
    q_path.write_text(query)
    entry = {
        "arch": "arm",
        "n": n,
        "wid": spec["class"],
        "symbol": symbol,
        "modulus_name": spec["name"],
        "modulus_decimal": str(spec["modulus"]),
        "modulus_hex": "0x%x" % spec["modulus"],
        "C_decimal": None if spec["C"] is None else str(spec["C"]),
        "R_decimal": str(spec["R"]),
        "odd_modulus": spec["modulus"] % 2 == 1,
        "forward_factor_mod_p": str(spec["residue"]),
        "family": spec["family"],
        "source": s_path.name,
        "source_sha256": sha256_bytes(source.encode()),
        "query": q_path.name,
        "query_sha256": sha256_bytes(query.encode()),
        "theorem": spec["theorem"],
        "mc_name": f"{symbol}_mc",
        "exec_name": spec["exec_name"],
        "instructions_total": len(ins),
        "executed": executed,
        "exit_offset": 4 * executed,
        "code_span": 4 * (executed + 1),
        "source_instruction_histogram": histogram(m for m, _, _ in ins),
    }
    if assemble:
        o_path = out_dir / f"{symbol}.o"
        subprocess.run(
            ["clang", "--target=aarch64-linux-gnu", "-c", str(s_path), "-o", str(o_path)],
            check=True,
        )
        dis = disassemble_arm(o_path)
        entry["object"] = o_path.name
        entry["object_sha256"] = sha256_file(o_path)
        entry["object_bytes"] = o_path.stat().st_size
        entry["disasm_instruction_count"] = len(dis)
        entry["disasm_histogram"] = histogram(m for m, _ in dis)
        if len(dis) != len(ins):
            raise SystemExit(
                f"ARM {symbol}: disassembly has {len(dis)} instructions, source has {len(ins)}"
            )
    return entry


def emit_x86(spec: dict, out_dir: Path, assemble: bool) -> dict:
    n = spec["n"]
    symbol = spec["symbol"]
    ins, _callee = x86_p384_instructions(spec)
    if not assemble:
        raise SystemExit("x86 tomont-real generation requires --assemble for layout-derived query offsets")
    source = render_x86(symbol, spec, ins, "T11.115.2")
    s_path = out_dir / f"{symbol}.S"
    s_path.write_text(source)
    o_path = out_dir / f"{symbol}.o"
    subprocess.run(
        ["clang", "--target=x86_64-linux-gnu", "-c", str(s_path), "-o", str(o_path)],
        check=True,
    )
    decoded = disassemble_x86(o_path)
    if len(decoded) != len(ins):
        raise SystemExit(
            f"x86 {symbol}: disassembly has {len(decoded)} instructions, source has {len(ins)}"
        )
    if decoded[-1]["mnemonic"] != "ret":
        raise SystemExit(f"x86 {symbol}: final instruction is not ret")
    layout = x86_layout(decoded)
    query = render_x86_query(spec, symbol, layout["entry"], layout["span"], layout["end"])
    q_path = out_dir / f"query_{symbol}.txt"
    q_path.write_text(query)
    return {
        "arch": "x86",
        "n": n,
        "wid": spec["class"],
        "symbol": symbol,
        "modulus_name": spec["name"],
        "modulus_decimal": str(spec["modulus"]),
        "modulus_hex": "0x%x" % spec["modulus"],
        "C_decimal": None if spec["C"] is None else str(spec["C"]),
        "R_decimal": str(spec["R"]),
        "odd_modulus": spec["modulus"] % 2 == 1,
        "forward_factor_mod_p": str(spec["residue"]),
        "family": spec["family"],
        "source": s_path.name,
        "source_sha256": sha256_bytes(source.encode()),
        "query": q_path.name,
        "query_sha256": sha256_bytes(query.encode()),
        "theorem": spec["theorem"],
        "mc_name": f"{symbol}_mc",
        "exec_name": spec["exec_name"],
        "code_entry": layout["entry"],
        "instructions_total": len(ins),
        "executed": layout["executed"],
        "exit_offset": layout["end"],
        "code_span": layout["span"],
        "source_instruction_histogram": histogram(m for m, _, _ in ins),
        "object": o_path.name,
        "object_sha256": sha256_file(o_path),
        "object_bytes": o_path.stat().st_size,
        "disasm_instruction_count": len(decoded),
        "disasm_histogram": histogram(step["mnemonic"] for step in decoded),
    }


def selfcheck_x86(entries, out_dir: Path, workdir: Path, trials: int) -> int:
    rng = random.Random(1152)
    x86_entries = [e for e in entries if e["arch"] == "x86"]
    if not x86_entries:
        return 0
    workdir.mkdir(parents=True, exist_ok=True)
    lines = [
        "#include <stdint.h>",
        "#include <stdio.h>",
        "typedef void (*fn_t)(uint64_t *, const uint64_t *);",
    ]
    for entry in x86_entries:
        lines.append(f"extern void {entry['symbol']}(uint64_t *, const uint64_t *);")
    lines += ["int main(void) {", "  int rc = 0;"]
    for entry in x86_entries:
        n = entry["n"]
        p = int(entry["modulus_decimal"])
        R = 1 << (64 * n)
        cases = [0, 1, 2, 3, p - 2, p - 1, p, p + 1, R - 1, R - 2, R // 2]
        cases = sorted({x for x in cases if 0 <= x < R})
        cases += [rng.randrange(0, R) for _ in range(trials)]
        exp = [(a * R) % p for a in cases]
        lines.append("  {")
        lines.append(f"    uint64_t cases[{len(cases)}][{n}] = {{")
        for a in cases:
            limbs = [(a >> (64 * i)) & MASK64 for i in range(n)]
            lines.append("      {" + ",".join(f"{x}ULL" for x in limbs) + "},")
        lines.append("    };")
        lines.append(f"    uint64_t expect[{len(exp)}][{n}] = {{")
        for v in exp:
            limbs = [(v >> (64 * i)) & MASK64 for i in range(n)]
            lines.append("      {" + ",".join(f"{x}ULL" for x in limbs) + "},")
        lines.append("    };")
        lines.append("    uint64_t a[16], z[18];")
        lines.append("    for (size_t c = 0; c < sizeof(cases)/sizeof(cases[0]); c++) {")
        lines.append(f"      for (uint64_t i = 0; i < {n}; i++) a[i] = cases[c][i];")
        lines.append(f"      for (uint64_t i = 0; i < {n + 2}; i++) z[i] = 0xDEADBEEFCAFEBABEULL;")
        lines.append(f"      {entry['symbol']}(z, a);")
        lines.append("      int good = 1;")
        lines.append(f"      for (uint64_t i = 0; i < {n}; i++) if (z[i] != expect[c][i]) good = 0;")
        lines.append(f"      for (uint64_t i = 0; i < {n}; i++) if (a[i] != cases[c][i]) good = 0;")
        lines.append(f"      if (z[{n}] != 0xDEADBEEFCAFEBABEULL || z[{n + 1}] != 0xDEADBEEFCAFEBABEULL) good = 0;")
        lines.append(f"      if (!good) {{ printf(\"FAIL {entry['symbol']} case=%zu\\n\", c); rc = 1; break; }}")
        lines.append("    }")
        lines.append(f"    printf(\"tomont-real x86 n={n} symbol={entry['symbol']} instructions={entry['instructions_total']} cases=%zu ok=all\\n\", sizeof(cases)/sizeof(cases[0]));")
        lines.append("  }")
    lines += ["  return rc;", "}"]
    harness = workdir / "tomont_real_harness.c"
    harness.write_text("\n".join(lines) + "\n")
    exe = workdir / "tomont_real_harness"
    objs = [str(out_dir / e["object"]) for e in x86_entries]
    subprocess.run(["clang", "-O2", "-o", str(exe), str(harness)] + objs, check=True)
    proc = subprocess.run([str(exe)], capture_output=True, text=True)
    sys.stdout.write(proc.stdout)
    sys.stderr.write(proc.stderr)
    return proc.returncode


def main(argv):
    parser = argparse.ArgumentParser()
    parser.add_argument("--assemble", action="store_true")
    parser.add_argument("--selfcheck", action="store_true")
    parser.add_argument("--trials", type=int, default=16)
    parser.add_argument("--out", default=str(OUT))
    parser.add_argument("--x86-workdir", default=str(HERE.parent / ".bench" / "t111152" / "tomont_real_x86"))
    args = parser.parse_args(argv)
    out_dir = Path(args.out)
    out_dir.mkdir(parents=True, exist_ok=True)
    specs = modulus_specs()
    manifest = {
        "task": "T11.115.2",
        "scheme": "private synthetic real forward Montgomery conversion",
        "modulus_family": "p384-like pseudo-Mersenne and p521-like shift",
        "widths": [],
        "dev_moduli_file": "dev_moduli_tomont_real.ml",
    }
    moduli_src = render_dev_moduli(specs)
    moduli_path = out_dir / "dev_moduli_tomont_real.ml"
    moduli_path.write_text(moduli_src)
    manifest["dev_moduli_sha256"] = sha256_bytes(moduli_src.encode())
    manifest["dev_moduli_path"] = moduli_path.name
    entries = []
    for spec in specs:
        if spec["arch"] == "arm":
            e = emit_arm(spec, out_dir, args.assemble)
        else:
            e = emit_x86(spec, out_dir, args.assemble)
        entries.append(e)
        manifest["widths"].append(e)
    manifest_path = out_dir / "manifest.json"
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n")
    sealed = {
        "protocol": "tekmerion-sealed",
        "version": 1,
        "source_queries": "research/dev-corpus/tomont-real/ query files",
        "source_targets": "private synthetic real forward-Montgomery dev corpus (tools/dev_corpus_tomont_real.py)",
        "synthetic": True,
        "tasks": [],
    }
    for e in entries:
        sealed["tasks"].append(
            {
                "arch": e["arch"],
                "task": f"{e['arch']}.{e['symbol']}.{e['theorem']}",
                "object_path": e["object"],
                "object_sha256": e["object_sha256"],
                "statement_path": e["query"],
                "statement_sha256": e["query_sha256"],
                "status": "valid",
            }
        )
    (out_dir / "sealed-manifest.json").write_text(json.dumps(sealed, indent=2) + "\n")
    print(f"wrote {manifest_path} ({len(entries)} routines)")
    for e in entries:
        print(
            f"  {e['arch']:3s} n={e['n']} {e['symbol']} instr={e['instructions_total']} "
            f"exec={e['executed']} span=0x{e['code_span']:x} exit=0x{e['exit_offset']:x}"
        )
    if args.selfcheck:
        rc_arm = selfcheck_arm(entries, out_dir, args.trials)
        rc_x86 = selfcheck_x86(entries, out_dir, Path(args.x86_workdir), args.trials)
        return 1 if (rc_arm or rc_x86) else 0
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
