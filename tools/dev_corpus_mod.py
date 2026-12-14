#!/usr/bin/env python3
"""Private synthesised *digit-serial variable-length `mod`* development corpus.

XCII.598.  The shipped variable-length reductions

    extern void bignum_mod_n256(uint64_t z[static 4], uint64_t k,
                                const uint64_t *x);

are *digit-serial*: after one initial conditional subtraction of the top
field-width digits they loop over the remaining input digits and rewrite the
result registers.  The fixed-width one-shot close in `emit.rs` cannot describe
that, because the stored words come from the loop rather than from the initial
restore.  This generator builds a private family of routines with exactly that
shape so the loop invariant can be derived and discharged off the benchmark.

Routine (System V, x86-64)::

        void f(uint64_t *z, uint64_t k, const uint64_t *x);

with the private odd modulus ``n = B^L - C`` (``B = 2^64``, ``C in {1, 3}``).
Because ``B^L == C (mod n)`` a digit-serial reduction is

    m_0 = (x DIV B^(k-L)) MOD n                       (top L digits)
    m_{j+1} = (m_j * B + x[k-L-1-j]) MOD n            (one digit at a time)
    z = x MOD n                                       (after k-L digits)

so at the loop head with ``c`` digits left the stored limbs equal
``(x DIV B^c) MOD n``.  The per-digit body shifts the accumulator, folds the
shifted-out top limb ``t`` as ``t*C`` (``B^L == C``), folds the fold's own
carry ``h`` as ``h*C``, and then performs one mask-restored conditional
subtraction of ``n``.  That is the benchmark's ``carry chain + mask restore``
idiom with the *whole* result produced inside the loop.

The script is deterministic and uses only the Python standard library.  It
writes the ``.S`` sources, the HOL queries, the modulus module and the manifest;
``--selfcheck`` assembles each object, links a native x86-64 harness and checks
5000 vectors per routine (input lengths below, at and above the field width).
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
HERE = Path(__file__).resolve().parent
OUT = HERE.parent / "research" / "dev-corpus" / "mod"

# Field widths (limb counts) of the private modulus.  Three widths keep the
# corpus table small while spanning the same 4/6/8 shape as the benchmark
# variable-length reductions.
WIDTHS = (4, 6, 8)
# ``n = B^L - C`` with C odd.  C = 1 is the all-ones modulus B^L-1; C = 3 is
# the smallest non-unit fold and forces a real ``t*C`` multiply in the body.
C_VARIANTS = (1, 3)


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    return sha256_bytes(path.read_bytes())


def modulus_constants(n: int, C: int) -> dict:
    p = (1 << (64 * n)) - C
    if p % 2 != 1:
        raise SystemExit("internal: private modulus must be odd")
    name = f"n_dev_c{C}_n{n}"
    return {
        "n": n,
        "C": C,
        "name": name,
        "modulus": p,
        "B": 1 << (64 * n),
    }


def register_file(n: int) -> dict:
    """The accumulator limbs and the scratch registers.

    The first ``n`` entries of ``pool`` are the accumulator, low limb first.
    Every register used is caller- or callee-saved per the System V ABI and is
    pushed/popped when used, exactly like the shipped ``bignum_mod_n256.S``.
    """
    pool = ["r8", "r9", "r10", "r11", "rbx", "r12", "r13", "r14"]
    if n > len(pool):
        raise SystemExit("internal: accumulator pool too small")
    return {
        "m": pool[:n],
        "t": "r15",  # shifted-out top limb
        "hi": "rbp",  # carry out of the t*C fold
        "tmp": "rax",
        "tmp2": "rdx",
        "xp": "rcx",  # input pointer (rdx is reused by mul)
        "callee": [r for r in ("rbx", "rbp", "r12", "r13", "r14", "r15")],
    }


def build_instructions(n: int, C: int):
    """Return the ordered instruction list (mnemonic, operands, note)."""
    regs = register_file(n)
    m = regs["m"]
    t = regs["t"]
    hi = regs["hi"]
    tmp = regs["tmp"]
    tmp2 = regs["tmp2"]
    xp = regs["xp"]

    ins = []

    def emit(mnemonic: str, operands: str, note: str = "") -> None:
        ins.append((mnemonic, operands, note))

    emit("endbr64", "", "CET landing pad (trimmed from the code constant)")
    for r in regs["callee"]:
        emit("push", r)

    # x is in rdx; hold it in rcx so rdx is free for the multiply.  The
    # move sits after the recognised argument-adjust prefix so the decoded
    # routine begins with the same `cmp; jb; sub rsi` prologue as the shipped
    # variable-length reductions; the short path sets rcx itself.
    emit("cmp", f"rsi, {n}", "input length vs field width")
    emit("jb", "Lshort", "too short for the full reduction")
    emit("sub", f"rsi, {n}", "trim to the remaining digit count")
    emit("mov", f"{xp}, rdx", "input pointer")

    # ---- load the top n digits -------------------------------------------
    for i in range(n):
        off = 8 * i
        mem = f"[{xp}+8*rsi]" if off == 0 else f"[{xp}+8*rsi+0x{off:x}]"
        emit("mov", f"{m[i]}, {mem}", f"top digit {i}")

    # ---- initial conditional subtraction (top digits < B^n = n + C) ------
    # m := m + C; carry iff m >= n; subtract the masked C to restore.
    emit("add", f"{m[0]}, {C}", "m += C (B^n - n)")
    for i in range(1, n):
        emit("adc", f"{m[i]}, 0", "carry")
    emit("sbb", f"{hi}, {hi}", "mask = -carry")
    emit("not", hi, "")
    emit("and", f"{hi}, {C}", "C iff m < n")
    emit("sub", f"{m[0]}, {hi}", "restore")
    for i in range(1, n):
        emit("sbb", f"{m[i]}, 0", "restore borrow")

    # ---- the digit-serial loop -------------------------------------------
    emit("test", "rsi, rsi", "remaining digits")
    emit("jz", "Lwriteback", "no digits left")
    emit("Lloop:", "", "loop head")
    emit("mov", f"{t}, {m[n - 1]}", "t = shifted-out top limb")
    for i in range(n - 1, 0, -1):
        emit("mov", f"{m[i]}, {m[i - 1]}", "accumulator <<= 64")
    emit("mov", f"{m[0]}, [{xp}+8*rsi-0x8]", "next digit")
    emit("xor", f"{hi}, {hi}", "clear the fold carry")
    if C == 1:
        emit("add", f"{m[0]}, {t}", "fold t*C = t")
    else:
        emit("mov", f"{tmp}, {t}", "t")
        emit("mov", f"{tmp2}, {C}", "C")
        emit("mul", tmp2, "rdx:rax = t*C")
        emit("add", f"{m[0]}, {tmp}", "fold low(t*C)")
        emit("adc", f"{m[1]}, {tmp2}", "fold high(t*C)")
    start = 1 if C == 1 else 2
    for i in range(start, n):
        emit("adc", f"{m[i]}, 0", "carry")
    emit("adc", f"{hi}, 0", "fold carry h")
    # Absorb h*C; h is 0 or 1 and the fold bound makes this non-wrapping.
    if C == 1:
        emit("add", f"{m[0]}, {hi}", "h*C = h")
    else:
        emit("mov", f"{tmp}, {hi}", "h")
        emit("imul", f"{tmp}, {tmp}, {C}", "h*C")
        emit("add", f"{m[0]}, {tmp}", "absorb h*C")
    for i in range(1, n):
        emit("adc", f"{m[i]}, 0", "carry")
    # Mask-restored conditional subtraction of n = B^n - C.
    emit("add", f"{m[0]}, {C}", "w + C")
    for i in range(1, n):
        emit("adc", f"{m[i]}, 0", "carry")
    emit("sbb", f"{hi}, {hi}", "mask = -carry")
    emit("not", hi, "")
    emit("and", f"{hi}, {C}", "C iff w < n")
    emit("sub", f"{m[0]}, {hi}", "restore")
    for i in range(1, n):
        emit("sbb", f"{m[i]}, 0", "restore borrow")
    emit("dec", "rsi", "one fewer digit")
    emit("jnz", "Lloop", "")
    emit("jmp", "Lwriteback", "loop exhausted")

    # ---- short-input copy path -------------------------------------------
    emit("Lshort:", "", "k < field width")
    emit("mov", f"{xp}, rdx", "input pointer")
    for r in m:
        emit("xor", f"{r}, {r}", "")
    for i in range(n - 1):
        emit("test", "rsi, rsi", "")
        emit("jz", "Lwriteback", "")
        off = 8 * i
        mem = f"[{xp}]" if off == 0 else f"[{xp}+0x{off:x}]"
        emit("mov", f"{m[i]}, {mem}", f"digit {i}")
        emit("dec", "rsi", "")
    emit("jmp", "Lwriteback", "")

    # ---- store the n result limbs ----------------------------------------
    emit("Lwriteback:", "", "writeback")
    for i in range(n):
        off = 8 * i
        mem = "[rdi]" if off == 0 else f"[rdi+0x{off:x}]"
        emit("mov", f"{mem}, {m[i]}", f"result limb {i}")
    for r in reversed(regs["callee"]):
        emit("pop", r)
    emit("ret", "")
    return ins


def render_assembly(symbol: str, spec: dict, ins) -> str:
    n = spec["n"]
    C = spec["C"]
    lines = []
    lines.append("// Private synthesised digit-serial variable-length mod corpus.")
    lines.append("// XCII.598: generated by tools/dev_corpus_mod.py (do not edit by hand).")
    lines.append("//")
    lines.append(f"// z[0..{n-1}] := x MOD {spec['name']}")
    lines.append(f"// with {spec['name']} = 2^{64 * n} - {C}, B^L == {C} (mod n).")
    lines.append("//")
    lines.append("// ABI (System V): rdi = z, rsi = k, rdx = x.")
    lines.append("// x has k 64-bit limbs; k may be below, at or above the field width.")
    lines.append("")
    lines.append(".intel_syntax noprefix")
    lines.append(".text")
    lines.append(".balign 16")
    lines.append(f".globl {symbol}")
    lines.append(f".type {symbol}, @function")
    lines.append(f"{symbol}:")
    for mnemonic, operands, note in ins:
        if mnemonic.endswith(":"):
            lines.append(f"{mnemonic}")
            continue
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


def render_query(spec: dict, symbol: str, entry: int, span: int, end: int) -> str:
    n = spec["n"]
    return (
        f"`!z k x n pc.\n"
        f"        nonoverlapping (word pc,0x{span:x}) (z,8 * {n})\n"
        f"        ==> ensures x86\n"
        f"             (\\s. bytes_loaded s (word pc) (BUTLAST {symbol}_tmc) /\\\n"
        f"                  read RIP s = word (pc + 0x{entry:x}) /\\\n"
        f"                  C_ARGUMENTS [z; k; x] s /\\\n"
        f"                  bignum_from_memory (x,val k) s = n)\n"
        f"             (\\s. read RIP s = word (pc + 0x{end:x}) /\\\n"
        f"                  bignum_from_memory (z,{n}) s = n MOD {spec['name']})\n"
        f"             (MAYCHANGE [RIP; RAX; RBX; RCX; RDX; RSI; RDI; RBP; R8; R9; R10; R11;\n"
        f"                         R12; R13; R14; R15] ,,\n"
        f"              MAYCHANGE [memory :> bytes(z,8 * {n})] ,,\n"
        f"              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`\n"
    )


def disassemble(path: Path):
    out = subprocess.run(
        ["llvm-objdump", "-d", "--x86-asm-syntax=intel", str(path)],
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
        operands = m.group(4).strip()
        if "//" in operands:
            operands = operands.split("//", 1)[0].strip()
        decoded.append(
            {
                "address": int(m.group(1), 16),
                "bytes": len(m.group(2).split()),
                "mnemonic": m.group(3),
                "operands": operands,
                "label": m.group(4).strip() if m.group(3) not in ("",) else "",
            }
        )
    return decoded


def layout(decoded) -> dict:
    """The trimmed entry/stop offsets, mirroring `x86_layout` in emit.rs."""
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
        raise SystemExit("x86: no ret")
    first_epi = ret_index
    j = ret_index - 1
    while j >= first_core and decoded[j]["mnemonic"] in ("pop", "leave", "nop"):
        first_epi = j
        j -= 1
    trim = decoded[0]["bytes"]
    return {
        "entry": push_bytes,
        "end": decoded[first_epi]["address"] - trim,
        "span": decoded[-1]["address"] + decoded[-1]["bytes"] - trim,
        "executed": first_epi - first_core,
        "first_core": first_core,
        "first_epi": first_epi,
    }


def emit_spec(spec: dict, out_dir: Path) -> dict:
    n = spec["n"]
    C = spec["C"]
    symbol = f"bignum_mod_varlen_dev_c{C}_n{n}"
    ins = build_instructions(n, C)
    source = render_assembly(symbol, spec, ins)
    s_path = out_dir / f"{symbol}.S"
    s_path.write_text(source)
    o_path = out_dir / f"{symbol}.o"
    subprocess.run(
        ["clang", "--target=x86_64-linux-gnu", "-c", str(s_path), "-o", str(o_path)],
        check=True,
    )
    decoded = disassemble(o_path)
    if decoded[-1]["mnemonic"] != "ret":
        raise SystemExit(f"{symbol}: final instruction is not ret")
    lay = layout(decoded)
    query = render_query(spec, symbol, lay["entry"], lay["span"], lay["end"])
    q_path = out_dir / f"query_{symbol}.txt"
    q_path.write_text(query)
    theorem = f"{symbol.upper()}_CORRECT"
    return {
        "n": n,
        "C": C,
        "symbol": symbol,
        "modulus_name": spec["name"],
        "modulus_decimal": str(spec["modulus"]),
        "modulus_hex": "0x%x" % spec["modulus"],
        "B": str(spec["B"]),
        "source": s_path.name,
        "source_sha256": sha256_bytes(source.encode()),
        "query": q_path.name,
        "query_sha256": sha256_bytes(query.encode()),
        "object": o_path.name,
        "object_sha256": sha256_file(o_path),
        "object_bytes": o_path.stat().st_size,
        "theorem": theorem,
        "exec_name": theorem[:-len("_CORRECT")] + "_EXEC",
        "mc_name": f"{symbol}_mc",
        "code_entry": lay["entry"],
        "exit_offset": lay["end"],
        "code_span": lay["span"],
        "executed": lay["executed"],
        "instruction_count": len(ins),
        "disasm_instruction_count": len(decoded),
    }


def render_moduli(specs) -> str:
    lines = [
        "(* XCII.598 private digit-serial mod corpus moduli.",
        "   n = 2^(64L) - C (C odd), so B^L == C (mod n). *)",
        "open Hol_lib;;",
        "open X25_prelude_x86;;",
        "open X25_bridge;;",
        "",
    ]
    for spec in specs:
        lines.append(
            f"let {spec['name']} = new_definition `{spec['name']} = {spec['modulus']}`;;"
        )
    lines.append("")
    lines.append(
        "(* The digit recurrence for the corpus body, parameterised by the\n"
        "   decoded B and C and the body's fold equations.  If E = B EXP L,\n"
        "   m * B + d = tlo + thi * E, tlo + thi * C = w + h * E, and\n"
        "   w2 = w + h * C, then (m*B+d) MOD (E-C) = w2 MOD (E-C). *)\n"
        "let DEV_DIGIT_RECURRENCE = prove(\n"
        "  `!B L C m d tlo thi h w w2.\n"
        "      m * B + d = tlo + thi * (B EXP L) /\\\n"
        "      tlo + thi * C = w + h * (B EXP L) /\\\n"
        "      w2 = w + h * C /\\\n"
        "      C <= B EXP L\n"
        "      ==> (m * B + d) MOD ((B EXP L) - C) =\n"
        "          w2 MOD ((B EXP L) - C)`,\n"
        "  REPEAT GEN_TAC THEN STRIP_TAC THEN\n"
        "  SUBGOAL_THEN\n"
        "    `(m * B + d) + (thi + h) * C = w2 + (thi + h) * (B EXP L)`\n"
        "    ASSUME_TAC THENL\n"
        "   [REWRITE_TAC[RIGHT_ADD_DISTRIB] THEN ASM_ARITH_TAC; ALL_TAC] THEN\n"
        "  SUBGOAL_THEN\n"
        "    `(thi + h) * (B EXP L) =\n"
        "     (thi + h) * C + (thi + h) * ((B EXP L) - C)`\n"
        "    SUBST_ALL_TAC THENL\n"
        "   [REWRITE_TAC[GSYM LEFT_ADD_DISTRIB] THEN\n"
        "    AP_TERM_TAC THEN ASM_ARITH_TAC;\n"
        "    ALL_TAC] THEN\n"
        "  SUBGOAL_THEN\n"
        "    `m * B + d = w2 + (thi + h) * ((B EXP L) - C)`\n"
        "    SUBST1_TAC THENL\n"
        "   [MATCH_MP_TAC\n"
        "      (SPEC `(thi + h) * C`\n"
        "        (ARITH_RULE\n"
        "          `!x (a:num) b y. a + x = b + (x + y) ==> a = b + y`)) THEN\n"
        "    ASM_REWRITE_TAC[];\n"
        "    REWRITE_TAC[MOD_MULT_ADD]]);;\n"
        "\n"
        "(* The one-digit transport: highdigits n i = B*highdigits n (i+1) + bigdigit n i. *)\n"
        "let DEV_HIGHDIGIT_STEP = prove(\n"
        "  `!n i. highdigits n i =\n"
        "          2 EXP 64 * highdigits n (i + 1) + bigdigit n i`,\n"
        "  ACCEPT_TAC HIGHDIGITS_STEP);;\n"
        "\n"
        "(* The loaded word is bigdigit n i. *)\n"
        "let DEV_BIGDIGIT_READ = prove(\n"
        "  `!a k s i. i < k\n"
        "      ==> bigdigit (bignum_from_memory (a,k) s) i =\n"
        "          val (read (memory :> bytes64 (word_add a (word (8 * i)))) s)`,\n"
        "  REPEAT STRIP_TAC THEN\n"
        "  REWRITE_TAC[BIGDIGIT_BIGNUM_FROM_MEMORY] THEN\n"
        "  ASM_REWRITE_TAC[]);;\n"
        "\n"
        "(* The correction: if E is the limb base and n = E-C, one masked\n"
        "   conditional subtraction of C returns w2 MOD n for w2 < 2n. *)\n"
        "let DEV_CORRECTION = prove(\n"
        "  `!E C w2. C <= E /\\ w2 < 2 * (E - C)\n"
        "      ==> (if E <= w2 + C then (w2 + C) - E else w2) =\n"
        "          w2 MOD (E - C)`,\n"
        "  REPEAT STRIP_TAC THEN\n"
        "  MP_TAC (ISPECL [`w2:num`; `E - C:num`] MOD_CASES) THEN\n"
        "  ANTS_TAC THENL [ASM_ARITH_TAC; DISCH_THEN SUBST1_TAC] THEN\n"
        "  ASM_CASES_TAC `w2 < E - C` THEN ASM_REWRITE_TAC[] THEN\n"
        "  RULE_ASSUM_TAC(REWRITE_RULE[NOT_LT]) THEN\n"
        "  ASM_CASES_TAC `E <= w2 + C` THEN ASM_ARITH_TAC);;"
    )
    # XCII.602: the transfer parser and its six shape lemmas live in the shared
    # `X25_bridge` module (opened above and linked alongside this one).  The two
    # math lemmas below are mod-specific and stay here, so re-emission does not
    # drop them.
    lines.append(r'''
(* XCII.598e: the borrow+correction telescope for the L=4, C=1 step.
   Given the +C and borrow-chain limb equations (nat plus forms) and
   `mask + c19 = 1`, `c26 = 0`, the four final limbs reconstruct
   `fin + n*c19 = w2` (n = 2^256-1).  Concrete powers keep it linear; note
   `ARITH_TAC` proves the implication directly (do NOT strip first). *)
let DEV_CORR_TELESCOPE = prove(
  `!s12 s13 s14 s15 s16 s17 s18 s19 s23 s24 s25 s26 mask
     c16 c17 c18 c19 c23 c24 c25 c26.
      s16 + 18446744073709551616 * c16 = s12 + 1 /\
      s17 + 18446744073709551616 * c17 = s13 + c16 /\
      s18 + 18446744073709551616 * c18 = s14 + c17 /\
      s19 + 18446744073709551616 * c19 = s15 + c18 /\
      s23 + mask = s16 + 18446744073709551616 * c23 /\
      s24 + c23 = s17 + 18446744073709551616 * c24 /\
      s25 + c24 = s18 + 18446744073709551616 * c25 /\
      s26 + c25 = s19 + 18446744073709551616 * c26 /\
      mask + c19 = 1 /\ c26 = 0
      ==> (s23 + 18446744073709551616 * s24
           + 340282366920938463463374607431768211456 * s25
           + 6277101735386680763835789423207666416102355444464034512896 * s26)
          + 115792089237316195423570985008687907853269984665640564039457584007913129639935 * c19
        = (s12 + 18446744073709551616 * s13
           + 340282366920938463463374607431768211456 * s14
           + 6277101735386680763835789423207666416102355444464034512896 * s15)`,
  ARITH_TAC);;

(* XCII.602: the real->num transfer (parser, typed failures, dependency filter,
   six shape lemmas, `DEV_TRANSFER_ALL`) lives in the shared, architecture-
   neutral library `research/dev-corpus/shared/x25_bridge.ml` (`X25_bridge`).
   It is opened above and linked alongside this module; nothing is duplicated
   here.  The mod-specific lemmas below are the only neighbours it needs. *)

(* XCII.598i: word-add carry split.  For two 64-bit words the low limb plus
   B times the true carry equals the sum.  This is the word-level fact the
   fold-2 bridge needs (the 18 DESUM equations alone cannot supply it). *)
let DEV_WORDADD_SPLIT = prove(
  `!(x:int64) (y:int64).
     val (word_add x y) +
     18446744073709551616 * ((val x + val y) DIV 18446744073709551616)
     = val x + val y`,
  REPEAT GEN_TAC THEN
  REWRITE_TAC[VAL_WORD_ADD; DIMINDEX_64] THEN
  MP_TAC (SPECL [`val(x:int64)+val(y:int64)`; `18446744073709551616`]
          (CONJUNCT1 DIVISION_SIMP)) THEN
  REWRITE_TAC[MULT_SYM] THEN ARITH_TAC);;

(* XCII.607: the weighted carry-chain telescope, built mechanically.
   Given n carry equations `a_i + B * k_i = b_i + prev_i` (with prev_0 the
   incoming carry and prev_i = k_{i-1}), scale equation i by B^i, add, and
   cancel the common internal carry terms.  The only decision procedure used
   is `NUM_REDUCE_CONV` on the ground numeral arithmetic `i + 1`; the weighted
   combination is formed by `AP_TERM`/`MK_COMB`, distribution and associativity,
   and the common summands are removed by `NUM_CANCEL_CONV`.  No monolithic
   `ARITH_TAC`/`REAL_ARITH`/`MESON_TAC` is applied to the expanded goal. *)
let DEV_EXP_MUL = prove(
  `!B (m:num). (B EXP m) * B = B EXP (m + 1)`,
  REPEAT GEN_TAC THEN REWRITE_TAC[EXP_ADD; EXP_1]);;

let dev_add_tm = `(+) : num -> num -> num` ;;
let dev_mul_tm = `(*) : num -> num -> num` ;;
let dev_exp_tm = `(EXP) : num -> num -> num` ;;
let dev_eq_tm = `(=) : num -> num -> bool` ;;
let dev_mk_add a b = mk_binop dev_add_tm a b ;;
let dev_mk_mul a b = mk_binop dev_mul_tm a b ;;
let dev_mk_exp a b = mk_binop dev_exp_tm a b ;;
let dev_mk_eq a b = mk_binop dev_eq_tm a b ;;
let dev_pow B i = dev_mk_exp B (mk_small_numeral i) ;;

let dev_powstep B i =
  let th = SPECL [B; mk_small_numeral i] DEV_EXP_MUL in
  let numeq = EQT_ELIM
    (NUM_REDUCE_CONV
       (dev_mk_eq (dev_mk_add (mk_small_numeral i) (mk_small_numeral 1))
                  (mk_small_numeral (i + 1)))) in
  REWRITE_RULE[numeq] th ;;

let dev_scale_eq B i th =
  let p = dev_pow B i in
  let scaled = AP_TERM (mk_comb(dev_mul_tm, p)) th in
  let scaled = REWRITE_RULE [LEFT_ADD_DISTRIB; MULT_ASSOC] scaled in
  let scaled = REWRITE_RULE [dev_powstep B i] scaled in
  REWRITE_RULE [EXP_1] scaled ;;

let dev_add_eq th1 th2 =
  MK_COMB (AP_TERM dev_add_tm th1, th2) ;;

(* Mechanically combine a contiguous carry chain.  Equation i has the shape
   `lhs_i + B * carry_i = rhs_i + prev_i`, with `prev_0` the incoming carry and
   `prev_i = carry_{i-1}` for i > 0.  Returns the telescoped equation with the
   final carry `carry_{n-1}` and incoming carry `prev_0` retained. *)
let dev_weighted_carry_chain B eqs =
  let decompose th =
    let l, r = dest_eq (concl th) in
    let li, lmul = dest_binop dev_add_tm l in
    let bi, ci = dest_binop dev_mul_tm lmul in
    if bi <> B then failwith "carry: base mismatch";
    let ri, prev = dest_binop dev_add_tm r in
    (li, ci, ri, prev) in
  match eqs with
  | [] -> failwith "carry: no equations"
  | e0 :: rest0 ->
      let (_, c0, _, _) = decompose e0 in
      let rec loop cur i prev_carry rest =
        match rest with
        | [] -> cur
        | ei :: tl ->
            let (_, ci, _, previ) = decompose ei in
            if previ <> prev_carry then failwith "carry: chain discontinuity";
            let si = dev_scale_eq B i ei in
            let comb = dev_add_eq cur si in
            let cur' = CONV_RULE NUM_CANCEL_CONV comb in
            loop cur' (i + 1) ci tl in
      loop e0 1 c0 rest0 ;;

let DEV_WEIGHTED_CARRY_TELESCOPE =
  let B = `B:num` in
  let ant =
    `(v0:num) + (B:num) * (c0:num) = (u0:num) + (c:num) /\
     (v1:num) + (B:num) * (c1:num) = (u1:num) + (c0:num) /\
     (v2:num) + (B:num) * (c2:num) = (u2:num) + (c1:num) /\
     (v3:num) + (B:num) * (c3:num) = (u3:num) + (c2:num)` in
  let target =
    `(v0:num) + (B:num) * (v1:num) + ((B:num) EXP 2) * (v2:num)
       + ((B:num) EXP 3) * (v3:num) + ((B:num) EXP 4) * (c3:num)
     = (u0:num) + (B:num) * (u1:num) + ((B:num) EXP 2) * (u2:num)
       + ((B:num) EXP 3) * (u3:num) + (c:num)` in
  let h = ASSUME ant in
  let eq0 = CONJUNCT1 h in
  let h1 = CONJUNCT2 h in
  let eq1 = CONJUNCT1 h1 in
  let h2 = CONJUNCT2 h1 in
  let eq2 = CONJUNCT1 h2 in
  let eq3 = CONJUNCT2 h2 in
  let res = dev_weighted_carry_chain B [eq0; eq1; eq2; eq3] in
  let lcur, rcur = dest_eq (concl res) in
  let ltgt, rtgt = dest_eq target in
  let lth = AC ADD_AC (dev_mk_eq ltgt lcur) in
  let rth = AC ADD_AC (dev_mk_eq rcur rtgt) in
  let eth = TRANS lth (TRANS res rth) in
  let imp = DISCH ant eth in
  let vlist = List.map (fun s -> mk_var(s,`:num`))
    ["B";"v0";"v1";"v2";"v3";"u0";"u1";"u2";"u3";"c";"c0";"c1";"c2";"c3"] in
  GENL vlist imp ;;

(* XCII.607: terminal-carry condition.  The bounds below are the weighted-sum
   bounds the fold-2 bridge supplies (F1 < E and w1 + c10 < E in XCII.598
   section 18.1), not the weaker limb bounds.  The literal limb-only form with
   `c < B` is not valid: e.g. for B = 2, v_i = 0, u_i = 1, c = 1 and
   c0 = c1 = c2 = c3 = 1 satisfy every hypothesis yet c3 = 1.  The extra
   headroom in `u0 + B*u1 + B^2*u2 + B^3*u3 + c` can reach B^4. *)
let DEV_EXP4_POS =
  let B = `B:num` in
  let h = ASSUME `1 < (B:num)` in
  let hpos = MP (SPEC B (ARITH_RULE `!B:num. 1 < B ==> 0 < B`)) h in
  let hne = EQ_MP (SPEC B LT_NZ) hpos in
  let neq40 = NUM_REDUCE_CONV
    (dev_mk_eq (mk_small_numeral 4) (mk_small_numeral 0)) in
  let eql = REWRITE_RULE[neq40; OR_CLAUSES]
    (SPECL [mk_small_numeral 4; B] EXP_LT_0) in
  let hpos4 = EQ_MP (SYM eql) hne in
  GEN B (DISCH `1 < (B:num)` hpos4) ;;

let DEV_CARRY_ZERO_MULT =
  let E = `E:num` and c = `c:num` in
  let h = ASSUME `0 < (E:num) /\ (E:num) * (c:num) < (E:num)` in
  let hlt = CONJUNCT2 h in
  let eq = REWRITE_RULE[MULT_CLAUSES]
    (SPECL [E; c; mk_small_numeral 1] LT_MULT_LCANCEL) in
  let lt1 = CONJUNCT2 (EQ_MP eq hlt) in
  let hz = MP (SPEC c (ARITH_RULE `!c:num. c < 1 ==> c = 0`)) lt1 in
  GENL [E; c]
    (DISCH `0 < (E:num) /\ (E:num) * (c:num) < (E:num)` hz) ;;

let DEV_CARRY_ZERO_BOUND =
  let E = `E:num` and V = `V:num` and W = `W:num` and c = `c:num` in
  let x = dev_mk_mul E c in
  let ant =
    `0 < (E:num) /\ (V:num) < (E:num) /\ (W:num) < (E:num) /\
     (V:num) + (E:num) * (c:num) = (W:num)` in
  let h = ASSUME ant in
  let hE = CONJUNCT1 h in
  let r1 = CONJUNCT2 h in
  let hV = CONJUNCT1 r1 in
  let r2 = CONJUNCT2 r1 in
  let hW = CONJUNCT1 r2 in
  let heq = CONJUNCT2 r2 in
  let hle = MP (SPECL [V; x; W]
    (ARITH_RULE `!v x w:num. v + x = w ==> x <= w`)) heq in
  let hlt = MP (SPECL [x; W; E] LET_TRANS) (CONJ hle hW) in
  let hz = MP (SPECL [E; c] DEV_CARRY_ZERO_MULT) (CONJ hE hlt) in
  GENL [E; V; W; c] (DISCH ant hz) ;;

let DEV_TERMINAL_CARRY_ZERO =
  let B = `B:num` in
  let ant =
    `1 < (B:num) /\
     ((v0:num) + (B:num) * (v1:num) + ((B:num) EXP 2) * (v2:num)
        + ((B:num) EXP 3) * (v3:num)) < ((B:num) EXP 4) /\
     ((u0:num) + (B:num) * (u1:num) + ((B:num) EXP 2) * (u2:num)
        + ((B:num) EXP 3) * (u3:num) + (c:num)) < ((B:num) EXP 4) /\
     (v0:num) + (B:num) * (c0:num) = (u0:num) + (c:num) /\
     (v1:num) + (B:num) * (c1:num) = (u1:num) + (c0:num) /\
     (v2:num) + (B:num) * (c2:num) = (u2:num) + (c1:num) /\
     (v3:num) + (B:num) * (c3:num) = (u3:num) + (c2:num)` in
  let tel_tm =
    `((v0:num) + (B:num) * (v1:num) + ((B:num) EXP 2) * (v2:num)
        + ((B:num) EXP 3) * (v3:num)) + (((B:num) EXP 4) * (c3:num))
     = (u0:num) + (B:num) * (u1:num) + ((B:num) EXP 2) * (u2:num)
        + ((B:num) EXP 3) * (u3:num) + (c:num)` in
  let h = ASSUME ant in
  let hB = CONJUNCT1 h in
  let r1 = CONJUNCT2 h in
  let hV = CONJUNCT1 r1 in
  let r2 = CONJUNCT2 r1 in
  let hW = CONJUNCT1 r2 in
  let r3 = CONJUNCT2 r2 in
  let eq0 = CONJUNCT1 r3 in
  let r4 = CONJUNCT2 r3 in
  let eq1 = CONJUNCT1 r4 in
  let r5 = CONJUNCT2 r4 in
  let eq2 = CONJUNCT1 r5 in
  let eq3 = CONJUNCT2 r5 in
  let tel = dev_weighted_carry_chain B [eq0; eq1; eq2; eq3] in
  let lcur, rcur = dest_eq (concl tel) in
  let ltgt, rtgt = dest_eq tel_tm in
  let lth = AC ADD_AC (dev_mk_eq ltgt lcur) in
  let rth = AC ADD_AC (dev_mk_eq rcur rtgt) in
  let tel_eq = TRANS lth (TRANS tel rth) in
  let (vt, eterm) = dest_binop dev_add_tm ltgt in
  let (et, c3t) = dest_binop dev_mul_tm eterm in
  let wt = rtgt in
  let hEpos = MP (SPEC B DEV_EXP4_POS) hB in
  let prem = CONJ hEpos (CONJ hV (CONJ hW tel_eq)) in
  let hz = MP (SPECL [et; vt; wt; c3t] DEV_CARRY_ZERO_BOUND) prem in
  let imp = DISCH ant hz in
  let vlist = List.map (fun s -> mk_var(s,`:num`))
    ["B";"v0";"v1";"v2";"v3";"u0";"u1";"u2";"u3";"c";"c0";"c1";"c2";"c3"] in
  GENL vlist imp ;;
''')
    lines.append("")
    return "\n".join(lines)


def write_vectors(path: Path, n: int, p: int, trials: int, rng) -> dict:
    """One record: k, then k limbs of x, then n limbs of expected x MOD p."""
    lengths = [0, 1, n - 1, n, n + 1, 2 * n - 1, 2 * n, 3 * n + 1]
    lengths = [k for k in lengths if k >= 0]
    cases = []
    for k in lengths:
        for _ in range(max(1, trials // (len(lengths) * 2))):
            width = 64 * k
            cases.append((k, rng.getrandbits(width) if width else 0))
    for _ in range(trials - len(cases)):
        k = rng.randrange(0, 3 * n + 2)
        width = 64 * k
        cases.append((k, rng.getrandbits(width) if width else 0))
    # Guarantee the exact multiples and near multiples that exercise the mask.
    for k in lengths:
        width_mask = (1 << (64 * k)) - 1
        for value in (0, 1, width_mask):
            cases.append((k, value & width_mask))
    blob = bytearray()
    blob += len(cases).to_bytes(8, "little")
    for k, value in cases:
        blob += k.to_bytes(8, "little")
        for i in range(k):
            blob += ((value >> (64 * i)) & MASK64).to_bytes(8, "little")
        exp = value % p
        for i in range(n):
            blob += ((exp >> (64 * i)) & MASK64).to_bytes(8, "little")
    path.write_bytes(bytes(blob))
    return {"cases": len(cases), "lengths": lengths}


def selfcheck(entries, out_dir: Path, workdir: Path, trials: int) -> int:
    rng = random.Random(598)
    workdir.mkdir(parents=True, exist_ok=True)
    stats = {}
    for e in entries:
        vec = workdir / f"{e['symbol']}.vec"
        stats[e["symbol"]] = write_vectors(
            vec, e["n"], int(e["modulus_decimal"]), trials, rng
        )
    lines = [
        "#include <stdint.h>",
        "#include <stdio.h>",
        "#include <stdlib.h>",
        "#include <string.h>",
        "typedef void (*fn_t)(uint64_t *, uint64_t, const uint64_t *);",
    ]
    for e in entries:
        lines.append(f"extern void {e['symbol']}(uint64_t *, uint64_t, const uint64_t *);")
    lines.append("struct ent { const char *name; uint64_t n; fn_t fn; };")
    lines.append("static struct ent tab[] = {")
    for e in entries:
        lines.append(f'  {{"{e["symbol"]}", {e["n"]}, {e["symbol"]}}},')
    lines.append("};")
    lines.append(
        "int main(int argc, char **argv) {\n"
        "  const uint64_t GUARD = 0xDEADBEEFCAFEBABEULL;\n"
        "  if (argc < 2) { fprintf(stderr, \"usage\\n\"); return 2; }\n"
        "  int rc = 0;\n"
        "  for (size_t t = 0; t < sizeof(tab)/sizeof(tab[0]); t++) {\n"
        "    char path[4096];\n"
        "    snprintf(path, sizeof path, \"%s/%s.vec\", argv[1], tab[t].name);\n"
        "    FILE *f = fopen(path, \"rb\");\n"
        "    if (!f) { perror(path); return 2; }\n"
        "    uint64_t count;\n"
        "    if (fread(&count, 8, 1, f) != 1) { return 2; }\n"
        "    uint64_t n = tab[t].n, cap = 3*n+8;\n"
        "    uint64_t *x = malloc((cap+1)*8), *exp = malloc(n*8);\n"
        "    uint64_t *z = malloc((n+2)*8), *xin = malloc((cap+1)*8);\n"
        "    uint64_t fail = 0, ok = 0;\n"
        "    for (uint64_t c = 0; c < count; c++) {\n"
        "      uint64_t k;\n"
        "      if (fread(&k, 8, 1, f) != 1 || k > cap) { return 2; }\n"
        "      for (uint64_t i = 0; i < k; i++) if (fread(&x[i], 8, 1, f) != 1) return 2;\n"
        "      for (uint64_t i = 0; i < n; i++) if (fread(&exp[i], 8, 1, f) != 1) return 2;\n"
        "      memcpy(xin, x, k*8);\n"
        "      for (uint64_t i = 0; i < n+2; i++) z[i] = GUARD;\n"
        "      tab[t].fn(z, k, x);\n"
        "      int good = 1;\n"
        "      for (uint64_t i = 0; i < n; i++) if (z[i] != exp[i]) good = 0;\n"
        "      for (uint64_t i = 0; i < k; i++) if (x[i] != xin[i]) good = 0;\n"
        "      for (uint64_t i = n; i < n+2; i++) if (z[i] != GUARD) good = 0;\n"
        "      if (good) ok++; else { if (!fail) fprintf(stderr, \"FAIL %s case=%llu k=%llu\\n\", tab[t].name, (unsigned long long)c, (unsigned long long)k); fail++; }\n"
        "    }\n"
        "    printf(\"%s n=%llu cases=%llu ok=%llu\\n\", tab[t].name, (unsigned long long)n, (unsigned long long)count, (unsigned long long)ok);\n"
        "    if (fail) rc = 1;\n"
        "    free(x); free(exp); free(z); free(xin); fclose(f);\n"
        "  }\n"
        "  return rc;\n"
        "}\n"
    )
    harness = workdir / "harness.c"
    harness.write_text("\n".join(lines))
    exe = workdir / "harness"
    objs = [str(out_dir / e["object"]) for e in entries]
    subprocess.run(["clang", "-O2", "-o", str(exe), str(harness)] + objs, check=True)
    proc = subprocess.run([str(exe), str(workdir)], capture_output=True, text=True)
    sys.stdout.write(proc.stdout)
    sys.stderr.write(proc.stderr)
    return proc.returncode


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", default=str(OUT))
    ap.add_argument("--trials", type=int, default=5000)
    ap.add_argument("--workdir", default=str(HERE.parent / ".bench" / "xcii598"))
    ap.add_argument("--selfcheck", action="store_true")
    ap.add_argument("--no-assemble", action="store_true")
    args = ap.parse_args(argv)

    out_dir = Path(args.out)
    out_dir.mkdir(parents=True, exist_ok=True)
    specs = [modulus_constants(n, C) for n in WIDTHS for C in C_VARIANTS]
    entries = []
    for spec in specs:
        if args.no_assemble:
            raise SystemExit("--no-assemble is not supported: the query needs the object layout")
        entries.append(emit_spec(spec, out_dir))
    (out_dir / "dev_moduli_mod.ml").write_text(render_moduli(specs))
    manifest = {
        "task": "XCII.598 private digit-serial variable-length mod corpus",
        "scheme": (
            "one initial conditional subtraction of the top n digits, then a "
            "digit-serial loop: shift, fold the top limb t as t*C (B^n == C), "
            "fold the fold carry h as h*C, one mask-restored conditional subtraction"
        ),
        "modulus_family": "n = 2^(64L) - C with C in {1,3} (odd), B^L == C (mod n)",
        "invariant": (
            "at the loop head with c digits left, "
            "bignum(z,n) = (x DIV 2^(64*c)) MOD n"
        ),
        "routines": entries,
    }
    (out_dir / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    print("L C  modulus              object_sha256                                                     instr exec exit span")
    for e in entries:
        print(
            "%d %d  0x%-16x  %s  %4d %4d 0x%03x 0x%03x"
            % (
                e["n"],
                e["C"],
                int(e["modulus_decimal"]),
                e["object_sha256"],
                e["instruction_count"],
                e["executed"],
                e["exit_offset"],
                e["code_span"],
            )
        )
    if args.selfcheck:
        return selfcheck(entries, out_dir, Path(args.workdir), args.trials)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
