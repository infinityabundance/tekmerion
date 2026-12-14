#!/usr/bin/env python3
"""Private synthesised Montgomery-reduction development corpus (T11.99.6, first half).

For each limb count ``n`` in ``4..9`` this script writes an AArch64 routine in
the *p256k1-style multiplier fold* coding style.  The routine maps one reduced
input ``a < p`` to ``z = a * 2^(-64 n) MOD p`` for an odd modulus

    p_n = 2^(64 n) - C_n ,      C_n = 0x100000000 + (2 n + 1)   (odd, small).

Because ``p_n = -C_n (mod 2^64)`` the Montgomery multiplier is
``m_n = C_n^(-1) (mod 2^64) = -p_n^(-1) (mod 2^64)``.  ``R = 2^(64 n)`` is a
power of two and ``p_n`` is odd, so ``gcd(R, p_n) = 1`` and ``R`` is invertible.

The instruction pattern is the exact generalisation of the shipped
``arm/secp256k1/bignum_demont_p256k1.S`` fold: one ``mul``/``umulh`` pair per
limb (the ``mul`` destination feeding a later ``umulh``), a subtract/borrow
chain across the limbs, and a terminal zero-subtract/``sbc`` chain.  The
constructor's ``decode_mont_multiplier_fold`` recognises precisely that shape.

The script is deterministic and uses only the Python standard library.  The
default invocation writes the ``.S`` sources, the HOL queries, the modulus
manifest and the ``dev_moduli.ml`` definition file.  ``--assemble`` additionally
runs ``clang --target=aarch64-linux-gnu -c`` and ``llvm-objdump -d`` and records
each object's sha256, instruction count and mnemonic histogram in the manifest.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

MASK64 = (1 << 64) - 1
WIDTHS = (4, 5, 6, 7, 8, 9)
# T11.100.1: special-form Montgomery moduli of the p384 shape.  Each is
#   p = 2^(64n) - (2^32 + ...) - 1
# i.e. a big power of two minus a *fixed* sparse shift pattern and one.  The
# shift terms make `u*p` expand into shifted copies of `u` (the atoms the
# certificate finder adds); the `-1` and the `-2^32` keep the modulus odd and
# `p == 2^32 - 1 (mod 2^64)`, so the same single-word multiplier fold applies.
SPECIAL_VARIANTS = {
    # C = 2^32 + 1 :  p = 2^(64n) - 2^32 - 1
    "s32": (1 << 32) + 1,
    # C = 2^32 + 2^15 + 1 :  p = 2^(64n) - 2^32 - 2^15 - 1
    "s15": (1 << 32) + (1 << 15) + 1,
}
SPECIAL_WIDTHS_BASE = WIDTHS
SPECIAL_WIDTHS = (5, 6, 7)  # a few widths for the special-form family
# T11.101 (XCII.587): the x86_64 counterpart.  Three coding styles are
# generated for every width n = 4..9, all computing z = a * 2^(-64n) MOD p:
#
#   lg   legacy telescoping multiplier fold (`imul`/`mul`/`sub`/`sbb`/`neg`)
#   adx  the same fold with `mulx` + an `adcx` borrow chain
#   sf   a p384-shaped special-form bulk fold (`mov/shl/add` quotient triple,
#        `mulx`/`adc`/`sub`/`sbb`), C = 2^128 + 2^96 - 2^32 + 1
X86_WIDTHS = (4, 5, 6, 7, 8, 9)
# The register pool, low limb first.  The first n entries are the rotating
# window; every entry is caller- or callee-saved per the System V ABI and is
# pushed/popped when used.
X86_POOL = ["r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15", "rbx"]
X86_CALLEE_SAVED = ["rbx", "rbp", "r12", "r13", "r14", "r15"]
# p384's two field constants: C = K1 + K2*2^64 + 2^128.
X86_P384_K1 = (1 << 64) - (1 << 32) + 1  # 0xffffffff00000001
X86_P384_K2 = (1 << 32) - 1              # 0x00000000ffffffff
HERE = Path(__file__).resolve().parent
OUT = HERE.parent / "research" / "dev-corpus" / "mont"


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    return sha256_bytes(path.read_bytes())


def modulus_constants(n: int) -> dict:
    """The modulus family and its Montgomery constants for limb count ``n``."""
    C = 0x100000000 + (2 * n + 1)
    if C % 2 != 1:
        raise SystemExit("internal: C must be odd")
    p = (1 << (64 * n)) - C
    m = pow(C, -1, 1 << 64)  # C^(-1) mod 2^64 = -p^(-1) mod 2^64
    if (C * m) & MASK64 != 1:
        raise SystemExit("internal: m*C != 1 mod 2^64")
    if (p * m) & MASK64 != MASK64:
        raise SystemExit("internal: p*m != -1 mod 2^64")
    R = 1 << (64 * n)
    if p % 2 != 1:
        raise SystemExit("internal: modulus must be odd")
    return {
        "n": n,
        "name": f"p_dev_n{n}",
        "modulus": p,
        "C": C,
        "small_C": 2 * n + 1,
        "m": m,
        "R": R,
    }


def special_modulus_constants(n: int, tag: str) -> dict:
    """A special-form modulus ``p = 2^(64n) - C`` with C a sparse shift sum.

    ``C`` is the p384-shaped ``2^32 + (sparse) + 1``; ``small_C = C - 2^32`` so
    the existing ``mov``/``orr`` constant idiom builds ``C`` exactly.  ``p`` is
    odd, ``p == 2^32 - 1 (mod 2^64)``, and ``m = C^(-1) (mod 2^64)``.
    """
    C = SPECIAL_VARIANTS[tag]
    small_C = C - (1 << 32)
    p = (1 << (64 * n)) - C
    m = pow(C, -1, 1 << 64)
    if p % 2 != 1:
        raise SystemExit("internal: special modulus must be odd")
    if (C * m) & MASK64 != 1 or (p * m) & MASK64 != MASK64:
        raise SystemExit("internal: special Montgomery constants inconsistent")
    return {
        "n": n,
        "name": f"p_dev_sf{tag}_n{n}",
        "modulus": p,
        "C": C,
        "small_C": small_C,
        "m": m,
        "R": 1 << (64 * n),
        "variant": tag,
    }


def x86_special_constants(n: int) -> dict:
    """The p384-shaped special-form x86 modulus ``p = 2^(64n) - C``.

    ``C = 2^128 + 2^96 - 2^32 + 1`` is p384's reduction constant (for n = 6 the
    modulus is exactly p384).  ``C == 2^64 - 2^32 + 1 (mod 2^64)`` so the
    single-word Montgomery inverse is ``m = 2^32 + 1`` and the quotient word is
    ``q = d + (d << 32)`` -- the ``mov``/``shl 32``/``add`` triple that
    ``decode_mont_quotient_words`` recognises.  ``C`` is sparse in the high
    limbs, which is what the two-constant fold below exploits.
    """
    C = (1 << 128) + (1 << 96) - (1 << 32) + 1
    p = (1 << (64 * n)) - C
    m = pow(C, -1, 1 << 64)
    if m != (1 << 32) + 1:
        raise SystemExit("internal: special-form multiplier is not 2^32 + 1")
    if p % 2 != 1 or C >= (1 << (64 * n)):
        raise SystemExit("internal: special-form modulus shape is invalid")
    if (C * m) & MASK64 != 1 or (p * m) & MASK64 != MASK64:
        raise SystemExit("internal: special-form Montgomery constants inconsistent")
    return {
        "n": n,
        "name": f"p_dev_sfx_n{n}",
        "modulus": p,
        "C": C,
        "m": m,
        "R": 1 << (64 * n),
        "family": "special_p384",
    }


def build_instructions(n: int, m: int, small_C: int):
    """Return the ordered instruction list (mnemonic, operands, note)."""

    def d(i: int) -> str:
        return f"x{2 + i}"

    t = f"x{n + 2}"
    w = f"x{n + 3}"
    c = f"x{n + 4}"

    ins = []

    def emit(mnemonic: str, operands: str, note: str = "") -> None:
        ins.append((mnemonic, operands, note))

    # Load the n input limbs, low word first (x1 is the input pointer, x0 z).
    i = 0
    while i + 1 < n:
        off = 8 * i
        mem = "[x1]" if off == 0 else f"[x1, #0x{off:x}]"
        emit("ldp", f"{d(i)}, {d(i + 1)}, {mem}", "input limbs")
        i += 2
    if i < n:
        off = 8 * i
        emit("ldr", f"{d(i)}, [x1, #0x{off:x}]", "input limb (odd width)")

    # m = C^(-1) mod 2^64 via movz + three movk (the shipped constant idiom).
    chunks = [(m >> (16 * k)) & 0xFFFF for k in range(4)]
    emit("movz", f"{w}, #0x{chunks[0]:x}", "w = m = -p^-1 mod 2^64")
    for k in range(1, 4):
        emit("movk", f"{w}, #0x{chunks[k]:x}, lsl #{16 * k}")
    # C = 0x100000000 + small_C, exactly the p256k1 mov/orr idiom.
    emit("mov", f"{c}, #0x{small_C:x}", "c = C = 2^64n - p")
    emit("orr", f"{c}, {c}, #0x100000000")

    # Per-limb multiplier fold: u_i = w*d_i, subtract high(u_i*C), carry the borrow.
    for i in range(n - 1):
        emit("mul", f"{d(i)}, {w}, {d(i)}", f"u_{i} = m*d_{i}")
        emit("umulh", f"{t}, {d(i)}, {c}", f"high(u_{i}*C)")
        op = "subs" if i == 0 else "sbcs"
        emit(op, f"{d(i + 1)}, {d(i + 1)}, {t}")
    emit("mul", f"{d(n - 1)}, {w}, {d(n - 1)}", f"u_{n - 1} = m*d_{n - 1}")
    emit("umulh", f"{t}, {d(n - 1)}, {c}", f"high(u_{n - 1}*C)")
    emit("sbcs", f"{d(0)}, {d(0)}, {t}", "fold the last high word into u_0")
    for j in range(1, n - 1):
        emit("sbcs", f"{d(j)}, {d(j)}, xzr")
    emit("sbc", f"{d(n - 1)}, {d(n - 1)}, xzr")

    # Store the n result limbs (x0 is the output pointer).
    i = 0
    while i + 1 < n:
        off = 8 * i
        mem = "[x0]" if off == 0 else f"[x0, #0x{off:x}]"
        emit("stp", f"{d(i)}, {d(i + 1)}, {mem}", "result limbs")
        i += 2
    if i < n:
        off = 8 * i
        emit("str", f"{d(i)}, [x0, #0x{off:x}]", "result limb (odd width)")

    emit("ret", "")
    return ins


def render_assembly(spec: dict, ins) -> str:
    n = spec["n"]
    lines = []
    lines.append("// Private synthesised Montgomery reduction development corpus.")
    lines.append("// T11.99.6: generated by tools/dev_corpus_mont.py (do not edit by hand).")
    lines.append("//")
    lines.append(f"// z[0..{n-1}] := a * 2^(-{64 * n}) MOD {spec['name']}")
    lines.append(f"// with {spec['name']} = 2^{64 * n} - 0x{spec['C']:x},")
    lines.append(f"// C = 0x{spec['C']:x} (odd), m = C^-1 MOD 2^64 = 0x{spec['m']:x}.")
    lines.append("//")
    lines.append("// ABI: x0 = z, x1 = a.  p256k1-style multiplier fold, one")
    lines.append("// mul/umulh pair per limb.")
    lines.append("")
    lines.append(".text")
    lines.append(".balign 4")
    lines.append(f".globl bignum_demont_dev_n{n}")
    lines.append(f".type bignum_demont_dev_n{n}, %function")
    lines.append(f"bignum_demont_dev_n{n}:")
    for mnemonic, operands, note in ins:
        text = f"\t{mnemonic}"
        if operands:
            text += f"\t{operands}"
        if note:
            text += f"\t// {note}"
        lines.append(text)
    lines.append(f".size bignum_demont_dev_n{n}, .-bignum_demont_dev_n{n}")
    lines.append("")
    lines.append('.section .note.GNU-stack,"",%progbits')
    lines.append("")
    return "\n".join(lines)


def render_query(spec: dict, executed: int) -> str:
    n = spec["n"]
    span = 4 * (executed + 1)  # executed fold plus the terminal ret
    exit_off = 4 * executed
    regs = "; ".join(f"X{2 + i}" for i in range(n + 3))  # X2 .. X(n+4)
    return (
        f"`!z x a pc.\n"
        f"        nonoverlapping (word pc,0x{span:x}) (z,8 * {n})\n"
        f"        ==> ensures arm\n"
        f"             (\\s. aligned_bytes_loaded s (word pc) bignum_demont_dev_n{n}_mc /\\\n"
        f"                  read PC s = word pc /\\\n"
        f"                  C_ARGUMENTS [z; x] s /\\\n"
        f"                  bignum_from_memory (x,{n}) s = a)\n"
        f"             (\\s. read PC s = word (pc + 0x{exit_off:x}) /\\\n"
        f"                  (a < {spec['name']}\n"
        f"                   ==> bignum_from_memory (z,{n}) s =\n"
        f"                       (inverse_mod {spec['name']} (2 EXP {64 * n}) * a) MOD {spec['name']}))\n"
        f"             (MAYCHANGE [PC; {regs}] ,,\n"
        f"              MAYCHANGE [memory :> bytes(z,8 * {n})] ,,\n"
        f"              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`\n"
    )


def render_dev_moduli(specs) -> str:
    lines = [
        "(* T11.99.6 private development-corpus modulus constants.",
        "   Generated by tools/dev_corpus_mont.py.  Each is an odd modulus",
        "   p = 2^(64n) - C, so R = 2^(64n) is invertible modulo p. *)",
        "open Hol_lib;;",
        "",
    ]
    for spec in specs:
        lines.append(
            f"let {spec['name']} = new_definition `{spec['name']} = {spec['modulus']}`;;"
        )
    lines.append("")
    lines.append(
        "(* T11.101.11: the generic double-sum product lemma.  Proved once here so\n"
        "   every montmul corpus width shares the product-assembly instance.  The\n"
        "   num form is the deliverable; the real form is the one the corpus goal\n"
        "   (which is real-valued) rewrites with. *)"
    )
    lines.append(
        "let NSUM_MUL_NSUM = prove(\n"
        "  `!s (f:A->num) t (g:B->num).\n"
        "      nsum s f * nsum t g = nsum s (\\i. nsum t (\\j. f i * g j))`,\n"
        "  REPEAT GEN_TAC THEN\n"
        "  REWRITE_TAC[GSYM NSUM_RMUL] THEN\n"
        "  MATCH_MP_TAC NSUM_EQ THEN\n"
        "  REWRITE_TAC[NSUM_LMUL]);;"
    )
    lines.append(
        "let NSUM_MUL_NSUM_WEIGHTED = prove(\n"
        "  `!s t (f:num->num) (g:num->num) B.\n"
        "      nsum s (\\i. B EXP i * f i) * nsum t (\\j. B EXP j * g j) =\n"
        "      nsum s (\\i. nsum t (\\j. f i * g j * B EXP (i + j)))`,\n"
        "  REPEAT GEN_TAC THEN\n"
        "  REWRITE_TAC[GSYM NSUM_RMUL] THEN\n"
        "  MATCH_MP_TAC NSUM_EQ THEN REPEAT STRIP_TAC THEN\n"
        "  REWRITE_TAC[GSYM NSUM_LMUL] THEN\n"
        "  MATCH_MP_TAC NSUM_EQ THEN REPEAT STRIP_TAC THEN\n"
        "  REWRITE_TAC[GSYM EXP_ADD; MULT_AC]);;"
    )
    lines.append(
        "let SUM_MUL_SUM = prove(\n"
        "  `!s (f:A->real) t (g:B->real).\n"
        "      sum s f * sum t g = sum s (\\i. sum t (\\j. f i * g j))`,\n"
        "  REPEAT GEN_TAC THEN\n"
        "  REWRITE_TAC[GSYM SUM_RMUL] THEN\n"
        "  MATCH_MP_TAC SUM_EQ THEN\n"
        "  REWRITE_TAC[SUM_LMUL]);;"
    )
    lines.append(
        "let SUM_MUL_SUM_WEIGHTED = prove(\n"
        "  `!s t (f:num->real) (g:num->real) B.\n"
        "      sum s (\\i. B pow i * f i) * sum t (\\j. B pow j * g j) =\n"
        "      sum s (\\i. sum t (\\j. f i * g j * B pow (i + j)))`,\n"
        "  REPEAT GEN_TAC THEN\n"
        "  REWRITE_TAC[GSYM SUM_RMUL] THEN\n"
        "  MATCH_MP_TAC SUM_EQ THEN REPEAT STRIP_TAC THEN\n"
        "  REWRITE_TAC[GSYM SUM_LMUL] THEN\n"
        "  MATCH_MP_TAC SUM_EQ THEN REPEAT STRIP_TAC THEN\n"
        "  REWRITE_TAC[GSYM REAL_POW_ADD; REAL_MUL_AC]);;"
    )
    lines.append("")
    return "\n".join(lines)


def disassemble(obj: Path):
    out = subprocess.run(
        ["llvm-objdump", "-d", str(obj)],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    instructions = []
    mnemonic_re = re.compile(
        r"^\s*[0-9a-f]+:\s+[0-9a-f]+\s+([a-z][a-z0-9.]*)\s*(.*?)(?:\s*//\s*=.*)?$"
    )
    for line in out.splitlines():
        m = mnemonic_re.match(line)
        if m:
            instructions.append((m.group(1), m.group(2).strip()))
    return instructions


def x86_round_uses(hist):
    return hist


def x86_build_legacy(n: int, m: int, C: int):
    """Legacy telescoping multiplier fold: ``imul``/``mul``/``sub``/``sbb``/``neg``.

    One ``imul`` (low ``u_i = m*d_i``) and one one-operand ``mul`` (the
    ``rdx:rax = u_i*C`` high word) per limb.  Because ``mul`` clobbers the
    flags, the borrow is captured with ``sbb rcx,rcx`` and re-injected with
    ``neg rcx`` -- the shipped secp256k1 x86 borrow catcher, generalised to n
    limbs.  The wrap folds the last high word into ``d_0`` and propagates the
    terminal borrow with a plain ``sbb ... ,0`` chain.
    """
    W = X86_POOL[:n]
    used = [r for r in X86_CALLEE_SAVED if r in W or r == "rbp"]
    ins = []

    def e(mnemonic, operands="", note=""):
        ins.append((mnemonic, operands, note))

    for r in used:
        e("push", r, "save callee-saved")
    for i in range(n):
        mem = "[rsi]" if i == 0 else f"[rsi+{8 * i}]"
        e("mov", f"{W[i]}, {mem}", "input limb")
    e("movabs", f"rsi, 0x{m:x}", "w = m = C^-1 mod 2^64")
    e("movabs", f"rbp, 0x{C:x}", "C = 2^(64n) - p")
    e("xor", "rcx, rcx", "borrow = 0")
    for i in range(n - 1):
        e("mov", f"rax, {W[i]}", f"rax = d_{i}")
        e("imul", "rax, rsi", f"u_{i} = m*d_{i} (low)")
        e("mov", f"{W[i]}, rax", f"d_{i} := u_{i}")
        e("mul", "rbp", f"rdx:rax = u_{i}*C")
        e("neg", "rcx", "CF = borrow")
        e("sbb", f"{W[i + 1]}, rdx", f"d_{i + 1} -= high(u_{i}*C)")
        e("sbb", "rcx, rcx", "capture borrow")
    e("mov", f"rax, {W[n - 1]}", f"rax = d_{n - 1}")
    e("imul", "rax, rsi", f"u_{n - 1} = m*d_{n - 1} (low)")
    e("mov", f"{W[n - 1]}, rax", f"d_{n - 1} := u_{n - 1}")
    e("mul", "rbp", f"rdx:rax = u_{n - 1}*C")
    e("neg", "rcx", "CF = borrow")
    e("sbb", f"{W[0]}, rdx", "wrap: d_0 -= high(u_{n-1}*C)")
    for j in range(1, n):
        e("sbb", f"{W[j]}, 0", "propagate terminal borrow")
    for i in range(n):
        mem = "[rdi]" if i == 0 else f"[rdi+{8 * i}]"
        e("mov", f"{mem}, {W[i]}", "result limb")
    for r in reversed(used):
        e("pop", r, "restore callee-saved")
    e("ret", "")
    return ins


def x86_build_adx(n: int, m: int, C: int):
    """The same telescoping fold with ``mulx`` and an ``adcx`` borrow chain.

    ``mulx`` does not touch the flags, so the borrow from subtracting
    ``high(u_i*C)`` persists across the next round's two multiplies inside CF.
    The subtraction is the two's-complement add ``d + ~high + CF``: ``adcx``
    adds with CF and sets CF to the carry out, which is exactly the next
    round's carry in (``1`` means ``no borrow``).  ``not`` and ``mov`` preserve
    the flags; ``stc`` seeds CF = 1 for the first (borrow-free) round.

    Note: this single-borrow fold has one carry chain, so it uses ``adcx`` (and
    a terminal plain ``adc`` propagation); ``adox`` needs a second independent
    carry (a two-product accumulation) and is therefore not exercised here.
    """
    W = X86_POOL[:n]
    used = [r for r in X86_CALLEE_SAVED if r in W or r == "rbp"]
    ins = []

    def e(mnemonic, operands="", note=""):
        ins.append((mnemonic, operands, note))

    def product(i):
        # rdx = d_i ; mulx -> rax = u_i ; save d_i := u_i ; rdx = u_i ;
        # mulx -> rcx = high(u_i*C) ; rcx := ~rcx (two's complement of high).
        e("mov", f"rdx, {W[i]}", f"rdx = d_{i}")
        e("mulx", "rcx, rax, rsi", f"u_{i} = m*d_{i}")
        e("mov", f"{W[i]}, rax", f"d_{i} := u_{i}")
        e("mov", "rdx, rax", "rdx = u")
        e("mulx", "rcx, rax, rbp", f"high(u_{i}*C)")
        e("not", "rcx", "~high for the carry-subtract")

    for r in used:
        e("push", r, "save callee-saved")
    for i in range(n):
        mem = "[rsi]" if i == 0 else f"[rsi+{8 * i}]"
        e("mov", f"{W[i]}, {mem}", "input limb")
    e("movabs", f"rsi, 0x{m:x}", "w = m = C^-1 mod 2^64")
    e("movabs", f"rbp, 0x{C:x}", "C = 2^(64n) - p")
    product(0)
    e("stc", "", "carry-in = 1 (no borrow)")
    e("adcx", f"{W[1]}, rcx", "d_1 -= high(u_0*C)")
    for i in range(1, n - 1):
        product(i)
        e("adcx", f"{W[i + 1]}, rcx", f"d_{i + 1} -= high(u_{i}*C)")
    product(n - 1)
    e("adcx", f"{W[0]}, rcx", "wrap: d_0 -= high(u_{n-1}*C)")
    e("cmc", "", "CF := pending borrow")
    for j in range(1, n):
        e("sbb", f"{W[j]}, 0", "propagate terminal borrow")
    for i in range(n):
        mem = "[rdi]" if i == 0 else f"[rdi+{8 * i}]"
        e("mov", f"{mem}, {W[i]}", "result limb")
    for r in reversed(used):
        e("pop", r, "restore callee-saved")
    e("ret", "")
    return ins


def x86_build_special(n: int, C: int):
    """p384-shaped special-form bulk fold (the shipped ``montreds`` macro).

    For ``C = 2^128 + 2^96 - 2^32 + 1`` written as ``C = K1 + K2*2^64 + 2^128``
    with ``K1 = 2^64-2^32+1`` and ``K2 = 2^32-1``, the quotient word
    ``q = d_0 + (d_0 << 32)`` (the ``mov``/``shl 32``/``add`` triple) zeroes the
    low limb, and ``(C*q) >> 64`` is built from the two ``mulx`` products with
    an ``adc`` chain exactly as in ``x86/p384/bignum_demont_p384.S``.  That
    3-word value is subtracted from ``d_1..``; the dropped ``d_0`` register is
    reused as the new top ``q - borrow`` and the roles rotate one limb per
    round.  After n rounds the windows return to the original register order.
    """
    W = X86_POOL[:n]
    if n == 4:
        # Use the callee-saved rbx for the top window limb so the routine has a
        # real `push rbx` prologue.  The s2n core exec rule starts its simulation
        # after the prologue (`read RIP = pc + entry`, entry > 0); an entry of
        # exactly 0 (`word (pc + 0)`) is not a step the exec rule decodes.
        W = ["r8", "r9", "r10", "rbx"]
    used = [r for r in X86_CALLEE_SAVED if r in W]
    ins = []

    def e(mnemonic, operands="", note=""):
        ins.append((mnemonic, operands, note))

    for r in used:
        e("push", r, "save callee-saved")
    for i in range(n):
        mem = "[rsi]" if i == 0 else f"[rsi+{8 * i}]"
        e("mov", f"{W[i]}, {mem}", "input limb")
    win = list(W)
    for _ in range(n):
        d = win
        e("mov", f"rdx, {d[0]}", "q = d_0")
        e("shl", "rdx, 32", "q << 32")
        e("add", f"rdx, {d[0]}", "q = d_0 + (d_0 << 32)")
        e("xor", "rsi, rsi", "high word of (C*q)>>64 = 0")
        e("movabs", f"rax, 0x{X86_P384_K1:x}", "K1 = 2^64 - 2^32 + 1")
        e("mulx", "rax, rcx, rax", "q*K1 -> rax:rcx")
        e("mov", "ecx, 0xffffffff", "K2 = 2^32 - 1")
        e("mulx", f"rcx, {d[0]}, rcx", "q*K2 -> rcx:d_0")
        e("adc", f"rax, {d[0]}", "low word of (C*q)>>64")
        e("adc", "rcx, rdx", "middle word")
        e("adc", "rsi, 0", "high word")
        e("sub", f"{d[1]}, rax", "d_1 -= P_0")
        e("sbb", f"{d[2]}, rcx", "d_2 -= P_1")
        e("sbb", f"{d[3]}, rsi", "d_3 -= P_2")
        for j in range(4, n):
            e("sbb", f"{d[j]}, 0", "propagate borrow")
        e("mov", f"{d[0]}, rdx", "top = q")
        e("sbb", f"{d[0]}, 0", "top -= borrow")
        win = win[1:] + win[:1]
    for i in range(n):
        mem = "[rdi]" if i == 0 else f"[rdi+{8 * i}]"
        e("mov", f"{mem}, {win[i]}", "result limb")
    for r in reversed(used):
        e("pop", r, "restore callee-saved")
    e("ret", "")
    return ins


def render_x86_assembly(symbol: str, spec: dict, ins) -> str:
    n = spec["n"]
    lines = []
    lines.append("// Private synthesised x86_64 Montgomery development corpus.")
    lines.append("// XCII.587: generated by tools/dev_corpus_mont.py (do not edit by hand).")
    lines.append("//")
    lines.append(f"// z[0..{n-1}] := a * 2^(-{64 * n}) MOD {spec['name']}")
    lines.append(f"// with {spec['name']} = 2^{64 * n} - 0x{spec['C']:x},")
    lines.append(f"// C = 0x{spec['C']:x}, m = C^-1 MOD 2^64 = 0x{spec['m']:x}.")
    lines.append("//")
    lines.append("// ABI (System V): rdi = z, rsi = a.")
    lines.append("")
    lines.append(".intel_syntax noprefix")
    lines.append(".text")
    lines.append(".balign 16")
    lines.append(f".globl {symbol}")
    lines.append(f".type {symbol}, @function")
    lines.append(f"{symbol}:")
    for mnemonic, operands, note in ins:
        text = f"\t{mnemonic}"
        if operands:
            text += f"\t{operands}"
        if note:
            text += f"\t// {note}"
        lines.append(text)
    lines.append(f".size {symbol}, .-{symbol}")
    lines.append("")
    lines.append('.section .note.GNU-stack,"",@progbits')
    lines.append("")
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
        f"                  (a < {spec['name']}\n"
        f"                   ==> bignum_from_memory (z,{n}) s =\n"
        f"                       (inverse_mod {spec['name']} (2 EXP {64 * n}) * a) MOD {spec['name']}))\n"
        f"             (MAYCHANGE [RIP; RAX; RBX; RCX; RDX; RSI; RDI; RBP; R8; R9; R10; R11;\n"
        f"                         R12; R13; R14; R15] ,,\n"
        f"              MAYCHANGE [memory :> bytes(z,8 * {n})] ,,\n"
        f"              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`\n"
    )


def disassemble_x86(obj: Path):
    """Decode an x86 object with the emitter's own instruction syntax."""
    out = subprocess.run(
        ["llvm-objdump", "-d", "--x86-asm-syntax=intel", str(obj)],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    decoded = []
    line_re = re.compile(
        r"^\s*([0-9a-f]+):\s+((?:[0-9a-f]{2}\s)+)\s*([a-z][a-z0-9.]*)\s*(.*)$"
    )
    for line in out.splitlines():
        m = line_re.match(line)
        if not m:
            continue
        raw = m.group(2).split()
        operands = m.group(4).strip()
        if "//" in operands:
            operands = operands.split("//", 1)[0].strip()
        decoded.append(
            {
                "address": int(m.group(1), 16),
                "bytes": len(raw),
                "mnemonic": m.group(3),
                "operands": operands,
            }
        )
    return decoded


def x86_layout(decoded):
    """The trimmed-frame entry/stop offsets and the executed count.

    The x86 disassembler requires a leading 4-byte ``endbr64`` and is then
    *trimmed* by those 4 bytes (``trim_x86_prefix``), so the contract's ``pc``
    is the first post-``endbr64`` byte.  The core starts after the ``push``
    prologue and stops at the first ``pop`` of the return epilogue (or at the
    ``ret`` when nothing was saved); the pushes and pops are ABI skin and are
    not simulated.  ``entry`` is therefore the prologue byte length, ``end`` and
    ``span`` are the untrimmed addresses minus the 4-byte prefix, and the
    executed count excludes both the prologue and the epilogue.
    """
    if not decoded or decoded[0]["mnemonic"] != "endbr64" or decoded[0]["bytes"] != 4:
        raise SystemExit("x86: object must start with a 4-byte endbr64")
    index = 1
    push_bytes = 0
    while index < len(decoded) and decoded[index]["mnemonic"] == "push":
        push_bytes += decoded[index]["bytes"]
        index += 1
    first_core = index
    ret_index = None
    for i, step in enumerate(decoded):
        if step["mnemonic"] == "ret":
            ret_index = i
    if ret_index is None:
        raise SystemExit("x86: no ret at the end of the routine")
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
    span = decoded[-1]["address"] + decoded[-1]["bytes"]
    return {
        "entry": push_bytes,
        "end": untrimmed_end - trim,
        "span": span - trim,
        "executed": executed,
        "first_core": first_core,
        "first_epi": first_epi,
    }


def emit_spec_x86(spec: dict, style: str, symbol: str, out_dir: Path, query_prefix: str) -> dict:
    n = spec["n"]
    if style == "lg":
        ins = x86_build_legacy(n, spec["m"], spec["C"])
    elif style == "adx":
        ins = x86_build_adx(n, spec["m"], spec["C"])
    elif style == "sf":
        ins = x86_build_special(n, spec["C"])
    else:
        raise SystemExit(f"unknown x86 style {style!r}")
    # Every x86 object must lead with the 4-byte CET landing pad; the kernel's
    # trimmed code constant and the disassembler both key on it.
    ins = [("endbr64", "", "CET landing pad (trimmed from the code constant)")] + ins
    assert ins[-1][0] == "ret"

    source = render_x86_assembly(symbol, spec, ins)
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
            f"{symbol}: disassembly has {len(decoded)} instructions, source has {len(ins)}"
        )
    if decoded[-1]["mnemonic"] != "ret":
        raise SystemExit(f"{symbol}: final instruction is not ret")
    layout = x86_layout(decoded)

    query = render_x86_query(
        spec, symbol, layout["entry"], layout["span"], layout["end"]
    )
    q_path = out_dir / f"{query_prefix}_n{n}.txt"
    q_path.write_text(query)

    theorem = f"{symbol.upper()}_CORRECT"
    entry = {
        "n": n,
        "style": style,
        "symbol": symbol,
        "modulus_name": spec["name"],
        "modulus_decimal": str(spec["modulus"]),
        "modulus_hex": "0x%x" % spec["modulus"],
        "C_decimal": spec["C"],
        "C_hex": "0x%x" % spec["C"],
        "m_decimal": spec["m"],
        "m_hex": "0x%x" % spec["m"],
        "R_decimal": str(spec["R"]),
        "R_hex": "0x%x" % spec["R"],
        "odd_modulus": spec["modulus"] % 2 == 1,
        "m_times_C_mod_2_64": (spec["m"] * spec["C"]) & MASK64,
        "p_times_m_mod_2_64": (spec["modulus"] * spec["m"]) & MASK64,
        "source": s_path.name,
        "source_sha256": sha256_bytes(source.encode()),
        "query": q_path.name,
        "query_sha256": sha256_bytes(query.encode()),
        "theorem": theorem,
        "exec_name": theorem[:-len("_CORRECT")] + "_EXEC",
        "code_entry": layout["entry"],
        "object": o_path.name,
        "object_sha256": sha256_file(o_path),
        "object_bytes": o_path.stat().st_size,
        "instructions_total": len(ins),
        "executed": layout["executed"],
        "exit_offset": layout["end"],
        "code_span": layout["span"],
        "source_instruction_histogram": histogram(m for m, _, _ in ins),
        "disasm_instruction_count": len(decoded),
        "disasm_histogram": histogram(step["mnemonic"] for step in decoded),
    }
    if "family" in spec:
        entry["family"] = spec["family"]
    return entry


def _limbs(value: int, n: int):
    return [(value >> (64 * i)) & MASK64 for i in range(n)]


def x86_write_vectors(path: Path, n: int, p: int, trials: int, rng) -> dict:
    r_inv = pow(1 << (64 * n), -1, p)
    specials = [
        0,
        1,
        p - 1,
        p - 2,
        (p - 1) // 2,
        1 << (64 * n - 1),
        (1 << 64) - 1,
        (1 << 64) - 2,
    ]
    specials = [a for a in specials if 0 <= a < p]
    cases = specials + [rng.randrange(0, p) for _ in range(trials)]
    blob = bytearray()
    blob += (n).to_bytes(8, "little")
    blob += len(cases).to_bytes(8, "little")
    for a in cases:
        for limb in _limbs(a, n):
            blob += limb.to_bytes(8, "little")
        for limb in _limbs((a * r_inv) % p, n):
            blob += limb.to_bytes(8, "little")
    path.write_bytes(bytes(blob))
    return {"trials": trials, "specials": len(specials), "cases": len(cases)}


def x86_selfcheck(entries, out_dir: Path, workdir: Path, trials: int) -> int:
    """Execute the assembled routines natively and compare to a MOD reference.

    This is stronger than an interpreter: the host is x86_64, so the objects
    are linked into a small C harness and run on random inputs whose expected
    value ``a * 2^(-64n) MOD p`` is computed in Python and shipped alongside.
    """
    import random

    workdir.mkdir(parents=True, exist_ok=True)
    rng = random.Random(587)
    summary = []
    for entry in entries:
        n = entry["n"]
        p = int(entry["modulus_decimal"])
        vec = workdir / f"{entry['symbol']}.vec"
        stats = x86_write_vectors(vec, n, p, trials, rng)
        summary.append((entry, stats))

    lines = [
        "#include <stdint.h>",
        "#include <stdio.h>",
        "#include <stdlib.h>",
        "#include <string.h>",
        "typedef void (*fn_t)(uint64_t *, const uint64_t *);",
    ]
    for entry in entries:
        lines.append(f"extern void {entry['symbol']}(uint64_t *, const uint64_t *);")
    lines.append("struct ent { const char *name; int n; fn_t fn; };")
    lines.append("static struct ent tab[] = {")
    for entry in entries:
        lines.append(f"  {{\"{entry['symbol']}\", {entry['n']}, {entry['symbol']}}},")
    lines.append("};")
    lines.append(
        "int main(int argc, char **argv) {\n"
        "  const uint64_t GUARD = 0xDEADBEEFCAFEBABEULL;\n"
        "  if (argc < 2) { fprintf(stderr, \"usage: %s <vecdir>\\n\", argv[0]); return 2; }\n"
        "  int rc = 0;\n"
        "  for (size_t t = 0; t < sizeof(tab)/sizeof(tab[0]); t++) {\n"
        "    char path[4096];\n"
        "    snprintf(path, sizeof path, \"%s/%s.vec\", argv[1], tab[t].name);\n"
        "    FILE *f = fopen(path, \"rb\");\n"
        "    if (!f) { perror(path); return 2; }\n"
        "    uint64_t hdr[2];\n"
        "    if (fread(hdr, 8, 2, f) != 2) { fprintf(stderr, \"short header %s\\n\", path); return 2; }\n"
        "    uint64_t n = hdr[0], count = hdr[1];\n"
        "    if (n != (uint64_t)tab[t].n) { fprintf(stderr, \"width mismatch %s\\n\", path); return 2; }\n"
        "    uint64_t *a = malloc(n*8), *exp = malloc(n*8), *ain = malloc(n*8), *z = malloc((n+2)*8);\n"
        "    uint64_t fail = 0;\n"
        "    for (uint64_t c = 0; c < count; c++) {\n"
        "      if (fread(a, 8, n, f) != n || fread(exp, 8, n, f) != n) { fprintf(stderr, \"short case %s\\n\", path); return 2; }\n"
        "      memcpy(ain, a, n*8);\n"
        "      for (uint64_t i = 0; i < n+2; i++) z[i] = GUARD;\n"
        "      tab[t].fn(z, a);\n"
        "      int good = 1;\n"
        "      for (uint64_t i = 0; i < n; i++) if (z[i] != exp[i]) good = 0;\n"
        "      for (uint64_t i = 0; i < n; i++) if (a[i] != ain[i]) good = 0;\n"
        "      if (z[n] != GUARD || z[n+1] != GUARD) good = 0;\n"
        "      if (!good) { if (!fail) fprintf(stderr, \"FAIL %s case=%llu\\n\", tab[t].name, (unsigned long long)c); fail++; }\n"
        "    }\n"
        "    printf(\"%s n=%d cases=%llu ok=%llu\\n\", tab[t].name, tab[t].n, (unsigned long long)count, (unsigned long long)(count-fail));\n"
        "    if (fail) rc = 1;\n"
        "    free(a); free(exp); free(ain); free(z); fclose(f);\n"
        "  }\n"
        "  return rc;\n"
        "}\n"
    )
    harness = workdir / "harness.c"
    harness.write_text("\n".join(lines))
    exe = workdir / "harness"
    objs = [str(out_dir / entry["object"]) for entry in entries]
    subprocess.run(
        ["clang", "-O2", "-o", str(exe), str(harness)] + objs,
        check=True,
    )
    proc = subprocess.run([str(exe), str(workdir)], capture_output=True, text=True)
    sys.stdout.write(proc.stdout)
    sys.stderr.write(proc.stderr)
    stats_by_symbol = {entry["symbol"]: st for entry, st in summary}
    for line in proc.stdout.splitlines():
        for entry in entries:
            if line.startswith(entry["symbol"] + " "):
                st = stats_by_symbol[entry["symbol"]]
                print(
                    f"  x86 {entry['style']} n={entry['n']} random={st['trials']} "
                    f"specials={st['specials']} total={st['cases']} -> {line}"
                )
    return proc.returncode


def render_x86_moduli_lines(specs) -> list:
    lines = []
    for spec in specs:
        lines.append(
            f"let {spec['name']} = new_definition `{spec['name']} = {spec['modulus']}`;;"
        )
    return lines


# ---------------------------------------------------------------------------
# T11.102 (XCII.589): the private montmul (multiply-and-reduce) corpus.
#
# The demont corpus above folds one reduced operand.  This family computes the
# full 2n-limb product ``a*b`` with a schoolbook ``mul``/``umulh`` accumulate,
# then runs the n-round Montgomery reduction of that product in place, and
# finally performs the one-shot correction ``z = t MOD p``.  The invariant is
#
#     B^n * t = a*b + p*q ,      B = 2^64, R = B^n, p = R - C
#
# with ``q = sum_i q_i B^i`` the decoded Montgomery quotient and ``t`` the
# pre-correction value (n low limbs plus a net top bit).  The top bit is the
# accumulated add-carry minus the accumulated subtract-borrow; both are
# individual flag atoms, so the identity is a linear consequence of the decoded
# product/borrow facts (see the XCII.589 rank analysis).
# ---------------------------------------------------------------------------
MONTMUL_WIDTHS = (4, 5, 6, 7, 8, 9)


def build_montmul_instructions(n: int, m: int, C: int):
    """Full 2n-limb product, then n in-place Montgomery rounds, then correct.

    Register map (all caller-saved; no stack is used):

        x0  z (output pointer)      x1  a (input pointer)
        x2  b (input pointer)       x3  C = 2^(64n) - p
        x4  m = C^-1 (mod B)        x5  a_j / borrow / temporary
        x6  b_i                     x7  high word
        x8  low word                x9  carry / cc
        x10 net top (add carry - borrow)
        x11 q_i (Montgomery digit)
        x(12..11+2n)  T[0..2n-1]    (the product / reduction buffer)

    Every mnemonic is one the corpus interpreter (`simulate`) and the s2n ARM
    execution model both decode: `ldr`, `str`, `stp`, `mov`, `movz`, `movk`,
    `orr`, `eor`, `mul`, `umulh`, `adds`, `adcs`, `adc`, `subs`, `sbcs`, `cmp`,
    `csel`, `ret`.
    """

    def t(i: int) -> str:
        return f"x{12 + i}"

    ins = []

    def emit(mnemonic: str, operands: str, note: str = "") -> None:
        ins.append((mnemonic, operands, note))

    # Constants: m via movz/movk, C = 0x100000000 + (2n+1).
    chunks = [(m >> (16 * k)) & 0xFFFF for k in range(4)]
    emit("movz", f"x4, #0x{chunks[0]:x}", "m = C^-1 mod 2^64")
    for k in range(1, 4):
        emit("movk", f"x4, #0x{chunks[k]:x}, lsl #{16 * k}")
    small_C = C - (1 << 32)
    emit("mov", f"x3, #0x{small_C:x}", "C = 2^(64n) - p")
    emit("orr", "x3, x3, #0x100000000")

    # T = 0.
    for i in range(2 * n):
        emit("mov", f"{t(i)}, xzr", "T = 0")

    # Schoolbook product: row i accumulates a*b_i into T[i..i+n].
    for i in range(n):
        emit("ldr", f"x6, [x2, #0x{8 * i:x}]", f"b_{i}")
        emit("mov", "x9, xzr", "carry = 0")
        for j in range(n):
            k = i + j
            emit("ldr", f"x5, [x1, #0x{8 * j:x}]", f"a_{j}")
            emit("mul", f"x8, x5, x6", f"lo of a_{j}*b_{i}")
            emit("umulh", f"x7, x5, x6", f"hi of a_{j}*b_{i}")
            emit("adds", "x8, x8, x9", "lo += carry")
            emit("adcs", "x7, x7, xzr", "hi += CF")
            emit("adds", f"x8, x8, {t(k)}", f"lo += T_{k}")
            emit("adcs", "x7, x7, xzr", "hi += CF")
            emit("mov", f"{t(k)}, x8", f"T_{k} = lo")
            emit("mov", "x9, x7", "carry = hi")
        emit("mov", f"{t(i + n)}, x9", "top carry")

    # n in-place Montgomery rounds.  Round i zeroes word i by subtracting
    # q_i*C and adds q_i at word n+i, i.e. adds q_i*p at word i.
    emit("mov", "x10, xzr", "net top = 0")
    for i in range(n):
        emit("mul", f"x11, {t(i)}, x4", f"q_{i} = T_{i}*m")
        emit("mul", "x8, x11, x3", "lo(q_i*C)")
        emit("umulh", "x7, x11, x3", "hi(q_i*C)")
        emit("subs", f"{t(i)}, {t(i)}, x8", f"T_{i} -= lo (zeroes)")
        emit("sbcs", f"{t(i + 1)}, {t(i + 1)}, x7", "propagate hi")
        for k in range(i + 2, 2 * n):
            emit("sbcs", f"{t(k)}, {t(k)}, xzr", "propagate borrow")
        # Capture the subtraction's terminal borrow (CF == 0) before the add
        # chain overwrites the flags.  CF = 1 - borrow, so the net top update
        # `+= add-carry - borrow` is the linear `+= add-carry + CF - 1`.
        emit("adc", "x5, xzr, xzr", "CF (1 = no borrow)")
        emit("adds", f"{t(n + i)}, {t(n + i)}, x11", "T_{n+i} += q_i")
        for k in range(n + i + 1, 2 * n):
            emit("adcs", f"{t(k)}, {t(k)}, xzr", "propagate carry")
        emit("adc", "x10, x10, xzr", "top += add carry")
        emit("add", "x10, x10, x5", "top += CF")
        emit("sub", "x10, x10, #0x1", "top -= 1")

    # Correction: R = T[n..2n-1]; S = R + C; z = (top|carry) ? S : R.
    # R + C is R - p when the carry fires, which is exactly one conditional
    # subtraction because t < 2p.
    emit("adds", f"{t(0)}, {t(n)}, x3", "S = R + C")
    for k in range(1, n):
        emit("adcs", f"{t(k)}, {t(n + k)}, xzr", "S limb")
    emit("adc", "x9, xzr, xzr", "carry out of R+C")
    emit("orr", "x10, x10, x9", "cond = top | carry")
    emit("sub", "x5, xzr, x10", "mask = -cond")
    for k in range(n):
        emit("and", f"x6, {t(k)}, x5", "S & mask")
        emit("bic", f"x7, {t(n + k)}, x5", "R & ~mask")
        emit("orr", f"{t(n + k)}, x6, x7", "select R or R-p")

    # Store the n result limbs.
    i = 0
    while i + 1 < n:
        off = 8 * i
        mem = "[x0]" if off == 0 else f"[x0, #0x{off:x}]"
        emit("stp", f"{t(n + i)}, {t(n + i + 1)}, {mem}", "result limbs")
        i += 2
    if i < n:
        emit("str", f"{t(n + i)}, [x0, #0x{8 * i:x}]", "result limb (odd width)")

    emit("ret", "")
    return ins


def render_montmul_assembly(spec: dict, ins) -> str:
    n = spec["n"]
    lines = []
    lines.append("// Private synthesised montmul (multiply-and-reduce) corpus.")
    lines.append("// T11.102: generated by tools/dev_corpus_mont.py (do not edit by hand).")
    lines.append("//")
    lines.append(f"// z[0..{n-1}] := a*b * 2^(-{64 * n}) MOD {spec['name']}")
    lines.append(f"// with {spec['name']} = 2^{64 * n} - 0x{spec['C']:x},")
    lines.append(f"// C = 0x{spec['C']:x} (odd), m = C^-1 MOD 2^64 = 0x{spec['m']:x}.")
    lines.append("//")
    lines.append("// ABI: x0 = z, x1 = a, x2 = b.  Full 2n-limb product, n in-place")
    lines.append("// Montgomery rounds, one correction.  No stack is used.")
    lines.append("")
    lines.append(".text")
    lines.append(".balign 4")
    lines.append(f".globl bignum_montmul_dev_n{n}")
    lines.append(f".type bignum_montmul_dev_n{n}, %function")
    lines.append(f"bignum_montmul_dev_n{n}:")
    for mnemonic, operands, note in ins:
        text = f"\t{mnemonic}"
        if operands:
            text += f"\t{operands}"
        if note:
            text += f"\t// {note}"
        lines.append(text)
    lines.append(f".size bignum_montmul_dev_n{n}, .-bignum_montmul_dev_n{n}")
    lines.append("")
    lines.append('.section .note.GNU-stack,"",%progbits')
    lines.append("")
    return "\n".join(lines)


def render_montmul_query(spec: dict, executed: int) -> str:
    n = spec["n"]
    span = 4 * (executed + 1)
    exit_off = 4 * executed
    regs = "X0; " + "; ".join(f"X{i}" for i in range(2, 30))
    return (
        f"`!z x y a b pc.\n"
        f"        nonoverlapping (word pc,0x{span:x}) (z,8 * {n})\n"
        f"        ==> ensures arm\n"
        f"             (\\s. aligned_bytes_loaded s (word pc) bignum_montmul_dev_n{n}_mc /\\\n"
        f"                  read PC s = word pc /\\\n"
        f"                  C_ARGUMENTS [z; x; y] s /\\\n"
        f"                  bignum_from_memory (x,{n}) s = a /\\\n"
        f"                  bignum_from_memory (y,{n}) s = b)\n"
        f"             (\\s. read PC s = word (pc + 0x{exit_off:x}) /\\\n"
        f"                  (a * b <= 2 EXP {64 * n} * {spec['name']}\n"
        f"                   ==> bignum_from_memory (z,{n}) s =\n"
        f"                       (inverse_mod {spec['name']} (2 EXP {64 * n}) * a * b) MOD {spec['name']}))\n"
        f"             (MAYCHANGE [PC; {regs}] ,,\n"
        f"              MAYCHANGE [memory :> bytes(z,8 * {n})] ,,\n"
        f"              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`\n"
    )


def emit_spec_montmul(spec: dict, out_dir: Path, assemble: bool) -> dict:
    n = spec["n"]
    ins = build_montmul_instructions(n, spec["m"], spec["C"])
    executed = len(ins) - 1
    assert ins[-1][0] == "ret"

    source = render_montmul_assembly(spec, ins)
    s_path = out_dir / f"bignum_montmul_dev_n{n}.S"
    s_path.write_text(source)
    query = render_montmul_query(spec, executed)
    q_path = out_dir / f"query_montmul_n{n}.txt"
    q_path.write_text(query)

    entry = {
        "n": n,
        "modulus_name": spec["name"],
        "modulus_decimal": str(spec["modulus"]),
        "modulus_hex": "0x%x" % spec["modulus"],
        "C_decimal": spec["C"],
        "C_hex": "0x%x" % spec["C"],
        "m_decimal": spec["m"],
        "m_hex": "0x%x" % spec["m"],
        "R_decimal": str(spec["R"]),
        "R_hex": "0x%x" % spec["R"],
        "side_condition": f"a * b <= 2 EXP {64 * n} * {spec['name']}",
        "source": s_path.name,
        "source_sha256": sha256_bytes(source.encode()),
        "query": q_path.name,
        "query_sha256": sha256_bytes(query.encode()),
        "theorem": f"BIGNUM_MONTMUL_DEV_N{n}_CORRECT",
        "mc_name": f"bignum_montmul_dev_n{n}_mc",
        "exec_name": f"BIGNUM_MONTMUL_DEV_N{n}_EXEC",
        "instructions_total": len(ins),
        "executed": executed,
        "exit_offset": 4 * executed,
        "code_span": 4 * (executed + 1),
        "source_instruction_histogram": histogram(m for m, _, _ in ins),
    }
    if assemble:
        o_path = out_dir / f"bignum_montmul_dev_n{n}.o"
        subprocess.run(
            ["clang", "--target=aarch64-linux-gnu", "-c", str(s_path), "-o", str(o_path)],
            check=True,
        )
        dis = disassemble(o_path)
        entry["object"] = o_path.name
        entry["object_sha256"] = sha256_file(o_path)
        entry["object_bytes"] = o_path.stat().st_size
        entry["disasm_instruction_count"] = len(dis)
        entry["disasm_histogram"] = histogram(m for m, _ in dis)
        if len(dis) != len(ins):
            raise SystemExit(
                f"montmul n={n}: disassembly has {len(dis)} instructions, source has {len(ins)}"
            )
        if dis[-1][0] != "ret":
            raise SystemExit(f"montmul n={n}: final instruction is {dis[-1][0]!r}, not ret")
    return entry


# ---------------------------------------------------------------------------
# XCII.602: the private madd (a*b + c) corpus, n = 4.
#
# A schoolbook 2n-limb product a*b is accumulated in T[0..2n-1], then the n
# limbs of c are added with a carry chain that propagates into T[n..2n-1] and a
# net top.  z gets the low n limbs, i.e. (a*b + c) MOD 2^(64n).  The point is
# the *accumulator facts*: every row is a `sum`/`carry` real equation of the
# exact shape `DESUM_RULE` rewrites, so the shared machine-word bridge can be
# exercised on a third arithmetic family (neither modular reduction nor a
# Montgomery fold).
# ---------------------------------------------------------------------------
MADD_WIDTHS = (4,)


def build_madd_instructions(n: int):
    """a*b + c over n limbs, result truncated to n limbs.

    Register map (all caller-saved; no stack is used):

        x0  z (output pointer)      x1  a (input pointer)
        x2  b (input pointer)       x3  c (input pointer)
        x4  a_j                     x5  b_i
        x6  product low / c_k       x7  product high
        x8  row carry
        x(16..15+2n)  T[0..2n-1]    x(16+2n)  net top

    Every mnemonic is decoded by the ARM execution model (`ldr`, `stp`, `str`,
    `mov`, `mul`, `umulh`, `adds`, `adcs`, `adc`, `ret`).
    """

    def t(i: int) -> str:
        return f"x{16 + i}"

    top = f"x{16 + 2 * n}"
    ins = []

    def emit(mnemonic: str, operands: str, note: str = "") -> None:
        ins.append((mnemonic, operands, note))

    # T = 0, top = 0.
    for i in range(2 * n):
        emit("mov", f"{t(i)}, xzr", "T = 0")
    emit("mov", f"{top}, xzr", "top = 0")

    # Schoolbook product: row i accumulates a*b_i into T[i..i+n].
    for i in range(n):
        emit("ldr", f"x5, [x2, #0x{8 * i:x}]", f"b_{i}")
        emit("mov", "x8, xzr", "carry = 0")
        for j in range(n):
            k = i + j
            emit("ldr", f"x4, [x1, #0x{8 * j:x}]", f"a_{j}")
            emit("mul", "x6, x4, x5", f"lo of a_{j}*b_{i}")
            emit("umulh", "x7, x4, x5", f"hi of a_{j}*b_{i}")
            emit("adds", "x6, x6, x8", "lo += carry")
            emit("adcs", "x7, x7, xzr", "hi += CF")
            emit("adds", f"x6, x6, {t(k)}", f"lo += T_{k}")
            emit("adcs", "x7, x7, xzr", "hi += CF")
            emit("mov", f"{t(k)}, x6", f"T_{k} = lo")
            emit("mov", "x8, x7", "carry = hi")
        emit("mov", f"{t(i + n)}, x8", "store row carry")

    # Add c with a carry chain across the whole 2n-limb buffer + the top.
    emit("ldr", "x6, [x3, #0x0]", "c_0")
    emit("adds", f"{t(0)}, {t(0)}, x6", "T_0 += c_0")
    for k in range(1, n):
        emit("ldr", f"x6, [x3, #0x{8 * k:x}]", f"c_{k}")
        emit("adcs", f"{t(k)}, {t(k)}, x6", f"T_{k} += c_{k}")
    for k in range(n, 2 * n):
        emit("adcs", f"{t(k)}, {t(k)}, xzr", "propagate carry")
    emit("adc", f"{top}, {top}, xzr", "top += carry")

    # Store the n result limbs.
    i = 0
    while i + 1 < n:
        off = 8 * i
        mem = "[x0]" if off == 0 else f"[x0, #0x{off:x}]"
        emit("stp", f"{t(i)}, {t(i + 1)}, {mem}", "result limbs")
        i += 2
    if i < n:
        emit("str", f"{t(i)}, [x0, #0x{8 * i:x}]", "result limb (odd width)")

    emit("ret", "")
    return ins


def render_madd_assembly(spec: dict, ins) -> str:
    n = spec["n"]
    lines = [
        "// Private synthesised madd (a*b + c) corpus.",
        "// XCII.602: generated by tools/dev_corpus_mont.py (do not edit by hand).",
        "//",
        f"// z[0..{n-1}] := (a*b + c) MOD 2^{64 * n}",
        "//",
        "// ABI: x0 = z, x1 = a, x2 = b, x3 = c.  Full 2n-limb product plus an",
        "// n-limb add with carry propagation.  No stack is used.",
        "",
        ".text",
        ".balign 4",
        f".globl bignum_madd_dev_n{n}",
        f".type bignum_madd_dev_n{n}, %function",
        f"bignum_madd_dev_n{n}:",
    ]
    for mnemonic, operands, note in ins:
        text = f"\t{mnemonic}"
        if operands:
            text += f"\t{operands}"
        if note:
            text += f"\t// {note}"
        lines.append(text)
    lines.append(f".size bignum_madd_dev_n{n}, .-bignum_madd_dev_n{n}")
    lines.append("")
    lines.append('.section .note.GNU-stack,"",%progbits')
    lines.append("")
    return "\n".join(lines)


def render_madd_query(spec: dict, executed: int) -> str:
    n = spec["n"]
    span = 4 * (executed + 1)
    exit_off = 4 * executed
    regs = "X0; " + "; ".join(f"X{i}" for i in range(2, 30))
    return (
        f"`!z x y w a b c pc.\n"
        f"        nonoverlapping (word pc,0x{span:x}) (z,8 * {n})\n"
        f"        ==> ensures arm\n"
        f"             (\\s. aligned_bytes_loaded s (word pc) bignum_madd_dev_n{n}_mc /\\\n"
        f"                  read PC s = word pc /\\\n"
        f"                  C_ARGUMENTS [z; x; y; w] s /\\\n"
        f"                  bignum_from_memory (x,{n}) s = a /\\\n"
        f"                  bignum_from_memory (y,{n}) s = b /\\\n"
        f"                  bignum_from_memory (w,{n}) s = c)\n"
        f"             (\\s. read PC s = word (pc + 0x{exit_off:x}) /\\\n"
        f"                  bignum_from_memory (z,{n}) s = (a * b + c) MOD (2 EXP {64 * n}))\n"
        f"             (MAYCHANGE [PC; {regs}] ,,\n"
        f"              MAYCHANGE [memory :> bytes(z,8 * {n})] ,,\n"
        f"              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`\n"
    )


def emit_spec_madd(spec: dict, out_dir: Path, assemble: bool) -> dict:
    n = spec["n"]
    ins = build_madd_instructions(n)
    executed = len(ins) - 1
    assert ins[-1][0] == "ret"

    source = render_madd_assembly(spec, ins)
    s_path = out_dir / f"bignum_madd_dev_n{n}.S"
    s_path.write_text(source)
    query = render_madd_query(spec, executed)
    q_path = out_dir / f"query_madd_n{n}.txt"
    q_path.write_text(query)

    entry = {
        "n": n,
        "scheme": "a*b + c truncated to n limbs",
        "source": s_path.name,
        "source_sha256": sha256_bytes(source.encode()),
        "query": q_path.name,
        "query_sha256": sha256_bytes(query.encode()),
        "theorem": f"BIGNUM_MADD_DEV_N{n}_CORRECT",
        "mc_name": f"bignum_madd_dev_n{n}_mc",
        "exec_name": f"BIGNUM_MADD_DEV_N{n}_EXEC",
        "instructions_total": len(ins),
        "executed": executed,
        "exit_offset": 4 * executed,
        "code_span": 4 * (executed + 1),
        "source_instruction_histogram": histogram(m for m, _, _ in ins),
    }
    if assemble:
        o_path = out_dir / f"bignum_madd_dev_n{n}.o"
        subprocess.run(
            ["clang", "--target=aarch64-linux-gnu", "-c", str(s_path), "-o", str(o_path)],
            check=True,
        )
        dis = disassemble(o_path)
        entry["object"] = o_path.name
        entry["object_sha256"] = sha256_file(o_path)
        entry["object_bytes"] = o_path.stat().st_size
        entry["disasm_instruction_count"] = len(dis)
        entry["disasm_histogram"] = histogram(m for m, _ in dis)
        if len(dis) != len(ins):
            raise SystemExit(
                f"madd n={n}: disassembly has {len(dis)} instructions, source has {len(ins)}"
            )
        if dis[-1][0] != "ret":
            raise SystemExit(f"madd n={n}: final instruction is {dis[-1][0]!r}, not ret")
    return entry


def selfcheck_madd(entries, out_dir: Path, trials: int) -> int:
    import random

    rng = random.Random(602)
    failures = 0
    for entry in entries:
        n = entry["n"]
        obj = out_dir / entry["object"]
        if not obj.exists():
            raise SystemExit(f"madd selfcheck: {obj} missing; run --assemble first")
        instructions = disassemble(obj)
        modulus = 1 << (64 * n)
        cases = [(0, 0, 0), (1, 1, 1), (modulus - 1, modulus - 1, modulus - 1),
                 (1, modulus - 1, 0), (0, modulus - 1, modulus - 1)]
        while len(cases) < trials:
            cases.append((rng.randrange(0, modulus), rng.randrange(0, modulus),
                          rng.randrange(0, modulus)))
        ok = 0
        for a, b, c in cases:
            got = simulate(instructions, n, a, in_ptr=0x20000, out_ptr=0x10000,
                           b=b, in2_ptr=0x30000, c=c, in3_ptr=0x40000)
            want = (a * b + c) % modulus
            if got == want:
                ok += 1
            else:
                failures += 1
                print(f"madd n={n} MISMATCH a={a:#x} b={b:#x} c={c:#x} got={got:#x} want={want:#x}")
                break
        print(f"madd n={n} instructions={len(instructions)} trials={len(cases)} ok={ok}")
    return 1 if failures else 0


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument(
        "--assemble",
        action="store_true",
        help="run clang and llvm-objdump, recording object digests and counts",
    )
    ap.add_argument(
        "--selfcheck",
        action="store_true",
        help="interpret each assembled object and verify z = a*R^-1 MOD p numerically",
    )
    ap.add_argument(
        "--selfcheck-montmul",
        action="store_true",
        help="interpret the montmul objects and verify z = a*b*R^-1 MOD p numerically",
    )
    ap.add_argument(
        "--selfcheck-madd",
        action="store_true",
        help="interpret the madd objects and verify z = (a*b + c) MOD 2^(64n) numerically",
    )
    ap.add_argument(
        "--trials",
        type=int,
        default=5000,
        help="random inputs per width for --selfcheck (default 5000)",
    )
    ap.add_argument(
        "--out",
        default=str(OUT),
        help="output directory (default: research/dev-corpus/mont)",
    )
    ap.add_argument(
        "--x86-selfcheck",
        action="store_true",
        help="link and execute the x86 objects natively against a MOD reference",
    )
    ap.add_argument(
        "--x86-workdir",
        default=str(HERE.parent / ".bench" / "xcii587"),
        help="scratch directory for the x86 C harness and vectors",
    )
    args = ap.parse_args(argv)

    out_dir = Path(args.out)
    out_dir.mkdir(parents=True, exist_ok=True)

    base_specs = [modulus_constants(n) for n in SPECIAL_WIDTHS_BASE]
    special_specs = [
        special_modulus_constants(n, tag)
        for tag in SPECIAL_VARIANTS
        for n in SPECIAL_WIDTHS
    ]
    manifest = {
        "task": "T11.99.6 (first half) + T11.100.1 special-form extension + T11.102 montmul",
        "scheme": "p256k1-style multiplier fold, one mul/umulh pair per limb",
        "modulus_family": "p_n = 2^(64n) - C_n, C_n = 0x100000000 + (2n+1) (odd)",
        "special_form_family": (
            "p_sf = 2^(64n) - C_sf, C_sf in {2^32+1, 2^32+2^24+1} "
            "(p384-shape sparse shift minus one; p_sf == 2^32-1 mod 2^64)"
        ),
        "montgomery_multiplier": "m_n = C_n^(-1) mod 2^64 = -p_n^(-1) mod 2^64",
        "factor": "R_n = 2^(64n); gcd(R_n, p_n) = 1 because p_n is odd",
        "widths": [],
        "special_form": [],
    }

    for spec in base_specs:
        entry = emit_spec(spec, out_dir, args.assemble, prefix="bignum_demont_dev",
                          query_prefix="query_dev")
        manifest["widths"].append(entry)
    for spec in special_specs:
        tag = spec["variant"]
        entry = emit_spec(spec, out_dir, args.assemble,
                          prefix=f"bignum_demont_sf{tag}",
                          query_prefix=f"query_sf{tag}")
        manifest["special_form"].append(entry)

    # T11.101 (XCII.587): the x86_64 counterpart.  Always assembled, because the
    # execution self-check links the objects directly.
    x86_special_specs = [x86_special_constants(n) for n in X86_WIDTHS]
    x86_entries = []
    for n in X86_WIDTHS:
        general = modulus_constants(n)
        for style in ("lg", "adx"):
            symbol = f"bignum_demont_x86_{style}_n{n}"
            x86_entries.append(
                emit_spec_x86(
                    general,
                    style,
                    symbol,
                    out_dir,
                    f"query_x86_{style}",
                )
            )
        sf = x86_special_constants(n)
        symbol = f"bignum_demont_x86_sf_n{n}"
        x86_entries.append(emit_spec_x86(sf, "sf", symbol, out_dir, "query_x86_sf"))
    manifest["x86"] = {
        "abi": "System V AMD64: rdi = z, rsi = a (void f(uint64_t*, const uint64_t*))",
        "styles": {
            "lg": "legacy telescoping multiplier fold: imul/mul/sub/sbb/neg",
            "adx": "same fold with mulx and an adcx borrow chain (single carry)",
            "sf": "p384-shaped special-form bulk fold: mov/shl/add quotient triple, mulx/adc/sub/sbb",
        },
        "x86_general_family": "p_n = 2^(64n) - (0x100000000 + 2n + 1) (reuses p_dev_n{n})",
        "x86_special_family": "p = 2^(64n) - (2^128 + 2^96 - 2^32 + 1), m = 2^32 + 1",
        "routines": x86_entries,
    }

    # T11.102 (XCII.589): the montmul (multiply-and-reduce) family.  Always
    # assembled so the numeric self-check can interpret the objects.
    montmul_entries = []
    for n in MONTMUL_WIDTHS:
        montmul_entries.append(emit_spec_montmul(modulus_constants(n), out_dir, True))
    manifest["montmul"] = {
        "abi": "x0 = z, x1 = a, x2 = b",
        "scheme": (
            "full 2n-limb schoolbook product, then n in-place Montgomery rounds "
            "(subtract q_i*C at word i, add q_i at word n+i), then one correction"
        ),
        "invariant": "B^n * t = a*b + p*q (B = 2^64, t pre-correction, q quotient)",
        "side_condition": "a * b <= 2^(64n) * p",
        "widths": montmul_entries,
    }

    # XCII.602: the private madd (a*b + c) family, always assembled so the
    # numeric self-check can interpret the objects.
    madd_entries = []
    for n in MADD_WIDTHS:
        madd_entries.append(emit_spec_madd({"n": n}, out_dir, True))
    manifest["madd"] = {
        "abi": "x0 = z, x1 = a, x2 = b, x3 = c",
        "scheme": "schoolbook 2n-limb product, then an n-limb add of c with carry propagation; z is the low n limbs",
        "specification": "bignum_from_memory (z,n) = (a*b + c) MOD 2^(64n)",
        "widths": madd_entries,
    }

    (out_dir / "dev_moduli.ml").write_text(
        render_dev_moduli(base_specs + special_specs + x86_special_specs)
    )
    manifest_path = out_dir / "manifest.json"
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n")

    # A compact, deterministic table for the receipt.
    print("n  modulus              C            m                  instr  exec  exit  span")
    for e in manifest["widths"] + manifest["special_form"]:
        print(
            "%d  %-20s 0x%-10x 0x%016x  %5d  %4d  0x%02x  0x%02x"
            % (
                e["n"],
                e["modulus_name"],
                e["C_decimal"],
                e["m_decimal"],
                e["instructions_total"],
                e["executed"],
                e["exit_offset"],
                e["code_span"],
            )
        )
    print(f"wrote {manifest_path}")
    print("x86  style  modulus              C                  m                   instr  exec  exit  span")
    for e in x86_entries:
        print(
            "%d    %-4s   %-20s 0x%-16x 0x%016x  %5d  %4d  0x%03x 0x%03x"
            % (
                e["n"],
                e["style"],
                e["modulus_name"],
                e["C_decimal"],
                e["m_decimal"],
                e["instructions_total"],
                e["executed"],
                e["exit_offset"],
                e["code_span"],
            )
        )
    print("n  montmul modulus       C            m                  instr  exec  exit  span")
    for e in montmul_entries:
        print(
            "%d  %-20s 0x%-10x 0x%016x  %5d  %4d  0x%02x  0x%02x"
            % (
                e["n"],
                e["modulus_name"],
                e["C_decimal"],
                e["m_decimal"],
                e["instructions_total"],
                e["executed"],
                e["exit_offset"],
                e["code_span"],
            )
        )
    print("n  madd    instr  exec  exit  span")
    for e in madd_entries:
        print(
            "%d         %5d  %4d  0x%02x  0x%02x"
            % (e["n"], e["instructions_total"], e["executed"],
               e["exit_offset"], e["code_span"])
        )
    if args.selfcheck:
        return selfcheck(base_specs + special_specs, out_dir, args.trials)
    if args.selfcheck_montmul:
        return selfcheck_montmul(montmul_entries, out_dir, args.trials)
    if args.selfcheck_madd:
        return selfcheck_madd(madd_entries, out_dir, args.trials)
    if args.x86_selfcheck:
        return x86_selfcheck(x86_entries, out_dir, Path(args.x86_workdir), args.trials)
    return 0


def emit_spec(spec: dict, out_dir: Path, assemble: bool, prefix: str, query_prefix: str) -> dict:
    """Write one routine's source/query/manifest entry (optionally assembling)."""
    n = spec["n"]
    ins = build_instructions(n, spec["m"], spec["small_C"])
    executed = len(ins) - 1  # the final `ret` is the stop boundary
    assert ins[-1][0] == "ret"

    source = render_assembly(spec, ins)
    s_path = out_dir / f"{prefix}_n{n}.S"
    s_path.write_text(source)

    query = render_query(spec, executed)
    q_path = out_dir / f"{query_prefix}_n{n}.txt"
    q_path.write_text(query)

    theorem_suffix = spec["name"].upper()
    entry = {
        "n": n,
        "modulus_name": spec["name"],
        "modulus_decimal": str(spec["modulus"]),
        "modulus_hex": "0x%x" % spec["modulus"],
        "C_decimal": spec["C"],
        "C_hex": "0x%x" % spec["C"],
        "m_decimal": spec["m"],
        "m_hex": "0x%x" % spec["m"],
        "R_decimal": str(spec["R"]),
        "R_hex": "0x%x" % spec["R"],
        "odd_modulus": spec["modulus"] % 2 == 1,
        "m_times_C_mod_2_64": (spec["m"] * spec["C"]) & MASK64,
        "p_times_m_mod_2_64": (spec["modulus"] * spec["m"]) & MASK64,
        "source": s_path.name,
        "source_sha256": sha256_bytes(source.encode()),
        "query": q_path.name,
        "query_sha256": sha256_bytes(query.encode()),
        "theorem": f"{theorem_suffix}_CORRECT",
        "mc_name": f"{prefix}_n{n}_mc",
        "exec_name": f"{theorem_suffix}_EXEC",
        "instructions_total": len(ins),
        "executed": executed,
        "exit_offset": 4 * executed,
        "code_span": 4 * (executed + 1),
        "source_instruction_histogram": histogram(m for m, _, _ in ins),
    }
    if "variant" in spec:
        entry["variant"] = spec["variant"]

    if assemble:
        o_path = out_dir / f"{prefix}_n{n}.o"
        subprocess.run(
            ["clang", "--target=aarch64-linux-gnu", "-c", str(s_path), "-o", str(o_path)],
            check=True,
        )
        dis = disassemble(o_path)
        entry["object"] = o_path.name
        entry["object_sha256"] = sha256_file(o_path)
        entry["object_bytes"] = o_path.stat().st_size
        entry["disasm_instruction_count"] = len(dis)
        entry["disasm_histogram"] = histogram(m for m, _ in dis)
        if len(dis) != len(ins):
            raise SystemExit(
                f"n={n}: disassembly has {len(dis)} instructions, source has {len(ins)}"
            )
        if dis[-1][0] != "ret":
            raise SystemExit(f"n={n}: final instruction is {dis[-1][0]!r}, not ret")
    return entry


def histogram(items):
    counts = {}
    for item in items:
        counts[item] = counts.get(item, 0) + 1
    return dict(sorted(counts.items()))


# ---------------------------------------------------------------------------
# Numeric self-check: interpret the assembled object's own disassembly.
# ---------------------------------------------------------------------------


def split_operands(text: str):
    """Split an operand list on commas that are not inside brackets."""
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


def parse_imm(tok: str) -> int:
    tok = tok.strip()
    if tok.startswith("#"):
        tok = tok[1:]
    return int(tok, 0)


def parse_mem(tok: str):
    """Parse ``[xN]`` or ``[xN, #imm]`` into (base_register, offset)."""
    tok = tok.strip()
    assert tok.startswith("[") and tok.endswith("]"), tok
    inner = tok[1:-1]
    pieces = [p.strip() for p in inner.split(",")]
    base = pieces[0]
    off = 0
    if len(pieces) > 1:
        off = parse_imm(pieces[1])
    return base, off


def simulate(instructions, n: int, a: int, in_ptr: int, out_ptr: int, b=None, in2_ptr=None, c=None, in3_ptr=None) -> int:
    """Run one input through the decoded instruction list; return the output.

    ``b``/``in2_ptr`` are supplied for the two-operand montmul family and
    ``c``/``in3_ptr`` for the private madd family; the demont caller leaves
    them at their defaults.
    """
    mask = MASK64
    regs = {f"x{i}": 0 for i in range(31)}
    regs["x0"] = out_ptr
    regs["x1"] = in_ptr
    if in2_ptr is not None:
        regs["x2"] = in2_ptr
    if in3_ptr is not None:
        regs["x3"] = in3_ptr
    mem = {}
    for i in range(n):
        mem[in_ptr + 8 * i] = (a >> (64 * i)) & mask
    if b is not None and in2_ptr is not None:
        for i in range(n):
            mem[in2_ptr + 8 * i] = (b >> (64 * i)) & mask
    if c is not None and in3_ptr is not None:
        for i in range(n):
            mem[in3_ptr + 8 * i] = (c >> (64 * i)) & mask

    # ARM condition flags.  C = 1 means "no borrow" for a subtract.
    flags = {"N": 0, "Z": 0, "C": 1, "V": 0}

    def get(reg):
        if reg == "xzr":
            return 0
        return regs[reg]

    def setreg(reg, value):
        if reg != "xzr":
            regs[reg] = value & mask

    def set_flags_add(lhs, rhs, cin):
        full = lhs + rhs + cin
        res = full & mask
        flags["C"] = 1 if full >> 64 else 0
        flags["N"] = (res >> 63) & 1
        flags["Z"] = 1 if res == 0 else 0
        flags["V"] = 1 if ((~(lhs ^ rhs) & (lhs ^ res)) >> 63) & 1 else 0
        return res

    def set_flags_sub(lhs, rhs, bin_):
        full = lhs - rhs - bin_
        res = full & mask
        flags["C"] = 1 if lhs >= rhs + bin_ else 0
        flags["N"] = (res >> 63) & 1
        flags["Z"] = 1 if res == 0 else 0
        flags["V"] = 1 if (((lhs ^ rhs) & (lhs ^ res)) >> 63) & 1 else 0
        return res

    def cond_holds(cond):
        N, Z, C, V = flags["N"], flags["Z"], flags["C"], flags["V"]
        return {
            "eq": Z == 1, "ne": Z == 0,
            "cs": C == 1, "cc": C == 0, "hs": C == 1, "lo": C == 0,
            "mi": N == 1, "pl": N == 0,
            "vs": V == 1, "vc": V == 0,
            "hi": C == 1 and Z == 0, "ls": C == 0 or Z == 1,
            "ge": N == V, "lt": N != V,
            "gt": Z == 0 and N == V, "le": Z == 1 or N != V,
        }[cond]

    for mnemonic, operand_text in instructions:
        ops = split_operands(operand_text)
        if mnemonic == "ret":
            break
        if mnemonic == "ldp":
            base, off = parse_mem(ops[2])
            base_val = get(base)
            setreg(ops[0], mem.get(base_val + off, 0))
            setreg(ops[1], mem.get(base_val + off + 8, 0))
        elif mnemonic == "ldr":
            base, off = parse_mem(ops[1])
            setreg(ops[0], mem.get(get(base) + off, 0))
        elif mnemonic == "stp":
            base, off = parse_mem(ops[2])
            base_val = get(base)
            mem[base_val + off] = get(ops[0])
            mem[base_val + off + 8] = get(ops[1])
        elif mnemonic == "str":
            base, off = parse_mem(ops[1])
            mem[get(base) + off] = get(ops[0])
        elif mnemonic in ("mov", "movz"):
            src = ops[1]
            if src.startswith("x") or src.startswith("w"):
                setreg(ops[0], get(src))
            else:
                setreg(ops[0], parse_imm(src))
        elif mnemonic == "movk":
            shift = 0
            if len(ops) > 2 and ops[2].startswith("lsl"):
                shift = parse_imm(ops[2].split()[1])
            cur = get(ops[0])
            imm = parse_imm(ops[1]) & 0xFFFF
            setreg(ops[0], (cur & ~(0xFFFF << shift)) | (imm << shift))
        elif mnemonic == "orr":
            src = ops[2]
            rhs = get(src) if (src.startswith("x") or src.startswith("w")) else parse_imm(src)
            setreg(ops[0], get(ops[1]) | rhs)
        elif mnemonic == "mul":
            setreg(ops[0], get(ops[1]) * get(ops[2]))
        elif mnemonic == "umulh":
            setreg(ops[0], (get(ops[1]) * get(ops[2])) >> 64)
        elif mnemonic == "eor":
            src = ops[2]
            rhs = get(src) if (src.startswith("x") or src.startswith("w")) else parse_imm(src)
            setreg(ops[0], get(ops[1]) ^ rhs)
        elif mnemonic == "neg":
            setreg(ops[0], (-get(ops[1])) & mask)
        elif mnemonic == "and":
            setreg(ops[0], get(ops[1]) & get(ops[2]))
        elif mnemonic == "bic":
            setreg(ops[0], get(ops[1]) & (~get(ops[2]) & mask))
        elif mnemonic == "adds":
            setreg(ops[0], set_flags_add(get(ops[1]), get(ops[2]), 0))
        elif mnemonic == "adcs":
            setreg(ops[0], set_flags_add(get(ops[1]), get(ops[2]), 1 if flags["C"] else 0))
        elif mnemonic == "adc":
            setreg(ops[0], (get(ops[1]) + get(ops[2]) + (1 if flags["C"] else 0)) & mask)
        elif mnemonic == "add":
            src = ops[2]
            rhs = get(src) if (src.startswith("x") or src.startswith("w")) else parse_imm(src)
            setreg(ops[0], (get(ops[1]) + rhs) & mask)
        elif mnemonic == "sub":
            src = ops[2]
            rhs = get(src) if (src.startswith("x") or src.startswith("w")) else parse_imm(src)
            setreg(ops[0], (get(ops[1]) - rhs) & mask)
        elif mnemonic == "cmp":
            set_flags_sub(get(ops[0]), parse_imm(ops[1]), 0)
        elif mnemonic == "csel":
            chosen = get(ops[1]) if cond_holds(ops[3]) else get(ops[2])
            setreg(ops[0], chosen)
        elif mnemonic in ("subs", "sbcs", "sbc"):
            borrow_in = 0 if mnemonic == "subs" else (0 if flags["C"] else 1)
            res = set_flags_sub(get(ops[1]), get(ops[2]), borrow_in)
            if mnemonic == "sbc":
                # Non-flag-setting form: the C flag is an input, not rewritten.
                res = (get(ops[1]) - get(ops[2]) - borrow_in) & mask
            setreg(ops[0], res)
        else:
            raise SystemExit(f"selfcheck: unsupported instruction {mnemonic!r}")

    return sum(mem.get(out_ptr + 8 * i, 0) << (64 * i) for i in range(n))


def selfcheck_montmul(entries, out_dir: Path, trials: int) -> int:
    import random

    rng = random.Random(589)  # deterministic
    failures = 0
    for entry in entries:
        n = entry["n"]
        obj = out_dir / entry["object"]
        if not obj.exists():
            raise SystemExit(f"montmul selfcheck: {obj} missing; run --assemble first")
        instructions = disassemble(obj)
        p = int(entry["modulus_decimal"])
        R = 1 << (64 * n)
        rinv = pow(R, -1, p)
        ok = 0
        cases = []
        # Boundary cases first (they are the ones that expose a borrow/select
        # defect): 0, 1, p-1, R-1, and small products.
        p_low = 1
        for a, b in [
            (0, 0), (1, 1), (1, 2), (2, 1), (1, p - 1), (p - 1, 1),
            (p - 1, p - 1), (R - 1, 1), (1, R - 1), (p - 1, p - 2),
        ]:
            if a * b <= R * p:
                cases.append((a, b))
        while len(cases) < trials:
            a = rng.randrange(0, R)
            bmax = min(R - 1, (R * p) // max(a, 1)) if a else R - 1
            cases.append((a, rng.randrange(0, bmax + 1)))
        for a, b in cases:
            got = simulate(instructions, n, a, in_ptr=0x20000, out_ptr=0x10000,
                           b=b, in2_ptr=0x30000)
            want = (a * b * rinv) % p
            if got == want:
                ok += 1
            else:
                failures += 1
                print(f"montmul n={n} MISMATCH a={a:#x} b={b:#x} got={got:#x} want={want:#x}")
                break
        print(f"montmul n={n} instructions={len(instructions)} trials={len(cases)} ok={ok}")
    return 1 if failures else 0


def selfcheck(specs, out_dir: Path, trials: int) -> int:
    import random

    rng = random.Random(581)  # deterministic
    failures = 0
    for spec in specs:
        n = spec["n"]
        if spec["name"].startswith("p_dev_sf"):
            prefix = f"bignum_demont_sf{spec['variant']}"
        else:
            prefix = "bignum_demont_dev"
        obj = out_dir / f"{prefix}_n{n}.o"
        if not obj.exists():
            raise SystemExit(f"selfcheck: {obj} missing; run --assemble first")
        instructions = disassemble(obj)
        p = spec["modulus"]
        rinv = pow(spec["R"], -1, p)
        ok = 0
        for _ in range(trials):
            a = rng.randrange(0, p)
            got = simulate(instructions, n, a, in_ptr=0x20000, out_ptr=0x10000)
            want = (a * rinv) % p
            if got == want:
                ok += 1
            else:
                failures += 1
                print(f"n={n} MISMATCH a={a:#x} got={got:#x} want={want:#x}")
                break
        print(f"n={n} instructions={len(instructions)} trials={trials} ok={ok}")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
