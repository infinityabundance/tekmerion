#!/usr/bin/env python3
"""Instruction-effect and unchanged-prefix simulation cache (T11.116.5).

This is an isolated cache layer.  It is not part of the sealed-clean kernel
image and does not change the trusted base, any frozen emitter, the kernel,
the approved prelude/definitions or any verdict path.

What is cached
--------------
1. **Instruction effect** -- decoded once per ``(instruction bytes, arch)`` and
   reused across routines.  The cache key binds the schema version, protocol,
   architecture, exact instruction bytes (SHA-256 + length), and the
   semantics, decoder, environment and algorithm digests.  A changed byte,
   architecture or any invalidated digest is a miss.
2. **Unchanged simulation prefix** -- the effect-level symbolic state after a
   prefix of a routine is stored by ``(prefix bytes, instruction count,
   initial-state digest)`` plus the same architecture/semantics/decoder/
   environment/algorithm digests.  A later routine sharing an unchanged prefix
   (with the same initial state and context) verifies and reuses the cached
   state, then continues with the remaining instructions.  Prefix results are
   verified byte-for-byte equivalent to the uncached path.

Policy, provenance and integrity
--------------------------------
* Every entry is stored as canonical JSON under a task-local namespace
  (``<root>/<mode>/task-<task_id>/entries``).  The namespace carries an
  immutable identity file binding mode, namespace and task id; opening the
  same namespace for another task/mode is refused.
* On load every entry is strictly schema-checked, its ``entry_sha256`` and
  ``payload_sha256`` are recomputed, its key is recomputed from the stored key
  material and matched against the requested key material, and its payload is
  matched against the requested architecture/bytes/context.  Corrupt, tampered,
  non-canonical-key or symlinked entries are refused fail-closed, never
  silently recomputed.
* Entries are immutable: an existing key is never overwritten.  Re-storing
  identical canonical content is idempotent; a different payload for the same
  key is refused (``immutable-entry-conflict``).
* Capabilities and provenance are explicit.  Instruction-effect entries use
  capability ``generic-instruction-effect`` and provenance
  ``approved-decoder``; prefix entries use capability
  ``task-local-prefix-simulation`` and provenance ``task-local-simulation``.
  Prohibited provenance terms (target certificates, obstructions, dev/search
  hints, Mont_help/Dev_moduli/preloaded image references) are refused.
* ``sealed`` mode additionally refuses cross-task/task-specific reuse: an
  entry whose scope task/namespace differs from the current sealed task is
  refused (``sealed-cross-task-reuse``), a non-sealed scope is refused, and
  sharing a namespace across tasks is refused.  Task-local reuse within one
  sealed task remains permitted.  Development/production modes are task-local
  by default too.

Usage
-----
    python3 tools/instruction_sim_cache.py context
    python3 tools/instruction_sim_cache.py measure \
      --objects tests/fixtures/bench/s2n-bignum/arm/generic/bignum_add.o \
                tests/fixtures/bench/s2n-bignum/x86/generic/bignum_add.o \
      --workdir .bench/t1111165/measure --mode development \
      --task-id t11.116.5-measure --passes 2 --out .bench/t1111165/report.json

The measure command decodes real committed ELF objects with ``llvm-objdump``
(including the raw instruction bytes), runs the cached and uncached paths,
checks exact canonical-state equivalence, and reports measured hit/miss and
prefix-reuse rates.  No coverage, admission, soundness or reserve claim is made.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Callable, Iterable, Mapping, Sequence

ROOT_DEFAULT = Path(__file__).resolve().parent.parent
PROTOCOL = "tekmerion-instruction-sim-cache/v1"
SCHEMA_VERSION = 1
KIND_EFFECT = "instruction-effect"
KIND_PREFIX = "prefix-simulation"
CAP_EFFECT = "generic-instruction-effect"
CAP_PREFIX = "task-local-prefix-simulation"
MODES = ("development", "production", "sealed")
SAFE_TOKEN_RE = re.compile(r"^[A-Za-z0-9._-]+$")
HEX64_RE = re.compile(r"^[0-9a-f]{64}$")
PROHIBITED_PROVENANCE_TERMS = (
    "certificate",
    "obstruction",
    "hint",
    "mont_help",
    "dev_moduli",
    "preloaded",
    "target-proof",
    "target_proof",
    "search",
    "answer",
)
MAX_ENTRY_BYTES = 8 * 1024 * 1024


class CacheRefusal(Exception):
    """A cache load/store is refused fail-closed with an explicit reason."""

    def __init__(self, reason: str, detail: str = "") -> None:
        self.reason = reason
        self.detail = detail
        super().__init__(f"{reason}: {detail}" if detail else reason)


class UnsupportedInstruction(ValueError):
    """An instruction mnemonic is not in the conservative effect model."""


def _sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def _sha256_text(text: str) -> str:
    return _sha256_bytes(text.encode("utf-8"))


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def canonical_json(obj: Any) -> str:
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=True)


def _validate_hex64(value: str, label: str) -> str:
    if not isinstance(value, str) or not HEX64_RE.match(value):
        raise ValueError(f"{label} must be a lower-case 64-hex SHA-256 digest")
    return value


def _validate_token(value: str, label: str) -> str:
    if (
        not isinstance(value, str)
        or not value
        or len(value) > 128
        or not SAFE_TOKEN_RE.match(value)
        or value in (".", "..")
    ):
        raise ValueError(f"{label} must be a safe token, got {value!r}")
    return value


def normalize_arch(arch: str) -> str:
    value = (arch or "").strip().lower()
    if value in ("arm", "aarch64", "arm64"):
        return "arm"
    if value in ("x86", "x86_64", "x86-64", "amd64"):
        return "x86"
    raise ValueError(f"unsupported architecture {arch!r}")


@dataclass(frozen=True)
class CacheContext:
    """Digests that fence a cache namespace to one decoder/semantics world."""

    semantics_digest: str
    decoder_digest: str
    environment_digest: str
    algorithm_digest: str

    def __post_init__(self) -> None:
        _validate_hex64(self.semantics_digest, "semantics_digest")
        _validate_hex64(self.decoder_digest, "decoder_digest")
        _validate_hex64(self.environment_digest, "environment_digest")
        _validate_hex64(self.algorithm_digest, "algorithm_digest")

    def as_dict(self) -> dict[str, str]:
        return {
            "semantics_digest": self.semantics_digest,
            "decoder_digest": self.decoder_digest,
            "environment_digest": self.environment_digest,
            "algorithm_digest": self.algorithm_digest,
        }


def default_context(root: Path = ROOT_DEFAULT) -> dict[str, Any]:
    """Compute default context digests from real repository files.

    * semantics: ``src/tools/derive.rs`` (the authoritative instruction-effect
      write-set semantics);
    * decoder: ``src/tools/disasm.rs`` (the decoder/disassembly contract);
    * environment: ``research/sealed/sealed-clean/allowlist.json`` (approved
      machine-semantics/environment allowlist);
    * algorithm: this tool's own source (the cache/simulation algorithm).
    """

    sources = {
        "semantics_digest": "src/tools/derive.rs",
        "decoder_digest": "src/tools/disasm.rs",
        "environment_digest": "research/sealed/sealed-clean/allowlist.json",
        "algorithm_digest": "tools/instruction_sim_cache.py",
    }
    digests: dict[str, str] = {}
    files: dict[str, str] = {}
    for key, rel in sources.items():
        path = root / rel
        if not path.is_file():
            raise FileNotFoundError(f"default context source missing: {path}")
        digests[key] = sha256_file(path)
        files[key] = rel
    return {"context": digests, "sources": files}


def context_from_digests(digests: Mapping[str, str]) -> CacheContext:
    return CacheContext(
        semantics_digest=digests["semantics_digest"],
        decoder_digest=digests["decoder_digest"],
        environment_digest=digests["environment_digest"],
        algorithm_digest=digests["algorithm_digest"],
    )


@dataclass
class CacheStats:
    effect_lookups: int = 0
    effect_hits: int = 0
    effect_misses: int = 0
    effect_decoder_calls: int = 0
    prefix_routine_lookups: int = 0
    prefix_routine_hits: int = 0
    prefix_steps_reused: int = 0
    prefix_bytes_reused: int = 0
    prefix_entries_written: int = 0
    simulated_steps: int = 0
    routines: int = 0

    def snapshot(self) -> dict[str, int]:
        return {
            "effect_lookups": self.effect_lookups,
            "effect_hits": self.effect_hits,
            "effect_misses": self.effect_misses,
            "effect_decoder_calls": self.effect_decoder_calls,
            "prefix_routine_lookups": self.prefix_routine_lookups,
            "prefix_routine_hits": self.prefix_routine_hits,
            "prefix_steps_reused": self.prefix_steps_reused,
            "prefix_bytes_reused": self.prefix_bytes_reused,
            "prefix_entries_written": self.prefix_entries_written,
            "simulated_steps": self.simulated_steps,
            "routines": self.routines,
        }

    @staticmethod
    def delta(before: Mapping[str, int], after: Mapping[str, int]) -> dict[str, int]:
        return {key: int(after[key]) - int(before[key]) for key in after}

    @staticmethod
    def rates(counts: Mapping[str, int]) -> dict[str, Any]:
        lookups = int(counts.get("effect_lookups", 0))
        hits = int(counts.get("effect_hits", 0))
        prefix_lookups = int(counts.get("prefix_routine_lookups", 0))
        prefix_hits = int(counts.get("prefix_routine_hits", 0))
        reused = int(counts.get("prefix_steps_reused", 0))
        simulated = int(counts.get("simulated_steps", 0))
        total_steps = reused + simulated
        return {
            "effect_hit_rate": (round(hits / lookups, 6) if lookups else None),
            "prefix_routine_hit_rate": (
                round(prefix_hits / prefix_lookups, 6) if prefix_lookups else None
            ),
            "prefix_step_reuse_rate": (
                round(reused / total_steps, 6) if total_steps else None
            ),
        }


# ---------------------------------------------------------------------------
# Instruction-effect model (conservative; mirrors src/tools/derive.rs)
# ---------------------------------------------------------------------------

_X86_BASE_MNEMONICS = {
    "add",
    "adc",
    "sub",
    "sbb",
    "and",
    "or",
    "xor",
    "adcx",
    "adox",
    "cmp",
    "test",
    "mov",
    "movzx",
    "movsx",
    "movsxd",
    "lea",
    "neg",
    "inc",
    "dec",
    "not",
    "shl",
    "shr",
    "sar",
    "sal",
    "rol",
    "ror",
    "rcl",
    "rcr",
    "mul",
    "div",
    "idiv",
    "imul",
    "mulx",
    "push",
    "pop",
    "call",
    "ret",
    "jmp",
    "stc",
    "clc",
    "cmc",
    "bt",
    "btr",
    "btc",
    "bts",
    "nop",
    "endbr64",
    "endbr32",
    "hlt",
    "ud2",
    "pause",
    "lfence",
    "sfence",
    "mfence",
    "cdq",
    "cqo",
    "cwd",
    "cdqe",
    "cwde",
    "cbw",
    "syscall",
    "movabs",
}

_X86_WIDTH_SUFFIXED = {
    "add",
    "adc",
    "sub",
    "sbb",
    "cmp",
    "neg",
    "inc",
    "dec",
    "not",
    "test",
    "xor",
    "and",
    "or",
    "shl",
    "shr",
    "sal",
    "sar",
    "rol",
    "ror",
    "mov",
}


def split_operands(text: str) -> list[str]:
    """Split an operand string on commas at bracket/paren depth zero."""

    pieces: list[str] = []
    current: list[str] = []
    depth = 0
    for char in text:
        if char in "([":
            depth += 1
        elif char in ")]":
            depth = max(0, depth - 1)
        if char == "," and depth == 0:
            pieces.append("".join(current).strip())
            current = []
        else:
            current.append(char)
    if current:
        pieces.append("".join(current).strip())
    return [piece for piece in pieces if piece]


def _strip_operand_comments(operands: str, arch: str) -> str:
    if arch == "arm":
        return operands.split("//", 1)[0].strip()
    return operands.split("#", 1)[0].strip()


def _canonical_arm_register(token: str) -> str | None:
    token = token.strip().lower()
    if token in ("sp", "wsp"):
        return "sp"
    if token in ("xzr", "wzr"):
        return None
    digits = None
    if token.startswith("x"):
        digits = token[1:]
    elif token.startswith("w"):
        digits = token[1:]
    if not digits or not digits.isdigit():
        return None
    number = int(digits)
    if number <= 30:
        return f"x{number}"
    return None


def _canonical_x86_register(token: str) -> str | None:
    table = {
        "rax": "rax",
        "eax": "rax",
        "ax": "rax",
        "al": "rax",
        "ah": "rax",
        "rbx": "rbx",
        "ebx": "rbx",
        "bx": "rbx",
        "bl": "rbx",
        "bh": "rbx",
        "rcx": "rcx",
        "ecx": "rcx",
        "cx": "rcx",
        "cl": "rcx",
        "ch": "rcx",
        "rdx": "rdx",
        "edx": "rdx",
        "dx": "rdx",
        "dl": "rdx",
        "dh": "rdx",
        "rsi": "rsi",
        "esi": "rsi",
        "si": "rsi",
        "sil": "rsi",
        "rdi": "rdi",
        "edi": "rdi",
        "di": "rdi",
        "dil": "rdi",
        "rbp": "rbp",
        "ebp": "rbp",
        "bp": "rbp",
        "bpl": "rbp",
        "rsp": "rsp",
        "esp": "rsp",
        "sp": "rsp",
        "spl": "rsp",
    }
    if token in table:
        return table[token]
    if token.startswith("r"):
        rest = token[1:]
        digits = ""
        for char in rest:
            if char.isdigit():
                digits += char
            else:
                break
        if not digits:
            return None
        suffix = rest[len(digits) :]
        number = int(digits)
        if 8 <= number <= 15 and suffix in ("", "d", "w", "b"):
            return f"r{number}"
    return None


def _canonical_effect_register(operand: str, arch: str) -> str | None:
    token = operand.strip().lstrip("%").lower()
    if arch == "x86":
        return _canonical_x86_register(token)
    return _canonical_arm_register(token)


def canonical_effect(effect: Mapping[str, Any]) -> dict[str, Any]:
    """Normalise an effect record into the canonical v1 payload shape."""

    registers = effect.get("registers", [])
    if not isinstance(registers, (list, tuple)):
        raise ValueError("effect registers must be a list")
    clean_registers = sorted(
        {
            str(reg).strip().lower()
            for reg in registers
            if isinstance(reg, str) and str(reg).strip()
        }
    )
    return {
        "registers": clean_registers,
        "writes_flags": bool(effect.get("writes_flags", False)),
        "writes_memory": bool(effect.get("writes_memory", False)),
        "control_flow": bool(effect.get("control_flow", False)),
    }


def _empty_effect() -> dict[str, Any]:
    return canonical_effect({})


def _canonical_x86_mnemonic(mnemonic: str) -> str:
    value = mnemonic.strip().lower()
    if value in _X86_BASE_MNEMONICS:
        return value
    for suffix in ("b", "w", "l", "q"):
        if value.endswith(suffix):
            stem = value[: -len(suffix)]
            if stem in _X86_BASE_MNEMONICS or stem in _X86_WIDTH_SUFFIXED:
                return stem
    return value


def _is_att_syntax(operands: Sequence[str]) -> bool:
    for operand in operands:
        token = operand.lstrip()
        if token.startswith(("%", "$", "(")) or "(%" in token:
            return True
    return False


def _is_memory_operand(operand: str) -> bool:
    return "[" in operand or "(" in operand


def _x86_destination(operands: Sequence[str], att: bool) -> str | None:
    if att:
        return operands[-1] if operands else None
    return operands[0] if operands else None


def _x86_effects(mnemonic: str, operands: Sequence[str]) -> dict[str, Any]:
    att = _is_att_syntax(operands)
    destination = _x86_destination(operands, att)
    dest_register = (
        _canonical_effect_register(destination, "x86") if destination else None
    )
    dest_memory = bool(destination and _is_memory_operand(destination))

    def read_write(registers: Iterable[str], writes_flags: bool) -> dict[str, Any]:
        return canonical_effect(
            {
                "registers": list(registers),
                "writes_flags": writes_flags,
                "writes_memory": dest_memory,
                "control_flow": False,
            }
        )

    if mnemonic in {
        "add",
        "adc",
        "sub",
        "sbb",
        "and",
        "or",
        "xor",
        "adcx",
        "adox",
    }:
        return read_write([dest_register] if dest_register else [], True)
    if mnemonic in ("cmp", "test"):
        return canonical_effect({"writes_flags": True})
    if mnemonic in ("mov", "movzx", "movsx", "movsxd"):
        return read_write([dest_register] if dest_register else [], False)
    if mnemonic == "lea":
        return canonical_effect(
            {"registers": [dest_register] if dest_register else []}
        )
    if mnemonic in ("neg", "inc", "dec"):
        return read_write([dest_register] if dest_register else [], True)
    if mnemonic == "not":
        return read_write([dest_register] if dest_register else [], False)
    if mnemonic in ("shl", "shr", "sar", "sal", "rol", "ror", "rcl", "rcr"):
        return read_write([dest_register] if dest_register else [], True)
    if mnemonic in ("mul", "div", "idiv"):
        return canonical_effect(
            {"registers": ["rax", "rdx"], "writes_flags": True}
        )
    if mnemonic == "imul":
        if len(operands) <= 1:
            registers = ["rax", "rdx"]
        else:
            registers = [dest_register] if dest_register else []
        return read_write(registers, True)
    if mnemonic == "mulx":
        indices = (1, 2) if att else (0, 1)
        registers = [
            _canonical_effect_register(operands[index], "x86")
            for index in indices
            if index < len(operands)
        ]
        return canonical_effect(
            {"registers": [reg for reg in registers if reg]}
        )
    if mnemonic == "push":
        return canonical_effect(
            {"registers": ["rsp"], "writes_memory": True}
        )
    if mnemonic == "pop":
        registers = ["rsp"]
        if dest_register:
            registers.append(dest_register)
        return canonical_effect(
            {"registers": registers, "writes_memory": True}
        )
    if mnemonic in ("call", "ret"):
        return canonical_effect(
            {"registers": ["rsp"], "writes_memory": True, "control_flow": True}
        )
    if mnemonic == "jmp":
        return canonical_effect({"control_flow": True})
    if mnemonic in ("stc", "clc", "cmc", "bt"):
        return canonical_effect({"writes_flags": True})
    if mnemonic in ("btr", "btc", "bts"):
        return read_write([dest_register] if dest_register else [], True)
    if mnemonic in (
        "nop",
        "endbr64",
        "endbr32",
        "hlt",
        "ud2",
        "pause",
        "lfence",
        "sfence",
        "mfence",
    ):
        return _empty_effect()
    if mnemonic in ("cdq", "cqo", "cwd"):
        return canonical_effect({"registers": ["rdx"]})
    if mnemonic in ("cdqe", "cwde", "cbw"):
        return canonical_effect({"registers": ["rax"]})
    if mnemonic == "syscall":
        return canonical_effect(
            {"registers": ["rcx", "r11"], "control_flow": True}
        )
    if mnemonic.startswith("cmov"):
        return read_write([dest_register] if dest_register else [], False)
    if mnemonic.startswith("set") and len(mnemonic) > 3:
        return read_write([dest_register] if dest_register else [], False)
    if mnemonic.startswith("j"):
        return canonical_effect({"control_flow": True})
    if mnemonic.startswith("movabs"):
        return read_write([dest_register] if dest_register else [], False)
    raise UnsupportedInstruction(f"unknown x86 mnemonic: {mnemonic}")


def _arm_dest_effects(operands: Sequence[str], writes_flags: bool) -> dict[str, Any]:
    registers = []
    if operands:
        register = _canonical_effect_register(operands[0], "arm")
        if register:
            registers.append(register)
    return canonical_effect(
        {"registers": registers, "writes_flags": writes_flags}
    )


def _arm_memory_base(memory: str) -> str | None:
    open_index = memory.find("[")
    if open_index < 0:
        return None
    rest = memory[open_index + 1 :]
    close_candidates = [index for index in (rest.find(","), rest.find("]")) if index >= 0]
    if not close_candidates:
        return None
    close = min(close_candidates)
    return _canonical_effect_register(rest[:close].strip(), "arm")


def _arm_writeback_base(operands: Sequence[str]) -> str | None:
    memory_index = next(
        (index for index, op in enumerate(operands) if "[" in op), None
    )
    if memory_index is None:
        return None
    memory = operands[memory_index].rstrip()
    pre_index = memory.endswith("!")
    post_index = memory_index + 1 < len(operands)
    if not pre_index and not post_index:
        return None
    return _arm_memory_base(memory)


def _arm_load(operands: Sequence[str], destinations: Sequence[int]) -> dict[str, Any]:
    registers: list[str] = []
    for index in destinations:
        if index < len(operands):
            register = _canonical_effect_register(operands[index], "arm")
            if register:
                registers.append(register)
    writeback = _arm_writeback_base(operands)
    if writeback:
        registers.append(writeback)
    return canonical_effect({"registers": registers})


def _arm_store(operands: Sequence[str]) -> dict[str, Any]:
    writeback = _arm_writeback_base(operands)
    return canonical_effect(
        {
            "registers": [writeback] if writeback else [],
            "writes_memory": True,
        }
    )


def _arm_effects(mnemonic: str, operands: Sequence[str]) -> dict[str, Any]:
    if mnemonic in ("add", "adc", "sub", "sbc", "neg", "ngc"):
        return _arm_dest_effects(operands, False)
    if mnemonic in ("adds", "adcs", "subs", "sbcs", "negs", "ngcs"):
        return _arm_dest_effects(operands, True)
    if mnemonic in ("and", "orr", "eor", "bic", "mvn"):
        return _arm_dest_effects(operands, False)
    if mnemonic in ("ands", "orrs", "eors", "bics", "mvns"):
        return _arm_dest_effects(operands, True)
    if mnemonic in ("mov", "movz", "movk", "movn"):
        return _arm_dest_effects(operands, False)
    if mnemonic in ("lsl", "lsr", "asr", "ror", "shl"):
        return _arm_dest_effects(operands, False)
    if mnemonic in (
        "mul",
        "madd",
        "msub",
        "mneg",
        "smulh",
        "umulh",
        "umull",
        "smull",
        "umlal",
        "smlal",
        "mla",
        "mls",
    ):
        return _arm_dest_effects(operands, False)
    if mnemonic in (
        "csel",
        "csinc",
        "csinv",
        "csneg",
        "cinc",
        "cinv",
        "cneg",
        "cset",
        "csetm",
    ):
        return _arm_dest_effects(operands, False)
    if mnemonic in (
        "adr",
        "adrp",
        "bfi",
        "bfxil",
        "ubfx",
        "sbfx",
        "extr",
        "rbit",
        "rev",
        "rev16",
        "rev32",
        "clz",
        "cls",
    ):
        return _arm_dest_effects(operands, False)
    if mnemonic in ("cmp", "cmn", "tst", "ccmp", "ccmn"):
        return canonical_effect({"writes_flags": True})
    if mnemonic in (
        "ldr",
        "ldur",
        "ldrb",
        "ldrh",
        "ldrsb",
        "ldrsh",
        "ldrsw",
        "ldar",
        "ldaxr",
    ):
        return _arm_load(operands, [0])
    if mnemonic in ("ldp", "ldnp", "ldpsw"):
        return _arm_load(operands, [0, 1])
    if mnemonic in ("str", "stur", "strb", "strh", "stlr", "stp", "stnp"):
        return _arm_store(operands)
    if mnemonic in ("b", "br", "ret", "cbz", "cbnz", "tbz", "tbnz"):
        return canonical_effect({"control_flow": True})
    if mnemonic in ("bl", "blr"):
        return canonical_effect(
            {"registers": ["x30"], "control_flow": True}
        )
    if mnemonic.startswith("b."):
        return canonical_effect({"control_flow": True})
    if mnemonic in (
        "nop",
        "hint",
        "dmb",
        "dsb",
        "isb",
        "yield",
        "wfe",
        "wfi",
        "sev",
    ):
        return _empty_effect()
    raise UnsupportedInstruction(f"unknown ARM mnemonic: {mnemonic}")


def decode_instruction_effect(
    arch: str, mnemonic: str, operands: Sequence[str]
) -> dict[str, Any]:
    """Decode one instruction effect, or fail closed on an unmodelled form."""

    normalized = normalize_arch(arch)
    mnemonic = mnemonic.strip().lower()
    clean_operands = [operand.strip() for operand in operands if operand.strip()]
    if normalized == "x86":
        return _x86_effects(_canonical_x86_mnemonic(mnemonic), clean_operands)
    return _arm_effects(mnemonic, clean_operands)


# ---------------------------------------------------------------------------
# ELF / disassembly parsing (raw instruction bytes included)
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class Instruction:
    address: int
    raw_bytes: bytes
    mnemonic: str
    operands: tuple[str, ...]

    def __post_init__(self) -> None:
        if not self.raw_bytes:
            raise ValueError("instruction raw_bytes must be non-empty")
        if not self.mnemonic:
            raise ValueError("instruction mnemonic must be non-empty")


def elf_arch(path: Path) -> str | None:
    head = path.read_bytes()[:20]
    if len(head) < 20 or head[:4] != b"\x7fELF" or head[5] != 1:
        return None
    machine = int.from_bytes(head[18:20], "little")
    if machine in (0xB7,):
        return "arm"
    if machine in (0x3E, 0x03):
        return "x86"
    return None


_INSN_LINE_RE = re.compile(r"^\s*([0-9a-f]+):\s+(.+?)\s*$")
_SYMBOL_LINE_RE = re.compile(r"^([0-9a-f]+)\s+<([^>]+)>:\s*$")
_ARM_RAW_RE = re.compile(r"^([0-9a-f]{8})\s+(.+)$")
_X86_RAW_RE = re.compile(r"^((?:[0-9a-f]{2}(?:[ \t]+|$))+)(.*)$")
_MNEMONIC_RE = re.compile(r"^([A-Za-z][A-Za-z0-9._]*)\s*(.*)$")


def parse_objdump_with_bytes(text: str, arch: str) -> list[Instruction]:
    arch = normalize_arch(arch)
    instructions: list[Instruction] = []
    for line in text.splitlines():
        if _SYMBOL_LINE_RE.match(line):
            continue
        match = _INSN_LINE_RE.match(line)
        if not match:
            continue
        address = int(match.group(1), 16)
        body = match.group(2)
        if arch == "arm":
            raw_match = _ARM_RAW_RE.match(body)
        else:
            raw_match = _X86_RAW_RE.match(body)
        if not raw_match:
            continue
        raw_hex = raw_match.group(1)
        tail = raw_match.group(2)
        raw_bytes = bytes.fromhex("".join(raw_hex.split()))
        tail = tail.strip()
        mnemonic_match = _MNEMONIC_RE.match(tail)
        if not mnemonic_match:
            continue
        mnemonic = mnemonic_match.group(1).lower()
        operand_text = _strip_operand_comments(
            mnemonic_match.group(2) or "", arch
        )
        operands = tuple(split_operands(operand_text))
        instructions.append(
            Instruction(address, raw_bytes, mnemonic, operands)
        )
    return instructions


def disassemble_object(
    path: Path,
    arch: str | None = None,
    objdump: str = "llvm-objdump",
) -> tuple[str, list[Instruction], str]:
    path = Path(path)
    if not path.is_file():
        raise FileNotFoundError(f"object not found: {path}")
    detected = elf_arch(path)
    if arch is None:
        if detected is None:
            raise ValueError(f"cannot detect ELF architecture for {path}")
        arch = detected
    arch = normalize_arch(arch)
    if detected is not None and detected != arch:
        raise ValueError(
            f"{path} is a {detected} object but {arch} was requested"
        )
    cmd = [objdump, "-d"]
    if arch == "x86":
        cmd.append("--x86-asm-syntax=intel")
    cmd.append(str(path))
    env = dict(os.environ)
    env["LC_ALL"] = "C"
    env["LANG"] = "C"
    completed = subprocess.run(
        cmd, capture_output=True, text=True, check=False, env=env
    )
    if completed.returncode != 0:
        raise RuntimeError(
            f"{' '.join(cmd)} failed rc={completed.returncode}: "
            f"{completed.stderr.strip()}"
        )
    if not completed.stdout.strip():
        raise RuntimeError(f"{' '.join(cmd)} produced no output")
    instructions = parse_objdump_with_bytes(completed.stdout, arch)
    if not instructions:
        raise RuntimeError(f"{' '.join(cmd)} decoded no instructions")
    return arch, instructions, completed.stdout


# ---------------------------------------------------------------------------
# Effect-level symbolic simulation
# ---------------------------------------------------------------------------


def initial_state(arch: str) -> dict[str, Any]:
    arch = normalize_arch(arch)
    return {
        "arch": arch,
        "step": 0,
        "registers": {},
        "flags": None,
        "memory": "initial",
        "control_flow": False,
        "effect_chain_sha256": _sha256_text(f"initial|{arch}"),
    }


def state_digest(state: Mapping[str, Any]) -> str:
    return _sha256_text(canonical_json(state))


def apply_instruction(
    state: Mapping[str, Any],
    arch: str,
    raw_bytes: bytes,
    effect: Mapping[str, Any],
) -> dict[str, Any]:
    """Advance the deterministic effect-level symbolic state by one step."""

    arch = normalize_arch(arch)
    canonical = canonical_effect(effect)
    step = int(state["step"]) + 1
    chain = _sha256_text(
        f"{state['effect_chain_sha256']}|{arch}|{raw_bytes.hex()}|"
        f"{canonical_json(canonical)}"
    )
    registers = dict(state["registers"])
    for register in canonical["registers"]:
        registers[register] = _sha256_text(f"{chain}|{step}|{register}")
    flags = chain if canonical["writes_flags"] else state["flags"]
    memory = chain if canonical["writes_memory"] else state["memory"]
    control_flow = bool(state["control_flow"] or canonical["control_flow"])
    return {
        "arch": arch,
        "step": step,
        "registers": {key: registers[key] for key in sorted(registers)},
        "flags": flags,
        "memory": memory,
        "control_flow": control_flow,
        "effect_chain_sha256": chain,
    }


def _instruction_decoder(
    arch: str,
    instruction: Instruction,
    custom: Callable[[str, bytes], Mapping[str, Any]] | None = None,
) -> dict[str, Any]:
    if custom is not None:
        return canonical_effect(custom(arch, instruction.raw_bytes))
    return decode_instruction_effect(
        arch, instruction.mnemonic, instruction.operands
    )


def simulate_uncached(
    arch: str,
    instructions: Sequence[Instruction],
    decoder: Callable[[str, bytes], Mapping[str, Any]] | None = None,
) -> dict[str, Any]:
    """Simulate a routine with no cache (the reference path)."""

    arch = normalize_arch(arch)
    state = initial_state(arch)
    for instruction in instructions:
        effect = _instruction_decoder(arch, instruction, decoder)
        state = apply_instruction(
            state, arch, instruction.raw_bytes, effect
        )
    return state


# ---------------------------------------------------------------------------
# Cache storage / policy
# ---------------------------------------------------------------------------


def _strict_json_loads(text: str) -> Any:
    def no_duplicates(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
        out: dict[str, Any] = {}
        for key, value in pairs:
            if key in out:
                raise CacheRefusal(
                    "malformed-entry", f"duplicate key {key!r}"
                )
            out[key] = value
        return out

    try:
        return json.loads(text, object_pairs_hook=no_duplicates)
    except CacheRefusal:
        raise
    except (json.JSONDecodeError, UnicodeDecodeError, ValueError) as exc:
        raise CacheRefusal("malformed-entry", str(exc)) from exc


def _check_not_symlink(path: Path) -> None:
    try:
        st = os.lstat(path)
    except FileNotFoundError:
        return
    if stat_is_symlink(st):
        raise CacheRefusal("symlink-refused", str(path))


def stat_is_symlink(st: os.stat_result) -> bool:
    # `stat` module is not imported to keep this helper dependency-light.
    import stat as stat_module

    return stat_module.S_ISLNK(st.st_mode)


def _read_regular_file(path: Path, max_bytes: int = MAX_ENTRY_BYTES) -> bytes:
    _check_not_symlink(path)
    flags = os.O_RDONLY
    if hasattr(os, "O_NOFOLLOW"):
        flags |= os.O_NOFOLLOW
    try:
        fd = os.open(str(path), flags)
    except FileNotFoundError:
        raise
    except OSError as exc:
        raise CacheRefusal("unreadable-entry", f"{path}: {exc}") from exc
    try:
        import stat as stat_module

        st = os.fstat(fd)
        if not stat_module.S_ISREG(st.st_mode):
            raise CacheRefusal("not-regular-file", str(path))
        if st.st_size > max_bytes:
            raise CacheRefusal("entry-too-large", f"{path}: {st.st_size}")
        chunks: list[bytes] = []
        total = 0
        while True:
            chunk = os.read(fd, 65536)
            if not chunk:
                break
            total += len(chunk)
            if total > max_bytes:
                raise CacheRefusal("entry-too-large", str(path))
            chunks.append(chunk)
        return b"".join(chunks)
    finally:
        os.close(fd)


def _mkdir_safe(path: Path, mode: int = 0o700) -> None:
    if path.exists() or path.is_symlink():
        _check_not_symlink(path)
        if not path.is_dir():
            raise CacheRefusal("not-a-directory", str(path))
        return
    path.mkdir(parents=True, mode=mode)
    try:
        os.chmod(path, mode)
    except OSError:
        pass


def _write_exclusive(path: Path, data: bytes, mode: int = 0o444) -> None:
    flags = os.O_WRONLY | os.O_CREAT | os.O_EXCL
    if hasattr(os, "O_NOFOLLOW"):
        flags |= os.O_NOFOLLOW
    try:
        fd = os.open(str(path), flags, 0o600)
    except FileExistsError:
        raise
    try:
        view = memoryview(data)
        written = 0
        while written < len(view):
            written += os.write(fd, view[written:])
        os.fchmod(fd, mode)
    except BaseException:
        try:
            os.unlink(str(path))
        except OSError:
            pass
        raise
    finally:
        os.close(fd)


def _key_material(
    kind: str,
    arch: str,
    bytes_sha256: str,
    bytes_length: int,
    context: CacheContext,
    extra: Mapping[str, Any] | None = None,
) -> dict[str, Any]:
    material: dict[str, Any] = {
        "protocol": PROTOCOL,
        "schema_version": SCHEMA_VERSION,
        "kind": kind,
        "arch": normalize_arch(arch),
        "bytes_sha256": bytes_sha256,
        "bytes_length": bytes_length,
        "semantics_digest": context.semantics_digest,
        "decoder_digest": context.decoder_digest,
        "environment_digest": context.environment_digest,
        "algorithm_digest": context.algorithm_digest,
    }
    if extra:
        material.update(extra)
    return material


def _entry_paths(entries_dir: Path, kind: str, key: str) -> Path:
    return entries_dir / f"{kind}-{key}.json"


class InstructionSimCache:
    """Task-local, verified, immutable instruction-effect/prefix cache."""

    def __init__(
        self,
        root: Path,
        *,
        context: CacheContext,
        mode: str = "development",
        task_id: str = "local",
        namespace: str | None = None,
    ) -> None:
        if mode not in MODES:
            raise ValueError(f"unsupported cache mode {mode!r}")
        _validate_token(task_id, "task_id")
        if namespace is None:
            namespace = f"task-{task_id}"
        _validate_token(namespace, "namespace")
        derived = f"task-{task_id}"
        if mode == "sealed" and namespace != derived:
            raise CacheRefusal(
                "sealed-namespace-refused",
                f"sealed mode requires task-local namespace {derived!r}",
            )
        if namespace != derived:
            # Development/production remain task-local by default; an explicit
            # different namespace is only allowed when it still carries the
            # same task scope, and is never allowed to cross tasks.
            if not namespace.startswith(f"task-{task_id}-"):
                raise CacheRefusal(
                    "namespace-outside-task",
                    f"namespace {namespace!r} does not bind task {task_id!r}",
                )
        self.root = Path(root).resolve()
        self.context = context
        self.mode = mode
        self.task_id = task_id
        self.namespace = namespace
        _mkdir_safe(self.root, 0o700)
        self.mode_dir = self.root / mode
        _mkdir_safe(self.mode_dir, 0o700)
        self.namespace_dir = self.mode_dir / namespace
        _mkdir_safe(self.namespace_dir, 0o700)
        self._ensure_namespace_identity()
        self.entries_dir = self.namespace_dir / "entries"
        _mkdir_safe(self.entries_dir, 0o700)
        self.stats = CacheStats()

    # -- namespace identity ------------------------------------------------

    def _namespace_identity(self) -> dict[str, Any]:
        return {
            "protocol": PROTOCOL,
            "schema_version": SCHEMA_VERSION,
            "mode": self.mode,
            "namespace": self.namespace,
            "task_id": self.task_id,
        }

    def _ensure_namespace_identity(self) -> None:
        identity_path = self.namespace_dir / ".namespace.json"
        expected = self._namespace_identity()
        expected_bytes = (canonical_json(expected) + "\n").encode("utf-8")
        if identity_path.exists() or identity_path.is_symlink():
            raw = _read_regular_file(identity_path, max_bytes=65536)
            actual = _strict_json_loads(raw.decode("utf-8"))
            if actual != expected:
                raise CacheRefusal(
                    "namespace-identity-mismatch", str(identity_path)
                )
            return
        try:
            _write_exclusive(identity_path, expected_bytes, mode=0o444)
        except FileExistsError:
            self._ensure_namespace_identity()

    # -- key construction --------------------------------------------------

    def _effect_material(
        self, arch: str, raw_bytes: bytes
    ) -> dict[str, Any]:
        if not isinstance(raw_bytes, (bytes, bytearray)) or not raw_bytes:
            raise ValueError("instruction bytes must be non-empty bytes")
        data = bytes(raw_bytes)
        return _key_material(
            KIND_EFFECT,
            arch,
            _sha256_bytes(data),
            len(data),
            self.context,
        )

    def _prefix_material(
        self,
        arch: str,
        prefix_bytes: bytes,
        instruction_count: int,
        initial_state_sha256: str,
    ) -> dict[str, Any]:
        if not isinstance(prefix_bytes, (bytes, bytearray)) or not prefix_bytes:
            raise ValueError("prefix bytes must be non-empty bytes")
        if not isinstance(instruction_count, int) or instruction_count < 1:
            raise ValueError("instruction_count must be >= 1")
        _validate_hex64(initial_state_sha256, "initial_state_digest")
        data = bytes(prefix_bytes)
        return _key_material(
            KIND_PREFIX,
            arch,
            _sha256_bytes(data),
            len(data),
            self.context,
            extra={
                "instruction_count": instruction_count,
                "initial_state_digest": initial_state_sha256,
            },
        )

    @staticmethod
    def key_for_material(material: Mapping[str, Any]) -> str:
        return _sha256_text(canonical_json(dict(material)))

    def effect_key(self, arch: str, raw_bytes: bytes) -> tuple[str, dict[str, Any]]:
        material = self._effect_material(arch, raw_bytes)
        return self.key_for_material(material), material

    def prefix_key(
        self,
        arch: str,
        prefix_bytes: bytes,
        instruction_count: int,
        initial_state_sha256: str,
    ) -> tuple[str, dict[str, Any]]:
        material = self._prefix_material(
            arch, prefix_bytes, instruction_count, initial_state_sha256
        )
        return self.key_for_material(material), material

    # -- entry validation --------------------------------------------------

    def _expected_capability(self, kind: str) -> str:
        return CAP_EFFECT if kind == KIND_EFFECT else CAP_PREFIX

    def _expected_basis(self, kind: str) -> str:
        return (
            "instruction-bytes-and-arch"
            if kind == KIND_EFFECT
            else "unchanged-prefix"
        )

    def _provenance_source(self, kind: str) -> str:
        return (
            "approved-decoder" if kind == KIND_EFFECT else "task-local-simulation"
        )

    def _validate_provenance(
        self, kind: str, provenance: Mapping[str, Any], capability: str
    ) -> None:
        if set(provenance) != {"source", "basis", "tags"}:
            raise CacheRefusal("entry-schema-mismatch", "provenance keys")
        source = provenance["source"]
        basis = provenance["basis"]
        tags = provenance["tags"]
        if not isinstance(source, str) or not isinstance(basis, str):
            raise CacheRefusal("entry-schema-mismatch", "provenance types")
        if not isinstance(tags, list) or any(not isinstance(t, str) for t in tags):
            raise CacheRefusal("entry-schema-mismatch", "provenance tags")
        haystack = " ".join([source, basis, *tags]).lower()
        for term in PROHIBITED_PROVENANCE_TERMS:
            if term in haystack:
                raise CacheRefusal(
                    "prohibited-provenance", f"term {term!r} is forbidden"
                )
        if basis != self._expected_basis(kind):
            raise CacheRefusal(
                "provenance-basis-mismatch",
                f"expected {self._expected_basis(kind)!r}, got {basis!r}",
            )
        if capability != self._expected_capability(kind):
            raise CacheRefusal(
                "capability-refused",
                f"expected {self._expected_capability(kind)!r}, got {capability!r}",
            )
        allowed_sources = {
            "development": {
                "approved-decoder",
                "task-local-simulation",
            },
            "production": {
                "approved-decoder",
                "task-local-simulation",
            },
            "sealed": {self._provenance_source(kind)},
        }[self.mode]
        if source not in allowed_sources:
            reason = (
                "sealed-provenance-refused"
                if self.mode == "sealed"
                else "provenance-source-refused"
            )
            raise CacheRefusal(reason, f"source {source!r}")

    def _validate_scope(self, scope: Mapping[str, Any]) -> None:
        if set(scope) != {"mode", "namespace", "task_id"}:
            raise CacheRefusal("entry-schema-mismatch", "scope keys")
        scope_mode = scope["mode"]
        scope_namespace = scope["namespace"]
        scope_task = scope["task_id"]
        if not all(isinstance(v, str) for v in (scope_mode, scope_namespace, scope_task)):
            raise CacheRefusal("entry-schema-mismatch", "scope types")
        if self.mode == "sealed":
            if scope_mode != "sealed":
                raise CacheRefusal(
                    "sealed-cross-task-reuse",
                    f"non-sealed scope {scope_mode!r} refused in sealed mode",
                )
            if scope_task != self.task_id or scope_namespace != self.namespace:
                raise CacheRefusal(
                    "sealed-cross-task-reuse",
                    f"scope task={scope_task!r} namespace={scope_namespace!r} "
                    f"!= current task={self.task_id!r} namespace={self.namespace!r}",
                )
            return
        if (
            scope_mode != self.mode
            or scope_task != self.task_id
            or scope_namespace != self.namespace
        ):
            raise CacheRefusal(
                "scope-mismatch",
                f"scope {scope!r} does not match mode={self.mode!r} "
                f"task={self.task_id!r} namespace={self.namespace!r}",
            )

    def _validate_payload(
        self,
        kind: str,
        payload: Mapping[str, Any],
        material: Mapping[str, Any],
    ) -> None:
        if kind == KIND_EFFECT:
            if set(payload) != {
                "arch",
                "instruction_bytes_sha256",
                "effect",
            }:
                raise CacheRefusal("payload-schema-mismatch", "effect keys")
            if payload["arch"] != material["arch"]:
                raise CacheRefusal("payload-mismatch", "arch")
            if payload["instruction_bytes_sha256"] != material["bytes_sha256"]:
                raise CacheRefusal("payload-mismatch", "bytes")
            effect = payload["effect"]
            if not isinstance(effect, dict):
                raise CacheRefusal("payload-schema-mismatch", "effect type")
            if canonical_effect(effect) != effect:
                raise CacheRefusal("payload-schema-mismatch", "effect canonical")
            return
        if kind == KIND_PREFIX:
            if set(payload) != {
                "arch",
                "prefix_sha256",
                "instruction_count",
                "initial_state_digest",
                "state",
            }:
                raise CacheRefusal("payload-schema-mismatch", "prefix keys")
            if payload["arch"] != material["arch"]:
                raise CacheRefusal("payload-mismatch", "arch")
            if payload["prefix_sha256"] != material["bytes_sha256"]:
                raise CacheRefusal("payload-mismatch", "prefix bytes")
            if payload["instruction_count"] != material["instruction_count"]:
                raise CacheRefusal("payload-mismatch", "instruction count")
            if (
                payload["initial_state_digest"]
                != material["initial_state_digest"]
            ):
                raise CacheRefusal("payload-mismatch", "initial state")
            state = payload["state"]
            if not isinstance(state, dict):
                raise CacheRefusal("payload-schema-mismatch", "state type")
            required = {
                "arch",
                "step",
                "registers",
                "flags",
                "memory",
                "control_flow",
                "effect_chain_sha256",
            }
            if set(state) != required:
                raise CacheRefusal("payload-schema-mismatch", "state keys")
            if state["arch"] != material["arch"]:
                raise CacheRefusal("payload-mismatch", "state arch")
            if state["step"] != material["instruction_count"]:
                raise CacheRefusal("payload-mismatch", "state step")
            return
        raise CacheRefusal("unsupported-kind", kind)

    def _validate_entry(
        self,
        entry: Any,
        kind: str,
        expected_key: str,
        expected_material: Mapping[str, Any],
    ) -> dict[str, Any]:
        if not isinstance(entry, dict):
            raise CacheRefusal("entry-schema-mismatch", "root")
        required = {
            "protocol",
            "schema_version",
            "kind",
            "key",
            "key_material",
            "scope",
            "capability",
            "provenance",
            "payload",
            "payload_sha256",
            "entry_sha256",
        }
        if set(entry) != required:
            raise CacheRefusal(
                "entry-schema-mismatch",
                f"keys={sorted(set(entry) ^ required)}",
            )
        if entry["protocol"] != PROTOCOL:
            raise CacheRefusal("protocol-mismatch", str(entry["protocol"]))
        if entry["schema_version"] != SCHEMA_VERSION:
            raise CacheRefusal(
                "schema-version-mismatch", str(entry["schema_version"])
            )
        if entry["kind"] != kind:
            raise CacheRefusal("kind-mismatch", str(entry["kind"]))
        body = {key: value for key, value in entry.items() if key != "entry_sha256"}
        if entry["entry_sha256"] != _sha256_text(canonical_json(body)):
            raise CacheRefusal("entry-hash-mismatch", expected_key)
        if entry["key"] != expected_key:
            raise CacheRefusal("key-mismatch", expected_key)
        material = entry["key_material"]
        if not isinstance(material, dict) or material != dict(expected_material):
            raise CacheRefusal("key-material-mismatch", expected_key)
        if self.key_for_material(material) != expected_key:
            raise CacheRefusal("key-digest-mismatch", expected_key)
        scope = entry["scope"]
        if not isinstance(scope, dict):
            raise CacheRefusal("entry-schema-mismatch", "scope type")
        self._validate_scope(scope)
        capability = entry["capability"]
        if not isinstance(capability, str):
            raise CacheRefusal("entry-schema-mismatch", "capability type")
        provenance = entry["provenance"]
        if not isinstance(provenance, dict):
            raise CacheRefusal("entry-schema-mismatch", "provenance type")
        self._validate_provenance(kind, provenance, capability)
        payload = entry["payload"]
        if not isinstance(payload, dict):
            raise CacheRefusal("payload-schema-mismatch", "payload type")
        if entry["payload_sha256"] != _sha256_text(canonical_json(payload)):
            raise CacheRefusal("payload-hash-mismatch", expected_key)
        self._validate_payload(kind, payload, material)
        return payload

    def _read_payload(
        self,
        kind: str,
        expected_key: str,
        expected_material: Mapping[str, Any],
    ) -> dict[str, Any] | None:
        path = _entry_paths(self.entries_dir, kind, expected_key)
        _check_not_symlink(path)
        try:
            raw = _read_regular_file(path)
        except FileNotFoundError:
            return None
        try:
            text = raw.decode("utf-8")
        except UnicodeDecodeError as exc:
            raise CacheRefusal("malformed-entry", str(exc)) from exc
        entry = _strict_json_loads(text)
        return self._validate_entry(
            entry, kind, expected_key, expected_material
        )

    def _store_payload(
        self,
        kind: str,
        key: str,
        material: Mapping[str, Any],
        payload: Mapping[str, Any],
    ) -> bool:
        payload_dict = dict(payload)
        entry_body = {
            "protocol": PROTOCOL,
            "schema_version": SCHEMA_VERSION,
            "kind": kind,
            "key": key,
            "key_material": dict(material),
            "scope": {
                "mode": self.mode,
                "namespace": self.namespace,
                "task_id": self.task_id,
            },
            "capability": self._expected_capability(kind),
            "provenance": {
                "source": self._provenance_source(kind),
                "basis": self._expected_basis(kind),
                "tags": [],
            },
            "payload": payload_dict,
            "payload_sha256": _sha256_text(canonical_json(payload_dict)),
        }
        entry = dict(entry_body)
        entry["entry_sha256"] = _sha256_text(canonical_json(entry_body))
        data = (canonical_json(entry) + "\n").encode("utf-8")
        path = _entry_paths(self.entries_dir, kind, key)
        if path.exists() or path.is_symlink():
            # Immutable namespace: verify the existing entry and never replace it.
            existing_payload = self._read_payload(kind, key, material)
            assert existing_payload is not None
            existing_raw = _read_regular_file(path)
            existing_entry = _strict_json_loads(existing_raw.decode("utf-8"))
            if canonical_json(existing_entry) != canonical_json(entry):
                raise CacheRefusal("immutable-entry-conflict", key)
            return False
        try:
            _write_exclusive(path, data, mode=0o444)
        except FileExistsError:
            existing_payload = self._read_payload(kind, key, material)
            assert existing_payload is not None
            existing_raw = _read_regular_file(path)
            existing_entry = _strict_json_loads(existing_raw.decode("utf-8"))
            if canonical_json(existing_entry) != canonical_json(entry):
                raise CacheRefusal("immutable-entry-conflict", key)
            return False
        return True

    # -- effect API --------------------------------------------------------

    def _effect_payload(
        self, arch: str, raw_bytes: bytes, effect: Mapping[str, Any]
    ) -> tuple[str, dict[str, Any], dict[str, Any]]:
        key, material = self.effect_key(arch, raw_bytes)
        canonical = canonical_effect(effect)
        payload = {
            "arch": material["arch"],
            "instruction_bytes_sha256": material["bytes_sha256"],
            "effect": canonical,
        }
        return key, material, payload

    def get_effect(
        self, arch: str, raw_bytes: bytes
    ) -> dict[str, Any] | None:
        key, material = self.effect_key(arch, raw_bytes)
        self.stats.effect_lookups += 1
        payload = self._read_payload(KIND_EFFECT, key, material)
        if payload is None:
            self.stats.effect_misses += 1
            return None
        self.stats.effect_hits += 1
        return payload["effect"]

    def put_effect(
        self, arch: str, raw_bytes: bytes, effect: Mapping[str, Any]
    ) -> bool:
        key, material, payload = self._effect_payload(arch, raw_bytes, effect)
        return self._store_payload(KIND_EFFECT, key, material, payload)

    def decode_effect(
        self,
        arch: str,
        raw_bytes: bytes,
        decoder: Callable[[str, bytes], Mapping[str, Any]],
    ) -> dict[str, Any]:
        cached = self.get_effect(arch, raw_bytes)
        if cached is not None:
            return cached
        self.stats.effect_decoder_calls += 1
        effect = canonical_effect(decoder(arch, raw_bytes))
        self.put_effect(arch, raw_bytes, effect)
        return effect

    # -- prefix API --------------------------------------------------------

    def _prefix_payload(
        self,
        arch: str,
        prefix_bytes: bytes,
        instruction_count: int,
        initial_state_sha256: str,
        state: Mapping[str, Any],
    ) -> tuple[str, dict[str, Any], dict[str, Any]]:
        key, material = self.prefix_key(
            arch, prefix_bytes, instruction_count, initial_state_sha256
        )
        payload = {
            "arch": material["arch"],
            "prefix_sha256": material["bytes_sha256"],
            "instruction_count": instruction_count,
            "initial_state_digest": initial_state_sha256,
            "state": dict(state),
        }
        return key, material, payload

    def get_prefix(
        self,
        arch: str,
        prefix_bytes: bytes,
        instruction_count: int,
        initial_state_sha256: str,
    ) -> dict[str, Any] | None:
        key, material = self.prefix_key(
            arch, prefix_bytes, instruction_count, initial_state_sha256
        )
        self.stats.prefix_routine_lookups += 1
        payload = self._read_payload(KIND_PREFIX, key, material)
        if payload is None:
            return None
        self.stats.prefix_routine_hits += 1
        return payload["state"]

    def put_prefix(
        self,
        arch: str,
        prefix_bytes: bytes,
        instruction_count: int,
        initial_state_sha256: str,
        state: Mapping[str, Any],
    ) -> bool:
        key, material, payload = self._prefix_payload(
            arch,
            prefix_bytes,
            instruction_count,
            initial_state_sha256,
            state,
        )
        wrote = self._store_payload(KIND_PREFIX, key, material, payload)
        if wrote:
            self.stats.prefix_entries_written += 1
        return wrote

    def _existing_prefix_keys(self) -> set[str]:
        prefix = f"{KIND_PREFIX}-"
        suffix = ".json"
        keys: set[str] = set()
        try:
            names = os.listdir(self.entries_dir)
        except OSError as exc:
            raise CacheRefusal("unreadable-entries-dir", str(exc)) from exc
        for name in names:
            if name.startswith(prefix) and name.endswith(suffix):
                key = name[len(prefix) : -len(suffix)]
                if HEX64_RE.match(key):
                    keys.add(key)
        return keys

    def simulate_routine(
        self,
        arch: str,
        instructions: Sequence[Instruction],
        decoder: Callable[[str, bytes], Mapping[str, Any]] | None = None,
        *,
        store_prefixes: bool = True,
    ) -> dict[str, Any]:
        """Simulate a routine using cached effects and unchanged prefixes."""

        arch = normalize_arch(arch)
        self.stats.routines += 1
        state = initial_state(arch)
        initial_digest = state_digest(state)
        count = len(instructions)
        if count == 0:
            return state

        prefix_bytes_list: list[bytes] = [b""]
        for instruction in instructions:
            prefix_bytes_list.append(
                prefix_bytes_list[-1] + instruction.raw_bytes
            )

        # Reuse the longest already-simulated unchanged prefix when present.
        start = 0
        self.stats.prefix_routine_lookups += 1
        cached_keys = self._existing_prefix_keys()
        for prefix_count in range(count, 0, -1):
            material = self._prefix_material(
                arch,
                prefix_bytes_list[prefix_count],
                prefix_count,
                initial_digest,
            )
            key = self.key_for_material(material)
            if key not in cached_keys:
                continue
            payload = self._read_payload(KIND_PREFIX, key, material)
            if payload is None:
                continue
            state = payload["state"]
            start = prefix_count
            self.stats.prefix_routine_hits += 1
            self.stats.prefix_steps_reused += prefix_count
            self.stats.prefix_bytes_reused += len(
                prefix_bytes_list[prefix_count]
            )
            break

        for index in range(start, count):
            instruction = instructions[index]

            def effect_decoder(
                a: str,
                b: bytes,
                ins: Instruction = instruction,
            ) -> Mapping[str, Any]:
                return _instruction_decoder(a, ins, decoder)

            effect = self.decode_effect(
                arch, instruction.raw_bytes, effect_decoder
            )
            state = apply_instruction(
                state, arch, instruction.raw_bytes, effect
            )
            self.stats.simulated_steps += 1
            if store_prefixes:
                self.put_prefix(
                    arch,
                    prefix_bytes_list[index + 1],
                    index + 1,
                    initial_digest,
                    state,
                )
        return state


# ---------------------------------------------------------------------------
# Measurement CLI
# ---------------------------------------------------------------------------


def _relative_or_absolute(path: Path, root: Path) -> str:
    try:
        return path.resolve().relative_to(root.resolve()).as_posix()
    except ValueError:
        return str(path.resolve())


def measure_objects(
    objects: Sequence[Path],
    *,
    cache_root: Path,
    mode: str,
    task_id: str,
    context: CacheContext,
    passes: int = 2,
    objdump: str = "llvm-objdump",
    root: Path = ROOT_DEFAULT,
) -> dict[str, Any]:
    if passes < 1:
        raise ValueError("passes must be >= 1")
    cache = InstructionSimCache(
        cache_root,
        context=context,
        mode=mode,
        task_id=task_id,
    )
    decoded: list[dict[str, Any]] = []
    for path in objects:
        path = Path(path)
        if not path.is_absolute():
            path = (root / path).resolve()
        arch, instructions, _text = disassemble_object(
            path, arch=None, objdump=objdump
        )
        decoded.append(
            {
                "path": path,
                "relpath": _relative_or_absolute(path, root),
                "arch": arch,
                "sha256": sha256_file(path),
                "instructions": instructions,
            }
        )

    reference: list[dict[str, Any]] = []
    equivalence_ok = True
    for item in decoded:
        uncached = simulate_uncached(item["arch"], item["instructions"])
        reference.append(
            {
                "state": uncached,
                "state_sha256": state_digest(uncached),
            }
        )

    pass_records: list[dict[str, Any]] = []
    object_records: list[dict[str, Any]] = []
    for pass_index in range(1, passes + 1):
        before = cache.stats.snapshot()
        for item_index, item in enumerate(decoded):
            cached_state = cache.simulate_routine(
                item["arch"], item["instructions"]
            )
            cached_sha = state_digest(cached_state)
            uncached_sha = reference[item_index]["state_sha256"]
            equal = canonical_json(cached_state) == canonical_json(
                reference[item_index]["state"]
            )
            if not equal:
                equivalence_ok = False
            if pass_index == 1:
                object_records.append(
                    {
                        "path": item["relpath"],
                        "sha256": item["sha256"],
                        "arch": item["arch"],
                        "instruction_count": len(item["instructions"]),
                        "instruction_bytes_sha256": _sha256_bytes(
                            b"".join(
                                ins.raw_bytes for ins in item["instructions"]
                            )
                        ),
                        "cached_state_sha256": cached_sha,
                        "uncached_state_sha256": uncached_sha,
                        "equal_to_uncached": equal,
                    }
                )
        after = cache.stats.snapshot()
        delta = CacheStats.delta(before, after)
        pass_records.append(
            {
                "pass": pass_index,
                "stats": delta,
                "rates": CacheStats.rates(delta),
            }
        )

    totals = cache.stats.snapshot()
    report = {
        "protocol": PROTOCOL,
        "schema_version": SCHEMA_VERSION,
        "mode": mode,
        "task_id": task_id,
        "context": context.as_dict(),
        "passes": pass_states(pass_records),
        "objects": object_records,
        "totals": {
            "stats": totals,
            "rates": CacheStats.rates(totals),
        },
        "equivalence_ok": equivalence_ok,
    }
    return report


def pass_states(pass_records: list[dict[str, Any]]) -> list[dict[str, Any]]:
    return pass_records


def _build_context(args: argparse.Namespace) -> CacheContext:
    defaults = default_context(Path(args.root))
    digests = dict(defaults["context"])
    for key in (
        "semantics_digest",
        "decoder_digest",
        "environment_digest",
        "algorithm_digest",
    ):
        value = getattr(args, key, "")
        if value:
            digests[key] = value
    return context_from_digests(digests)


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description=__doc__,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument(
        "--root",
        default=str(ROOT_DEFAULT),
        help="repository root (default: checkout containing this tool)",
    )
    sub = parser.add_subparsers(dest="command", required=True)

    sub.add_parser(
        "context", help="print default context digests and their sources"
    )

    measure_parser = sub.add_parser(
        "measure",
        help="measure effect/prefix cache hit rates and equivalence on ELF objects",
    )
    measure_parser.add_argument(
        "--objects",
        nargs="+",
        required=True,
        help="ELF object paths (relative to repository root or absolute)",
    )
    measure_parser.add_argument("--workdir", required=True, help="cache root directory")
    measure_parser.add_argument(
        "--mode", choices=MODES, default="development"
    )
    measure_parser.add_argument("--task-id", default="t11.116.5-measure")
    measure_parser.add_argument("--passes", type=int, default=2)
    measure_parser.add_argument("--objdump", default="llvm-objdump")
    measure_parser.add_argument("--out", default="", help="optional JSON report path")
    measure_parser.add_argument("--semantics-digest", default="")
    measure_parser.add_argument("--decoder-digest", default="")
    measure_parser.add_argument("--environment-digest", default="")
    measure_parser.add_argument("--algorithm-digest", default="")

    return parser


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    root = Path(args.root).resolve()
    if args.command == "context":
        try:
            print(canonical_json(default_context(root)))
        except (FileNotFoundError, ValueError) as exc:
            print(f"instruction_sim_cache: error: {exc}", file=sys.stderr)
            return 2
        return 0
    if args.command == "measure":
        try:
            context = _build_context(args)
            report = measure_objects(
                [Path(item) for item in args.objects],
                cache_root=Path(args.workdir),
                mode=args.mode,
                task_id=args.task_id,
                context=context,
                passes=args.passes,
                objdump=args.objdump,
                root=root,
            )
        except (CacheRefusal, UnsupportedInstruction, ValueError, OSError, RuntimeError) as exc:
            print(f"instruction_sim_cache: refused/error: {exc}", file=sys.stderr)
            return 3
        text = json.dumps(report, indent=2, sort_keys=True) + "\n"
        if args.out:
            out = Path(args.out)
            out.parent.mkdir(parents=True, exist_ok=True)
            out.write_text(text, encoding="utf-8")
        sys.stdout.write(text)
        return 0 if report["equivalence_ok"] else 1
    parser.error("unknown command")
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
