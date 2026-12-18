#!/usr/bin/env python3
"""Concrete instruction-set counterexample search (T11.116.9, development tool).

This tool executes a small supported subset of the AArch64 (ARM64) integer
instruction set on concrete inputs and compares the routine's observable
output against a supplied specification.  It is meant to reject a false
routine or a false claimed specification *before* a proof session is spent,
not to prove a routine correct.

Supported model
---------------
Architecture ``arm`` only.  Registers ``x0..x30`` and ``xzr`` (64-bit, little
endian); byte-addressed memory; condition flags ``N,Z,C,V``.  Supported
mnemonics: ``nop``, ``ret``, ``mov``, ``movz``, ``movk``, ``add``, ``adds``,
``adc``, ``adcs``, ``sub``, ``subs``, ``sbc``, ``sbcs``, ``mul``, ``umulh``,
``and``, ``orr``, ``eor``, ``neg``, ``cmp``, ``cmn``, ``csel``, ``ldr``,
``str``, ``ldp``, ``stp``.  The model is straight-line: branches, shifts
(other than ``movz``/``movk`` immediates), sub-word registers, floating point
and every other mnemonic are refused fail-closed with a typed refusal.  It is
a development oracle for generated bignum routines, not a full ISA emulator.

What a result means
-------------------
* ``status=counterexample``: a concrete input where the routine's output
  differs from the specification.  The input is minimised by a bounded greedy
  pass (word zeroing/small values, MSB-first bit clearing, alias-mode
  simplification); ``minimized`` is explicitly *greedy*, not a global minimum.
* ``status=no_counterexample_found``: the finite scheduled boundary, carry,
  random and alias cases all agreed.  This is **never** a correctness proof:
  ``proves_correct`` is always false and ``bounded``/``coverage_limited`` are
  always true.  The exact seed, budgets, counts and alias modes are reported.
* malformed or unsupported input is refused with a typed reason; a refusal is
  never reported as "no counterexample found".

No human proof file, .bench proof tree or HOL artifact is read.  Standard
library only.

Usage
-----
    python3 tools/concrete_counterexample.py demo
    python3 tools/concrete_counterexample.py search --width 2 \
        --variant missing_carry --reference true --random-cases 32
    python3 tools/concrete_counterexample.py benchmark --repeats 100
"""

from __future__ import annotations

import argparse
import hashlib
import json
import random
import re
import sys
import time
from dataclasses import dataclass
from pathlib import Path
from typing import Any

MASK64 = (1 << 64) - 1
SCHEMA = "tekmerion.concrete-counterexample-search/v1"
SUPPORTED_ARCHES = ("arm",)
SUPPORTED_CONDS = (
    "eq", "ne", "cs", "hs", "cc", "lo", "mi", "pl", "vs", "vc",
    "hi", "ls", "ge", "lt", "gt", "le",
)
SUPPORTED_MNEMONICS = (
    "nop", "ret", "mov", "movz", "movk", "add", "adds", "adc", "adcs",
    "sub", "subs", "sbc", "sbcs", "mul", "umulh", "and", "orr", "eor",
    "neg", "cmp", "cmn", "csel", "ldr", "str", "ldp", "stp",
)
REG_RE = re.compile(r"^(?:x(?:[0-9]|[12][0-9]|30)|xzr)$")
HEX64_RE = re.compile(r"^[0-9a-f]{64}$")
INT_RE = re.compile(r"^[+-]?(?:0x[0-9a-fA-F]+|[0-9]+)$")


class Refusal(Exception):
    """A typed, fail-closed refusal (malformed or unsupported input)."""

    def __init__(self, reason: str, detail: str = "") -> None:
        self.reason = reason
        self.detail = detail
        super().__init__(f"{reason}: {detail}" if detail else reason)


class MalformedRoutine(Refusal):
    pass


class UnsupportedInstruction(Refusal):
    pass


class MalformedInput(Refusal):
    pass


class ExecutionLimit(Refusal):
    pass


# ---------------------------------------------------------------------------
# Assembly parsing / decoding
# ---------------------------------------------------------------------------


def _strip_comment(line: str) -> str:
    # Comments only after '//'; a ';' could be part of nothing supported.
    return line.split("//", 1)[0].strip()


def _split_operands(text: str) -> list[str]:
    parts: list[str] = []
    depth = 0
    current: list[str] = []
    for ch in text:
        if ch == "[":
            depth += 1
        elif ch == "]":
            depth -= 1
            if depth < 0:
                raise MalformedRoutine("malformed-operand", "unbalanced ']'")
        if ch == "," and depth == 0:
            piece = "".join(current).strip()
            if not piece:
                raise MalformedRoutine("malformed-operand", "empty operand")
            parts.append(piece)
            current = []
        else:
            current.append(ch)
    if depth != 0:
        raise MalformedRoutine("malformed-operand", "unbalanced '['")
    tail = "".join(current).strip()
    if tail:
        parts.append(tail)
    return parts


def _parse_reg(token: str) -> int:
    token = token.strip()
    if token == "xzr":
        return 31
    if token.startswith("w") and len(token) <= 3:
        raise UnsupportedInstruction(
            "unsupported-register-width", f"32-bit register {token!r} is not modelled"
        )
    if not REG_RE.match(token):
        raise MalformedRoutine("malformed-register", f"bad register {token!r}")
    return int(token[1:])


def _parse_imm(token: str) -> int:
    token = token.strip()
    if token.startswith("#"):
        token = token[1:].strip()
    if not INT_RE.match(token):
        raise MalformedRoutine("malformed-immediate", f"bad immediate {token!r}")
    try:
        value = int(token, 0)
    except ValueError:
        raise MalformedRoutine("malformed-immediate", f"bad immediate {token!r}") from None
    if value < -(1 << 63) or value > MASK64:
        raise MalformedRoutine("malformed-immediate", f"immediate out of 64-bit range: {token!r}")
    return value & MASK64


def _parse_shifted_imm(ops: list[str], index: int) -> int:
    """Return extra shift operand for movz/movk, or 0 when absent."""
    if len(ops) <= index:
        return 0
    text = ops[index].strip().lower()
    if not text.startswith("lsl"):
        raise MalformedRoutine("malformed-shift", f"unsupported shift {ops[index]!r}")
    rest = text[3:].strip()
    if not rest:
        raise MalformedRoutine("malformed-shift", "missing shift amount")
    if not rest.startswith("#"):
        raise MalformedRoutine("malformed-shift", f"bad shift {ops[index]!r}")
    shift = _parse_imm(rest)
    if shift not in (0, 16, 32, 48):
        raise MalformedRoutine("malformed-shift", f"bad mov immediate shift {shift}")
    return shift


def _parse_mem(token: str, arch_offset: int = 8) -> tuple[int, int]:
    token = token.strip()
    if not (token.startswith("[") and token.endswith("]")):
        raise MalformedRoutine("malformed-memory", f"bad memory operand {token!r}")
    inner = token[1:-1].strip()
    if "," in inner:
        pieces = [p.strip() for p in inner.split(",")]
        if len(pieces) != 2:
            raise MalformedRoutine("malformed-memory", f"bad memory operand {token!r}")
        base = _parse_reg(pieces[0])
        if not pieces[1].startswith("#"):
            raise MalformedRoutine("malformed-memory", f"bad offset {pieces[1]!r}")
        offset = _parse_imm(pieces[1])
        if offset & (1 << 63):
            offset -= 1 << 64
    else:
        base = _parse_reg(inner)
        offset = 0
    if offset % arch_offset != 0:
        raise MalformedRoutine(
            "malformed-memory", f"offset {offset} is not a multiple of {arch_offset}"
        )
    if offset < -(1 << 31) or offset > (1 << 31):
        raise MalformedRoutine("malformed-memory", f"offset out of range: {offset}")
    return base, offset


def _parse_reg_or_imm(token: str) -> tuple[str, int]:
    token = token.strip()
    if token == "xzr" or REG_RE.match(token):
        return "reg", _parse_reg(token)
    return "imm", _parse_imm(token)


def _compile_one(line: str, line_no: int) -> tuple:
    text = _strip_comment(line)
    if not text:
        raise MalformedRoutine("empty-instruction", f"line {line_no} is empty")
    pieces = text.split(None, 1)
    mnemonic = pieces[0].lower()
    operand_text = pieces[1].strip() if len(pieces) > 1 else ""
    if mnemonic.endswith(":"):
        raise UnsupportedInstruction("unsupported-label", f"line {line_no}: label {mnemonic!r}")
    if mnemonic not in SUPPORTED_MNEMONICS:
        raise UnsupportedInstruction(
            "unsupported-instruction", f"line {line_no}: mnemonic {mnemonic!r} not modelled"
        )
    ops = _split_operands(operand_text) if operand_text else []

    def need(count: int) -> None:
        if len(ops) != count:
            raise MalformedRoutine(
                "malformed-operand-count",
                f"line {line_no}: {mnemonic} expects {count} operand(s), got {len(ops)}",
            )

    if mnemonic == "nop":
        need(0)
        return ("nop",)
    if mnemonic == "ret":
        need(0)
        return ("ret",)
    if mnemonic == "mov":
        need(2)
        d = _parse_reg(ops[0])
        kind, value = _parse_reg_or_imm(ops[1])
        return ("mov_reg" if kind == "reg" else "mov_imm", d, value)
    if mnemonic == "movz":
        if len(ops) not in (2, 3):
            raise MalformedRoutine("malformed-operand-count", f"line {line_no}: movz expects 2 or 3")
        d = _parse_reg(ops[0])
        imm = _parse_imm(ops[1])
        if imm > 0xFFFF:
            raise MalformedRoutine("malformed-immediate", f"line {line_no}: movz imm > 16 bits")
        shift = _parse_shifted_imm(ops, 2)
        return ("mov_imm", d, (imm << shift) & MASK64)
    if mnemonic == "movk":
        if len(ops) not in (2, 3):
            raise MalformedRoutine("malformed-operand-count", f"line {line_no}: movk expects 2 or 3")
        d = _parse_reg(ops[0])
        imm = _parse_imm(ops[1])
        if imm > 0xFFFF:
            raise MalformedRoutine("malformed-immediate", f"line {line_no}: movk imm > 16 bits")
        shift = _parse_shifted_imm(ops, 2)
        return ("movk", d, imm, shift)
    if mnemonic in ("add", "adds", "sub", "subs"):
        need(3)
        d = _parse_reg(ops[0])
        n = _parse_reg(ops[1])
        kind, value = _parse_reg_or_imm(ops[2])
        suffix = "reg" if kind == "reg" else "imm"
        return (f"{mnemonic}_{suffix}", d, n, value)
    if mnemonic in ("adc", "adcs", "sbc", "sbcs"):
        need(3)
        d = _parse_reg(ops[0])
        n = _parse_reg(ops[1])
        m = _parse_reg(ops[2])
        return (mnemonic, d, n, m)
    if mnemonic in ("mul", "umulh"):
        need(3)
        d = _parse_reg(ops[0])
        n = _parse_reg(ops[1])
        m = _parse_reg(ops[2])
        return (mnemonic, d, n, m)
    if mnemonic in ("and", "orr", "eor"):
        need(3)
        d = _parse_reg(ops[0])
        n = _parse_reg(ops[1])
        kind, value = _parse_reg_or_imm(ops[2])
        suffix = "reg" if kind == "reg" else "imm"
        return (f"{mnemonic}_{suffix}", d, n, value)
    if mnemonic == "neg":
        need(2)
        return ("neg", _parse_reg(ops[0]), _parse_reg(ops[1]))
    if mnemonic in ("cmp", "cmn"):
        need(2)
        n = _parse_reg(ops[0])
        kind, value = _parse_reg_or_imm(ops[1])
        suffix = "reg" if kind == "reg" else "imm"
        return (f"{mnemonic}_{suffix}", n, value)
    if mnemonic == "csel":
        need(4)
        d = _parse_reg(ops[0])
        n = _parse_reg(ops[1])
        m = _parse_reg(ops[2])
        cond = ops[3].strip().lower()
        if cond not in SUPPORTED_CONDS:
            raise UnsupportedInstruction(
                "unsupported-condition", f"line {line_no}: condition {cond!r}"
            )
        return ("csel", d, n, m, cond)
    if mnemonic in ("ldr", "str"):
        need(2)
        d = _parse_reg(ops[0])
        base, offset = _parse_mem(ops[1])
        return (mnemonic, d, base, offset)
    if mnemonic in ("ldp", "stp"):
        need(3)
        d1 = _parse_reg(ops[0])
        d2 = _parse_reg(ops[1])
        base, offset = _parse_mem(ops[2])
        return (mnemonic, d1, d2, base, offset)
    raise UnsupportedInstruction(
        "unsupported-instruction", f"line {line_no}: mnemonic {mnemonic!r} not modelled"
    )


@dataclass(frozen=True)
class Routine:
    name: str
    arch: str
    source_lines: tuple[str, ...]
    ops: tuple[tuple, ...]
    sha256: str


def normalize_arch(arch: str) -> str:
    value = (arch or "").strip().lower()
    if value in ("arm", "aarch64", "arm64"):
        return "arm"
    raise UnsupportedInstruction(
        "unsupported-arch", f"architecture {arch!r} is not modelled (supported: arm)"
    )


def compile_routine(name: str, arch: str, instructions: list[str]) -> Routine:
    if not isinstance(name, str) or not name.strip():
        raise MalformedRoutine("malformed-routine", "routine name must be non-empty")
    arch_norm = normalize_arch(arch)
    if not isinstance(instructions, (list, tuple)):
        raise MalformedRoutine("malformed-routine", "instructions must be a list")
    cleaned: list[str] = []
    ops: list[tuple] = []
    for index, line in enumerate(instructions, start=1):
        if not isinstance(line, str):
            raise MalformedRoutine("malformed-routine", f"line {index} is not a string")
        text = _strip_comment(line)
        if not text:
            continue
        cleaned.append(text)
        ops.append(_compile_one(text, index))
    if not ops:
        raise MalformedRoutine("empty-routine", "routine has no instructions")
    if ops[-1][0] != "ret":
        raise MalformedRoutine("missing-ret", "last instruction must be ret")
    for position, op in enumerate(ops[:-1], start=1):
        if op[0] == "ret":
            raise MalformedRoutine(
                "instruction-after-ret",
                f"ret appears before the end (instruction {position})",
            )
    canonical = "\n".join(cleaned) + "\n"
    digest = hashlib.sha256(canonical.encode("utf-8")).hexdigest()
    return Routine(
        name=name.strip(),
        arch=arch_norm,
        source_lines=tuple(cleaned),
        ops=tuple(ops),
        sha256=digest,
    )


# ---------------------------------------------------------------------------
# Concrete execution
# ---------------------------------------------------------------------------


def _read64(mem: dict[int, int], addr: int) -> int:
    value = 0
    for k in range(8):
        value |= mem.get(addr + k, 0) << (8 * k)
    return value


def _write64(mem: dict[int, int], addr: int, value: int) -> None:
    value &= MASK64
    for k in range(8):
        mem[addr + k] = (value >> (8 * k)) & 0xFF


def _cond_holds(cond: str, flags: dict[str, int]) -> bool:
    n, z, c, v = flags["N"], flags["Z"], flags["C"], flags["V"]
    table = {
        "eq": z == 1,
        "ne": z == 0,
        "cs": c == 1, "hs": c == 1,
        "cc": c == 0, "lo": c == 0,
        "mi": n == 1, "pl": n == 0,
        "vs": v == 1, "vc": v == 0,
        "hi": c == 1 and z == 0,
        "ls": c == 0 or z == 1,
        "ge": n == v, "lt": n != v,
        "gt": z == 0 and n == v,
        "le": z == 1 or n != v,
    }
    return table[cond]


@dataclass
class Execution:
    registers: list[int]
    flags: dict[str, int]
    memory: dict[int, int]
    steps: int
    terminated_by: str


def execute(routine: Routine, registers: list[int] | dict[str, int], memory: dict[int, int], *, max_steps: int | None = None, initial_flags: dict[str, int] | None = None) -> Execution:
    if not isinstance(routine, Routine):
        raise MalformedRoutine("malformed-routine", "execute expects a compiled Routine")
    if isinstance(registers, dict):
        regs = [0] * 32
        for name, value in registers.items():
            idx = _parse_reg(name)
            if idx != 31:
                regs[idx] = int(value) & MASK64
    elif isinstance(registers, list):
        if len(registers) not in (31, 32):
            raise MalformedInput("malformed-input", "registers list must have 31 or 32 entries")
        regs = [int(v) & MASK64 for v in registers]
        if len(regs) == 31:
            regs.append(0)
    else:
        raise MalformedInput("malformed-input", "registers must be a dict or list")
    regs[31] = 0
    mem = {int(k): int(v) & 0xFF for k, v in memory.items()}
    flags = {"N": 0, "Z": 0, "C": 0, "V": 0}
    if initial_flags is not None:
        if not isinstance(initial_flags, dict):
            raise MalformedInput("malformed-flags", "initial_flags must be a dict")
        unknown = sorted(set(initial_flags) - set(flags))
        if unknown:
            raise MalformedInput("malformed-flags", f"unknown flag(s): {unknown}")
        for name, value in initial_flags.items():
            if value not in (0, 1, True, False):
                raise MalformedInput("malformed-flags", f"flag {name} must be 0 or 1")
            flags[name] = 1 if value else 0
    limit = max(len(routine.ops) + 1, max_steps if max_steps is not None else 0)

    def get(reg: int) -> int:
        return 0 if reg == 31 else regs[reg]

    def put(reg: int, value: int) -> None:
        if reg != 31:
            regs[reg] = value & MASK64

    def set_add_flags(lhs: int, rhs: int, cin: int, result: int, full: int) -> None:
        flags["C"] = 1 if (full >> 64) else 0
        flags["N"] = (result >> 63) & 1
        flags["Z"] = 1 if result == 0 else 0
        flags["V"] = 1 if (((~(lhs ^ rhs) & (lhs ^ result)) >> 63) & 1) else 0

    def set_sub_flags(lhs: int, rhs: int, bin_: int, result: int) -> None:
        flags["C"] = 1 if lhs >= rhs + bin_ else 0
        flags["N"] = (result >> 63) & 1
        flags["Z"] = 1 if result == 0 else 0
        flags["V"] = 1 if ((((lhs ^ rhs) & (lhs ^ result)) >> 63) & 1) else 0

    steps = 0
    for op in routine.ops:
        steps += 1
        if steps > limit:
            raise ExecutionLimit("step-limit", f"exceeded {limit} instructions")
        mnemonic = op[0]
        if mnemonic == "nop":
            continue
        if mnemonic == "ret":
            return Execution(regs, flags, mem, steps, "ret")
        if mnemonic == "mov_reg":
            put(op[1], get(op[2]))
        elif mnemonic == "mov_imm":
            put(op[1], op[2])
        elif mnemonic == "movk":
            _, d, imm, shift = op
            current = get(d)
            put(d, (current & ~(0xFFFF << shift)) | ((imm & 0xFFFF) << shift))
        elif mnemonic in ("add_reg", "add_imm"):
            _, d, n, value = op
            rhs = get(value) if mnemonic.endswith("_reg") else value
            put(d, get(n) + rhs)
        elif mnemonic in ("adds_reg", "adds_imm"):
            _, d, n, value = op
            rhs = get(value) if mnemonic.endswith("_reg") else value
            lhs = get(n)
            full = lhs + rhs
            result = full & MASK64
            set_add_flags(lhs, rhs, 0, result, full)
            put(d, result)
        elif mnemonic == "adc":
            _, d, n, m = op
            put(d, get(n) + get(m) + flags["C"])
        elif mnemonic == "adcs":
            _, d, n, m = op
            lhs, rhs = get(n), get(m)
            full = lhs + rhs + flags["C"]
            result = full & MASK64
            set_add_flags(lhs, rhs, flags["C"], result, full)
            put(d, result)
        elif mnemonic in ("sub_reg", "sub_imm"):
            _, d, n, value = op
            rhs = get(value) if mnemonic.endswith("_reg") else value
            put(d, get(n) - rhs)
        elif mnemonic in ("subs_reg", "subs_imm"):
            _, d, n, value = op
            rhs = get(value) if mnemonic.endswith("_reg") else value
            lhs = get(n)
            result = (lhs - rhs) & MASK64
            set_sub_flags(lhs, rhs, 0, result)
            put(d, result)
        elif mnemonic == "sbc":
            _, d, n, m = op
            bin_ = 0 if flags["C"] else 1
            put(d, get(n) - get(m) - bin_)
        elif mnemonic == "sbcs":
            _, d, n, m = op
            bin_ = 0 if flags["C"] else 1
            lhs, rhs = get(n), get(m)
            result = (lhs - rhs - bin_) & MASK64
            set_sub_flags(lhs, rhs, bin_, result)
            put(d, result)
        elif mnemonic == "mul":
            _, d, n, m = op
            put(d, get(n) * get(m))
        elif mnemonic == "umulh":
            _, d, n, m = op
            put(d, (get(n) * get(m)) >> 64)
        elif mnemonic in ("and_reg", "and_imm"):
            _, d, n, value = op
            rhs = get(value) if mnemonic.endswith("_reg") else value
            put(d, get(n) & rhs)
        elif mnemonic in ("orr_reg", "orr_imm"):
            _, d, n, value = op
            rhs = get(value) if mnemonic.endswith("_reg") else value
            put(d, get(n) | rhs)
        elif mnemonic in ("eor_reg", "eor_imm"):
            _, d, n, value = op
            rhs = get(value) if mnemonic.endswith("_reg") else value
            put(d, get(n) ^ rhs)
        elif mnemonic == "neg":
            _, d, n = op
            put(d, -get(n))
        elif mnemonic in ("cmp_reg", "cmp_imm"):
            _, n, value = op
            rhs = get(value) if mnemonic.endswith("_reg") else value
            lhs = get(n)
            result = (lhs - rhs) & MASK64
            set_sub_flags(lhs, rhs, 0, result)
        elif mnemonic in ("cmn_reg", "cmn_imm"):
            _, n, value = op
            rhs = get(value) if mnemonic.endswith("_reg") else value
            lhs = get(n)
            full = lhs + rhs
            result = full & MASK64
            set_add_flags(lhs, rhs, 0, result, full)
        elif mnemonic == "csel":
            _, d, n, m, cond = op
            put(d, get(n) if _cond_holds(cond, flags) else get(m))
        elif mnemonic == "ldr":
            _, d, base, offset = op
            addr = (get(base) + offset) & MASK64
            put(d, _read64(mem, addr))
        elif mnemonic == "str":
            _, t, base, offset = op
            addr = (get(base) + offset) & MASK64
            _write64(mem, addr, get(t))
        elif mnemonic == "ldp":
            _, d1, d2, base, offset = op
            addr = (get(base) + offset) & MASK64
            put(d1, _read64(mem, addr))
            put(d2, _read64(mem, addr + 8))
        elif mnemonic == "stp":
            _, t1, t2, base, offset = op
            addr = (get(base) + offset) & MASK64
            _write64(mem, addr, get(t1))
            _write64(mem, addr + 8, get(t2))
        else:  # pragma: no cover - compile rejects unknown ops
            raise UnsupportedInstruction("unsupported-instruction", mnemonic)
    return Execution(regs, flags, mem, steps, "end")


# ---------------------------------------------------------------------------
# Built-in family: add modulo a word-boundary Mersenne modulus
# ---------------------------------------------------------------------------


def _limbs(value: int, n: int) -> tuple[int, ...]:
    return tuple((value >> (64 * i)) & MASK64 for i in range(n))


def _mov64(reg: str, value: int) -> list[str]:
    lines: list[str] = []
    chunks = [(value >> (16 * k)) & 0xFFFF for k in range(4)]
    lines.append(f"movz {reg}, #0x{chunks[0]:04x}, lsl #0")
    for k in range(1, 4):
        lines.append(f"movk {reg}, #0x{chunks[k]:04x}, lsl #{16 * k}")
    return lines


def build_add_mod_mersenne_routine(width: int, variant: str = "correct") -> list[str]:
    """Build an ARM64 subset routine for z = (a + b) mod (2^(64n) - 1)."""
    if not isinstance(width, int) or width < 1 or width > 4:
        raise MalformedRoutine("bad-width", "width must be an integer in 1..4")
    if variant not in ("correct", "missing_carry", "interleaved"):
        raise MalformedRoutine("bad-variant", f"unknown variant {variant!r}")
    if variant == "missing_carry" and width < 2:
        raise MalformedRoutine("bad-variant", "missing_carry needs width >= 2")
    n = width
    load_base = 3
    A = [f"x{load_base + i}" for i in range(n)]
    B = [f"x{load_base + n + i}" for i in range(n)]
    T = [f"x{load_base + 2 * n + i}" for i in range(n)]
    carry = f"x{load_base + 3 * n}"
    P = [f"x{load_base + 3 * n + 1 + i}" for i in range(n)]
    D = [f"x{load_base + 4 * n + 1 + i}" for i in range(n)]
    max_reg = load_base + 4 * n + n
    if max_reg > 30:
        raise MalformedRoutine("register-exhaustion", f"width {n} exceeds register pool")
    lines: list[str] = []
    if variant == "interleaved":
        for i in range(n):
            lines.append(f"ldr {A[i]}, [x1, #0x{8 * i:x}]")
            lines.append(f"ldr {B[i]}, [x2, #0x{8 * i:x}]")
            if i == 0:
                lines.append(f"adds {T[i]}, {A[i]}, {B[i]}")
            else:
                lines.append(f"adcs {T[i]}, {A[i]}, {B[i]}")
            lines.append(f"str {T[i]}, [x0, #0x{8 * i:x}]")
    else:
        for i in range(n):
            lines.append(f"ldr {A[i]}, [x1, #0x{8 * i:x}]")
        for i in range(n):
            lines.append(f"ldr {B[i]}, [x2, #0x{8 * i:x}]")
        if n >= 1:
            lines.append(f"adds {T[0]}, {A[0]}, {B[0]}")
        for i in range(1, n):
            if variant == "missing_carry" and i == n - 1:
                lines.append(f"adds {T[i]}, {A[i]}, {B[i]}")
            else:
                lines.append(f"adcs {T[i]}, {A[i]}, {B[i]}")
    lines.append(f"adc {carry}, xzr, xzr")
    lines.append(f"adds {T[0]}, {T[0]}, {carry}")
    for i in range(1, n):
        lines.append(f"adcs {T[i]}, {T[i]}, xzr")
    for i in range(n):
        lines.extend(_mov64(P[i], MASK64))
    lines.append(f"subs {D[0]}, {T[0]}, {P[0]}")
    for i in range(1, n):
        lines.append(f"sbcs {D[i]}, {T[i]}, {P[i]}")
    for i in range(n):
        lines.append(f"csel {T[i]}, {D[i]}, {T[i]}, cs")
    for i in range(n):
        lines.append(f"str {T[i]}, [x0, #0x{8 * i:x}]")
    lines.append("ret")
    return lines


@dataclass(frozen=True)
class InputCase:
    values: tuple[int, ...]
    alias_mode: str
    registers: list[int]
    memory: dict[int, int]
    output_addr: int
    output_limbs: int
    input_kind: str = "constructed"
    flags: dict[str, int] | None = None


class AddModMersenneTask:
    """Concrete specification task for the built-in add-mod-Mersenne family."""

    family = "add_mod_mersenne"
    arch = "arm"
    default_alias_modes = (
        "disjoint", "exact_a", "exact_b", "forward_a", "forward_b",
        "backward_a", "backward_b",
    )

    def __init__(
        self,
        width: int,
        variant: str = "correct",
        reference_kind: str = "true",
        name: str | None = None,
    ) -> None:
        if not isinstance(width, int) or width < 1 or width > 4:
            raise MalformedRoutine("bad-width", "width must be an integer in 1..4")
        if reference_kind not in ("true", "no_reduction"):
            raise MalformedRoutine("bad-reference", f"unknown reference {reference_kind!r}")
        self.width = width
        self.variant = variant
        self.reference_kind = reference_kind
        self.name = name or f"add_mod_mersenne_n{width}_{variant}_{reference_kind}"
        self.routine = compile_routine(
            self.name, self.arch, build_add_mod_mersenne_routine(width, variant)
        )
        self.word_count = 2 * width
        self.alias_modes = self.default_alias_modes
        self.a_base = 0x10000
        self.b_base = 0x20000
        self.z_disjoint = 0x30000

    def _bases(self, alias_mode: str) -> tuple[int, int, int]:
        if alias_mode == "disjoint":
            return self.a_base, self.b_base, self.z_disjoint
        if alias_mode == "exact_a":
            return self.a_base, self.b_base, self.a_base
        if alias_mode == "exact_b":
            return self.a_base, self.b_base, self.b_base
        if alias_mode == "forward_a":
            return self.a_base, self.b_base, self.a_base + 8
        if alias_mode == "forward_b":
            return self.a_base, self.b_base, self.b_base + 8
        if alias_mode == "backward_a":
            return self.a_base, self.b_base, self.a_base - 8
        if alias_mode == "backward_b":
            return self.a_base, self.b_base, self.b_base - 8
        raise MalformedInput("bad-alias-mode", f"unknown alias mode {alias_mode!r}")

    def build_case(self, values: tuple[int, ...], alias_mode: str, input_kind: str = "constructed") -> InputCase:
        if len(values) != self.word_count:
            raise MalformedInput("bad-values", f"expected {self.word_count} words, got {len(values)}")
        for value in values:
            if not isinstance(value, int) or isinstance(value, bool) or value < 0 or value > MASK64:
                raise MalformedInput("bad-values", "each word must be an integer in [0, 2^64)")
        a_base, b_base, z_base = self._bases(alias_mode)
        memory: dict[int, int] = {}
        for i in range(self.width):
            _write64(memory, a_base + 8 * i, values[i])
            _write64(memory, b_base + 8 * i, values[self.width + i])
        regs = [0] * 32
        regs[0] = z_base
        regs[1] = a_base
        regs[2] = b_base
        return InputCase(
            values=tuple(values),
            alias_mode=alias_mode,
            registers=regs,
            memory=memory,
            output_addr=z_base,
            output_limbs=self.width,
            input_kind=input_kind,
        )

    def reference(self, values: tuple[int, ...]) -> tuple[int, ...]:
        a_val = sum(values[i] << (64 * i) for i in range(self.width))
        b_val = sum(values[self.width + i] << (64 * i) for i in range(self.width))
        if self.reference_kind == "true":
            p = (1 << (64 * self.width)) - 1
            result = (a_val + b_val) % p
        else:
            result = (a_val + b_val) & ((1 << (64 * self.width)) - 1)
        return _limbs(result, self.width)

    def observe(self, execution: Execution, case: InputCase) -> tuple[int, ...]:
        return tuple(
            _read64(execution.memory, case.output_addr + 8 * i)
            for i in range(case.output_limbs)
        )

    def describe(self, values: tuple[int, ...]) -> dict[str, Any]:
        return {
            "a_limbs": list(values[: self.width]),
            "b_limbs": list(values[self.width :]),
            "modulus": f"2^{64 * self.width} - 1",
            "reference_kind": self.reference_kind,
        }

    def boundary_cases(self) -> list[tuple[str, tuple[int, ...]]]:
        n = self.width
        zero = (0,) * n
        one = (1,) + (0,) * (n - 1)
        p = (MASK64,) * n
        p_minus_1 = tuple([MASK64 - 1] + [MASK64] * (n - 1))
        cases: list[tuple[str, tuple[int, ...]]] = [
            ("zero", zero + zero),
            ("a_one", one + zero),
            ("b_one", zero + one),
            ("both_one", one + one),
            ("a_p", p + zero),
            ("b_p", zero + p),
            ("both_p", p + p),
            ("a_p_minus_1_b_one", p_minus_1 + one),
            ("a_p_b_one", p + one),
            ("a_one_b_p_minus_1", one + p_minus_1),
        ]
        for i in range(n):
            single = [0] * n
            single[i] = 1
            single_hi = [0] * n
            single_hi[i] = 1 << 63
            single_max = [0] * n
            single_max[i] = MASK64
            cases.extend(
                [
                    (f"a_bit_{i}", tuple(single) + zero),
                    (f"b_bit_{i}", zero + tuple(single)),
                    (f"a_high_bit_{i}", tuple(single_hi) + zero),
                    (f"a_limb_max_{i}", tuple(single_max) + zero),
                    (f"b_limb_max_{i}", zero + tuple(single_max)),
                    (f"both_limb_max_{i}", tuple(single_max) + tuple(single_max)),
                ]
            )
        alt = tuple(0xAAAAAAAAAAAAAAAA for _ in range(n))
        alt2 = tuple(0x5555555555555555 for _ in range(n))
        cases.extend([("alternating_a", alt + zero), ("alternating_both", alt + alt2)])
        unique: list[tuple[str, tuple[int, ...]]] = []
        seen: set[tuple[int, ...]] = set()
        for label, values in cases:
            if values not in seen:
                seen.add(values)
                unique.append((label, values))
        return unique

    def carry_cases(self) -> list[tuple[str, tuple[int, ...]]]:
        n = self.width
        zero = (0,) * n
        cases: list[tuple[str, tuple[int, ...]]] = []
        # Carry out of each limb into the next, including propagation.
        for i in range(n):
            a = [0] * n
            b = [0] * n
            a[i] = MASK64
            b[i] = 1
            for j in range(i + 1, n):
                a[j] = MASK64
            cases.append((f"carry_from_limb_{i}", tuple(a) + tuple(b)))
            a2 = [0] * n
            b2 = [0] * n
            a2[i] = MASK64
            b2[i] = MASK64
            cases.append((f"double_max_limb_{i}", tuple(a2) + tuple(b2)))
        # Top-limb carry out (folds back as +1).
        a_top = [0] * n
        b_top = [0] * n
        a_top[-1] = MASK64
        b_top[-1] = 1
        cases.append(("carry_out_of_top", tuple(a_top) + tuple(b_top)))
        # Sum exactly p and exactly B^n.
        p = (MASK64,) * n
        one = (1,) + (0,) * (n - 1)
        cases.append(("sum_equals_p", ((MASK64 - 1,) + (MASK64,) * (n - 1)) + (1,) + (0,) * (n - 1)))
        cases.append(("sum_equals_base", p + one))
        unique: list[tuple[str, tuple[int, ...]]] = []
        seen: set[tuple[int, ...]] = set()
        for label, values in cases:
            if values not in seen:
                seen.add(values)
                unique.append((label, values))
        return unique

    def random_values(self, rng: random.Random) -> tuple[int, ...]:
        return tuple(rng.getrandbits(64) for _ in range(self.word_count))

    def rebuild_case(self, values: tuple[int, ...], alias_mode: str, input_kind: str) -> InputCase:
        return self.build_case(values, alias_mode, input_kind)


# ---------------------------------------------------------------------------
# Search and bounded greedy minimisation
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class SearchConfig:
    seed: int = 11609
    random_cases: int = 32
    alias_modes: tuple[str, ...] | None = None
    max_cases: int | None = None
    minimize: bool = True
    max_minimize_trials: int = 512


def _invoke(task: Any, values: tuple[int, ...], alias_mode: str, input_kind: str) -> tuple[InputCase, tuple[int, ...], tuple[int, ...], Execution]:
    case = task.build_case(values, alias_mode, input_kind)
    execution = execute(
        task.routine,
        case.registers,
        case.memory,
        initial_flags=getattr(case, "flags", None),
    )
    observed = task.observe(execution, case)
    expected = task.reference(values)
    return case, observed, expected, execution


def _case_json(task: Any, values: tuple[int, ...], alias_mode: str, input_kind: str, expected: tuple[int, ...], observed: tuple[int, ...]) -> dict[str, Any]:
    return {
        "alias_mode": alias_mode,
        "input_kind": input_kind,
        "values_u64": [int(v) for v in values],
        "values_hex": [f"0x{int(v):016x}" for v in values],
        "expected_u64": [int(v) for v in expected],
        "observed_u64": [int(v) for v in observed],
        "expected_hex": [f"0x{int(v):016x}" for v in expected],
        "observed_hex": [f"0x{int(v):016x}" for v in observed],
        "spec": task.describe(values) if hasattr(task, "describe") else {},
    }


def _alias_complexity(task: Any, mode: str) -> int:
    order = getattr(task, "alias_complexity", None)
    if callable(order):
        return int(order(mode))
    return {
        "disjoint": 0, "exact_a": 1, "exact_b": 1,
        "backward_a": 2, "backward_b": 2, "forward_a": 3, "forward_b": 3,
    }.get(mode, 9)


def _minimize_failure(
    task: Any,
    failing_values: tuple[int, ...],
    failing_mode: str,
    failing_kind: str,
    config: SearchConfig,
) -> tuple[tuple[int, ...], str, int, bool]:
    """Bounded greedy minimisation; returns (values, mode, trials, exhausted)."""
    values = tuple(int(v) for v in failing_values)
    mode = failing_mode
    trials = 0
    exhausted = False
    cache: dict[tuple[tuple[int, ...], str], bool] = {}

    def still_fails(candidate: tuple[int, ...], candidate_mode: str) -> bool:
        nonlocal trials, exhausted
        key = (candidate, candidate_mode)
        if key in cache:
            return cache[key]
        if trials >= config.max_minimize_trials:
            exhausted = True
            return False
        trials += 1
        try:
            _, observed, expected, _ = _invoke(task, candidate, candidate_mode, failing_kind)
            fails = observed != expected
        except Refusal:
            fails = False
        cache[key] = fails
        return fails

    # Try a simpler alias mode when the failure persists (disjoint first).
    modes = list(getattr(task, "alias_modes", ()))
    candidates = sorted(
        [m for m in modes if m != mode and _alias_complexity(task, m) < _alias_complexity(task, mode)],
        key=lambda m: (_alias_complexity(task, m), modes.index(m)),
    )
    for candidate_mode in candidates:
        if exhausted:
            break
        if still_fails(values, candidate_mode):
            mode = candidate_mode
            break

    # Greedy word reduction: small values, then MSB-first bit clearing.
    for index in range(len(values)):
        if exhausted:
            break
        original = values[index]
        if original == 0:
            continue
        changed = False
        for small in (0, 1, 2, 3):
            if small >= original:
                continue
            candidate_list = list(values)
            candidate_list[index] = small
            candidate = tuple(candidate_list)
            if still_fails(candidate, mode):
                values = candidate
                changed = True
                break
        if not changed:
            current = values[index]
            for bit in range(63, -1, -1):
                if exhausted:
                    break
                if current & (1 << bit):
                    candidate_list = list(values)
                    candidate_list[index] = current & ~(1 << bit)
                    candidate = tuple(candidate_list)
                    if still_fails(candidate, mode):
                        values = candidate
                        current = values[index]
                        changed = True
        # A second pass of small values after bit clearing can simplify further.
        if not changed and values[index] != 0:
            for small in (0, 1):
                if exhausted:
                    break
                candidate_list = list(values)
                candidate_list[index] = small
                candidate = tuple(candidate_list)
                if still_fails(candidate, mode):
                    values = candidate
                    break
    return values, mode, trials, exhausted


def search_counterexample(task: Any, config: SearchConfig | None = None) -> dict[str, Any]:
    config = config or SearchConfig()
    start = time.perf_counter_ns()
    routine: Routine = task.routine
    if not isinstance(routine, Routine):
        raise MalformedRoutine("malformed-routine", "task.routine must be a compiled Routine")
    if config.random_cases < 0:
        raise MalformedInput("bad-config", "random_cases must be non-negative")
    if config.max_cases is not None and config.max_cases < 1:
        raise MalformedInput("bad-config", "max_cases must be >= 1")
    alias_modes = tuple(config.alias_modes or task.alias_modes)
    for mode in alias_modes:
        task.build_case((0,) * task.word_count, mode)  # validates mode
    rng = random.Random(config.seed)
    random_cases = [task.random_values(rng) for _ in range(config.random_cases)]
    boundary: list[tuple[str, tuple[int, ...]]] = list(task.boundary_cases())
    carry: list[tuple[str, tuple[int, ...]]] = list(task.carry_cases())
    scheduled: list[tuple[str, str, tuple[int, ...], str]] = []
    # Boundary then carry for every alias mode, then random for every mode.
    for kind, cases in (("boundary", boundary), ("carry", carry)):
        for mode in alias_modes:
            for label, values in cases:
                scheduled.append((kind, mode, values, label))
    for mode in alias_modes:
        for index, values in enumerate(random_cases):
            scheduled.append(("random", mode, values, f"random_{index}"))

    by_input_kind = {"boundary": 0, "carry": 0, "random": 0}
    by_alias_mode = {mode: 0 for mode in alias_modes}
    total_steps = 0
    cases_run = 0
    budget_exhausted = False
    failure: tuple[tuple[int, ...], str, str, tuple[int, ...], tuple[int, ...]] | None = None
    detection_ns = 0
    planned = len(scheduled)
    for kind, mode, values, label in scheduled:
        if config.max_cases is not None and cases_run >= config.max_cases:
            budget_exhausted = True
            break
        case, observed, expected, execution = _invoke(task, values, mode, kind)
        cases_run += 1
        total_steps += execution.steps
        by_input_kind[kind] += 1
        by_alias_mode[mode] += 1
        if observed != expected:
            failure = (tuple(values), mode, kind, expected, observed)
            detection_ns = time.perf_counter_ns() - start
            break
    if cases_run < planned and not budget_exhausted and failure is None:
        budget_exhausted = True

    search_end_ns = time.perf_counter_ns()
    result: dict[str, Any] = {
        "schema": SCHEMA,
        "task": getattr(task, "name", routine.name),
        "family": getattr(task, "family", ""),
        "arch": routine.arch,
        "routine_sha256": routine.sha256,
        "instruction_count": len(routine.ops),
        "seed": config.seed,
        "status": "no_counterexample_found",
        "rejected": False,
        "proves_correct": False,
        "bounded": True,
        "coverage_limited": True,
        "budget_exhausted": budget_exhausted,
        "cases_run": cases_run,
        "cases_planned": planned,
        "elapsed_ms": round((search_end_ns - start) / 1e6, 4),
        "detection_ms": None,
        "minimization_ms": None,
        "total_ms": None,
        "coverage": {
            "alias_modes": list(alias_modes),
            "boundary_cases_per_alias_mode": len(boundary),
            "carry_cases_per_alias_mode": len(carry),
            "random_cases_per_alias_mode": len(random_cases),
            "by_input_kind": by_input_kind,
            "by_alias_mode": by_alias_mode,
            "non_disjoint_alias_cases": sum(
                count for mode, count in by_alias_mode.items() if mode != "disjoint"
            ),
            "instructions_executed": total_steps,
            "max_cases": config.max_cases,
        },
        "counterexample": None,
        "limits": [
            "bounded concrete search only; proves_correct is always false",
            "supported instruction set is a straight-line ARM64 subset (no branches)",
            "random cases are deterministic from the recorded seed; no coverage guarantee",
            "minimisation is a bounded greedy reduction, not a global minimum",
        ],
    }
    if failure is not None:
        failing_values, failing_mode, failing_kind, expected, observed = failure
        result["status"] = "counterexample"
        result["rejected"] = True
        result["detection_ms"] = round(detection_ns / 1e6, 4)
        original_json = _case_json(
            task, failing_values, failing_mode, failing_kind, expected, observed
        )
        if config.minimize:
            min_start = time.perf_counter_ns()
            min_values, min_mode, min_trials, min_exhausted = _minimize_failure(
                task, failing_values, failing_mode, failing_kind, config
            )
            min_ns = time.perf_counter_ns() - min_start
            min_expected = task.reference(min_values)
            min_case, min_observed, min_expected2, min_exec = _invoke(
                task, min_values, min_mode, failing_kind
            )
            # The minimised case must reproduce a failure; never report a
            # "minimised" case that passes.
            if min_observed != min_expected2:
                failing_values = min_values
                failing_mode = min_mode
                expected, observed = min_expected2, min_observed
                minimized = True
            else:
                minimized = False
            result["minimization_ms"] = round(min_ns / 1e6, 4)
            result["counterexample"] = {
                "minimized": minimized,
                "minimization": {
                    "method": "bounded-greedy-word-zero/small/msb-bit-clear/alias-simplify",
                    "trials": min_trials,
                    "budget": config.max_minimize_trials,
                    "budget_exhausted": min_exhausted,
                    "global_minimum_claimed": False,
                },
                "original": original_json,
                "minimized_case": _case_json(
                    task, failing_values, failing_mode, failing_kind, expected, observed
                ),
                **_case_json(task, failing_values, failing_mode, failing_kind, expected, observed),
            }
        else:
            result["counterexample"] = {
                "minimized": False,
                "minimization": None,
                "original": original_json,
                "minimized_case": None,
                **_case_json(
                    task, failing_values, failing_mode, failing_kind, expected, observed
                ),
            }
    end_ns = time.perf_counter_ns()
    result["total_ms"] = round((end_ns - start) / 1e6, 4)
    return result


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def _task_from_args(args: argparse.Namespace) -> AddModMersenneTask:
    return AddModMersenneTask(
        width=args.width,
        variant=args.variant,
        reference_kind=args.reference,
        name=args.name,
    )


def _config_from_args(args: argparse.Namespace) -> SearchConfig:
    alias_modes = None
    if getattr(args, "alias_modes", None):
        alias_modes = tuple(part.strip() for part in args.alias_modes.split(",") if part.strip())
        if not alias_modes:
            raise MalformedInput("bad-config", "alias_modes list is empty")
    return SearchConfig(
        seed=args.seed,
        random_cases=args.random_cases,
        alias_modes=alias_modes,
        max_cases=getattr(args, "max_cases", None),
        minimize=not getattr(args, "no_minimize", False),
        max_minimize_trials=getattr(args, "max_minimize_trials", 512),
    )


def _run_refusal(fn, *args, **kwargs):
    try:
        return fn(*args, **kwargs), None
    except Refusal as exc:
        return None, {"refused": True, "reason": exc.reason, "detail": exc.detail}


def _cmd_search(args: argparse.Namespace) -> int:
    try:
        task = _task_from_args(args)
        result = search_counterexample(task, _config_from_args(args))
    except Refusal as exc:
        print(json.dumps({"schema": SCHEMA, "refused": True, "reason": exc.reason, "detail": exc.detail}, sort_keys=True, indent=2))
        return 2
    print(json.dumps(result, sort_keys=True, indent=2))
    return 1 if result["status"] == "counterexample" else 0


def _demo_scenarios(width: int, seed: int, random_cases: int) -> list[dict[str, Any]]:
    scenarios = [
        ("correct", "correct", "true"),
        ("missing_carry", "missing_carry", "true"),
        ("interleaved_alias", "interleaved", "true"),
        ("false_lemma_no_reduction", "correct", "no_reduction"),
    ]
    results = []
    for label, variant, reference in scenarios:
        task = AddModMersenneTask(width=width, variant=variant, reference_kind=reference)
        result = search_counterexample(task, SearchConfig(seed=seed, random_cases=random_cases))
        results.append({"scenario": label, "result": result})
    refused = []
    for label, arch, lines in [
        ("empty_routine", "arm", []),
        ("missing_ret", "arm", ["mov x0, #1"]),
        ("unsupported_mnemonic", "arm", ["sdiv x0, x1, x2", "ret"]),
        ("unsupported_arch", "x86", ["mov x0, #1", "ret"]),
        ("malformed_operand", "arm", ["ldr x0", "ret"]),
    ]:
        try:
            compile_routine(label, arch, lines)
            refused.append({"scenario": label, "refused": False, "reason": None})
        except Refusal as exc:
            refused.append({"scenario": label, "refused": True, "reason": exc.reason})
    expectations_ok = (
        results[0]["result"]["status"] == "no_counterexample_found"
        and results[1]["result"]["status"] == "counterexample"
        and results[2]["result"]["status"] == "counterexample"
        and results[3]["result"]["status"] == "counterexample"
        and all(item["refused"] for item in refused)
    )
    return [{"scenarios": results, "refusals": refused, "all_expectations_met": expectations_ok}]


def _cmd_demo(args: argparse.Namespace) -> int:
    try:
        if args.width < 2:
            raise MalformedRoutine("bad-width", "demo needs width >= 2 for the missing_carry mutant")
        payload = _demo_scenarios(args.width, args.seed, args.random_cases)
    except Refusal as exc:
        print(json.dumps({"schema": SCHEMA, "refused": True, "reason": exc.reason, "detail": exc.detail}, sort_keys=True, indent=2))
        return 2
    body = {
        "schema": SCHEMA,
        "tool": "tools/concrete_counterexample.py",
        "seed": args.seed,
        "width": args.width,
        "random_cases_per_alias_mode": args.random_cases,
        "all_expectations_met": payload[0]["all_expectations_met"],
        "scenarios": payload[0]["scenarios"],
        "refusals": payload[0]["refusals"],
    }
    print(json.dumps(body, sort_keys=True, indent=2))
    return 0 if body["all_expectations_met"] else 1


def _percentile(sorted_values: list[float], fraction: float) -> float:
    if not sorted_values:
        return 0.0
    index = min(len(sorted_values) - 1, max(0, int(round(fraction * (len(sorted_values) - 1)))))
    return sorted_values[index]


def _benchmark_one(width: int, variant: str, reference_kind: str, seed: int, random_cases: int, repeats: int) -> dict[str, Any]:
    task = AddModMersenneTask(width=width, variant=variant, reference_kind=reference_kind)
    detection_ms: list[float] = []
    total_ms: list[float] = []
    statuses: set[str] = set()
    last: dict[str, Any] | None = None
    for _ in range(repeats):
        result = search_counterexample(task, SearchConfig(seed=seed, random_cases=random_cases))
        last = result
        statuses.add(result["status"])
        total_ms.append(result["total_ms"])
        timing = result["detection_ms"] if result["detection_ms"] is not None else result["elapsed_ms"]
        detection_ms.append(timing)
    assert last is not None
    detection_sorted = sorted(detection_ms)
    total_sorted = sorted(total_ms)

    def stats(values: list[float]) -> dict[str, float]:
        ordered = sorted(values)
        return {
            "n": len(ordered),
            "min_ms": round(ordered[0], 4),
            "median_ms": round(_percentile(ordered, 0.5), 4),
            "mean_ms": round(sum(ordered) / len(ordered), 4),
            "p95_ms": round(_percentile(ordered, 0.95), 4),
            "max_ms": round(ordered[-1], 4),
        }

    return {
        "width": width,
        "variant": variant,
        "reference": reference_kind,
        "seed": seed,
        "random_cases": random_cases,
        "statuses": sorted(statuses),
        "timer": "time.perf_counter_ns (python, wall clock in-process)",
        "first_failure_or_full_search": stats(detection_ms),
        "total_including_minimisation": stats(total_ms),
    }


def _cmd_benchmark(args: argparse.Namespace) -> int:
    try:
        if args.width < 2:
            raise MalformedRoutine("bad-width", "benchmark needs width >= 2")
        scenarios = []
        for variant, reference in (
            ("correct", "true"),
            ("missing_carry", "true"),
            ("interleaved", "true"),
            ("correct", "no_reduction"),
        ):
            scenarios.append(
                _benchmark_one(
                    args.width, variant, reference, args.seed,
                    args.random_cases, args.repeats,
                )
            )
    except Refusal as exc:
        print(json.dumps({"schema": SCHEMA, "refused": True, "reason": exc.reason, "detail": exc.detail}, sort_keys=True, indent=2))
        return 2
    print(
        json.dumps(
            {
                "schema": SCHEMA,
                "tool": "tools/concrete_counterexample.py",
                "repeats": args.repeats,
                "scenarios": scenarios,
            },
            sort_keys=True,
            indent=2,
        )
    )
    return 0


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="command", required=True)

    def add_common(p: argparse.ArgumentParser) -> None:
        p.add_argument("--width", type=int, default=2)
        p.add_argument("--seed", type=int, default=11609)
        p.add_argument("--random-cases", type=int, default=32)

    demo = sub.add_parser("demo", help="run mutant/correct/refusal demo")
    add_common(demo)
    demo.set_defaults(func=_cmd_demo)

    search = sub.add_parser("search", help="search one task for a counterexample")
    add_common(search)
    search.add_argument("--variant", default="correct", choices=("correct", "missing_carry", "interleaved"))
    search.add_argument("--reference", default="true", choices=("true", "no_reduction"))
    search.add_argument("--name", default=None)
    search.add_argument("--alias-modes", default=None)
    search.add_argument("--max-cases", type=int, default=None)
    search.add_argument("--no-minimize", action="store_true")
    search.add_argument("--max-minimize-trials", type=int, default=512)
    search.set_defaults(func=_cmd_search)

    benchmark = sub.add_parser("benchmark", help="measure repeated counterexample-search timings")
    add_common(benchmark)
    benchmark.add_argument("--repeats", type=int, default=100)
    benchmark.set_defaults(func=_cmd_benchmark)
    return parser


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    return int(args.func(args))


if __name__ == "__main__":
    sys.exit(main())
