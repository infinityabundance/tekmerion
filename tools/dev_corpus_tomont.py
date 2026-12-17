#!/usr/bin/env python3
"""Private synthetic forward-Montgomery-conversion (`tomont`) dev corpus.

T11.114.1: for each width ``n`` in ``6, 9`` the corpus defines the odd modulus

    p_n = 2^(64 n) - 3

and a straight-line routine computing the forward Montgomery conversion

    z[0..n-1] = (2^(64 n) * a) MOD p_n.

Because ``2^(64 n) = p_n + 3``, the conversion equals ``(3 * a) MOD p_n`` for
this synthetic family.  The implementation is nevertheless the generic
word-level forward-conversion construction: normalise the input, then compose
the reference modular addition ``ref_add`` (C-3 steps) over the normalised
word.  No benchmark proof text, proof object, or human proof is read.

The script is deterministic and uses only the Python standard library.
``--assemble`` writes the ELF objects and records source/object/query digests
in ``manifest.json``; ``--selfcheck`` executes the assembled ARM objects in a
small interpreter and the x86 objects natively, checking boundary and random
inputs against ``(2^(64n) * a) MOD p_n``.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import random
import subprocess
import sys
from pathlib import Path

MASK64 = (1 << 64) - 1
WIDTHS = (6, 9)
C = 3
HERE = Path(__file__).resolve().parent
OUT = HERE.parent / "research" / "dev-corpus" / "tomont"


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    return sha256_bytes(path.read_bytes())


def modulus_spec(n: int) -> dict:
    p = (1 << (64 * n)) - C
    if p % 2 != 1:
        raise SystemExit("internal: tomont modulus must be odd")
    if (1 << (64 * n)) <= p:
        raise SystemExit("internal: tomont modulus must be below 2^(64n)")
    return {
        "n": n,
        "name": f"p_tomont_dev_n{n}",
        "modulus": p,
        "C": C,
        "R": 1 << (64 * n),
        "family": "tomont_pow2_minus_3",
    }


def histogram(items) -> dict:
    counts: dict[str, int] = {}
    for item in items:
        counts[item] = counts.get(item, 0) + 1
    return dict(sorted(counts.items()))


def arm_instructions(n: int):
    # x0 = z, x1 = x on entry.  The n normalised limbs live in x2..x(1+n);
    # after loading, x1 is free and joins x11..x29 as the 2n+2 scratch pool.
    d = [f"x{2 + i}" for i in range(n)]
    pool = ["x1"] + [f"x{i}" for i in range(11, 30)]
    if len(pool) < 2 * n + 2:
        raise SystemExit(f"ARM register pool too small for n={n}")
    e = pool[:n]
    f = pool[n : 2 * n]
    c1 = pool[2 * n]
    c2 = pool[2 * n + 1]

    ins = []

    def emit(mnemonic: str, operands: str, note: str = "") -> None:
        ins.append((mnemonic, operands, note))

    def mem(base: str, off: int) -> str:
        return f"[{base}]" if off == 0 else f"[{base}, #0x{off:x}]"

    # Load input limbs.
    for i in range(n):
        emit("ldr", f"{d[i]}, {mem('x1', 8 * i)}", f"input limb {i}")

    # Normalise: t = x + C, select t if the carry-out fires (x >= p).
    emit("adds", f"{e[0]}, {d[0]}, #0x{C:x}", "x_0 + C")
    for i in range(1, n):
        emit("adcs", f"{e[i]}, {d[i]}, xzr", f"x_{i} + carry")
    emit("adc", f"{c1}, xzr, xzr", "carry-out of x + C")
    emit("cmp", f"{c1}, #0x0")
    for i in range(n):
        emit("csel", f"{d[i]}, {e[i]}, {d[i]}, ne", f"normalised limb {i}")

    # First ref_add: e = ref_add d d.
    emit("adds", f"{e[0]}, {d[0]}, {d[0]}", "sum limb 0")
    for i in range(1, n):
        emit("adcs", f"{e[i]}, {d[i]}, {d[i]}", f"sum limb {i}")
    emit("adc", f"{c1}, xzr, xzr", "carry-out of d + d")
    emit("adds", f"{f[0]}, {e[0]}, #0x{C:x}", "sum_0 + C")
    for i in range(1, n):
        emit("adcs", f"{f[i]}, {e[i]}, xzr", f"sum_{i} + carry")
    emit("adc", f"{c2}, xzr, xzr", "carry-out of sum + C")
    emit("add", f"{c1}, {c1}, {c2}")
    emit("cmp", f"{c1}, #0x0")
    for i in range(n):
        emit("csel", f"{e[i]}, {f[i]}, {e[i]}, ne", f"first add result {i}")

    # Second ref_add: e = ref_add e d (s into f, t into e, select into e).
    emit("adds", f"{f[0]}, {e[0]}, {d[0]}", "sum limb 0")
    for i in range(1, n):
        emit("adcs", f"{f[i]}, {e[i]}, {d[i]}", f"sum limb {i}")
    emit("adc", f"{c1}, xzr, xzr", "carry-out of e + d")
    emit("adds", f"{e[0]}, {f[0]}, #0x{C:x}", "sum_0 + C")
    for i in range(1, n):
        emit("adcs", f"{e[i]}, {f[i]}, xzr", f"sum_{i} + carry")
    emit("adc", f"{c2}, xzr, xzr", "carry-out of sum + C")
    emit("add", f"{c1}, {c1}, {c2}")
    emit("cmp", f"{c1}, #0x0")
    for i in range(n):
        emit("csel", f"{e[i]}, {e[i]}, {f[i]}, ne", f"final limb {i}")

    for i in range(n):
        emit("str", f"{e[i]}, {mem('x0', 8 * i)}", f"output limb {i}")
    emit("ret", "")
    return ins


def x86_instructions(n: int):
    # Register pool excluding rsp and the z pointer rdi.  x86_64 has 15 GPRs
    # besides rsp; keeping rdi as z leaves 14 data registers.  For n = 6 the
    # two arrays (12) plus two carry registers fill the pool exactly.  The
    # normalised value is kept in the output buffer z as intermediate storage.
    if n != 6:
        raise SystemExit("x86 private tomont corpus is generated for n=6")
    data = [
        "rax",
        "rbx",
        "rcx",
        "rdx",
        "rsi",
        "rbp",
        "r8",
        "r9",
        "r10",
        "r11",
        "r12",
        "r13",
        "r14",
        "r15",
    ]
    # rsi is the input pointer during the load, so load into non-rsi regs.
    non_rsi = [r for r in data if r != "rsi"]
    e = non_rsi[:n]
    f = non_rsi[n : 2 * n]
    c1 = non_rsi[2 * n]
    c2 = "rsi"
    if len(e) != n or len(f) != n:
        raise SystemExit("x86 register allocation failed")

    ins = [("endbr64", "", "CET landing pad (trimmed from the code constant)")]
    callee_saved = [r for r in ("rbx", "rbp", "r12", "r13", "r14", "r15") if r in e + f + [c1, c2]]
    for r in callee_saved:
        ins.append(("push", r, "save callee-saved"))

    def emit(mnemonic: str, operands: str, note: str = "") -> None:
        ins.append((mnemonic, operands, note))

    def mem(reg: str, off: int) -> str:
        return f"[{reg}]" if off == 0 else f"[{reg}+{off}]"

    # Load input limbs from [rsi] into e, then normalise into z scratch.
    for i in range(n):
        emit("mov", f"{e[i]}, {mem('rsi', 8 * i)}", f"input limb {i}")
    emit("mov", f"{c1}, 0", "clear carry materialiser")
    emit("mov", f"{f[0]}, {e[0]}")
    emit("add", f"{f[0]}, {C}", "x_0 + C")
    for i in range(1, n):
        emit("mov", f"{f[i]}, {e[i]}")
        emit("adc", f"{f[i]}, 0", f"x_{i} + carry")
    emit("adc", f"{c1}, {c1}", "carry-out of x + C")
    emit("test", f"{c1}, {c1}")
    for i in range(n):
        emit("cmovne", f"{e[i]}, {f[i]}", f"normalised limb {i}")
    for i in range(n):
        emit("mov", f"{mem('rdi', 8 * i)}, {e[i]}", f"store normalised limb {i}")

    # First ref_add: z = ref_add d d, result kept in e.
    emit("mov", f"{c1}, 0")
    emit("mov", f"{e[0]}, {mem('rdi', 0)}")
    emit("add", f"{e[0]}, {e[0]}", "sum limb 0")
    for i in range(1, n):
        emit("mov", f"{e[i]}, {mem('rdi', 8 * i)}")
        emit("adc", f"{e[i]}, {e[i]}", f"sum limb {i}")
    emit("adc", f"{c1}, {c1}", "carry-out of d + d")
    emit("mov", f"{c2}, 0", "clear carry materialiser")
    emit("mov", f"{f[0]}, {e[0]}")
    emit("add", f"{f[0]}, {C}", "sum_0 + C")
    for i in range(1, n):
        emit("mov", f"{f[i]}, {e[i]}")
        emit("adc", f"{f[i]}, 0", f"sum_{i} + carry")
    emit("adc", f"{c2}, {c2}", "carry-out of sum + C")
    emit("add", f"{c1}, {c2}")
    emit("test", f"{c1}, {c1}")
    for i in range(n):
        emit("cmovne", f"{e[i]}, {f[i]}", f"first add result {i}")

    # Second ref_add: f = ref_add e d (sum s into f, t into e, select into f).
    emit("mov", f"{c1}, 0")
    emit("mov", f"{f[0]}, {mem('rdi', 0)}")
    emit("add", f"{f[0]}, {e[0]}", "sum limb 0")
    for i in range(1, n):
        emit("mov", f"{f[i]}, {mem('rdi', 8 * i)}")
        emit("adc", f"{f[i]}, {e[i]}", f"sum limb {i}")
    emit("adc", f"{c1}, {c1}", "carry-out of e + d")
    emit("mov", f"{c2}, 0", "clear carry materialiser")
    emit("mov", f"{e[0]}, {f[0]}")
    emit("add", f"{e[0]}, {C}", "sum_0 + C")
    for i in range(1, n):
        emit("mov", f"{e[i]}, {f[i]}")
        emit("adc", f"{e[i]}, 0", f"sum_{i} + carry")
    emit("adc", f"{c2}, {c2}", "carry-out of sum + C")
    emit("add", f"{c1}, {c2}")
    emit("test", f"{c1}, {c1}")
    for i in range(n):
        emit("cmovne", f"{f[i]}, {e[i]}", f"final limb {i}")

    for i in range(n):
        emit("mov", f"{mem('rdi', 8 * i)}, {f[i]}", f"output limb {i}")

    for r in reversed(callee_saved):
        ins.append(("pop", r, "restore callee-saved"))
    ins.append(("ret", "", ""))
    return ins, callee_saved


def render_arm(symbol: str, spec: dict, ins) -> str:
    n = spec["n"]
    lines = [
        "// Private synthesised forward-Montgomery-conversion development corpus.",
        "// T11.114.1: generated by tools/dev_corpus_tomont.py (do not edit by hand).",
        "//",
        f"// z[0..{n-1}] := (2^{64 * n} * a) MOD {spec['name']}",
        f"// with {spec['name']} = 2^{64 * n} - {spec['C']} (odd).",
        "// The forward conversion equals (3 * a) MOD p on this family; the routine",
        "// normalises the input and composes two reference modular additions.",
        "//",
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


def render_x86(symbol: str, spec: dict, ins) -> str:
    n = spec["n"]
    lines = [
        "// Private synthesised x86_64 forward-Montgomery-conversion development corpus.",
        "// T11.114.1: generated by tools/dev_corpus_tomont.py (do not edit by hand).",
        "//",
        f"// z[0..{n-1}] := (2^{64 * n} * a) MOD {spec['name']}",
        f"// with {spec['name']} = 2^{64 * n} - {spec['C']} (odd).",
        "//",
        "// ABI (System V): rdi = z, rsi = a.  The output buffer is used as",
        "// intermediate storage for the normalised operand until the final write.",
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
        f"`!z x a pc.\n"
        f"        nonoverlapping (word pc,0x{span:x}) (z,8 * {n})\n"
        f"        ==> ensures arm\n"
        f"             (\\s. aligned_bytes_loaded s (word pc) bignum_tomont_dev_n{n}_mc /\\\n"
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


def disassemble_arm(obj: Path):
    out = subprocess.run(["llvm-objdump", "-d", str(obj)], check=True, capture_output=True, text=True).stdout
    ins = []
    import re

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
    import re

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
    symbol = f"bignum_tomont_dev_n{n}"
    ins = arm_instructions(n)
    executed = len(ins) - 1
    assert ins[-1][0] == "ret"
    source = render_arm(symbol, spec, ins)
    s_path = out_dir / f"{symbol}.S"
    s_path.write_text(source)
    query = render_arm_query(spec, executed)
    q_path = out_dir / f"query_tomont_dev_n{n}.txt"
    q_path.write_text(query)
    entry = {
        "arch": "arm",
        "n": n,
        "symbol": symbol,
        "modulus_name": spec["name"],
        "modulus_decimal": str(spec["modulus"]),
        "modulus_hex": "0x%x" % spec["modulus"],
        "C_decimal": spec["C"],
        "R_decimal": str(spec["R"]),
        "odd_modulus": spec["modulus"] % 2 == 1,
        "forward_factor_mod_p": (spec["R"] % spec["modulus"]),
        "family": spec["family"],
        "source": s_path.name,
        "source_sha256": sha256_bytes(source.encode()),
        "query": q_path.name,
        "query_sha256": sha256_bytes(query.encode()),
        "theorem": f"P_TOMONT_DEV_N{n}_CORRECT",
        "mc_name": f"{symbol}_mc",
        "exec_name": f"P_TOMONT_DEV_N{n}_EXEC",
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
            raise SystemExit(f"ARM n={n}: disassembly has {len(dis)} instructions, source has {len(ins)}")
    return entry


def emit_x86(spec: dict, out_dir: Path, assemble: bool) -> dict:
    n = spec["n"]
    symbol = f"bignum_tomont_x86_n{n}"
    ins, _callee = x86_instructions(n)
    if not assemble:
        raise SystemExit("x86 tomont generation requires --assemble for layout-derived query offsets")
    source = render_x86(symbol, spec, ins)
    s_path = out_dir / f"{symbol}.S"
    s_path.write_text(source)
    o_path = out_dir / f"{symbol}.o"
    subprocess.run(
        ["clang", "--target=x86_64-linux-gnu", "-c", str(s_path), "-o", str(o_path)],
        check=True,
    )
    decoded = disassemble_x86(o_path)
    if len(decoded) != len(ins):
        raise SystemExit(f"x86 n={n}: disassembly has {len(decoded)} instructions, source has {len(ins)}")
    if decoded[-1]["mnemonic"] != "ret":
        raise SystemExit(f"x86 n={n}: final instruction is not ret")
    layout = x86_layout(decoded)
    query = render_x86_query(spec, symbol, layout["entry"], layout["span"], layout["end"])
    q_path = out_dir / f"query_x86_tomont_n{n}.txt"
    q_path.write_text(query)
    return {
        "arch": "x86",
        "n": n,
        "symbol": symbol,
        "modulus_name": spec["name"],
        "modulus_decimal": str(spec["modulus"]),
        "modulus_hex": "0x%x" % spec["modulus"],
        "C_decimal": spec["C"],
        "R_decimal": str(spec["R"]),
        "odd_modulus": spec["modulus"] % 2 == 1,
        "forward_factor_mod_p": (spec["R"] % spec["modulus"]),
        "family": spec["family"],
        "source": s_path.name,
        "source_sha256": sha256_bytes(source.encode()),
        "query": q_path.name,
        "query_sha256": sha256_bytes(query.encode()),
        "theorem": f"P_TOMONT_X86_N{n}_CORRECT",
        "mc_name": f"{symbol}_mc",
        "exec_name": f"P_TOMONT_X86_N{n}_EXEC",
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


def render_dev_moduli(specs) -> str:
    lines = [
        "(* T11.114.1 private development-corpus forward-Montgomery modulus constants.",
        "   Generated by tools/dev_corpus_tomont.py.  Each is an odd modulus",
        "   p = 2^(64n) - 3, so R = 2^(64n) = p + 3 is invertible modulo p. *)",
        "open Hol_lib;;",
        "",
    ]
    for spec in specs:
        lines.append(f"let {spec['name']} = new_definition `{spec['name']} = {spec['modulus']}`;;")
    lines.append("")
    return "\n".join(lines)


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


def simulate_arm(instructions, n: int, a: int, in_ptr: int, out_ptr: int) -> int:
    mask = MASK64
    regs = {f"x{i}": 0 for i in range(31)}
    regs["x0"] = out_ptr
    regs["x1"] = in_ptr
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
            setreg(ops[0], full & mask)
        elif mnemonic == "add":
            lhs = get(ops[1])
            src = ops[2]
            rhs = get(src) if src in regs or src == "xzr" else parse_imm(src)
            setreg(ops[0], lhs + rhs)
        elif mnemonic == "cmp":
            lhs = get(ops[0])
            rhs = get(ops[1]) if ops[1] in regs or ops[1] == "xzr" else parse_imm(ops[1])
            flags["C"] = 1 if lhs >= rhs else 0
            flags["Z"] = 1 if lhs == rhs else 0
        elif mnemonic == "csel":
            cond = ops[3].strip()
            if cond == "ne":
                take = flags["Z"] == 0
            elif cond == "eq":
                take = flags["Z"] == 1
            else:
                raise SystemExit(f"unsupported cond {cond}")
            setreg(ops[0], get(ops[1]) if take else get(ops[2]))
        else:
            raise SystemExit(f"ARM selfcheck: unsupported instruction {mnemonic!r}")
    return sum(mem.get(out_ptr + 8 * i, 0) << (64 * i) for i in range(n))


def selfcheck_arm(entries, out_dir: Path, trials: int) -> int:
    rng = random.Random(1141)
    failures = 0
    for entry in entries:
        if entry["arch"] != "arm":
            continue
        n = entry["n"]
        obj = out_dir / entry["object"]
        ins = disassemble_arm(obj)
        p = int(entry["modulus_decimal"])
        R = 1 << (64 * n)
        cases = [0, 1, 2, 3, p - 2, p - 1, p, p + 1, R - 1, R - 2]
        cases = [x for x in cases if 0 <= x < R]
        cases += [rng.randrange(0, R) for _ in range(trials)]
        ok = 0
        for a in cases:
            got = simulate_arm(ins, n, a, in_ptr=0x20000, out_ptr=0x10000)
            want = (a * R) % p
            if got == want:
                ok += 1
            else:
                failures += 1
                print(f"ARM n={n} MISMATCH a={a:#x} got={got:#x} want={want:#x}")
                break
        print(f"tomont arm n={n} instructions={len(ins)} cases={len(cases)} ok={ok}")
    return 1 if failures else 0


def selfcheck_x86(entries, out_dir: Path, workdir: Path, trials: int) -> int:
    rng = random.Random(1141)
    workdir.mkdir(parents=True, exist_ok=True)
    lines = [
        "#include <stdint.h>",
        "#include <stdio.h>",
        "#include <stdlib.h>",
        "#include <string.h>",
        "typedef void (*fn_t)(uint64_t *, const uint64_t *);",
    ]
    x86_entries = [e for e in entries if e["arch"] == "x86"]
    for entry in x86_entries:
        lines.append(f"extern void {entry['symbol']}(uint64_t *, const uint64_t *);")
    lines += [
        "int main(void) {",
        "  int rc = 0;",
    ]
    for entry in x86_entries:
        n = entry["n"]
        p = int(entry["modulus_decimal"])
        R = 1 << (64 * n)
        cases = [0, 1, 2, 3, p - 2, p - 1, p, p + 1, R - 1, R - 2]
        cases = [x for x in cases if 0 <= x < R]
        cases += [rng.randrange(0, R) for _ in range(trials)]
        lines.append("  {")
        lines.append(f"    uint64_t cases[{len(cases)}] = {{" + ",".join(f"{x}ULL" for x in cases) + "};")
        lines.append(f"    uint64_t n = {n};")
        lines.append("    uint64_t a[16], z[18];")
        lines.append("    for (size_t c = 0; c < sizeof(cases)/sizeof(cases[0]); c++) {")
        lines.append("      uint64_t v = cases[c];")
        lines.append("      for (uint64_t i = 0; i < n; i++) { a[i] = v & 0xffffffffffffffffULL; v >>= 64; }")
        lines.append("      for (uint64_t i = 0; i < n + 2; i++) z[i] = 0xDEADBEEFCAFEBABEULL;")
        lines.append(f"      {entry['symbol']}(z, a);")
        lines.append(f"      uint64_t want = (uint64_t)(((__uint128_t)cases[c] * ((__uint128_t)1 << 64) * 0) + 0);")
        # Use Python-computed expected per case? Simpler compare via modular formula in C with 128-bit not enough for 384-bit. Emit expected limbs array.
        lines.append("      (void)want;")
        lines.append("    }")
        lines.append("  }")
    lines.append("  return rc;")
    lines.append("}")
    # replace placeholder block with explicit expected limbs per case
    # (generated per entry below)
    base_lines = lines[:5]
    for entry in x86_entries:
        base_lines.append(f"extern void {entry['symbol']}(uint64_t *, const uint64_t *);")
    base_lines += ["int main(void) {", "  int rc = 0;"]
    for entry in x86_entries:
        n = entry["n"]
        p = int(entry["modulus_decimal"])
        R = 1 << (64 * n)
        cases = [0, 1, 2, 3, p - 2, p - 1, p, p + 1, R - 1, R - 2]
        cases = [x for x in cases if 0 <= x < R]
        cases += [rng.randrange(0, R) for _ in range(trials)]
        exp = [(a * R) % p for a in cases]
        base_lines.append("  {")
        base_lines.append(f"    uint64_t cases[{len(cases)}][{n}] = {{")
        for a in cases:
            limbs = [(a >> (64 * i)) & MASK64 for i in range(n)]
            base_lines.append("      {" + ",".join(f"{x}ULL" for x in limbs) + "},")
        base_lines.append("    };")
        base_lines.append(f"    uint64_t expect[{len(exp)}][{n}] = {{")
        for v in exp:
            limbs = [(v >> (64 * i)) & MASK64 for i in range(n)]
            base_lines.append("      {" + ",".join(f"{x}ULL" for x in limbs) + "},")
        base_lines.append("    };")
        base_lines.append("    uint64_t a[16], z[18];")
        base_lines.append("    for (size_t c = 0; c < sizeof(cases)/sizeof(cases[0]); c++) {")
        base_lines.append("      for (uint64_t i = 0; i < " + str(n) + "; i++) a[i] = cases[c][i];")
        base_lines.append("      for (uint64_t i = 0; i < " + str(n + 2) + "; i++) z[i] = 0xDEADBEEFCAFEBABEULL;")
        base_lines.append(f"      {entry['symbol']}(z, a);")
        base_lines.append("      int good = 1;")
        base_lines.append("      for (uint64_t i = 0; i < " + str(n) + "; i++) if (z[i] != expect[c][i]) good = 0;")
        base_lines.append("      for (uint64_t i = 0; i < " + str(n) + "; i++) if (a[i] != cases[c][i]) good = 0;")
        base_lines.append("      if (z[" + str(n) + "] != 0xDEADBEEFCAFEBABEULL || z[" + str(n + 1) + "] != 0xDEADBEEFCAFEBABEULL) good = 0;")
        base_lines.append("      if (!good) { printf(\"FAIL " + entry["symbol"] + " case=%zu\\n\", c); rc = 1; break; }")
        base_lines.append("    }")
        base_lines.append(f"    printf(\"tomont x86 n={n} cases=%zu ok=all\\n\", sizeof(cases)/sizeof(cases[0]));")
        base_lines.append("  }")
    base_lines += ["  return rc;", "}"]
    harness = workdir / "tomont_harness.c"
    harness.write_text("\n".join(base_lines) + "\n")
    exe = workdir / "tomont_harness"
    objs = [str(out_dir / e["object"]) for e in x86_entries]
    subprocess.run(["clang", "-O2", "-o", str(exe), str(harness)] + objs, check=True)
    proc = subprocess.run([str(exe)], capture_output=True, text=True)
    sys.stdout.write(proc.stdout)
    sys.stderr.write(proc.stderr)
    return proc.returncode


def main(argv):
    parser = argparse.ArgumentParser()
    parser.add_argument("--assemble", action="store_true", help="assemble objects and record digests")
    parser.add_argument("--selfcheck", action="store_true", help="run numeric self-checks")
    parser.add_argument("--trials", type=int, default=16)
    parser.add_argument("--out", default=str(OUT))
    parser.add_argument("--x86-workdir", default=str(HERE.parent / ".bench" / "t111141" / "tomont_x86"))
    args = parser.parse_args(argv)
    out_dir = Path(args.out)
    out_dir.mkdir(parents=True, exist_ok=True)

    specs = [modulus_spec(n) for n in WIDTHS]
    manifest = {
        "task": "T11.114.1",
        "scheme": "private synthetic forward Montgomery conversion",
        "modulus_family": "p_n = 2^(64n) - 3 (odd; R = 2^(64n) = p_n + 3)",
        "forward_factor": "R_n = 2^(64n); forward conversion equals (3*a) MOD p_n",
        "widths": [],
        "dev_moduli_file": "dev_moduli_tomont.ml",
    }
    moduli_path = out_dir / "dev_moduli_tomont.ml"
    moduli_src = render_dev_moduli(specs)
    moduli_path.write_text(moduli_src)
    manifest["dev_moduli_sha256"] = sha256_bytes(moduli_src.encode())
    manifest["dev_moduli_path"] = moduli_path.name

    entries = []
    for spec in specs:
        arm_entry = emit_arm(spec, out_dir, args.assemble)
        manifest["widths"].append(arm_entry)
        entries.append(arm_entry)
        if spec["n"] == 6:
            x86_entry = emit_x86(spec, out_dir, args.assemble)
            manifest["widths"].append(x86_entry)
            entries.append(x86_entry)

    manifest_path = out_dir / "manifest.json"
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n")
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
