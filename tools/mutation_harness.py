#!/usr/bin/env python3
"""Mutation harness for checked theorem/specification rows (T11.117.8).

The harness mutates *routine instructions* of a checked/closed row and
requires the same theorem/specification to reject every mutant.  It also
mutates the specification statement (weakening the conclusion or loosening a
precondition) and requires the binding checker/adjudicator to refuse it.

Default row
-----------
The private development-corpus row
``arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT`` (XCII.716): committed source
``research/dev-corpus/cmul/bignum_cmul_dev_n6.S``, object, query statement and
sealed manifest, with the generated answer supplied explicitly.  No human proof
file is opened: paths under ``.bench/s2n-bignum/*/proofs``, ``.bench/ml_files``
or ``.bench/toplevel-thms/*.ml`` are refused before any read.

Mutant operators (deterministic)
--------------------------------
* ``drop`` -- delete one live instruction.
* ``flip`` -- class-specific semantic change: rotate a load/store limb offset,
  swap ``mul``/``umulh``, turn ``adds`` into ``subs``, turn ``adc`` into
  ``add`` (drop carry-in), or corrupt a ``mov`` source register.
* ``swap`` -- swap two adjacent instructions only when they conflict
  (read-after-write, write-after-read, write-after-write, flags or memory), so
  an independent commute is never mislabelled as a semantic mutant.

Dead instructions whose writes are never read and which are not observable are
excluded from mutation and reported explicitly.

Evidence modes
--------------
``fast``
    Bounded concrete counterexample search in the straight-line ARM64 model of
    ``tools/concrete_counterexample.py``.  This is a development oracle, never
    a correctness proof (``proves_correct`` is always false).
``emission``
    Assemble one mutant and run a named frozen emitter on the mutated object,
    recording the exact command, exit code and emitted answer digest.  A
    refusal or a byte-different answer is recorded honestly.
``kernel``
    Run one bounded mutant through the same real sealed capture/kernel and
    adjudicator path used for the row (caller supplies the generated answer;
    run one mutant per invocation, sequential, under ``tools/cap.sh``).
``statements``
    Generate statement mutants (weakened conclusion, loosened precondition) and
    verify the binding checker refuses them; optionally run the adjudicator
    with mutated conclusion digests against the original checked transcript and
    require ``ConclusionMismatch``.

Usage
-----
    python3 tools/mutation_harness.py generate
    python3 tools/mutation_harness.py fast --seed 11708 --random-cases 32
    python3 tools/mutation_harness.py kernel --mutant-id M001 \
        --answer .bench/t111142/emit_arm_n6.answer \
        --library-dir .bench/t111142/lib --workdir .bench/t111178/M001
    python3 tools/mutation_harness.py statements --out-dir .bench/t111178/statements

Standard library only; no network, no cargo, no HOL library read by this tool.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import random
import re
import shutil
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(HERE))

import concrete_counterexample as cc  # noqa: E402

SCHEMA = "tekmerion.mutation-harness/v1"
RESULT_SCHEMA = "tekmerion.mutation-result/v1"

DEFAULT_MANIFEST = ROOT / "research/dev-corpus/cmul/sealed-manifest.json"
DEFAULT_TASK = "arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT"
DEFAULT_SOURCE = ROOT / "research/dev-corpus/cmul/bignum_cmul_dev_n6.S"
DEFAULT_OBJECT = ROOT / "research/dev-corpus/cmul/bignum_cmul_dev_n6.o"
DEFAULT_STATEMENT = ROOT / "research/dev-corpus/cmul/query_cmul_dev_n6.txt"

# Default row parameters (from research/dev-corpus/cmul/manifest.json).
DEFAULT_WIDTH = 6
DEFAULT_GUARD_BITS = 64 * (DEFAULT_WIDTH - 1)
DEFAULT_MODULUS_NAME = "p_cmul_dev_n6"
DEFAULT_MC_NAME = "bignum_cmul_dev_n6_mc"
DEFAULT_EXEC_NAME = "P_CMUL_DEV_N6_EXEC"

FORBIDDEN_PATH_PATTERNS = (
    re.compile(r"(^|/)\.bench/s2n-bignum/[^/]+/proofs(/|$)"),
    re.compile(r"(^|/)\.bench/ml_files(/|$)"),
    re.compile(r"(^|/)\.bench/toplevel-thms/[^/]+\.ml$"),
)

REG_RE = re.compile(r"^x(?:[0-9]|[12][0-9]|30)$|^xzr$")
MNEMONIC_RE = re.compile(r"^([a-z][a-z0-9]*)(?:\s+(.*))?$")
MASK64 = (1 << 64) - 1


class Refusal(Exception):
    """A typed fail-closed refusal."""

    def __init__(self, reason: str, detail: str = "") -> None:
        self.reason = reason
        self.detail = detail
        super().__init__(f"{reason}: {detail}" if detail else reason)


class ForbiddenProofAccess(Refusal):
    pass


class MalformedSource(Refusal):
    pass


class MalformedManifest(Refusal):
    pass


class MalformedInput(Refusal):
    pass


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    return sha256_bytes(path.read_bytes())


def _display(path: Path) -> str:
    try:
        return path.resolve().relative_to(ROOT.resolve()).as_posix()
    except ValueError:
        return str(path)


def check_path_allowed(path: Path) -> Path:
    """Refuse a path in a default-denied human-proof tree before any read."""
    resolved = Path(os.path.realpath(os.fspath(path)))
    label = resolved.as_posix()
    # Also check the unresolved form so a symlink path cannot hide the region.
    raw = Path(os.path.abspath(os.fspath(path))).as_posix()
    for pattern in FORBIDDEN_PATH_PATTERNS:
        if pattern.search(label) or pattern.search(raw):
            raise ForbiddenProofAccess(
                "forbidden-proof-access", f"refusing to read protected path {raw}"
            )
    return resolved


def read_text_allowed(path: Path) -> str:
    check_path_allowed(path)
    try:
        return path.read_text(encoding="utf-8")
    except OSError as exc:
        raise MalformedInput("unreadable-input", f"{_display(path)}: {exc}") from exc


def read_bytes_allowed(path: Path) -> bytes:
    check_path_allowed(path)
    try:
        return path.read_bytes()
    except OSError as exc:
        raise MalformedInput("unreadable-input", f"{_display(path)}: {exc}") from exc


# ---------------------------------------------------------------------------
# Row manifest and source parsing
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class Row:
    task: str
    arch: str
    object_path: Path
    object_sha256: str
    statement_path: Path
    statement_sha256: str
    source_path: Path
    source_text: str
    instructions: tuple[str, ...]
    instruction_line_indices: tuple[int, ...]
    source_sha256: str

    def to_json(self) -> dict[str, Any]:
        return {
            "task": self.task,
            "arch": self.arch,
            "object_path": _display(self.object_path),
            "object_sha256": self.object_sha256,
            "statement_path": _display(self.statement_path),
            "statement_sha256": self.statement_sha256,
            "source_path": _display(self.source_path),
            "source_sha256": self.source_sha256,
            "instruction_count": len(self.instructions),
        }


def load_manifest_entry(manifest_path: Path, task: str) -> dict[str, Any]:
    text = read_text_allowed(manifest_path)
    try:
        data = json.loads(text)
    except ValueError as exc:
        raise MalformedManifest("malformed-manifest", f"{_display(manifest_path)}: {exc}") from exc
    if not isinstance(data, dict):
        raise MalformedManifest("malformed-manifest", "manifest root must be an object")
    tasks = data.get("tasks")
    if not isinstance(tasks, list):
        raise MalformedManifest("malformed-manifest", "manifest has no tasks array")
    matches = [entry for entry in tasks if isinstance(entry, dict) and entry.get("task") == task]
    if not matches:
        raise MalformedManifest("unknown-task", f"task {task!r} not in {_display(manifest_path)}")
    if len(matches) > 1:
        raise MalformedManifest("duplicate-task", f"task {task!r} appears multiple times")
    entry = matches[0]
    for field in ("arch", "object_path", "object_sha256", "statement_path", "statement_sha256"):
        value = entry.get(field)
        if not isinstance(value, str) or not value:
            raise MalformedManifest("malformed-manifest", f"entry missing {field}")
    for field in ("object_sha256", "statement_sha256"):
        value = entry[field]
        if not re.fullmatch(r"[0-9a-f]{64}", value):
            raise MalformedManifest("malformed-manifest", f"entry has invalid {field}")
    if entry["arch"] != "arm":
        raise MalformedManifest(
            "unsupported-arch", f"harness models arm straight-line routines only, got {entry['arch']!r}"
        )
    return entry


def extract_instructions(source_text: str) -> tuple[tuple[str, ...], tuple[int, ...]]:
    """Extract instruction text and line indices from an assembly source."""
    instructions: list[str] = []
    line_indices: list[int] = []
    for index, raw in enumerate(source_text.splitlines()):
        stripped = raw.strip()
        if not stripped or stripped.startswith("//") or stripped.startswith("."):
            continue
        if stripped.startswith("#") or stripped.endswith(":"):
            continue
        code = raw.split("//", 1)[0].strip()
        if not code:
            continue
        if not MNEMONIC_RE.match(code):
            raise MalformedSource("malformed-source", f"line {index + 1}: {raw!r}")
        instructions.append(code)
        line_indices.append(index)
    if not instructions:
        raise MalformedSource("empty-source", "assembly source has no instructions")
    return tuple(instructions), tuple(line_indices)


def load_row(
    manifest_path: Path,
    task: str,
    source_path: Path,
    object_path: Path | None = None,
    statement_path: Path | None = None,
) -> Row:
    entry = load_manifest_entry(manifest_path, task)
    manifest_dir = manifest_path.resolve().parent
    resolved_statement = statement_path or (manifest_dir / entry["statement_path"])
    resolved_object = object_path or (manifest_dir / entry["object_path"])
    check_path_allowed(resolved_statement)
    check_path_allowed(resolved_object)
    check_path_allowed(source_path)
    if resolved_statement.is_file():
        actual_statement_sha = sha256_file(resolved_statement)
        if actual_statement_sha != entry["statement_sha256"]:
            raise MalformedManifest(
                "statement-digest-mismatch",
                f"supplied statement {actual_statement_sha} != manifest {entry['statement_sha256']}",
            )
    else:
        raise MalformedInput("missing-statement", _display(resolved_statement))
    if resolved_object.is_file():
        actual_object_sha = sha256_file(resolved_object)
        if actual_object_sha != entry["object_sha256"]:
            raise MalformedManifest(
                "object-digest-mismatch",
                f"supplied object {actual_object_sha} != manifest {entry['object_sha256']}",
            )
    else:
        raise MalformedInput("missing-object", _display(resolved_object))
    source_text = read_text_allowed(source_path)
    instructions, line_indices = extract_instructions(source_text)
    try:
        cc.compile_routine(source_path.stem, entry["arch"], list(instructions))
    except cc.Refusal as exc:
        raise MalformedSource("uncompilable-source", f"{exc.reason}: {exc.detail}") from exc
    return Row(
        task=task,
        arch=entry["arch"],
        object_path=resolved_object,
        object_sha256=entry["object_sha256"],
        statement_path=resolved_statement,
        statement_sha256=entry["statement_sha256"],
        source_path=source_path,
        source_text=source_text,
        instructions=instructions,
        instruction_line_indices=line_indices,
        source_sha256=sha256_bytes(source_text.encode("utf-8")),
    )


# ---------------------------------------------------------------------------
# Instruction mutation generation
# ---------------------------------------------------------------------------


def _split_instruction(inst: str) -> tuple[str, list[str]]:
    match = MNEMONIC_RE.match(inst.strip())
    if not match:
        raise MalformedSource("malformed-instruction", inst)
    mnemonic = match.group(1)
    operand_text = (match.group(2) or "").strip()
    if not operand_text:
        return mnemonic, []
    # Generated rows use simple comma-separated operands without brackets
    # containing commas.  Split at top-level commas for safety.
    parts: list[str] = []
    depth = 0
    current: list[str] = []
    for ch in operand_text:
        if ch == "[":
            depth += 1
        elif ch == "]":
            depth -= 1
        if ch == "," and depth == 0:
            parts.append("".join(current).strip())
            current = []
        else:
            current.append(ch)
    tail = "".join(current).strip()
    if tail:
        parts.append(tail)
    return mnemonic, parts


def _format_instruction(mnemonic: str, operands: list[str]) -> str:
    return mnemonic if not operands else f"{mnemonic} " + ", ".join(operands)


def _parse_mem_operand(text: str) -> tuple[str, int] | None:
    match = re.fullmatch(r"\[\s*(x(?:[0-9]|[12][0-9]|30))\s*(?:,\s*#(0x[0-9a-fA-F]+|[0-9]+))?\s*\]", text.strip())
    if not match:
        return None
    base = match.group(1)
    offset = int(match.group(2), 0) if match.group(2) else 0
    if offset < 0 or offset % 8 != 0:
        return None
    return base, offset


CONDITION_OPPOSITE = {
    "eq": "ne", "ne": "eq",
    "cs": "cc", "hs": "lo", "cc": "cs", "lo": "hs",
    "mi": "pl", "pl": "mi",
    "vs": "vc", "vc": "vs",
    "hi": "ls", "ls": "hi",
    "ge": "lt", "lt": "ge",
    "gt": "le", "le": "gt",
}


def flip_instruction(inst: str, width: int) -> str | None:
    """Return one deterministic semantics-changing flip of ``inst`` or None."""
    mnemonic, operands = _split_instruction(inst)
    if mnemonic in ("ldr", "str") and len(operands) == 2:
        mem = _parse_mem_operand(operands[1])
        if mem is None:
            return None
        base, offset = mem
        next_offset = ((offset // 8 + 1) % width) * 8
        mem_text = f"[{base}]" if next_offset == 0 else f"[{base}, #0x{next_offset:x}]"
        return _format_instruction(mnemonic, [operands[0], mem_text])
    if mnemonic in ("ldp", "stp") and len(operands) == 3:
        mem = _parse_mem_operand(operands[2])
        if mem is None:
            return None
        base, offset = mem
        next_offset = ((offset // 8 + 1) % width) * 8
        mem_text = f"[{base}]" if next_offset == 0 else f"[{base}, #0x{next_offset:x}]"
        return _format_instruction(
            mnemonic, [operands[0], operands[1], mem_text]
        )
    if mnemonic == "mul" and len(operands) == 3:
        return _format_instruction("umulh", operands)
    if mnemonic == "umulh" and len(operands) == 3:
        return _format_instruction("mul", operands)
    if mnemonic == "adds" and len(operands) == 3:
        return _format_instruction("subs", operands)
    if mnemonic == "subs" and len(operands) == 3:
        return _format_instruction("adds", operands)
    if mnemonic == "add" and len(operands) == 3:
        return _format_instruction("sub", operands)
    if mnemonic == "sub" and len(operands) == 3:
        return _format_instruction("add", operands)
    if mnemonic == "adc" and len(operands) == 3:
        return _format_instruction("add", operands)
    if mnemonic == "adcs" and len(operands) == 3:
        return _format_instruction("adds", operands)
    if mnemonic == "sbc" and len(operands) == 3:
        return _format_instruction("sub", operands)
    if mnemonic == "sbcs" and len(operands) == 3:
        return _format_instruction("subs", operands)
    if mnemonic in ("cmp", "cmn") and len(operands) == 2:
        return _format_instruction("cmn" if mnemonic == "cmp" else "cmp", operands)
    if mnemonic == "csel" and len(operands) == 4:
        opposite = CONDITION_OPPOSITE.get(operands[3].strip().lower())
        if opposite is None:
            return None
        return _format_instruction(
            "csel", [operands[0], operands[1], operands[2], opposite]
        )
    if mnemonic in ("and", "orr", "eor") and len(operands) == 3:
        cycle = {"and": "orr", "orr": "eor", "eor": "and"}
        return _format_instruction(cycle[mnemonic], operands)
    if mnemonic == "mov" and len(operands) == 2:
        dest, source = operands
        if source == "xzr":
            return _format_instruction("mov", [dest, "x1"])
        if REG_RE.match(source) and dest != source:
            # Deterministically choose a different register in the live set.
            return _format_instruction("mov", [dest, "x21"])
        if source.startswith("#"):
            try:
                value = int(source[1:].strip(), 0)
            except ValueError:
                return None
            return _format_instruction("mov", [dest, f"#{(value + 1) & MASK64}"])
    return None


def _register_tokens(operands: list[str]) -> set[str]:
    regs: set[str] = set()
    for operand in operands:
        for token in re.findall(
            r"(?:x(?:[12][0-9]|30|[0-9])|xzr)(?![0-9])", operand
        ):
            if token != "xzr":
                regs.add(token)
    return regs


def instruction_effects(inst: str) -> dict[str, Any]:
    """Read/write registers, flags and memory for a simple straight-line op."""
    mnemonic, operands = _split_instruction(inst)
    reads: set[str] = set()
    writes: set[str] = set()
    flag_read = False
    flag_write = False
    mem_base: str | None = None
    is_store = False
    is_load = False
    if mnemonic in ("ldr", "str") and len(operands) == 2:
        data_reg = operands[0].strip()
        mem = _parse_mem_operand(operands[1])
        if mem:
            base, _ = mem
            if base != "xzr":
                reads.add(base)
            mem_base = base
        if mnemonic == "ldr":
            if data_reg != "xzr":
                writes.add(data_reg)
            is_load = True
        else:
            if data_reg != "xzr":
                reads.add(data_reg)
            is_store = True
        return {
            "reads": reads,
            "writes": writes,
            "flag_read": False,
            "flag_write": False,
            "mem_base": mem_base,
            "is_load": is_load,
            "is_store": is_store,
        }
    if mnemonic in ("ldp", "stp") and len(operands) == 3:
        reg_a = operands[0].strip()
        reg_b = operands[1].strip()
        mem = _parse_mem_operand(operands[2])
        if mem:
            base, _ = mem
            if base != "xzr":
                reads.add(base)
            mem_base = base
        if mnemonic == "ldp":
            for data_reg in (reg_a, reg_b):
                if data_reg != "xzr":
                    writes.add(data_reg)
            is_load = True
        else:
            for data_reg in (reg_a, reg_b):
                if data_reg != "xzr":
                    reads.add(data_reg)
            is_store = True
        return {
            "reads": reads,
            "writes": writes,
            "flag_read": False,
            "flag_write": False,
            "mem_base": mem_base,
            "is_load": is_load,
            "is_store": is_store,
        }
    if mnemonic == "ret" or mnemonic == "nop":
        return {
            "reads": reads,
            "writes": writes,
            "flag_read": False,
            "flag_write": False,
            "mem_base": None,
            "is_load": False,
            "is_store": False,
        }
    if mnemonic in ("cmp", "cmn"):
        reads |= _register_tokens(operands)
        flag_write = True
    elif mnemonic == "csel" and len(operands) == 4:
        if operands[0] != "xzr":
            writes.add(operands[0])
        reads |= _register_tokens(operands[1:3])
        flag_read = True
    else:
        if operands:
            dest = operands[0].strip()
            if dest != "xzr":
                writes.add(dest)
            source_regs = _register_tokens(operands[1:])
            # A source that is also the destination is a read (e.g. adds x21, x21, x20).
            if dest in source_regs:
                reads.add(dest)
            reads |= source_regs
        if mnemonic in ("adds", "subs", "adcs", "sbcs"):
            flag_write = True
        if mnemonic in ("adc", "sbcs", "csel"):
            flag_read = True
    return {
        "reads": reads,
        "writes": writes,
        "flag_read": flag_read,
        "flag_write": flag_write,
        "mem_base": mem_base,
        "is_load": is_load,
        "is_store": is_store,
    }


def is_live_instruction(instructions: tuple[str, ...], index: int) -> bool:
    """True when the instruction writes something observable or read later."""
    effects = instruction_effects(instructions[index])
    if effects["is_store"]:
        return True
    if not effects["writes"] and not effects["flag_write"]:
        return False
    later_reads: set[str] = set()
    later_flag_read = False
    for later in instructions[index + 1 :]:
        le = instruction_effects(later)
        later_reads |= le["reads"]
        later_flag_read = later_flag_read or le["flag_read"]
        if later.startswith("ret"):
            break
    return bool(effects["writes"] & later_reads) or (
        effects["flag_write"] and later_flag_read
    )


def instructions_conflict(first: str, second: str) -> bool:
    """True when swapping adjacent ``first`` and ``second`` changes semantics."""
    a = instruction_effects(first)
    b = instruction_effects(second)
    if a["writes"] & (b["reads"] | b["writes"]):
        return True
    if a["reads"] & b["writes"]:
        return True
    if a["flag_write"] and (b["flag_read"] or b["flag_write"]):
        return True
    if b["flag_write"] and a["flag_read"]:
        return True
    if (a["is_store"] or b["is_store"]) and a["mem_base"] is not None:
        if a["mem_base"] == b["mem_base"]:
            return True
    return False


@dataclass(frozen=True)
class Mutant:
    id: str
    operator: str
    index: int
    category: str
    description: str
    original: tuple[str, ...]
    mutated: tuple[str, ...]
    instructions: tuple[str, ...]
    canonical_sha256: str

    def to_json(self) -> dict[str, Any]:
        return {
            "id": self.id,
            "operator": self.operator,
            "index": self.index,
            "category": self.category,
            "description": self.description,
            "original": list(self.original),
            "mutated": list(self.mutated),
            "instructions_sha256": self.canonical_sha256,
            "instruction_count": len(self.instructions),
        }


def _canonical_instructions(instructions: tuple[str, ...]) -> str:
    return "\n".join(instructions) + "\n"


def _validate_instructions(instructions: tuple[str, ...]) -> None:
    try:
        cc.compile_routine("mutant", "arm", list(instructions))
    except cc.Refusal as exc:
        raise MalformedSource(
            "uncompilable-instructions", f"{exc.reason}: {exc.detail}"
        ) from exc


def generate_mutants(
    instructions: tuple[str, ...], width: int, *, include_swaps: bool = True
) -> tuple[list[Mutant], list[dict[str, Any]]]:
    if not isinstance(width, int) or width < 1:
        raise MalformedInput("bad-width", "width must be a positive integer")
    if not instructions:
        raise MalformedSource("empty-routine", "no instructions")
    if instructions[-1] != "ret":
        raise MalformedSource("missing-ret", "last instruction must be ret")
    _validate_instructions(instructions)
    excluded: list[dict[str, Any]] = []
    live_indices: list[int] = []
    for index in range(len(instructions) - 1):
        if is_live_instruction(instructions, index):
            live_indices.append(index)
        else:
            excluded.append(
                {
                    "index": index,
                    "instruction": instructions[index],
                    "reason": "dead: writes are not read by any later instruction and it is not a store",
                }
            )
    mutants: list[Mutant] = []
    seen: set[tuple[str, tuple[str, ...]]] = set()

    def add(operator: str, index: int, category: str, description: str,
            original: tuple[str, ...], mutated: tuple[str, ...],
            new_instructions: tuple[str, ...]) -> None:
        key = (operator, new_instructions)
        if key in seen or new_instructions == instructions:
            return
        _validate_instructions(new_instructions)
        seen.add(key)
        digest = sha256_bytes(_canonical_instructions(new_instructions).encode("utf-8"))
        mutants.append(
            Mutant(
                id="",
                operator=operator,
                index=index,
                category=category,
                description=description,
                original=original,
                mutated=mutated,
                instructions=new_instructions,
                canonical_sha256=digest,
            )
        )

    for index in live_indices:
        original = instructions[index]
        new_list = list(instructions)
        del new_list[index]
        add(
            "drop",
            index,
            _split_instruction(original)[0],
            f"drop instruction {index}: {original}",
            (original,),
            ("<dropped>",),
            tuple(new_list),
        )
    for index in live_indices:
        original = instructions[index]
        flipped = flip_instruction(original, width)
        if flipped is None or flipped == original:
            continue
        new_list = list(instructions)
        new_list[index] = flipped
        add(
            "flip",
            index,
            _split_instruction(original)[0],
            f"flip instruction {index}: {original} -> {flipped}",
            (original,),
            (flipped,),
            tuple(new_list),
        )
    if include_swaps:
        for index in range(len(instructions) - 2):
            if index not in live_indices or index + 1 not in live_indices:
                continue
            first, second = instructions[index], instructions[index + 1]
            if not instructions_conflict(first, second):
                continue
            new_list = list(instructions)
            new_list[index], new_list[index + 1] = second, first
            add(
                "swap",
                index,
                f"{_split_instruction(first)[0]}+{_split_instruction(second)[0]}",
                f"swap dependent instructions {index},{index + 1}: {first} ; {second}",
                (first, second),
                (second, first),
                tuple(new_list),
            )
    mutants.sort(key=lambda m: (["drop", "flip", "swap"].index(m.operator), m.index, m.description))
    ordered: list[Mutant] = []
    for number, mutant in enumerate(mutants, start=1):
        ordered.append(
            Mutant(
                id=f"M{number:03d}",
                operator=mutant.operator,
                index=mutant.index,
                category=mutant.category,
                description=mutant.description,
                original=mutant.original,
                mutated=mutant.mutated,
                instructions=mutant.instructions,
                canonical_sha256=mutant.canonical_sha256,
            )
        )
    return ordered, excluded


def render_mutant_source(source_text: str, row: Row, instructions: tuple[str, ...]) -> str:
    """Replace/drop only instruction lines, preserving comments and directives."""
    lines = source_text.splitlines()
    replacements: dict[int, str] = {}
    drop_line: int | None = None
    if len(instructions) == len(row.instructions):
        for line_index, original, mutated in zip(
            row.instruction_line_indices, row.instructions, instructions
        ):
            if original != mutated:
                replacements[line_index] = mutated
    elif len(instructions) == len(row.instructions) - 1:
        drop_index = None
        for index in range(len(row.instructions)):
            if row.instructions[:index] + row.instructions[index + 1 :] == instructions:
                drop_index = index
                break
        if drop_index is None:
            raise MalformedSource(
                "instruction-count", "mutant differs in more than one dropped instruction"
            )
        drop_line = row.instruction_line_indices[drop_index]
    else:
        raise MalformedSource("instruction-count", "mutant instruction count changed")
    for line_index, instruction in replacements.items():
        raw = lines[line_index]
        indent = raw[: len(raw) - len(raw.lstrip())]
        comment_pos = raw.find("//")
        comment = raw[comment_pos:] if comment_pos >= 0 else ""
        if comment:
            lines[line_index] = f"{indent}{instruction}\t{comment}"
        else:
            lines[line_index] = f"{indent}{instruction}"
    if drop_line is not None:
        del lines[drop_line]
    return "\n".join(lines) + ("\n" if source_text.endswith("\n") else "")


def select_kernel_subset(
    mutants: list[Mutant],
    max_count: int = 5,
    eligible_ids: set[str] | None = None,
) -> list[Mutant]:
    """Deterministic bounded representative subset covering operators and classes."""
    if max_count < 1:
        raise MalformedInput("bad-limit", "max_count must be >= 1")
    pool = [
        mutant
        for mutant in mutants
        if eligible_ids is None or mutant.id in eligible_ids
    ]
    preferences = [
        ("flip", "ldr"),
        ("flip", "mul"),
        ("flip", "adc"),
        ("drop", "str"),
        ("flip", "adds"),
        ("swap", None),
        ("drop", "mul"),
        ("flip", "store"),
    ]
    selected: list[Mutant] = []
    used: set[str] = set()
    for operator, category in preferences:
        for mutant in pool:
            if mutant.id in used:
                continue
            if mutant.operator != operator:
                continue
            if category is not None and mutant.category != category:
                continue
            selected.append(mutant)
            used.add(mutant.id)
            break
        if len(selected) >= max_count:
            break
    if len(selected) < max_count:
        for mutant in pool:
            if mutant.id in used:
                continue
            selected.append(mutant)
            used.add(mutant.id)
            if len(selected) >= max_count:
                break
    return selected


# ---------------------------------------------------------------------------
# Concrete specification task for the private cmul dev row
# ---------------------------------------------------------------------------


class CmulDevTask:
    """Concrete oracle task for ``z[0..n-1] = (val c * a) MOD (2^(64n)-1)``."""

    family = "cmul_dev_mersenne"
    arch = "arm"
    default_alias_modes = ("disjoint", "exact_x", "forward_x", "backward_x")

    def __init__(
        self,
        instructions: tuple[str, ...] | list[str],
        width: int = DEFAULT_WIDTH,
        guard_bits: int = DEFAULT_GUARD_BITS,
        name: str = "cmul_dev",
    ) -> None:
        if not isinstance(width, int) or width < 2:
            raise MalformedInput("bad-width", "width must be an integer >= 2")
        if not isinstance(guard_bits, int) or guard_bits < 64 or guard_bits > 64 * width:
            raise MalformedInput("bad-guard", "guard_bits out of range")
        self.width = width
        self.guard_bits = guard_bits
        self.modulus = (1 << (64 * width)) - 1
        self.name = name
        self.routine = cc.compile_routine(name, "arm", list(instructions))
        self.alias_modes = self.default_alias_modes
        self.word_count = 1 + width  # c, a_0 .. a_{n-1}
        self.x_base = 0x10000
        self.z_disjoint = 0x30000
        self.z_sentinel = 0x5A5A5A5A5A5A5A5A

    def _bases(self, alias_mode: str) -> tuple[int, int]:
        if alias_mode == "disjoint":
            return self.x_base, self.z_disjoint
        if alias_mode == "exact_x":
            return self.x_base, self.x_base
        if alias_mode == "forward_x":
            return self.x_base, self.x_base + 8
        if alias_mode == "backward_x":
            return self.x_base, self.x_base - 8
        raise cc.MalformedInput("bad-alias-mode", f"unknown alias mode {alias_mode!r}")

    def _split_values(self, values: tuple[int, ...]) -> tuple[int, int]:
        if len(values) != self.word_count:
            raise cc.MalformedInput(
                "bad-values", f"expected {self.word_count} words, got {len(values)}"
            )
        checked: list[int] = []
        for value in values:
            if not isinstance(value, int) or isinstance(value, bool) or value < 0 or value > MASK64:
                raise cc.MalformedInput("bad-values", "each word must be in [0, 2^64)")
            checked.append(value)
        c = checked[0]
        a = 0
        for i, limb in enumerate(checked[1:]):
            a |= limb << (64 * i)
        if a >= (1 << self.guard_bits):
            raise cc.MalformedInput(
                "precondition-violated",
                f"a={a:#x} is not below 2^{self.guard_bits}",
            )
        return c, a

    def reference(self, values: tuple[int, ...]) -> tuple[int, ...]:
        c, a = self._split_values(values)
        return cc._limbs((c * a) % self.modulus, self.width)

    def build_case(
        self, values: tuple[int, ...], alias_mode: str, input_kind: str = "constructed"
    ) -> cc.InputCase:
        c, a = self._split_values(values)
        x_base, z_base = self._bases(alias_mode)
        memory: dict[int, int] = {}
        for i, limb in enumerate(cc._limbs(a, self.width)):
            cc._write64(memory, x_base + 8 * i, limb)
        if alias_mode == "disjoint":
            for i in range(self.width):
                cc._write64(memory, z_base + 8 * i, self.z_sentinel)
        regs = [0] * 32
        # Nonzero deterministic values for caller-saved/callee-saved registers
        # not named by the ABI, so an uninitialised read is observable.
        pattern = 0x9E3779B97F4A7C15
        for index in range(1, 31):
            regs[index] = (pattern * (index + 1)) & MASK64
        regs[0] = z_base
        regs[1] = c
        regs[2] = x_base
        # The theorem does not constrain entry flags.  Exercise both CF=0 and
        # CF=1 so a dropped instruction before the first flag-setting op is
        # observable rather than hidden by a zero-initialised flag state.
        if input_kind == "carry":
            carry_in = 1
        elif input_kind == "random":
            carry_in = values[0] & 1
        else:
            carry_in = 1 if (values[0] & 1 and values[1] & 1) else 0
        flags = {"N": 0, "Z": 0, "C": carry_in, "V": 0}
        return cc.InputCase(
            values=tuple(values),
            alias_mode=alias_mode,
            registers=regs,
            memory=memory,
            output_addr=z_base,
            output_limbs=self.width,
            input_kind=input_kind,
            flags=flags,
        )

    def observe(self, execution: cc.Execution, case: cc.InputCase) -> tuple[int, ...]:
        return tuple(
            cc._read64(execution.memory, case.output_addr + 8 * i)
            for i in range(case.output_limbs)
        )

    def describe(self, values: tuple[int, ...]) -> dict[str, Any]:
        c = values[0]
        return {
            "c": c,
            "a_limbs": list(values[1:]),
            "modulus": f"2^{64 * self.width} - 1",
            "precondition": f"a < 2^{self.guard_bits}",
        }

    def boundary_cases(self) -> list[tuple[str, tuple[int, ...]]]:
        n = self.width
        top_zero = 0  # last limb must be 0 for a < 2^(64*(n-1))
        max_guard_limbs = tuple([MASK64] * (n - 1) + [top_zero])
        zero_a = (0,) * n
        one_a = (1,) + (0,) * (n - 1)
        cases: list[tuple[str, tuple[int, ...]]] = [
            ("zero", (0,) + zero_a),
            ("c_one_a_one", (1,) + one_a),
            ("c_max_a_one", (MASK64,) + one_a),
            ("c_one_a_max_guard", (1,) + max_guard_limbs),
            ("c_max_a_max_guard", (MASK64,) + max_guard_limbs),
            ("c_max_a_zero", (MASK64,) + zero_a),
            ("c_one_a_zero", (1,) + zero_a),
        ]
        for i in range(n - 1):
            limb = [0] * n
            limb[i] = 1
            cases.append((f"a_bit_{i}", (1,) + tuple(limb)))
            cases.append((f"a_max_{i}", (MASK64,) + tuple([MASK64 if j == i else 0 for j in range(n)])))
            high = [0] * n
            high[i] = 1 << 63
            cases.append((f"a_high_{i}", (1,) + tuple(high)))
        alt_a = tuple([0xAAAAAAAAAAAAAAAA] * (n - 1) + [0])
        alt2_a = tuple([0x5555555555555555] * (n - 1) + [0])
        cases.extend(
            [
                ("alternating", (0xAAAAAAAAAAAAAAAA,) + alt_a),
                ("alternating2", (0x5555555555555555,) + alt2_a),
                ("alternating_mix", (0xAAAAAAAAAAAAAAAA,) + alt2_a),
            ]
        )
        unique: list[tuple[str, tuple[int, ...]]] = []
        seen: set[tuple[int, ...]] = set()
        for label, values in cases:
            if values not in seen:
                seen.add(values)
                unique.append((label, values))
        return unique

    def carry_cases(self) -> list[tuple[str, tuple[int, ...]]]:
        n = self.width
        cases: list[tuple[str, tuple[int, ...]]] = []
        for i in range(n - 1):
            a = [0] * n
            a[i] = MASK64
            cases.append((f"max_limb_{i}_c_max", (MASK64,) + tuple(a)))
            a2 = [MASK64 - 1] * n
            a2[-1] = 0
            cases.append((f"near_max_guard_c_max_{i}", (MASK64,) + tuple(a2)))
        cases.append(("carry_chain_2", (MASK64,) + tuple([MASK64] * (n - 1) + [0])))
        cases.append(("c_mid", (1 << 32,) + tuple([MASK64] * (n - 1) + [0])))
        cases.append(("c_mid_minus", ((1 << 32) - 1,) + tuple([MASK64] * (n - 1) + [0])))
        unique: list[tuple[str, tuple[int, ...]]] = []
        seen: set[tuple[int, ...]] = set()
        for label, values in cases:
            if values not in seen:
                seen.add(values)
                unique.append((label, values))
        return unique

    def random_values(self, rng: random.Random) -> tuple[int, ...]:
        c = rng.getrandbits(64)
        limbs = [rng.getrandbits(64) for _ in range(self.width)]
        limbs[-1] = 0  # precondition a < 2^(64*(n-1))
        return (c,) + tuple(limbs)

    def rebuild_case(self, values: tuple[int, ...], alias_mode: str, input_kind: str) -> cc.InputCase:
        return self.build_case(values, alias_mode, input_kind)


# ---------------------------------------------------------------------------
# Fast concrete search results
# ---------------------------------------------------------------------------


def summarize_counterexample(result: dict[str, Any]) -> dict[str, Any] | None:
    cex = result.get("counterexample")
    if not isinstance(cex, dict):
        return None
    return {
        "alias_mode": cex.get("alias_mode"),
        "input_kind": cex.get("input_kind"),
        "values_hex": cex.get("values_hex"),
        "expected_hex": cex.get("expected_hex"),
        "observed_hex": cex.get("observed_hex"),
        "minimized": cex.get("minimized"),
        "minimization": cex.get("minimization"),
    }


def fast_search_one(
    instructions: tuple[str, ...],
    *,
    width: int = DEFAULT_WIDTH,
    guard_bits: int = DEFAULT_GUARD_BITS,
    seed: int = 11708,
    random_cases: int = 32,
    max_cases: int | None = None,
    minimize: bool = True,
    name: str = "cmul_dev",
) -> dict[str, Any]:
    task = CmulDevTask(instructions, width=width, guard_bits=guard_bits, name=name)
    config = cc.SearchConfig(
        seed=seed,
        random_cases=random_cases,
        max_cases=max_cases,
        minimize=minimize,
    )
    result = cc.search_counterexample(task, config)
    return {
        "schema": RESULT_SCHEMA,
        "task": name,
        "routine_sha256": result["routine_sha256"],
        "instruction_count": result["instruction_count"],
        "status": result["status"],
        "rejected": result["rejected"],
        "proves_correct": result["proves_correct"],
        "bounded": result["bounded"],
        "coverage_limited": result["coverage_limited"],
        "budget_exhausted": result["budget_exhausted"],
        "cases_run": result["cases_run"],
        "cases_planned": result["cases_planned"],
        "detection_ms": result["detection_ms"],
        "total_ms": result["total_ms"],
        "counterexample": summarize_counterexample(result),
        "coverage": result["coverage"],
        "limits": result["limits"],
    }


def classify_survivor(
    mutant: Mutant,
    instructions: tuple[str, ...],
    width: int,
    guard_bits: int,
) -> str:
    """Record why a surviving mutant is equivalent under this row's spec."""
    total = len(instructions)
    # The final limb block (mul/umulh/adds/adc/mov/str) is six instructions
    # before ret.  Under a guard of at most 64*(width-1) bits the top input
    # limb is zero, so the top high-product path cannot affect the output.
    top_limb_start = max(0, total - 7)
    if mutant.index >= top_limb_start and guard_bits <= 64 * (width - 1):
        return (
            "equivalent survivor: top input limb is 0 under the stated guard "
            f"a < 2 EXP {guard_bits}, and the final carry register x22/x20 writes "
            "are not stored, so this top-limb high/mul/adc/order change is "
            "unobservable; recorded as a defect-ledger entry, not a spec gap"
        )
    if 7 <= mutant.index <= 12:
        return (
            "equivalent survivor: first limb runs after mov x20,xzr with x20=0 "
            "and adds of a low product plus zero cannot set carry, so the "
            "adc/add/drop/order change in the first-limb carry block is "
            "unobservable; recorded as a defect-ledger entry, not a spec gap"
        )
    return (
        "surviving mutant after bounded concrete search; unresolved whether "
        "equivalent or a specification gap"
    )


def fast_evaluate_row(
    row: Row,
    mutants: list[Mutant],
    *,
    seed: int = 11708,
    random_cases: int = 32,
    width: int = DEFAULT_WIDTH,
    guard_bits: int = DEFAULT_GUARD_BITS,
) -> dict[str, Any]:
    baseline = fast_search_one(
        row.instructions,
        width=width,
        guard_bits=guard_bits,
        seed=seed,
        random_cases=random_cases,
        name=row.task,
    )
    mutant_results: list[dict[str, Any]] = []
    killed = 0
    survivors: list[dict[str, Any]] = []
    for mutant in mutants:
        try:
            result = fast_search_one(
                mutant.instructions,
                width=width,
                guard_bits=guard_bits,
                seed=seed,
                random_cases=random_cases,
                name=mutant.id,
            )
        except cc.Refusal as exc:
            entry = {
                "id": mutant.id,
                "operator": mutant.operator,
                "category": mutant.category,
                "description": mutant.description,
                "status": "refused",
                "refusal": {"reason": exc.reason, "detail": exc.detail},
                "killed_fast": False,
            }
            mutant_results.append(entry)
            survivors.append(entry)
            continue
        if result["status"] == "counterexample":
            killed += 1
            entry = {
                "id": mutant.id,
                "operator": mutant.operator,
                "category": mutant.category,
                "description": mutant.description,
                "status": "counterexample",
                "killed_fast": True,
                "cases_run": result["cases_run"],
                "cases_planned": result["cases_planned"],
                "detection_ms": result["detection_ms"],
                "counterexample": result["counterexample"],
                "proves_correct": False,
                "bounded": True,
            }
        else:
            entry = {
                "id": mutant.id,
                "operator": mutant.operator,
                "category": mutant.category,
                "description": mutant.description,
                "status": result["status"],
                "killed_fast": False,
                "cases_run": result["cases_run"],
                "cases_planned": result["cases_planned"],
                "budget_exhausted": result["budget_exhausted"],
                "proves_correct": False,
                "bounded": True,
                "defect": classify_survivor(
                    mutant,
                    row.instructions,
                    width,
                    guard_bits,
                ),
                "equivalence_reason": classify_survivor(
                    mutant,
                    row.instructions,
                    width,
                    guard_bits,
                ),
            }
            survivors.append(entry)
        mutant_results.append(entry)
    total = len(mutants)
    return {
        "schema": SCHEMA,
        "task": row.task,
        "row": row.to_json(),
        "seed": seed,
        "random_cases": random_cases,
        "width": width,
        "guard_bits": guard_bits,
        "baseline": baseline,
        "baseline_proves_correct": False,
        "mutant_count": total,
        "killed_fast": killed,
        "survived_fast": total - killed,
        "fast_mutation_score": f"{killed}/{total}",
        "mutants": mutant_results,
        "survivors": survivors,
        "limits": [
            "fast concrete search is a bounded development oracle, not a proof of correctness",
            "mutants not in the kernel subset are labelled counterexample-search-only",
            "no coverage, reserve, admission or soundness claim is made",
        ],
    }


# ---------------------------------------------------------------------------
# Statement mutation and refusal checks
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class StatementMutant:
    id: str
    operator: str
    description: str
    old_text: str
    new_text: str
    statement: str
    statement_sha256: str

    def to_json(self) -> dict[str, Any]:
        return {
            "id": self.id,
            "operator": self.operator,
            "description": self.description,
            "old_text": self.old_text,
            "new_text": self.new_text,
            "statement_sha256": self.statement_sha256,
        }


def generate_statement_mutants(statement_text: str) -> list[StatementMutant]:
    if not isinstance(statement_text, str) or not statement_text.strip():
        raise MalformedInput("empty-statement", "statement text is empty")
    replacements = [
        (
            "S1",
            "weaken_conclusion",
            "weaken the exact output equality to the implied 384-bit range bound",
            "bignum_from_memory (z,6) s =\n                       (val c * a) MOD p_cmul_dev_n6",
            "bignum_from_memory (z,6) s < 2 EXP 384",
        ),
        (
            "S2",
            "loosen_precondition",
            "loosen a < 2 EXP 320 to a < 2 EXP 384 (assume less about the input)",
            "a < 2 EXP 320",
            "a < 2 EXP 384",
        ),
    ]
    mutants: list[StatementMutant] = []
    for ident, operator, description, old, new in replacements:
        count = statement_text.count(old)
        if count != 1:
            raise MalformedInput(
                "statement-pattern",
                f"{operator}: expected exactly one occurrence of {old!r}, found {count}",
            )
        mutated = statement_text.replace(old, new, 1)
        if mutated == statement_text:
            raise MalformedInput("statement-no-change", f"{operator} did not change the statement")
        mutants.append(
            StatementMutant(
                id=ident,
                operator=operator,
                description=description,
                old_text=old,
                new_text=new,
                statement=mutated,
                statement_sha256=sha256_bytes(mutated.encode("utf-8")),
            )
        )
    return mutants


def statement_refusal_reason(statement_bytes: bytes, manifest_entry: dict[str, Any]) -> str | None:
    expected = manifest_entry.get("statement_sha256")
    if not isinstance(expected, str) or len(expected) != 64:
        return "manifest-statement-digest-missing"
    actual = sha256_bytes(statement_bytes)
    if actual != expected:
        return f"statement-digest-mismatch:{actual}!=manifest:{expected}"
    return None


def run_binding_lookup(
    binding_script: Path,
    manifest: Path,
    task: str,
    query: Path,
) -> dict[str, Any]:
    check_path_allowed(binding_script)
    check_path_allowed(manifest)
    check_path_allowed(query)
    cmd = [
        "bash",
        str(binding_script),
        "lookup",
        "--task",
        task,
        "--manifest",
        str(manifest),
        "--query",
        str(query),
    ]
    proc = subprocess.run(cmd, capture_output=True, text=True, check=False)
    return {
        "command": " ".join(_display(Path(part)) if "/" in part else part for part in cmd),
        "rc": proc.returncode,
        "stdout": proc.stdout.strip(),
        "stderr": proc.stderr.strip(),
        "refused": proc.returncode != 0,
    }


def run_adjudicator_mismatch(
    adjudicator: Path,
    theorem: str,
    mutated_conclusion_sha256: str,
    object_sha256: str,
    answer: Path,
    answer_digest: str,
    transcript: Path,
    source: str,
) -> dict[str, Any]:
    check_path_allowed(adjudicator)
    check_path_allowed(answer)
    check_path_allowed(transcript)
    cmd = [
        str(adjudicator),
        "--theorem",
        theorem,
        "--conclusion-sha256",
        mutated_conclusion_sha256,
        "--object-sha256",
        object_sha256,
        "--answer",
        str(answer),
        "--answer-digest",
        answer_digest,
        "--transcript",
        str(transcript),
        "--exit-code",
        "0",
        "--source",
        source,
    ]
    proc = subprocess.run(cmd, capture_output=True, text=True, check=False)
    return {
        "command": " ".join(part if part.startswith("-") else _display(Path(part)) if "/" in part else part for part in cmd),
        "rc": proc.returncode,
        "stdout": proc.stdout.strip(),
        "stderr": proc.stderr.strip(),
        "refused": proc.returncode != 0,
        "conclusion_mismatch": "ConclusionMismatch" in proc.stderr,
        "mutated_conclusion_sha256": mutated_conclusion_sha256,
    }


def statement_refusal_run(
    statement_path: Path,
    manifest_path: Path,
    task: str,
    *,
    out_dir: Path | None = None,
    binding_script: Path | None = None,
    adjudicator: Path | None = None,
    transcript: Path | None = None,
    answer: Path | None = None,
    object_sha256: str | None = None,
    mutated_digests: dict[str, str] | None = None,
    original_conclusion_sha256: str | None = None,
) -> dict[str, Any]:
    statement_text = read_text_allowed(statement_path)
    entry = load_manifest_entry(manifest_path, task)
    original_refusal = statement_refusal_reason(statement_text.encode("utf-8"), entry)
    if original_refusal is not None:
        raise MalformedInput("original-statement-refused", original_refusal)
    mutants = generate_statement_mutants(statement_text)
    results: list[dict[str, Any]] = []
    if out_dir is not None:
        out_dir.mkdir(parents=True, exist_ok=True)
    for mutant in mutants:
        encoded = mutant.statement.encode("utf-8")
        reason = statement_refusal_reason(encoded, entry)
        if reason is None:
            raise MalformedInput(
                "statement-mutation-not-refused",
                f"{mutant.id} still matches the manifest statement digest",
            )
        record: dict[str, Any] = {
            **mutant.to_json(),
            "local_refusal": reason,
            "refused_by_digest_checker": True,
        }
        if out_dir is not None:
            path = out_dir / f"{mutant.id}.txt"
            path.write_text(mutant.statement, encoding="utf-8")
            record["path"] = _display(path)
        if binding_script is not None:
            if out_dir is None:
                raise MalformedInput("out-dir-required", "binding lookup needs --out-dir to write the mutant query")
            lookup = run_binding_lookup(
                binding_script, manifest_path, task, out_dir / f"{mutant.id}.txt"
            )
            record["binding_lookup"] = lookup
            record["refused_by_binding_checker"] = lookup["rc"] != 0
            if lookup["rc"] == 0:
                raise MalformedInput(
                    "statement-mutation-accepted-by-binding",
                    f"{mutant.id} was accepted by the binding lookup",
                )
        if adjudicator is not None:
            if not (transcript and answer and object_sha256 and mutated_digests):
                raise MalformedInput(
                    "adjudicator-inputs-missing",
                    "adjudicator mismatch check needs --transcript --answer --object-sha256 --mutated-digests",
                )
            digest = mutated_digests.get(mutant.id)
            if not isinstance(digest, str) or not re.fullmatch(r"[0-9a-f]{64}", digest):
                raise MalformedInput(
                    "bad-mutated-digest",
                    f"missing/invalid mutated conclusion digest for {mutant.id}",
                )
            if original_conclusion_sha256 and digest.lower() == original_conclusion_sha256.lower():
                raise MalformedInput(
                    "digest-not-mutated",
                    f"{mutant.id} digest equals the original checked conclusion digest",
                )
            answer_digest = sha256_file(answer)
            adjudication = run_adjudicator_mismatch(
                adjudicator,
                task.rsplit(".", 1)[-1],
                digest,
                object_sha256,
                answer,
                answer_digest,
                transcript,
                task,
            )
            record["adjudicator_mismatch"] = adjudication
            record["adjudicator_refused"] = adjudication["refused"]
            if not adjudication["refused"]:
                raise MalformedInput(
                    "statement-mutation-accepted-by-adjudicator",
                    f"{mutant.id} was accepted by the adjudicator",
                )
        results.append(record)
    return {
        "schema": SCHEMA,
        "task": task,
        "statement_path": _display(statement_path),
        "statement_sha256": entry["statement_sha256"],
        "original_refused": False,
        "mutants": results,
        "refused_count": len(results),
        "total": len(results),
        "refusal_score": f"{len(results)}/{len(results)}",
    }


# ---------------------------------------------------------------------------
# Kernel/adjudicator capture for one bounded mutant
# ---------------------------------------------------------------------------


def assemble_mutant(
    mutant_source_path: Path,
    mutant_object_path: Path,
    *,
    arch: str = "arm",
    clang: str = "clang",
) -> dict[str, Any]:
    check_path_allowed(mutant_source_path)
    target = "aarch64-linux-gnu" if arch == "arm" else "x86_64-linux-gnu"
    cmd = [
        clang,
        f"--target={target}",
        "-c",
        str(mutant_source_path),
        "-o",
        str(mutant_object_path),
    ]
    proc = subprocess.run(cmd, capture_output=True, text=True, check=False)
    if proc.returncode != 0:
        raise MalformedSource(
            "assemble-failed",
            f"clang rc={proc.returncode}: {proc.stderr.strip()[:400]}",
        )
    return {
        "command": " ".join(cmd),
        "rc": proc.returncode,
        "object": _display(mutant_object_path),
        "object_sha256": sha256_file(mutant_object_path),
        "object_bytes": mutant_object_path.stat().st_size,
    }


def write_mutant_manifest(
    original_manifest: Path,
    task: str,
    mutant_object: Path,
    mutant_object_sha256: str,
    out_path: Path,
) -> None:
    data = json.loads(read_text_allowed(original_manifest))
    tasks = data.get("tasks")
    if not isinstance(tasks, list):
        raise MalformedManifest("malformed-manifest", "manifest has no tasks array")
    found = False
    for entry in tasks:
        if isinstance(entry, dict) and entry.get("task") == task:
            entry["object_sha256"] = mutant_object_sha256
            entry["object_path"] = str(mutant_object.resolve())
            found = True
            break
    if not found:
        raise MalformedManifest("unknown-task", task)
    out_path.write_text(json.dumps(data, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def parse_capture_evidence(
    rc: int,
    stdout: str,
    stderr: str,
    cap_fired: bool,
) -> dict[str, Any]:
    combined = stdout + "\n" + stderr
    checked = "sealed: CHECKED:" in combined
    refused_line = "sealed: REFUSED:" in combined
    has_verdict_checked = re.search(
        r"(?m)^===VERDICT=== status=checked\b", combined
    ) is not None
    tactic_exception = "===TACTIC EXCEPTION===" in combined
    compile_failed = "sealed: COMPILE FAILED" in combined
    link_failed = "sealed: LINK FAILED" in combined
    cap_refusal = (
        "cannot set RLIMIT_AS" in combined
        or "refusing to run uncapped" in combined
        or "verdict=deny" in combined
    )
    adjudicator_rejected = "sealed: REFUSED: adjudicator rejected the capture" in combined
    pre_kernel_refusal = re.search(r"(?m)^sealed: refused:", combined) is not None
    if rc == 0 and checked and has_verdict_checked:
        status = "accepted_false_mutant_defect"
        killed = False
    elif cap_fired or cap_refusal:
        status = "blocked_cap_or_timeout"
        killed = False
    elif compile_failed or link_failed:
        status = "blocked_build_failure"
        killed = False
    elif pre_kernel_refusal:
        status = "blocked_pre_kernel_refusal"
        killed = False
    elif rc == 5 and adjudicator_rejected and not has_verdict_checked:
        status = "killed_kernel_or_adjudicator"
        killed = True
    elif rc != 0 and has_verdict_checked:
        # A checked verdict with a nonzero capture exit is never counted as a
        # kill; surface it as a defect instead of hiding the ambiguity.
        status = "accepted_false_mutant_defect"
        killed = False
    elif rc != 0 and not has_verdict_checked and (refused_line or tactic_exception):
        # Only an explicit sealed-capture adjudicator refusal counts; generic
        # tool errors (missing files, cap failures) are blocked below.
        status = "blocked_ambiguous"
        killed = False
    else:
        status = "blocked_ambiguous"
        killed = False
    return {
        "sealed_capture_rc": rc,
        "checked_line": checked,
        "refused_line": refused_line,
        "has_verdict_checked": has_verdict_checked,
        "tactic_exception": tactic_exception,
        "compile_failed": compile_failed,
        "link_failed": link_failed,
        "cap_fired": cap_fired,
        "cap_refusal": cap_refusal,
        "adjudicator_rejected": adjudicator_rejected,
        "pre_kernel_refusal": pre_kernel_refusal,
        "status": status,
        "killed": killed,
        "stdout_tail": stdout[-2000:],
        "stderr_tail": stderr[-2000:],
    }


def emission_capture_one(
    row: Row,
    mutant: Mutant,
    *,
    emitter: Path,
    answer_out: Path,
    workdir: Path,
    dev_object_root: Path | None = None,
    op: str = "cmul",
    theorem: str | None = None,
    mode: str = "answer",
    query: Path | None = None,
    cap: str = "4G",
    timeout_s: int = 120,
    clang: str = "clang",
    cap_script: Path = ROOT / "tools/cap.sh",
    expected_answer_sha256: str | None = None,
) -> dict[str, Any]:
    """Assemble one mutant and emit its answer with the named frozen emitter.

    No proof path is read.  The emitter is run under ``tools/cap.sh``; a
    refusal (nonzero rc) or a byte-different answer is recorded as such rather
    than substituted.  The mutant source and object stay in ``workdir``.
    """
    emitter = check_path_allowed(emitter)
    answer_out = check_path_allowed(answer_out)
    cap_script = check_path_allowed(cap_script)
    if query is not None:
        query = check_path_allowed(query)
    if dev_object_root is not None:
        dev_object_root = check_path_allowed(dev_object_root)
    workdir = check_path_allowed(workdir)
    workdir.mkdir(parents=True, exist_ok=True)
    source_path = workdir / f"{mutant.id}.S"
    object_path = workdir / f"{mutant.id}.o"
    source_path.write_text(
        render_mutant_source(row.source_text, row, mutant.instructions), encoding="utf-8"
    )
    assemble = assemble_mutant(source_path, object_path, arch=row.arch, clang=clang)
    query_path = query if query is not None else row.statement_path
    theorem_name = theorem or row.task.rsplit(".", 1)[-1]
    cmd = [
        str(cap_script),
        "--timeout",
        str(timeout_s),
        cap,
        "--",
        str(emitter),
        "--task",
        row.task,
        "--op",
        op,
        "--mode",
        mode,
        "--query",
        str(query_path),
        "--theorem",
        theorem_name,
        "--object",
        str(object_path),
    ]
    if dev_object_root is not None:
        cmd.extend(["--dev-object-root", str(dev_object_root)])
    cmd.extend(["--out", str(answer_out)])
    proc = subprocess.run(cmd, capture_output=True, text=True, check=False)
    written = answer_out.is_file()
    answer_sha = sha256_file(answer_out) if written else None
    record = {
        "schema": SCHEMA,
        "task": row.task,
        "mutant": mutant.to_json(),
        "source_path": _display(source_path),
        "source_sha256": sha256_file(source_path),
        "assemble": assemble,
        "emitter": _display(emitter),
        "emitter_sha256": sha256_file(emitter),
        "command": " ".join(cmd),
        "rc": proc.returncode,
        "stdout": proc.stdout,
        "stderr": proc.stderr,
        "answer": _display(answer_out),
        "answer_written": written,
        "answer_sha256": answer_sha,
        "answer_bytes": answer_out.stat().st_size if written else None,
        "expected_answer_sha256": expected_answer_sha256,
        "matches_expected_answer": (
            answer_sha == expected_answer_sha256
            if written and expected_answer_sha256 is not None
            else None
        ),
    }
    (workdir / "emission-result.json").write_text(
        json.dumps(record, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    return record


def kernel_capture_one(
    row: Row,
    mutant: Mutant,
    *,
    answer: Path,
    library_dir: Path,
    workdir: Path,
    manifest_path: Path,
    cap: str = "16G",
    timeout_s: int = 900,
    sealed_timeout_s: int = 600,
    attempt_budget: int | None = None,
    mc_name: str = DEFAULT_MC_NAME,
    exec_name: str = DEFAULT_EXEC_NAME,
    extra_module: str = "dev_moduli_cmul",
    clang: str = "clang",
    sealed_capture: Path = ROOT / "tools/sealed_capture.sh",
    cap_script: Path = ROOT / "tools/cap.sh",
) -> dict[str, Any]:
    answer = check_path_allowed(answer)
    library_dir = check_path_allowed(library_dir)
    manifest_path = check_path_allowed(manifest_path)
    sealed_capture = check_path_allowed(sealed_capture)
    cap_script = check_path_allowed(cap_script)
    workdir = check_path_allowed(workdir)
    workdir.mkdir(parents=True, exist_ok=True)
    mutant_source_text = render_mutant_source(row.source_text, row, mutant.instructions)
    mutant_source_path = workdir / f"{mutant.id}.S"
    mutant_object_path = workdir / f"{mutant.id}.o"
    mutant_source_path.write_text(mutant_source_text, encoding="utf-8")
    assemble = assemble_mutant(
        mutant_source_path, mutant_object_path, arch=row.arch, clang=clang
    )
    mutant_manifest = workdir / "sealed-manifest.mutant.json"
    write_mutant_manifest(
        manifest_path,
        row.task,
        mutant_object_path,
        assemble["object_sha256"],
        mutant_manifest,
    )
    capture_workdir = workdir / "capture"
    cmd = [
        str(cap_script),
        "--timeout",
        str(timeout_s),
        cap,
        "--",
        str(sealed_capture),
        "--task",
        row.task,
        "--arch",
        row.arch,
        "--statement",
        str(row.statement_path),
        "--library-dir",
        str(library_dir),
        "--extra-module",
        extra_module,
        "--answer",
        str(answer),
        "--object",
        str(mutant_object_path),
        "--mc-name",
        mc_name,
        "--exec-name",
        exec_name,
        "--sealed-manifest",
        str(mutant_manifest),
        "--cap",
        cap,
        "--timeout",
        str(sealed_timeout_s),
        "--workdir",
        str(capture_workdir),
    ]
    if attempt_budget is not None:
        cmd.extend(["--attempt-budget", str(attempt_budget)])
    proc = subprocess.run(cmd, capture_output=True, text=True, check=False)
    cap_fired = proc.returncode == 124 or "timeout" in proc.stderr.lower() or "KILL" in proc.stderr
    evidence = parse_capture_evidence(proc.returncode, proc.stdout, proc.stderr, cap_fired)
    record = {
        "schema": SCHEMA,
        "task": row.task,
        "mutant": mutant.to_json(),
        "source_path": _display(mutant_source_path),
        "source_sha256": sha256_file(mutant_source_path),
        "assemble": assemble,
        "mutant_manifest": _display(mutant_manifest),
        "mutant_manifest_sha256": sha256_file(mutant_manifest),
        "answer": _display(answer),
        "answer_sha256": sha256_file(answer),
        "attempt_budget": attempt_budget,
        "attempt_ledger": _display(capture_workdir / "attempt-ledger.json"),
        "original_object_sha256": row.object_sha256,
        "original_statement_sha256": row.statement_sha256,
        "kernel": evidence,
        "command": " ".join(cmd),
        "killed": evidence["killed"],
        "status": evidence["status"],
    }
    (workdir / "result.json").write_text(
        json.dumps(record, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    return record


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def _row_from_args(args: argparse.Namespace) -> Row:
    manifest = Path(args.manifest)
    return load_row(
        manifest,
        args.task,
        Path(args.source),
        object_path=Path(args.object) if args.object else None,
        statement_path=Path(args.statement) if args.statement else None,
    )


def _common_parser(parser: argparse.ArgumentParser) -> None:
    parser.add_argument("--manifest", default=str(DEFAULT_MANIFEST))
    parser.add_argument("--task", default=DEFAULT_TASK)
    parser.add_argument("--source", default=str(DEFAULT_SOURCE))
    parser.add_argument("--object", default=str(DEFAULT_OBJECT))
    parser.add_argument("--statement", default=str(DEFAULT_STATEMENT))


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)

    gen = sub.add_parser("generate", help="generate deterministic instruction mutants")
    _common_parser(gen)
    gen.add_argument("--width", type=int, default=DEFAULT_WIDTH)
    gen.add_argument("--out", default="")

    fast = sub.add_parser("fast", help="run bounded concrete counterexample search for all mutants")
    _common_parser(fast)
    fast.add_argument("--width", type=int, default=DEFAULT_WIDTH)
    fast.add_argument("--guard-bits", type=int, default=DEFAULT_GUARD_BITS)
    fast.add_argument("--seed", type=int, default=11708)
    fast.add_argument("--random-cases", type=int, default=32)
    fast.add_argument("--out", default="")

    emission = sub.add_parser("emission", help="emit one mutant answer with a named frozen emitter")
    _common_parser(emission)
    emission.add_argument("--mutant-id", required=True)
    emission.add_argument("--emitter", required=True)
    emission.add_argument("--answer-out", required=True)
    emission.add_argument("--workdir", required=True)
    emission.add_argument("--dev-object-root", default="")
    emission.add_argument("--op", default="cmul")
    emission.add_argument("--theorem", default="")
    emission.add_argument("--mode", default="answer")
    emission.add_argument("--query", default="")
    emission.add_argument("--width", type=int, default=DEFAULT_WIDTH)
    emission.add_argument("--cap", default="4G")
    emission.add_argument("--timeout", type=int, default=120)
    emission.add_argument("--clang", default="clang")
    emission.add_argument("--expected-answer-sha256", default="")

    kernel = sub.add_parser("kernel", help="run one mutant through real kernel/adjudicator capture")
    _common_parser(kernel)
    kernel.add_argument("--mutant-id", required=True)
    kernel.add_argument("--answer", required=True)
    kernel.add_argument("--library-dir", required=True)
    kernel.add_argument("--workdir", required=True)
    kernel.add_argument("--width", type=int, default=DEFAULT_WIDTH)
    kernel.add_argument("--cap", default="16G")
    kernel.add_argument("--timeout", type=int, default=900)
    kernel.add_argument("--sealed-timeout", type=int, default=600)
    kernel.add_argument("--attempt-budget", type=int, default=None)
    kernel.add_argument("--clang", default="clang")

    statements = sub.add_parser("statements", help="generate/refuse specification statement mutants")
    _common_parser(statements)
    statements.add_argument("--out-dir", default="")
    statements.add_argument("--binding-script", default=str(HERE / "sealed_capture_binding.sh"))
    statements.add_argument("--adjudicator", default="")
    statements.add_argument("--transcript", default="")
    statements.add_argument("--answer", default="")
    statements.add_argument("--object-sha256", default="")
    statements.add_argument("--mutated-digests", default="")
    statements.add_argument("--original-conclusion-sha256", default="")
    statements.add_argument("--out", default="")

    return parser


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    try:
        if args.command == "generate":
            row = _row_from_args(args)
            mutants, excluded = generate_mutants(row.instructions, args.width)
            result = {
                "schema": SCHEMA,
                "task": row.task,
                "row": row.to_json(),
                "mutant_count": len(mutants),
                "excluded_instructions": excluded,
                "mutants": [mutant.to_json() for mutant in mutants],
                "kernel_subset": [m.id for m in select_kernel_subset(mutants)],
            }
            text = json.dumps(result, indent=2, sort_keys=True) + "\n"
            if args.out:
                Path(args.out).parent.mkdir(parents=True, exist_ok=True)
                Path(args.out).write_text(text, encoding="utf-8")
            else:
                print(text, end="")
            print(
                f"mutation_harness: generated={len(mutants)} excluded_dead={len(excluded)}",
                file=sys.stderr,
            )
            return 0
        if args.command == "fast":
            row = _row_from_args(args)
            mutants, excluded = generate_mutants(row.instructions, args.width)
            result = fast_evaluate_row(
                row,
                mutants,
                seed=args.seed,
                random_cases=args.random_cases,
                width=args.width,
                guard_bits=args.guard_bits,
            )
            result["excluded_instructions"] = excluded
            text = json.dumps(result, indent=2, sort_keys=True) + "\n"
            if args.out:
                Path(args.out).parent.mkdir(parents=True, exist_ok=True)
                Path(args.out).write_text(text, encoding="utf-8")
            else:
                print(text, end="")
            print(
                "mutation_harness: fast killed="
                f"{result['killed_fast']}/{result['mutant_count']} "
                f"survivors={result['survived_fast']}",
                file=sys.stderr,
            )
            return 0 if result["survived_fast"] == 0 else 1
        if args.command == "emission":
            row = _row_from_args(args)
            mutants, _excluded = generate_mutants(row.instructions, args.width)
            match = [m for m in mutants if m.id == args.mutant_id]
            if not match:
                raise MalformedInput("unknown-mutant", args.mutant_id)
            record = emission_capture_one(
                row,
                match[0],
                emitter=Path(args.emitter),
                answer_out=Path(args.answer_out),
                workdir=Path(args.workdir),
                dev_object_root=Path(args.dev_object_root) if args.dev_object_root else None,
                op=args.op,
                theorem=args.theorem or None,
                mode=args.mode,
                query=Path(args.query) if args.query else None,
                cap=args.cap,
                timeout_s=args.timeout,
                clang=args.clang,
                expected_answer_sha256=args.expected_answer_sha256 or None,
            )
            print(
                f"mutation_harness: mutant={args.mutant_id} emission_rc={record['rc']} "
                f"answer_sha256={record['answer_sha256']} bytes={record['answer_bytes']}",
                file=sys.stderr,
            )
            return 0 if record["rc"] == 0 and record["answer_written"] else 1
        if args.command == "kernel":
            row = _row_from_args(args)
            mutants, _excluded = generate_mutants(row.instructions, args.width)
            match = [m for m in mutants if m.id == args.mutant_id]
            if not match:
                raise MalformedInput("unknown-mutant", args.mutant_id)
            record = kernel_capture_one(
                row,
                match[0],
                answer=Path(args.answer),
                library_dir=Path(args.library_dir),
                workdir=Path(args.workdir),
                manifest_path=Path(args.manifest),
                cap=args.cap,
                timeout_s=args.timeout,
                sealed_timeout_s=args.sealed_timeout,
                attempt_budget=args.attempt_budget,
                clang=args.clang,
            )
            print(
                f"mutation_harness: mutant={args.mutant_id} status={record['status']} "
                f"killed={record['killed']}",
                file=sys.stderr,
            )
            return 0 if record["killed"] else 1
        if args.command == "statements":
            digests: dict[str, str] | None = None
            if args.mutated_digests:
                digests = json.loads(read_text_allowed(Path(args.mutated_digests)))
                if not isinstance(digests, dict):
                    raise MalformedInput("bad-mutated-digests", "mutated digests must be a JSON object")
            result = statement_refusal_run(
                Path(args.statement),
                Path(args.manifest),
                args.task,
                out_dir=Path(args.out_dir) if args.out_dir else None,
                binding_script=Path(args.binding_script) if args.binding_script else None,
                adjudicator=Path(args.adjudicator) if args.adjudicator else None,
                transcript=Path(args.transcript) if args.transcript else None,
                answer=Path(args.answer) if args.answer else None,
                object_sha256=args.object_sha256 or None,
                mutated_digests=digests,
                original_conclusion_sha256=args.original_conclusion_sha256 or None,
            )
            text = json.dumps(result, indent=2, sort_keys=True) + "\n"
            if args.out:
                Path(args.out).parent.mkdir(parents=True, exist_ok=True)
                Path(args.out).write_text(text, encoding="utf-8")
            else:
                print(text, end="")
            print(
                f"mutation_harness: statement refused={result['refused_count']}/{result['total']}",
                file=sys.stderr,
            )
            return 0
    except Refusal as exc:
        print(f"mutation_harness: refused: {exc}", file=sys.stderr)
        return 2
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
