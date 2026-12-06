#!/usr/bin/env python3
"""Classify the 12 frozen sealed targets from object code only (XCII.227 / T11.43.3).

This is the pre-registration pass.  It reads the frozen manifest, disassembles each
target's ELF object, derives a small set of structural features, assigns a
difficulty stratum, and commits an expected outcome for the pilot *before the
first run*.  The expected outcome is a prediction, not a claim.

Contamination rule
------------------
In this local clone the machine code lives inside the upstream proof ``.ml``
files, so opening one counts as taint.  This tool never opens those files.  It
runs ``llvm-objdump`` on the ``.o`` object listed in the manifest and hashes the
object bytes.  The upstream ``.ml`` paths and their digests are copied from the
manifest for identity only; their content is never read here.

Features (all from the disassembly)
-----------------------------------
* ``instruction_count`` -- number of decoded instructions in the object.
* ``backward_branch_count`` / ``loop_count`` -- branches whose static target is
  at or below the branch address (candidate loops).
* ``nested_loop_count`` / ``max_loop_nesting_depth`` -- candidate loops whose
  ``[target, branch]`` range is strictly contained in another candidate loop.
* ``calls`` -- ``bl``/``blr`` on ARM, ``call``/``callq`` on x86.
* ``shape`` -- ``call_heavy`` (>= 2 calls), else ``nested_loop`` (containment),
  else ``multiple_loops`` (>= 2 disjoint loops), else ``single_loop``, else
  ``straight_line``.
* ``large`` -- ``instruction_count >= 100``.
* ``loop_bounds`` -- per loop, the compare/counter evidence and whether the
  bound is a register held outside the loop (``register``), an immediate
  (``immediate``), or not decidable from the disassembly (``unknown``).
* ``parameter_length_heuristic`` -- whether a bound register traces back to an
  ABI argument register at entry (directly or through a short copy chain).

Strata and expected outcomes (pre-registered)
---------------------------------------------
    S1 straight-line / small   -> Close
    S2 single loop             -> Residual
    S3 nested loop / large     -> Residual
    S4 call-heavy              -> Refuse

``S3`` takes nested loops, multiple disjoint loops, and any routine at or above
the large-instruction threshold.  ``S4`` takes routines with two or more direct
calls: a sealed construction path has no composition rule for multiple callees.

Output
------
``research/sealed/strata.json`` (or ``--out``).  The file is byte-identical
across runs on the same host: every list is sorted, no timestamp is written, and
the disassembler command is recorded as a stable template plus per-target argv.

Exit status is non-zero if the manifest hash does not match the frozen prefix,
an object digest does not rehash, or an object cannot be disassembled.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
MANIFEST = REPO / "research/sealed/targets.json"
DEFAULT_OUT = REPO / "research/sealed/strata.json"

PREREGISTRATION_DATE = "2026-12-06"
FROZEN_MANIFEST_PREFIX = "4437f90f"

#: A routine at or above this many decoded instructions is treated as "large".
LARGE_INSTRUCTION_THRESHOLD = 100
#: Two or more direct calls is "call-heavy" (multiple callee summaries to compose).
CALL_HEAVY_THRESHOLD = 2

DEFAULT_DISASSEMBLER = "llvm-objdump"
DISASSEMBLY_FLAGS = ("-d", "--no-show-raw-insn")

#: SysV / AAPCS64 argument registers.  Used only to say "derived from an
#: argument register", never to claim which argument is the length.
ARM_ARGUMENT_REGISTERS = {f"x{i}" for i in range(8)}
X86_ARGUMENT_REGISTERS = {"%rdi", "%rsi", "%rdx", "%rcx", "%r8", "%r9"}
#: Registers that are never a meaningful loop bound.
ARM_SPECIAL_REGISTERS = {"xzr", "wzr", "sp", "lr"}
X86_SPECIAL_REGISTERS = {"%rsp", "%rip", "%esp", "%eip"}

INSTRUCTION_RE = re.compile(r"^\s*([0-9a-f]+):\s+([a-z][a-z0-9._]*)\s*(.*)$")
SYMBOL_RE = re.compile(r"^([0-9a-f]+)\s+<([^>]+)>:\s*$")
HEX_TOKEN_RE = re.compile(r"^0x[0-9a-f]+$")
ARM_REGISTER_RE = re.compile(r"\b(x(?:[0-9]+|zr)|w(?:[0-9]+|zr)|sp|lr)\b")
X86_REGISTER_RE = re.compile(r"%[a-z0-9]+")

STRATA = {
    "S1": {
        "name": "straight-line / small",
        "expected_outcome": "Close",
        "criterion": "shape == straight_line and not large",
        "prediction": (
            "A straight-line body with no backward branch and fewer than "
            f"{LARGE_INSTRUCTION_THRESHOLD} instructions has no loop obligation; "
            "closure is plausible if the arithmetic mechanism fits."
        ),
    },
    "S2": {
        "name": "single loop",
        "expected_outcome": "Residual",
        "criterion": "shape == single_loop and not large",
        "prediction": (
            "One candidate loop leaves an invariant obligation.  The pass "
            "predicts Residual at that obligation; Close is possible only if a "
            "matching mechanism is already present."
        ),
    },
    "S3": {
        "name": "nested loop / large",
        "expected_outcome": "Residual",
        "criterion": (
            "shape in {nested_loop, multiple_loops} or "
            f"instruction_count >= {LARGE_INSTRUCTION_THRESHOLD}"
        ),
        "prediction": (
            "Nested or multiple loop obligations, or a body at/above the large "
            "threshold, are expected to leave residual subgoals (Residual) rather "
            "than close in one pass; Refuse is reserved for unsupported composition."
        ),
    },
    "S4": {
        "name": "call-heavy",
        "expected_outcome": "Refuse",
        "criterion": f"calls >= {CALL_HEAVY_THRESHOLD}",
        "prediction": (
            "Two or more direct calls require composing callee summaries, which "
            "the sealed construction path does not support; Refuse is predicted."
        ),
    },
}


class ClassificationError(RuntimeError):
    pass


# ---------------------------------------------------------------------------
# Disassembly parsing
# ---------------------------------------------------------------------------


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def split_operands(text: str) -> list[str]:
    """Split on commas at bracket depth zero (x86 memory operands contain commas)."""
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


def strip_operand_comments(operands: str, arch: str) -> str:
    if arch == "arm":
        return operands.split("//", 1)[0].strip()
    # x86: llvm-objdump emits `# imm = ...` comments; immediates are `$0x..`.
    return re.split(r"\s+#\s", operands, maxsplit=1)[0].strip()


def register_tokens(text: str, arch: str) -> list[str]:
    if arch == "arm":
        return ARM_REGISTER_RE.findall(text)
    return X86_REGISTER_RE.findall(text)


def bound_register_tokens(text: str, arch: str) -> list[str]:
    special = ARM_SPECIAL_REGISTERS if arch == "arm" else X86_SPECIAL_REGISTERS
    return [token for token in register_tokens(text, arch) if token not in special]


def first_register(piece: str, arch: str) -> str | None:
    if "(" in piece or "[" in piece:
        # A bracketed piece is a memory operand, not a written register.
        if arch == "x86":
            return None
        # ARM `ldr x9, [x3], #0x8`: the register is the first token before `[`.
        piece = piece.split("[", 1)[0]
    tokens = register_tokens(piece, arch)
    return tokens[0] if tokens else None


def is_branch(mnemonic: str, arch: str) -> bool:
    if arch == "arm":
        return (
            mnemonic == "b"
            or mnemonic.startswith("b.")
            or mnemonic in {"cbz", "cbnz", "tbz", "tbnz"}
        )
    return (
        mnemonic == "jmp"
        or (mnemonic.startswith("j") and len(mnemonic) > 1)
        or mnemonic in {"loop", "loope", "loopne"}
    )


def is_call(mnemonic: str, arch: str) -> bool:
    if arch == "arm":
        return mnemonic in {"bl", "blr"}
    return mnemonic in {"call", "callq"}


def is_compare(mnemonic: str, arch: str) -> bool:
    if arch == "arm":
        return mnemonic in {"cmp", "sub", "subs"}
    return mnemonic in {
        "cmp",
        "cmpq",
        "cmpl",
        "cmpw",
        "cmpb",
        "sub",
        "subq",
        "subl",
        "subw",
        "subb",
    }


def has_immediate(operands: str, arch: str) -> bool:
    if arch == "arm":
        return "#" in operands
    return "$" in operands


def branch_target(operands: str) -> int | None:
    target = None
    for token in re.split(r"[\s,]+", operands):
        if HEX_TOKEN_RE.match(token):
            target = int(token, 16)
    return target


def arm_implicit_no_write(mnemonic: str) -> bool:
    if mnemonic.startswith("st"):
        return True
    return mnemonic in {
        "cmp",
        "cmn",
        "tst",
        "ret",
        "nop",
        "prfm",
    } or is_branch(mnemonic, "arm") or is_call(mnemonic, "arm")


def x86_written_registers(mnemonic: str, operands: str) -> set[str]:
    if is_branch(mnemonic, "x86") or is_call(mnemonic, "x86"):
        return set()
    if mnemonic in {"ret", "retq", "nop", "endbr64", "hlt", "ud2"}:
        return set()
    if mnemonic.startswith("cmp") or mnemonic.startswith("test"):
        return set()
    if mnemonic.startswith("push"):
        return set()
    pieces = split_operands(operands)
    if mnemonic in {"mul", "mulq", "imul", "imulq", "div", "divq", "idiv", "idivq"}:
        if len(pieces) <= 1:
            return {"%rax", "%rdx"}
    if mnemonic.startswith("mulx"):
        written: set[str] = set()
        for piece in pieces[1:]:
            if "(" not in piece and "[" not in piece:
                written.update(X86_REGISTER_RE.findall(piece))
        return written
    if not pieces:
        return set()
    destination = pieces[-1]
    if "(" in destination or "[" in destination:
        return set()
    return set(X86_REGISTER_RE.findall(destination))


def written_registers(instruction: "Instruction", arch: str) -> set[str]:
    if arch == "arm":
        if arm_implicit_no_write(instruction.mnemonic):
            return set()
        pieces = split_operands(instruction.operands)
        if not pieces:
            return set()
        first = first_register(pieces[0], arch)
        return {first} if first else set()
    return x86_written_registers(instruction.mnemonic, instruction.operands)


class Instruction:
    __slots__ = ("address", "mnemonic", "operands", "text", "symbol")

    def __init__(self, address: int, mnemonic: str, operands: str, text: str, symbol: str | None):
        self.address = address
        self.mnemonic = mnemonic
        self.operands = operands
        self.text = text
        self.symbol = symbol

    def as_json(self) -> dict:
        return {
            "address": f"0x{self.address:x}",
            "mnemonic": self.mnemonic,
            "operands": self.operands,
        }


def parse_disassembly(text: str, arch: str) -> tuple[list[Instruction], list[str]]:
    instructions: list[Instruction] = []
    symbols: list[str] = []
    current_symbol: str | None = None
    for line in text.splitlines():
        symbol = SYMBOL_RE.match(line)
        if symbol:
            current_symbol = symbol.group(2)
            if current_symbol not in symbols:
                symbols.append(current_symbol)
            continue
        match = INSTRUCTION_RE.match(line)
        if not match:
            continue
        address = int(match.group(1), 16)
        mnemonic = match.group(2)
        operands = strip_operand_comments(match.group(3), arch)
        instructions.append(
            Instruction(address, mnemonic, operands, line.strip(), current_symbol)
        )
    return instructions, symbols


def disassemble(object_path: Path, tool: str, arch: str) -> str:
    command = [tool, *DISASSEMBLY_FLAGS, str(object_path)]
    environment = dict(os.environ)
    environment["LC_ALL"] = "C"
    environment["LANG"] = "C"
    try:
        completed = subprocess.run(
            command,
            cwd=REPO,
            env=environment,
            capture_output=True,
            text=True,
            check=False,
        )
    except FileNotFoundError as error:
        raise ClassificationError(f"disassembler {tool!r} not found: {error}") from error
    if completed.returncode != 0:
        raise ClassificationError(
            f"{' '.join(command)} failed with status {completed.returncode}: "
            f"{completed.stderr.strip()}"
        )
    if completed.stdout.strip() == "":
        raise ClassificationError(f"{' '.join(command)} produced no output")
    return completed.stdout


# ---------------------------------------------------------------------------
# Feature derivation
# ---------------------------------------------------------------------------


def candidate_loops(
    instructions: list[Instruction], arch: str
) -> list[tuple[int, int, Instruction]]:
    loops: list[tuple[int, int, Instruction]] = []
    for instruction in instructions:
        if not is_branch(instruction.mnemonic, arch):
            continue
        target = branch_target(instruction.operands)
        if target is not None and target <= instruction.address:
            loops.append((target, instruction.address, instruction))
    return loops


def nesting(loops: list[tuple[int, int, Instruction]]) -> tuple[int, int]:
    depths: list[int] = []
    for start, end, _ in loops:
        depth = 0
        for other_start, other_end, _ in loops:
            if (other_start, other_end) == (start, end):
                continue
            if other_start <= start and end <= other_end and (
                other_start < start or end < other_end
            ):
                depth += 1
        depths.append(depth)
    return sum(1 for depth in depths if depth > 0), (max(depths) if depths else 0)


def last_write_before(
    instructions: list[Instruction], register: str, address: int, arch: str
) -> Instruction | None:
    found = None
    for instruction in instructions:
        if instruction.address >= address:
            break
        if register in written_registers(instruction, arch):
            found = instruction
    return found


def trace_origin(
    instructions: list[Instruction],
    register: str,
    address: int,
    arch: str,
    arguments: set[str],
    visited: set[tuple[str, int]],
    depth: int = 0,
) -> dict:
    """Trace a bound register back to an argument register, if the code allows it."""
    if depth > 4 or (register, address) in visited:
        return {"origin": "unknown", "evidence": []}
    visited = set(visited)
    visited.add((register, address))

    write = last_write_before(instructions, register, address, arch)
    if write is None:
        origin = "argument_at_entry" if register in arguments else "not_written_before_loop"
        return {"origin": origin, "evidence": []}

    sources = [
        token
        for token in bound_register_tokens(write.operands, arch)
        if token != register
    ]
    # `dec r` / `add r, r, #imm` / `sub r, r, #imm` has no distinct source:
    # the same register is both read and written, so continue one step back.  A
    # plain `mov r, #imm` or a load is a fresh value, not a self-update.
    is_move = write.mnemonic.startswith(("mov", "ldr", "ldp", "lea", "adr"))
    if not sources and not is_move:
        return trace_origin(
            instructions, register, write.address, arch, arguments, visited, depth + 1
        )
    for source in sources:
        traced = trace_origin(
            instructions, source, write.address, arch, arguments, visited, depth + 1
        )
        if traced["origin"] in {"argument_at_entry", "computed_from_argument"}:
            return {
                "origin": "computed_from_argument",
                "evidence": [write.as_json(), *traced["evidence"]],
            }
    return {"origin": "computed_locally", "evidence": [write.as_json()]}


def counter_register(
    body: list[Instruction], arch: str
) -> tuple[str, Instruction] | None:
    """Detect `dec r; jne` / `sub r, r, #imm; cbnz r` style loop counters."""
    if len(body) < 2:
        return None
    back = body[-1]
    previous = body[-2]

    if arch == "arm":
        if back.mnemonic not in {"cbz", "cbnz", "tbz", "tbnz"}:
            return None
        tested = bound_register_tokens(back.operands, arch)
        if not tested:
            return None
        register = tested[0]
        # The counter step may be at the top of the body, not adjacent to the
        # branch (e.g. `sub x0, x0, #1` ... `cbnz x0`).
        for instruction in reversed(body[:-1]):
            pieces = split_operands(instruction.operands)
            if not pieces or first_register(pieces[0], arch) != register:
                continue
            reads_self = any(
                token == register
                for piece in pieces[1:]
                for token in bound_register_tokens(piece, arch)
            )
            if reads_self and has_immediate(instruction.operands, arch):
                return register, instruction
        return None

    if back.mnemonic in {"jmp", "loop", "loope", "loopne"}:
        return None
    written = x86_written_registers(previous.mnemonic, previous.operands)
    is_step = previous.mnemonic.startswith(("dec", "inc")) or (
        previous.mnemonic.startswith(("sub", "add"))
        and has_immediate(previous.operands, arch)
    )
    if is_step and len(written) == 1:
        return next(iter(written)), previous
    return None


def classify_loop(
    instructions: list[Instruction],
    loop: tuple[int, int, Instruction],
    arch: str,
    arguments: set[str],
) -> dict:
    start, end, back_edge = loop
    body = [i for i in instructions if start <= i.address <= end]
    written_in_loop: set[str] = set()
    for instruction in body:
        written_in_loop |= written_registers(instruction, arch)

    counter = counter_register(body, arch)
    if counter is not None:
        register, evidence = counter
        return {
            "start": f"0x{start:x}",
            "end": f"0x{end:x}",
            "back_edge": back_edge.as_json(),
            "bound_kind": "register",
            "bound_register": register,
            "bound_registers": [register],
            "evidence": [evidence.as_json(), back_edge.as_json()],
            "why": "the back-edge tests a register counter stepped by an immediate",
        }

    compares = [i for i in body if is_compare(i.mnemonic, arch)]
    register_bounds: list[str] = []
    immediate_evidence: list[dict] = []
    for compare in compares:
        if has_immediate(compare.operands, arch):
            immediate_evidence.append(compare.as_json())
            continue
        for register in bound_register_tokens(compare.operands, arch):
            if register not in written_in_loop and register not in register_bounds:
                register_bounds.append(register)

    if register_bounds:
        evidence = [i.as_json() for i in compares if not has_immediate(i.operands, arch)]
        return {
            "start": f"0x{start:x}",
            "end": f"0x{end:x}",
            "back_edge": back_edge.as_json(),
            "bound_kind": "register",
            "bound_register": register_bounds[0],
            "bound_registers": register_bounds,
            "evidence": evidence,
            "why": "a compare inside the loop uses a register not written in the loop",
        }

    if immediate_evidence:
        return {
            "start": f"0x{start:x}",
            "end": f"0x{end:x}",
            "back_edge": back_edge.as_json(),
            "bound_kind": "immediate",
            "bound_register": None,
            "bound_registers": [],
            "evidence": immediate_evidence,
            "why": "only immediate compares were found inside the loop",
        }

    return {
        "start": f"0x{start:x}",
        "end": f"0x{end:x}",
        "back_edge": back_edge.as_json(),
        "bound_kind": "unknown",
        "bound_register": None,
        "bound_registers": [],
        "evidence": [],
        "why": "no compare or counter step in the loop decides the bound",
    }


def classify_shape(instruction_count: int, loops: int, nested: int, calls: int) -> str:
    if calls >= CALL_HEAVY_THRESHOLD:
        return "call_heavy"
    if nested >= 1:
        return "nested_loop"
    if loops >= 2:
        return "multiple_loops"
    if loops == 1:
        return "single_loop"
    return "straight_line"


def assign_stratum(shape: str, large: bool) -> str:
    if shape == "call_heavy":
        return "S4"
    if shape in {"nested_loop", "multiple_loops"} or large:
        return "S3"
    if shape == "single_loop":
        return "S2"
    return "S1"


def unique_ordered(values: list[str]) -> list[str]:
    seen: set[str] = set()
    ordered: list[str] = []
    for value in values:
        if value not in seen:
            seen.add(value)
            ordered.append(value)
    return ordered


def call_targets(instructions: list[Instruction], arch: str) -> list[str]:
    targets: list[str] = []
    for instruction in instructions:
        if not is_call(instruction.mnemonic, arch):
            continue
        match = re.search(r"<([^>]+)>", instruction.operands)
        targets.append(match.group(1) if match else instruction.operands)
    return unique_ordered(targets)


def format_loops(loops: list[dict]) -> str:
    return ", ".join(f"[{loop['start']},{loop['end']}]" for loop in loops)


def make_rationale(target: dict, features: dict, stratum: str) -> str:
    count = features["instruction_count"]
    loops = features["loop_bounds"]
    calls = features["calls"]

    if stratum == "S4":
        names = ", ".join(f"`{name}`" for name in features["call_targets"])
        return (
            f"{calls} direct calls ({names}) require composing callee summaries; "
            "the sealed construction path has no composition rule for multiple "
            "callees, so Refuse is pre-registered."
        )

    if stratum == "S3":
        nested = features["nested_loop_count"]
        if nested:
            inner = next(
                loop
                for loop in loops
                if any(
                    other["start"] != loop["start"]
                    and int(other["start"], 16) <= int(loop["start"], 16)
                    and int(loop["end"], 16) <= int(other["end"], 16)
                    and (
                        int(other["start"], 16) < int(loop["start"], 16)
                        or int(loop["end"], 16) < int(other["end"], 16)
                    )
                    for other in loops
                )
            )
            outer = next(
                other
                for other in loops
                if int(other["start"], 16) <= int(inner["start"], 16)
                and int(inner["end"], 16) <= int(other["end"], 16)
                and other is not inner
            )
            return (
                f"{len(loops)} candidate loops with {nested} nested; inner loop "
                f"[{inner['start']},{inner['end']}] lies inside outer "
                f"[{outer['start']},{outer['end']}], so the nested invariant "
                "obligations are expected to remain as Residual."
            )
        if len(loops) >= 2:
            return (
                f"{len(loops)} disjoint loops ({format_loops(loops)}) with no "
                "containment; each is a separate loop obligation, so Residual is "
                "pre-registered."
            )
        loop_phrase = (
            "with no candidate loop"
            if not loops
            else f"with {len(loops)} candidate loop(s)"
        )
        return (
            f"{count} instructions is at or above the {LARGE_INSTRUCTION_THRESHOLD} "
            f"large-routine threshold {loop_phrase}; the obligation set is large, "
            "so Residual is pre-registered rather than a one-pass Close."
        )

    if stratum == "S2":
        loop = loops[0]
        bound = loop["bound_register"] or "an immediate"
        kind = loop["bound_kind"]
        return (
            f"one candidate loop [{loop['start']},{loop['end']}] with a "
            f"{kind} bound ({bound}); the loop invariant obligation remains open "
            "after a single-pass attempt, so Residual is pre-registered."
        )

    return (
        f"{count} instructions with no backward branch; a straight-line body has "
        "no loop obligation, so Close is plausible if the arithmetic mechanism fits."
    )


# ---------------------------------------------------------------------------
# Driver
# ---------------------------------------------------------------------------


def load_manifest() -> tuple[dict, str]:
    if not MANIFEST.is_file():
        raise ClassificationError(f"manifest not found: {MANIFEST}")
    raw = MANIFEST.read_bytes()
    digest = hashlib.sha256(raw).hexdigest()
    if not digest.startswith(FROZEN_MANIFEST_PREFIX):
        raise ClassificationError(
            f"manifest hash {digest} does not start with frozen prefix "
            f"{FROZEN_MANIFEST_PREFIX}; refusing to classify a changed target set"
        )
    try:
        manifest = json.loads(raw)
    except json.JSONDecodeError as error:
        raise ClassificationError(f"manifest is not valid JSON: {error}") from error
    return manifest, digest


def classify_target(target: dict, tool: str) -> dict:
    arch = target["arch"]
    if arch not in {"arm", "x86"}:
        raise ClassificationError(f"{target['task']}: unknown arch {arch!r}")

    object_path = REPO / target["object"]
    if not object_path.is_file():
        raise ClassificationError(f"{target['task']}: object {object_path} is absent")
    actual_digest = sha256_file(object_path)
    if actual_digest != target["object_sha256"]:
        raise ClassificationError(
            f"{target['task']}: object digest {actual_digest} != manifest "
            f"{target['object_sha256']}"
        )

    disassembly = disassemble(object_path, tool, arch)
    instructions, symbols = parse_disassembly(disassembly, arch)
    if not instructions:
        raise ClassificationError(f"{target['task']}: no instructions decoded")

    loops = candidate_loops(instructions, arch)
    nested_count, max_depth = nesting(loops)
    calls = sum(1 for instruction in instructions if is_call(instruction.mnemonic, arch))
    arguments = ARM_ARGUMENT_REGISTERS if arch == "arm" else X86_ARGUMENT_REGISTERS

    loop_bounds = [classify_loop(instructions, loop, arch, arguments) for loop in loops]
    register_kinds = [loop["bound_kind"] for loop in loop_bounds]

    if not loop_bounds:
        bound_value = "not_applicable"
    elif "register" in register_kinds:
        bound_value = "yes"
    elif "immediate" in register_kinds:
        bound_value = "no"
    else:
        bound_value = "unknown"

    bound_origins: list[dict] = []
    for loop in loop_bounds:
        for register in loop["bound_registers"]:
            traced = trace_origin(
                instructions,
                register,
                int(loop["start"], 16),
                arch,
                arguments,
                visited=set(),
            )
            bound_origins.append(
                {
                    "loop": [loop["start"], loop["end"]],
                    "register": register,
                    **traced,
                }
            )

    argument_bound = [
        item
        for item in bound_origins
        if item["origin"] in {"argument_at_entry", "computed_from_argument"}
    ]
    if bound_value == "yes" and argument_bound:
        heuristic_value = "yes"
        heuristic_statement = (
            "A candidate loop bound is a register that traces to an ABI argument "
            "register at entry (directly or through a short copy/arithmetic chain); "
            "the trip count is therefore held in a parameter, not an immediate. "
            "This pass does not decide which argument is the length."
        )
    elif bound_value == "yes":
        heuristic_value = "unknown"
        heuristic_statement = (
            "A candidate loop bound is a register held outside the loop, but its "
            "origin was not traced to an ABI argument register in this pass."
        )
    elif bound_value == "no":
        heuristic_value = "no"
        heuristic_statement = "Loop bounds are immediates; no register-held trip count was found."
    elif bound_value == "unknown":
        heuristic_value = "unknown"
        heuristic_statement = (
            "The disassembly does not decide whether a loop bound is a register parameter."
        )
    else:
        heuristic_value = "not_applicable"
        heuristic_statement = "No candidate loop, so there is no loop-bound parameter."

    shape = classify_shape(len(instructions), len(loops), nested_count, calls)
    large = len(instructions) >= LARGE_INSTRUCTION_THRESHOLD
    stratum = assign_stratum(shape, large)
    expected = STRATA[stratum]["expected_outcome"]

    function_counts: dict[str, int] = {}
    for instruction in instructions:
        symbol = instruction.symbol or "<no-symbol>"
        function_counts[symbol] = function_counts.get(symbol, 0) + 1

    features = {
        "instruction_count": len(instructions),
        "function_instruction_counts": {
            key: function_counts[key] for key in sorted(function_counts)
        },
        "backward_branch_count": len(loops),
        "loop_count": len(loops),
        "nested_loop_count": nested_count,
        "max_loop_nesting_depth": max_depth,
        "calls": calls,
        "call_targets": call_targets(instructions, arch),
        "shape": shape,
        "large": large,
        "loop_bound_register_parameter": bound_value,
        "loop_bounds": loop_bounds,
        "parameter_length_heuristic": {
            "value": heuristic_value,
            "statement": heuristic_statement,
            "bound_origins": bound_origins,
        },
    }

    relative_object = target["object"]
    command = " ".join([tool, *DISASSEMBLY_FLAGS, relative_object])
    return {
        "task": target["task"],
        "arch": arch,
        "op": target["op"],
        "family": target["family"],
        "object": relative_object,
        "object_sha256": target["object_sha256"],
        "object_sha256_verified": True,
        "disassembly_command": command,
        "features": features,
        "stratum": stratum,
        "stratum_name": STRATA[stratum]["name"],
        "expected_outcome": expected,
        "rationale": make_rationale(target, features, stratum),
    }


def build_document(tool: str) -> dict:
    manifest, digest = load_manifest()
    targets = manifest.get("targets")
    if not isinstance(targets, list) or len(targets) != 12:
        raise ClassificationError(
            f"manifest must contain exactly 12 targets, found "
            f"{len(targets) if isinstance(targets, list) else 'none'}"
        )

    classified = [classify_target(target, tool) for target in targets]
    classified.sort(key=lambda item: item["task"])

    counts = {name: 0 for name in STRATA}
    for item in classified:
        counts[item["stratum"]] += 1

    return {
        "generated_by": "tools/classify_sealed_targets.py",
        "preregistration_date": PREREGISTRATION_DATE,
        "note": (
            "The expected_outcome values are pre-registered predictions for the "
            "pilot, not claims about the engine or about any theorem."
        ),
        "manifest_path": "research/sealed/targets.json",
        "manifest_sha256": digest,
        "classification_command": " ".join([tool, *DISASSEMBLY_FLAGS, "<object>"]),
        "classification_features": [
            "instruction_count",
            "backward_branch_count",
            "nested_loop_count",
            "calls",
            "shape",
            "large",
            "loop_bound_register_parameter",
            "parameter_length_heuristic",
        ],
        "decision_rules": {
            "large_instruction_threshold": LARGE_INSTRUCTION_THRESHOLD,
            "call_heavy_threshold": CALL_HEAVY_THRESHOLD,
            "shape_precedence": [
                "call_heavy if calls >= threshold",
                "nested_loop if nested_loop_count >= 1",
                "multiple_loops if loop_count >= 2",
                "single_loop if loop_count == 1",
                "straight_line otherwise",
            ],
            "stratum_assignment": [
                "S4 if shape == call_heavy",
                "S3 if shape in {nested_loop, multiple_loops} or large",
                "S2 if shape == single_loop",
                "S1 if shape == straight_line and not large",
            ],
        },
        "strata": STRATA,
        "stratum_counts": counts,
        "attestation": {
            "object_code_only": True,
            "upstream_proofs_opened": False,
            "upstream_spec_content_read": False,
            "statement": (
                "Every feature and outcome below was derived from the ELF object "
                "code only. The upstream .ml proof/spec files recorded in the "
                "manifest were not opened, parsed, or read; only the .o files were "
                "disassembled. Object bytes were hashed for identity. The target "
                "set was not changed."
            ),
            "disassembler": tool,
            "disassembly_flags": list(DISASSEMBLY_FLAGS),
        },
        "targets": classified,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description=(
            "Classify the 12 frozen sealed targets from object code only "
            "(XCII.227 / T11.43.3)."
        )
    )
    parser.add_argument(
        "--out",
        type=Path,
        default=DEFAULT_OUT,
        help=f"output path (default: {DEFAULT_OUT.relative_to(REPO)})",
    )
    parser.add_argument(
        "--disassembler",
        default=DEFAULT_DISASSEMBLER,
        help=f"disassembler binary (default: {DEFAULT_DISASSEMBLER})",
    )
    args = parser.parse_args(argv)

    try:
        document = build_document(args.disassembler)
    except ClassificationError as error:
        print(f"classify_sealed_targets: {error}", file=sys.stderr)
        return 2

    text = json.dumps(document, indent=2, sort_keys=True, ensure_ascii=True) + "\n"
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(text, encoding="utf-8")

    counts = document["stratum_counts"]
    summary = ", ".join(f"{name}={counts[name]}" for name in STRATA)
    print(f"wrote {args.out.relative_to(REPO) if args.out.is_relative_to(REPO) else args.out}")
    print(f"stratum counts: {summary}")
    for target in document["targets"]:
        print(
            f"  {target['stratum']} {target['expected_outcome']:<8} "
            f"{target['task']} ({target['features']['shape']}, "
            f"n={target['features']['instruction_count']}, "
            f"loops={target['features']['loop_count']}, "
            f"nested={target['features']['nested_loop_count']}, "
            f"calls={target['features']['calls']})"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
