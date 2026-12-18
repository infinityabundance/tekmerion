#!/usr/bin/env python3
"""General multiplication/squaring lattice recognition (T11.116.21 / XCII.742).

This is a standalone, offline prototype.  It reads ONLY decoded instruction
streams parsed from committed development-corpus assembly fixtures (or a small
typed decoded-instruction text/JSON form); it never opens a human-proof path,
never invokes the kernel, emitter or a proof checker, and makes no coverage,
reserve, admission or kernel-speed claim.

What it recognises
------------------
Given a decoded instruction sequence with explicit operand/effect semantics it
recovers the *product lattice* independently of register allocation and
instruction scheduling:

* schoolbook (row-major), Comba (diagonal-major), interleaved (mixed order,
  per-term carry propagation) and independent-carry (disjoint partial
  accumulators merged only after the last product) schedules;
* rectangular ``A x B`` lattices (including truncated/addend contexts such as
  the private ``madd`` and ``montmul`` dev-corpus routines, where the product
  phase is separated structurally from later non-product phases);
* squaring lattices represented as diagonal terms (weight 1) plus doubled
  cross terms (weight 2), accepting either one product per unordered cross
  pair that is doubled in the accumulation or two directed products;
* a certified Karatsuba-style decomposition/recomposition for a generic
  limb-width/split.

The recogniser never branches on a task id, routine symbol, fixture filename,
comment, or machine register name.  Registers are SSA-versioned opaque tokens;
input families are identified only from load/store address roles and limb
offsets, and positions are propagated from multiplication operand indices and
carry dataflow.

Typed refusals
--------------
Malformed instructions, unsupported mnemonics, unaligned limb accesses,
non-pointer memory bases, incomplete/duplicate/unexpected lattice terms,
partial product words, mixed families, non-contiguous limb indices, position
conflicts and numeric-equivalence failures are refused with a typed code.

Usage
-----
    python3 tools/product_lattice.py recognize PATH
    python3 tools/product_lattice.py --write-results PATH
    python3 tools/product_lattice.py --check
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from collections import Counter, defaultdict
from dataclasses import dataclass, field
from pathlib import Path
from typing import Callable, Dict, Iterable, List, Optional, Sequence, Tuple

ROOT_DEFAULT = Path(__file__).resolve().parent.parent
SCHEMA = "tekmerion.product-lattice/v1"
TASK = "T11.116.21"
RECEIPT_ID = "XCII.742"
DEFAULT_RESULTS = Path("research/receipts/xcii742-product-lattice-results.json")
DEFAULT_FIXTURE_ROOT = Path("research/dev-corpus/product-lattice")

MASK64 = (1 << 64) - 1
BASE = 1 << 64


class Refusal(Exception):
    """A typed recognition refusal."""

    def __init__(self, code: str, detail: object = None):
        super().__init__(code)
        self.code = code
        self.detail = detail

    def as_dict(self) -> dict:
        out = {"code": self.code}
        if self.detail is not None:
            out["detail"] = self.detail
        return out


# ---------------------------------------------------------------------------
# Input guard: no human-proof or benchmark-proof files are ever opened.
# ---------------------------------------------------------------------------

_FORBIDDEN_PARTS = (
    (".bench", "s2n-bignum"),
    (".bench", "ml_files"),
    (".bench", "toplevel-thms"),
)


def guard_path(path: Path) -> None:
    """Fail closed on human-proof paths and HOL/ml files."""
    text = path.as_posix()
    if path.suffix == ".ml":
        raise Refusal("ForbiddenInputPath", {"reason": "ml_file"})
    parts = set(path.resolve().parts)
    if ".bench" in parts and (
        "ml_files" in parts
        or "toplevel-thms" in parts
        or ("s2n-bignum" in parts and "proofs" in parts)
    ):
        raise Refusal("ForbiddenInputPath", {"reason": "human_proof_path"})
    if "/proofs/" in text or text.endswith("/proofs"):
        raise Refusal("ForbiddenInputPath", {"reason": "proofs_directory"})


# ---------------------------------------------------------------------------
# Typed decoded instruction/effect IR
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class MemRef:
    base: str
    offset: int
    width: int = 8


@dataclass(frozen=True)
class Operand:
    kind: str  # "reg" | "imm" | "mem"
    name: Optional[str] = None
    value: Optional[int] = None
    mem: Optional[MemRef] = None


@dataclass(frozen=True)
class Op:
    index: int
    arch: str
    mnemonic: str
    raw: str
    kind: str
    dst: Optional[str] = None
    dst2: Optional[str] = None
    a: Optional[Operand] = None
    b: Optional[Operand] = None
    src: Optional[Operand] = None
    mem: Optional[MemRef] = None
    imm: Optional[int] = None
    with_carry: bool = False
    sets_flags: bool = False


def _strip_comment(line: str) -> str:
    for marker in ("//", ";"):
        idx = line.find(marker)
        if idx >= 0:
            line = line[:idx]
    return line.strip()


def _split_operands(text: str) -> List[str]:
    out: List[str] = []
    buf: List[str] = []
    depth = 0
    for ch in text:
        if ch == "[":
            depth += 1
        elif ch == "]":
            depth -= 1
        if ch == "," and depth == 0:
            item = "".join(buf).strip()
            if item:
                out.append(item)
            buf = []
        else:
            buf.append(ch)
    item = "".join(buf).strip()
    if item:
        out.append(item)
    return out


def _parse_int(text: str) -> int:
    t = text.strip().lower()
    if t.startswith("#"):
        t = t[1:].strip()
    if t.endswith("u"):
        t = t[:-1]
    sign = 1
    if t.startswith("-"):
        sign = -1
        t = t[1:].strip()
    elif t.startswith("+"):
        t = t[1:].strip()
    value = int(t, 0)
    return sign * value


_ARM_REG = re.compile(r"^[xw]\d+$")
_X86_REG = re.compile(
    r"^(?:r(?:ax|bx|cx|dx|si|di|bp|sp)|r\d+|e(?:ax|bx|cx|dx|si|di|bp|sp)|"
    r"[abcd]x|[sd]il|[sb]pl)$"
)


def _arm_operand(token: str, index: int, raw: str) -> Operand:
    t = token.strip()
    if t.startswith("["):
        m = re.match(r"^\[([A-Za-z0-9_]+)(?:\s*,\s*#?([^\]]+))?\]$", t)
        if not m:
            raise Refusal("MalformedInstruction", {"index": index, "raw": raw})
        base = m.group(1)
        offset = _parse_int(m.group(2)) if m.group(2) else 0
        return Operand(kind="mem", mem=MemRef(base=base, offset=offset))
    if t.startswith("#"):
        try:
            return Operand(kind="imm", value=_parse_int(t))
        except ValueError:
            raise Refusal("MalformedInstruction", {"index": index, "raw": raw})
    if t == "xzr" or t == "wzr":
        return Operand(kind="imm", value=0)
    if _ARM_REG.match(t):
        return Operand(kind="reg", name=t)
    try:
        return Operand(kind="imm", value=_parse_int(t))
    except ValueError:
        return Operand(kind="reg", name=t)


def _x86_operand(token: str, index: int, raw: str) -> Operand:
    t = token.strip()
    if t.startswith("["):
        m = re.match(
            r"^\[([A-Za-z0-9_]+)(?:\s*([+-])\s*(0x[0-9a-fA-F]+|\d+))?\]$", t
        )
        if not m:
            raise Refusal("MalformedInstruction", {"index": index, "raw": raw})
        base = m.group(1)
        offset = 0
        if m.group(3):
            offset = int(m.group(3), 0)
            if m.group(2) == "-":
                offset = -offset
        return Operand(kind="mem", mem=MemRef(base=base, offset=offset))
    low = t.lower()
    if _X86_REG.match(low):
        return Operand(kind="reg", name=low)
    try:
        return Operand(kind="imm", value=_parse_int(t))
    except ValueError:
        return Operand(kind="reg", name=low)


def detect_arch(text: str) -> str:
    if ".intel_syntax" in text:
        return "x86_64"
    if re.search(r"\b(?:rax|rdi|rsi|rdx|rcx|r8|r9|r10)\b", text):
        return "x86_64"
    return "arm64"


def decode_arm_line(line: str, index: int, raw: str) -> List[Op]:
    text = _strip_comment(line)
    if not text or text.startswith(".") or text.endswith(":"):
        return []
    bits = text.split(None, 1)
    mn = bits[0].lower()
    rest = bits[1] if len(bits) > 1 else ""
    toks = _split_operands(rest)

    def need(count: int, exact: bool = True) -> None:
        if (exact and len(toks) != count) or (not exact and len(toks) < count):
            raise Refusal(
                "MalformedInstruction",
                {"index": index, "mnemonic": mn, "operands": len(toks)},
            )

    if mn in ("ldr", "str"):
        need(2)
        reg_tok = toks[0].strip()
        mem_op = _arm_operand(toks[1], index, raw)
        if mem_op.kind != "mem" or mem_op.mem is None:
            raise Refusal("MalformedInstruction", {"index": index, "raw": raw})
        reg_op = _arm_operand(reg_tok, index, raw)
        if reg_op.kind != "reg":
            raise Refusal("MalformedInstruction", {"index": index, "raw": raw})
        if mn == "ldr":
            return [
                Op(
                    index=index,
                    arch="arm64",
                    mnemonic=mn,
                    raw=raw,
                    kind="load",
                    dst=reg_op.name,
                    mem=mem_op.mem,
                )
            ]
        return [
            Op(
                index=index,
                arch="arm64",
                mnemonic=mn,
                raw=raw,
                kind="store",
                src=reg_op,
                mem=mem_op.mem,
            )
        ]

    if mn == "stp":
        need(3)
        r1 = _arm_operand(toks[0], index, raw)
        r2 = _arm_operand(toks[1], index, raw)
        mem_op = _arm_operand(toks[2], index, raw)
        if (
            r1.kind != "reg"
            or r2.kind != "reg"
            or mem_op.kind != "mem"
            or mem_op.mem is None
        ):
            raise Refusal("MalformedInstruction", {"index": index, "raw": raw})
        m = mem_op.mem
        return [
            Op(
                index=index,
                arch="arm64",
                mnemonic=mn,
                raw=raw,
                kind="store",
                src=r1,
                mem=MemRef(base=m.base, offset=m.offset),
            ),
            Op(
                index=index,
                arch="arm64",
                mnemonic=mn,
                raw=raw,
                kind="store",
                src=r2,
                mem=MemRef(base=m.base, offset=m.offset + 8),
            ),
        ]

    if mn == "mov":
        need(2)
        dst = _arm_operand(toks[0], index, raw)
        src = _arm_operand(toks[1], index, raw)
        if dst.kind != "reg":
            raise Refusal("MalformedInstruction", {"index": index, "raw": raw})
        if src.kind == "imm":
            return [
                Op(
                    index=index,
                    arch="arm64",
                    mnemonic=mn,
                    raw=raw,
                    kind="const",
                    dst=dst.name,
                    imm=src.value or 0,
                )
            ]
        return [
            Op(
                index=index,
                arch="arm64",
                mnemonic=mn,
                raw=raw,
                kind="move",
                dst=dst.name,
                src=src,
            )
        ]

    if mn in ("movz", "movk"):
        need(2, exact=False)
        dst = _arm_operand(toks[0], index, raw)
        imm = _arm_operand(toks[1], index, raw)
        if dst.kind != "reg" or imm.kind != "imm":
            raise Refusal("MalformedInstruction", {"index": index, "raw": raw})
        return [
            Op(
                index=index,
                arch="arm64",
                mnemonic=mn,
                raw=raw,
                kind="const_build",
                dst=dst.name,
                imm=imm.value or 0,
            )
        ]

    if mn in ("mul", "umulh"):
        need(3)
        dst = _arm_operand(toks[0], index, raw)
        a = _arm_operand(toks[1], index, raw)
        b = _arm_operand(toks[2], index, raw)
        if dst.kind != "reg" or a.kind != "reg" or b.kind != "reg":
            raise Refusal("MalformedInstruction", {"index": index, "raw": raw})
        return [
            Op(
                index=index,
                arch="arm64",
                mnemonic=mn,
                raw=raw,
                kind="mul_lo" if mn == "mul" else "mul_hi",
                dst=dst.name,
                a=a,
                b=b,
            )
        ]

    if mn in ("adds", "adcs", "adc", "add"):
        need(3)
        dst = _arm_operand(toks[0], index, raw)
        a = _arm_operand(toks[1], index, raw)
        b = _arm_operand(toks[2], index, raw)
        if dst.kind != "reg":
            raise Refusal("MalformedInstruction", {"index": index, "raw": raw})
        return [
            Op(
                index=index,
                arch="arm64",
                mnemonic=mn,
                raw=raw,
                kind="add",
                dst=dst.name,
                a=a,
                b=b,
                with_carry=mn in ("adcs", "adc"),
                sets_flags=mn in ("adds", "adcs"),
            )
        ]

    if mn in ("subs", "sbcs", "sbc", "sub"):
        need(3)
        dst = _arm_operand(toks[0], index, raw)
        a = _arm_operand(toks[1], index, raw)
        b = _arm_operand(toks[2], index, raw)
        if dst.kind != "reg":
            raise Refusal("MalformedInstruction", {"index": index, "raw": raw})
        return [
            Op(
                index=index,
                arch="arm64",
                mnemonic=mn,
                raw=raw,
                kind="sub",
                dst=dst.name,
                a=a,
                b=b,
                with_carry=mn in ("sbcs", "sbc"),
                sets_flags=mn in ("subs", "sbcs"),
            )
        ]

    if mn in ("and", "bic", "orr"):
        need(3)
        dst = _arm_operand(toks[0], index, raw)
        a = _arm_operand(toks[1], index, raw)
        b = _arm_operand(toks[2], index, raw)
        if dst.kind != "reg":
            raise Refusal("MalformedInstruction", {"index": index, "raw": raw})
        return [
            Op(
                index=index,
                arch="arm64",
                mnemonic=mn,
                raw=raw,
                kind="logic",
                dst=dst.name,
                a=a,
                b=b,
            )
        ]

    if mn in ("ret", "nop"):
        return [
            Op(index=index, arch="arm64", mnemonic=mn, raw=raw, kind="nop")
        ]

    raise Refusal("UnsupportedMnemonic", {"index": index, "mnemonic": mn})


def decode_x86_line(line: str, index: int, raw: str) -> List[Op]:
    text = _strip_comment(line)
    if not text or text.startswith(".") or text.endswith(":"):
        return []
    bits = text.split(None, 1)
    mn = bits[0].lower()
    rest = bits[1] if len(bits) > 1 else ""
    toks = _split_operands(rest)

    def need(count: int) -> None:
        if len(toks) != count:
            raise Refusal(
                "MalformedInstruction",
                {"index": index, "mnemonic": mn, "operands": len(toks)},
            )

    if mn in ("ret", "endbr64", "nop"):
        return [Op(index=index, arch="x86_64", mnemonic=mn, raw=raw, kind="nop")]

    if mn == "mov":
        need(2)
        dst = _x86_operand(toks[0], index, raw)
        src = _x86_operand(toks[1], index, raw)
        if dst.kind == "mem":
            if src.kind != "reg":
                raise Refusal("MalformedInstruction", {"index": index, "raw": raw})
            return [
                Op(
                    index=index,
                    arch="x86_64",
                    mnemonic=mn,
                    raw=raw,
                    kind="store",
                    src=src,
                    mem=dst.mem,
                )
            ]
        if dst.kind != "reg":
            raise Refusal("MalformedInstruction", {"index": index, "raw": raw})
        if src.kind == "mem":
            return [
                Op(
                    index=index,
                    arch="x86_64",
                    mnemonic=mn,
                    raw=raw,
                    kind="load",
                    dst=dst.name,
                    mem=src.mem,
                )
            ]
        if src.kind == "imm":
            return [
                Op(
                    index=index,
                    arch="x86_64",
                    mnemonic=mn,
                    raw=raw,
                    kind="const",
                    dst=dst.name,
                    imm=src.value or 0,
                )
            ]
        return [
            Op(
                index=index,
                arch="x86_64",
                mnemonic=mn,
                raw=raw,
                kind="move",
                dst=dst.name,
                src=src,
            )
        ]

    if mn == "mul":
        need(1)
        src = _x86_operand(toks[0], index, raw)
        if src.kind != "reg":
            raise Refusal("MalformedInstruction", {"index": index, "raw": raw})
        return [
            Op(
                index=index,
                arch="x86_64",
                mnemonic=mn,
                raw=raw,
                kind="mul128",
                dst="rax",
                dst2="rdx",
                a=Operand(kind="reg", name="rax"),
                b=src,
            )
        ]

    if mn in ("add", "adc", "sub", "sbb"):
        need(2)
        dst = _x86_operand(toks[0], index, raw)
        src = _x86_operand(toks[1], index, raw)
        if dst.kind != "reg":
            raise Refusal("MalformedInstruction", {"index": index, "raw": raw})
        return [
            Op(
                index=index,
                arch="x86_64",
                mnemonic=mn,
                raw=raw,
                kind="add" if mn in ("add", "adc") else "sub",
                dst=dst.name,
                a=Operand(kind="reg", name=dst.name),
                b=src,
                with_carry=mn in ("adc", "sbb"),
                sets_flags=True,
            )
        ]

    if mn == "xor":
        need(2)
        dst = _x86_operand(toks[0], index, raw)
        src = _x86_operand(toks[1], index, raw)
        if (
            dst.kind == "reg"
            and src.kind == "reg"
            and dst.name == src.name
        ):
            return [
                Op(
                    index=index,
                    arch="x86_64",
                    mnemonic=mn,
                    raw=raw,
                    kind="const",
                    dst=dst.name,
                    imm=0,
                )
            ]
        raise Refusal("UnsupportedMnemonic", {"index": index, "mnemonic": mn})

    raise Refusal("UnsupportedMnemonic", {"index": index, "mnemonic": mn})


@dataclass
class DecodedProgram:
    source: str
    arch: str
    instructions: int
    ops: List[Op]


def decode_text(text: str, source: str) -> DecodedProgram:
    arch = detect_arch(text)
    ops: List[Op] = []
    decoded_lines = 0
    for line_index, line in enumerate(text.splitlines()):
        result = (
            decode_arm_line(line, line_index, line)
            if arch == "arm64"
            else decode_x86_line(line, line_index, line)
        )
        if result:
            decoded_lines += 1
            ops.extend(result)
    if not ops:
        raise Refusal("EmptyProgram", {"source": source})
    return DecodedProgram(
        source=source, arch=arch, instructions=decoded_lines, ops=ops
    )


def decode_file(path: Path) -> DecodedProgram:
    guard_path(path)
    text = path.read_text(encoding="utf-8")
    return decode_text(text, str(path))


# ---------------------------------------------------------------------------
# Symbolic positional analysis
# ---------------------------------------------------------------------------


@dataclass
class Sym:
    node: int
    kind: str  # zero, const, arg, limb, product, expr, carry, opaque
    origin: Optional[str] = None
    family: Optional[str] = None
    index: Optional[int] = None
    position: Optional[int] = None
    event: Optional[int] = None
    part: Optional[str] = None
    tokens: frozenset = frozenset()
    pure: bool = True
    concrete: int = 0


@dataclass
class ProductEvent:
    event_id: int
    order: int
    first_index: int
    factors: Tuple[Tuple[str, int], Tuple[str, int]]
    has_lo: bool = False
    has_hi: bool = False
    lo_node: Optional[int] = None
    hi_node: Optional[int] = None


@dataclass
class StoreRecord:
    family: str
    index: int
    node: int
    sym: Sym


@dataclass
class PassResult:
    events: List[ProductEvent]
    non_lattice_multiplies: List[dict]
    families_loaded: Dict[str, set]
    families_stored: Dict[str, set]
    stores: List[StoreRecord]
    pure_sinks: Dict[int, Sym]
    concrete_values: Dict[int, int]
    position_conflicts: List[dict]
    limb_add_use: set
    early_pure_tokens: List[Tuple[int, frozenset]] = field(default_factory=list)


class Pass:
    def __init__(
        self,
        program: DecodedProgram,
        limb_value: Callable[[str, int], int],
    ):
        self.program = program
        self.limb_value = limb_value
        self.next_node = 0
        self.regs: Dict[str, Sym] = {}
        self.cf: Optional[Sym] = None
        self.events: List[ProductEvent] = []
        self.pending: Dict[
            Tuple[Tuple[str, int], Tuple[str, int]], List[ProductEvent]
        ] = defaultdict(list)
        self.non_lattice_multiplies: List[dict] = []
        self.families_loaded: Dict[str, set] = defaultdict(set)
        self.families_stored: Dict[str, set] = defaultdict(set)
        self.stores: List[StoreRecord] = []
        self.pure_by_pos: Dict[int, Sym] = {}
        self.concrete_values: Dict[int, int] = {}
        self.position_conflicts: List[dict] = []
        self.limb_add_use: set = set()
        self.current_index: int = -1
        self.early_pure_tokens: List[Tuple[int, frozenset]] = []

    def new_sym(self, **kwargs) -> Sym:
        node = self.next_node
        self.next_node += 1
        if "tokens" in kwargs:
            kwargs["tokens"] = frozenset(kwargs["tokens"])
        sym = Sym(node=node, **kwargs)
        self.concrete_values[node] = sym.concrete
        if (
            sym.pure
            and sym.position is not None
            and sym.tokens
            and sym.kind != "carry"
        ):
            self.pure_by_pos[sym.position] = sym
        if (
            sym.pure
            and sym.position is not None
            and sym.tokens
            and len(sym.tokens) >= 2
            and sym.kind != "carry"
            and self.current_index >= 0
        ):
            self.early_pure_tokens.append((self.current_index, sym.tokens))
        return sym

    def reg_sym(self, name: str) -> Sym:
        if name in self.regs:
            return self.regs[name]
        sym = self.new_sym(kind="arg", origin=name, concrete=0)
        self.regs[name] = sym
        return sym

    def operand_sym(self, op: Operand) -> Sym:
        if op.kind == "reg":
            assert op.name is not None
            return self.reg_sym(op.name)
        if op.kind == "imm":
            value = (op.value or 0) & MASK64
            return self.new_sym(
                kind="zero" if value == 0 else "const",
                concrete=value,
                pure=(value == 0),
            )
        raise Refusal("MalformedInstruction", {"reason": "non_register_operand"})

    def pointer_family(self, base: str) -> str:
        sym = self.reg_sym(base)
        if sym.kind == "arg" and sym.origin is not None:
            return sym.origin
        if sym.kind == "move" and sym.origin is not None:
            return sym.origin
        raise Refusal("NonPointerBase", {"reason": "base_is_not_pointer"})

    def factor_of(self, sym: Sym) -> Optional[Tuple[str, int]]:
        if sym.kind == "limb" and sym.family is not None and sym.index is not None:
            return (sym.family, sym.index)
        return None

    def _event_key(
        self, fa: Tuple[str, int], fb: Tuple[str, int]
    ) -> Tuple[Tuple[str, int], Tuple[str, int]]:
        return (fa, fb) if fa <= fb else (fb, fa)

    def _attach_product(
        self,
        sym_a: Sym,
        sym_b: Sym,
        op: Op,
        part: str,
        dst: str,
    ) -> Sym:
        fa = self.factor_of(sym_a)
        fb = self.factor_of(sym_b)
        if fa is None or fb is None:
            detail = {
                "index": op.index,
                "part": part,
                "operand_kinds": sorted([sym_a.kind, sym_b.kind]),
            }
            self.non_lattice_multiplies.append(detail)
            val = 0
            if part == "lo":
                val = (sym_a.concrete * sym_b.concrete) & MASK64
            else:
                val = (sym_a.concrete * sym_b.concrete) >> 64
            out = self.new_sym(
                kind="opaque",
                concrete=val,
                pure=False,
                tokens=sym_a.tokens | sym_b.tokens,
            )
            self.regs[dst] = out
            return out

        key = self._event_key(fa, fb)
        event: Optional[ProductEvent] = None
        for cand in self.pending[key]:
            if part == "lo" and not cand.has_lo:
                event = cand
                break
            if part == "hi" and not cand.has_hi:
                event = cand
                break
        if event is None:
            event = ProductEvent(
                event_id=len(self.events),
                order=len(self.events),
                first_index=op.index,
                factors=(fa, fb),
            )
            self.events.append(event)
            self.pending[key].append(event)

        if part == "lo":
            event.has_lo = True
            position = fa[1] + fb[1]
            concrete = (sym_a.concrete * sym_b.concrete) & MASK64
        else:
            event.has_hi = True
            position = fa[1] + fb[1] + 1
            concrete = (sym_a.concrete * sym_b.concrete) >> 64
        out = self.new_sym(
            kind="product",
            position=position,
            event=event.event_id,
            part=part,
            tokens={event.event_id},
            pure=True,
            concrete=concrete,
        )
        if part == "lo":
            event.lo_node = out.node
        else:
            event.hi_node = out.node
        self.regs[dst] = out
        return out

    def _add_or_sub(self, op: Op) -> None:
        assert op.dst is not None and op.a is not None and op.b is not None
        a = self.operand_sym(op.a)
        b = self.operand_sym(op.b)
        carry = self.cf if op.with_carry else None
        if op.with_carry and carry is None:
            raise Refusal("MalformedInstruction", {"reason": "missing_carry_flag"})

        va = a.concrete
        vb = b.concrete
        vc = 1 if (op.with_carry and carry is not None and carry.concrete & 1) else 0
        if op.kind == "add":
            total = va + vb + vc
            result_val = total & MASK64
            carry_val = 1 if total >= BASE else 0
        else:
            total = va - vb - vc
            result_val = total & MASK64
            carry_val = 1 if total < 0 else 0

        positions = set()
        for s in (a, b):
            if s.position is not None and s.kind not in ("zero", "const"):
                positions.add(s.position)
        if op.with_carry and carry is not None and carry.position is not None:
            positions.add(carry.position)

        tokens = a.tokens | b.tokens
        if op.with_carry and carry is not None:
            tokens = tokens | carry.tokens
        pure = a.pure and b.pure and (
            not op.with_carry or carry is None or carry.pure
        )
        result_pos: Optional[int] = None
        if len(positions) > 1:
            detail = {
                "index": op.index,
                "positions": sorted(positions),
                "pure_phase": bool(pure and tokens),
            }
            self.position_conflicts.append(detail)
            pure = False
        elif len(positions) == 1:
            result_pos = next(iter(positions))

        if result_pos is not None and (a.kind == "limb" or b.kind == "limb"):
            for s in (a, b):
                if s.kind == "limb" and s.family is not None and s.index is not None:
                    self.limb_add_use.add((s.family, s.index))

        kind = "expr"
        if not tokens and not pure:
            kind = "opaque"
        elif not tokens and pure and result_pos is None:
            kind = "opaque"
        elif result_pos is None and not pure:
            kind = "opaque"

        out = self.new_sym(
            kind=kind,
            position=result_pos,
            tokens=tokens,
            pure=pure,
            concrete=result_val,
        )
        self.regs[op.dst] = out

        if op.sets_flags:
            carry_pos = result_pos + 1 if result_pos is not None else None
            self.cf = self.new_sym(
                kind="carry",
                position=carry_pos,
                tokens=tokens,
                pure=pure,
                concrete=carry_val,
            )

    def run(self) -> PassResult:
        for op in self.program.ops:
            self.current_index = op.index
            self._run_op(op)
        return PassResult(
            events=self.events,
            non_lattice_multiplies=self.non_lattice_multiplies,
            families_loaded=dict(self.families_loaded),
            families_stored=dict(self.families_stored),
            stores=self.stores,
            pure_sinks=dict(self.pure_by_pos),
            concrete_values=dict(self.concrete_values),
            position_conflicts=self.position_conflicts,
            limb_add_use=set(self.limb_add_use),
            early_pure_tokens=list(self.early_pure_tokens),
        )

    def _run_op(self, op: Op) -> None:
        if op.kind == "load":
            assert op.dst is not None and op.mem is not None
            if op.mem.offset < 0 or op.mem.offset % 8 != 0:
                raise Refusal(
                    "UnalignedLimbAccess",
                    {"index": op.index, "offset": op.mem.offset},
                )
            family = self.pointer_family(op.mem.base)
            idx = op.mem.offset // 8
            self.families_loaded[family].add(idx)
            value = self.limb_value(family, idx) & MASK64
            self.regs[op.dst] = self.new_sym(
                kind="limb",
                family=family,
                index=idx,
                position=idx,
                concrete=value,
                pure=True,
            )
        elif op.kind == "store":
            assert op.src is not None and op.mem is not None
            if op.mem.offset < 0 or op.mem.offset % 8 != 0:
                raise Refusal(
                    "UnalignedLimbAccess",
                    {"index": op.index, "offset": op.mem.offset},
                )
            family = self.pointer_family(op.mem.base)
            idx = op.mem.offset // 8
            sym = self.operand_sym(op.src)
            self.families_stored[family].add(idx)
            self.stores.append(
                StoreRecord(family=family, index=idx, node=sym.node, sym=sym)
            )
        elif op.kind == "move":
            assert op.dst is not None and op.src is not None
            src = self.operand_sym(op.src)
            origin = src.origin if src.kind in ("arg", "move") else None
            self.regs[op.dst] = self.new_sym(
                kind="move" if origin is not None else src.kind,
                origin=origin,
                family=src.family,
                index=src.index,
                position=src.position,
                event=src.event,
                part=src.part,
                tokens=src.tokens,
                pure=src.pure,
                concrete=src.concrete,
            )
        elif op.kind == "const":
            assert op.dst is not None
            val = (op.imm or 0) & MASK64
            self.regs[op.dst] = self.new_sym(
                kind="zero" if val == 0 else "const",
                concrete=val,
                pure=(val == 0),
            )
        elif op.kind == "const_build":
            assert op.dst is not None
            prev = self.regs.get(op.dst)
            val = (
                (prev.concrete if prev else 0) | ((op.imm or 0) & MASK64)
            ) & MASK64
            self.regs[op.dst] = self.new_sym(
                kind="zero" if val == 0 else "const",
                concrete=val,
                pure=(val == 0),
            )
        elif op.kind in ("mul_lo", "mul_hi"):
            assert op.dst is not None and op.a is not None and op.b is not None
            sa = self.operand_sym(op.a)
            sb = self.operand_sym(op.b)
            self._attach_product(
                sa, sb, op, "lo" if op.kind == "mul_lo" else "hi", op.dst
            )
        elif op.kind == "mul128":
            assert op.dst is not None and op.dst2 is not None
            assert op.a is not None and op.b is not None
            sa = self.operand_sym(op.a)
            sb = self.operand_sym(op.b)
            self._attach_product(sa, sb, op, "lo", op.dst)
            self._attach_product(sa, sb, op, "hi", op.dst2)
        elif op.kind in ("add", "sub"):
            self._add_or_sub(op)
        elif op.kind == "logic":
            assert op.dst is not None and op.a is not None and op.b is not None
            sa = self.operand_sym(op.a)
            sb = self.operand_sym(op.b)
            self.regs[op.dst] = self.new_sym(
                kind="opaque",
                tokens=sa.tokens | sb.tokens,
                pure=False,
                concrete=0,
            )
        elif op.kind == "nop":
            return
        else:
            raise Refusal("UnsupportedMnemonic", {"index": op.index})


# ---------------------------------------------------------------------------
# Deterministic vectors
# ---------------------------------------------------------------------------


def splitmix64(state: int) -> Tuple[int, int]:
    state = (state + 0x9E3779B97F4A7C15) & MASK64
    z = state
    z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & MASK64
    z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & MASK64
    z = (z ^ (z >> 31)) & MASK64
    return state, z


def deterministic_vectors(n: int, trials: int = 16, seed: int = 0x742) -> List[List[int]]:
    out: List[List[int]] = []
    out.append([0] * n)
    out.append([MASK64] * n)
    out.append([0x5555555555555555 if i % 2 == 0 else 0xAAAAAAAAAAAAAAAA for i in range(n)])
    out.append([0x8000000000000000] * n)
    out.append([(i + 1) for i in range(n)])
    out.append([((i + 1) * 0x0123456789ABCDEF) & MASK64 for i in range(n)])
    state = seed & MASK64
    while len(out) < trials:
        vec = []
        for _ in range(n):
            state, z = splitmix64(state)
            vec.append(z)
        out.append(vec)
    return out[:trials]


# ---------------------------------------------------------------------------
# Product-lattice recognition
# ---------------------------------------------------------------------------


def _contiguous(indices: Iterable[int]) -> Optional[int]:
    s = sorted(set(indices))
    if not s:
        return None
    if s != list(range(len(s))):
        return None
    return len(s)


def _schedule_features(
    events: List[ProductEvent],
    factor_families: List[str],
    kind: str,
    last_product_index: int,
    pass_result: PassResult,
) -> dict:
    if kind == "rectangular":
        fa, fb = sorted(factor_families)
        coords = []
        for ev in events:
            (f1, i1), (f2, i2) = ev.factors
            if f1 == fa and f2 == fb:
                coords.append((i1, i2))
            elif f1 == fb and f2 == fa:
                coords.append((i2, i1))
            else:
                coords.append((i1, i2))
    else:
        coords = []
        for ev in events:
            (_, i1), (_, i2) = ev.factors
            coords.append((i1, i2))

    pair_set = list(coords)

    def runs_for_axis(axis_fixed: int) -> Optional[List[List[int]]]:
        if not coords:
            return None
        varying = 1 - axis_fixed
        runs: List[List[int]] = []
        keys: List[int] = []
        for seq_idx, pair in enumerate(coords):
            key = pair[axis_fixed]
            if not keys or keys[-1] != key:
                keys.append(key)
                runs.append([])
            runs[-1].append(seq_idx)
        for key, run in zip(keys, runs):
            expected = {
                pair[varying] for pair in pair_set if pair[axis_fixed] == key
            }
            got = [coords[i][varying] for i in run]
            if len(got) != len(expected) or set(got) != expected:
                return None
        return runs

    row_runs = runs_for_axis(0)
    if row_runs is None:
        row_runs = runs_for_axis(1)
    row_major = row_runs is not None

    def diagonal_runs() -> Optional[List[List[int]]]:
        if not coords:
            return None
        runs: List[List[int]] = []
        sums: List[int] = []
        for seq_idx, pair in enumerate(coords):
            s = pair[0] + pair[1]
            if not sums or sums[-1] != s:
                sums.append(s)
                runs.append([])
            runs[-1].append(seq_idx)
        if len(sums) != len(set(sums)):
            return None
        if sums != sorted(sums) and sums != sorted(sums, reverse=True):
            return None
        for s, run in zip(sums, runs):
            expected = {pair for pair in pair_set if pair[0] + pair[1] == s}
            got = [coords[i] for i in run]
            if len(got) != len(expected) or set(got) != expected:
                return None
        return runs

    diag_runs = diagonal_runs()
    diagonal_major = diag_runs is not None

    if diagonal_major and not row_major:
        groups = diag_runs
    elif row_major:
        groups = row_runs
    elif diagonal_major:
        groups = diag_runs
    else:
        groups = None

    independent_partials = False
    pre_final_components = 1
    if groups is not None and len(groups) >= 2:
        # Each contiguous schedule group is a natural row/diagonal.  The last
        # group's first instruction is the phase boundary; if no pure value
        # before that boundary contains tokens from two different groups, the
        # groups were accumulated independently and only merged afterwards.
        event_to_group: Dict[int, int] = {}
        for gid, run in enumerate(groups):
            for seq_idx in run:
                event_to_group[seq_idx] = gid
        boundary = min(
            events[seq_idx].first_index for seq_idx in groups[-1]
        )
        cross_group_early = False
        for op_index, tokens in pass_result.early_pure_tokens:
            if op_index >= boundary:
                continue
            gids = {event_to_group[t] for t in tokens if t in event_to_group}
            if len(gids) >= 2:
                cross_group_early = True
                break
        independent_partials = not cross_group_early
        pre_final_components = len(groups) if independent_partials else 1

    if independent_partials:
        schedule_class = "independent_carry"
    elif diagonal_major and not row_major:
        schedule_class = "comba"
    elif row_major and not diagonal_major:
        schedule_class = "schoolbook"
    elif diagonal_major and row_major:
        schedule_class = "comba"
    else:
        schedule_class = "interleaved"

    return {
        "class": schedule_class,
        "features": {
            "row_major": row_major,
            "diagonal_major": diagonal_major,
            "independent_partials": independent_partials,
            "pre_final_merge_components": pre_final_components,
            "schedule_groups": len(groups) if groups is not None else 0,
            "product_order_length": len(coords),
        },
        "product_order": [[i, j] for (i, j) in coords],
    }


def _canonical_signature(
    kind: str,
    sizes: List[int],
    canonical_terms: List[dict],
    addend_indices: Dict[str, List[int]],
) -> dict:
    addends = sorted(
        [{"limbs": len(idx), "indices": sorted(idx)} for idx in addend_indices.values()],
        key=lambda d: (d["limbs"], d["indices"]),
    )
    payload = {
        "schema": SCHEMA,
        "kind": kind,
        "sizes": sorted(sizes),
        "terms": canonical_terms,
        "addends": addends,
    }
    return payload


def _hash_payload(payload: dict) -> str:
    blob = json.dumps(payload, sort_keys=True, separators=(",", ":")).encode()
    return hashlib.sha256(blob).hexdigest()


def recognize_program(program: DecodedProgram) -> dict:
    """Recognise a product lattice or return a typed refusal result."""
    try:
        result = _recognize_program(program)
        result["status"] = "recognized"
        return result
    except Refusal as exc:
        return {
            "status": "refused",
            "refusal": exc.as_dict(),
            "arch": program.arch,
            "instructions_decoded": program.instructions,
        }


def _recognize_program(program: DecodedProgram) -> dict:
    # First pass with zero concrete limb values only to discover structure.
    probe = Pass(program, lambda _f, _i: 0).run()

    # Validate product events.
    if not probe.events:
        raise Refusal(
            "NoLatticeProduct",
            {"non_lattice_multiplies": len(probe.non_lattice_multiplies)},
        )
    for ev in probe.events:
        if not (ev.has_lo and ev.has_hi):
            raise Refusal(
                "PartialProductWord",
                {"event": ev.event_id, "has_lo": ev.has_lo, "has_hi": ev.has_hi},
            )

    # Determine factor families.
    factor_families_set = set()
    for ev in probe.events:
        for fam, _ in ev.factors:
            factor_families_set.add(fam)
    if len(factor_families_set) > 2:
        raise Refusal(
            "MixedFamilies",
            {"factor_families": len(factor_families_set)},
        )
    factor_families = sorted(factor_families_set)

    # Input families are those loaded from memory; output families stored.
    input_families = set(probe.families_loaded.keys()) - set(
        probe.families_stored.keys()
    )
    deleted_output = set(probe.families_loaded.keys()) & set(
        probe.families_stored.keys()
    )
    if deleted_output:
        raise Refusal("InPlaceOrMixedPointer", {"overlap_families": len(deleted_output)})

    if any(f not in input_families for f in factor_families):
        raise Refusal("FactorNotLoadedFromInput", {"count": len(factor_families)})

    factor_indices: Dict[str, List[int]] = {}
    for fam in factor_families:
        idxs = sorted(probe.families_loaded[fam])
        if _contiguous(idxs) is None:
            raise Refusal(
                "NonContiguousFamilyIndices",
                {"role": "factor", "loaded": idxs},
            )
        factor_indices[fam] = idxs

    addend_families = sorted(
        f for f in input_families if f not in factor_families_set
    )
    addend_indices: Dict[str, List[int]] = {}
    for fam in addend_families:
        idxs = sorted(probe.families_loaded[fam])
        if _contiguous(idxs) is None:
            raise Refusal(
                "NonContiguousFamilyIndices",
                {"role": "addend", "loaded": idxs},
            )
        if not any((fam, i) in probe.limb_add_use for i in idxs):
            raise Refusal("UnusedInputFamily", {"role": "addend", "loaded": idxs})
        addend_indices[fam] = idxs

    # Validate term lattice.
    if len(factor_families) == 1:
        fam = factor_families[0]
        n = len(factor_indices[fam])
        if n < 1:
            raise Refusal("NoLatticeProduct", {"reason": "empty_family"})
        counts: Counter = Counter()
        for ev in probe.events:
            (f1, i1), (f2, i2) = ev.factors
            if f1 != fam or f2 != fam:
                raise Refusal("MixedFamilies", {"event": ev.event_id})
            if not (0 <= i1 < n and 0 <= i2 < n):
                raise Refusal("UnexpectedTerm", {"event": ev.event_id})
            key = (min(i1, i2), max(i1, i2))
            counts[key] += 1
        expected_keys = [(i, j) for i in range(n) for j in range(i, n)]
        missing = [list(k) for k in expected_keys if counts.get(k, 0) == 0]
        if missing:
            raise Refusal(
                "IncompleteLattice",
                {"kind": "square", "missing_count": len(missing)},
            )
        diagonal_multiplicity = []
        cross_multiplicity = []
        for (i, j), c in sorted(counts.items()):
            if i == j:
                if c != 1:
                    raise Refusal(
                        "SquareDiagonalMultiplicity",
                        {"pair": [i, j], "count": c},
                    )
                diagonal_multiplicity.append(1)
            else:
                if c not in (1, 2):
                    raise Refusal(
                        "SquareCrossMultiplicity",
                        {"pair": [i, j], "count": c},
                    )
                cross_multiplicity.append(c)
        if cross_multiplicity and len(set(cross_multiplicity)) > 1:
            raise Refusal(
                "SquareCrossMultiplicity",
                {"reason": "mixed_count", "counts": sorted(set(cross_multiplicity))},
            )
        cross_source = (
            "single_product_doubled"
            if cross_multiplicity and set(cross_multiplicity) == {1}
            else (
                "two_ordered_products"
                if cross_multiplicity and set(cross_multiplicity) == {2}
                else "none"
            )
        )
        kind = "square"
        sizes = [n]
        canonical_terms = []
        for i in range(n):
            canonical_terms.append(
                {"exponent": 2 * i, "factors": [i, i], "weight": 1, "kind": "diagonal"}
            )
        for i in range(n):
            for j in range(i + 1, n):
                canonical_terms.append(
                    {
                        "exponent": i + j,
                        "factors": [i, j],
                        "weight": 2,
                        "kind": "cross",
                    }
                )
        canonical_terms.sort(key=lambda t: (t["exponent"], t["factors"], t["kind"]))
        square_representation = {
            "diagonal_terms": [
                {"exponent": 2 * i, "factors": [i, i], "weight": 1}
                for i in range(n)
            ],
            "doubled_cross_terms": [
                {"exponent": i + j, "factors": [i, j], "weight": 2}
                for i in range(n)
                for j in range(i + 1, n)
            ],
            "cross_source": cross_source,
            "event_pair_counts": {
                f"{i},{j}": counts[(i, j)] for (i, j) in sorted(counts)
            },
        }
    else:
        fa, fb = factor_families
        n_a = len(factor_indices[fa])
        n_b = len(factor_indices[fb])
        seen: Counter = Counter()
        for ev in probe.events:
            (f1, i1), (f2, i2) = ev.factors
            if {f1, f2} != {fa, fb}:
                raise Refusal("MixedFamilies", {"event": ev.event_id})
            if f1 == fa:
                key = (i1, i2)
            else:
                key = (i2, i1)
            if not (0 <= key[0] < n_a and 0 <= key[1] < n_b):
                raise Refusal("UnexpectedTerm", {"event": ev.event_id})
            seen[key] += 1
        duplicates = [
            {"pair": list(k), "count": c} for k, c in sorted(seen.items()) if c > 1
        ]
        if duplicates:
            raise Refusal(
                "DuplicateTerm",
                {"duplicate_count": len(duplicates), "first": duplicates[0]},
            )
        expected = {(i, j) for i in range(n_a) for j in range(n_b)}
        missing = sorted(expected - set(seen.keys()))
        if missing:
            raise Refusal(
                "IncompleteLattice",
                {"kind": "rectangular", "missing_count": len(missing)},
            )
        kind = "rectangular"
        # Canonical orientation: sorted sizes (n_low <= n_high).
        if n_a <= n_b:
            sizes = [n_a, n_b]
            terms_pairs = [[i, j] for i in range(n_a) for j in range(n_b)]
        else:
            sizes = [n_b, n_a]
            terms_pairs = [[j, i] for i in range(n_a) for j in range(n_b)]
        terms_pairs.sort(key=lambda p: (p[0] + p[1], p[0], p[1]))
        canonical_terms = [
            {"exponent": i + j, "factors": [i, j], "weight": 1, "kind": "product"}
            for i, j in terms_pairs
        ]
        square_representation = None

    pure_conflicts = [
        c for c in probe.position_conflicts if c.get("pure_phase")
    ]
    if pure_conflicts:
        raise Refusal("PositionConflict", pure_conflicts[0])

    # Position consistency: product events and the final pure sinks.
    width = sum(sizes)
    pure_sinks = probe.pure_sinks
    missing_positions = [p for p in range(width) if p not in pure_sinks]
    if missing_positions:
        raise Refusal(
            "MissingProductAccumulator",
            {"missing_positions": missing_positions},
        )

    # Schedule classification uses the last product instruction index and the
    # early token co-occurrence records from the probe pass.
    last_product_instruction = max(ev.first_index for ev in probe.events)
    schedules = _schedule_features(
        probe.events,
        factor_families,
        kind,
        last_product_instruction,
        probe,
    )

    signature_payload = _canonical_signature(
        kind, sizes, canonical_terms, addend_indices
    )
    signature_sha = _hash_payload(signature_payload)

    # ------------------------------------------------------------------
    # Exact numeric equivalence over deterministic vectors
    # ------------------------------------------------------------------
    trials = 16
    seed = 0x742
    vectors_by_family: Dict[str, List[List[int]]] = {}
    vec_sizes: Dict[str, int] = {}
    for fam in factor_families:
        vec_sizes[fam] = len(factor_indices[fam])
    for fam in addend_families:
        vec_sizes[fam] = len(addend_indices[fam])
    for fam_idx, fam in enumerate(sorted(vec_sizes)):
        n = vec_sizes[fam]
        vectors_by_family[fam] = deterministic_vectors(
            n, trials, seed + 1009 * fam_idx
        )
    # Ensure identical trial count across families.
    passed = 0
    failed = 0
    first_failure: Optional[dict] = None
    output_checked = False
    output_words_checked = 0
    sink_positions = sorted(pure_sinks.keys())
    vector_families = sorted(vec_sizes.keys())

    def limb_provider(trial_idx: int):
        def provider(fam: str, idx: int) -> int:
            vec = vectors_by_family[fam][trial_idx]
            return vec[idx] if 0 <= idx < len(vec) else 0

        return provider

    for trial in range(trials):
        trial_pass = Pass(program, limb_provider(trial)).run()
        # Build integer values for families.
        fam_values: Dict[str, int] = {}
        for fam in vector_families:
            val = 0
            for idx, limb in enumerate(vectors_by_family[fam][trial]):
                val += limb << (64 * idx)
            fam_values[fam] = val

        if kind == "rectangular":
            fa, fb = factor_families
            expected_product = fam_values[fa] * fam_values[fb]
        else:
            fam = factor_families[0]
            expected_product = fam_values[fam] * fam_values[fam]
        expected_addend = sum(
            (fam_values[f] for f in addend_families), 0
        )
        expected_total = expected_product + expected_addend

        # Weighted sum of pure product-phase sinks.
        sink_sum = 0
        for pos, sym in trial_pass.pure_sinks.items():
            if pos >= 0:
                sink_sum += trial_pass.concrete_values[sym.node] << (64 * pos)
        ok = sink_sum == expected_total

        # Check pure stores, if any store carries pure product-phase data.
        trial_output_checked = False
        trial_output_words = 0
        if ok:
            for store in trial_pass.stores:
                if store.sym.pure and store.sym.tokens:
                    trial_output_checked = True
                    trial_output_words += 1
                    want = (expected_total >> (64 * store.index)) & MASK64
                    got = trial_pass.concrete_values[store.node] & MASK64
                    if got != want:
                        ok = False
                        first_failure = {
                            "trial": trial,
                            "store_index": store.index,
                            "got": got,
                            "want": want,
                        }
                        break
        if ok:
            passed += 1
            if trial_output_checked:
                output_checked = True
                output_words_checked = max(output_words_checked, trial_output_words)
        else:
            failed += 1
            if first_failure is None:
                first_failure = {"trial": trial, "kind": "sink_or_output_mismatch"}

    if failed:
        raise Refusal("NumericEquivalenceFailed", first_failure)

    output_family_indices = {
        fam: sorted(idxs) for fam, idxs in probe.families_stored.items()
    }
    refusals_notes = []
    if not output_checked:
        refusals_notes.append(
            "stores are outside the pure product phase (e.g. later reduction); "
            "numeric equivalence verified on the structurally isolated pure sinks"
        )

    return {
        "arch": program.arch,
        "instructions_decoded": program.instructions,
        "ops_decoded": len(program.ops),
        "lattice": {
            "kind": kind,
            "sizes": sizes,
            "term_count": len(canonical_terms),
            "product_event_count": len(probe.events),
            "weighted_term_count": sum(t["weight"] for t in canonical_terms),
            "canonical_terms": canonical_terms,
            "exponents": dict(
                sorted(Counter(t["exponent"] for t in canonical_terms).items())
            ),
            "square_representation": square_representation,
            "addends": [
                {
                    "limbs": len(addend_indices[fam]),
                    "indices": addend_indices[fam],
                }
                for fam in addend_families
            ],
        },
        "schedule": schedules,
        "structure_signature": {
            "sha256": signature_sha,
            "payload": signature_payload,
        },
        "equivalence": {
            "exact_numeric": {
                "vectors": trials,
                "passed": passed,
                "failed": failed,
                "seed": seed,
                "method": "deterministic splitmix64 limbs; exact Python integers",
            },
            "structural": {
                "lattice_complete": True,
                "positions_consistent": not probe.position_conflicts,
                "pure_sink_positions": sink_positions,
                "output_checked": output_checked,
                "output_words_checked": output_words_checked,
            },
            "output_stores": {
                "families": len(output_family_indices),
                "words": sum(len(v) for v in output_family_indices.values()),
            },
        },
        "evidence": {
            "product_events": len(probe.events),
            "non_lattice_multiplies": len(probe.non_lattice_multiplies),
            "loaded_family_limb_counts": sorted(
                len(v) for v in probe.families_loaded.values()
            ),
            "addend_family_count": len(addend_families),
            "position_conflicts": len(probe.position_conflicts),
            "notes": refusals_notes,
        },
    }


# ---------------------------------------------------------------------------
# Karatsuba decomposition / recomposition certification
# ---------------------------------------------------------------------------


def certify_karatsuba(
    width_bits: int, n: int, split: int, trials: int = 16, seed: int = 0x742
) -> dict:
    """Certify a Karatsuba-style split A = A0 + B^split A1."""
    if width_bits <= 0 or width_bits > 64:
        raise Refusal("InvalidWidth", {"width_bits": width_bits})
    if n < 2:
        raise Refusal("InvalidLimbCount", {"n": n})
    if split <= 0 or split >= n:
        raise Refusal("InvalidSplit", {"n": n, "split": split})
    base = 1 << width_bits
    mask = base - 1
    high = n - split
    vectors_lo = deterministic_vectors(split, trials, seed)
    vectors_hi = deterministic_vectors(high, trials, seed + 1)
    passed = 0
    failures: List[dict] = []

    def to_int(vec: List[int]) -> int:
        v = 0
        for i, limb in enumerate(vec):
            lim = limb & mask
            if lim >= base:
                raise Refusal("OperandOutOfRange", {"limb_bits": width_bits})
            v += lim << (width_bits * i)
        return v

    for t in range(trials):
        a0 = to_int(vectors_lo[t])
        a1 = to_int(vectors_hi[t])
        b0 = to_int(vectors_lo[(t + 3) % trials])
        b1 = to_int(vectors_hi[(t + 5) % trials])
        a = a0 + (a1 << (width_bits * split))
        b = b0 + (b1 << (width_bits * split))
        z0 = a0 * b0
        z2 = a1 * b1
        sum_prod = (a0 + a1) * (b0 + b1)
        z1 = sum_prod - z0 - z2
        cross = a0 * b1 + a1 * b0
        recomposed = z0 + (z1 << (width_bits * split)) + (z2 << (2 * width_bits * split))
        exact = a * b
        ok = (
            z1 == cross
            and sum_prod == z0 + z2 + z1
            and recomposed == exact
            and z0 == (a0 * b0)
            and z2 == (a1 * b1)
        )
        if ok:
            passed += 1
        else:
            failures.append({"trial": t})
    if failures:
        raise Refusal("KaratsubaCertificationFailed", failures[0])
    return {
        "width_bits": width_bits,
        "n": n,
        "split": split,
        "low_limbs": split,
        "high_limbs": high,
        "vectors": trials,
        "passed": passed,
        "failed": 0,
        "identities": {
            "decomposition": "A = A0 + B^split * A1",
            "cross_product": "z1 = (A0+A1)(B0+B1) - z0 - z2 = A0*B1 + A1*B0",
            "recomposition": "Z = z0 + B^split * z1 + B^(2*split) * z2",
        },
        "certified": True,
    }


def karatsuba_report() -> dict:
    cases = []
    for width, n, split in ((64, 2, 1), (64, 3, 1), (64, 4, 2), (64, 6, 3), (32, 4, 2)):
        cases.append(certify_karatsuba(width, n, split))
    refusals = []
    for width, n, split in ((0, 2, 1), (65, 2, 1), (64, 1, 1), (64, 2, 0), (64, 2, 2)):
        try:
            certify_karatsuba(width, n, split)
            refusals.append(
                {"width_bits": width, "n": n, "split": split, "status": "unexpected_accept"}
            )
        except Refusal as exc:
            refusals.append(
                {
                    "width_bits": width,
                    "n": n,
                    "split": split,
                    "status": "refused",
                    "refusal": exc.as_dict(),
                }
            )
    return {"cases": cases, "refusals": refusals, "status": "certified"}


# ---------------------------------------------------------------------------
# Fixture report / CLI
# ---------------------------------------------------------------------------


def fixture_paths(root: Path, fixture_root: Path) -> List[Path]:
    paths: List[Path] = []
    base = root / fixture_root
    if base.exists():
        paths.extend(p for p in base.rglob("*.S") if p.is_file())
    # Existing committed private Montgomery dev-corpus product fixtures:
    # madd computes a*b + c (truncated), montmul embeds the full product before
    # its reduction phase.  No benchmark proof file is included.
    mont = root / "research" / "dev-corpus" / "mont"
    if mont.exists():
        for pattern in ("bignum_madd_dev_n*.S", "bignum_montmul_dev_n*.S"):
            paths.extend(p for p in mont.glob(pattern) if p.is_file())
    return sorted(set(paths))


def recognize_file(path: Path) -> dict:
    entry: dict = {"path": None}
    try:
        guard_path(path)
    except Refusal as exc:
        entry.update({"status": "refused", "refusal": exc.as_dict(), "sha256": None})
        return entry
    data = path.read_bytes()
    entry["sha256"] = hashlib.sha256(data).hexdigest()
    try:
        program = decode_file(path)
    except Refusal as exc:
        entry.update(
            {
                "status": "refused",
                "refusal": exc.as_dict(),
                "arch": detect_arch(data.decode("utf-8", errors="replace")),
                "instructions_decoded": None,
            }
        )
        return entry
    result = recognize_program(program)
    entry.update(result)
    entry["arch"] = program.arch
    entry["instructions_decoded"] = program.instructions
    return entry


def build_report(root: Path, fixture_root: Path) -> dict:
    paths = fixture_paths(root, fixture_root)
    records = []
    for path in paths:
        rel = path.relative_to(root).as_posix()
        record = recognize_file(path)
        record["path"] = rel
        records.append(record)
    # Deterministic equivalent groups by structure signature.
    groups: Dict[str, List[str]] = defaultdict(list)
    for rec in records:
        if rec.get("status") == "recognized":
            groups[rec["structure_signature"]["sha256"]].append(rec["path"])
    equivalent_groups = [
        {"signature_sha256": sha, "fixtures": sorted(paths_)}
        for sha, paths_ in sorted(groups.items())
    ]
    summary = {
        "fixtures_total": len(records),
        "recognized": sum(1 for r in records if r.get("status") == "recognized"),
        "refused": sum(1 for r in records if r.get("status") == "refused"),
        "schedules": dict(
            sorted(
                Counter(
                    r["schedule"]["class"]
                    for r in records
                    if r.get("status") == "recognized"
                ).items()
            )
        ),
        "architectures": dict(
            sorted(
                Counter(
                    r.get("arch")
                    for r in records
                    if r.get("status") == "recognized"
                ).items()
            )
        ),
        "lattice_kinds": dict(
            sorted(
                Counter(
                    r["lattice"]["kind"]
                    for r in records
                    if r.get("status") == "recognized"
                ).items()
            )
        ),
        "refusal_codes": dict(
            sorted(
                Counter(
                    r["refusal"]["code"]
                    for r in records
                    if r.get("status") == "refused"
                ).items()
            )
        ),
        "equivalent_groups": len(equivalent_groups),
    }
    return {
        "schema": SCHEMA,
        "task": TASK,
        "receipt": RECEIPT_ID,
        "fixture_root": fixture_root.as_posix(),
        "fixtures": records,
        "equivalent_groups": equivalent_groups,
        "karatsuba": karatsuba_report(),
        "summary": summary,
    }


def _report_bytes(report: dict) -> bytes:
    return (json.dumps(report, sort_keys=True, indent=2) + "\n").encode("utf-8")


def main(argv: Sequence[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--root", default=str(ROOT_DEFAULT))
    ap.add_argument("--fixture-root", default=DEFAULT_FIXTURE_ROOT.as_posix())
    ap.add_argument("--write-results", nargs="?", const=DEFAULT_RESULTS.as_posix())
    ap.add_argument("--check", action="store_true")
    sub = ap.add_subparsers(dest="cmd")
    rec = sub.add_parser("recognize", help="recognize one decoded fixture")
    rec.add_argument("path")
    args = ap.parse_args(argv[1:])
    root = Path(args.root).resolve()
    if args.cmd == "recognize":
        result = recognize_file(Path(args.path))
        print(json.dumps(result, sort_keys=True, indent=2))
        return 0 if result.get("status") == "recognized" else 1
    report = build_report(root, Path(args.fixture_root))
    if args.check:
        target = root / DEFAULT_RESULTS
        if not target.is_file():
            print(f"product_lattice: missing {DEFAULT_RESULTS}", file=sys.stderr)
            return 2
        committed = target.read_bytes()
        generated = _report_bytes(report)
        if committed != generated:
            print(
                "product_lattice: STALE (regenerate with --write-results)",
                file=sys.stderr,
            )
            return 1
        s = report["summary"]
        print(
            "product_lattice: OK "
            f"(fixtures={s['fixtures_total']} recognized={s['recognized']} "
            f"refused={s['refused']} schedules={s['schedules']} "
            f"architectures={s['architectures']} kinds={s['lattice_kinds']})"
        )
        return 0
    if args.write_results:
        target = root / args.write_results
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(_report_bytes(report))
        print(f"product_lattice: wrote {args.write_results}")
        return 0
    print(json.dumps(report, sort_keys=True, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
