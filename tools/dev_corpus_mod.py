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



# XCII.608 extension: the complete proved helper/formula block appended to
# render_moduli.  Kept as a raw literal so regeneration is byte-identical.
MODULI_EXT = r"""(* XCII.608: supporting lemmas for the corpus close. *)
let DEV_MASK_VAL = prove(
  `!(b:bool).
     val(word_and (word_not (word_neg (word (bitval b)))) (word 1):int64) =
     1 - bitval b`,
  GEN_TAC THEN
  REWRITE_TAC[WORD_NOT_MASK] THEN
  REWRITE_TAC[WORD_AND_MASK] THEN
  DISJ_CASES_TAC (SPEC `b:bool` BOOL_CASES_AX) THEN
  ASM_REWRITE_TAC[BITVAL_CLAUSES; ARITH_RULE `1 < (2:num)`] THEN
  REWRITE_TAC[VAL_WORD_0; VAL_WORD_1] THEN ARITH_TAC);;

let DEV_BIGNUM4_NUM = prove(
  `!a b c d:int64.
     bignum_of_wordlist [a;b;c;d] =
     val a + 18446744073709551616 * val b +
     340282366920938463463374607431768211456 * val c +
     6277101735386680763835789423207666416102355444464034512896 * val d`,
  REPEAT GEN_TAC THEN REWRITE_TAC[bignum_of_wordlist] THEN
  REWRITE_TAC[LEFT_ADD_DISTRIB; MULT_ASSOC] THEN
  CONV_TAC (ONCE_DEPTH_CONV NUM_REDUCE_CONV) THEN ARITH_TAC);;

let DEV_HIGHDIGIT_MOD =
  let bt = mk_var("B",`:num`) in
  let nt = mk_var("N",`:num`) in
  let ht = mk_var("h",`:num`) in
  let dt = mk_var("d",`:num`) in
  let divth = SPECL [ht; nt] (CONJUNCT1 DIVISION_SIMP) in
  let base =
    REWRITE_RULE [LEFT_ADD_DISTRIB; MULT_ASSOC]
      (AP_TERM (mk_comb(dev_mul_tm, bt)) (SYM divth)) in
  let eqd = MK_COMB (AP_TERM dev_add_tm base, REFL dt) in
  let nterm = mk_binop dev_add_tm
    (mk_binop dev_mul_tm bt (mk_binop `(MOD) : num -> num -> num` ht nt)) dt in
  let qterm = mk_binop dev_mul_tm bt
    (mk_binop `(DIV) : num -> num -> num` ht nt) in
  let mt = mk_binop dev_add_tm (mk_binop dev_mul_tm bt ht) dt in
  let target = mk_binop dev_add_tm nterm (mk_binop dev_mul_tm qterm nt) in
  let (_, rhs_t) = dest_eq (concl eqd) in
  let ac_eq = AC ADD_AC (mk_binop dev_eq_tm rhs_t target) in
  let eq = TRANS eqd ac_eq in
  let mod_eq = SPECL [mt; nterm; nt; qterm] MOD_EQ in
  GENL [bt; nt; ht; dt] (SYM (MP mod_eq eq));;

let DEV_WORD_LOAD_PTR = prove(
  `!i:num.
     val (word (i + 1):int64) = i + 1 ==>
     word (8 * val (word (i + 1):int64) + 18446744073709551608):int64 =
     word (8 * i):int64`,
  GEN_TAC THEN DISCH_TAC THEN
  ASM_REWRITE_TAC[] THEN
  REWRITE_TAC[GSYM VAL_EQ; VAL_WORD; DIMINDEX_64] THEN
  CONV_TAC (ONCE_DEPTH_CONV NUM_REDUCE_CONV) THEN
  MATCH_MP_TAC MOD_EQ THEN EXISTS_TAC `1` THEN
  SUBGOAL_THEN `8 * (i + 1) + 18446744073709551608 =
                8 * i + 1 * 18446744073709551616` SUBST1_TAC THENL
   [ARITH_TAC; REWRITE_TAC[MULT_CLAUSES]]);;

let DEV_TERMINAL_BOUND = prove(
  `!B E w w1 d c:num.
     1 < B /\ B < E /\ d < B /\ w < E /\ w1 < E /\
     w1 + E * c = d + w /\ c <= 1
     ==> w1 + c < E`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `c = 0 \/ c = 1` MP_TAC THENL
   [ASM_ARITH_TAC; DISCH_THEN(DISJ_CASES_THEN SUBST_ALL_TAC)] THENL
   [ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `d <= B - 1 /\ w <= E - 1` MP_TAC THENL
   [ASM_ARITH_TAC; ASM_ARITH_TAC]);;

let DEV_MASK_LE_F2 = prove(
  `!E F1 F2 c19 mask:num.
     c19 <= 1 /\ mask + c19 = 1 /\ F2 + E * c19 = F1 + 1
     ==> mask <= F2`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `c19 = 0 \/ c19 = 1` MP_TAC THENL
   [ASM_ARITH_TAC;
    DISCH_THEN(DISJ_CASES_THEN SUBST_ALL_TAC) THEN ASM_ARITH_TAC]);;

let DEV_FIN_LT = prove(
  `!E N Fin F1 F2 c19:num.
     1 < E /\ N = E - 1 /\ c19 <= 1 /\
     Fin + N * c19 = F1 /\ F2 + E * c19 = F1 + 1 /\
     F2 < E /\ F1 < E
     ==> Fin < N`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `c19 = 0 \/ c19 = 1` MP_TAC THENL
   [ASM_ARITH_TAC;
    DISCH_THEN(DISJ_CASES_THEN SUBST_ALL_TAC) THEN ASM_ARITH_TAC]);;

let DEV_FIN_MOD = prove(
  `!N Fin F1 c19:num.
     Fin + N * c19 = F1 /\ Fin < N /\ 0 < N ==> F1 MOD N = Fin`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `c19:num` THEN CONJ_TAC THENL
   [SUBGOAL_THEN `c19 * N + Fin = N * c19 + Fin` SUBST1_TAC THENL
     [REWRITE_TAC[MULT_SYM]; ALL_TAC] THEN
    ONCE_REWRITE_TAC[ADD_SYM] THEN ASM_REWRITE_TAC[];
    ASM_REWRITE_TAC[]]);;

let DEV_BORROW_C26_ZERO = prove(
  `!s16 s17 s18 s19 s23 s24 s25 s26 mask c23 c24 c25 c26:num.
     s16 < 18446744073709551616 /\ s17 < 18446744073709551616 /\
     s18 < 18446744073709551616 /\ s19 < 18446744073709551616 /\
     s23 < 18446744073709551616 /\ s24 < 18446744073709551616 /\
     s25 < 18446744073709551616 /\ s26 < 18446744073709551616 /\
     c23 <= 1 /\ c24 <= 1 /\ c25 <= 1 /\ c26 <= 1 /\ mask <= 1 /\
     mask <= s16 + 18446744073709551616 * s17 +
             340282366920938463463374607431768211456 * s18 +
             6277101735386680763835789423207666416102355444464034512896 * s19 /\
     (s23 + mask = s16 + 18446744073709551616 * c23) /\
     (s24 + c23 = s17 + 18446744073709551616 * c24) /\
     (s25 + c24 = s18 + 18446744073709551616 * c25) /\
     (s26 + c25 = s19 + 18446744073709551616 * c26)
     ==> c26 = 0`,
  ARITH_TAC);;

let DEV_TWO64 = prove(
  `2 EXP 64 = 18446744073709551616`,
  CONV_TAC NUM_REDUCE_CONV);;

let DEV_B_EXP2 = prove(
  `18446744073709551616 EXP 2 = 340282366920938463463374607431768211456`,
  CONV_TAC NUM_REDUCE_CONV);;

let DEV_B_EXP3 = prove(
  `18446744073709551616 EXP 3 =
   6277101735386680763835789423207666416102355444464034512896`,
  CONV_TAC NUM_REDUCE_CONV);;

let DEV_B_EXP4 = prove(
  `18446744073709551616 EXP 4 =
   115792089237316195423570985008687907853269984665640564039457584007913129639936`,
  CONV_TAC NUM_REDUCE_CONV);;

let DEV_E_EXP256 = prove(
  `2 EXP 256 =
   115792089237316195423570985008687907853269984665640564039457584007913129639936`,
  CONV_TAC NUM_REDUCE_CONV);;

let DEV_VAL_BOUND_B = prove(
  `!x:int64. val x < 18446744073709551616`,
  GEN_TAC THEN MP_TAC (ISPEC `x:int64` VAL_BOUND_64) THEN
  REWRITE_TAC[DEV_TWO64]);;

let DEV_VAL_WORD_EQ_64 = prove(
  `!n:num. n < 2 EXP 64 ==> val(word n:int64) = n`,
  GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN
  ASM_SIMP_TAC[MOD_LT]);;

let DEV_VAL_WORD_BITVAL_64 = prove(
  `!b:bool. val(word(bitval b):int64) = bitval b`,
  GEN_TAC THEN REWRITE_TAC[VAL_WORD_BITVAL]);;

let DEV_SUM_BITVAL_BOUND = prove(
  `!B x b:num. 1 < B /\ x < B /\ b <= 1 ==> x + b < 2 * B`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_ARITH_TAC);;

let DEV_ONE_LT_B = prove(
  `1 < 18446744073709551616`,
  CONV_TAC NUM_REDUCE_CONV);;

let DEV_B_LT_E = prove(
  `18446744073709551616 <
   115792089237316195423570985008687907853269984665640564039457584007913129639936`,
  CONV_TAC NUM_REDUCE_CONV);;

let DEV_N_EQ_EM1 = prove(
  `115792089237316195423570985008687907853269984665640564039457584007913129639935 =
   115792089237316195423570985008687907853269984665640564039457584007913129639936 - 1`,
  CONV_TAC NUM_REDUCE_CONV);;

let DEV_BIGNUM4_BOUND =
  let a = mk_var("a",`:int64`) in
  let b = mk_var("b",`:int64`) in
  let c = mk_var("c",`:int64`) in
  let d = mk_var("d",`:int64`) in
  let th = SPEC (mk_list([a;b;c;d],`:int64`)) BIGNUM_OF_WORDLIST_BOUND_LENGTH in
  let th1 = CONV_RULE (RAND_CONV (RAND_CONV (RAND_CONV LENGTH_CONV))) th in
  let th2 = REWRITE_RULE[ARITH_RULE `64 * 4 = 256`; DEV_E_EXP256] th1 in
  GENL [a;b;c;d] th2;;

let DEV_MASK_ADD = prove(
  `!b:bool. (1 - bitval b) + bitval b = 1`,
  GEN_TAC THEN DISJ_CASES_TAC (SPEC `b:bool` BOOL_CASES_AX) THEN
  ASM_REWRITE_TAC[BITVAL_CLAUSES] THEN ARITH_TAC);;

let DEV_ONE_LE_E = prove(
  `1 <= 115792089237316195423570985008687907853269984665640564039457584007913129639936`,
  CONV_TAC NUM_REDUCE_CONV);;

let DEV_ONE_LT_E = prove(
  `1 < 115792089237316195423570985008687907853269984665640564039457584007913129639936`,
  CONV_TAC NUM_REDUCE_CONV);;

let DEV_N_POS = prove(
  `0 < 115792089237316195423570985008687907853269984665640564039457584007913129639935`,
  CONV_TAC NUM_REDUCE_CONV);;

let DEV_P1_ID = prove(
  `!b0 b1 b2 b3 d:num.
     (b0 + 18446744073709551616 * b1 +
      340282366920938463463374607431768211456 * b2 +
      6277101735386680763835789423207666416102355444464034512896 * b3) *
      18446744073709551616 + d =
     (d + 18446744073709551616 * b0 +
      340282366920938463463374607431768211456 * b1 +
      6277101735386680763835789423207666416102355444464034512896 * b2) +
     b3 * 115792089237316195423570985008687907853269984665640564039457584007913129639936`,
  REPEAT GEN_TAC THEN CONV_TAC NUM_RING);;

let DEV_I1_LT_B = prove(
  `!i k B:num. i < k - 4 /\ k < B ==> i + 1 < B`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_ARITH_TAC);;

let DEV_I_LT_K = prove(
  `!i k:num. i < k - 4 ==> i < k`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN ASM_ARITH_TAC);;

(* XCII.608: header initialisation / k=4 support. *)
let DEV_2EXP128 = prove(
  `2 EXP 128 = 340282366920938463463374607431768211456`,
  CONV_TAC NUM_REDUCE_CONV);;

let DEV_2EXP192 = prove(
  `2 EXP 192 =
   6277101735386680763835789423207666416102355444464034512896`,
  CONV_TAC NUM_REDUCE_CONV);;

let DEV_MASK_LE1 = prove(
  `!(b:bool).
     val(word_and (word_not (word_neg (word (bitval b)))) (word 1):int64) <= 1`,
  GEN_TAC THEN REWRITE_TAC[DEV_MASK_VAL] THEN
  DISJ_CASES_TAC (SPEC `b:bool` BOOL_CASES_AX) THEN
  ASM_REWRITE_TAC[BITVAL_CLAUSES] THEN ARITH_TAC);;

let DEV_WORD_SUB4 = prove(
  `!k:num. 4 <= k /\ k < 2 EXP 64
     ==> word_sub (word k:int64) (word 4:int64) = word (k - 4)`,
  REPEAT STRIP_TAC THEN
  REWRITE_TAC[GSYM VAL_EQ; VAL_WORD_SUB_CASES; DIMINDEX_64] THEN
  SUBGOAL_THEN `val(word k:int64) = k /\ val(word 4:int64) = 4`
   (CONJUNCTS_THEN SUBST1_TAC) THENL
   [CONJ_TAC THENL
     [MATCH_MP_TAC VAL_WORD_EQ THEN REWRITE_TAC[DIMINDEX_64] THEN
      ASM_REWRITE_TAC[];
      REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN CONV_TAC NUM_REDUCE_CONV];
    ALL_TAC] THEN
  SUBGOAL_THEN `val(word (k - 4):int64) = k - 4` SUBST1_TAC THENL
   [MATCH_MP_TAC VAL_WORD_EQ THEN REWRITE_TAC[DIMINDEX_64] THEN
    UNDISCH_TAC `k < 2 EXP 64` THEN REWRITE_TAC[DEV_TWO64] THEN ARITH_TAC;
    ALL_TAC] THEN
  ASM_SIMP_TAC[]);;

let DEV_SUB4_ADD4 = prove(
  `!k:num. 4 <= k ==> (k - 4) + 4 = k`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN ASM_ARITH_TAC);;

let DEV_HIGHDIGITS4 = prove(
  `!n i d0 d1 d2 d3:num.
      n < 2 EXP (64 * (i + 4)) /\
      d0 = bigdigit n i /\ d1 = bigdigit n (i + 1) /\
      d2 = bigdigit n (i + 2) /\ d3 = bigdigit n (i + 3)
      ==> d0 + (18446744073709551616 * d1 +
              (340282366920938463463374607431768211456 * d2 +
               6277101735386680763835789423207666416102355444464034512896 * d3)) =
          n DIV 2 EXP (64 * i)`,
  REPEAT GEN_TAC THEN REWRITE_TAC[GSYM highdigits] THEN STRIP_TAC THEN
  RULE_ASSUM_TAC (fun th -> try SYM th with _ -> th) THEN
  SUBGOAL_THEN `highdigits n (i + 4) = 0` ASSUME_TAC THENL
   [ (MATCH_MP_TAC HIGHDIGITS_ZERO THEN ASM_REWRITE_TAC[]); ALL_TAC ] THEN
  ONCE_REWRITE_TAC[HIGHDIGITS_STEP] THEN
  ONCE_REWRITE_TAC[HIGHDIGITS_STEP] THEN
  ONCE_REWRITE_TAC[HIGHDIGITS_STEP] THEN
  ONCE_REWRITE_TAC[HIGHDIGITS_STEP] THEN
  REWRITE_TAC[ARITH_RULE `((i:num) + 1) + 1 = i + 2`;
              ARITH_RULE `(((i:num) + 1) + 1) + 1 = i + 3`;
              ARITH_RULE `((((i:num) + 1) + 1) + 1) + 1 = i + 4`] THEN
  ASM_REWRITE_TAC[ADD_CLAUSES; MULT_CLAUSES] THEN
  REWRITE_TAC[DEV_TWO64; DEV_2EXP128; DEV_2EXP192] THEN
  CONV_TAC NUM_RING);;

let DEV_PTR_NORM = prove(
  `!x:int64 v j:num.
      word_add x (word (8 * v + 8 * j)) =
      word_add x (word (8 * (v + j)))`,
  REPEAT GEN_TAC THEN AP_TERM_TAC THEN AP_TERM_TAC THEN
  REWRITE_TAC[LEFT_ADD_DISTRIB]);;

let DEV_8MUL0 = prove(`8 * 0 = 0`, CONV_TAC NUM_REDUCE_CONV);;
let DEV_8MUL1 = prove(`8 * 1 = 8`, CONV_TAC NUM_REDUCE_CONV);;
let DEV_8MUL2 = prove(`8 * 2 = 16`, CONV_TAC NUM_REDUCE_CONV);;
let DEV_8MUL3 = prove(`8 * 3 = 24`, CONV_TAC NUM_REDUCE_CONV);;
let DEV_K4_IDX0 = prove(`(4 - 4) = 0`, CONV_TAC NUM_REDUCE_CONV);;
let DEV_K4_IDX1 = prove(`(4 - 4) + 1 = 1`, CONV_TAC NUM_REDUCE_CONV);;
let DEV_K4_IDX2 = prove(`(4 - 4) + 2 = 2`, CONV_TAC NUM_REDUCE_CONV);;
let DEV_K4_IDX3 = prove(`(4 - 4) + 3 = 3`, CONV_TAC NUM_REDUCE_CONV);;
let DEV_K4_DIV = prove(
  `!n:num. n DIV 2 EXP (64 * (4 - 4)) = n`,
  GEN_TAC THEN REWRITE_TAC[ARITH_RULE `4 - 4 = 0`; MULT_CLAUSES; EXP; DIV_1]);;

let DEV_VAL_SUB4 = prove(
  `!k:num. 4 <= k /\ k < 2 EXP 64
     ==> val(word_sub (word k:int64) (word 4:int64)) = k - 4`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `word_sub (word k:int64) (word 4:int64) = word (k - 4)`
    SUBST1_TAC THENL
   [MATCH_MP_TAC DEV_WORD_SUB4 THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
  MATCH_MP_TAC VAL_WORD_EQ THEN REWRITE_TAC[DIMINDEX_64] THEN
  UNDISCH_TAC `k < 2 EXP 64` THEN REWRITE_TAC[DEV_TWO64] THEN ARITH_TAC);;

let DEV_HEAD_BRANCH = prove(
  `!k pc:num. 4 <= k /\ k < 2 EXP 64 /\ 0 < k - 4
     ==> (if val(word_sub (word k:int64) (word 4:int64)) = 0
          then word (pc + 250) else word (pc + 96)) =
         word (pc + 96):int64`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `word_sub (word k:int64) (word 4:int64) = word (k - 4)`
    SUBST1_TAC THENL
   [MATCH_MP_TAC DEV_WORD_SUB4 THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
  SUBGOAL_THEN `val(word (k - 4):int64) = k - 4` SUBST1_TAC THENL
   [MATCH_MP_TAC VAL_WORD_EQ THEN REWRITE_TAC[DIMINDEX_64] THEN
    UNDISCH_TAC `k < 2 EXP 64` THEN REWRITE_TAC[DEV_TWO64] THEN ARITH_TAC;
    ALL_TAC] THEN
  SUBGOAL_THEN `~(k - 4 = 0)` ASSUME_TAC THENL
   [ASM_ARITH_TAC; ALL_TAC] THEN
  ASM_REWRITE_TAC[COND_CLAUSES]);;

let DEV_IDX0_LT = prove(
  `!k:num. 4 <= k ==> k - 4 < k`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN ASM_ARITH_TAC);;

let DEV_IDXJ_LT = prove(
  `!k j:num. 4 <= k /\ j < 4 ==> (k - 4) + j < k`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_ARITH_TAC);;

let DEV_HN_SHIFT = prove(
  `!n k:num. 4 <= k /\ n < 2 EXP (64 * k)
     ==> n < 2 EXP (64 * ((k - 4) + 4))`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(k - 4) + 4 = k` SUBST1_TAC THENL
   [ASM_ARITH_TAC; ASM_REWRITE_TAC[]]);;

let DEV_SC_BOUND1 = prove(
  `!n k:num. k = 1 /\ n < 2 EXP (64 * k)
     ==> n < 115792089237316195423570985008687907853269984665640564039457584007913129639935`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  UNDISCH_TAC `n < 2 EXP (64 * k)` THEN
  ASM_REWRITE_TAC[ARITH_RULE `64 * 1 = 64`; DEV_TWO64] THEN
  DISCH_TAC THEN
  SUBGOAL_THEN `18446744073709551616 <
    115792089237316195423570985008687907853269984665640564039457584007913129639935`
    ASSUME_TAC THENL [CONV_TAC NUM_REDUCE_CONV; ASM_ARITH_TAC]);;

let DEV_SC_BOUND2 = prove(
  `!n k:num. k = 2 /\ n < 2 EXP (64 * k)
     ==> n < 115792089237316195423570985008687907853269984665640564039457584007913129639935`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  UNDISCH_TAC `n < 2 EXP (64 * k)` THEN
  ASM_REWRITE_TAC[ARITH_RULE `64 * 2 = 128`; DEV_2EXP128] THEN
  DISCH_TAC THEN
  SUBGOAL_THEN `340282366920938463463374607431768211456 <
    115792089237316195423570985008687907853269984665640564039457584007913129639935`
    ASSUME_TAC THENL [CONV_TAC NUM_REDUCE_CONV; ASM_ARITH_TAC]);;

let DEV_SC_BOUND3 = prove(
  `!n k:num. k = 3 /\ n < 2 EXP (64 * k)
     ==> n < 115792089237316195423570985008687907853269984665640564039457584007913129639935`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  UNDISCH_TAC `n < 2 EXP (64 * k)` THEN
  ASM_REWRITE_TAC[ARITH_RULE `64 * 3 = 192`; DEV_2EXP192] THEN
  DISCH_TAC THEN
  SUBGOAL_THEN `6277101735386680763835789423207666416102355444464034512896 <
    115792089237316195423570985008687907853269984665640564039457584007913129639935`
    ASSUME_TAC THENL [CONV_TAC NUM_REDUCE_CONV; ASM_ARITH_TAC]);;

let DEV_ZERO_MOD_C1N4 = prove(
  `0 MOD 115792089237316195423570985008687907853269984665640564039457584007913129639935 = 0`,
  CONV_TAC NUM_REDUCE_CONV);;

let DEV_K0_N0 = prove(
  `!n k:num. k = 0 /\ n < 2 EXP (64 * k) ==> n = 0`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  UNDISCH_TAC `n < 2 EXP (64 * k)` THEN
  ASM_REWRITE_TAC[MULT_CLAUSES; EXP] THEN
  DISCH_TAC THEN ASM_ARITH_TAC);;

let DEV_LOW1 = prove(
  `!n:num. n < 2 EXP (64 * 1) ==> bigdigit n 0 = n`,
  GEN_TAC THEN REWRITE_TAC[ARITH_RULE `64 * 1 = 64`] THEN DISCH_TAC THEN
  REWRITE_TAC[bigdigit; ARITH_RULE `64 * 0 = 0`; EXP; DIV_1; DEV_TWO64] THEN
  SUBGOAL_THEN `n < 18446744073709551616` ASSUME_TAC THENL
   [UNDISCH_TAC `n < 2 EXP 64` THEN REWRITE_TAC[DEV_TWO64] THEN
    DISCH_TAC THEN ASM_REWRITE_TAC[];
    MATCH_MP_TAC MOD_LT THEN ASM_REWRITE_TAC[]]);;

let DEV_LOW2ID =
  let n = mk_var("n",`:num`) in
  let big0 = `bigdigit n 0` and big1 = `bigdigit n 1` in
  let bnum = `18446744073709551616` in
  let h2 = SPECL [n; `1:num`] (CONJUNCT2 LOWDIGITS_CLAUSES) in
  let h2' = REWRITE_RULE[ARITH_RULE `1 + 1 = 2`;
                         ARITH_RULE `64 * 1 = 64`; DEV_TWO64] h2 in
  let h1 = SPECL [n; `0:num`] (CONJUNCT2 LOWDIGITS_CLAUSES) in
  let h0 = SPEC n (CONJUNCT1 LOWDIGITS_CLAUSES) in
  let h1' = REWRITE_RULE[ARITH_RULE `0 + 1 = 1`; EXP; MULT_CLAUSES;
                         ADD_CLAUSES; h0] h1 in
  let h2red = REWRITE_RULE[h1'; ADD_CLAUSES] h2' in
  let rhs2 = snd (dest_eq (concl h2red)) in
  let tgt2 = dev_mk_add big0 (dev_mk_mul bnum big1) in
  let ac2 = AC ADD_AC (dev_mk_eq rhs2 tgt2) in
  GEN n (SYM (TRANS h2red ac2));;

let DEV_LOW3ID =
  let n = mk_var("n",`:num`) in
  let big0 = `bigdigit n 0` and big1 = `bigdigit n 1`
  and big2 = `bigdigit n 2` in
  let bnum = `18446744073709551616` in
  let b2num = `340282366920938463463374607431768211456` in
  let h2 = SPECL [n; `1:num`] (CONJUNCT2 LOWDIGITS_CLAUSES) in
  let h2' = REWRITE_RULE[ARITH_RULE `1 + 1 = 2`;
                         ARITH_RULE `64 * 1 = 64`; DEV_TWO64] h2 in
  let h1 = SPECL [n; `0:num`] (CONJUNCT2 LOWDIGITS_CLAUSES) in
  let h0 = SPEC n (CONJUNCT1 LOWDIGITS_CLAUSES) in
  let h1' = REWRITE_RULE[ARITH_RULE `0 + 1 = 1`; EXP; MULT_CLAUSES;
                         ADD_CLAUSES; h0] h1 in
  let h2red = REWRITE_RULE[h1'; ADD_CLAUSES] h2' in
  let h3 = SPECL [n; `2:num`] (CONJUNCT2 LOWDIGITS_CLAUSES) in
  let h3' = REWRITE_RULE[ARITH_RULE `2 + 1 = 3`;
                         ARITH_RULE `64 * 2 = 128`; DEV_2EXP128;
                         h2red] h3 in
  let id3 = REWRITE_RULE[ADD_CLAUSES] h3' in
  let rhs3 = snd (dest_eq (concl id3)) in
  let tgt3 = dev_mk_add big0
    (dev_mk_add (dev_mk_mul bnum big1)
                (dev_mk_mul b2num big2)) in
  let ac3 = AC ADD_AC (dev_mk_eq rhs3 tgt3) in
  GEN n (SYM (TRANS id3 ac3));;

(* XCII.608: term builders and context lookup helpers. *)
let dev_div_tm = `(DIV) : num -> num -> num`;;
let dev_mod_n_tm = `(MOD) : num -> num -> num`;;
let dev_le_op = fst (dest_comb (fst (dest_comb `(1:num) <= (2:num)`)));;
let dev_bignum_const, _ = dest_comb `bignum_of_wordlist [word 0:int64]`;;
let dev_val_const, _ = dest_comb `val (sum_s0:int64)`;;
let dev_word_const, _ = dest_comb `word (0:num):int64`;;
let dev_bitval_const, _ = dest_comb `bitval (F:bool)`;;
let dev_word_add_op =
  fst (dest_comb (fst (dest_comb `word_add (wa0:int64) (wa1:int64)`)));;
let dev_word_sub_op =
  fst (dest_comb (fst (dest_comb `word_sub (ws0:int64) (ws1:int64)`)));;
let dev_mk_bignum ws = mk_comb (dev_bignum_const, mk_list (ws,`:int64`));;
let dev_val_mk w = mk_comb (dev_val_const, w);;
let dev_word_mk n = mk_comb (dev_word_const, n);;
let dev_bitval_mk b = mk_comb (dev_bitval_const, b);;
let dev_wadd a b = mk_comb (mk_comb (dev_word_add_op, a), b);;
let dev_wsub a b = mk_comb (mk_comb (dev_word_sub_op, a), b);;
let dev_state k = mk_var("s" ^ string_of_int k, `:x86state`);;
let dev_sum k = mk_var("sum_s" ^ string_of_int k, `:int64`);;
let dev_carry k = mk_var("carry_s" ^ string_of_int k, `:bool`);;

let dev_find_asm asms pred msg =
  let rec go = function
    | [] -> failwith ("XCII608 missing " ^ msg)
    | (_, th) :: tl -> if pred th then th else go tl in
  go asms;;

let dev_req asms tm =
  dev_find_asm asms (fun th -> aconv (concl th) tm)
    ("asm: " ^ string_of_term tm);;

let rec dev_contains sub tm =
  if aconv sub tm then true
  else match tm with
    | Comb(f, a) -> dev_contains sub f || dev_contains sub a
    | Abs(_, b) -> dev_contains sub b
    | _ -> false;;

let dev_req_num_eq_containing asms sub =
  dev_find_asm asms
    (fun th ->
       let c = concl th in
       try
         let (l, _) = dest_eq c in
         type_of l = `:num` && dev_contains sub l
       with _ -> false)
    ("num eq containing: " ^ string_of_term sub);;

let dev_cancel_add th =
  let (l, r) = dest_eq (concl th) in
  let (la, lb) = dest_binop dev_add_tm l in
  let (a, x) = dest_binop dev_add_tm la in
  let (ra, rc) = dest_binop dev_add_tm r in
  let (y, x') = dest_binop dev_add_tm ra in
  if not (aconv x x') then failwith "cancel_add: no common summand";
  let ab = mk_binop dev_add_tm a lb in
  let yc = mk_binop dev_add_tm y rc in
  let l' = mk_binop dev_add_tm ab x in
  let r' = mk_binop dev_add_tm yc x in
  let lth = AC ADD_AC (dev_mk_eq l l') in
  let rth = AC ADD_AC (dev_mk_eq r r') in
  let eq = TRANS (SYM lth) (TRANS th rth) in
  let cancel = SPECL [ab; yc; x] EQ_ADD_RCANCEL in
  EQ_MP cancel eq;;

let dev_modulus_definition tm =
  match fst (dest_const tm) with
  | "n_dev_c1_n4" -> n_dev_c1_n4
  | "n_dev_c3_n4" -> n_dev_c3_n4
  | "n_dev_c1_n6" -> n_dev_c1_n6
  | "n_dev_c3_n6" -> n_dev_c3_n6
  | "n_dev_c1_n8" -> n_dev_c1_n8
  | "n_dev_c3_n8" -> n_dev_c3_n8
  | nm -> failwith ("XCII608 unknown modulus: " ^ nm);;

let dev_req_eq_lhs asms lhs =
  dev_find_asm asms
    (fun th ->
       try aconv (fst (dest_eq (concl th))) lhs with _ -> false)
    ("eq with lhs: " ^ string_of_term lhs);;

let dev_bnum = `18446744073709551616`;;
let dev_b2num = `340282366920938463463374607431768211456`;;
let dev_b3num = `6277101735386680763835789423207666416102355444464034512896`;;
let dev_enum = `115792089237316195423570985008687907853269984665640564039457584007913129639936`;;
let dev_nnum = `115792089237316195423570985008687907853269984665640564039457584007913129639935`;;

let dev_carry_tel B e0 e1 e2 e3 =
  let parse th =
    let (l, r) = dest_eq (concl th) in
    let (li, lmul) = dest_binop dev_add_tm l in
    let (bi, ci) = dest_binop dev_mul_tm lmul in
    if not (aconv bi B) then failwith "carry_tel: base mismatch";
    let (ui, prev) = dest_binop dev_add_tm r in
    (li, ci, ui, prev) in
  let (v0, c0, u0, cin) = parse e0 in
  let (v1, c1, u1, p1) = parse e1 in
  let (v2, c2, u2, p2) = parse e2 in
  let (v3, c3, u3, p3) = parse e3 in
  if not (aconv p1 c0 && aconv p2 c1 && aconv p3 c2) then
    failwith "carry_tel: chain discontinuity";
  let inst = SPECL [B; v0;v1;v2;v3; u0;u1;u2;u3; cin; c0;c1;c2;c3]
    DEV_WEIGHTED_CARRY_TELESCOPE in
  let prem = CONJ e0 (CONJ e1 (CONJ e2 e3)) in
  let tel = MP inst prem in
  REWRITE_RULE[DEV_B_EXP2; DEV_B_EXP3; DEV_B_EXP4] tel;;

let dev_carry_parts th =
  let (l, r) = dest_eq (concl th) in
  let (li, lmul) = dest_binop dev_add_tm l in
  let (_, ci) = dest_binop dev_mul_tm lmul in
  let (ui, prev) = dest_binop dev_add_tm r in
  (li, ci, ui, prev);;

let dev_ac_rewrite th l' r' =
  let (l, r) = dest_eq (concl th) in
  let t1 = AC ADD_AC (dev_mk_eq l' l) in
  let t2 = AC ADD_AC (dev_mk_eq r r') in
  TRANS t1 (TRANS th t2);;

let dev_weight4 v0 v1 v2 v3 =
  mk_binop dev_add_tm v0
    (mk_binop dev_add_tm (mk_binop dev_mul_tm dev_bnum v1)
      (mk_binop dev_add_tm (mk_binop dev_mul_tm dev_b2num v2)
        (mk_binop dev_mul_tm dev_b3num v3)));;

let rec dev_conj_list = function
  | [] -> failwith "conj_list: empty"
  | [x] -> x
  | x :: tl -> CONJ x (dev_conj_list tl);;

let dev_split_word_eq w_eq extra =
  let (l, r) = dest_eq (concl w_eq) in
  let (f, y) = dest_comb r in
  let (op, x) = dest_comb f in
  if not (aconv op dev_word_add_op) then failwith "split: not word_add";
  let inst = SPECL [x; y] DEV_WORDADD_SPLIT in
  let inst1 = REWRITE_RULE[SYM w_eq; DEV_VAL_WORD_BITVAL_64] inst in
  REWRITE_RULE extra inst1;;

let dev_pres_stage1 asms =
  let i = mk_var("i",`:num`) in
  let k = mk_var("k",`:num`) in
  let n = mk_var("n",`:num`) in
  let x = mk_var("x",`:int64`) in
  let s0 = dev_state 0 in
  let s4 = dev_state 4 in
  let s6 = dev_state 6 in
  let b0 = `read R8 (s0:x86state)` in
  let b1 = `read R9 (s0:x86state)` in
  let b2 = `read R10 (s0:x86state)` in
  let b3 = `read R11 (s0:x86state)` in
  let bm0 = dev_mk_bignum [b0;b1;b2;b3] in
  let hpre =
    dev_find_asm asms
      (fun th ->
         try
           let (l, r) = dest_eq (concl th) in
           aconv l bm0 &&
           (try ignore (dest_binop dev_mod_n_tm r); true with _ -> false)
         with _ -> false)
      "pre-state bignum identity" in
  let (_, hpre_rhs) = dest_eq (concl hpre) in
  let (_, nconst) = dest_binop dev_mod_n_tm hpre_rhs in
  let ndef = dev_modulus_definition nconst in
  (* pointer simplification and digit identification *)
  let hk = dev_req asms `(k:num) < 2 EXP 64` in
  let hi = dev_req asms `(i:num) < (k:num) - 4` in
  let bound = MP (SPECL [i; k; `2 EXP 64`] DEV_I1_LT_B) (CONJ hi hk) in
  let val_i1 = MP (SPEC (mk_binop dev_add_tm i (mk_small_numeral 1))
                    DEV_VAL_WORD_EQ_64) bound in
  let ptr_eq = MP (SPEC i DEV_WORD_LOAD_PTR) val_i1 in
  let hmem4 =
    dev_req asms
      `read (memory :> bytes ((x:int64), 8 * (k:num))) (s4:x86state) = (n:num)` in
  let bfm_eq =
    AP_THM (SPECL [k; x] BIGNUM_FROM_MEMORY_BYTES) s4 in
  let hmem4_bfm = TRANS bfm_eq hmem4 in
  let dg_inst = SPECL [k; x; s4; i] BIGDIGIT_BIGNUM_FROM_MEMORY in
  let dg_n = REWRITE_RULE[hmem4_bfm] dg_inst in
  let i_lt_k = MP (SPECL [i; k] DEV_I_LT_K) hi in
  let dg_val = REWRITE_RULE[i_lt_k; COND_CLAUSES] dg_n in
  let h139 =
    dev_req asms
      `read R8 (s6:x86state) =
       read (memory :>
         bytes64
         (word_add (x:int64)
           (word (8 * val (word (i + 1):int64) + 18446744073709551608))))
         (s4:x86state)` in
  let h139' = REWRITE_RULE[ptr_eq] h139 in
  let h139val = AP_TERM dev_val_const h139' in
  let digit_read = TRANS h139val (SYM dg_val) in
  let mem_val_digit =
    TRANS (SYM (AP_TERM dev_val_const h139)) digit_read in
  (* W7..W10 *)
  let h_vcf7 = dev_req asms `read CF (s7:x86state) <=> (carry_s7:bool)` in
  let cf7_b = AP_TERM dev_bitval_const h_vcf7 in
  let h_s7_read = dev_req asms `read R8 (s7:x86state) = (sum_s7:int64)` in
  let h_s7_add =
    dev_req asms
      `read R8 (s7:x86state) =
       word_add (read R8 (s6:x86state)) (read R15 (s6:x86state))` in
  let h_r15 =
    dev_req asms `read R15 (s6:x86state) = read R11 (s0:x86state)` in
  let w7 =
    TRANS (SYM h_s7_read) (REWRITE_RULE[h_r15] h_s7_add) in
  let w7_mem = REWRITE_RULE[h139] w7 in
  let val_mem7_rew = SYM (AP_TERM dev_val_const w7_mem) in
  (* W8 *)
  let h_vcf8 = dev_req asms `read CF (s8:x86state) <=> (carry_s8:bool)` in
  let cf8_b = AP_TERM dev_bitval_const h_vcf8 in
  let h_r9s7 = dev_req asms `read R9 (s7:x86state) = read R8 (s0:x86state)` in
  let h_s8_read = dev_req asms `read R9 (s8:x86state) = (sum_s8:int64)` in
  let h_s8_add =
    dev_req asms
      `read R9 (s8:x86state) =
       word_add (read R9 (s7:x86state))
         (word (bitval (read CF (s7:x86state))))` in
  let w8 =
    TRANS (SYM h_s8_read)
      (REWRITE_RULE[h_r9s7; cf7_b] h_s8_add) in
  let val_sum8_rew = SYM (AP_TERM dev_val_const w8) in
  (* W9 *)
  let h_vcf9 = dev_req asms `read CF (s9:x86state) <=> (carry_s9:bool)` in
  let cf9_b = AP_TERM dev_bitval_const h_vcf9 in
  let h_r10s8 = dev_req asms `read R10 (s8:x86state) = read R9 (s0:x86state)` in
  let h_s9_read = dev_req asms `read R10 (s9:x86state) = (sum_s9:int64)` in
  let h_s9_add =
    dev_req asms
      `read R10 (s9:x86state) =
       word_add (read R10 (s8:x86state))
         (word (bitval (read CF (s8:x86state))))` in
  let w9 =
    TRANS (SYM h_s9_read)
      (REWRITE_RULE[h_r10s8; cf8_b] h_s9_add) in
  let val_sum9_rew = SYM (AP_TERM dev_val_const w9) in
  (* W10 *)
  let h_r11s9 = dev_req asms `read R11 (s9:x86state) = read R10 (s0:x86state)` in
  let h_s10_read = dev_req asms `read R11 (s10:x86state) = (sum_s10:int64)` in
  let h_s10_add =
    dev_req asms
      `read R11 (s10:x86state) =
       word_add (read R11 (s9:x86state))
         (word (bitval (read CF (s9:x86state))))` in
  let w10 =
    TRANS (SYM h_s10_read)
      (REWRITE_RULE[h_r11s9; cf9_b] h_s10_add) in
  let val_sum10_rew = SYM (AP_TERM dev_val_const w10) in
  (* W12..W15, fold 2 *)
  let h_s12_read = dev_req asms `read R8 (s12:x86state) = (sum_s12:int64)` in
  let h_s12_add =
    dev_req asms
      `read R8 (s12:x86state) =
       word_add (read R8 (s11:x86state)) (read RBP (s11:x86state))` in
  let h_r8s11 = dev_req asms `read R8 (s11:x86state) = (sum_s7:int64)` in
  let h_rbps11 =
    dev_req asms
      `read RBP (s11:x86state) = word (bitval (carry_s10:bool))` in
  let w12 =
    TRANS (SYM h_s12_read)
      (REWRITE_RULE[h_r8s11; h_rbps11] h_s12_add) in
  let h_s13_read = dev_req asms `read R9 (s13:x86state) = (sum_s13:int64)` in
  let h_s13_add =
    dev_req asms
      `read R9 (s13:x86state) =
       word_add (read R9 (s12:x86state))
         (word (bitval (read CF (s12:x86state))))` in
  let h_r9s12 = dev_req asms `read R9 (s12:x86state) = (sum_s8:int64)` in
  let w13 =
    TRANS (SYM h_s13_read) (REWRITE_RULE[h_r9s12] h_s13_add) in
  let h_s14_read = dev_req asms `read R10 (s14:x86state) = (sum_s14:int64)` in
  let h_s14_add =
    dev_req asms
      `read R10 (s14:x86state) =
       word_add (read R10 (s13:x86state))
         (word (bitval (read CF (s13:x86state))))` in
  let h_r10s13 = dev_req asms `read R10 (s13:x86state) = (sum_s9:int64)` in
  let w14 =
    TRANS (SYM h_s14_read) (REWRITE_RULE[h_r10s13] h_s14_add) in
  let h_s15_read = dev_req asms `read R11 (s15:x86state) = (sum_s15:int64)` in
  let h_s15_add =
    dev_req asms
      `read R11 (s15:x86state) =
       word_add (read R11 (s14:x86state))
         (word (bitval (read CF (s14:x86state))))` in
  let h_r11s14 = dev_req asms `read R11 (s14:x86state) = (sum_s10:int64)` in
  let w15 =
    TRANS (SYM h_s15_read) (REWRITE_RULE[h_r11s14] h_s15_add) in
  (* W16..W19, add-one stage *)
  let h_vcf16 = dev_req asms `read CF (s16:x86state) <=> (carry_s16:bool)` in
  let cf16_b = AP_TERM dev_bitval_const h_vcf16 in
  let h_s16_read = dev_req asms `read R8 (s16:x86state) = (sum_s16:int64)` in
  let h_s16_add =
    dev_req asms
      `read R8 (s16:x86state) = word_add (read R8 (s15:x86state)) (word 1)` in
  let h_r8s15 = dev_req asms `read R8 (s15:x86state) = (sum_s12:int64)` in
  let w16 =
    TRANS (SYM h_s16_read) (REWRITE_RULE[h_r8s15] h_s16_add) in
  let h_vcf17 = dev_req asms `read CF (s17:x86state) <=> (carry_s17:bool)` in
  let cf17_b = AP_TERM dev_bitval_const h_vcf17 in
  let h_s17_read = dev_req asms `read R9 (s17:x86state) = (sum_s17:int64)` in
  let h_s17_add =
    dev_req asms
      `read R9 (s17:x86state) =
       word_add (read R9 (s16:x86state))
         (word (bitval (read CF (s16:x86state))))` in
  let h_r9s16 = dev_req asms `read R9 (s16:x86state) = (sum_s13:int64)` in
  let w17 =
    TRANS (SYM h_s17_read)
      (REWRITE_RULE[h_r9s16; cf16_b] h_s17_add) in
  let h_vcf18 = dev_req asms `read CF (s18:x86state) <=> (carry_s18:bool)` in
  let cf18_b = AP_TERM dev_bitval_const h_vcf18 in
  let h_s18_read = dev_req asms `read R10 (s18:x86state) = (sum_s18:int64)` in
  let h_s18_add =
    dev_req asms
      `read R10 (s18:x86state) =
       word_add (read R10 (s17:x86state))
         (word (bitval (read CF (s17:x86state))))` in
  let h_r10s17 = dev_req asms `read R10 (s17:x86state) = (sum_s14:int64)` in
  let w18 =
    TRANS (SYM h_s18_read)
      (REWRITE_RULE[h_r10s17; cf17_b] h_s18_add) in
  let h_vcf19 = dev_req asms `read CF (s19:x86state) <=> (carry_s19:bool)` in
  let cf19_b = AP_TERM dev_bitval_const h_vcf19 in
  let h_s19_read = dev_req asms `read R11 (s19:x86state) = (sum_s19:int64)` in
  let h_s19_add =
    dev_req asms
      `read R11 (s19:x86state) =
       word_add (read R11 (s18:x86state))
         (word (bitval (read CF (s18:x86state))))` in
  let h_r11s18 = dev_req asms `read R11 (s18:x86state) = (sum_s15:int64)` in
  let w19 =
    TRANS (SYM h_s19_read)
      (REWRITE_RULE[h_r11s18; cf18_b] h_s19_add) in
  (* fold-2 flags and splits *)
  let val_sum k = dev_val_mk (dev_sum k) in
  let bc k = dev_bitval_mk (dev_carry k) in
  let addn a b = mk_binop dev_add_tm a b in
  let divb t = mk_binop dev_div_tm t dev_bnum in
  let h_cf12_raw = dev_req_eq_lhs asms `read CF (s12:x86state)` in
  let cf12 =
    REWRITE_RULE[DEV_TWO64; val_mem7_rew; DEV_VAL_WORD_BITVAL_64] h_cf12_raw in
  let x12 = addn (val_sum 7) (bc 10) in
  let p12 = mk_binop dev_le_op dev_bnum x12 in
  if not (aconv (snd (dest_eq (concl cf12))) p12) then
    failwith ("cf12 unexpected: " ^ string_of_term (concl cf12));
  let k12 = divb x12 in
  let bound7 = SPEC (dev_sum 7) DEV_VAL_BOUND_B in
  let bound10 = SPEC (dev_carry 10) BITVAL_BOUND in
  let x12_bound =
    MP (SPECL [dev_bnum; val_sum 7; bc 10] DEV_SUM_BITVAL_BOUND)
      (CONJ DEV_ONE_LT_B (CONJ bound7 bound10)) in
  let bitvalP12_eq = MP (SPECL [x12; dev_bnum] BITVAL_LE_DIV) x12_bound in
  let k12_cf = TRANS (AP_TERM dev_bitval_const cf12) bitvalP12_eq in
  let bitvalP12_rew = TRANS (SYM (AP_TERM dev_bitval_const cf12)) k12_cf in
  let k12_le1 =
    REWRITE_RULE[k12_cf] (SPEC `read CF (s12:x86state)` BITVAL_BOUND) in
  let h_cf13_raw = dev_req_eq_lhs asms `read CF (s13:x86state)` in
  let cf13_1 =
    REWRITE_RULE[DEV_TWO64; val_sum8_rew; val_mem7_rew; DEV_VAL_WORD_BITVAL_64]
      h_cf13_raw in
  let cf13 = REWRITE_RULE[bitvalP12_rew; ADD_CLAUSES] cf13_1 in
  let x13 = addn (val_sum 8) k12 in
  let p13 = mk_binop dev_le_op dev_bnum x13 in
  if not (aconv (snd (dest_eq (concl cf13))) p13) then
    failwith ("cf13 unexpected: " ^ string_of_term (concl cf13));
  let k13 = divb x13 in
  let bound8 = SPEC (dev_sum 8) DEV_VAL_BOUND_B in
  let x13_bound =
    MP (SPECL [dev_bnum; val_sum 8; k12] DEV_SUM_BITVAL_BOUND)
      (CONJ DEV_ONE_LT_B (CONJ bound8 k12_le1)) in
  let bitvalP13_eq = MP (SPECL [x13; dev_bnum] BITVAL_LE_DIV) x13_bound in
  let k13_cf = TRANS (AP_TERM dev_bitval_const cf13) bitvalP13_eq in
  let bitvalP13_rew = TRANS (SYM (AP_TERM dev_bitval_const cf13)) k13_cf in
  let k13_le1 =
    REWRITE_RULE[k13_cf] (SPEC `read CF (s13:x86state)` BITVAL_BOUND) in
  let h_cf14_raw = dev_req_eq_lhs asms `read CF (s14:x86state)` in
  let cf14_1 =
    REWRITE_RULE[DEV_TWO64; val_sum9_rew; val_sum8_rew; val_mem7_rew;
                 DEV_VAL_WORD_BITVAL_64] h_cf14_raw in
  let cf14_2 = REWRITE_RULE[bitvalP12_rew; ADD_CLAUSES] cf14_1 in
  let cf14 = REWRITE_RULE[bitvalP13_rew] cf14_2 in
  let x14 = addn (val_sum 9) k13 in
  let p14 = mk_binop dev_le_op dev_bnum x14 in
  if not (aconv (snd (dest_eq (concl cf14))) p14) then
    failwith ("cf14 unexpected: " ^ string_of_term (concl cf14));
  let k14 = divb x14 in
  let bound9 = SPEC (dev_sum 9) DEV_VAL_BOUND_B in
  let x14_bound =
    MP (SPECL [dev_bnum; val_sum 9; k13] DEV_SUM_BITVAL_BOUND)
      (CONJ DEV_ONE_LT_B (CONJ bound9 k13_le1)) in
  let bitvalP14_eq = MP (SPECL [x14; dev_bnum] BITVAL_LE_DIV) x14_bound in
  let k14_cf = TRANS (AP_TERM dev_bitval_const cf14) bitvalP14_eq in
  let bitvalP14_rew = TRANS (SYM (AP_TERM dev_bitval_const cf14)) k14_cf in
  let k14_le1 =
    REWRITE_RULE[k14_cf] (SPEC `read CF (s14:x86state)` BITVAL_BOUND) in
  let f12 = dev_split_word_eq w12 [] in
  let f13 = dev_split_word_eq w13 [k12_cf] in
  let f14 = dev_split_word_eq w14 [k13_cf] in
  let f15 = dev_split_word_eq w15 [k14_cf] in
  let fold2_tel = dev_carry_tel dev_bnum f12 f13 f14 f15 in
  let t k = dev_req_num_eq_containing asms (dev_val_mk (dev_sum k)) in
  let val_sum k = dev_val_mk (dev_sum k) in
  let bc k = dev_bitval_mk (dev_carry k) in
  let addn a b = mk_binop dev_add_tm a b in
  let muln a b = mk_binop dev_mul_tm a b in
  let divb t = mk_binop dev_div_tm t dev_bnum in
  let reorder_rhs th r' =
    let r = snd (dest_eq (concl th)) in
    TRANS th (AC ADD_AC (dev_mk_eq r r')) in
  let d_term = snd (dest_eq (concl digit_read)) in
  (* stage A weighted telescope *)
  let e7_0 = REWRITE_RULE[mem_val_digit] (t 7) in
  let u0 = snd (dest_eq (concl e7_0)) in
  let add0 = SPEC u0 (ARITH_RULE `!x:num. x = x + 0`) in
  let e7 = TRANS e7_0 add0 in
  let e8 = TRANS (t 8) (SPECL [bc 7; dev_val_mk b0] ADD_SYM) in
  let e9 = TRANS (t 9) (SPECL [bc 8; dev_val_mk b1] ADD_SYM) in
  let e10 = TRANS (t 10) (SPECL [bc 9; dev_val_mk b2] ADD_SYM) in
  let stageA_raw = dev_carry_tel dev_bnum e7 e8 e9 e10 in
  let stageA = REWRITE_RULE[ADD_CLAUSES] stageA_raw in
  let c10t = bc 10 in
  let w1_t = dev_weight4 (val_sum 7) (val_sum 8) (val_sum 9) (val_sum 10) in
  let w_rest_eq = SPECL [b3;b0;b1;b2] DEV_BIGNUM4_NUM in
  let w_t = snd (dest_eq (concl w_rest_eq)) in
  let stageA_d = dev_ac_rewrite stageA
    (addn w1_t (muln dev_enum c10t)) (addn d_term w_t) in
  let d_bound = REWRITE_RULE[DEV_TWO64] (SPECL [n;i] BIGDIGIT_BOUND) in
  let w_bound =
    REWRITE_RULE[w_rest_eq] (SPECL [b3;b0;b1;b2] DEV_BIGNUM4_BOUND) in
  let bignum_w1_eq =
    SPECL [dev_sum 7;dev_sum 8;dev_sum 9;dev_sum 10] DEV_BIGNUM4_NUM in
  let w1_bound =
    REWRITE_RULE[bignum_w1_eq]
      (SPECL [dev_sum 7;dev_sum 8;dev_sum 9;dev_sum 10] DEV_BIGNUM4_BOUND) in
  let c10_bound = SPEC (dev_carry 10) BITVAL_BOUND in
  let terminal_bound =
    MP (SPECL [dev_bnum; dev_enum; w_t; w1_t; d_term; c10t]
          DEV_TERMINAL_BOUND)
      (dev_conj_list
         [DEV_ONE_LT_B; DEV_B_LT_E; d_bound; w_bound; w1_bound;
          stageA_d; c10_bound]) in
  (* add-one stage equations *)
  let t12 = t 12 in
  let t16 = t 16 in
  let a16 = dev_cancel_add (REWRITE_RULE[SYM t12] t16) in
  let add1_next k kprev =
    let tk = t k in
    let tkp = t kprev in
    let (lp, _) = dest_eq (concl tkp) in
    let rp = snd (dest_eq (concl tkp)) in
    let rk = snd (dest_eq (concl tk)) in
    let extra = bc (k - 1) in
    let e1 = AC ADD_AC (dev_mk_eq rk (addn extra rp)) in
    let t1 = TRANS tk e1 in
    let t2 = REWRITE_RULE[SYM tkp] t1 in
    let e2 = AC ADD_AC (dev_mk_eq (snd (dest_eq (concl t2))) (addn lp extra)) in
    let t3 = TRANS t2 e2 in
    dev_cancel_add t3 in
  let a17 = add1_next 17 13 in
  let a18 = add1_next 18 14 in
  let a19 = add1_next 19 15 in
  (* borrow/correction stage equations *)
  let one_mult = ARITH_RULE `!x:num. 1 * x = x` in
  let b23 = reorder_rhs (REWRITE_RULE[one_mult; SYM w16] (t 23))
    (addn (val_sum 16) (muln dev_bnum (bc 23))) in
  let b24 = reorder_rhs (REWRITE_RULE[one_mult; SYM w17] (t 24))
    (addn (val_sum 17) (muln dev_bnum (bc 24))) in
  let b25 = reorder_rhs (REWRITE_RULE[one_mult; SYM w18] (t 25))
    (addn (val_sum 18) (muln dev_bnum (bc 25))) in
  let b26 = reorder_rhs (REWRITE_RULE[one_mult; SYM w19] (t 26))
    (addn (val_sum 19) (muln dev_bnum (bc 26))) in
  let (_, mask_t) = dest_binop dev_add_tm (fst (dest_eq (concl b23))) in
  let mask_calc = SPEC (dev_carry 19) DEV_MASK_VAL in
  let mask_sum =
    REWRITE_RULE[SYM mask_calc] (SPEC (dev_carry 19) DEV_MASK_ADD) in
  let mask_le1 =
    MP (SPECL [mask_t; bc 19]
          (ARITH_RULE `!m c:num. m + c = 1 ==> m <= 1`)) mask_sum in
  let f1_t = dev_weight4 (val_sum 12) (val_sum 13) (val_sum 14) (val_sum 15) in
  let f2_t = dev_weight4 (val_sum 16) (val_sum 17) (val_sum 18) (val_sum 19) in
  let add1_tel = dev_carry_tel dev_bnum a16 a17 a18 a19 in
  let add1_clean = dev_ac_rewrite add1_tel
    (addn f2_t (muln dev_enum (bc 19)))
    (addn f1_t (mk_small_numeral 1)) in
  let c19_bound = SPEC (dev_carry 19) BITVAL_BOUND in
  let mask_le_F2 =
    MP (SPECL [dev_enum; f1_t; f2_t; bc 19; mask_t] DEV_MASK_LE_F2)
      (dev_conj_list [c19_bound; mask_sum; add1_clean]) in
  let vb k = SPEC (dev_sum k) DEV_VAL_BOUND_B in
  let cb k = SPEC (dev_carry k) BITVAL_BOUND in
  let c26_zero =
    MP (SPECL [val_sum 16; val_sum 17; val_sum 18; val_sum 19;
               val_sum 23; val_sum 24; val_sum 25; val_sum 26;
               mask_t; bc 23; bc 24; bc 25; bc 26] DEV_BORROW_C26_ZERO)
      (dev_conj_list
         [vb 16; vb 17; vb 18; vb 19; vb 23; vb 24; vb 25; vb 26;
          cb 23; cb 24; cb 25; cb 26; mask_le1; mask_le_F2;
          b23; b24; b25; b26]) in
  let corr_inst =
    SPECL [val_sum 12; val_sum 13; val_sum 14; val_sum 15;
           val_sum 16; val_sum 17; val_sum 18; val_sum 19;
           val_sum 23; val_sum 24; val_sum 25; val_sum 26;
           mask_t; bc 16; bc 17; bc 18; bc 19; bc 23; bc 24; bc 25; bc 26]
      DEV_CORR_TELESCOPE in
  let corr_eq =
    MP corr_inst (dev_conj_list
      [a16; a17; a18; a19; b23; b24; b25; b26; mask_sum; c26_zero]) in
  let fin_t = dev_weight4 (val_sum 23) (val_sum 24) (val_sum 25) (val_sum 26) in
  let corr_clean = dev_ac_rewrite corr_eq
    (addn fin_t (muln dev_nnum (bc 19))) f1_t in
  let bignum_f1_eq =
    SPECL [dev_sum 12;dev_sum 13;dev_sum 14;dev_sum 15] DEV_BIGNUM4_NUM in
  let f1_bound =
    REWRITE_RULE[bignum_f1_eq]
      (SPECL [dev_sum 12;dev_sum 13;dev_sum 14;dev_sum 15] DEV_BIGNUM4_BOUND) in
  let bignum_f2_eq =
    SPECL [dev_sum 16;dev_sum 17;dev_sum 18;dev_sum 19] DEV_BIGNUM4_NUM in
  let f2_bound =
    REWRITE_RULE[bignum_f2_eq]
      (SPECL [dev_sum 16;dev_sum 17;dev_sum 18;dev_sum 19] DEV_BIGNUM4_BOUND) in
  let fin_lt =
    MP (SPECL [dev_enum; dev_nnum; fin_t; f1_t; f2_t; bc 19] DEV_FIN_LT)
      (dev_conj_list
         [DEV_ONE_LT_E; DEV_N_EQ_EM1; c19_bound; corr_clean;
          add1_clean; f2_bound; f1_bound]) in
  let fin_mod =
    MP (SPECL [dev_nnum; fin_t; f1_t; bc 19] DEV_FIN_MOD)
      (dev_conj_list [corr_clean; fin_lt; DEV_N_POS]) in
  (* fold-2 terminal carry and bridge *)
  let (v12, k12t, u7, c10f) = dev_carry_parts f12 in
  let (v13, k13t, u8, _) = dev_carry_parts f13 in
  let (v14, k14t, u9, _) = dev_carry_parts f14 in
  let (v15, k15t, u10, _) = dev_carry_parts f15 in
  let fold2_clean = dev_ac_rewrite fold2_tel
    (addn f1_t (muln dev_enum k15t)) (addn w1_t c10t) in
  let u5_term =
    addn u7 (addn (muln dev_bnum u8)
      (addn (muln dev_b2num u9)
        (addn (muln dev_b3num u10) c10t))) in
  let u5_eq = AC ADD_AC (dev_mk_eq (addn w1_t c10t) u5_term) in
  let terminal_bound_5 = REWRITE_RULE[u5_eq] terminal_bound in
  let ct_inst0 =
    SPECL [dev_bnum; v12; v13; v14; v15; u7; u8; u9; u10;
           c10t; k12t; k13t; k14t; k15t] DEV_TERMINAL_CARRY_ZERO in
  let ct_inst =
    REWRITE_RULE[DEV_B_EXP2; DEV_B_EXP3; DEV_B_EXP4] ct_inst0 in
  let k15_zero =
    MP ct_inst (dev_conj_list
      [DEV_ONE_LT_B; f1_bound; terminal_bound_5; f12; f13; f14; f15]) in
  let bridge_raw = REWRITE_RULE[k15_zero] fold2_clean in
  let bridge = REWRITE_RULE[MULT_CLAUSES; ADD_CLAUSES] bridge_raw in
  let n_eq_n1 = ARITH_RULE `!n:num. n = n * 1` in
  let c10_eq1 = SPEC c10t n_eq_n1 in
  let ap_bridge = AP_TERM (mk_comb(dev_add_tm, w1_t)) c10_eq1 in
  let bridge_rec = TRANS bridge ap_bridge in
  (* digit recurrence *)
  let b0v = dev_val_mk b0 in
  let b1v = dev_val_mk b1 in
  let b2v = dev_val_mk b2 in
  let b3v = dev_val_mk b3 in
  let m_term = dev_mk_bignum [b0;b1;b2;b3] in
  let m_bignum_eq = SPECL [b0;b1;b2;b3] DEV_BIGNUM4_NUM in
  let m_mul_eq =
    MK_COMB (AP_TERM dev_mul_tm m_bignum_eq, REFL dev_bnum) in
  let p1_lhs_eq =
    MK_COMB (AP_TERM dev_add_tm m_mul_eq, REFL d_term) in
  let tlo_t =
    addn d_term (addn (muln dev_bnum b0v)
      (addn (muln dev_b2num b1v) (muln dev_b3num b2v))) in
  let p1_id = SPECL [b0v;b1v;b2v;b3v;d_term] DEV_P1_ID in
  let p1 = TRANS p1_lhs_eq p1_id in
  let stageA_tlo = dev_ac_rewrite stageA_d
    (addn w1_t (muln dev_enum c10t)) (addn tlo_t b3v) in
  let stageA_rev = SYM stageA_tlo in
  let mul_comm = SPECL [dev_enum; c10t] MULT_SYM in
  let p2a = REWRITE_RULE[mul_comm] stageA_rev in
  let b3_eq1 = SPEC b3v n_eq_n1 in
  let ap_p2 = AP_TERM (mk_comb(dev_add_tm, tlo_t)) b3_eq1 in
  let p2 = TRANS (SYM ap_p2) p2a in
  let rec0 =
    SPECL [dev_bnum; mk_small_numeral 4; mk_small_numeral 1;
           m_term; d_term; tlo_t; b3v; c10t; w1_t; f1_t]
      DEV_DIGIT_RECURRENCE in
  let rec1 = REWRITE_RULE[DEV_B_EXP4; SYM DEV_N_EQ_EM1] rec0 in
  let rec_thm =
    MP rec1 (dev_conj_list [p1; p2; bridge_rec; DEV_ONE_LE_E]) in
  (* highdigit transport *)
  let nDIVpre =
    mk_binop dev_div_tm n
      (mk_binop dev_exp_tm (mk_small_numeral 2)
        (mk_binop dev_mul_tm (mk_small_numeral 64)
          (mk_binop dev_add_tm i (mk_small_numeral 1)))) in
  let hpre_num = REWRITE_RULE[ndef] hpre in
  let hstep_raw = SPECL [n; i] DEV_HIGHDIGIT_STEP in
  let hstep = REWRITE_RULE[highdigits; DEV_TWO64] hstep_raw in
  let hd_inst =
    SPECL [dev_bnum; dev_nnum; nDIVpre; d_term] DEV_HIGHDIGIT_MOD in
  let h_premul = MK_COMB (AP_TERM dev_mul_tm hpre_num, REFL dev_bnum) in
  let h_mul =
    TRANS h_premul
      (SPECL [mk_binop `(MOD) : num -> num -> num` nDIVpre dev_nnum;
              dev_bnum] MULT_SYM) in
  let h_inner = MK_COMB (AP_TERM dev_add_tm h_mul, REFL d_term) in
  let h_mod1 = MK_COMB (AP_TERM dev_mod_n_tm h_inner, REFL dev_nnum) in
  let h_t1 = TRANS h_mod1 hd_inst in
  let h_rhs = MK_COMB (AP_TERM dev_mod_n_tm (SYM hstep), REFL dev_nnum) in
  let high_transport = TRANS h_t1 h_rhs in
  (* final assembly *)
  let fin_to_target =
    TRANS (SYM fin_mod) (TRANS (SYM rec_thm) high_transport) in
  let fin_target_const = REWRITE_RULE[SYM ndef] fin_to_target in
  let bignum_fin_eq =
    SPECL [dev_sum 23;dev_sum 24;dev_sum 25;dev_sum 26] DEV_BIGNUM4_NUM in
  let bignum_target = TRANS bignum_fin_eq fin_target_const in
  let h_s23_read = dev_req asms `read R8 (s23:x86state) = (sum_s23:int64)` in
  let h_s23_sub =
    dev_req asms
      `read R8 (s23:x86state) =
       word_sub (read R8 (s22:x86state)) (read RBP (s22:x86state))` in
  let h_r8s22 = dev_req asms `read R8 (s22:x86state) = (sum_s16:int64)` in
  let h_rbps22 =
    dev_req asms
      `read RBP (s22:x86state) =
       word_and (word_not (word_neg (word (bitval (carry_s19:bool))))) (word 1)` in
  let eq_sum23 =
    TRANS (SYM h_s23_read)
      (REWRITE_RULE[h_r8s22; h_rbps22; w16] h_s23_sub) in
  let h_s25_read = dev_req asms `read R10 (s25:x86state) = (sum_s25:int64)` in
  let h_s25_sub =
    dev_req asms
      `read R10 (s25:x86state) =
       word_sub (read R10 (s24:x86state))
         (word (0 + bitval (read CF (s24:x86state))))` in
  let h_r10s24 =
    dev_req asms
      `read R10 (s24:x86state) =
       word_add (read R10 (s17:x86state))
         (word (bitval (read CF (s17:x86state))))` in
  let h_r10s17 = dev_req asms `read R10 (s17:x86state) = (sum_s14:int64)` in
  let h_cf24 = dev_req asms `read CF (s24:x86state) <=> (carry_s24:bool)` in
  let cf24_b = AP_TERM dev_bitval_const h_cf24 in
  let eq_sum25 =
    TRANS (SYM h_s25_read)
      (REWRITE_RULE[h_r10s24; h_r10s17; cf17_b; cf24_b] h_s25_sub) in
  let final_thm =
    REWRITE_RULE[eq_sum23; eq_sum25] bignum_target in
  ["final", final_thm];;

(* XCII.608: header initialisation / k=4 proof construction. *)
let dev_lt_op = fst (dest_comb (fst (dest_comb `(1:num) < (2:num)`)));;
let dev_sub_tm = `(-):num->num->num`;;
let dev_mk_sub a b = mk_binop dev_sub_tm a b;;
let dev_vs k = dev_val_mk (dev_sum k);;
let dev_bc k = dev_bitval_mk (dev_carry k);;
let dev_an a b = mk_binop dev_add_tm a b;;
let dev_mn a b = mk_binop dev_mul_tm a b;;
let dev_one_mult = ARITH_RULE `!x:num. 1 * x = x`;;
let dev_mp name th1 th2 =
  try MP th1 th2 with e ->
    failwith (name ^ ": " ^ Printexc.to_string e ^
              "\nANT: " ^ string_of_term (snd (dest_imp (concl th1))) ^
              "\nTH2: " ^ string_of_term (concl th2));;
let dev_trans name th1 th2 =
  try TRANS th1 th2 with e ->
    failwith (name ^ ": " ^ Printexc.to_string e ^
              "\nTH1: " ^ string_of_term (concl th1) ^
              "\nTH2: " ^ string_of_term (concl th2));;
let dev_jlt4 = List.map (fun j ->
  prove (mk_binop dev_lt_op (mk_small_numeral j) (mk_small_numeral 4),
         CONV_TAC NUM_REDUCE_CONV)) [0;1;2;3];;

let dev_reorder_add_rhs th newr =
  let (_, r) = dest_eq (concl th) in
  if aconv r newr then th
  else TRANS th (AC ADD_AC (dev_mk_eq r newr));;

let dev_extract_add_digit th =
  let (_, r) = dest_eq (concl th) in
  let (a, b) = dest_binop dev_add_tm r in
  let is_val t = try fst (dest_comb t) = dev_val_const with _ -> false in
  if is_val a then (a, b) else (b, a);;

let dev_read_ptr_state dword =
  let (rcomp, st) = dest_comb dword in
  let comp = rand rcomp in
  let rec find_ty ty tm =
    if type_of tm = ty then tm
    else match tm with
      | Comb(f, a) ->
          (try find_ty ty a with _ -> find_ty ty f)
      | Abs(_, b) -> find_ty ty b
      | _ -> failwith "dev_read_ptr_state: no ptr"
  in (find_ty `:int64` comp, st);;

let dev_header_core asms =
  let t k = dev_req_num_eq_containing asms (dev_val_mk (dev_sum k)) in
  let t9 = t 9 and t10 = t 10 and t11 = t 11 and t12 = t 12 in
  let (d0val,p9) = dev_extract_add_digit t9 in
  let (d1val,p10) = dev_extract_add_digit t10 in
  let (d2val,p11) = dev_extract_add_digit t11 in
  let (d3val,p12) = dev_extract_add_digit t12 in
  let dvals = [d0val; d1val; d2val; d3val] in
  let dwords = List.map (fun v ->
      match dest_comb v with
      | (f, w) when f = dev_val_const -> w
      | _ -> failwith "dev_header_core: digit not val") dvals in
  let e9 = dev_reorder_add_rhs t9 (dev_an d0val p9) in
  let e10 = dev_reorder_add_rhs t10 (dev_an d1val p10) in
  let e11 = dev_reorder_add_rhs t11 (dev_an d2val p11) in
  let e12 = dev_reorder_add_rhs t12 (dev_an d3val p12) in
  (* word-level sum equalities for the restore inline expressions *)
  let dwv = mk_var("dwv",`:int64`) in
  let h_s9 = dev_req asms `read R8 (s9:x86state) = (sum_s9:int64)` in
  let h_u9 = dev_req asms
    `read R8 (s9:x86state) = word_add (read R8 (s8:x86state)) (word 1)` in
  let h_p0 = dev_req asms (subst [List.nth dwords 0, dwv]
    `read R8 (s8:x86state) = (dwv:int64)`) in
  let w_eq9 = TRANS (SYM h_s9) (REWRITE_RULE[h_p0] h_u9) in
  let vr9 = SYM (AP_TERM dev_val_const w_eq9) in
  let h_s10 = dev_req asms `read R9 (s10:x86state) = (sum_s10:int64)` in
  let h_u10 = dev_req asms
    `read R9 (s10:x86state) = word_add (read R9 (s9:x86state)) (word (bitval (read CF (s9:x86state))))` in
  let h_p1 = dev_req asms (subst [List.nth dwords 1, dwv]
    `read R9 (s9:x86state) = (dwv:int64)`) in
  let h_cf9 = dev_req asms `read CF (s9:x86state) <=> (carry_s9:bool)` in
  let w_eq10 = TRANS (SYM h_s10)
    (REWRITE_RULE[h_p1; AP_TERM dev_bitval_const h_cf9] h_u10) in
  let vr10 = SYM (AP_TERM dev_val_const w_eq10) in
  let h_s11 = dev_req asms `read R10 (s11:x86state) = (sum_s11:int64)` in
  let h_u11 = dev_req asms
    `read R10 (s11:x86state) = word_add (read R10 (s10:x86state)) (word (bitval (read CF (s10:x86state))))` in
  let h_p2 = dev_req asms (subst [List.nth dwords 2, dwv]
    `read R10 (s10:x86state) = (dwv:int64)`) in
  let h_cf10 = dev_req asms `read CF (s10:x86state) <=> (carry_s10:bool)` in
  let w_eq11 = TRANS (SYM h_s11)
    (REWRITE_RULE[h_p2; AP_TERM dev_bitval_const h_cf10] h_u11) in
  let vr11 = SYM (AP_TERM dev_val_const w_eq11) in
  let h_s12 = dev_req asms `read R11 (s12:x86state) = (sum_s12:int64)` in
  let h_u12 = dev_req asms
    `read R11 (s12:x86state) = word_add (read R11 (s11:x86state)) (word (bitval (read CF (s11:x86state))))` in
  let h_p3 = dev_req asms (subst [List.nth dwords 3, dwv]
    `read R11 (s11:x86state) = (dwv:int64)`) in
  let h_cf11 = dev_req asms `read CF (s11:x86state) <=> (carry_s11:bool)` in
  let w_eq12 = TRANS (SYM h_s12)
    (REWRITE_RULE[h_p3; AP_TERM dev_bitval_const h_cf11] h_u12) in
  let vr12 = SYM (AP_TERM dev_val_const w_eq12) in
  (* restore equations *)
  let t16m = REWRITE_RULE[dev_one_mult] (t 16) in
  let (lhs16, _) = dest_eq (concl t16m) in
  let (_, mask_t) = dest_binop dev_add_tm lhs16 in
  let t16 = REWRITE_RULE[vr9] t16m in
  let t17 = REWRITE_RULE[dev_one_mult; vr10] (t 17) in
  let t18 = REWRITE_RULE[dev_one_mult; vr11] (t 18) in
  let t19 = REWRITE_RULE[dev_one_mult; vr12] (t 19) in
  let b16 = dev_ac_rewrite t16
    (dev_an (dev_vs 16) mask_t)
    (dev_an (dev_vs 9) (dev_mn dev_bnum (dev_bc 16))) in
  let b17 = dev_ac_rewrite t17
    (dev_an (dev_vs 17) (dev_bc 16))
    (dev_an (dev_vs 10) (dev_mn dev_bnum (dev_bc 17))) in
  let b18 = dev_ac_rewrite t18
    (dev_an (dev_vs 18) (dev_bc 17))
    (dev_an (dev_vs 11) (dev_mn dev_bnum (dev_bc 18))) in
  let b19 = dev_ac_rewrite t19
    (dev_an (dev_vs 19) (dev_bc 18))
    (dev_an (dev_vs 12) (dev_mn dev_bnum (dev_bc 19))) in
  (* add-chain telescope *)
  let add_tel = dev_carry_tel dev_bnum e9 e10 e11 e12 in
  let f1_t = dev_weight4 d0val d1val d2val d3val in
  let f2_t = dev_weight4 (dev_vs 9) (dev_vs 10) (dev_vs 11) (dev_vs 12) in
  let add1_clean = dev_ac_rewrite add_tel
    (dev_an f2_t (dev_mn dev_enum (dev_bc 12)))
    (dev_an f1_t (mk_small_numeral 1)) in
  (* mask facts *)
  let mask_calc = SPEC (dev_carry 12) DEV_MASK_VAL in
  let mask_sum = REWRITE_RULE[SYM mask_calc]
    (SPEC (dev_carry 12) DEV_MASK_ADD) in
  let cb k = SPEC (dev_carry k) BITVAL_BOUND in
  let vb k = SPEC (dev_sum k) DEV_VAL_BOUND_B in
  let mask_le1 = SPEC (dev_carry 12) DEV_MASK_LE1 in
  let mask_le_F2 = dev_mp "mask_le_F2"
    (SPECL [dev_enum; f1_t; f2_t; dev_bc 12; mask_t] DEV_MASK_LE_F2)
    (dev_conj_list [cb 12; mask_sum; add1_clean]) in
  let c_zero = dev_mp "c_zero"
    (SPECL [dev_vs 9; dev_vs 10; dev_vs 11; dev_vs 12;
            dev_vs 16; dev_vs 17; dev_vs 18; dev_vs 19;
            mask_t; dev_bc 16; dev_bc 17; dev_bc 18; dev_bc 19]
           DEV_BORROW_C26_ZERO)
    (dev_conj_list
       [vb 9; vb 10; vb 11; vb 12; vb 16; vb 17; vb 18; vb 19;
        cb 16; cb 17; cb 18; cb 19; mask_le1; mask_le_F2;
        b16; b17; b18; b19]) in
  let corr_inst = SPECL
    [d0val; d1val; d2val; d3val;
     dev_vs 9; dev_vs 10; dev_vs 11; dev_vs 12;
     dev_vs 16; dev_vs 17; dev_vs 18; dev_vs 19;
     mask_t; dev_bc 9; dev_bc 10; dev_bc 11; dev_bc 12;
     dev_bc 16; dev_bc 17; dev_bc 18; dev_bc 19]
    DEV_CORR_TELESCOPE in
  let corr_eq = dev_mp "corr_eq" corr_inst
    (dev_conj_list [e9; e10; e11; e12; b16; b17; b18; b19;
                    mask_sum; c_zero]) in
  let fin_t = dev_weight4 (dev_vs 16) (dev_vs 17) (dev_vs 18) (dev_vs 19) in
  let corr_clean = dev_ac_rewrite corr_eq
    (dev_an fin_t (dev_mn dev_nnum (dev_bc 12))) f1_t in
  let b4_bound words =
    let eq = SPECL words DEV_BIGNUM4_NUM in
    REWRITE_RULE[eq] (SPECL words DEV_BIGNUM4_BOUND) in
  let f1_bound = b4_bound dwords in
  let f2_bound = b4_bound [dev_sum 9; dev_sum 10; dev_sum 11; dev_sum 12] in
  let fin_lt = dev_mp "fin_lt"
    (SPECL [dev_enum; dev_nnum; fin_t; f1_t; f2_t; dev_bc 12] DEV_FIN_LT)
    (dev_conj_list [DEV_ONE_LT_E; DEV_N_EQ_EM1; cb 12; corr_clean;
                    add1_clean; f2_bound; f1_bound]) in
  let fin_mod = dev_mp "fin_mod"
    (SPECL [dev_nnum; fin_t; f1_t; dev_bc 12] DEV_FIN_MOD)
    (dev_conj_list [corr_clean; fin_lt; DEV_N_POS]) in
  (dvals, dwords, f1_t, fin_t, fin_mod, w_eq9, w_eq10, w_eq11, w_eq12, mask_t);;

let dev_digit_bigdigit asms branch j dval =
  let kt = mk_var("k",`:num`) in
  let xt = mk_var("x",`:int64`) in
  let s = dev_state (4 + j) in
  let sv = mk_var("sv",`:x86state`) in
  let hmem = dev_req asms (subst [s, sv]
    `read (memory :> bytes ((x:int64), 8 * (k:num))) (sv:x86state) = (n:num)`) in
  let bfm_eq = AP_THM (SPECL [kt; xt] BIGNUM_FROM_MEMORY_BYTES) s in
  let hmem_bfm = TRANS bfm_eq hmem in
  let i0 = dev_mk_sub kt (mk_small_numeral 4) in
  let idx = if j = 0 then i0 else dev_an i0 (mk_small_numeral j) in
  let dg = SPECL [kt; xt; s; idx] BIGDIGIT_BIGNUM_FROM_MEMORY in
  let dg1 = REWRITE_RULE[hmem_bfm] dg in
  let h4 = dev_req asms `4 <= (k:num)` in
  let ilt = if j = 0 then MP (SPEC kt DEV_IDX0_LT) h4
    else MP (SPECL [kt; mk_small_numeral j] DEV_IDXJ_LT)
           (CONJ h4 (List.nth dev_jlt4 j)) in
  let dg2 = REWRITE_RULE[ilt; COND_CLAUSES] dg1 in
  let (lhs_big, rhs_val) = dest_eq (concl dg2) in
  let (fval, dword') = dest_comb rhs_val in
  if not (fval = dev_val_const) then failwith "digit_bigdigit: rhs not val";
  let (ptr', st') = dev_read_ptr_state dword' in
  if not (aconv st' s) then failwith "digit_bigdigit: state mismatch";
  let dword = match dest_comb dval with
    | (f, w) when f = dev_val_const -> w
    | _ -> failwith "digit_bigdigit: dval not val" in
  let (ptr_j, stj) = dev_read_ptr_state dword in
  if not (aconv stj s) then failwith "digit_bigdigit: read state mismatch";
  let ptreq =
    if branch = "init" then begin
      let hk2 = dev_req asms `(k:num) < 2 EXP 64` in
      let hv = MP (SPEC kt DEV_VAL_SUB4) (CONJ h4 hk2) in
      let vterm = fst (dest_eq (concl hv)) in
      if j = 0 then begin
        let hv8 = AP_TERM (mk_comb(dev_mul_tm, mk_small_numeral 8)) hv in
        let weq = AP_TERM dev_word_const hv8 in
        let peq = AP_TERM (mk_comb(dev_word_add_op, xt)) weq in
        if not (aconv (fst (dest_eq (concl peq))) ptr_j) then
          failwith ("digit_bigdigit init j0 LHS: " ^
                    string_of_term (fst (dest_eq (concl peq))) ^
                    " vs " ^ string_of_term ptr_j);
        if not (aconv (snd (dest_eq (concl peq))) ptr') then
          failwith ("digit_bigdigit init j0 RHS: " ^
                    string_of_term (snd (dest_eq (concl peq))) ^
                    " vs " ^ string_of_term ptr');
        SYM peq
      end else begin
        let jnum = mk_small_numeral j in
        let ptn = SPECL [xt; vterm; jnum] DEV_PTR_NORM in
        let mul8lem = List.nth [DEV_8MUL1; DEV_8MUL2; DEV_8MUL3] (j - 1) in
        let ptn1 = REWRITE_RULE[mul8lem] ptn in
        if not (aconv (fst (dest_eq (concl ptn1))) ptr_j) then
          failwith ("digit_bigdigit init j LHS: " ^
                    string_of_term (fst (dest_eq (concl ptn1))) ^
                    " vs " ^ string_of_term ptr_j);
        let vj = MK_COMB (AP_TERM dev_add_tm hv, REFL jnum) in
        let mul8vj = AP_TERM (mk_comb(dev_mul_tm, mk_small_numeral 8)) vj in
        let wordvj = AP_TERM dev_word_const mul8vj in
        let addvj = AP_TERM (mk_comb(dev_word_add_op, xt)) wordvj in
        let peq = TRANS ptn1 addvj in
        if not (aconv (snd (dest_eq (concl peq))) ptr') then
          failwith ("digit_bigdigit init j RHS: " ^
                    string_of_term (snd (dest_eq (concl peq))) ^
                    " vs " ^ string_of_term ptr');
        SYM peq
      end
    end else begin
      let hk4 = dev_req asms `(k:num) = 4` in
      let rules = if j = 0 then
          [hk4; DEV_K4_IDX0; DEV_8MUL0; CONJUNCT1 WORD_ADD_0]
        else
          [hk4; List.nth [DEV_K4_IDX1; DEV_K4_IDX2; DEV_K4_IDX3] (j - 1);
           List.nth [DEV_8MUL1; DEV_8MUL2; DEV_8MUL3] (j - 1)] in
      let th = REFL ptr' in
      let th1 = CONV_RULE (LAND_CONV (REWRITE_CONV rules)) th in
      if not (aconv (fst (dest_eq (concl th1))) ptr_j) then
        failwith ("digit_bigdigit k4 j: " ^
                  string_of_term (fst (dest_eq (concl th1))) ^
                  " vs " ^ string_of_term ptr_j);
      SYM th1
    end
  in
  let dg3 = REWRITE_RULE[ptreq] dg2 in
  let eq_th = SYM dg3 in
  if not (aconv (fst (dest_eq (concl eq_th))) dval) then
    failwith ("digit_bigdigit final lhs: " ^
              string_of_term (fst (dest_eq (concl eq_th))) ^
              " vs " ^ string_of_term dval);
  eq_th;;

let dev_initial_relation asms branch dvals dwords =
  let kt = mk_var("k",`:num`) in
  let nt = mk_var("n",`:num`) in
  let h4 = dev_req asms `4 <= (k:num)` in
  let hnk = dev_req asms `(n:num) < 2 EXP (64 * (k:num))` in
  let i_term = dev_mk_sub kt (mk_small_numeral 4) in
  let hnk' = dev_mp "hnk_shift" (SPECL [nt; kt] DEV_HN_SHIFT)
    (CONJ h4 hnk) in
  let side = List.mapi (fun j _ ->
      dev_digit_bigdigit asms branch j (List.nth dvals j)) [0;1;2;3] in
  let hd = SPECL [nt; i_term;
                  List.nth dvals 0; List.nth dvals 1;
                  List.nth dvals 2; List.nth dvals 3] DEV_HIGHDIGITS4 in
  let prem = dev_conj_list
    [hnk'; List.nth side 0; List.nth side 1;
     List.nth side 2; List.nth side 3] in
  dev_mp "hd4" hd prem;;

let dev_list_elems t =
  let rec elems t =
    if is_const t && fst (dest_const t) = "NIL" then []
    else begin
      let (f, tl) = dest_comb t in
      let (c, hd) = dest_comb f in
      if is_const c && fst (dest_const c) = "CONS" then hd :: elems tl
      else failwith "dev_list_elems: bad list"
    end in
  elems t;;

let dev_init_elem_eq asms i dword g =
  let ssum = dev_sum (16 + i) in
  if aconv g ssum then REFL ssum
  else if i = 1 || i = 3 then begin
    let s21 = dev_state 21 in
    let sA = dev_state (if i = 1 then 16 else 18) in
    let sB = sA in
    let sC = dev_state (if i = 1 then 9 else 11) in
    let cvB = dev_carry (if i = 1 then 16 else 18) in
    let cvC = dev_carry (if i = 1 then 9 else 11) in
    let sv = mk_var("sv",`:x86state`) in
    let sav = mk_var("sav",`:x86state`) in
    let sbv = mk_var("sbv",`:x86state`) in
    let scv = mk_var("scv",`:x86state`) in
    let dwv = mk_var("dwv",`:int64`) in
    let cvbv = mk_var("cvbv",`:bool`) in
    let cvcv = mk_var("cvcv",`:bool`) in
    let binds = [s21, sv; sA, sav; sB, sbv; sC, scv;
                 dword, dwv; cvB, cvbv; cvC, cvcv] in
    let tm_sum, tm_def, tm_upd, tm_dig, tm_cfc, tm_cfb =
      if i = 1 then
        (`read R9 (sv:x86state) = (sum_s17:int64)`,
         `read R9 (sv:x86state) =
            word_sub (read R9 (sav:x86state))
              (word (0 + bitval (read CF (sbv:x86state))))`,
         `read R9 (sav:x86state) =
            word_add (read R9 (scv:x86state))
              (word (bitval (read CF (scv:x86state))))`,
         `read R9 (scv:x86state) = (dwv:int64)`,
         `read CF (scv:x86state) <=> (cvcv:bool)`,
         `read CF (sbv:x86state) <=> (cvbv:bool)`)
      else
        (`read R11 (sv:x86state) = (sum_s19:int64)`,
         `read R11 (sv:x86state) =
            word_sub (read R11 (sav:x86state))
              (word (0 + bitval (read CF (sbv:x86state))))`,
         `read R11 (sav:x86state) =
            word_add (read R11 (scv:x86state))
              (word (bitval (read CF (scv:x86state))))`,
         `read R11 (scv:x86state) = (dwv:int64)`,
         `read CF (scv:x86state) <=> (cvcv:bool)`,
         `read CF (sbv:x86state) <=> (cvbv:bool)`) in
    let h_sum = dev_req asms (subst binds tm_sum) in
    let h_def = dev_req asms (subst binds tm_def) in
    let h_upd = dev_req asms (subst binds tm_upd) in
    let h_dig = dev_req asms (subst binds tm_dig) in
    let h_cfc = dev_req asms (subst binds tm_cfc) in
    let h_cfb = dev_req asms (subst binds tm_cfb) in
    let upd = REWRITE_RULE[h_upd; h_dig;
                           AP_TERM dev_bitval_const h_cfc;
                           AP_TERM dev_bitval_const h_cfb] h_def in
    let eq_g_sum = TRANS (SYM upd) h_sum in
    if not (aconv (fst (dest_eq (concl eq_g_sum))) g) then
      failwith ("init_elem_eq lhs: " ^
                string_of_term (fst (dest_eq (concl eq_g_sum))) ^
                " vs " ^ string_of_term g);
    if not (aconv (snd (dest_eq (concl eq_g_sum))) ssum) then
      failwith ("init_elem_eq rhs: " ^
                string_of_term (snd (dest_eq (concl eq_g_sum))) ^
                " vs " ^ string_of_term ssum);
    eq_g_sum
  end else
    failwith ("dev_init_elem_eq unexpected element " ^ string_of_term g);;

let dev_init_bignum_goal asms goal =
  let (dvals, dwords, f1_t, fin_t, fin_mod, w_eq9, w_eq10, w_eq11, w_eq12, _) =
    dev_header_core asms in
  let f1_eq = dev_initial_relation asms "init" dvals dwords in
  let (lhs, rhs) = dest_eq goal in
  let (bconst, lis) = dest_comb lhs in
  if not (aconv bconst dev_bignum_const) then
    failwith "init_bignum: goal lhs not bignum";
  let gs = dev_list_elems lis in
  let (_, nconst) = dest_binop dev_mod_n_tm rhs in
  let ndef = dev_modulus_definition nconst in
  let elem_eqs = List.mapi (fun i g ->
      dev_init_elem_eq asms i (List.nth dwords i) g) gs in
  let g_val_eq = SPECL gs DEV_BIGNUM4_NUM in
  let lhs_to_wsum =
    CONV_RULE (RAND_CONV (REWRITE_CONV elem_eqs)) g_val_eq in
  let sum_is_fin =
    AC ADD_AC (dev_mk_eq (snd (dest_eq (concl lhs_to_wsum))) fin_t) in
  let lhs_to_fin = TRANS lhs_to_wsum sum_is_fin in
  let fin_mod_n = REWRITE_RULE[f1_eq; SYM ndef] (SYM fin_mod) in
  let final = TRANS lhs_to_fin fin_mod_n in
  if aconv (concl final) goal then final
  else failwith ("init_bignum mismatch\nGOAL: " ^ string_of_term goal ^
                 "\nTH: " ^ string_of_term (concl final));;

let dev_k4_goal asms goal =
  let (dvals, dwords, f1_t, fin_t, fin_mod, _, _, _, _, _) =
    dev_header_core asms in
  let f1_eq = dev_initial_relation asms "k4" dvals dwords in
  let hk4 = dev_req asms `(k:num) = 4` in
  let f1_eq_n = REWRITE_RULE[hk4; DEV_K4_DIV] f1_eq in
  let (lhs, rhs) = dest_eq goal in
  let (_, nconst) = dest_binop dev_mod_n_tm rhs in
  let ndef = dev_modulus_definition nconst in
  let fin_n = REWRITE_RULE[f1_eq_n; SYM ndef] (SYM fin_mod) in
  let lhs_fin = AC ADD_AC (dev_mk_eq lhs fin_t) in
  let final = TRANS lhs_fin fin_n in
  if aconv (concl final) goal then final
  else failwith ("k4 mismatch\nGOAL: " ^ string_of_term goal ^
                 "\nTH: " ^ string_of_term (concl final));;

let DEV_INIT_DUMP_TAC : tactic = fun (asms, goal) ->
  (Printf.printf "DUMP_GOAL: %s\n%!" (string_of_term goal);
   List.iteri
     (fun i (_, th) ->
        Printf.printf "DUMP_ASM %d: %s\n%!" i (string_of_term (concl th)))
     asms;
   ALL_TAC (asms, goal));;

let DEV_INIT_BIGNUM_TAC : tactic = fun (asms, goal) ->
  (try let th = dev_init_bignum_goal asms goal in
       Printf.printf "INIT_BIGNUM_CLOSED\n%!"; ACCEPT_TAC th (asms, goal)
   with e ->
     Printf.printf "INIT_BIGNUM_ERROR: %s\n%!" (Printexc.to_string e);
     raise e);;

let DEV_K4_TAC : tactic = fun (asms, goal) ->
  (try let th = dev_k4_goal asms goal in
       Printf.printf "K4_CLOSED\n%!"; ACCEPT_TAC th (asms, goal)
   with e ->
     Printf.printf "K4_ERROR: %s\n%!" (Printexc.to_string e);
     raise e);;

let dev_short_digit asms kv j =
  let kt = mk_var("k",`:num`) in
  let xt = mk_var("x",`:int64`) in
  let nt = mk_var("n",`:num`) in
  let sv = mk_var("sv",`:x86state`) in
  let sj = dev_state (9 + 4 * j) in
  let h_k = dev_req asms (dev_mk_eq kt (mk_small_numeral kv)) in
  let hmem = dev_req asms (subst [sj, sv]
    `read (memory :> bytes ((x:int64), 8 * (k:num))) (sv:x86state) = (n:num)`) in
  let ar8 = List.nth [DEV_8MUL1; DEV_8MUL2; DEV_8MUL3] (kv - 1) in
  let hmem' = REWRITE_RULE[h_k; ar8] hmem in
  let bfm0 = AP_THM (SPECL [mk_small_numeral kv; xt]
      BIGNUM_FROM_MEMORY_BYTES) sj in
  let bfm1 = REWRITE_RULE[ar8] bfm0 in
  let hmem_bfm = TRANS bfm1 hmem' in
  let dg = SPECL [mk_small_numeral kv; xt; sj; mk_small_numeral j]
      BIGDIGIT_BIGNUM_FROM_MEMORY in
  let ilt = prove (mk_binop dev_lt_op (mk_small_numeral j)
                            (mk_small_numeral kv),
                   CONV_TAC NUM_REDUCE_CONV) in
  let dg2 = REWRITE_RULE[hmem_bfm; ilt; COND_CLAUSES] dg in
  let mul8j = if j = 0 then DEV_8MUL0
    else List.nth [DEV_8MUL1; DEV_8MUL2] (j - 1) in
  let dg3 = REWRITE_RULE[mul8j; CONJUNCT1 WORD_ADD_0] dg2 in
  ignore nt; SYM dg3;;

let dev_short_tactic kv asms goal =
  let kt = mk_var("k",`:num`) in
  let nt = mk_var("n",`:num`) in
  let h_k = dev_req asms (dev_mk_eq kt (mk_small_numeral kv)) in
  let hnk = dev_req asms `(n:num) < 2 EXP (64 * (k:num))` in
  let (_, rhs) = dest_eq goal in
  let (_, nconst) = dest_binop dev_mod_n_tm rhs in
  let ndef = dev_modulus_definition nconst in
  let rules =
    if kv = 0 then begin
      let h_n0 = dev_mp "short_k0" (SPECL [nt; kt] DEV_K0_N0)
        (CONJ h_k hnk) in
      let mod0 = REWRITE_RULE[SYM ndef] DEV_ZERO_MOD_C1N4 in
      ignore mod0; [h_n0; mod0]
    end else begin
      let hlt = REWRITE_RULE[h_k] hnk in
      let blem = List.nth [DEV_SC_BOUND1; DEV_SC_BOUND2; DEV_SC_BOUND3] (kv - 1) in
      let hbound = dev_mp "short_bound" (SPECL [nt; kt] blem)
        (CONJ h_k hnk) in
      let mod_eq0 = dev_mp "short_mod"
        (SPECL [nt; `115792089237316195423570985008687907853269984665640564039457584007913129639935`] MOD_LT)
        hbound in
      let mod_eq = REWRITE_RULE[SYM ndef] mod_eq0 in
      let low_th =
        if kv = 1 then dev_mp "short_low1" (SPEC nt DEV_LOW1) hlt
        else if kv = 2 then
          dev_trans "short_low2"
            (SPEC nt (REWRITE_RULE[lowdigits] DEV_LOW2ID))
            (dev_mp "short_low2mod"
              (SPECL [nt; `2 EXP (64 * 2)`] MOD_LT) hlt)
        else
          dev_trans "short_low3"
            (SPEC nt (REWRITE_RULE[lowdigits] DEV_LOW3ID))
            (dev_mp "short_low3mod"
              (SPECL [nt; `2 EXP (64 * 3)`] MOD_LT) hlt) in
      let digs = List.map (fun j -> dev_short_digit asms kv j)
        (List.init kv (fun i -> i)) in
      digs @ [low_th; mod_eq]
    end in
  let conv = REWRITE_CONV rules goal in
  let (l, r) = dest_eq (concl conv) in
  if not (aconv l goal) then
    failwith ("short_conv lhs: " ^ string_of_term l);
  if aconv r `T` then EQ_MP (SYM conv) TRUTH
  else failwith ("short_goal_remaining: " ^ string_of_term r ^
                 "\nGOAL: " ^ string_of_term goal);;

let dev_short_tac kv : tactic = fun (asms, goal) ->
  (try let th = dev_short_tactic kv asms goal in
       Printf.printf "SHORT%d_CLOSED\n%!" kv;
       ACCEPT_TAC th (asms, goal)
   with e ->
     Printf.printf "SHORT%d_ERROR: %s\n%!" kv (Printexc.to_string e);
     raise e);;

let DEV_PRES_STAGE1_TAC : tactic = fun (asms, goal) ->
  (try
     let facts = dev_pres_stage1 asms in
     let th = List.assoc "final" facts in
     if aconv (concl th) goal then
       (Printf.printf "PRES_CLOSED\n%!"; ACCEPT_TAC th (asms, goal))
     else (
       Printf.printf "PRES_FINAL_MISMATCH\nGOAL: %s\nTH: %s\n%!"
         (string_of_term goal) (string_of_term (concl th));
       failwith "final theorem does not match goal")
   with e ->
     Printf.printf "PRES1_ERROR: %s\n%!" (Printexc.to_string e);
     raise e);;


(* ========================================================================= *)
(* XCII.609 -- width-generic variable-length mod corpus helpers.             *)
(*                                                                           *)
(* The L=4 derivations of XCII.608 were tied to concrete state/sum/carry      *)
(* numbers and 4-limb bounds.  Everything below parameterises the same       *)
(* construction by the limb count L and the result-register list, builds the *)
(* weighted-carry telescopes from the proved XCII.607 machinery, and never   *)
(* hard-codes a concrete state/sum/carry index.  No monolithic arithmetic    *)
(* tactic is applied to an expanded goal.                                    *)
(* ========================================================================= *)


let dvg_read64_op, dvg_r8_comp =
  let t = `read R8 (s0:x86state)` in
  let f = fst (dest_comb t) in
  (fst (dest_comb f), snd (dest_comb f));;

let dvg_readbool_op, dvg_cf_comp =
  let t = `read CF (s0:x86state)` in
  let f = fst (dest_comb t) in
  (fst (dest_comb f), snd (dest_comb f));;

let dvg_reg_ty = type_of dvg_r8_comp;;
let dvg_reg name = mk_const(name, []);;
let dvg_comp_of_read name = mk_const(name, []);;

let dvg_zf_comp =
  let t = `read ZF (s0:x86state)` in snd (dest_comb (fst (dest_comb t)));;
let dvg_r15 = dvg_reg "R15";;
let dvg_rbp = dvg_reg "RBP";;
let dvg_rdi = dvg_reg "RDI";;
let dvg_rcx = dvg_reg "RCX";;
let dvg_rsi = dvg_reg "RSI";;
let dvg_rdx = dvg_reg "RDX";;
let dvg_rax = dvg_reg "RAX";;

let dvg_wand_op =
  let t = `word_and (wa0:int64) (wa1:int64)` in
  fst (dest_comb (fst (dest_comb t)));;
let dvg_wnot_op =
  let t = `word_not (wa0:int64)` in fst (dest_comb t);;
let dvg_wneg_op =
  let t = `word_neg (wa0:int64)` in fst (dest_comb t);;
let dvg_beq_op = fst (dest_comb (fst (dest_comb `(T:bool) <=> (F:bool)`)));;

let dvg_read64 r s = mk_comb(mk_comb(dvg_read64_op, r), s);;
let dvg_readb f s = mk_comb(mk_comb(dvg_readbool_op, f), s);;
let dvg_read_cf s = dvg_readb dvg_cf_comp s;;
let dvg_read_zf s = dvg_readb dvg_zf_comp s;;
let dvg_mk_beq a b = mk_binop dvg_beq_op a b;;
let dvg_wadd a b = mk_comb(mk_comb(dev_word_add_op, a), b);;
let dvg_wsub a b = mk_comb(mk_comb(dev_word_sub_op, a), b);;
let dvg_wand a b = mk_comb(mk_comb(dvg_wand_op, a), b);;
let dvg_wnot a = mk_comb(dvg_wnot_op, a);;
let dvg_wneg a = mk_comb(dvg_wneg_op, a);;
let dvg_word_bitval b = dev_word_mk (dev_bitval_mk b);;
let dvg_word_carry k = dvg_word_bitval (dev_carry k);;
let dvg_word_of_num n = dev_word_mk n;;
let dvg_mul8 j =
  let tm = mk_binop dev_mul_tm `8:num` (mk_small_numeral j) in
  NUM_REDUCE_CONV tm;;
let dvg_num_mul_eq a b =
  NUM_REDUCE_CONV (mk_binop dev_eq_tm (mk_small_numeral a) (mk_small_numeral b));;
let dvg_ground tm = prove(tm, CONV_TAC NUM_REDUCE_CONV);;

let dvg_pow2_thm k =
  NUM_REDUCE_CONV (mk_binop dev_exp_tm `2:num` (mk_small_numeral k));;
let dvg_pow2_term k = snd (dest_eq (concl (dvg_pow2_thm k)));;
let dvg_bpow_term j = dvg_pow2_term (64 * j);;
let dvg_bpows = Array.init 9 (fun j -> dvg_bpow_term j);;

let dvg_pow2_minus1_term k =
  let tm = mk_binop dev_sub_tm
    (mk_binop dev_exp_tm `2:num` (mk_small_numeral k)) (mk_small_numeral 1) in
  snd (dest_eq (concl (NUM_REDUCE_CONV tm)));;

let dvg_pow2_minus_c_term k c =
  let tm = mk_binop dev_sub_tm
    (mk_binop dev_exp_tm `2:num` (mk_small_numeral k))
    (mk_small_numeral c) in
  snd (dest_eq (concl (NUM_REDUCE_CONV tm)));;

let dvg_cache : (string, thm) Hashtbl.t = Hashtbl.create 64;;
let dvg_cached key f =
  try Hashtbl.find dvg_cache key
  with Not_found -> let v = f () in Hashtbl.add dvg_cache key v; v;;

let dvg_weight_term j v =
  if j = 0 then v else mk_binop dev_mul_tm dvg_bpows.(j) v;;
let dvg_weighted ts =
  let rec go = function
    | [] -> failwith "dvg_weighted: empty"
    | [v] -> v
    | v :: tl -> mk_binop dev_add_tm v (go tl) in
  go (List.mapi dvg_weight_term ts);;

let dvg_bignum_num_rule L = dvg_cached ("bnum:" ^ string_of_int L) (fun () ->
  let vars = List.init L (fun j -> mk_var("x" ^ string_of_int j, `:int64`)) in
  let lhs = dev_mk_bignum vars in
  let rhs = dvg_weighted (List.map dev_val_mk vars) in
  let tm = list_mk_forall (vars, mk_binop dev_eq_tm lhs rhs) in
  prove(tm,
    REPEAT GEN_TAC THEN REWRITE_TAC[bignum_of_wordlist] THEN
    REWRITE_TAC[LEFT_ADD_DISTRIB; MULT_ASSOC] THEN
    CONV_TAC (ONCE_DEPTH_CONV NUM_REDUCE_CONV) THEN
    CONV_TAC NUM_RING));;

let dvg_bignum_bound_rule L = dvg_cached ("bbound:" ^ string_of_int L) (fun () ->
  let vars = List.init L (fun j -> mk_var("x" ^ string_of_int j, `:int64`)) in
  let lst = mk_list (vars, `:int64`) in
  let th0 = SPEC lst BIGNUM_OF_WORDLIST_BOUND_LENGTH in
  let th1 = CONV_RULE (RAND_CONV (RAND_CONV (RAND_CONV LENGTH_CONV))) th0 in
  let etm = mk_binop dev_exp_tm `2:num`
      (mk_binop dev_mul_tm `64:num` (mk_small_numeral L)) in
  let eth = NUM_REDUCE_CONV etm in
  let th2 = REWRITE_RULE[eth] th1 in
  GENL vars th2);;

let dvg_bignum_bound_at L words =
  let eq = SPECL words (dvg_bignum_num_rule L) in
  let b = SPECL words (dvg_bignum_bound_rule L) in
  REWRITE_RULE[eq] b;;

let dvg_highdigits_rule L = dvg_cached ("hd:" ^ string_of_int L) (fun () ->
  let n = mk_var("n", `:num`) and i = mk_var("i", `:num`) in
  let ds = List.init L (fun j -> mk_var("d" ^ string_of_int j, `:num`)) in
  let pos = List.init L (fun j ->
      if j = 0 then i else dev_mk_add i (mk_small_numeral j)) in
  let bigdigit = `bigdigit:num->num->num` in
  let mkbd k = mk_comb(mk_comb(bigdigit, n), k) in
  let bound = mk_binop dev_lt_op n
      (mk_binop dev_exp_tm `2:num`
         (mk_binop dev_mul_tm `64:num`
            (dev_mk_add i (mk_small_numeral L)))) in
  let eqs = List.map2 (fun d p -> mk_binop dev_eq_tm d (mkbd p)) ds pos in
  let ant = list_mk_conj (bound :: eqs) in
  let concl = mk_binop dev_eq_tm (dvg_weighted ds)
      (mk_binop `(DIV):num->num->num` n
         (mk_binop dev_exp_tm `2:num`
            (mk_binop dev_mul_tm `64:num` i))) in
  let tm = list_mk_forall (n :: i :: ds, mk_imp(ant, concl)) in
  let rec repeat_tac tac k =
    if k <= 0 then ALL_TAC else tac THEN repeat_tac tac (k - 1) in
  let rec nested_plus j t =
    if j = 0 then t else nested_plus (j - 1) (dev_mk_add t `1:num`) in
  let arith_pos = List.filter_map (fun j ->
      if j <= 1 then None else
        Some (ARITH_RULE (mk_binop dev_eq_tm (nested_plus j i)
          (dev_mk_add i (mk_small_numeral j)))))
      (List.init (L + 1) (fun j -> j)) in
  let pow_rules = List.filter_map (fun j ->
      if j = 0 then None else
        Some (NUM_REDUCE_CONV
          (mk_binop dev_exp_tm `2:num` (mk_small_numeral (64 * j)))))
      (List.init L (fun j -> j)) in
  let hdzero = mk_binop dev_eq_tm
      (mk_comb(mk_comb(`highdigits:num->num->num`, n), dev_mk_add i (mk_small_numeral L)))
      `0:num` in
  prove(tm,
    REPEAT GEN_TAC THEN REWRITE_TAC[GSYM highdigits] THEN STRIP_TAC THEN
    RULE_ASSUM_TAC (fun th -> try SYM th with _ -> th) THEN
    SUBGOAL_THEN hdzero ASSUME_TAC THENL
     [MATCH_MP_TAC HIGHDIGITS_ZERO THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
    repeat_tac (ONCE_REWRITE_TAC[HIGHDIGITS_STEP]) L THEN
    REWRITE_TAC arith_pos THEN
    ASM_REWRITE_TAC (ADD_CLAUSES :: pow_rules) THEN
    CONV_TAC NUM_RING));;

let dvg_p1_id_rule L = dvg_cached ("p1:" ^ string_of_int L) (fun () ->
  let vs = List.init L (fun j -> mk_var("b" ^ string_of_int j, `:num`)) in
  let d = mk_var("d", `:num`) in
  let E = dvg_bpows.(L) in
  let wb = dvg_weighted vs in
  let lhs = mk_binop dev_add_tm (mk_binop dev_mul_tm wb dev_bnum) d in
  let tlo_terms = d :: (List.init (max 0 (L - 1)) (fun j -> List.nth vs j)) in
  let tlo = dvg_weighted tlo_terms in
  let last = List.nth vs (L - 1) in
  let rhs = mk_binop dev_add_tm tlo (mk_binop dev_mul_tm last E) in
  let tm = list_mk_forall (vs @ [d], mk_binop dev_eq_tm lhs rhs) in
  prove(tm, REPEAT GEN_TAC THEN CONV_TAC NUM_RING));;

let dvg_pow2_rules L =
  List.map (fun j ->
      NUM_REDUCE_CONV
        (mk_binop dev_exp_tm `2:num` (mk_small_numeral (64 * j))))
    (List.init (max 0 (L - 1)) (fun i -> i + 1));;

let dvg_bexp_L_rule L = dvg_cached ("bexpL:" ^ string_of_int L) (fun () ->
  NUM_REDUCE_CONV (mk_binop dev_exp_tm dev_bnum (mk_small_numeral L)));;

let dvg_bexp_rules n =
  List.map (fun j ->
      NUM_REDUCE_CONV (mk_binop dev_exp_tm dev_bnum (mk_small_numeral j)))
    (List.init (max 0 (n - 1)) (fun i -> i + 2));;

let dvg_E_term L = dvg_bpows.(L);;
let dvg_NC_term L C = dvg_pow2_minus_c_term (64 * L) C;;
let dvg_N_term L = dvg_NC_term L 1;;

let dvg_B_lt_E L = dvg_cached ("BltE:" ^ string_of_int L) (fun () ->
  dvg_ground (mk_binop dev_lt_op dev_bnum (dvg_E_term L)));;
let dvg_one_lt_E L = dvg_cached ("oneLtE:" ^ string_of_int L) (fun () ->
  dvg_ground (mk_binop dev_lt_op `1:num` (dvg_E_term L)));;
let dvg_one_le_E L = dvg_cached ("oneLeE:" ^ string_of_int L) (fun () ->
  dvg_ground (mk_binop dev_le_op `1:num` (dvg_E_term L)));;
let dvg_N_pos L = dvg_cached ("Npos:" ^ string_of_int L) (fun () ->
  dvg_ground (mk_binop dev_lt_op `0:num` (dvg_N_term L)));;
let dvg_N_eq_EM1 L = dvg_cached ("Neq:" ^ string_of_int L) (fun () ->
  dvg_ground (mk_binop dev_eq_tm (dvg_N_term L)
    (mk_binop dev_sub_tm (dvg_E_term L) `1:num`)));;
let dvg_NC_pos L C = dvg_cached ("NposC:" ^ string_of_int L ^ ":" ^ string_of_int C) (fun () ->
  dvg_ground (mk_binop dev_lt_op `0:num` (dvg_NC_term L C)));;
let dvg_NC_eq_EMC L C = dvg_cached ("NeqC:" ^ string_of_int L ^ ":" ^ string_of_int C) (fun () ->
  dvg_ground (mk_binop dev_eq_tm (dvg_NC_term L C)
    (mk_binop dev_sub_tm (dvg_E_term L) (mk_small_numeral C))));;
let dvg_C_lt_B C = dvg_cached ("CltB:" ^ string_of_int C) (fun () ->
  dvg_ground (mk_binop dev_lt_op (mk_small_numeral C) dev_bnum));;
let dvg_C_le_E L C = dvg_cached ("CleE:" ^ string_of_int L ^ ":" ^ string_of_int C) (fun () ->
  dvg_ground (mk_binop dev_le_op (mk_small_numeral C) (dvg_E_term L)));;
let dvg_C_le_N L C = dvg_cached ("CleN:" ^ string_of_int L ^ ":" ^ string_of_int C) (fun () ->
  dvg_ground (mk_binop dev_le_op (mk_small_numeral C) (dvg_NC_term L C)));;
let dvg_CB_le_E L C = dvg_cached ("CBleE:" ^ string_of_int L ^ ":" ^ string_of_int C) (fun () ->
  dvg_ground (mk_binop dev_le_op
    (mk_binop dev_mul_tm (mk_small_numeral C) dev_bnum) (dvg_E_term L)));;

let dvg_val_word_rule C =
  MP (SPEC (mk_small_numeral C) DEV_VAL_WORD_EQ_64)
    (dvg_ground (mk_binop dev_lt_op (mk_small_numeral C)
      (mk_binop dev_exp_tm `2:num` (mk_small_numeral 64))));;

let dvg_bitval_mul_le = prove(
  `!C:num (b:bool). bitval b * C <= C`,
  REPEAT GEN_TAC THEN
  DISJ_CASES_TAC (SPEC `b:bool` BOOL_CASES_AX) THEN
  ASM_REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES] THEN ARITH_TAC);;

let dvg_bitval_mul_lt_B_gen = prove(
  `!C:num (b:bool). C < 2 EXP 64 ==> bitval b * C < 2 EXP 64`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  DISJ_CASES_TAC (SPEC `b:bool` BOOL_CASES_AX) THEN
  ASM_REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES] THEN ASM_ARITH_TAC);;

let dvg_sum_scaled_bound = prove(
  `!B C x b:num.
     1 < B /\ C < B /\ x < B /\ b <= 1 ==> x + b * C < 2 * B`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `b = 0 \/ b = 1` MP_TAC THENL
   [ASM_ARITH_TAC;
    DISCH_THEN(DISJ_CASES_THEN SUBST_ALL_TAC) THEN
    ASM_REWRITE_TAC[MULT_CLAUSES; ADD_CLAUSES] THEN ASM_ARITH_TAC]);;

let dvg_bC_C_le_E = prove(
  `!b C B E:num.
     b < B /\ 0 < C /\ C * B <= E ==> b * C + C <= E`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `b * C + C = (b + 1) * C` SUBST1_TAC THENL
   [REWRITE_TAC[RIGHT_ADD_DISTRIB; MULT_CLAUSES]; ALL_TAC] THEN
  SUBGOAL_THEN `(b + 1) * C <= B * C` ASSUME_TAC THENL
   [SIMP_TAC[LE_MULT_RCANCEL] THEN ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `B * C <= E` ASSUME_TAC THENL
   [SUBST1_TAC (SPECL [`B:num`; `C:num`] MULT_SYM) THEN ASM_REWRITE_TAC[];
    ALL_TAC] THEN
  MATCH_MP_TAC (SPECL [`(b + 1) * C`; `B * C`; `E:num`] LE_TRANS) THEN
  CONJ_TAC THENL [ASM_REWRITE_TAC[]; ASM_REWRITE_TAC[]]);;

let dvg_div_ident = prove(
  `!B X W c:num.
     1 < B /\ W < B /\ c <= 1 /\ X < 2 * B /\ W + B * c = X
     ==> c = X DIV B`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `c = 0 \/ c = 1` MP_TAC THENL
   [ASM_ARITH_TAC;
    DISCH_THEN(DISJ_CASES_THEN SUBST_ALL_TAC) THEN
    RULE_ASSUM_TAC (REWRITE_RULE[MULT_CLAUSES; ADD_CLAUSES]) THENL
     [CONV_TAC SYM_CONV THEN MATCH_MP_TAC DIV_LT THEN ASM_ARITH_TAC;
      ASM_REWRITE_TAC[MULT_CLAUSES; ADD_CLAUSES] THEN
      CONV_TAC SYM_CONV THEN MATCH_MP_TAC DIV_UNIQ THEN
      EXISTS_TAC `W:num` THEN REWRITE_TAC[MULT_CLAUSES] THEN
      CONJ_TAC THENL [ASM_ARITH_TAC; ASM_REWRITE_TAC[]]]]);;

let dvg_word_mul_small C =
  let b = mk_var("b",`:bool`) in
  let wb = dvg_word_of_num (dev_bitval_mk b) in
  let wc = dvg_word_of_num (mk_small_numeral C) in
  let vwm = INST_TYPE [`:64`,`:N`] VAL_WORD_MUL in
  let th0 = SPECL [wb; wc] vwm in
  let th1 = REWRITE_RULE[DIMINDEX_64; DEV_TWO64; DEV_VAL_WORD_BITVAL_64;
                         dvg_val_word_rule C] th0 in
  let ground_lt = dvg_ground (mk_binop dev_lt_op (mk_small_numeral C)
      (mk_binop dev_exp_tm `2:num` (mk_small_numeral 64))) in
  let bound = MP (SPEC b (SPEC (mk_small_numeral C)
      dvg_bitval_mul_lt_B_gen)) ground_lt in
  let bound_b = REWRITE_RULE[DEV_TWO64] bound in
  let prod = mk_binop dev_mul_tm (dev_bitval_mk b) (mk_small_numeral C) in
  let modlt = MP (SPECL [prod; dev_bnum] MOD_LT) bound_b in
  REWRITE_RULE[modlt] th1;;

let dvg_mul_split_val C xterm =
  let wc = dvg_word_of_num (mk_small_numeral C) in
  let th0 = SPECL [xterm; wc] ACCUMULATE_MUL in
  let th1 = REWRITE_RULE[DEV_TWO64; dvg_val_word_rule C] th0 in
  CONV_RULE (LAND_CONV (ONCE_REWRITE_CONV[ADD_SYM])) th1;;

let dvg_mask_val_gen = prove(
  `!C:num b:bool.
     C < 2 EXP 64 ==>
     val(word_and (word_not (word_neg (word (bitval b)))) (word C):int64) =
     C * (1 - bitval b)`,
  GEN_TAC THEN GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[WORD_NOT_MASK] THEN REWRITE_TAC[WORD_AND_MASK] THEN
  DISJ_CASES_TAC (SPEC `b:bool` BOOL_CASES_AX) THEN
  ASM_REWRITE_TAC[BITVAL_CLAUSES; VAL_WORD_0; MULT_CLAUSES; SUB_0] THEN
  REWRITE_TAC[VAL_WORD; DIMINDEX_64] THEN ASM_SIMP_TAC[MOD_LT] THEN ARITH_TAC);;

let dvg_mask_val_rule C =
  let b = mk_var("b",`:bool`) in
  let th = SPEC (mk_small_numeral C) dvg_mask_val_gen in
  let ground = dvg_ground (mk_binop dev_lt_op (mk_small_numeral C)
      (mk_binop dev_exp_tm `2:num` (mk_small_numeral 64))) in
  GEN b (MP (SPEC b th) ground);;

let dvg_mask_add_gen = prove(
  `!C:num (b:bool). C * (1 - bitval b) + C * bitval b = C`,
  GEN_TAC THEN GEN_TAC THEN
  DISJ_CASES_TAC (SPEC `b:bool` BOOL_CASES_AX) THEN
  ASM_REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES; SUB_0] THEN
  ARITH_TAC);;

let dvg_mask_add_rule C = SPEC (mk_small_numeral C) dvg_mask_add_gen;;
let dvg_L_lt_64 L = dvg_cached ("Llt64:" ^ string_of_int L) (fun () ->
  dvg_ground (mk_binop dev_lt_op (mk_small_numeral L)
    (mk_binop dev_exp_tm `2:num` (mk_small_numeral 64))));;
let dvg_L_pos L = dvg_cached ("Lpos:" ^ string_of_int L) (fun () ->
  dvg_ground (mk_binop dev_lt_op `0:num` (mk_small_numeral L)));;

let dvg_mod_defs = [
  "n_dev_c1_n4", n_dev_c1_n4; "n_dev_c3_n4", n_dev_c3_n4;
  "n_dev_c1_n6", n_dev_c1_n6; "n_dev_c3_n6", n_dev_c3_n6;
  "n_dev_c1_n8", n_dev_c1_n8; "n_dev_c3_n8", n_dev_c3_n8 ];;

let dvg_modulus_def L C =
  let nm = "n_dev_c" ^ string_of_int C ^ "_n" ^ string_of_int L in
  try List.assoc nm dvg_mod_defs
  with Not_found -> failwith ("XCII610 unknown modulus name: " ^ nm);;

let dvg_c1_modulus_def L = dvg_modulus_def L 1;;

let dvg_check_modulus L C ndef =
  let (_, rhs) = dest_eq (concl ndef) in
  if not (aconv rhs (dvg_NC_term L C)) then
    failwith ("XCII610 unsupported modulus (expected B^L - " ^
              string_of_int C ^ "): " ^ string_of_term rhs);
  rhs;;

let dvg_check_c1_modulus L ndef = dvg_check_modulus L 1 ndef;;

let dvg_ndef_for_goal L C nconst =
  let nm = try fst (dest_const nconst) with _ -> "" in
  let def =
    try List.assoc nm dvg_mod_defs
    with Not_found -> failwith ("XCII610 unknown modulus const: " ^ nm) in
  ignore (dvg_check_modulus L C def);
  def;;

let dvg_mod_const_for L C =
  let def = dvg_modulus_def L C in
  fst (dest_eq (concl def));;

let dvg_carry_tel_n B n eqs =
  let tel = dev_weighted_carry_chain B eqs in
  REWRITE_RULE (dvg_bexp_rules n) tel;;

(* Generic ground/wrapper arithmetic facts. *)
let dvg_corr_algebra = prove(
  `!E C A D G mask a:num.
      0 < E /\ C <= E /\ a <= 1 /\ mask + C * a = C /\
      A + E * a = D + C /\ A = G + mask
      ==> G + (E - C) * a = D`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `a = 0 \/ a = 1` MP_TAC THENL
   [ASM_ARITH_TAC; DISCH_THEN(DISJ_CASES_THEN SUBST_ALL_TAC)] THEN
  ASM_REWRITE_TAC[MULT_CLAUSES; ADD_CLAUSES] THEN
  ASM_ARITH_TAC);;

let dvg_mask_le_F2_rule = prove(
  `!E C F1 F2 c mask:num.
      C <= E /\ c <= 1 /\ mask + C * c = C /\ F2 + E * c = F1 + C
      ==> mask <= F2`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `c = 0 \/ c = 1` MP_TAC THENL
   [ASM_ARITH_TAC;
    DISCH_THEN(DISJ_CASES_THEN SUBST_ALL_TAC) THEN
    ASM_REWRITE_TAC[MULT_CLAUSES; ADD_CLAUSES] THEN ASM_ARITH_TAC]);;

let dvg_fin_lt_rule = prove(
  `!E C N Fin F1 F2 c:num.
      0 < E /\ C <= E /\ C <= N /\ N = E - C /\ c <= 1 /\
      Fin + N * c = F1 /\ F2 + E * c = F1 + C /\
      F2 < E /\ F1 < E
      ==> Fin < N`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `c = 0 \/ c = 1` MP_TAC THENL
   [ASM_ARITH_TAC;
    DISCH_THEN(DISJ_CASES_THEN SUBST_ALL_TAC) THEN
    ASM_REWRITE_TAC[MULT_CLAUSES; ADD_CLAUSES] THEN ASM_ARITH_TAC]);;

let dvg_terminal_bound_C = prove(
  `!E C tlo w1 bc c:num.
      tlo < E /\ w1 < E /\ c <= 1 /\
      w1 + E * c = tlo + bc /\ bc + C <= E
      ==> w1 + c * C < E`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `c = 0 \/ c = 1` MP_TAC THENL
   [ASM_ARITH_TAC;
    DISCH_THEN(DISJ_CASES_THEN SUBST_ALL_TAC) THEN
    ASM_REWRITE_TAC[MULT_CLAUSES; ADD_CLAUSES] THEN ASM_ARITH_TAC]);;

let dvg_borrow_zero =
  let E = mk_var("E", `:num`) and A = mk_var("A", `:num`)
  and G = mk_var("G", `:num`) and mask = mk_var("mask", `:num`)
  and b = mk_var("b", `:num`) in
  let lt a b = mk_binop dev_lt_op a b in
  let le a b = mk_binop dev_le_op a b in
  let hE = lt `0:num` E in
  let hmask = le mask A in
  let hGl = lt G E in
  let heq = mk_binop dev_eq_tm (dev_mk_add G mask)
      (dev_mk_add A (dev_mk_mul E b)) in
  let ant = mk_conj(hE, mk_conj(hmask, mk_conj(hGl, heq))) in
  let h = ASSUME ant in
  let ghE = CONJUNCT1 h in
  let r1 = CONJUNCT2 h in
  let ghmask = CONJUNCT1 r1 in
  let r2 = CONJUNCT2 r1 in
  let ghGl = CONJUNCT1 r2 in
  let gheq = CONJUNCT2 r2 in
  let x = mk_binop dev_sub_tm A mask in
  let eb = mk_binop dev_mul_tm E b in
  let arith1 = ARITH_RULE
    `!A mask G x:num. mask <= A /\ G + mask = A + x ==> G = (A - mask) + x` in
  let hxeq = MP (SPECL [A; mask; G; eb] arith1) (CONJ ghmask gheq) in
  let arith2 = ARITH_RULE `!x y z:num. x + y = z ==> x <= z` in
  let hxle = MP (SPECL [x; eb; G] arith2) (SYM hxeq) in
  let hxlt = MP (SPECL [x; G; E] LET_TRANS) (CONJ hxle ghGl) in
  let hz = MP (SPECL [E; x; G; b] DEV_CARRY_ZERO_BOUND)
      (CONJ ghE (CONJ hxlt (CONJ ghGl (SYM hxeq)))) in
  GENL [E; A; G; mask; b] (DISCH ant hz);;

let dvg_mult_cancel = prove(
  `!B s a b:num. 1 < B /\ s + B * a = s + B * b ==> a = b`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `B * a = B * b` ASSUME_TAC THENL
   [ACCEPT_TAC (EQ_MP (SPECL [`s:num`; `B * a:num`; `B * b:num`]
       EQ_ADD_LCANCEL) (ASSUME `s + B * a = s + B * b`));
    ALL_TAC] THEN
  SUBGOAL_THEN `B = 0 \/ (a:num) = (b:num)` ASSUME_TAC THENL
   [ACCEPT_TAC (EQ_MP (SPECL [`B:num`; `a:num`; `b:num`]
       EQ_MULT_LCANCEL) (ASSUME `B * a = B * b`));
    ALL_TAC] THEN
  DISJ_CASES_TAC (ASSUME `B = 0 \/ (a:num) = (b:num)`) THENL
   [UNDISCH_TAC `1 < B` THEN ASM_REWRITE_TAC[] THEN ARITH_TAC;
    ASM_REWRITE_TAC[]]);;

let dvg_word_sub_gen = prove(
  `!L:num. L < 2 EXP 64 ==> !k:num.
      L <= k /\ k < 2 EXP 64
      ==> word_sub (word k:int64) (word L:int64) = word (k - L)`,
  GEN_TAC THEN DISCH_TAC THEN GEN_TAC THEN STRIP_TAC THEN
  REWRITE_TAC[GSYM VAL_EQ; VAL_WORD_SUB_CASES; DIMINDEX_64] THEN
  SUBGOAL_THEN `val(word k:int64) = k /\ val(word L:int64) = L`
    (CONJUNCTS_THEN SUBST1_TAC) THENL
   [CONJ_TAC THENL
     [MATCH_MP_TAC VAL_WORD_EQ THEN REWRITE_TAC[DIMINDEX_64] THEN
      ASM_REWRITE_TAC[];
      MATCH_MP_TAC VAL_WORD_EQ THEN REWRITE_TAC[DIMINDEX_64] THEN
      ASM_REWRITE_TAC[]];
    ALL_TAC] THEN
  SUBGOAL_THEN `val(word (k - L):int64) = k - L` SUBST1_TAC THENL
   [MATCH_MP_TAC VAL_WORD_EQ THEN REWRITE_TAC[DIMINDEX_64] THEN
    UNDISCH_TAC `k < 2 EXP 64` THEN UNDISCH_TAC `L <= k` THEN ARITH_TAC;
    ALL_TAC] THEN
  ASM_SIMP_TAC[]);;

let dvg_val_sub_gen = prove(
  `!L:num. L < 2 EXP 64 ==> !k:num.
      L <= k /\ k < 2 EXP 64
      ==> val(word_sub (word k:int64) (word L:int64)) = k - L`,
  GEN_TAC THEN DISCH_TAC THEN GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `word_sub (word k:int64) (word L:int64) = word (k - L)`
    SUBST1_TAC THENL
   [MP_TAC (SPEC `k:num`
      (MP (SPEC `L:num` dvg_word_sub_gen) (ASSUME `L < 2 EXP 64`))) THEN
    ANTS_TAC THENL [ASM_REWRITE_TAC[]; DISCH_THEN ACCEPT_TAC];
    ALL_TAC] THEN
  MATCH_MP_TAC VAL_WORD_EQ THEN REWRITE_TAC[DIMINDEX_64] THEN
  UNDISCH_TAC `k < 2 EXP 64` THEN UNDISCH_TAC `L <= k` THEN ARITH_TAC);;

let dvg_word_sub_rule L =
  MP (SPEC (mk_small_numeral L) dvg_word_sub_gen) (dvg_L_lt_64 L);;
let dvg_val_sub_rule L =
  MP (SPEC (mk_small_numeral L) dvg_val_sub_gen) (dvg_L_lt_64 L);;

let dvg_head_branch_gen = prove(
  `!L wb hd:num. L < 2 EXP 64 ==> !k pc:num.
      L <= k /\ k < 2 EXP 64 /\ 0 < k - L
      ==> (if val(word_sub (word k:int64) (word L:int64)) = 0
           then word (pc + wb) else word (pc + hd)) =
          word (pc + hd):int64`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN REPEAT GEN_TAC THEN STRIP_TAC THEN
  MP_TAC (SPEC `k:num`
    (MP (SPEC `L:num` dvg_word_sub_gen) (ASSUME `L < 2 EXP 64`))) THEN
  ANTS_TAC THENL [ASM_REWRITE_TAC[]; DISCH_THEN SUBST1_TAC] THEN
  SUBGOAL_THEN `val(word (k - L):int64) = k - L` SUBST1_TAC THENL
   [MATCH_MP_TAC VAL_WORD_EQ THEN REWRITE_TAC[DIMINDEX_64] THEN
    UNDISCH_TAC `k < 2 EXP 64` THEN UNDISCH_TAC `L <= k` THEN ARITH_TAC;
    ALL_TAC] THEN
  SUBGOAL_THEN `~(k - L = 0)` ASSUME_TAC THENL
   [ASM_ARITH_TAC; ALL_TAC] THEN
  ASM_REWRITE_TAC[COND_CLAUSES]);;

let dvg_head_branch_rule L wb hd =
  MP (SPECL [mk_small_numeral L; mk_small_numeral wb;
             mk_small_numeral hd] dvg_head_branch_gen) (dvg_L_lt_64 L);;

let dvg_hn_shift_gen = prove(
  `!n k L:num. L <= k /\ n < 2 EXP (64 * k)
      ==> n < 2 EXP (64 * ((k - L) + L))`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `(k - L) + L = k` SUBST1_TAC THENL
   [ASM_ARITH_TAC; ASM_REWRITE_TAC[]]);;

let dvg_idx0_lt_gen = prove(
  `!L k:num. 0 < L /\ L <= k ==> k - L < k`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_ARITH_TAC);;
let dvg_idxj_lt_gen = prove(
  `!L k j:num. 0 < L /\ L <= k /\ j < L ==> (k - L) + j < k`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_ARITH_TAC);;
let dvg_i_lt_k_gen = prove(
  `!i k L:num. 0 < L /\ i < k - L ==> i < k`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_ARITH_TAC);;
let dvg_i1_lt_b_gen = prove(
  `!i k L B:num. 0 < L /\ i < k - L /\ k < B ==> i + 1 < B`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN ASM_ARITH_TAC);;

let dvg_j_lt_L j L =
  dvg_ground (mk_binop dev_lt_op (mk_small_numeral j) (mk_small_numeral L));;

let dvg_idx0_lt L k h4 =
  MP (SPECL [mk_small_numeral L; k] dvg_idx0_lt_gen)
    (CONJ (dvg_L_pos L) h4);;
let dvg_idxj_lt L k j h4 =
  MP (SPECL [mk_small_numeral L; k; mk_small_numeral j] dvg_idxj_lt_gen)
    (CONJ (dvg_L_pos L) (CONJ h4 (dvg_j_lt_L j L)));;
let dvg_i_lt_k L i k hi =
  MP (SPECL [i; k; mk_small_numeral L] dvg_i_lt_k_gen)
    (CONJ (dvg_L_pos L) hi);;
let dvg_i1_lt_b L i k B hi hk =
  MP (SPECL [i; k; mk_small_numeral L; B] dvg_i1_lt_b_gen)
    (CONJ (dvg_L_pos L) (CONJ hi hk));;

let dvg_k4_div_rule L = dvg_cached ("k4div:" ^ string_of_int L) (fun () ->
  let n = mk_var("n", `:num`) in
  let lm = mk_small_numeral L in
  let ll = dvg_ground (mk_binop dev_eq_tm (mk_binop dev_sub_tm lm lm) `0:num`) in
  let divtm = mk_binop `(DIV):num->num->num` n
      (mk_binop dev_exp_tm `2:num`
         (mk_binop dev_mul_tm `64:num` (mk_binop dev_sub_tm lm lm))) in
  let tm = list_mk_forall([n], mk_binop dev_eq_tm divtm n) in
  prove(tm, GEN_TAC THEN REWRITE_TAC[ll; MULT_CLAUSES; EXP; DIV_1]));;

let dvg_mul8_rule j =
  dvg_ground (mk_binop dev_eq_tm
    (mk_binop dev_mul_tm `8:num` (mk_small_numeral j))
    (mk_small_numeral (8 * j)));;

let dvg_LL_j_rule L j =
  let lm = mk_small_numeral L in
  dvg_ground (mk_binop dev_eq_tm
    (mk_binop dev_add_tm (mk_binop dev_sub_tm lm lm) (mk_small_numeral j))
    (mk_small_numeral j));;

(* ------------------------------------------------------------------------- *)
(* Width-generic header (initial chain / restore) proof construction.        *)
(* ------------------------------------------------------------------------- *)

type dvg_header = {
  dh_dvals : term list;
  dh_dwords : term list;
  dh_chain_t : term;
  dh_restore_t : term;
  dh_fin_mod : thm;
  dh_w_eqs : thm list;
  dh_vrs : thm list;
  dh_mask : term;
  dh_nnum : term;
  dh_ndef : thm;
};;

let dvg_t_eq asms k =
  dev_req_num_eq_containing asms (dev_val_mk (dev_sum k));;

let dvg_E_pos L =
  MP (SPEC (dvg_E_term L) (ARITH_RULE `!E:num. 1 < E ==> 0 < E`))
    (dvg_one_lt_E L);;

let dvg_header_core L C regs asms =
  let E = dvg_E_term L in
  let N = dvg_NC_term L C in
  let cnum = mk_small_numeral C in
  let ndef = dvg_modulus_def L C in
  let nnum = dvg_check_modulus L C ndef in
  let reg j = List.nth regs j in
  let c j = L + 5 + j in
  let r j = 2 * L + 8 + j in
  let c_top = c (L - 1) in
  let r_last = r (L - 1) in
  let t k = dvg_t_eq asms k in
  (* chain equations and loaded top digits *)
  let chain_ths = List.init L (fun j -> t (c j)) in
  let extracted = List.map dev_extract_add_digit chain_ths in
  let dvals = List.map fst extracted in
  let pvals = List.map snd extracted in
  let dwords = List.map (fun v ->
      match dest_comb v with
      | (f, w) when f = dev_val_const -> w
      | _ -> failwith "XCII609 header: digit not val") dvals in
  let e_list = List.map2 (fun th (dvx, p) ->
      dev_reorder_add_rhs th (dev_mk_add dvx p)) chain_ths extracted in
  ignore pvals;
  (* word-level chain equations, and the value rewrites they justify *)
  let w_eqs = List.init L (fun j ->
      let cj = c j in
      let regj = reg j in
      let h_s_read = dev_req asms
          (mk_eq (dvg_read64 regj (dev_state cj), dev_sum cj)) in
      if j = 0 then begin
        let h_add = dev_req asms
            (mk_eq (dvg_read64 regj (dev_state cj),
               dvg_wadd (dvg_read64 regj (dev_state (cj - 1)))
                  (dvg_word_of_num cnum))) in
        let h_p = dev_req asms
            (mk_eq (dvg_read64 regj (dev_state (cj - 1)),
               List.nth dwords 0)) in
        TRANS (SYM h_s_read) (REWRITE_RULE[h_p] h_add)
      end else begin
        let h_add = dev_req asms
            (mk_eq (dvg_read64 regj (dev_state cj),
               dvg_wadd (dvg_read64 regj (dev_state (cj - 1)))
                  (dvg_word_bitval (dvg_read_cf (dev_state (cj - 1)))))) in
        let h_p = dev_req asms
            (mk_eq (dvg_read64 regj (dev_state (cj - 1)),
               List.nth dwords j)) in
        let h_cf = dev_req asms
            (dvg_mk_beq (dvg_read_cf (dev_state (cj - 1)))
               (dev_carry (cj - 1))) in
        let cf_bit = AP_TERM dev_bitval_const h_cf in
        TRANS (SYM h_s_read) (REWRITE_RULE[h_p; cf_bit] h_add)
      end) in
  let vrs = List.map (fun w -> SYM (AP_TERM dev_val_const w)) w_eqs in
  (* restore equations *)
  let mask_cell = ref None in
  let b_list = List.init L (fun j ->
      let rj = r j in
      let cj = c j in
      let tr = t rj in
      let trm = REWRITE_RULE[dev_one_mult] tr in
      if j = 0 then begin
        let (lhs, _) = dest_eq (concl trm) in
        let (_, mask_t) = dest_binop dev_add_tm lhs in
        mask_cell := Some mask_t;
        trm
      end else trm) in
  let mask_t = match !mask_cell with Some m -> m | None -> failwith "mask" in
  let b_rewritten = List.mapi (fun j trm ->
      let rj = r j and cj = c j in
      let t_rew = REWRITE_RULE[List.nth vrs j] trm in
      let prev =
        if j = 0 then mask_t
        else dev_bitval_mk (dev_carry (rj - 1)) in
      dev_ac_rewrite t_rew
        (dev_mk_add (dev_val_mk (dev_sum rj)) prev)
        (dev_mk_add (dev_val_mk (dev_sum cj))
           (dev_mk_mul dev_bnum (dev_bitval_mk (dev_carry rj))))) b_list in
  (* add-chain telescope *)
  let add_tel = dvg_carry_tel_n dev_bnum L e_list in
  let f_chain =
    dvg_weighted (List.init L (fun j -> dev_val_mk (dev_sum (c j)))) in
  let f_digit = dvg_weighted dvals in
  let a_last_carry = dev_bc c_top in
  let add_clean = dev_ac_rewrite add_tel
      (dev_mk_add f_chain (dev_mk_mul E a_last_carry))
      (dev_mk_add f_digit cnum) in
  (* mask facts *)
  let mask_calc = SPEC (dev_carry c_top) (dvg_mask_val_rule C) in
  let mask_sum = REWRITE_RULE[SYM mask_calc]
      (SPEC (dev_carry c_top) (dvg_mask_add_rule C)) in
  let a_bound = SPEC (dev_carry c_top) BITVAL_BOUND in
  let mask_le_F2 = dev_mp "dvg_mask_le_F2"
      (SPECL [E; cnum; f_digit; f_chain; a_last_carry; mask_t]
         dvg_mask_le_F2_rule)
      (dev_conj_list [dvg_C_le_E L C; a_bound; mask_sum; add_clean]) in
  (* borrow telescope and last-borrow zero *)
  let f_restore =
    dvg_weighted (List.init L (fun j -> dev_val_mk (dev_sum (r j)))) in
  let borrow_eqs = List.map SYM b_rewritten in
  let borrow_tel = dvg_carry_tel_n dev_bnum L borrow_eqs in
  let r_last_carry = dev_bitval_mk (dev_carry r_last) in
  let borrow_clean = dev_ac_rewrite borrow_tel
      (dev_mk_add f_chain (dev_mk_mul E r_last_carry))
      (dev_mk_add f_restore mask_t) in
  let restore_bound =
    dvg_bignum_bound_at L (List.init L (fun j -> dev_sum (r j))) in
  let c_last_zero = MP
      (SPECL [E; f_chain; f_restore; mask_t; r_last_carry] dvg_borrow_zero)
      (dev_conj_list [dvg_E_pos L; mask_le_F2; restore_bound;
                      SYM borrow_clean]) in
  let chain_after = REWRITE_RULE[c_last_zero; MULT_CLAUSES; ADD_CLAUSES]
      borrow_clean in
  let corr_eq = MP
      (SPECL [E; cnum; f_chain; f_digit; f_restore; mask_t; a_last_carry]
         dvg_corr_algebra)
      (dev_conj_list [dvg_E_pos L; dvg_C_le_E L C; a_bound; mask_sum;
                      add_clean; chain_after]) in
  let corr_clean =
    REWRITE_RULE[SYM (dvg_NC_eq_EMC L C)] corr_eq in
  let chain_bound =
    dvg_bignum_bound_at L (List.init L (fun j -> dev_sum (c j))) in
  let digit_bound = dvg_bignum_bound_at L dwords in
  let fin_lt = dev_mp "dvg_fin_lt"
      (SPECL [E; cnum; N; f_restore; f_digit; f_chain; a_last_carry]
         dvg_fin_lt_rule)
      (dev_conj_list [dvg_E_pos L; dvg_C_le_E L C; dvg_C_le_N L C;
                      dvg_NC_eq_EMC L C; a_bound; corr_clean;
                      add_clean; chain_bound; digit_bound]) in
  let fin_mod = dev_mp "dvg_fin_mod"
      (SPECL [N; f_restore; f_digit; a_last_carry] DEV_FIN_MOD)
      (dev_conj_list [corr_clean; fin_lt; dvg_NC_pos L C]) in
  {
    dh_dvals = dvals;
    dh_dwords = dwords;
    dh_chain_t = f_chain;
    dh_restore_t = f_restore;
    dh_fin_mod = fin_mod;
    dh_w_eqs = w_eqs;
    dh_vrs = vrs;
    dh_mask = mask_t;
    dh_nnum = nnum;
    dh_ndef = ndef;
  };;

(* ------------------------------------------------------------------------- *)
(* Width-generic short path, digit identification and init/k4 goals.         *)
(* ------------------------------------------------------------------------- *)

let dvg_bigdigit_tm = `bigdigit:num->num->num`;;
let dvg_mk_bigdigit n i =
  mk_comb(mk_comb(dvg_bigdigit_tm, n), mk_small_numeral i);;

let dvg_low_rule kv =
  let n = mk_var("n", `:num`) in
  let rec build k =
    if k = 1 then SYM (SPEC n LOWDIGITS_1)
    else begin
      let prev = build (k - 1) in
      let i = k - 1 in
      let h = SPECL [n; mk_small_numeral i] (CONJUNCT2 LOWDIGITS_CLAUSES) in
      let eq_i1 = dvg_ground (mk_binop dev_eq_tm
        (dev_mk_add (mk_small_numeral i) `1:num`)
        (mk_small_numeral k)) in
      let poweq = NUM_REDUCE_CONV (mk_binop dev_exp_tm `2:num`
        (mk_binop dev_mul_tm `64:num` (mk_small_numeral i))) in
      let h' = REWRITE_RULE[eq_i1; poweq; SYM prev] h in
      let terms = List.init k (fun j -> dvg_mk_bigdigit n j) in
      let target = dvg_weighted terms in
      let rhs = snd (dest_eq (concl h')) in
      let ac = AC ADD_AC (mk_binop dev_eq_tm rhs target) in
      SYM (TRANS h' ac)
    end in
  GEN n (build kv);;

let dvg_sc_bound_rule L C kv = dvg_cached ("scb:" ^ string_of_int L ^ ":" ^ string_of_int C ^ ":" ^ string_of_int kv) (fun () ->
  let n = mk_var("n", `:num`) and k = mk_var("k", `:num`) in
  let hk_tm = mk_binop dev_eq_tm k (mk_small_numeral kv) in
  let hnk_tm = mk_binop dev_lt_op n
      (mk_binop dev_exp_tm `2:num`
         (dev_mk_mul `64:num` k)) in
  let ant = mk_conj(hk_tm, hnk_tm) in
  let h = ASSUME ant in
  let hk = CONJUNCT1 h and hnk = CONJUNCT2 h in
  let pow_eq = NUM_REDUCE_CONV (mk_binop dev_exp_tm `2:num`
      (dev_mk_mul `64:num` (mk_small_numeral kv))) in
  let hnk' = REWRITE_RULE[hk; pow_eq] hnk in
  let nterm = dvg_NC_term L C in
  let p_lt_N = dvg_ground (mk_binop dev_lt_op (dvg_bpow_term kv) nterm) in
  let res = MP (SPECL [n; dvg_bpow_term kv; nterm] LT_TRANS)
      (CONJ hnk' p_lt_N) in
  GENL [n; k] (DISCH ant res));;

let dvg_zero_mod_rule L C =
  MP (SPECL [`0:num`; dvg_NC_term L C] MOD_LT) (dvg_NC_pos L C);;

let dvg_digit_bigdigit L asms branch j dval =
  let kt = mk_var("k", `:num`) in
  let xt = mk_var("x", `:int64`) in
  let nt = mk_var("n", `:num`) in
  let s = dev_state (4 + j) in
  let sv = mk_var("sv", `:x86state`) in
  let hmem = dev_req asms (subst [s, sv]
      `read (memory :> bytes ((x:int64), 8 * (k:num))) (sv:x86state) = (n:num)`) in
  let bfm_eq = AP_THM (SPECL [kt; xt] BIGNUM_FROM_MEMORY_BYTES) s in
  let hmem_bfm = TRANS bfm_eq hmem in
  let i0 = dev_mk_sub kt (mk_small_numeral L) in
  let idx = if j = 0 then i0 else dev_mk_add i0 (mk_small_numeral j) in
  let dg = SPECL [kt; xt; s; idx] BIGDIGIT_BIGNUM_FROM_MEMORY in
  let dg1 = REWRITE_RULE[hmem_bfm] dg in
  let h4 = dev_req asms
      (mk_binop dev_le_op (mk_small_numeral L) kt) in
  let ilt =
    if j = 0 then dvg_idx0_lt L kt h4
    else dvg_idxj_lt L kt j h4 in
  let dg2 = REWRITE_RULE[ilt; COND_CLAUSES] dg1 in
  let (lhs_big, rhs_val) = dest_eq (concl dg2) in
  let (fval, dword') = dest_comb rhs_val in
  if not (fval = dev_val_const) then failwith "XCII609 digit_bigdigit: rhs not val";
  let (ptr', st') = dev_read_ptr_state dword' in
  if not (aconv st' s) then failwith "XCII609 digit_bigdigit: state mismatch";
  let dword = match dest_comb dval with
    | (f, w) when f = dev_val_const -> w
    | _ -> failwith "XCII609 digit_bigdigit: dval not val" in
  let (ptr_j, stj) = dev_read_ptr_state dword in
  if not (aconv stj s) then failwith "XCII609 digit_bigdigit: read state mismatch";
  let ptreq =
    if branch = "init" then begin
      let hk2 = dev_req asms
          (mk_binop dev_lt_op kt
             (mk_binop dev_exp_tm `2:num` (mk_small_numeral 64))) in
      let hv = MP (SPEC kt (dvg_val_sub_rule L)) (CONJ h4 hk2) in
      let vterm = fst (dest_eq (concl hv)) in
      if j = 0 then begin
        let hv8 = AP_TERM (mk_comb(dev_mul_tm, mk_small_numeral 8)) hv in
        let weq = AP_TERM dev_word_const hv8 in
        let peq = AP_TERM (mk_comb(dev_word_add_op, xt)) weq in
        if not (aconv (fst (dest_eq (concl peq))) ptr_j) then
          failwith ("XCII609 digit_bigdigit init j0 LHS: " ^
                    string_of_term (fst (dest_eq (concl peq))) ^
                    " vs " ^ string_of_term ptr_j);
        if not (aconv (snd (dest_eq (concl peq))) ptr') then
          failwith ("XCII609 digit_bigdigit init j0 RHS: " ^
                    string_of_term (snd (dest_eq (concl peq))) ^
                    " vs " ^ string_of_term ptr');
        SYM peq
      end else begin
        let jnum = mk_small_numeral j in
        let ptn = SPECL [xt; vterm; jnum] DEV_PTR_NORM in
        let mul8lem = dvg_mul8_rule j in
        let ptn1 = REWRITE_RULE[mul8lem] ptn in
        if not (aconv (fst (dest_eq (concl ptn1))) ptr_j) then
          failwith ("XCII609 digit_bigdigit init j LHS: " ^
                    string_of_term (fst (dest_eq (concl ptn1))) ^
                    " vs " ^ string_of_term ptr_j);
        let vj = MK_COMB (AP_TERM dev_add_tm hv, REFL jnum) in
        let mul8vj = AP_TERM (mk_comb(dev_mul_tm, mk_small_numeral 8)) vj in
        let wordvj = AP_TERM dev_word_const mul8vj in
        let addvj = AP_TERM (mk_comb(dev_word_add_op, xt)) wordvj in
        let peq = TRANS ptn1 addvj in
        if not (aconv (snd (dest_eq (concl peq))) ptr') then
          failwith ("XCII609 digit_bigdigit init j RHS: " ^
                    string_of_term (snd (dest_eq (concl peq))) ^
                    " vs " ^ string_of_term ptr');
        SYM peq
      end
    end else begin
      let hkL = dev_req asms
          (mk_binop dev_eq_tm kt (mk_small_numeral L)) in
      let lm = mk_small_numeral L in
      let ll0 = dvg_ground (mk_binop dev_eq_tm
        (mk_binop dev_sub_tm lm lm) `0:num`) in
      let rules =
        if j = 0 then [hkL; ll0; dvg_mul8_rule 0; CONJUNCT1 WORD_ADD_0]
        else [hkL; dvg_LL_j_rule L j; dvg_mul8_rule j] in
      let th = REFL ptr' in
      let th1 = CONV_RULE (LAND_CONV (REWRITE_CONV rules)) th in
      if not (aconv (fst (dest_eq (concl th1))) ptr_j) then
        failwith ("XCII609 digit_bigdigit k4 j: " ^
                  string_of_term (fst (dest_eq (concl th1))) ^
                  " vs " ^ string_of_term ptr_j);
      SYM th1
    end in
  let dg3 = REWRITE_RULE[ptreq] dg2 in
  let eq_th = SYM dg3 in
  if not (aconv (fst (dest_eq (concl eq_th))) dval) then
    failwith ("XCII609 digit_bigdigit final lhs: " ^
              string_of_term (fst (dest_eq (concl eq_th))) ^
              " vs " ^ string_of_term dval);
  eq_th;;

let dvg_initial_relation L asms branch dvals dwords =
  let kt = mk_var("k", `:num`) in
  let nt = mk_var("n", `:num`) in
  let h4 = dev_req asms (mk_binop dev_le_op (mk_small_numeral L) kt) in
  let hnk = dev_req asms
      (mk_binop dev_lt_op nt
         (mk_binop dev_exp_tm `2:num`
            (mk_binop dev_mul_tm `64:num` kt))) in
  let i_term = dev_mk_sub kt (mk_small_numeral L) in
  let hnk' = dev_mp "dvg_hnk_shift"
      (SPECL [nt; kt; mk_small_numeral L] dvg_hn_shift_gen)
      (CONJ h4 hnk) in
  let side = List.init L (fun j ->
      dvg_digit_bigdigit L asms branch j (List.nth dvals j)) in
  let hd = SPECL (nt :: i_term :: dvals) (dvg_highdigits_rule L) in
  let prem = dev_conj_list (hnk' :: side) in
  dev_mp "dvg_hd" hd prem;;

let dvg_init_elem_eq L regs asms j dword g =
  let rj = 2 * L + 8 + j in
  let ssum = dev_sum rj in
  if aconv g ssum then REFL ssum
  else if j >= 1 then begin
    let reg_j = List.nth regs j in
    let s_final = dev_state (3 * L + 9) in
    let sA = rj - 1 in
    let sC = (L + 5 + j) - 1 in
    let sA_t = dev_state sA and sC_t = dev_state sC in
    let cvB = dev_carry sA and cvC = dev_carry sC in
    let h_sum = dev_req asms
        (mk_eq (dvg_read64 reg_j s_final, ssum)) in
    let h_def = dev_req asms
        (mk_eq (dvg_read64 reg_j s_final,
           dvg_wsub (dvg_read64 reg_j sA_t)
              (dvg_word_of_num (dev_mk_add `0:num`
                 (dev_bitval_mk (dvg_read_cf sA_t)))))) in
    let h_upd = dev_req asms
        (mk_eq (dvg_read64 reg_j sA_t,
           dvg_wadd (dvg_read64 reg_j sC_t)
              (dvg_word_bitval (dvg_read_cf sC_t)))) in
    let h_dig = dev_req asms
        (mk_eq (dvg_read64 reg_j sC_t, dword)) in
    let h_cfc = dev_req asms (dvg_mk_beq (dvg_read_cf sC_t) cvC) in
    let h_cfb = dev_req asms (dvg_mk_beq (dvg_read_cf sA_t) cvB) in
    let upd = REWRITE_RULE[h_upd; h_dig;
        AP_TERM dev_bitval_const h_cfc;
        AP_TERM dev_bitval_const h_cfb] h_def in
    let eq_g_sum = TRANS (SYM upd) h_sum in
    if not (aconv (fst (dest_eq (concl eq_g_sum))) g) then
      failwith ("XCII609 init_elem_eq lhs: " ^
                string_of_term (fst (dest_eq (concl eq_g_sum))) ^
                " vs " ^ string_of_term g);
    if not (aconv (snd (dest_eq (concl eq_g_sum))) ssum) then
      failwith ("XCII609 init_elem_eq rhs: " ^
                string_of_term (snd (dest_eq (concl eq_g_sum))) ^
                " vs " ^ string_of_term ssum);
    eq_g_sum
  end else
    failwith ("XCII609 init_elem_eq unexpected element " ^ string_of_term g);;

let dvg_init_bignum_goal L C regs asms goal =
  let h = dvg_header_core L C regs asms in
  let f1_eq = dvg_initial_relation L asms "init" h.dh_dvals h.dh_dwords in
  let (lhs, rhs) = dest_eq goal in
  let (bconst, lis) = dest_comb lhs in
  if not (aconv bconst dev_bignum_const) then
    failwith "XCII609 init_bignum: goal lhs not bignum";
  let gs = dev_list_elems lis in
  if List.length gs <> L then
    failwith ("XCII609 init_bignum: goal has " ^
              string_of_int (List.length gs) ^ " limbs, expected " ^
              string_of_int L);
  let (_, nconst) = dest_binop dev_mod_n_tm rhs in
  let ndef = dvg_ndef_for_goal L C nconst in
  let elem_eqs = List.mapi (fun j g ->
      dvg_init_elem_eq L regs asms j (List.nth h.dh_dwords j) g) gs in
  let g_val_eq = SPECL gs (dvg_bignum_num_rule L) in
  let lhs_to_wsum =
    CONV_RULE (RAND_CONV (REWRITE_CONV elem_eqs)) g_val_eq in
  let sum_is_fin =
    AC ADD_AC (mk_binop dev_eq_tm
      (snd (dest_eq (concl lhs_to_wsum))) h.dh_restore_t) in
  let lhs_to_fin = TRANS lhs_to_wsum sum_is_fin in
  let fin_mod_n = REWRITE_RULE[f1_eq; SYM ndef] (SYM h.dh_fin_mod) in
  let final = TRANS lhs_to_fin fin_mod_n in
  if aconv (concl final) goal then final
  else failwith ("XCII609 init_bignum mismatch\nGOAL: " ^ string_of_term goal ^
                 "\nTH: " ^ string_of_term (concl final));;

let dvg_k4_goal L C regs asms goal =
  let h = dvg_header_core L C regs asms in
  let f1_eq = dvg_initial_relation L asms "k4" h.dh_dvals h.dh_dwords in
  let kt = mk_var("k", `:num`) in
  let hkL = dev_req asms (mk_binop dev_eq_tm kt (mk_small_numeral L)) in
  let f1_eq_n = REWRITE_RULE[hkL; dvg_k4_div_rule L] f1_eq in
  let (lhs, rhs) = dest_eq goal in
  let (_, nconst) = dest_binop dev_mod_n_tm rhs in
  let ndef = dvg_ndef_for_goal L C nconst in
  let fin_n = REWRITE_RULE[f1_eq_n; SYM ndef] (SYM h.dh_fin_mod) in
  let lhs_fin = AC ADD_AC (mk_binop dev_eq_tm lhs h.dh_restore_t) in
  let final = TRANS lhs_fin fin_n in
  if aconv (concl final) goal then final
  else failwith ("XCII609 k4 mismatch\nGOAL: " ^ string_of_term goal ^
                 "\nTH: " ^ string_of_term (concl final));;

let dvg_exit_rewrites L =
  [MULT_CLAUSES; EXP; DIV_1; GSYM (dvg_bignum_num_rule L)];;

let dvg_short_digit L asms kv j =
  let kt = mk_var("k", `:num`) in
  let xt = mk_var("x", `:int64`) in
  let nt = mk_var("n", `:num`) in
  let sv = mk_var("sv", `:x86state`) in
  let sj = dev_state (L + 5 + 4 * j) in
  let h_k = dev_req asms (mk_binop dev_eq_tm kt (mk_small_numeral kv)) in
  let hmem = dev_req asms (subst [sj, sv]
    `read (memory :> bytes ((x:int64), 8 * (k:num))) (sv:x86state) = (n:num)`) in
  let ar8 = dvg_mul8_rule kv in
  let hmem' = REWRITE_RULE[h_k; ar8] hmem in
  let bfm0 = AP_THM (SPECL [mk_small_numeral kv; xt]
      BIGNUM_FROM_MEMORY_BYTES) sj in
  let bfm1 = REWRITE_RULE[ar8] bfm0 in
  let hmem_bfm = TRANS bfm1 hmem' in
  let dg = SPECL [mk_small_numeral kv; xt; sj; mk_small_numeral j]
      BIGDIGIT_BIGNUM_FROM_MEMORY in
  let ilt = dvg_ground (mk_binop dev_lt_op
      (mk_small_numeral j) (mk_small_numeral kv)) in
  let dg2 = REWRITE_RULE[hmem_bfm; ilt; COND_CLAUSES] dg in
  let mul8j = dvg_mul8_rule j in
  let dg3 = REWRITE_RULE[mul8j; CONJUNCT1 WORD_ADD_0] dg2 in
  ignore nt; SYM dg3;;

let dvg_short_tactic L C kv asms goal =
  let kt = mk_var("k", `:num`) in
  let nt = mk_var("n", `:num`) in
  let h_k = dev_req asms (mk_binop dev_eq_tm kt (mk_small_numeral kv)) in
  let hnk = dev_req asms
      (mk_binop dev_lt_op nt
         (mk_binop dev_exp_tm `2:num`
            (mk_binop dev_mul_tm `64:num` kt))) in
  let (_, rhs) = dest_eq goal in
  let (_, nconst) = dest_binop dev_mod_n_tm rhs in
  let ndef = dvg_ndef_for_goal L C nconst in
  let nterm = dvg_NC_term L C in
  let rules =
    if kv = 0 then begin
      let h_n0 = dev_mp "short_k0" (SPECL [nt; kt] DEV_K0_N0)
          (CONJ h_k hnk) in
      let mod0 = REWRITE_RULE[SYM ndef] (dvg_zero_mod_rule L C) in
      [h_n0; mod0]
    end else begin
      let hlt = REWRITE_RULE[h_k] hnk in
      let blem = dvg_sc_bound_rule L C kv in
      let hbound = dev_mp "short_bound" (SPECL [nt; kt] blem)
          (CONJ h_k hnk) in
      let mod_eq0 = dev_mp "short_mod"
          (SPECL [nt; nterm] MOD_LT) hbound in
      let mod_eq = REWRITE_RULE[SYM ndef] mod_eq0 in
      let div_tm = mk_binop dev_exp_tm `2:num`
          (mk_binop dev_mul_tm `64:num` (mk_small_numeral kv)) in
      let low_th =
        dev_trans "short_low"
          (SPEC nt (REWRITE_RULE[lowdigits] (dvg_low_rule kv)))
          (dev_mp "short_lowmod" (SPECL [nt; div_tm] MOD_LT) hlt) in
      let digs = List.map (fun j -> dvg_short_digit L asms kv j)
          (List.init kv (fun i -> i)) in
      digs @ [low_th; mod_eq]
    end in
  let conv = REWRITE_CONV rules goal in
  let (l, r) = dest_eq (concl conv) in
  if not (aconv l goal) then
    failwith ("XCII609 short_conv lhs: " ^ string_of_term l);
  if aconv r `T` then EQ_MP (SYM conv) TRUTH
  else failwith ("XCII609 short_goal_remaining: " ^ string_of_term r ^
                 "\nGOAL: " ^ string_of_term goal);;

let dvg_init_bignum_tac L C regs : tactic = fun (asms, goal) ->
  (try let th = dvg_init_bignum_goal L C regs asms goal in
       Printf.printf "INIT_BIGNUM_CLOSED\n%!"; ACCEPT_TAC th (asms, goal)
   with e ->
     Printf.printf "INIT_BIGNUM_ERROR: %s\n%!" (Printexc.to_string e);
     raise e);;

let dvg_k4_tac L C regs : tactic = fun (asms, goal) ->
  (try let th = dvg_k4_goal L C regs asms goal in
       Printf.printf "K4_CLOSED\n%!"; ACCEPT_TAC th (asms, goal)
   with e ->
     Printf.printf "K4_ERROR: %s\n%!" (Printexc.to_string e);
     raise e);;

let dvg_short_tac L C kv : tactic = fun (asms, goal) ->
  (try let th = dvg_short_tactic L C kv asms goal in
       Printf.printf "SHORT%d_CLOSED\n%!" kv;
       ACCEPT_TAC th (asms, goal)
   with e ->
     Printf.printf "SHORT%d_ERROR: %s\n%!" kv (Printexc.to_string e);
     raise e);;

(* ------------------------------------------------------------------------- *)
(* XCII.609 -- width-generic loop-body preservation.                         *)
(* ------------------------------------------------------------------------- *)

let dvg_mem64_tmpl = `read (memory :> bytes64 (pp:int64)) (ss:x86state)`;;
let dvg_mem64 ptr st =
  subst [ptr, mk_var("pp",`:int64`); st, mk_var("ss",`:x86state`)]
    dvg_mem64_tmpl;;

let dvg_pres_stage1 L C regs asms goal =
  let i = mk_var("i",`:num`) in
  let k = mk_var("k",`:num`) in
  let n = mk_var("n",`:num`) in
  let x = mk_var("x",`:int64`) in
  let cnum = mk_small_numeral C in
  let has_mul = C <> 1 in
  let prep_extra = if has_mul then 3 else 0 in
  let absorb_extra = if has_mul then 2 else 0 in
  let a0 = L + 3 + prep_extra in
  let a_last = a0 + L - 1 in
  let b0 = a_last + 2 + absorb_extra in
  let b_last = b0 + L - 1 in
  let c0 = b0 + L in
  let c_last = c0 + L - 1 in
  let d0 = c_last + 4 in
  let d_last = d0 + L - 1 in
  let r j = List.nth regs j in
  let st s = dev_state s in
  let eq a b = mk_eq (a, b) in
  let lt a b = mk_binop dev_lt_op a b in
  let le a b = mk_binop dev_le_op a b in
  let val_sum kk = dev_val_mk (dev_sum kk) in
  let bc kk = dev_bitval_mk (dev_carry kk) in
  let addn = mk_binop dev_add_tm in
  let muln = mk_binop dev_mul_tm in
  let divb t = mk_binop dev_div_tm t dev_bnum in
  let pow64 = mk_binop dev_exp_tm `2:num` (mk_small_numeral 64) in
  let reorder_rhs th r' =
    let r0 = snd (dest_eq (concl th)) in
    if aconv r0 r' then th else TRANS th (AC ADD_AC (eq r0 r')) in
  let t_of kk = dev_req_num_eq_containing asms (val_sum kk) in
  let bwords = List.map (fun rj -> dvg_read64 rj (st 0)) regs in
  let bvals = List.map dev_val_mk bwords in
  let bm0 = dev_mk_bignum bwords in
  let hpre =
    dev_find_asm asms
      (fun th ->
         try
           let (l, rr) = dest_eq (concl th) in
           aconv l bm0 &&
           (try ignore (dest_binop dev_mod_n_tm rr); true with _ -> false)
         with _ -> false)
      "pre-state bignum identity" in
  let (_, hpre_rhs) = dest_eq (concl hpre) in
  let (_, nconst) = dest_binop dev_mod_n_tm hpre_rhs in
  let ndef = dvg_ndef_for_goal L C nconst in
  let ev = dvg_E_term L in
  let ntermv = dvg_NC_term L C in
  (* pointer simplification and digit identification *)
  let hk = dev_req asms (lt k pow64) in
  let hi = dev_req asms (lt i (mk_binop dev_sub_tm k (mk_small_numeral L))) in
  let bound = dvg_i1_lt_b L i k pow64 hi hk in
  let i1 = mk_binop dev_add_tm i (mk_small_numeral 1) in
  let val_i1 = MP (SPEC i1 DEV_VAL_WORD_EQ_64) bound in
  let ptr_eq = MP (SPEC i DEV_WORD_LOAD_PTR) val_i1 in
  let sv = mk_var("sv",`:x86state`) in
  let hmem =
    dev_req asms (subst [st L, sv]
      `read (memory :> bytes ((x:int64), 8 * (k:num))) (sv:x86state) = (n:num)`) in
  let bfm_eq = AP_THM (SPECL [k; x] BIGNUM_FROM_MEMORY_BYTES) (st L) in
  let hmem_bfm = TRANS bfm_eq hmem in
  let dg_inst = SPECL [k; x; st L; i] BIGDIGIT_BIGNUM_FROM_MEMORY in
  let dg_n = REWRITE_RULE[hmem_bfm] dg_inst in
  let i_lt_k = dvg_i_lt_k L i k hi in
  let dg_val = REWRITE_RULE[i_lt_k; COND_CLAUSES] dg_n in
  let r0 = r 0 in
  let i1w = dev_word_mk i1 in
  let ptr_unnorm =
    dvg_wadd x (dev_word_mk
      (addn (muln `8:num` (dev_val_mk i1w)) `18446744073709551608:num`)) in
  let h139 = dev_req asms (eq (dvg_read64 r0 (st (a0 - 1)))
      (dvg_mem64 ptr_unnorm (st L))) in
  let h139' = REWRITE_RULE[ptr_eq] h139 in
  let h139val = AP_TERM dev_val_const h139' in
  let digit_read = TRANS h139val (SYM dg_val) in
  let mem_val_digit = TRANS (SYM (AP_TERM dev_val_const h139)) digit_read in
  let d_term = snd (dest_eq (concl digit_read)) in
  let b_last_word = List.nth bwords (L - 1) in
  let b_last_val = dev_val_mk b_last_word in
  let tlo_vals =
    d_term :: List.init (L - 1) (fun j -> dev_val_mk (List.nth bwords j)) in
  let tlo_t = dvg_weighted tlo_vals in
  (* stage A fold operands *)
  let low_word_term, high_word_term, low_val, high_val, mul_split =
    if has_mul then begin
      let h_low = dev_req_eq_lhs asms (dvg_read64 dvg_rax (st (a0 - 1))) in
      let h_high = dev_req_eq_lhs asms (dvg_read64 dvg_rdx (st (a0 - 1))) in
      let lw = snd (dest_eq (concl h_low)) in
      let hw = snd (dest_eq (concl h_high)) in
      let lv = dev_val_mk lw and hv = dev_val_mk hw in
      let ms = dvg_mul_split_val C b_last_word in
      if not (aconv (fst (dest_eq (concl ms))) (addn lv (muln dev_bnum hv))) then
        failwith ("XCII610 pres: mul split lhs mismatch: " ^
                  string_of_term (concl ms) ^
                  "\nwant: " ^ string_of_term (addn lv (muln dev_bnum hv)));
      (lw, hw, lv, hv, ms)
    end else begin
      (`0:num`, `0:num`, `0:num`, `0:num`, TRUTH) end in
  ignore low_word_term; ignore high_word_term; ignore low_val; ignore high_val;
  ignore mul_split;
  (* stage A word equations and value rewrites *)
  let h_sa0_read = dev_req asms (eq (dvg_read64 r0 (st a0)) (dev_sum a0)) in
  let wA0 =
    if has_mul then begin
      let h_sa0_add =
        dev_req asms (eq (dvg_read64 r0 (st a0))
          (dvg_wadd (dvg_read64 r0 (st (a0 - 1)))
             (dvg_read64 dvg_rax (st (a0 - 1))))) in
      let h_low = dev_req_eq_lhs asms (dvg_read64 dvg_rax (st (a0 - 1))) in
      TRANS (SYM h_sa0_read) (REWRITE_RULE[h_low] h_sa0_add)
    end else begin
      let h_sa0_add =
        dev_req asms (eq (dvg_read64 r0 (st a0))
          (dvg_wadd (dvg_read64 r0 (st (a0 - 1)))
             (dvg_read64 dvg_r15 (st (a0 - 1))))) in
      let h_r15 =
        dev_req asms (eq (dvg_read64 dvg_r15 (st (a0 - 1)))
          (dvg_read64 (r (L - 1)) (st 0))) in
      TRANS (SYM h_sa0_read) (REWRITE_RULE[h_r15] h_sa0_add)
    end in
  let wA0_mem = REWRITE_RULE[h139] wA0 in
  let val_mem_rew_a0 = SYM (AP_TERM dev_val_const wA0_mem) in
  let wA_list =
    wA0 :: List.init (L - 1) (fun idx ->
      let j = idx + 1 in
      let step = a0 + j in
      let prev = step - 1 in
      let rj = r j in
      let h_s_read = dev_req asms (eq (dvg_read64 rj (st step)) (dev_sum step)) in
      if has_mul && j = 1 then begin
        let h_add =
          dev_req asms (eq (dvg_read64 rj (st step))
            (dvg_wadd
               (dvg_wadd (dvg_read64 rj (st prev))
                  (dvg_read64 dvg_rdx (st prev)))
               (dvg_word_bitval (dvg_read_cf (st prev))))) in
        let h_shift =
          dev_req asms (eq (dvg_read64 rj (st prev))
            (dvg_read64 (r (j - 1)) (st 0))) in
        let h_hi =
          dev_req asms (eq (dvg_read64 dvg_rdx (st prev)) high_word_term) in
        let h_cf =
          dev_req asms (dvg_mk_beq (dvg_read_cf (st prev)) (dev_carry prev)) in
        TRANS (SYM h_s_read)
          (REWRITE_RULE[h_shift; h_hi; AP_TERM dev_bitval_const h_cf] h_add)
      end else begin
        let h_add =
          dev_req asms (eq (dvg_read64 rj (st step))
            (dvg_wadd (dvg_read64 rj (st prev))
               (dvg_word_bitval (dvg_read_cf (st prev))))) in
        let h_shift =
          dev_req asms (eq (dvg_read64 rj (st prev))
            (dvg_read64 (r (j - 1)) (st 0))) in
        let h_cf =
          dev_req asms (dvg_mk_beq (dvg_read_cf (st prev)) (dev_carry prev)) in
        TRANS (SYM h_s_read)
          (REWRITE_RULE[h_shift; AP_TERM dev_bitval_const h_cf] h_add)
      end) in
  let val_rews =
    val_mem_rew_a0 ::
      List.init (L - 1) (fun idx ->
        let w = List.nth wA_list (idx + 1) in
        SYM (AP_TERM dev_val_const w)) in
  (* stage B word equations and CF/carry chain *)
  let hc_term = if has_mul then muln (bc a_last) cnum else bc a_last in
  let h_sb0_read = dev_req asms (eq (dvg_read64 r0 (st b0)) (dev_sum b0)) in
  let h_sb0_add =
    if has_mul then
      dev_req asms (eq (dvg_read64 r0 (st b0))
        (dvg_wadd (dvg_read64 r0 (st (b0 - 1)))
           (dvg_read64 dvg_rax (st (b0 - 1)))))
    else
      dev_req asms (eq (dvg_read64 r0 (st b0))
        (dvg_wadd (dvg_read64 r0 (st (b0 - 1)))
           (dvg_read64 dvg_rbp (st (b0 - 1))))) in
  let h_r0_prev =
    dev_req asms (eq (dvg_read64 r0 (st (b0 - 1))) (dev_sum a0)) in
  let h_op_prev =
    if has_mul then
      dev_req_eq_lhs asms (dvg_read64 dvg_rax (st (b0 - 1)))
    else
      dev_req asms (eq (dvg_read64 dvg_rbp (st (b0 - 1)))
        (dvg_word_bitval (dev_carry a_last))) in
  let wB0 =
    TRANS (SYM h_sb0_read)
      (REWRITE_RULE[h_r0_prev; h_op_prev] h_sb0_add) in
  let cf_entries =
    let rec build jc bitval_rews k_prev le1_prev =
      if jc > L - 2 then []
      else begin
        let state = b0 + jc in
        let prev_x = if jc = 0 then hc_term else k_prev in
        let val_bound = SPEC (dev_sum (a0 + jc)) DEV_VAL_BOUND_B in
        let prev_le1 =
          if jc = 0 then SPEC (dev_carry a_last) BITVAL_BOUND else le1_prev in
        let xt = addn (val_sum (a0 + jc)) prev_x in
        let h_cf_raw = dev_req_eq_lhs asms (dvg_read_cf (st state)) in
        let val_rules = List.filteri (fun idx _ -> idx <= jc) val_rews in
        let cf1 =
          REWRITE_RULE (DEV_TWO64 :: (val_rules @ [DEV_VAL_WORD_BITVAL_64]))
            h_cf_raw in
        let cf =
          if jc = 0 then REWRITE_RULE[ADD_CLAUSES] cf1
          else REWRITE_RULE (bitval_rews @ [ADD_CLAUSES]) cf1 in
        let p = le dev_bnum xt in
        let x_bound =
          if jc = 0 && has_mul then
            MP (SPECL [dev_bnum; cnum; val_sum (a0 + jc); bc a_last]
                   dvg_sum_scaled_bound)
              (dev_conj_list
                 [DEV_ONE_LT_B; dvg_C_lt_B C; val_bound;
                  SPEC (dev_carry a_last) BITVAL_BOUND])
          else
            MP (SPECL [dev_bnum; val_sum (a0 + jc); prev_x]
                   DEV_SUM_BITVAL_BOUND)
              (CONJ DEV_ONE_LT_B (CONJ val_bound prev_le1)) in
        let kterm = divb xt in
        let (k_cf, bitvalP_rew, k_le1) =
          if aconv (snd (dest_eq (concl cf))) p then begin
            let bitval_eq = MP (SPECL [xt; dev_bnum] BITVAL_LE_DIV) x_bound in
            let k_cf = TRANS (AP_TERM dev_bitval_const cf) bitval_eq in
            let bitvalP_rew =
              TRANS (SYM (AP_TERM dev_bitval_const cf)) k_cf in
            let k_le1 =
              REWRITE_RULE[k_cf] (SPEC (dvg_read_cf (st state)) BITVAL_BOUND) in
            (k_cf, bitvalP_rew, k_le1)
          end else begin
            if not (aconv (snd (dest_eq (concl cf))) (dev_carry state)) then
              failwith ("XCII610 cf" ^ string_of_int jc ^ " unexpected: " ^
                        string_of_term (concl cf));
            let acc_rules =
              val_rules @ (if has_mul then [dvg_word_mul_small C] else []) in
            let t_acc0 = REWRITE_RULE acc_rules (t_of state) in
            let t_acc = reorder_rhs t_acc0 xt in
            let w_bound = SPEC (dev_sum state) DEV_VAL_BOUND_B in
            let c_le1 = SPEC (dev_carry state) BITVAL_BOUND in
            let div_eq =
              MP (SPECL [dev_bnum; xt; val_sum state; bc state] dvg_div_ident)
                (dev_conj_list [DEV_ONE_LT_B; w_bound; c_le1; x_bound; t_acc]) in
            let k_cf = TRANS (AP_TERM dev_bitval_const cf) div_eq in
            let bitvalP_rew =
              TRANS (SYM (AP_TERM dev_bitval_const cf)) k_cf in
            let k_le1 =
              REWRITE_RULE[k_cf] (SPEC (dvg_read_cf (st state)) BITVAL_BOUND) in
            (k_cf, bitvalP_rew, k_le1)
          end in
        (jc, xt, kterm, cf, k_cf, bitvalP_rew, k_le1) ::
          build (jc + 1) (bitval_rews @ [bitvalP_rew]) kterm k_le1
      end in
    build 0 [] hc_term (SPEC (dev_carry a_last) BITVAL_BOUND) in
  let wB_list =
    wB0 :: List.init (L - 1) (fun idx ->
      let j = idx + 1 in
      let step = b0 + j in
      let prev = step - 1 in
      let rj = r j in
      let h_s_read = dev_req asms (eq (dvg_read64 rj (st step)) (dev_sum step)) in
      let h_add =
        dev_req asms (eq (dvg_read64 rj (st step))
          (dvg_wadd (dvg_read64 rj (st prev))
             (dvg_word_bitval (dvg_read_cf (st prev))))) in
      let h_prev =
        dev_req asms (eq (dvg_read64 rj (st prev)) (dev_sum (a0 + j))) in
      TRANS (SYM h_s_read) (REWRITE_RULE[h_prev] h_add)) in
  let f_B_list =
    let f0 = dev_split_word_eq wB0 (if has_mul then [dvg_word_mul_small C] else []) in
    f0 :: List.init (L - 1) (fun idx ->
      let j = idx + 1 in
      let (_, _, _, _, k_cf_prev, _, _) = List.nth cf_entries (j - 1) in
      dev_split_word_eq (List.nth wB_list j) [k_cf_prev]) in
  let fold2_tel = dvg_carry_tel_n dev_bnum L f_B_list in
  let f1_t = dvg_weighted (List.init L (fun j -> val_sum (b0 + j))) in
  let f2_t = dvg_weighted (List.init L (fun j -> val_sum (c0 + j))) in
  let w1_t = dvg_weighted (List.init L (fun j -> val_sum (a0 + j))) in
  let f_restore = dvg_weighted (List.init L (fun j -> val_sum (d0 + j))) in
  let (_, k_last_t, _, _) = dev_carry_parts (List.nth f_B_list (L - 1)) in
  let fold2_clean =
    dev_ac_rewrite fold2_tel
      (addn f1_t (muln ev k_last_t))
      (addn w1_t hc_term) in
  (* stage A weighted telescope *)
  let e0_0 = REWRITE_RULE[mem_val_digit] (t_of a0) in
  let u0 = snd (dest_eq (concl e0_0)) in
  let stageA_eqs =
    List.init L (fun j ->
      if j = 0 then
        TRANS e0_0 (SPEC u0 (ARITH_RULE `!x:num. x = x + 0`))
      else if has_mul && j = 1 then begin
        let target =
          addn (addn (dev_val_mk (List.nth bwords 0)) high_val)
            (bc (a0 + j - 1)) in
        dev_reorder_add_rhs (t_of (a0 + j)) target
      end else begin
        let target =
          addn (dev_val_mk (List.nth bwords (j - 1))) (bc (a0 + j - 1)) in
        dev_reorder_add_rhs (t_of (a0 + j)) target
      end) in
  let stageA_raw = dvg_carry_tel_n dev_bnum L stageA_eqs in
  let stageA = REWRITE_RULE[ADD_CLAUSES] stageA_raw in
  let stageA_left = addn w1_t (muln ev (bc a_last)) in
  let rotated_words =
    List.nth bwords (L - 1) :: List.init (L - 1) (fun j -> List.nth bwords j) in
  let rotated_vals = List.map dev_val_mk rotated_words in
  let w_t = dvg_weighted rotated_vals in
  let stageA_d, terminal_bound_opt =
    if has_mul then begin
      let mid =
        addn tlo_t (addn low_val (muln dev_bnum high_val)) in
      let stageA_mid = dev_ac_rewrite stageA stageA_left mid in
      let stageA_d = REWRITE_RULE[mul_split] stageA_mid in
      let words_tlo =
        dev_word_mk d_term ::
          List.init (L - 1) (fun j -> List.nth bwords j) in
      let bd_term = mk_comb(mk_comb(dvg_bigdigit_tm, n), i) in
      if not (aconv d_term bd_term) then
        failwith ("XCII610 pres: digit is not bigdigit n i: " ^
                  string_of_term d_term);
      let val_d_word = SPECL [n; i] VAL_WORD_BIGDIGIT in
      let tlo_bound =
        REWRITE_RULE[val_d_word] (dvg_bignum_bound_at L words_tlo) in
      let b_last_bound = SPEC b_last_word DEV_VAL_BOUND_B in
      let c_pos = dvg_ground (lt `0:num` cnum) in
      let bC_C_le_E =
        MP (SPECL [b_last_val; cnum; dev_bnum; ev] dvg_bC_C_le_E)
          (dev_conj_list [b_last_bound; c_pos; dvg_CB_le_E L C]) in
      let w1_bound0 =
        dvg_bignum_bound_at L (List.init L (fun j -> dev_sum (a0 + j))) in
      let terminal_bound =
        dev_mp "dvg_terminal_bound_C"
          (SPECL [ev; cnum; tlo_t; w1_t; muln b_last_val cnum; bc a_last]
             dvg_terminal_bound_C)
          (dev_conj_list
             [tlo_bound; w1_bound0; SPEC (dev_carry a_last) BITVAL_BOUND;
              stageA_d; bC_C_le_E]) in
      (stageA_d, Some terminal_bound)
    end else begin
      let stageA_d =
        dev_ac_rewrite stageA stageA_left (addn d_term w_t) in
      (stageA_d, None)
    end in
  let d_bound = REWRITE_RULE[DEV_TWO64] (SPECL [n; i] BIGDIGIT_BOUND) in
  let w_bound = dvg_bignum_bound_at L rotated_words in
  let w1_bound =
    dvg_bignum_bound_at L (List.init L (fun j -> dev_sum (a0 + j))) in
  let terminal_bound =
    if has_mul then
      (match terminal_bound_opt with Some th -> th | None -> failwith "terminal")
    else
      dev_mp "dvg_terminal_bound"
        (SPECL [dev_bnum; ev; w_t; w1_t; d_term; bc a_last] DEV_TERMINAL_BOUND)
        (dev_conj_list
           [DEV_ONE_LT_B; dvg_B_lt_E L; d_bound; w_bound; w1_bound;
            stageA_d; SPEC (dev_carry a_last) BITVAL_BOUND]) in
  let f1_bound =
    dvg_bignum_bound_at L (List.init L (fun j -> dev_sum (b0 + j))) in
  let k_last_zero =
    MP (SPECL [ev; f1_t; addn w1_t hc_term; k_last_t] DEV_CARRY_ZERO_BOUND)
      (dev_conj_list [dvg_E_pos L; f1_bound; terminal_bound; fold2_clean]) in
  let bridge_raw = REWRITE_RULE[k_last_zero] fold2_clean in
  let bridge = REWRITE_RULE[MULT_CLAUSES; ADD_CLAUSES] bridge_raw in
  let n_eq_n1 = ARITH_RULE `!n:num. n = n * 1` in
  let bridge_rec
    = if has_mul then bridge
      else begin
        let ctop_eq1 = SPEC (bc a_last) n_eq_n1 in
        let ap_bridge = AP_TERM (mk_comb(dev_add_tm, w1_t)) ctop_eq1 in
        TRANS bridge ap_bridge
      end in
  (* stage C equations (add C) *)
  let wC_list =
    let h_s_read = dev_req asms (eq (dvg_read64 r0 (st c0)) (dev_sum c0)) in
    let h_add =
      dev_req asms (eq (dvg_read64 r0 (st c0))
        (dvg_wadd (dvg_read64 r0 (st (c0 - 1))) (dev_word_mk cnum))) in
    let h_prev =
      dev_req asms (eq (dvg_read64 r0 (st (c0 - 1))) (dev_sum b0)) in
    let wC0 =
      TRANS (SYM h_s_read) (REWRITE_RULE[h_prev] h_add) in
    wC0 :: List.init (L - 1) (fun idx ->
      let j = idx + 1 in
      let step = c0 + j in
      let prev = step - 1 in
      let rj = r j in
      let h_s_read = dev_req asms (eq (dvg_read64 rj (st step)) (dev_sum step)) in
      let h_add =
        dev_req asms (eq (dvg_read64 rj (st step))
          (dvg_wadd (dvg_read64 rj (st prev))
             (dvg_word_bitval (dvg_read_cf (st prev))))) in
      let h_prev =
        dev_req asms (eq (dvg_read64 rj (st prev)) (dev_sum (b0 + j))) in
      let h_cf =
        dev_req asms (dvg_mk_beq (dvg_read_cf (st prev)) (dev_carry prev)) in
      TRANS (SYM h_s_read)
        (REWRITE_RULE[h_prev; AP_TERM dev_bitval_const h_cf] h_add)) in
  let add1_next kk kprev =
    let tk = t_of kk in
    let tkp = t_of kprev in
    let (lp, _) = dest_eq (concl tkp) in
    let rp = snd (dest_eq (concl tkp)) in
    let rk = snd (dest_eq (concl tk)) in
    let extra = bc (kk - 1) in
    let e1 = AC ADD_AC (eq rk (addn extra rp)) in
    let t1 = TRANS tk e1 in
    let t2 = REWRITE_RULE[SYM tkp] t1 in
    let e2 = AC ADD_AC (eq (snd (dest_eq (concl t2))) (addn lp extra)) in
    let t3 = TRANS t2 e2 in
    dev_cancel_add t3 in
  let aC_list =
    let a0c =
      dev_cancel_add (REWRITE_RULE[SYM (t_of b0)] (t_of c0)) in
    a0c :: List.init (L - 1) (fun idx ->
      let j = idx + 1 in add1_next (c0 + j) (b0 + j)) in
  let add1_tel = dvg_carry_tel_n dev_bnum L aC_list in
  let add1_clean =
    dev_ac_rewrite add1_tel
      (addn f2_t (muln ev (bc c_last)))
      (addn f1_t cnum) in
  let c_last_bound = SPEC (dev_carry c_last) BITVAL_BOUND in
  (* restore equations and correction *)
  let mask_cell = ref None in
  let b_list =
    List.init L (fun j ->
      let dj = d0 + j in
      let t_dj =
        REWRITE_RULE[dev_one_mult; SYM (List.nth wC_list j)] (t_of dj) in
      let target_rhs = addn (val_sum (c0 + j)) (muln dev_bnum (bc dj)) in
      let bj = reorder_rhs t_dj target_rhs in
      if j = 0 then begin
        let (lhs, _) = dest_eq (concl bj) in
        let (_, mask_t) = dest_binop dev_add_tm lhs in
        mask_cell := Some mask_t
      end;
      bj) in
  let mask_t = match !mask_cell with
    | Some m -> m
    | None -> failwith "XCII610 pres: no mask term" in
  let mask_calc = SPEC (dev_carry c_last) (dvg_mask_val_rule C) in
  let mask_sum =
    REWRITE_RULE[SYM mask_calc]
      (SPEC (dev_carry c_last) (dvg_mask_add_rule C)) in
  let mask_le_F2 =
    MP (SPECL [ev; cnum; f1_t; f2_t; bc c_last; mask_t] dvg_mask_le_F2_rule)
      (dev_conj_list [dvg_C_le_E L C; c_last_bound; mask_sum; add1_clean]) in
  let borrow_eqs = List.map SYM b_list in
  let borrow_tel = dvg_carry_tel_n dev_bnum L borrow_eqs in
  let borrow_clean =
    dev_ac_rewrite borrow_tel
      (addn f2_t (muln ev (bc d_last)))
      (addn f_restore mask_t) in
  let restore_bound =
    dvg_bignum_bound_at L (List.init L (fun j -> dev_sum (d0 + j))) in
  let borrow_zero =
    MP (SPECL [ev; f2_t; f_restore; mask_t; bc d_last] dvg_borrow_zero)
      (dev_conj_list
         [dvg_E_pos L; mask_le_F2; restore_bound; SYM borrow_clean]) in
  let borrow_clean_zero =
    REWRITE_RULE[borrow_zero; MULT_CLAUSES; ADD_CLAUSES] borrow_clean in
  let corr_eq =
    MP (SPECL [ev; cnum; f2_t; f1_t; f_restore; mask_t; bc c_last]
           dvg_corr_algebra)
      (dev_conj_list
         [dvg_E_pos L; dvg_C_le_E L C; c_last_bound; mask_sum;
          add1_clean; borrow_clean_zero]) in
  let corr_eq_n = REWRITE_RULE[SYM (dvg_NC_eq_EMC L C)] corr_eq in
  let corr_clean =
    dev_ac_rewrite corr_eq_n
      (addn f_restore (muln ntermv (bc c_last)))
      f1_t in
  let f2_bound =
    dvg_bignum_bound_at L (List.init L (fun j -> dev_sum (c0 + j))) in
  let fin_lt =
    dev_mp "dvg_fin_lt"
      (SPECL [ev; cnum; ntermv; f_restore; f1_t; f2_t; bc c_last]
         dvg_fin_lt_rule)
      (dev_conj_list
         [dvg_E_pos L; dvg_C_le_E L C; dvg_C_le_N L C;
          dvg_NC_eq_EMC L C; c_last_bound; corr_clean;
          add1_clean; f2_bound; f1_bound]) in
  let fin_mod =
    dev_mp "dvg_fin_mod"
      (SPECL [ntermv; f_restore; f1_t; bc c_last] DEV_FIN_MOD)
      (dev_conj_list [corr_clean; fin_lt; dvg_NC_pos L C]) in
  (* digit recurrence *)
  let m_term = dev_mk_bignum bwords in
  let m_bignum_eq = SPECL bwords (dvg_bignum_num_rule L) in
  let m_mul_eq =
    MK_COMB (AP_TERM dev_mul_tm m_bignum_eq, REFL dev_bnum) in
  let p1_lhs_eq =
    MK_COMB (AP_TERM dev_add_tm m_mul_eq, REFL d_term) in
  let p1_id =
    SPECL (List.map (fun v -> dev_val_mk v) bwords @ [d_term])
      (dvg_p1_id_rule L) in
  let p1 = TRANS p1_lhs_eq p1_id in
  let mul_comm = SPECL [ev; bc a_last] MULT_SYM in
  let p2 =
    if has_mul then
      REWRITE_RULE[mul_comm] (SYM stageA_d)
    else begin
      let stageA_tlo =
        dev_ac_rewrite stageA_d stageA_left (addn tlo_t b_last_val) in
      let stageA_rev = SYM stageA_tlo in
      let p2a = REWRITE_RULE[mul_comm] stageA_rev in
      let blast_eq1 = SPEC b_last_val n_eq_n1 in
      let ap_p2 = AP_TERM (mk_comb(dev_add_tm, tlo_t)) blast_eq1 in
      TRANS (SYM ap_p2) p2a
    end in
  let rec0 =
    SPECL [dev_bnum; mk_small_numeral L; cnum;
           m_term; d_term; tlo_t; b_last_val; bc a_last; w1_t; f1_t]
      DEV_DIGIT_RECURRENCE in
  let rec1 =
    REWRITE_RULE[dvg_bexp_L_rule L; SYM (dvg_NC_eq_EMC L C)] rec0 in
  let rec_thm =
    MP rec1 (dev_conj_list [p1; p2; bridge_rec; dvg_C_le_E L C]) in
  (* highdigit transport *)
  let nDIVpre =
    mk_binop dev_div_tm n
      (mk_binop dev_exp_tm (mk_small_numeral 2)
         (mk_binop dev_mul_tm (mk_small_numeral 64)
            (mk_binop dev_add_tm i (mk_small_numeral 1)))) in
  let hpre_num = REWRITE_RULE[ndef] hpre in
  let hstep_raw = SPECL [n; i] DEV_HIGHDIGIT_STEP in
  let hstep = REWRITE_RULE[highdigits; DEV_TWO64] hstep_raw in
  let hd_inst = SPECL [dev_bnum; ntermv; nDIVpre; d_term] DEV_HIGHDIGIT_MOD in
  let h_premul = MK_COMB (AP_TERM dev_mul_tm hpre_num, REFL dev_bnum) in
  let h_mul =
    TRANS h_premul
      (SPECL [mk_binop dev_mod_n_tm nDIVpre ntermv; dev_bnum] MULT_SYM) in
  let h_inner = MK_COMB (AP_TERM dev_add_tm h_mul, REFL d_term) in
  let h_mod1 = MK_COMB (AP_TERM dev_mod_n_tm h_inner, REFL ntermv) in
  let h_t1 = TRANS h_mod1 hd_inst in
  let h_rhs = MK_COMB (AP_TERM dev_mod_n_tm (SYM hstep), REFL ntermv) in
  let high_transport = TRANS h_t1 h_rhs in
  (* final assembly *)
  let fin_to_target =
    TRANS (SYM fin_mod) (TRANS (SYM rec_thm) high_transport) in
  let fin_target_const = REWRITE_RULE[SYM ndef] fin_to_target in
  let sums_d = List.init L (fun j -> dev_sum (d0 + j)) in
  let bignum_fin_eq = SPECL sums_d (dvg_bignum_num_rule L) in
  let bignum_target = TRANS bignum_fin_eq fin_target_const in
  let (glhs, _) = dest_eq goal in
  let (bconst, lis) = dest_comb glhs in
  if not (aconv bconst dev_bignum_const) then
    failwith "XCII610 pres: goal lhs not bignum";
  let gs = dev_list_elems lis in
  if List.length gs <> L then
    failwith ("XCII610 pres: goal has " ^ string_of_int (List.length gs) ^
              " limbs, expected " ^ string_of_int L);
  let eq_rules =
    List.concat (List.mapi (fun j g ->
      let dsum = dev_sum (d0 + j) in
      if aconv g dsum then []
      else begin
        let rj = r j in
        let h_dsum =
          dev_req asms (eq (dvg_read64 rj (st (d0 + j))) dsum) in
        let h_step =
          dev_find_asm asms
            (fun th ->
               try
                 let (l, rr) = dest_eq (concl th) in
                 aconv l (dvg_read64 rj (st (d0 + j))) &&
                 (try
                    let (f, _) = dest_comb rr in
                    let (op, _) = dest_comb f in
                    aconv op dev_word_sub_op
                  with _ -> false)
               with _ -> false)
            ("pres restore step for limb " ^ string_of_int j) in
        let rules =
          if j = 0 then begin
            let mword =
              match dest_comb mask_t with
              | (f, w) when f = dev_val_const -> w
              | _ -> failwith "XCII610 pres: mask not val" in
            let h_r0_m =
              dev_req asms (eq (dvg_read64 r0 (st (d0 - 1))) (dev_sum c0)) in
            let h_rbp_m =
              dev_req asms (eq (dvg_read64 dvg_rbp (st (d0 - 1))) mword) in
            [h_r0_m; h_rbp_m; List.nth wC_list 0]
          end else begin
            let src = d0 + j - 1 in
            let h_src_sum =
              dev_req asms (eq (dvg_read64 rj (st src))
                (dev_sum (c0 + j))) in
            let h_cf_src =
              dev_req asms (dvg_mk_beq (dvg_read_cf (st src))
                (dev_carry src)) in
            [h_src_sum; List.nth wC_list j; h_cf_src]
          end in
        let rewritten = REWRITE_RULE rules h_step in
        let rhs = snd (dest_eq (concl rewritten)) in
        if not (aconv rhs g) then
          failwith ("XCII610 pres limb " ^ string_of_int j ^
                    " mismatch\nGOAL_LIMB: " ^ string_of_term g ^
                    "\nDERIVED:   " ^ string_of_term rhs ^
                    "\nSTEP: " ^ string_of_term (concl h_step));
        [TRANS (SYM h_dsum) rewritten]
      end) gs) in
  let final_thm = REWRITE_RULE eq_rules bignum_target in
  if aconv (concl final_thm) goal then final_thm
  else failwith ("XCII610 pres final mismatch\nGOAL: " ^ string_of_term goal ^
                 "\nTH: " ^ string_of_term (concl final_thm));;

let dvg_pres_stage1_tac L C regs : tactic = fun (asms, goal) ->
  (try
     let th = dvg_pres_stage1 L C regs asms goal in
     if aconv (concl th) goal then
       (Printf.printf "PRES_CLOSED\n%!"; ACCEPT_TAC th (asms, goal))
     else (
       Printf.printf "PRES_FINAL_MISMATCH\nGOAL: %s\nTH: %s\n%!"
         (string_of_term goal) (string_of_term (concl th));
       failwith "final theorem does not match goal")
   with e ->
     Printf.printf "PRES1_ERROR: %s\n%!" (Printexc.to_string e);
     raise e);;
"""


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

(* XCII.611: parametric weighted carry-chain telescope by induction on n.
   The sum is stated over `{i | i < n}` first so the induction base is the
   empty sum and the step adds the n-th term; under `0 < n` it is converted to
   `nsum (0..n-1)` with `NUMSEG_LT`.  The step is built from scaling,
   distribution, associativity/cancellation and additive AC, not from an
   arithmetic solver on an expanded telescope goal. *)
let DEV_EXP_MUL_SUC = prove(
  `!B (m:num). (B EXP m) * B = B EXP (SUC m)`,
  REPEAT GEN_TAC THEN ONCE_REWRITE_TAC[MULT_SYM] THEN REWRITE_TAC[EXP]);;

let DEV_EXP_POS =
  let B = `B:num` and n = `n:num` in
  let h = ASSUME `1 < (B:num)` in
  let hpos = MP (SPEC B (ARITH_RULE `!B:num. 1 < B ==> 0 < B`)) h in
  let hne = EQ_MP (SPEC B LT_NZ) hpos in
  let eql = REWRITE_RULE[OR_CLAUSES] (SPECL [n; B] EXP_LT_0) in
  let hposn = EQ_MP (SYM eql) (DISJ1 hne `(n:num) = 0`) in
  GENL [B; n] (DISCH `1 < (B:num)` hposn) ;;

let DEV_LT_SUC = prove(
  `!n:num. n < SUC n`,
  GEN_TAC THEN REWRITE_TAC[LT_SUC_LE; LE_REFL]);;

let DEV_LT_SUC_IMP = prove(
  `!m n:num. m < n ==> m < SUC n`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[LT_SUC_LE] THEN
  MATCH_MP_TAC LT_IMP_LE THEN ASM_REWRITE_TAC[]);;

let DEV_NUMSEG_LT_POS = prove(
  `!n:num. 0 < n ==> {x | x < n} = 0..(n - 1)`,
  REPEAT GEN_TAC THEN DISCH_TAC THEN
  REWRITE_TAC[EXTENSION; IN_ELIM_THM; IN_NUMSEG] THEN
  ASM_ARITH_TAC);;

let DEV_ADD_STEP =
  let S = `S:num` and x = `x:num` and q = `q:num` and y = `y:num`
  and z = `z:num` and R = `R:num` and c = `c:num` in
  let ant = `(S:num) + z = R + c /\ x + q = y + z` in
  let h = ASSUME ant in
  let h1 = CONJUNCT1 h in
  let h2 = CONJUNCT2 h in
  let assoc = SYM (SPECL [S; x; q] ADD_ASSOC) in
  let ap = AP_TERM (mk_comb(dev_add_tm, S)) h2 in
  let e1 = TRANS assoc ap in
  let e2 = AC ADD_AC `S + (y + z) = (S + z) + y` in
  let h1add = MK_COMB (AP_TERM dev_add_tm h1, REFL y) in
  let e3 = AC ADD_AC `(R + c) + y = (R + y) + c` in
  let res = TRANS e1 (TRANS e2 (TRANS h1add e3)) in
  GENL [S; x; q; y; z; R; c] (DISCH ant res) ;;

let DEV_WC_TEL_LT = prove(
  `!B (v:num->num) (u:num->num) (c:num->num) n.
     (!i. i < n ==> v i + B * c (i + 1) = u i + c i)
     ==> nsum {i | i < n} (\i. (B EXP i) * v i) + (B EXP n) * c n
       = nsum {i | i < n} (\i. (B EXP i) * u i) + c 0`,
  MAP_EVERY X_GEN_TAC [`B:num`; `v:num->num`; `u:num->num`; `c:num->num`] THEN
  INDUCT_TAC THENL
   [REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT; EXP; MULT_CLAUSES; ADD_CLAUSES];
    POP_ASSUM (fun ih -> DISCH_THEN (fun heqs ->
      let n_tm = `n:num` in
      let i = `i:num` in
      let lt_i_n = `i < (n:num)` in
      let step_imp = SPECL [i; n_tm] DEV_LT_SUC_IMP in
      let eq_i = MP (SPEC i heqs) (MP step_imp (ASSUME lt_i_n)) in
      let hpre = GEN i (DISCH lt_i_n eq_i) in
      let tel_pre = MP ih hpre in
      let eqn = MP (SPEC n_tm heqs) (SPEC n_tm DEV_LT_SUC) in
      let scaled0 = AP_TERM (mk_comb(dev_mul_tm, mk_binop dev_exp_tm `B:num` n_tm)) eqn in
      let scaled = REWRITE_RULE [LEFT_ADD_DISTRIB; MULT_ASSOC; DEV_EXP_MUL_SUC] scaled0 in
      let fv = `\i:num. ((B:num) EXP i) * (v:num->num) i` in
      let fu = `\i:num. ((B:num) EXP i) * (u:num->num) i` in
      let fvar = `f:num->num` in
      let sv_step = BETA_RULE (SPEC n_tm (INST [fv, fvar] (CONJUNCT2 NSUM_CLAUSES_NUMSEG_LT))) in
      let su_step = BETA_RULE (SPEC n_tm (INST [fu, fvar] (CONJUNCT2 NSUM_CLAUSES_NUMSEG_LT))) in
      let ltel, rtel = dest_eq (concl tel_pre) in
      let sv_n, _ = dest_binop dev_add_tm ltel in
      let su_n, _ = dest_binop dev_add_tm rtel in
      let cc = snd (dest_binop dev_add_tm rtel) in
      let lsc, rsc = dest_eq (concl scaled) in
      let x, q = dest_binop dev_add_tm lsc in
      let y, z = dest_binop dev_add_tm rsc in
      let inst_add = SPECL [sv_n; x; q; y; z; su_n; cc] DEV_ADD_STEP in
      let step_eq = MP inst_add (CONJ tel_pre scaled) in
      let add1n = SYM (SPEC n_tm ADD1) in
      let step_th = REWRITE_RULE [add1n; SYM sv_step; SYM su_step] step_eq in
      ACCEPT_TAC step_th)) ]);;

let DEV_WC_TEL_N =
  let B = `B:num` and v = `v:num->num` and u = `u:num->num`
  and c = `c:num->num` and n = `n:num` in
  let ant =
    `0 < (n:num) /\
     (!i. i < (n:num) ==> (v:num->num) i + (B:num) * (c:num->num) (i + 1)
                           = (u:num->num) i + (c:num->num) i)` in
  let h = ASSUME ant in
  let hpos = CONJUNCT1 h in
  let heq = CONJUNCT2 h in
  let tel_lt = MP (SPECL [B; v; u; c; n] DEV_WC_TEL_LT) heq in
  let numseg_eq = MP (SPEC n DEV_NUMSEG_LT_POS) hpos in
  let tel = REWRITE_RULE [numseg_eq] tel_lt in
  GENL [B; v; u; c; n] (DISCH ant tel) ;;

let DEV_ZERO_LT_4 = prove(`0 < 4`, NUM_REDUCE_TAC);;

let DEV_WEIGHTED_CARRY_TELESCOPE = prove(
  `!B v0 v1 v2 v3 u0 u1 u2 u3 c c0 c1 c2 c3.
     (v0:num) + (B:num) * (c0:num) = (u0:num) + (c:num) /\
     (v1:num) + (B:num) * (c1:num) = (u1:num) + (c0:num) /\
     (v2:num) + (B:num) * (c2:num) = (u2:num) + (c1:num) /\
     (v3:num) + (B:num) * (c3:num) = (u3:num) + (c2:num)
     ==> (v0:num) + (B:num) * (v1:num) + ((B:num) EXP 2) * (v2:num)
         + ((B:num) EXP 3) * (v3:num) + ((B:num) EXP 4) * (c3:num)
       = (u0:num) + (B:num) * (u1:num) + ((B:num) EXP 2) * (u2:num)
         + ((B:num) EXP 3) * (u3:num) + (c:num)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  let vfun = `\i:num. if i = 0 then (v0:num) else if i = 1 then v1 else if i = 2 then v2 else v3` in
  let ufun = `\i:num. if i = 0 then (u0:num) else if i = 1 then u1 else if i = 2 then u2 else u3` in
  let cfun = `\i:num. if i = 0 then (c:num) else if i = 1 then c0 else if i = 2 then c1 else if i = 3 then c2 else c3` in
  let side0 = `!i:num. i < 4 ==> (vfun:num->num) i + (B:num) * (cfun:num->num) (i + 1)
                             = (ufun:num->num) i + (cfun:num->num) i` in
  let side = subst [vfun, `vfun:num->num`; ufun, `ufun:num->num`; cfun, `cfun:num->num`] side0 in
  SUBGOAL_THEN side
    (fun hside ->
      let inst = SPECL [`B:num`; vfun; ufun; cfun; `4:num`] DEV_WC_TEL_N in
      let tel4 = MP inst (CONJ DEV_ZERO_LT_4 hside) in
      let sub41 = NUM_REDUCE_CONV `(4 - 1):num` in
      let tel4a = REWRITE_RULE[sub41] tel4 in
      let tel4b = CONV_RULE (ONCE_DEPTH_CONV EXPAND_NSUM_CONV) tel4a in
      let tel4c = CONV_RULE NUM_REDUCE_CONV tel4b in
      let tel4d = REWRITE_RULE[COND_CLAUSES; BETA_THM; EXP; EXP_1; MULT_CLAUSES] tel4c in
      let target =
        `(v0:num) + (B:num) * (v1:num) + ((B:num) EXP 2) * (v2:num)
           + ((B:num) EXP 3) * (v3:num) + ((B:num) EXP 4) * (c3:num)
         = (u0:num) + (B:num) * (u1:num) + ((B:num) EXP 2) * (u2:num)
           + ((B:num) EXP 3) * (u3:num) + (c:num)` in
      let lcur, rcur = dest_eq (concl tel4d) in
      let ltgt, rtgt = dest_eq target in
      let lth = AC ADD_AC (dev_mk_eq ltgt lcur) in
      let rth = AC ADD_AC (dev_mk_eq rcur rtgt) in
      let eth = TRANS lth (TRANS tel4d rth) in
      ACCEPT_TAC eth)
  THEN
   (CONV_TAC EXPAND_CASES_CONV THEN REPEAT CONJ_TAC THEN
    BETA_TAC THEN
    CONV_TAC NUM_REDUCE_CONV THEN
    REWRITE_TAC[COND_CLAUSES] THEN
    ASM_REWRITE_TAC[]));;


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

let DEV_TERMINAL_CARRY_ZERO_N =
  let B = `B:num` and v = `v:num->num` and u = `u:num->num`
  and c = `c:num->num` and n = `n:num` in
  let ant =
    `0 < (n:num) /\ 1 < (B:num) /\
     nsum (0..n - 1) (\i. ((B:num) EXP i) * (v:num->num) i) < ((B:num) EXP n) /\
     nsum (0..n - 1) (\i. ((B:num) EXP i) * (u:num->num) i) + ((c:num->num) 0) < ((B:num) EXP n) /\
     (!i. i < (n:num) ==> (v:num->num) i + (B:num) * (c:num->num) (i + 1)
                           = (u:num->num) i + (c:num->num) i)` in
  let h = ASSUME ant in
  let hpos = CONJUNCT1 h in
  let r1 = CONJUNCT2 h in
  let hB = CONJUNCT1 r1 in
  let r2 = CONJUNCT2 r1 in
  let hV = CONJUNCT1 r2 in
  let r3 = CONJUNCT2 r2 in
  let hW = CONJUNCT1 r3 in
  let hE = CONJUNCT2 r3 in
  let tel = MP (SPECL [B; v; u; c; n] DEV_WC_TEL_N) (CONJ hpos hE) in
  let ltel, rtel = dest_eq (concl tel) in
  let vt, ect = dest_binop dev_add_tm ltel in
  let et, ct = dest_binop dev_mul_tm ect in
  let hposE = MP (SPECL [B; n] DEV_EXP_POS) hB in
  let hz = MP (SPECL [et; vt; rtel; ct] DEV_CARRY_ZERO_BOUND)
    (CONJ hposE (CONJ hV (CONJ hW tel))) in
  GENL [B; v; u; c; n] (DISCH ant hz) ;;
''')
    lines.append("")
    return "\n".join(lines) + MODULI_EXT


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
