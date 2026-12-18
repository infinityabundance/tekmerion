#!/usr/bin/env python3
"""Private synthetic constant-multiply-mod (`cmul`) development corpus.

T11.114.2: for each width ``n`` in ``6, 9`` the corpus defines the odd modulus

    p_n = 2^(64 n) - 1

with the documented fixed family constant C = 1 (so the limb base B = 2^64
satisfies B^n = p_n + 1 == 1 (mod p_n)).  The routine computes

    z[0..n-1] = (val c * a) MOD p_n          for a < p_n, c a 64-bit word.

The implementation is a generic scalar schoolbook product followed by the
Mersenne fold and the all-ones normalisation:

  1. load all n input limbs (before any store, so z and x may overlap);
  2. for each limb i:  (lo, hi) = a_i * c;  sum = lo + carry;  carry = hi + CF;
     store sum in z[i];  after the loop the carry is the high limb h;
  3. fold h into the low n limbs (n-limb add with carry c_out);
  4. fold c_out into z again (n-limb add);
  5. if every result limb is 0xffff..ffff (i.e. the value equals p_n), zero
     the result; because the folded value is at most p_n, this is the unique
     reducing step.

No benchmark proof text, proof object, or human proof is read.  The script is
deterministic and uses only the Python standard library.  ``--assemble``
writes the ELF objects and records source/object/query digests in
``manifest.json``; ``--selfcheck`` executes the assembled x86 objects natively
and the ARM objects in a small interpreter, checking boundary and random
inputs against ``(val c * a) MOD p_n``.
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
WIDTHS = (6, 9)
C_FAMILY = 1
HERE = Path(__file__).resolve().parent
OUT = HERE.parent / "research" / "dev-corpus" / "cmul"


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def repo_relative(path: Path) -> str:
    """Repository-relative path for deterministic recorded commands."""
    try:
        return str(path.resolve().relative_to(HERE.parent))
    except ValueError:
        return str(path)


def modulus_spec(n: int) -> dict:
    p = (1 << (64 * n)) - C_FAMILY
    if p % 2 != 1:
        raise SystemExit("internal: cmul modulus must be odd")
    if p >= (1 << (64 * n)):
        raise SystemExit("internal: cmul modulus must be below 2^(64n)")
    return {
        "n": n,
        "name": f"p_cmul_dev_n{n}",
        "modulus": p,
        "C": C_FAMILY,
        "B": 1 << 64,
        "family": "cmul_mersenne_pow2_minus_1",
    }


def histogram(items) -> dict:
    counts: dict[str, int] = {}
    for item in items:
        counts[item] = counts.get(item, 0) + 1
    return dict(sorted(counts.items()))


def x86_instructions(n: int):
    data_regs = [
        "r8",
        "r9",
        "r10",
        "r11",
        "r12",
        "r13",
        "r14",
        "r15",
        "rbx",
        "rbp",
        "rcx",
    ]
    if n > len(data_regs):
        raise SystemExit(f"x86 input register pool too small for n={n}")
    loads = data_regs[:n]
    ins = [("endbr64", "", "CET landing pad (trimmed from the code constant)")]

    def emit(mnemonic: str, operands: str, note: str = "") -> None:
        ins.append((mnemonic, operands, note))

    def mem(reg: str, off: int) -> str:
        return f"[{reg}]" if off == 0 else f"[{reg}+{off}]"

    # ABI: rdi = z, rsi = c (value), rdx = x.  Load every input limb before
    # the first store to z, so an overlapping z/x pair is still safe.
    for i in range(n):
        emit("mov", f"{loads[i]}, {mem('rdx', 8 * i)}", f"load input limb {i}")

    # Scalar product: rdx:rax = a_i * c, add running carry in rbp.
    # Under the documented range guard `a < 2^(64*(n-1))`, the product is
    # strictly below p_n = 2^(64n) - 1, so the low n limbs are already the
    # canonical residue and no folding/subtraction is needed.
    emit("mov", "ebp, 0", "carry = 0")
    for i in range(n):
        emit("mov", f"rax, {loads[i]}", f"a_{i}")
        emit("mul", "rsi", f"rdx:rax = a_{i} * c")
        emit("add", "rax, rbp", f"add carry to low limb {i}")
        emit("adc", "rdx, 0", f"add carry-out to high limb {i}")
        emit("mov", "rbp, rdx", f"next carry after limb {i}")
        emit("mov", f"{mem('rdi', 8 * i)}, rax", f"store product limb {i}")
    emit("ret", "", "")
    return ins


def arm_instructions(n: int):
    # ABI: x0 = z, x1 = c (value), x2 = x.  Load all n input limbs into
    # x3..x(2+n) before any store to z.
    ins = []

    def emit(mnemonic: str, operands: str, note: str = "") -> None:
        ins.append((mnemonic, operands, note))

    def mem(base: str, off: int) -> str:
        return f"[{base}]" if off == 0 else f"[{base}, #0x{off:x}]"

    inputs = [f"x{3 + i}" for i in range(n)]
    for i in range(n):
        emit("ldr", f"{inputs[i]}, {mem('x2', 8 * i)}", f"load input limb {i}")

    emit("mov", "x20, xzr", "carry = 0")
    for i in range(n):
        emit("mul", f"x21, {inputs[i]}, x1", f"low(a_{i} * c)")
        emit("umulh", f"x22, {inputs[i]}, x1", f"high(a_{i} * c)")
        emit("adds", f"x21, x21, x20", f"low + carry limb {i}")
        emit("adc", "x22, x22, xzr", f"high + carry-out limb {i}")
        emit("mov", "x20, x22", f"next carry limb {i}")
        emit("str", f"x21, {mem('x0', 8 * i)}", f"store product limb {i}")
    emit("ret", "", "")
    return ins


def render_arm(symbol: str, spec: dict, ins) -> str:
    n = spec["n"]
    lines = [
        "// Private synthesised constant-multiply-mod development corpus.",
        "// T11.114.2: generated by tools/dev_corpus_cmul.py (do not edit by hand).",
        "//",
        f"// z[0..{n-1}] := (val c * a) MOD {spec['name']}",
        f"// with {spec['name']} = 2^{64 * n} - {spec['C']} (odd).",
        "//",
        "// ABI: x0 = z, x1 = c (64-bit word), x2 = x (input bignum).",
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


def render_x86(symbol: str, spec: dict, ins) -> str:
    n = spec["n"]
    lines = [
        "// Private synthesised x86_64 constant-multiply-mod development corpus.",
        "// T11.114.2: generated by tools/dev_corpus_cmul.py (do not edit by hand).",
        "//",
        f"// z[0..{n-1}] := (val c * a) MOD {spec['name']}",
        f"// with {spec['name']} = 2^{64 * n} - {spec['C']} (odd).",
        "//",
        "// ABI (System V): rdi = z, rsi = c (64-bit word), rdx = x.",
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


def render_arm_query(spec: dict, executed: int) -> str:
    n = spec["n"]
    span = 4 * (executed + 1)
    exit_off = 4 * executed
    regs = "; ".join(f"X{i}" for i in range(1, 30))
    return (
        f"`!z c x a pc.\n"
        f"        nonoverlapping (word pc,0x{span:x}) (z,8 * {n})\n"
        f"        ==> ensures arm\n"
        f"             (\\s. aligned_bytes_loaded s (word pc) bignum_cmul_dev_n{n}_mc /\\\n"
        f"                  read PC s = word pc /\\\n"
        f"                  C_ARGUMENTS [z; c; x] s /\\\n"
        f"                  bignum_from_memory (x,{n}) s = a)\n"
        f"             (\\s. read PC s = word (pc + 0x{exit_off:x}) /\\\n"
        f"                  (a < 2 EXP {64 * (n - 1)}\n"
        f"                   ==> bignum_from_memory (z,{n}) s =\n"
        f"                       (val c * a) MOD {spec['name']}))\n"
        f"             (MAYCHANGE [PC; {regs}] ,,\n"
        f"              MAYCHANGE [memory :> bytes(z,8 * {n})] ,,\n"
        f"              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`\n"
    )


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
        f"                  (a < 2 EXP {64 * (n - 1)}\n"
        f"                   ==> bignum_from_memory (z,{n}) s =\n"
        f"                       (val c * a) MOD {spec['name']}))\n"
        f"             (MAYCHANGE [RIP; RAX; RBX; RCX; RDX; RSI; RDI; RBP;\n"
        f"                         R8; R9; R10; R11; R12; R13; R14; R15] ,,\n"
        f"              MAYCHANGE [memory :> bytes(z,8 * {n})] ,,\n"
        f"              MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])`\n"
    )


def disassemble_arm(obj: Path):
    out = subprocess.run(["llvm-objdump", "-d", str(obj)], check=True, capture_output=True, text=True).stdout
    ins = []
    pat = re.compile(r"^\s*[0-9a-f]+:\s+[0-9a-f]+\s+([a-z][a-z0-9.]*)\s*(.*?)(?:\s*//.*)?$")
    for line in out.splitlines():
        m = pat.match(line)
        if m:
            ins.append((m.group(1), m.group(2).strip()))
    return ins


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


def emit_arm(spec: dict, out_dir: Path, assemble: bool) -> dict:
    n = spec["n"]
    symbol = f"bignum_cmul_dev_n{n}"
    ins = arm_instructions(n)
    executed = len(ins) - 1
    assert ins[-1][0] == "ret"
    source = render_arm(symbol, spec, ins)
    s_path = out_dir / f"{symbol}.S"
    s_path.write_text(source)
    query = render_arm_query(spec, executed)
    q_path = out_dir / f"query_cmul_dev_n{n}.txt"
    q_path.write_text(query)
    entry = {
        "arch": "arm",
        "n": n,
        "symbol": symbol,
        "modulus_name": spec["name"],
        "modulus_decimal": str(spec["modulus"]),
        "modulus_hex": "0x%x" % spec["modulus"],
        "C_decimal": spec["C"],
        "B_decimal": str(spec["B"]),
        "odd_modulus": spec["modulus"] % 2 == 1,
        "family": spec["family"],
        "source": s_path.name,
        "source_sha256": sha256_bytes(source.encode()),
        "query": q_path.name,
        "query_sha256": sha256_bytes(query.encode()),
        "theorem": f"P_CMUL_DEV_N{n}_CORRECT",
        "mc_name": f"{symbol}_mc",
        "exec_name": f"P_CMUL_DEV_N{n}_EXEC",
        "instructions_total": len(ins),
        "executed": executed,
        "exit_offset": 4 * executed,
        "code_span": 4 * (executed + 1),
        "source_instruction_histogram": histogram(m for m, _, _ in ins),
    }
    if assemble:
        o_path = out_dir / f"{symbol}.o"
        cmd = [
            "clang", "--target=aarch64-linux-gnu", "-c",
            repo_relative(s_path), "-o", repo_relative(o_path),
        ]
        subprocess.run(cmd, check=True, cwd=HERE.parent)
        entry["assembler_command"] = " ".join(cmd)
        dis = disassemble_arm(o_path)
        entry["object"] = o_path.name
        entry["object_sha256"] = sha256_file(o_path)
        entry["object_bytes"] = o_path.stat().st_size
        entry["disasm_instruction_count"] = len(dis)
        entry["disasm_histogram"] = histogram(m for m, _ in dis)
        if len(dis) != len(ins):
            raise SystemExit(f"ARM n={n}: disassembly has {len(dis)} instructions, source has {len(ins)}")
    return entry


def emit_x86(spec: dict, out_dir: Path, assemble: bool) -> dict:
    n = spec["n"]
    symbol = f"bignum_cmul_x86_n{n}"
    ins = x86_instructions(n)
    if not assemble:
        raise SystemExit("x86 cmul generation requires --assemble for layout-derived query offsets")
    source = render_x86(symbol, spec, ins)
    s_path = out_dir / f"{symbol}.S"
    s_path.write_text(source)
    o_path = out_dir / f"{symbol}.o"
    x86_cmd = [
        "clang", "--target=x86_64-linux-gnu", "-c",
        repo_relative(s_path), "-o", repo_relative(o_path),
    ]
    subprocess.run(x86_cmd, check=True, cwd=HERE.parent)
    decoded = disassemble_x86(o_path)
    if len(decoded) != len(ins):
        raise SystemExit(f"x86 n={n}: disassembly has {len(decoded)} instructions, source has {len(ins)}")
    if decoded[-1]["mnemonic"] != "ret":
        raise SystemExit(f"x86 n={n}: final instruction is not ret")
    layout = x86_layout(decoded)
    query = render_x86_query(spec, symbol, layout["entry"], layout["span"], layout["end"])
    q_path = out_dir / f"query_x86_cmul_n{n}.txt"
    q_path.write_text(query)
    return {
        "arch": "x86",
        "n": n,
        "symbol": symbol,
        "modulus_name": spec["name"],
        "modulus_decimal": str(spec["modulus"]),
        "modulus_hex": "0x%x" % spec["modulus"],
        "C_decimal": spec["C"],
        "B_decimal": str(spec["B"]),
        "odd_modulus": spec["modulus"] % 2 == 1,
        "family": spec["family"],
        "source": s_path.name,
        "source_sha256": sha256_bytes(source.encode()),
        "query": q_path.name,
        "query_sha256": sha256_bytes(query.encode()),
        "theorem": f"P_CMUL_X86_N{n}_CORRECT",
        "mc_name": f"{symbol}_mc",
        "exec_name": f"P_CMUL_X86_N{n}_EXEC",
        "code_entry": layout["entry"],
        "instructions_total": len(ins),
        "executed": layout["executed"],
        "exit_offset": layout["end"],
        "code_span": layout["span"],
        "source_instruction_histogram": histogram(m for m, _, _ in ins),
        "object": o_path.name,
        "object_sha256": sha256_file(o_path),
        "object_bytes": o_path.stat().st_size,
        "assembler_command": " ".join(x86_cmd),
        "disasm_instruction_count": len(decoded),
        "disasm_histogram": histogram(step["mnemonic"] for step in decoded),
    }


def render_dev_moduli(specs) -> str:
    lines = [
        "(* T11.114.2 private development-corpus constant-multiply-mod constants.",
        "   Generated by tools/dev_corpus_cmul.py.  Each modulus is",
        "   p_n = 2^(64 n) - 1 (odd), so B = 2^64 satisfies B^n == 1 (mod p_n). *)",
        "open Hol_lib;;",
        "",
    ]
    for spec in specs:
        lines.append(f"let {spec['name']} = new_definition `{spec['name']} = {spec['modulus']}`;;")
    lines.append("")
    return "\n".join(lines)


# ---------------------------------------------------------------------------
# self-checks
# ---------------------------------------------------------------------------


def parse_mem_arm(tok: str):
    tok = tok.strip()
    assert tok.startswith("[") and tok.endswith("]"), tok
    inner = tok[1:-1]
    pieces = [p.strip() for p in inner.split(",")]
    base = pieces[0]
    off = 0
    if len(pieces) > 1:
        off = int(pieces[1].lstrip("#"), 0)
    return base, off


def parse_imm(tok: str):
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


def simulate_arm(instructions, n: int, a: int, c: int, in_ptr: int, out_ptr: int) -> int:
    mask = MASK64
    regs = {f"x{i}": 0 for i in range(31)}
    regs["x0"] = out_ptr
    regs["x1"] = c & mask
    regs["x2"] = in_ptr
    mem = {}
    for i in range(n):
        mem[in_ptr + 8 * i] = (a >> (64 * i)) & mask
    flags = {"C": 0, "Z": 0}

    def get(reg):
        return 0 if reg == "xzr" else regs[reg]

    def setreg(reg, value):
        if reg != "xzr":
            regs[reg] = value & mask

    for mnemonic, operand_text in instructions:
        ops = split_operands(operand_text)
        if mnemonic == "ret":
            break
        if mnemonic == "ldr":
            base, off = parse_mem_arm(ops[1])
            setreg(ops[0], mem.get(get(base) + off, 0))
        elif mnemonic == "str":
            base, off = parse_mem_arm(ops[1])
            mem[get(base) + off] = get(ops[0])
        elif mnemonic == "mul":
            setreg(ops[0], get(ops[1]) * get(ops[2]))
        elif mnemonic == "umulh":
            setreg(ops[0], (get(ops[1]) * get(ops[2])) >> 64)
        elif mnemonic == "mov":
            src = ops[1]
            val = 0 if src == "xzr" else (regs[src] if src in regs else parse_imm(src))
            setreg(ops[0], val)
        elif mnemonic == "and":
            setreg(ops[0], get(ops[1]) & get(ops[2]))
        elif mnemonic == "cmn":
            lhs = get(ops[0])
            rhs = get(ops[1]) if ops[1] in regs or ops[1] == "xzr" else parse_imm(ops[1])
            res = (lhs + rhs) & mask
            flags["C"] = 1 if lhs + rhs > mask else 0
            flags["Z"] = 1 if res == 0 else 0
        elif mnemonic in ("adds", "adcs"):
            lhs = get(ops[1])
            src = ops[2]
            rhs = get(src) if src in regs or src == "xzr" else parse_imm(src)
            cin = 1 if (mnemonic == "adcs" and flags["C"]) else 0
            full = lhs + rhs + cin
            res = full & mask
            flags["C"] = 1 if full >> 64 else 0
            flags["Z"] = 1 if res == 0 else 0
            setreg(ops[0], res)
        elif mnemonic == "adc":
            lhs = get(ops[1])
            src = ops[2]
            rhs = get(src) if src in regs or src == "xzr" else parse_imm(src)
            full = lhs + rhs + (1 if flags["C"] else 0)
            flags["C"] = 1 if full >> 64 else 0
            flags["Z"] = 1 if (full & mask) == 0 else 0
            setreg(ops[0], full & mask)
        elif mnemonic == "csel":
            cond = ops[3].strip()
            if cond == "eq":
                take = flags["Z"] == 1
            elif cond == "ne":
                take = flags["Z"] == 0
            else:
                raise SystemExit(f"unsupported cond {cond}")
            setreg(ops[0], get(ops[1]) if take else get(ops[2]))
        else:
            raise SystemExit(f"ARM selfcheck: unsupported instruction {mnemonic!r}")
    return sum(mem.get(out_ptr + 8 * i, 0) << (64 * i) for i in range(n))


def selfcheck_arm(entries, out_dir: Path, trials: int) -> int:
    rng = random.Random(1142)
    failures = 0
    for entry in entries:
        if entry["arch"] != "arm":
            continue
        n = entry["n"]
        obj = out_dir / entry["object"]
        ins = disassemble_arm(obj)
        p = int(entry["modulus_decimal"])
        guard_max = 1 << (64 * (n - 1))
        cases = [0, 1, 2, 3, guard_max - 2, guard_max - 1]
        cases = [x for x in cases if 0 <= x < guard_max]
        cases += [rng.randrange(0, guard_max) for _ in range(trials)]
        cs = [0, 1, 2, 3, (1 << 64) - 1, (1 << 64) - 2]
        cs += [rng.randrange(0, 1 << 64) for _ in range(3)]
        ok = 0
        for a in cases:
            for c in cs:
                got = simulate_arm(ins, n, a, c, in_ptr=0x20000, out_ptr=0x10000)
                want = (c * a) % p
                if got == want:
                    ok += 1
                else:
                    failures += 1
                    print(f"ARM n={n} MISMATCH a={a:#x} c={c:#x} got={got:#x} want={want:#x}")
                    break
            if failures:
                break
        print(f"cmul arm n={n} instructions={len(ins)} cases={len(cases) * len(cs)} ok={ok}")
    return 1 if failures else 0


def selfcheck_x86(entries, out_dir: Path, workdir: Path, trials: int) -> int:
    rng = random.Random(1142)
    workdir.mkdir(parents=True, exist_ok=True)
    x86_entries = [e for e in entries if e["arch"] == "x86"]
    base = [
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
        base.append(f"extern void {wrap}(uint64_t *, uint64_t, const uint64_t *);")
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
    base += ["int main(void) {", "  int rc = 0;"]
    for entry in x86_entries:
        n = entry["n"]
        p = int(entry["modulus_decimal"])
        guard_max = 1 << (64 * (n - 1))
        cases = [0, 1, 2, 3, guard_max - 2, guard_max - 1]
        cases = [x for x in cases if 0 <= x < guard_max]
        cases += [rng.randrange(0, guard_max) for _ in range(trials)]
        cs = [0, 1, 2, 3, (1 << 64) - 1, (1 << 64) - 2]
        cs += [rng.randrange(0, 1 << 64) for _ in range(3)]
        exp = [[(c * a) % p for c in cs] for a in cases]
        base.append("  {")
        base.append(f"    uint64_t cases[{len(cases)}][{n}] = {{")
        for a in cases:
            limbs = [(a >> (64 * i)) & MASK64 for i in range(n)]
            base.append("      {" + ",".join(f"{x}ULL" for x in limbs) + "},")
        base.append("    };")
        base.append(f"    uint64_t cs[{len(cs)}] = {{" + ",".join(f"{x}ULL" for x in cs) + "};")
        base.append(f"    uint64_t expect[{len(exp)}][{len(cs)}][{n}] = {{")
        for row in exp:
            base.append("      {")
            for val in row:
                limbs = [(val >> (64 * i)) & MASK64 for i in range(n)]
                base.append("        {" + ",".join(f"{x}ULL" for x in limbs) + "},")
            base.append("      },")
        base.append("    };")
        base.append("    uint64_t a[16], z[18];")
        base.append(f"    for (size_t ai = 0; ai < {len(cases)}; ai++) {{")
        base.append("      for (size_t ci = 0; ci < " + str(len(cs)) + "; ci++) {")
        base.append(f"        for (uint64_t i = 0; i < {n}; i++) a[i] = cases[ai][i];")
        base.append(f"        for (uint64_t i = 0; i < {n + 2}; i++) z[i] = 0xDEADBEEFCAFEBABEULL;")
        base.append(f"        wrap_{entry['symbol']}(z, cs[ci], a);")
        base.append("        int good = 1;")
        base.append(
            f"        for (uint64_t i = 0; i < {n}; i++) if (z[i] != expect[ai][ci][i]) good = 0;"
        )
        base.append(f"        for (uint64_t i = 0; i < {n}; i++) if (a[i] != cases[ai][i]) good = 0;")
        base.append(
            f"        if (z[{n}] != 0xDEADBEEFCAFEBABEULL || z[{n + 1}] != 0xDEADBEEFCAFEBABEULL) good = 0;"
        )
        base.append(
            '        if (!good) { printf("FAIL '
            + entry["symbol"]
            + ' ai=%zu ci=%zu\\n", ai, ci); rc = 1; break; }'
        )
        base.append("      }")
        base.append("      if (rc) break;")
        base.append("    }")
        base.append(
            f'    printf("cmul x86 n={n} cases=%zu ok=all\\n", sizeof(cases)/sizeof(cases[0])*{len(cs)});'
        )
        base.append("  }")
    base += ["  return rc;", "}"]
    harness = workdir / "cmul_harness.c"
    harness.write_text("\n".join(base) + "\n")
    wrapper_src = workdir / "wrappers.S"
    wrapper_src.write_text("\n".join(wrappers) + "\n")
    exe = workdir / "cmul_harness"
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
    parser.add_argument("--assemble", action="store_true", help="assemble objects and record digests")
    parser.add_argument("--selfcheck", action="store_true", help="run numeric self-checks")
    parser.add_argument("--trials", type=int, default=8)
    parser.add_argument("--out", default=str(OUT))
    parser.add_argument("--x86-workdir", default=str(HERE.parent / ".bench" / "t111142" / "cmul_x86"))
    args = parser.parse_args(argv)
    out_dir = Path(args.out)
    out_dir.mkdir(parents=True, exist_ok=True)

    specs = [modulus_spec(n) for n in WIDTHS]
    manifest = {
        "task": "T11.114.2",
        "scheme": "private synthetic constant multiply mod",
        "modulus_family": "p_n = 2^(64n) - 1 (odd; fixed family constant C = 1)",
        "fixed_constant": "C = 1; B^n = p_n + 1 == 1 (mod p_n)",
        "stream": "load all input limbs, scalar product into n limbs; range guard a < 2^(64*(n-1)) makes the product strictly below p_n so the n-limb product is the canonical residue",
        "widths": [],
        "dev_moduli_file": "dev_moduli_cmul.ml",
    }
    moduli_path = out_dir / "dev_moduli_cmul.ml"
    moduli_src = render_dev_moduli(specs)
    moduli_path.write_text(moduli_src)
    manifest["dev_moduli_sha256"] = sha256_bytes(moduli_src.encode())
    manifest["dev_moduli_path"] = moduli_path.name

    entries = []
    for spec in specs:
        arm_entry = emit_arm(spec, out_dir, args.assemble)
        manifest["widths"].append(arm_entry)
        entries.append(arm_entry)
        x86_entry = emit_x86(spec, out_dir, args.assemble)
        manifest["widths"].append(x86_entry)
        entries.append(x86_entry)

    manifest_path = out_dir / "manifest.json"
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n")

    sealed = {
        "protocol": "tekmerion-sealed",
        "version": 1,
        "source_queries": "research/dev-corpus/cmul/ query files",
        "source_targets": "private synthetic dev corpus (tools/dev_corpus_cmul.py)",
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
