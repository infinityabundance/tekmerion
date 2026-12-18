#!/usr/bin/env python3
"""Private synthetic constant-multiply-mod (`cmul`) corpus with full reduction.

T11.115.3.  The previous private ``cmul`` corpus used ``p_n = 2^(64n) - 1`` and
the guard ``a < 2^(64(n-1))`` so the product was strictly below the modulus and
no reduction was performed.  This generator builds target-class private x86
routines whose machine arithmetic performs the full modular reduction for an
unguarded ``a < p`` input and an arbitrary 64-bit word constant ``c``:

* ``p_cmul_real_p384`` (width 6): the public p384 pseudo-Mersenne modulus
  ``p = 2^384 - C`` with ``C = 2^128 + 2^96 - 2^32 + 1``.  The routine forms
  the 7-limb product ``T = c*a``, folds ``P = C*T6`` into ``T_low``, folds the
  ``2^384`` carry by ``+C`` and performs one conditional subtraction of ``p``.
* ``p_cmul_real_p521`` (width 9): the public p521 modulus ``p = 2^521 - 1``.
  The routine forms the 10-limb product ``T = c*a``, splits
  ``T = L + H*2^521`` with ``H = (T8 >> 9) + T9*2^55`` (two limbs), forms
  ``S = L + H`` and performs one conditional subtraction of ``p``.

Both queries retain the target shape

    a < p ==> bignum_from_memory (z,n) s = (val c * a) MOD p

and the routines implement the full multiply and reduction for arbitrary
`a < p` and arbitrary 64-bit `c`.  The script is deterministic and uses only
the Python standard library.  No benchmark proof file or proof object is read.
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
OUT = HERE.parent / "research" / "dev-corpus" / "cmul-real"

# Public p384 offset C = 2^128 + 2^96 - 2^32 + 1 (p_384 = 2^384 - C).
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
            "arch": "x86",
            "n": 6,
            "name": "p_cmul_real_p384",
            "modulus": p384,
            "R": 1 << 384,
            "residue": (1 << 384) % p384,
            "family": "cmul_real_p384_like",
            "C": C384,
            "C_limbs": limbs_of(C384, 3),
            "p_limbs": limbs_of(p384, 6),
            "symbol": "bignum_cmul_real_x86_p384",
            "theorem": "P_CMUL_REAL_X86_P384_CORRECT",
            "exec_name": "P_CMUL_REAL_X86_P384_EXEC",
        },
        {
            "class": "p521_like_shift",
            "arch": "x86",
            "n": 9,
            "name": "p_cmul_real_p521",
            "modulus": p521,
            "R": 1 << 576,
            "residue": (1 << 576) % p521,
            "family": "cmul_real_p521_like",
            "C": None,
            "C_limbs": None,
            "p_limbs": limbs_of(p521, 9),
            "symbol": "bignum_cmul_real_x86_p521",
            "theorem": "P_CMUL_REAL_X86_P521_CORRECT",
            "exec_name": "P_CMUL_REAL_X86_P521_EXEC",
        },
    ]


def histogram(items) -> dict:
    counts: dict[str, int] = {}
    for item in items:
        counts[item] = counts.get(item, 0) + 1
    return dict(sorted(counts.items()))


def mem(base: str, off: int) -> str:
    return f"[{base}]" if off == 0 else f"[{base}+{off}]"


def x86_p384_instructions(spec: dict):
    """p384-like full reduction: T=c*a, P=C*T6, X=T_low+P, conditional reduce."""
    if spec["n"] != 6 or spec["C_limbs"] is None:
        raise SystemExit("x86 p384 generator requires n=6 with C limbs")
    ins = [("endbr64", "", "CET landing pad (trimmed from the code constant)")]
    C_limbs = list(spec["C_limbs"])
    p_limbs = list(spec["p_limbs"])
    if len(C_limbs) > 4:
        raise SystemExit("x86 p384 generator supports at most four C limbs")

    def emit(mnemonic: str, operands: str = "", note: str = "") -> None:
        ins.append((mnemonic, operands, note))

    def mov_imm(reg: str, value: int, note: str = "") -> None:
        emit("mov", f"{reg}, 0x{value:x}", note)

    # ABI: rdi = z, rsi = c, rdx = x.  Load all input limbs before any store.
    A = ["r8", "r9", "r10", "r11", "r12", "r13"]
    for i in range(6):
        emit("mov", f"{A[i]}, {mem('rdx', 8 * i)}", f"load input limb {i}")

    # T = c * a over 7 limbs (T0..T5 to output scratch, T6 in rbp).
    emit("mov", "rbp, 0", "product carry = 0")
    for i in range(6):
        emit("mov", f"rax, {A[i]}", f"a_{i}")
        emit("mul", "rsi", f"rdx:rax = a_{i} * c")
        emit("add", "rax, rbp", f"add carry to low limb {i}")
        emit("adc", "rdx, 0", f"add carry-out to high limb {i}")
        emit("mov", "rbp, rdx", f"next carry after limb {i}")
        emit("mov", f"{mem('rdi', 8 * i)}, rax", f"store T{i}")

    # P = C * T6 over len(C)+1 limbs (column accumulation).
    P_regs = ["r8", "r9", "r10", "r11", "r12"]
    L = len(C_limbs)
    if L + 1 > len(P_regs):
        raise SystemExit("x86 p384 generator: P register pool too small")
    emit("mov", "rax, rbp", "T6")
    mov_imm("r12", C_limbs[0], "C limb 0")
    emit("mul", "r12", "rdx:rax = T6 * C0")
    emit("mov", f"{P_regs[0]}, rax", "P0 = lo(T6*C0)")
    emit("mov", "r13, rdx", "pending high of column 0")
    for j in range(1, L):
        emit("mov", "rax, rbp", f"T6 for C limb {j}")
        mov_imm("r12", C_limbs[j], f"C limb {j}")
        emit("mul", "r12", f"rdx:rax = T6 * C{j}")
        emit("add", "rax, r13", f"P{j} = lo + pending high")
        emit("mov", f"{P_regs[j]}, rax", f"store P{j}")
        emit("adc", "rdx, 0", f"add carry into high word after P{j}")
        emit("mov", "r13, rdx", f"pending high after column {j}")
    emit("mov", f"{P_regs[L]}, r13", f"P{L} = top limb of T6*C")

    # X = T_low + P over 6 limbs, carry out at bit 384 saved in rbp.
    emit("mov", "rax, [rdi]", "T0")
    emit("add", "rax, r8", "X0 = T0 + P0")
    emit("mov", "[rdi], rax", "store X0")
    emit("mov", "rcx, 0", "clear X carry")
    emit("adc", "rcx, 0", "X carry after limb 0")
    for k in range(1, 6):
        emit("mov", f"rax, {mem('rdi', 8 * k)}", f"T{k}")
        if k <= L:
            emit("add", f"rax, {P_regs[k]}", f"T{k} + P{k}")
            emit("mov", "rdx, 0", f"clear carry capture {k}")
            emit("adc", "rdx, 0", f"carry of T{k}+P{k}")
            emit("add", "rax, rcx", f"+ X carry into limb {k}")
            emit("adc", "rdx, 0", f"accumulate X carry {k}")
            emit("mov", "rcx, rdx", f"update X carry after limb {k}")
        else:
            emit("add", "rax, rcx", f"T{k} + X carry")
            emit("mov", "rdx, 0", f"clear carry capture {k}")
            emit("adc", "rdx, 0", f"capture X carry {k}")
            emit("mov", "rcx, rdx", f"update X carry after limb {k}")
        emit("mov", f"{mem('rdi', 8 * k)}, rax", f"store X{k}")
    emit("mov", "rbp, rcx", "save X overflow at bit 384")

    # D = X - p over 6 limbs, borrow captured in r15.
    D = ["r8", "r9", "r10", "r11", "r12", "r13"]
    for i in range(6):
        emit("mov", f"{D[i]}, {mem('rdi', 8 * i)}", f"load X{i}")
        mov_imm("r14", p_limbs[i], f"p limb {i}")
        if i == 0:
            emit("sub", f"{D[i]}, r14", "X0 - p0")
        else:
            emit("sbb", f"{D[i]}, r14", f"X{i} - p{i} - borrow")
    emit("mov", "r15, 0", "clear borrow capture")
    emit("adc", "r15, 0", "borrow = 1 iff X < p")

    # W = overflow ? (X + C) : (borrow ? X : D).
    C_ext = C_limbs + [0] * (6 - len(C_limbs))
    emit("mov", "rbx, 0", "X+C carry initialise")
    for i in range(6):
        emit("mov", f"rax, {mem('rdi', 8 * i)}", f"load X{i}")
        mov_imm("rcx", C_ext[i], f"C limb {i}")
        emit("mov", "rdx, rax", f"Z{i} = X{i}")
        emit("add", "rdx, rcx", f"Z{i} + C{i}")
        emit("mov", "r14, 0", f"clear Z{i} carry")
        emit("adc", "r14, 0", f"capture Z{i} carry")
        emit("add", "rdx, rbx", f"+ X+C carry into limb {i}")
        emit("adc", "r14, 0", f"accumulate Z{i} carry")
        emit("mov", "rbx, r14", f"update X+C carry after limb {i}")
        emit("mov", f"r14, {D[i]}", f"val = D{i}")
        emit("test", "r15, r15", "borrow?")
        emit("cmovne", "r14, rax", f"if X<p keep X{i}")
        emit("test", "rbp, rbp", "overflow?")
        emit("cmovne", "r14, rdx", f"if overflow use Z{i}")
        emit("mov", f"{mem('rdi', 8 * i)}, r14", f"store result limb {i}")
    emit("ret", "", "")
    return ins


def x86_p521_instructions(spec: dict):
    """p521-like full reduction: T=c*a, split at 521, S=L+H, subtract p."""
    if spec["n"] != 9:
        raise SystemExit("x86 p521 generator requires n=9")
    ins = [("endbr64", "", "CET landing pad (trimmed from the code constant)")]
    p_limbs = list(spec["p_limbs"])
    c55 = 1 << 55

    def emit(mnemonic: str, operands: str = "", note: str = "") -> None:
        ins.append((mnemonic, operands, note))

    def mov_imm(reg: str, value: int, note: str = "") -> None:
        emit("mov", f"{reg}, 0x{value:x}", note)

    # ABI: rdi = z, rsi = c, rdx = x.  Load all input limbs before any store.
    A = ["r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15", "rcx"]
    for i in range(9):
        emit("mov", f"{A[i]}, {mem('rdx', 8 * i)}", f"load input limb {i}")

    # T = c * a over 10 limbs; T0..T8 in z scratch, T9 kept in rbp.
    emit("mov", "rbp, 0", "product carry = 0")
    for i in range(9):
        emit("mov", f"rax, {A[i]}", f"a_{i}")
        emit("mul", "rsi", f"rdx:rax = a_{i} * c")
        emit("add", "rax, rbp", f"add carry to low limb {i}")
        emit("adc", "rdx, 0", f"add carry-out to high limb {i}")
        emit("mov", "rbp, rdx", f"next carry after limb {i}")
        emit("mov", f"{mem('rdi', 8 * i)}, rax", f"store T{i}")

    # hi_part = T8 >> 9 = umulh(T8, 2^55); L8 = T8 - 512*hi_part.
    mov_imm("r8", c55, "2^55 constant")
    emit("mov", "rax, [rdi+64]", "T8")
    emit("mul", "r8", "rdx:rax = T8 * 2^55")
    emit("mov", "r10, rdx", "hi_part = T8 >> 9")
    mov_imm("r9", 512, "512 constant")
    emit("mov", "rax, r10", "hi_part")
    emit("mul", "r9", "rdx:rax = hi_part * 512")
    emit("mov", "rcx, [rdi+64]", "reload T8")
    emit("sub", "rcx, rax", "L8 = T8 - 512*hi_part")
    emit("mov", "[rdi+64], rcx", "store L8")

    # H = T9*2^55 + hi_part as two limbs (H0 in r8, H1 in r9).
    emit("mov", "rax, rbp", "T9")
    emit("mul", "r8", "rdx:rax = T9 * 2^55")
    emit("mov", "r8, rax", "H0 = lo(T9*2^55)")
    emit("mov", "r9, rdx", "H1 = hi(T9*2^55)")
    emit("add", "r8, r10", "H0 += hi_part")
    emit("adc", "r9, 0", "H1 += carry")

    # S = L + H over 9 limbs.
    emit("mov", "rax, [rdi]", "L0")
    emit("add", "rax, r8", "S0 = L0 + H0")
    emit("mov", "[rdi], rax", "store S0")
    emit("mov", "rcx, 0", "clear S carry")
    emit("adc", "rcx, 0", "S carry after limb 0")
    emit("mov", "rax, [rdi+8]", "L1")
    emit("mov", "rdx, 0", "clear capture")
    emit("add", "rax, r9", "L1 + H1")
    emit("adc", "rdx, 0", "capture limb1 carry")
    emit("add", "rax, rcx", "+ S carry into limb 1")
    emit("adc", "rdx, 0", "accumulate S limb1 carry")
    emit("mov", "rcx, rdx", "update S carry after limb 1")
    emit("mov", "[rdi+8], rax", "store S1")
    for i in range(2, 9):
        emit("mov", f"rax, {mem('rdi', 8 * i)}", f"L{i}")
        emit("add", "rax, rcx", f"L{i} + S carry")
        emit("mov", "rdx, 0", f"clear S{i} capture")
        emit("adc", "rdx, 0", f"capture S{i} carry")
        emit("mov", "rcx, rdx", f"update S carry after limb {i}")
        emit("mov", f"{mem('rdi', 8 * i)}, rax", f"store S{i}")

    # D = S - p over 9 limbs, borrow in rbx.
    D = ["r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15", "rcx"]
    for i in range(9):
        emit("mov", f"{D[i]}, {mem('rdi', 8 * i)}", f"load S{i}")
        mov_imm("rax", p_limbs[i], f"p limb {i}")
        if i == 0:
            emit("sub", f"{D[i]}, rax", "S0 - p0")
        else:
            emit("sbb", f"{D[i]}, rax", f"S{i} - p{i} - borrow")
    emit("mov", "rbx, 0", "clear borrow capture")
    emit("adc", "rbx, 0", "borrow = 1 iff S < p")

    # W = borrow ? S : D.
    for i in range(9):
        emit("mov", f"rax, {mem('rdi', 8 * i)}", f"load S{i}")
        emit("mov", f"rdx, {D[i]}", f"D{i}")
        emit("test", "rbx, rbx", "borrow?")
        emit("cmovne", "rdx, rax", f"if S<p keep S{i}")
        emit("mov", f"{mem('rdi', 8 * i)}, rdx", f"store result limb {i}")
    emit("ret", "", "")
    return ins


def render_x86(symbol: str, spec: dict, ins, task_note: str) -> str:
    n = spec["n"]
    lines = [
        "// Private synthesised x86_64 full-reduction constant-multiply-mod corpus.",
        f"// {task_note}: generated by tools/dev_corpus_cmul_real.py (do not edit).",
        "//",
        f"// z[0..{n-1}] := (val c * a) MOD {spec['name']}  for a < {spec['name']}",
        f"// modulus = {spec['modulus']}",
        "// ABI (System V): rdi = z, rsi = c, rdx = x.",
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
    entry_word = "word pc" if entry == 0 else f"word (pc + 0x{entry:x})"
    return (
        f"`!z c x a pc.\n"
        f"        nonoverlapping (word pc,0x{span:x}) (z,8 * {n})\n"
        f"        ==> ensures x86\n"
        f"             (\\s. bytes_loaded s (word pc) (BUTLAST {symbol}_tmc) /\\\n"
        f"                  read RIP s = {entry_word} /\\\n"
        f"                  C_ARGUMENTS [z; c; x] s /\\\n"
        f"                  bignum_from_memory (x,{n}) s = a)\n"
        f"             (\\s. read RIP s = word (pc + 0x{end:x}) /\\\n"
        f"                  (a < {spec['name']}\n"
        f"                   ==> bignum_from_memory (z,{n}) s =\n"
        f"                       (val c * a) MOD {spec['name']}))\n"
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


def render_dev_moduli(specs) -> str:
    lines = [
        "(* T11.115.3 private development-corpus full-reduction constant-multiply-mod",
        "   constants.  Generated by tools/dev_corpus_cmul_real.py. *)",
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


def emit_x86(spec: dict, out_dir: Path, assemble: bool) -> dict:
    n = spec["n"]
    symbol = spec["symbol"]
    if spec["class"] == "p384_like_multi_limb":
        ins = x86_p384_instructions(spec)
    else:
        ins = x86_p521_instructions(spec)
    if not assemble:
        raise SystemExit("x86 cmul-real generation requires --assemble for layout-derived query offsets")
    source = render_x86(symbol, spec, ins, "T11.115.3")
    s_path = out_dir / f"{symbol}.S"
    s_path.write_text(source)
    o_path = out_dir / f"{symbol}.o"
    cmd = [
        "clang", "--target=x86_64-linux-gnu", "-c",
        str(s_path.relative_to(HERE.parent)), "-o", str(o_path.relative_to(HERE.parent)),
    ]
    subprocess.run(cmd, check=True, cwd=HERE.parent)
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
        "assembler_command": " ".join(cmd),
        "disasm_instruction_count": len(decoded),
        "disasm_histogram": histogram(step["mnemonic"] for step in decoded),
    }


def selfcheck_x86(entries, out_dir: Path, workdir: Path, trials: int) -> int:
    rng = random.Random(1153)
    x86_entries = [e for e in entries if e["arch"] == "x86"]
    if not x86_entries:
        return 0
    workdir.mkdir(parents=True, exist_ok=True)
    lines = [
        "#include <stdint.h>",
        "#include <stdio.h>",
        "#include <stdlib.h>",
        "#include <string.h>",
        "typedef unsigned __int128 u128;",
    ]
    wrappers = [
        ".intel_syntax noprefix",
        ".text",
    ]
    for entry in x86_entries:
        wrap = f"wrap_{entry['symbol']}"
        lines.append(f"extern void {wrap}(uint64_t *, uint64_t, const uint64_t *);")
        wrappers += [
            f".globl {wrap}",
            f".type {wrap}, @function",
            f"{wrap}:",
            "\tpush rbx",
            "\tpush rbp",
            "\tpush r12",
            "\tpush r13",
            "\tpush r14",
            "\tpush r15",
            f"\tcall {entry['symbol']}",
            "\tpop r15",
            "\tpop r14",
            "\tpop r13",
            "\tpop r12",
            "\tpop rbp",
            "\tpop rbx",
            "\tret",
        ]
    lines += ["int main(void) {", "  int rc = 0;"]
    for entry in x86_entries:
        n = entry["n"]
        p = int(entry["modulus_decimal"])
        R = 1 << (64 * n)
        cases = [0, 1, 2, 3, p - 2, p - 1, p // 2, (p - 1) // 2, R - 1, R - 2, R // 2]
        cases = sorted({x for x in cases if 0 <= x < p})
        cases += [rng.randrange(0, p) for _ in range(trials)]
        cs = [0, 1, 2, 3, (1 << 64) - 1, (1 << 64) - 2]
        cs += [rng.randrange(0, 1 << 64) for _ in range(4)]
        exp = [[(c * a) % p for c in cs] for a in cases]
        lines.append("  {")
        lines.append(f"    uint64_t cases[{len(cases)}][{n}] = {{")
        for a in cases:
            limbs = [(a >> (64 * i)) & MASK64 for i in range(n)]
            lines.append("      {" + ",".join(f"{x}ULL" for x in limbs) + "},")
        lines.append("    };")
        lines.append(f"    uint64_t cs[{len(cs)}] = {{" + ",".join(f"{x}ULL" for x in cs) + "};")
        lines.append(f"    uint64_t expect[{len(exp)}][{len(cs)}][{n}] = {{")
        for row in exp:
            lines.append("      {")
            for val in row:
                limbs = [(val >> (64 * i)) & MASK64 for i in range(n)]
                lines.append("        {" + ",".join(f"{x}ULL" for x in limbs) + "},")
            lines.append("      },")
        lines.append("    };")
        lines.append(f"    uint64_t a[12], z[{n + 2}];")
        lines.append(f"    for (size_t ai = 0; ai < {len(cases)}; ai++) {{")
        lines.append("      for (size_t ci = 0; ci < " + str(len(cs)) + "; ci++) {")
        lines.append(f"        for (uint64_t i = 0; i < {n}; i++) a[i] = cases[ai][i];")
        lines.append(f"        for (uint64_t i = 0; i < {n + 2}; i++) z[i] = 0xDEADBEEFCAFEBABEULL;")
        lines.append(f"        wrap_{entry['symbol']}(z, cs[ci], a);")
        lines.append("        int good = 1;")
        lines.append(
            f"        for (uint64_t i = 0; i < {n}; i++) if (z[i] != expect[ai][ci][i]) good = 0;"
        )
        lines.append(f"        for (uint64_t i = 0; i < {n}; i++) if (a[i] != cases[ai][i]) good = 0;")
        lines.append(
            f"        if (z[{n}] != 0xDEADBEEFCAFEBABEULL || z[{n + 1}] != 0xDEADBEEFCAFEBABEULL) good = 0;"
        )
        lines.append(
            '        if (!good) { printf("FAIL '
            + entry["symbol"]
            + ' ai=%zu ci=%zu\\n", ai, ci); rc = 1; break; }'
        )
        lines.append("      }")
        lines.append("      if (rc) break;")
        lines.append("    }")
        lines.append(
            f'    printf("cmul-real x86 n={n} symbol={entry["symbol"]} instructions={entry["instructions_total"]} cases=%zu ok=all\\n", sizeof(cases)/sizeof(cases[0])*{len(cs)});'
        )
        lines.append("  }")
    lines += ["  return rc;", "}"]
    harness = workdir / "cmul_real_harness.c"
    harness.write_text("\n".join(lines) + "\n")
    wrapper_src = workdir / "wrappers.S"
    wrapper_src.write_text("\n".join(wrappers) + "\n")
    exe = workdir / "cmul_real_harness"
    objs = [str(out_dir / e["object"]) for e in x86_entries]
    subprocess.run(
        ["clang", "-O2", "-o", str(exe), str(harness), str(wrapper_src)] + objs,
        check=True,
    )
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
    parser.add_argument(
        "--x86-workdir",
        default=str(HERE.parent / ".bench" / "t111153" / "cmul_real_x86"),
    )
    args = parser.parse_args(argv)
    out_dir = Path(args.out)
    out_dir.mkdir(parents=True, exist_ok=True)
    specs = modulus_specs()
    manifest = {
        "task": "T11.115.3",
        "scheme": "private synthetic full-reduction constant multiply mod",
        "modulus_family": "p384-like pseudo-Mersenne and p521-like power-of-two-shift",
        "widths": [],
        "dev_moduli_file": "dev_moduli_cmul_real.ml",
    }
    moduli_src = render_dev_moduli(specs)
    moduli_path = out_dir / "dev_moduli_cmul_real.ml"
    moduli_path.write_text(moduli_src)
    manifest["dev_moduli_sha256"] = sha256_bytes(moduli_src.encode())
    manifest["dev_moduli_path"] = moduli_path.name
    entries = []
    for spec in specs:
        e = emit_x86(spec, out_dir, args.assemble)
        entries.append(e)
        manifest["widths"].append(e)
    manifest_path = out_dir / "manifest.json"
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n")
    sealed = {
        "protocol": "tekmerion-sealed",
        "version": 1,
        "source_queries": "research/dev-corpus/cmul-real/ query files",
        "source_targets": "private synthetic full-reduction cmul dev corpus (tools/dev_corpus_cmul_real.py)",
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
        rc = selfcheck_x86(entries, out_dir, Path(args.x86_workdir), args.trials)
        return 1 if rc else 0
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
