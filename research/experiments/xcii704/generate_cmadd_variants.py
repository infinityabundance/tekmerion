#!/usr/bin/env python3
"""XCII.704 -- fresh-seed 6923 register-role/frame independent cmadd population.

This is the second fresh-seed follow-up to XCII.692 on the final frozen
engine, after XCII.703 fixed the cmadd instruction-substitution gap and
refroze the engine at the current HEAD.  It derives from
``research/experiments/xcii692/generate_cmadd_variants.py`` (left untouched)
and keeps the same conservative assembly/mutation and object-digest dedupe
machinery, with these changes:

* **fresh seed 6923** and 8 fresh distinct sound register-permutation objects,
  deduped against the original object and every prior manifest under
  ``research/experiments/xcii*/``, including xcii691, xcii692 and xcii703;
* the same **statement adaptation** as XCII.692: when the save slot is rebound
  to a 2-byte ``push r12``-``push r15``, the trimmed instruction stream shifts
  by one byte, so the query's entry offset after the prologue push moves from
  ``pc + 0x1`` to ``pc + 0x2`` (in addition to the span/exit layout numerals).
  The query's ``MAYCHANGE`` register list is widened conservatively to a sound
  superset of the original clobber list plus every register actually used by
  the mutated role assignment; no original allowed register is removed.  All
  other statement terms are unchanged and the generated query is round-trip
  checked.

This generator emits once per variant with the frozen ``target/release/emit_x86``
(digest ``7c916d3214292b61481e46d2f8bbd2f5568ca350cda5babe3b5fa9175b3bb425``)
and leaves the sequential sealed kernel sweep to ``run_sweep.py``.

Scratch output goes under ``.bench/xcii704/**`` (git-ignored); variant objects
also get a namespaced copy under ``.bench/s2n-bignum/x86/generic`` because the
emitter only reads objects under ``.bench/s2n-bignum``.
"""

import argparse
import difflib
import hashlib
import itertools
import json
import os
import random
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve()
REPO = HERE.parents[3]
sys.path.insert(0, str(REPO / "research/experiments/xcii464"))
import asm_mutations as am  # noqa: E402
import generate_variants as gv  # noqa: E402

# ---------------------------------------------------------------------------
# Fixed provenance / fresh held-out seeds
# ---------------------------------------------------------------------------

EXPERIMENT = "XCII.704"
TAG = "xcii704"

# Fresh seeds distinct from every prior madd/cmadd seed recorded in the
# experiment manifests and named by the brief, including XCII.691, XCII.692
# and the substitution seed.
PRIOR_SEEDS = frozenset({
    464, 4641, 4661,
    5331, 5332, 5333, 5334, 5335, 5336,
    6551, 6552, 6553,
    6641, 6642, 6643,
    6661, 6662, 6663,
    6691, 6692,
    6721,
    6911, 6912,
    6921, 6922,
})
SEED_REGISTER = 6923
# Kept for compatibility with the derived helper catalogue; not exercised by
# this register-population run.
SEED_SUBSTITUTION = 6924

REGISTER_TARGET = 8
SUBSTITUTION_TARGET = 8
ENDBR64_BYTES = 4

TASK = "x86.bignum_cmadd.BIGNUM_CMADD_CORRECT"
THEOREM = "BIGNUM_CMADD_CORRECT"
OP = "cmadd"

ORIGINAL_SRC = REPO / ".bench/s2n-bignum/x86/generic/bignum_cmadd.S"
ORIGINAL_OBJ = REPO / ".bench/s2n-bignum/x86/generic/bignum_cmadd.o"
INCLUDE = REPO / ".bench/s2n-bignum/include"
FROZEN_QUERY = REPO / ".bench/xcii522/cmadd.statement.txt"
EMIT = REPO / "target/release/emit_x86"
FROZEN_JSON = REPO / "research/sealed/frozen.json"
CARGO_LOCK = REPO / "Cargo.lock"

DEFAULT_OUT_ROOT = REPO / ".bench/xcii704"
DEFAULT_MANIFEST = HERE.parent / "generator-manifest.json"
DEFAULT_S2N_OBJ_DIR = REPO / ".bench/s2n-bignum/x86/generic"
PRIOR_EXPERIMENTS_ROOT = REPO / "research/experiments"

EXPECTED_ORIGINAL_SRC_SHA256 = (
    "01ac6659eab10b656c00859cd14ccd699d525aca3d06e7210913845973904abf"
)
EXPECTED_ORIGINAL_OBJ_SHA256 = (
    "88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1"
)
EXPECTED_FROZEN_QUERY_SHA256 = (
    "662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8"
)
EXPECTED_FROZEN_JSON_SHA256 = (
    "144f28c7dc86ccd0ffbbee8a7f9298e0e665aa3c465c18083db29264364a2f4d"
)
EXPECTED_EMITTER_SHA256 = (
    "7c916d3214292b61481e46d2f8bbd2f5568ca350cda5babe3b5fa9175b3bb425"
)
EXPECTED_CARGO_LOCK_SHA256 = (
    "1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1"
)
EXPECTED_BASELINE_ANSWER_SHA256 = (
    "316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4"
)
EXPECTED_BASELINE_ANSWER_BYTES = 249701

FIXED_ROLES = ["p", "z", "c", "n", "x"]
FIXED_ABI = {"p": "rdi", "z": "rsi", "c": "r9", "n": "rcx", "x": "r8"}
FREE_ROLES = ["i", "h", "r"]
ORIGINAL_FREE = {"i": "r10", "h": "r11", "r": "rbx"}
ORIGINAL_SAVE_SLOT = "rbx"

X86_GPR64 = [
    "rax", "rbx", "rcx", "rdx", "rsi", "rdi", "rbp", "rsp",
    "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15",
]
CALLER_SAVED = {"rax", "rcx", "rdx", "rsi", "rdi", "r8", "r9", "r10", "r11"}
CALLEE_SAVED = {"rbx", "rbp", "r12", "r13", "r14", "r15"}
# Fixed by the x86 ABI/statement bindings, the mul/return scratch, the stack,
# or the cmadd emitter's reserved frame register.
FIXED_ABI_AND_BODY_REGS = {
    "rax", "rdi", "rsi", "rcx", "rdx", "r8", "r9", "rsp", "rbp", "rip",
}
ALIAS32 = {
    "rax": "eax", "rbx": "ebx", "rcx": "ecx", "rdx": "edx",
    "rsi": "esi", "rdi": "edi", "rbp": "ebp", "rsp": "esp",
    "r8": "r8d", "r9": "r9d", "r10": "r10d", "r11": "r11d",
    "r12": "r12d", "r13": "r13d", "r14": "r14d", "r15": "r15d",
}
MUTABLE_DEFINE_NAMES = ("i", "h", "r", "hshort", "ishort")

MUTABLE_DEFINE_RE = re.compile(r"^(\s*#define\s+)([a-z][a-z0-9]*)(\s+)(\S+)(\s*)$")
FIXED_DEFINE_RE = re.compile(r"^\s*#define\s+([a-z][a-z0-9]*)\s+(\S+)\s*$")
PUSH_SLOT_RE = re.compile(r"^(\s*CFI_PUSH\()([a-z][a-z0-9]*)(\)\s*)$")
POP_SLOT_RE = re.compile(r"^(\s*CFI_POP\()([a-z][a-z0-9]*)(\)\s*)$")

SPAN_RE = re.compile(r"\(word pc,(0x[0-9a-f]+)\)")
RIP_RE = re.compile(r"read RIP s = word\s*\(\s*pc\s*\+\s*(0x[0-9a-f]+)\s*\)")

LABEL_LINE_RE = re.compile(r"^([0-9a-f]+) <([^>]+)>:$")
INSN_LINE_RE = re.compile(r"^\s*([0-9a-f]+):\s+([A-Za-z0-9_.]+)\s*(.*)$")
DISASM_HEAD_RE = re.compile(r"^\s*([0-9a-f]+):\s+([A-Za-z0-9_.]+)")

# Defaults (kept for the reproducible no-argument run).
OUT_ROOT = DEFAULT_OUT_ROOT
MANIFEST = DEFAULT_MANIFEST
PRIOR_DIGESTS = set()
PRIOR_DIGEST_SOURCES = {}
PRIOR_MANIFEST_FILES = {}
S2N_OBJ_DIR = DEFAULT_S2N_OBJ_DIR
BENCH = OUT_ROOT
SRC_DIR = BENCH / "src"
OBJ_DIR = BENCH / "obj"
ANS_DIR = BENCH / "answer"
LOG_DIR = BENCH / "logs"
QUERY_DIR = BENCH / "query"
PRE_DIR = BENCH / "pre"


def die(message):
    print(f"generate_cmadd_variants: {message} (refusing; nothing is fetched)",
          file=sys.stderr)
    raise SystemExit(2)


def sha256_bytes(data):
    return hashlib.sha256(data).hexdigest()


def sha256_file(path):
    return sha256_bytes(Path(path).read_bytes())


def rel(path):
    try:
        return str(Path(path).resolve().relative_to(REPO))
    except ValueError:
        return str(path)


def _abspath(path):
    path = Path(path)
    return path.resolve() if path.is_absolute() else (REPO / path).resolve()


def configure_paths(out_root=None, manifest_path=None):
    global OUT_ROOT, MANIFEST, BENCH, SRC_DIR, OBJ_DIR, ANS_DIR, LOG_DIR
    global QUERY_DIR, PRE_DIR, S2N_OBJ_DIR
    OUT_ROOT = DEFAULT_OUT_ROOT if out_root is None else _abspath(out_root)
    MANIFEST = DEFAULT_MANIFEST if manifest_path is None else _abspath(manifest_path)
    BENCH = OUT_ROOT
    SRC_DIR = BENCH / "src"
    OBJ_DIR = BENCH / "obj"
    ANS_DIR = BENCH / "answer"
    LOG_DIR = BENCH / "logs"
    QUERY_DIR = BENCH / "query"
    PRE_DIR = BENCH / "pre"
    S2N_OBJ_DIR = DEFAULT_S2N_OBJ_DIR


def need_file(path, label):
    if not Path(path).is_file():
        die(f"missing input {label}: {path}")


def need_tool(path, label):
    if not (os.path.isfile(path) and os.access(path, os.X_OK)):
        die(f"missing executable {label}: {path}")


def check_inputs():
    need_file(ORIGINAL_SRC, "original cmadd source")
    need_file(ORIGINAL_OBJ, "original cmadd object")
    need_file(INCLUDE / "_internal_s2n_bignum_x86.h", "include header")
    need_file(FROZEN_QUERY, "frozen cmadd query")
    need_file(FROZEN_JSON, "sealed frozen.json")
    need_file(CARGO_LOCK, "Cargo.lock")
    need_tool(EMIT, "frozen emit_x86")
    for tool, label in ((gv.GCC, "gcc"), (gv.AS, "as"),
                        (gv.OBJDUMP, "objdump")):
        need_tool(tool, label)


# ---------------------------------------------------------------------------
# Prior-manifest object-digest loading (all research/experiments/xcii*/**/*.json)
# ---------------------------------------------------------------------------

DIGEST_RE = re.compile(r"^[0-9a-f]{64}$")


def _collect_digests(node, found):
    if isinstance(node, dict):
        for key, value in node.items():
            if (key in ("object_sha256", "object_sha")
                    and isinstance(value, str)
                    and DIGEST_RE.fullmatch(value)):
                found.add(value)
            else:
                _collect_digests(value, found)
    elif isinstance(node, list):
        for value in node:
            _collect_digests(value, found)


def prior_manifest_paths():
    """All JSON manifests under research/experiments/xcii*/ except this one."""
    paths = []
    own = HERE.parent.resolve()
    for path in sorted(PRIOR_EXPERIMENTS_ROOT.glob("xcii*/**/*.json")):
        if not path.is_file():
            continue
        resolved = path.resolve()
        try:
            resolved.relative_to(own)
        except ValueError:
            paths.append(path)
    return paths


def load_prior_digest_sources(paths=None):
    """Object digests selected in all prior manifests, with their source files."""
    paths = prior_manifest_paths() if paths is None else list(paths)
    if not paths:
        die("no prior experiment JSON manifests found for dedupe")
    per_file = {}
    sources = {}
    metadata = {}
    for path in paths:
        data = json.loads(Path(path).read_text())
        digests = set()
        _collect_digests(data, digests)
        metadata[rel(path)] = {
            "path": rel(path),
            "sha256": sha256_file(path),
            "digests_count": len(digests),
        }
        if not digests:
            continue
        per_file[rel(path)] = digests
        for sha in digests:
            sources.setdefault(sha, set()).add(rel(path))
    if not sources:
        die("no object digests found in prior experiment manifests")
    return sources, per_file, metadata


def load_prior_digests(paths=None):
    sources, _, _ = load_prior_digest_sources(paths)
    return set(sources)


# ---------------------------------------------------------------------------
# Freeze verification
# ---------------------------------------------------------------------------


def verify_frozen():
    """Verify the live frozen binaries/lock match research/sealed/frozen.json."""
    frozen_sha = sha256_file(FROZEN_JSON)
    if frozen_sha != EXPECTED_FROZEN_JSON_SHA256:
        die(f"research/sealed/frozen.json sha256 {frozen_sha} differs from the "
            f"frozen digest {EXPECTED_FROZEN_JSON_SHA256}")
    frozen = json.loads(FROZEN_JSON.read_text())
    bins = {entry["name"]: entry for entry in frozen["engine_binaries"]}
    checks = []

    def add(path, expected_sha, expected_bytes=None, label=""):
        live_sha = sha256_file(path)
        live_bytes = Path(path).stat().st_size
        ok = live_sha == expected_sha
        if expected_bytes is not None:
            ok = ok and live_bytes == expected_bytes
        checks.append({
            "label": label,
            "path": rel(path),
            "expected_sha256": expected_sha,
            "live_sha256": live_sha,
            "expected_bytes": expected_bytes,
            "live_bytes": live_bytes,
            "match": ok,
        })

    emit_x86 = bins["emit_x86"]
    emit = bins["emit"]
    lock = frozen["cargo_lock"]
    add(Path(REPO) / emit_x86["path"], emit_x86["sha256"],
        emit_x86["bytes"], "emit_x86")
    add(Path(REPO) / emit["path"], emit["sha256"], emit["bytes"], "emit")
    add(CARGO_LOCK, lock["sha256"], lock["bytes"], "Cargo.lock")
    if not all(c["match"] for c in checks):
        bad = ", ".join(c["label"] for c in checks if not c["match"])
        die(f"live freeze does not match {rel(FROZEN_JSON)}: {bad}")
    if sha256_file(EMIT) != EXPECTED_EMITTER_SHA256:
        die("emit_x86 does not match the frozen sha256 in the brief")
    if sha256_file(CARGO_LOCK) != EXPECTED_CARGO_LOCK_SHA256:
        die("Cargo.lock does not match the frozen sha256 in the brief")
    rev = subprocess.run(["git", "--no-pager", "rev-parse", "HEAD"],
                         cwd=str(REPO), capture_output=True, text=True)
    return {
        "frozen_json": rel(FROZEN_JSON),
        "frozen_json_sha256": frozen_sha,
        "git_revision": rev.stdout.strip() if rev.returncode == 0 else None,
        "checks": checks,
        "match": True,
    }


# ---------------------------------------------------------------------------
# Layout derivation and generated query
# ---------------------------------------------------------------------------


MAYCHANGE_RE = re.compile(r"(MAYCHANGE \[)([^\]]*)(\])")


def parse_query_layout(text):
    """Parse the query's span, entry offset and exit offset tokens."""
    spans = SPAN_RE.findall(text)
    if len(spans) != 1:
        raise RuntimeError(f"expected one (word pc,0x...) span token, found {spans}")
    rips = RIP_RE.findall(text)
    if len(rips) != 2:
        raise RuntimeError(f"expected two read-RIP offset tokens, found {rips}")
    entry, exit_label = int(rips[0], 16), int(rips[1], 16)
    if entry <= 0:
        raise RuntimeError(f"expected a positive entry offset after the push, found 0x{entry:x}")
    return int(spans[0], 16), entry, exit_label


def parse_frozen_layout(text):
    """Compatibility parser for the original frozen query (entry 0x1)."""
    span, entry, exit_label = parse_query_layout(text)
    if entry != 1:
        raise RuntimeError(f"expected entry pc + 0x1, found 0x{entry:x}")
    return span, exit_label


def parse_maychange_register_list(text):
    """Return (match, names) for the MAYCHANGE register-clobber list."""
    matches = []
    for m in MAYCHANGE_RE.finditer(text):
        names = [part.strip() for part in m.group(2).split(";") if part.strip()]
        if any(name.upper() == "RIP" for name in names):
            matches.append((m, names))
    if len(matches) != 1:
        raise RuntimeError(
            f"expected one MAYCHANGE register-clobber list containing RIP, found {len(matches)}")
    return matches[0]


def generate_cmadd_query(frozen_text, span, exit_label, entry_label=1,
                         maychange_add_regs=()):
    """Generate the variant query from the frozen statement.

    Two kinds of adaptation are allowed and checked:

    * layout: the nonoverlapping code span and the precondition/postcondition
      ``read RIP`` offsets.  Replacing the 1-byte ``push rbx`` save slot with a
      2-byte ``push r12``-``push r15`` shifts the entry offset after the
      prologue push, so the statement entry is ``pc + 0x2`` for those variants.
    * clobbers: the single MAYCHANGE register list is widened conservatively to
      the original allowed set plus the supplied mutation registers (sound
      superset; no original register is removed).

    Every other byte of the frozen statement is unchanged, and the generated
    query is parsed back to check the layout and MAYCHANGE round trip.
    """
    old_span, old_entry, old_exit = parse_query_layout(frozen_text)
    span_token = f"(word pc,0x{old_span:x})"
    entry_token = f"word(pc + 0x{old_entry:x})"
    exit_token = f"word(pc + 0x{old_exit:x})"
    if (frozen_text.count(span_token) != 1
            or frozen_text.count(entry_token) != 1
            or frozen_text.count(exit_token) != 1):
        raise RuntimeError("frozen layout tokens are not unique")
    may_match, old_maychange = parse_maychange_register_list(frozen_text)
    added = []
    for reg in maychange_add_regs:
        name = str(reg).strip().upper()
        if not name or any(ch in name for ch in "[]; "):
            raise RuntimeError(f"invalid MAYCHANGE register {reg!r}")
        if name not in old_maychange and name not in added:
            added.append(name)
    added.sort()
    new_maychange = old_maychange + added
    old_maychange_text = may_match.group(0)
    new_maychange_text = (
        may_match.group(1) + "; ".join(new_maychange) + may_match.group(3)
    )

    query = frozen_text.replace(span_token, f"(word pc,0x{span:x})")
    query = query.replace(entry_token, f"word(pc + 0x{entry_label:x})")
    query = query.replace(exit_token, f"word(pc + 0x{exit_label:x})")
    query = query.replace(old_maychange_text, new_maychange_text)
    if len(query.splitlines()) != len(frozen_text.splitlines()):
        raise RuntimeError("generated query changed the line count")

    changed_lines = [i + 1 for i, (a, b) in enumerate(zip(
        frozen_text.splitlines(), query.splitlines())) if a != b]
    expected_changed = set()
    for i, line in enumerate(frozen_text.splitlines(), 1):
        if span != old_span and span_token in line:
            expected_changed.add(i)
        if entry_label != old_entry and entry_token in line:
            expected_changed.add(i)
        if exit_label != old_exit and exit_token in line:
            expected_changed.add(i)
        if new_maychange != old_maychange and old_maychange_text in line:
            expected_changed.add(i)
    if set(changed_lines) != expected_changed:
        raise RuntimeError(
            f"generated query changed lines {changed_lines}, expected {sorted(expected_changed)}")

    new_span, new_entry, new_exit = parse_query_layout(query)
    if (new_span, new_entry, new_exit) != (span, entry_label, exit_label):
        raise RuntimeError("generated query layout numerals did not round-trip")
    _, new_maychange_round = parse_maychange_register_list(query)
    if new_maychange_round != new_maychange:
        raise RuntimeError("generated query MAYCHANGE list did not round-trip")
    if set(old_maychange) - set(new_maychange_round):
        raise RuntimeError("generated query removed an original MAYCHANGE register")

    reverse = query
    reverse = reverse.replace(f"(word pc,0x{span:x})", span_token)
    reverse = reverse.replace(f"word(pc + 0x{entry_label:x})", entry_token)
    reverse = reverse.replace(f"word(pc + 0x{exit_label:x})", exit_token)
    reverse = reverse.replace(new_maychange_text, old_maychange_text)
    if reverse != frozen_text:
        raise RuntimeError(
            "generated query changed terms other than the layout and MAYCHANGE clobbers")
    return query


def disassemble_object(obj_path):
    proc = subprocess.run(
        [gv.OBJDUMP, "-d", "--no-show-raw-insn", str(obj_path)],
        capture_output=True, text=True)
    if proc.returncode != 0:
        raise RuntimeError(f"objdump failed for {obj_path}: {proc.stderr}")
    instructions = []
    for line in proc.stdout.splitlines():
        m = DISASM_HEAD_RE.match(line)
        if m:
            instructions.append((int(m.group(1), 16), m.group(2).lower()))
    if not instructions:
        raise RuntimeError(f"{obj_path}: no decoded instructions")
    return instructions


def decode_layout_exact(obj_path):
    """Decode layout from the object, including an exact trailing-pop epilogue.

    The frozen statement's exit names the first instruction the simulation
    stops before: the entry of the trailing callee-saved ``pop`` epilogue when
    one is present, otherwise the ``ret`` itself.  A wider save slot (for
    example ``push r12``/``pop r12``) is two bytes instead of one, so the old
    ``ret_stripped - 1`` shortcut is no longer exact; this walks the decoded
    trailing ``pop`` run instead.
    """
    instructions = disassemble_object(obj_path)
    first_addr, first_mnem = instructions[0]
    if first_mnem != "endbr64" or first_addr != 0:
        raise RuntimeError(f"{obj_path}: expected leading endbr64 at 0, got "
                           f"{first_mnem} at {first_addr:#x}")
    trimmed = [(addr - ENDBR64_BYTES, mnem)
               for addr, mnem in instructions[1:]
               if addr >= ENDBR64_BYTES]
    ret_positions = [i for i, (_, mnem) in enumerate(trimmed)
                     if mnem in ("ret", "retq")]
    if len(ret_positions) != 1:
        raise RuntimeError(f"{obj_path}: expected exactly one ret, found "
                           f"{len(ret_positions)}")
    ret_index = ret_positions[0]
    ret_stripped = trimmed[ret_index][0]
    if not trimmed or not trimmed[0][1].startswith("push"):
        raise RuntimeError(f"{obj_path}: expected a leading push prologue, got {trimmed[:1]}")
    if len(trimmed) < 2 or trimmed[1][0] <= trimmed[0][0]:
        raise RuntimeError(f"{obj_path}: cannot decode the entry offset after the push")
    # The statement enters after the one-instruction push prologue.  The frozen
    # original push rbx is 1 byte (entry pc+1); a wide callee-saved save slot
    # (push r12-r15) is 2 bytes (entry pc+2), and the next instruction's trimmed
    # address is exactly that entry offset because the push starts at offset 0.
    entry_label = trimmed[1][0] - trimmed[0][0]
    popped = []
    walk = ret_index - 1
    while walk >= 0 and trimmed[walk][1].startswith("pop"):
        popped.append(trimmed[walk])
        walk -= 1
    popped.reverse()
    epilogue_start = popped[0][0] if popped else ret_stripped
    ret_full = ret_stripped + ENDBR64_BYTES
    return {
        "ret_full": ret_full,
        "ret_stripped": ret_stripped,
        "text_size": ret_full + 1,
        "span": ret_stripped + 1,
        "entry_label": entry_label,
        "exit_label": epilogue_start,
        "epilogue_pop_count": len(popped),
        "epilogue_pops": [mnem for _, mnem in popped],
        "instruction_count": len(trimmed),
    }


def derive_layout(obj_path):
    return decode_layout_exact(obj_path)


# ---------------------------------------------------------------------------
# Emitter invocation
# ---------------------------------------------------------------------------


def run_emitter_cmadd(obj_path, query_path, out_path):
    cmd = [
        str(EMIT),
        "--task", TASK,
        "--query", str(query_path),
        "--object", str(obj_path),
        "--mode", "answer",
        "--out", str(out_path),
    ]
    proc = subprocess.run(cmd, cwd=str(REPO), capture_output=True)
    return (cmd, proc.returncode, proc.stdout.decode(errors="replace"),
            proc.stderr.decode(errors="replace"))


def classify_refusal(stderr):
    text = stderr.strip()
    if not text:
        return "none"
    base = gv.classify_refusal(text)
    if base != "other-error":
        return base
    low = text.lower()
    if "cmadd-shape-refused" in low:
        return "cmadd-shape-refused"
    if "refused:" in low:
        return "refused-other"
    if "deferred-op" in low:
        return "deferred-op"
    return "other-error"


# ---------------------------------------------------------------------------
# Register pool decoding and widened register-permutation rewriting
# ---------------------------------------------------------------------------


def alias32(reg):
    try:
        return ALIAS32[reg]
    except KeyError:
        raise RuntimeError(f"no 32-bit alias known for register {reg}")


def decode_register_pool(source_text, obj_path):
    """Decode the safe allocatable general-register pool from source/ABI/object."""
    # Fixed role defines of the source are the ABI/statement bindings.
    source_fixed = {}
    for line in source_text.splitlines():
        m = FIXED_DEFINE_RE.match(line)
        if m and m.group(1) in FIXED_ROLES:
            source_fixed[m.group(1)] = m.group(2)
    if source_fixed != FIXED_ABI:
        raise RuntimeError(f"source fixed role defines differ from expected ABI: "
                           f"{source_fixed}")
    # The object's prologue/epilogue names the existing callee-saved save slots.
    instructions = disassemble_object(obj_path)
    pushed = [mnem for _, mnem in instructions if mnem in ("push", "pushq")]
    pushed_regs = []
    # Re-read operands for the push/pop instructions so the slot register is
    # decoded from bytes, not assumed.
    proc = subprocess.run(
        [gv.OBJDUMP, "-d", "--no-show-raw-insn", str(obj_path)],
        capture_output=True, text=True)
    if proc.returncode != 0:
        raise RuntimeError(f"objdump failed for {obj_path}: {proc.stderr}")
    for line in proc.stdout.splitlines():
        m = INSN_LINE_RE.match(line)
        if not m:
            continue
        mnem = m.group(2).lower()
        rest = m.group(3).strip()
        if mnem in ("push", "pushq", "pop", "popq"):
            op = rest.strip()
            if op.startswith("%"):
                op = op[1:]
            op = op.lower()
            if mnem.startswith("push"):
                pushed_regs.append(op)
    if not pushed_regs:
        raise RuntimeError("object has no prologue push save slot")
    if any(reg not in CALLEE_SAVED for reg in pushed_regs):
        raise RuntimeError(f"unexpected non-callee-saved push slots: {pushed_regs}")

    fixed = set(FIXED_ABI_AND_BODY_REGS)
    fixed.update(source_fixed.values())
    allocatable = [r for r in X86_GPR64
                   if r not in fixed and r not in ("rsp", "rip")]
    caller_saved = [r for r in allocatable if r in CALLER_SAVED]
    callee_saved = [r for r in allocatable if r in CALLEE_SAVED]
    capacity = len(set(pushed_regs))
    if capacity != 1:
        raise RuntimeError(f"expected one save slot, decoded {pushed_regs}")
    if len(caller_saved) != 2:
        raise RuntimeError(f"expected two allocatable caller-saved regs, got "
                           f"{caller_saved}")
    # Assignments use both caller-saved registers plus exactly one callee-saved
    # register occupying the existing save slot.
    slot_options = callee_saved
    safe_assignments = []
    for slot in slot_options:
        regs = list(caller_saved) + [slot]
        for perm in itertools.permutations(regs):
            assignment = dict(zip(FREE_ROLES, perm))
            safe_assignments.append({
                "role_map": assignment,
                "save_slot": slot,
            })
    if not any(item["role_map"] == ORIGINAL_FREE
               and item["save_slot"] == ORIGINAL_SAVE_SLOT
               for item in safe_assignments):
        raise RuntimeError("original assignment not in decoded safe assignment set")
    return {
        "x86_gpr64": X86_GPR64,
        "fixed_abi_bindings": dict(source_fixed),
        "fixed_reasoning": (
            "ABI/statement bindings p/z/c/n/x; mul and return scratch rax/rdx "
            "observed in the object body; rsp/rip instruction/stack pointers; "
            "rbp reserved by the cmadd emitter CMADD_FIXED_ABI_REGS"),
        "fixed_registers": sorted(fixed),
        "allocatable_pool": allocatable,
        "caller_saved_pool": caller_saved,
        "callee_saved_pool": callee_saved,
        "existing_save_slots": sorted(set(pushed_regs)),
        "save_slot_capacity": capacity,
        "alias32": {r: ALIAS32[r] for r in allocatable},
        "safe_assignments_total": len(safe_assignments),
        "safe_assignments": safe_assignments,
    }


def prior_exhaustive_role_maps():
    perms = [dict(zip(FREE_ROLES, perm))
             for perm in itertools.permutations(["r10", "r11", "rbx"])]
    return perms


def fresh_register_assignments(pool_info):
    """All ABI-safe assignments outside original and prior exhaustive five."""
    excluded = {tuple(sorted(d.items()))
                for d in prior_exhaustive_role_maps()}
    fresh = []
    for item in pool_info["safe_assignments"]:
        key = tuple(sorted(item["role_map"].items()))
        if key in excluded:
            continue
        fresh.append(item)
    return fresh


def _value_for_define(name, assignment):
    if name in FREE_ROLES:
        return assignment[name]
    if name == "hshort":
        return alias32(assignment["h"])
    if name == "ishort":
        return alias32(assignment["i"])
    raise ValueError(f"unexpected mutable define {name}")


def rewrite_cmadd_register_source(text, assignment, save_slot=None):
    """Rewrite free role defines, aliases, and the single push/pop save slot."""
    if set(assignment) != set(FREE_ROLES):
        raise RuntimeError("assignment must cover exactly i, h, r")
    values = list(assignment.values())
    if len(set(values)) != 3:
        raise RuntimeError("assignment must use three distinct registers")
    for reg in values:
        if reg in FIXED_ABI.values() or reg in FIXED_ABI_AND_BODY_REGS:
            raise RuntimeError(f"assignment touches fixed ABI/body register {reg}")
        if reg not in X86_GPR64:
            raise RuntimeError(f"unknown register {reg} in assignment")
    callee_used = [r for r in values if r in CALLEE_SAVED]
    if len(callee_used) != 1:
        raise RuntimeError(f"a single-save-slot assignment must use exactly one "
                           f"callee-saved register, got {callee_used}")
    if save_slot is None:
        save_slot = callee_used[0]
    if save_slot != callee_used[0]:
        raise RuntimeError(f"save slot {save_slot} does not match the callee-saved "
                           f"role register {callee_used[0]}")
    if assignment == ORIGINAL_FREE:
        raise RuntimeError("identity register assignment is not a mutation")

    lines = text.splitlines(keepends=True)
    new_lines = list(lines)
    seen_defines = Counter()
    seen_push = 0
    seen_pop = 0
    changed = []
    changed_indices = set()
    for i, line in enumerate(lines):
        body = line.rstrip("\r\n")
        ending = line[len(body):]
        m = MUTABLE_DEFINE_RE.fullmatch(body)
        if m and m.group(2) in MUTABLE_DEFINE_NAMES:
            prefix, name, sep, old_value, suffix = m.groups()
            new_value = _value_for_define(name, assignment)
            seen_defines[name] += 1
            new_line = f"{prefix}{name}{sep}{new_value}{suffix}{ending}"
            new_lines[i] = new_line
            changed_indices.add(i)
            if new_line != line:
                changed.append({
                    "line": i + 1,
                    "field": f"define:{name}",
                    "old": old_value,
                    "new": new_value,
                    "text": new_line.rstrip("\n"),
                })
        pm = PUSH_SLOT_RE.fullmatch(body)
        if pm:
            prefix, old_slot, suffix = pm.groups()
            if old_slot != ORIGINAL_SAVE_SLOT:
                # WINDOWS_ABI-only CFI_PUSH(rdi)/(rsi) lines are untouched.
                continue
            seen_push += 1
            new_line = f"{prefix}{save_slot}{suffix}{ending}"
            new_lines[i] = new_line
            changed_indices.add(i)
            if new_line != line:
                changed.append({
                    "line": i + 1,
                    "field": "CFI_PUSH",
                    "old": old_slot,
                    "new": save_slot,
                    "text": new_line.rstrip("\n"),
                })
        qm = POP_SLOT_RE.fullmatch(body)
        if qm:
            prefix, old_slot, suffix = qm.groups()
            if old_slot != ORIGINAL_SAVE_SLOT:
                continue
            seen_pop += 1
            new_line = f"{prefix}{save_slot}{suffix}{ending}"
            new_lines[i] = new_line
            changed_indices.add(i)
            if new_line != line:
                changed.append({
                    "line": i + 1,
                    "field": "CFI_POP",
                    "old": old_slot,
                    "new": save_slot,
                    "text": new_line.rstrip("\n"),
                })
    for name in MUTABLE_DEFINE_NAMES:
        if seen_defines[name] != 1:
            raise RuntimeError(f"expected one define line for {name}, seen "
                               f"{seen_defines[name]}")
    if seen_push != 1 or seen_pop != 1:
        raise RuntimeError("expected exactly one CFI_PUSH/CFI_POP save-slot line")
    push_changes = [c for c in changed if c["field"] == "CFI_PUSH"]
    pop_changes = [c for c in changed if c["field"] == "CFI_POP"]
    if save_slot != ORIGINAL_SAVE_SLOT:
        if len(push_changes) != 1 or len(pop_changes) != 1:
            raise RuntimeError("expected exactly one push and one pop slot rewrite")
    else:
        if push_changes or pop_changes:
            raise RuntimeError("rebound slot changed no push/pop lines")
    if not changed:
        raise RuntimeError("register rewrite changed no lines")
    # Fixed ABI role defines must exist and must not have changed.
    fixed_seen = {}
    for i, line in enumerate(lines):
        m = FIXED_DEFINE_RE.match(line.rstrip("\r\n"))
        if m and m.group(1) in FIXED_ROLES:
            fixed_seen[m.group(1)] = m.group(2)
            if new_lines[i] != line:
                raise RuntimeError(f"fixed role define line {i + 1} changed")
    if fixed_seen != FIXED_ABI:
        raise RuntimeError(f"fixed role defines differ from expected ABI: {fixed_seen}")
    for i, line in enumerate(lines):
        if i not in changed_indices and new_lines[i] != line:
            raise RuntimeError(f"unexpected change outside role/save lines at line {i+1}")
    return "".join(new_lines), changed


def register_permutation_specs(original_text, seed, pool_info):
    fresh = fresh_register_assignments(pool_info)
    rng = random.Random(seed)
    rng.shuffle(fresh)
    for candidate_index, item in enumerate(fresh):
        assignment = item["role_map"]
        save_slot = item["save_slot"]
        mutated, changed = rewrite_cmadd_register_source(
            original_text, assignment, save_slot)
        diff = "".join(difflib.unified_diff(
            original_text.splitlines(keepends=True),
            mutated.splitlines(keepends=True),
            fromfile="bignum_cmadd.S",
            tofile=(f"bignum_cmadd_reg_{assignment['i']}_{assignment['h']}_"
                    f"{assignment['r']}.S"),
        ))
        yield {
            "source": mutated,
            "meta": {
                "operator": "register_permutation",
                "candidate_index": candidate_index,
                "role_map": assignment,
                "save_slot": save_slot,
                "callee_saved_used": save_slot,
                "fixed_abi": FIXED_ABI,
                "alias_map": {
                    "hshort": alias32(assignment["h"]),
                    "ishort": alias32(assignment["i"]),
                },
                "changed_lines": changed,
                "changed_line_count": len(changed),
                "source_diff": diff,
            },
        }


# ---------------------------------------------------------------------------
# Widened instruction-substitution catalogue with conservative soundness
# ---------------------------------------------------------------------------

FLAGS = frozenset(am.ALL_FLAGS)
NON_CF_FLAGS = FLAGS - {"CF"}


def _canon_reg(operand):
    tok = operand.strip().lower()
    if tok in am.ALIASES:
        return am.ALIASES[tok], tok
    if am.REG_RE.fullmatch(tok):
        return tok, tok
    return None, None


def _is_zero_literal(text):
    return text.strip().lower() in {"0", "0x0"}


def _indent(text):
    return text[: len(text) - len(text.lstrip())]


def build_cfg(items):
    """Build instruction successors for the conservative liveness analysis."""
    instr_idx = [i for i, it in enumerate(items) if it["kind"] == "instr"]
    if not instr_idx:
        raise RuntimeError("no instructions to analyse")
    label_target = {}
    for pos, it in enumerate(items):
        if it["kind"] != "fixed":
            continue
        text = it["text"].strip()
        if text.endswith(":") and not text.startswith("."):
            for j in range(pos + 1, len(items)):
                if items[j]["kind"] == "instr":
                    label_target[text[:-1]] = j
                    break
    next_instr = {}
    for pos, i in enumerate(instr_idx):
        next_instr[i] = instr_idx[pos + 1] if pos + 1 < len(instr_idx) else None
    successors = {}
    unknown = False
    for i in instr_idx:
        it = items[i]
        mnem = it["mnem"]
        ops = it.get("operands", [])
        if mnem in ("ret", "retq"):
            successors[i] = []
            continue
        if mnem in ("call", "callq", "loop") or mnem.startswith("j"):
            target = None
            if ops:
                target_tok = ops[-1].strip()
                target = label_target.get(target_tok)
                if target is None:
                    unknown = True
            if mnem in ("jmp", "jmpq"):
                successors[i] = [target] if target is not None else []
            else:
                succ = []
                if next_instr[i] is not None:
                    succ.append(next_instr[i])
                if target is not None:
                    succ.append(target)
                successors[i] = succ
            if mnem in ("call", "callq", "loop"):
                unknown = True
            continue
        if it.get("control"):
            # Unknown instruction modelled as control by asm_mutations: refuse
            # to claim liveness knowledge.
            unknown = True
        succ = []
        if next_instr[i] is not None:
            succ.append(next_instr[i])
        successors[i] = succ
    return instr_idx, successors, unknown


def _effective_reads(it):
    """Register reads with identity-cancelling self-operations refined.

    ``sbb r,r``/``sub r,r``/``xor r,r`` compute a result independent of the
    old value of ``r`` (``-CF`` or zero), so the old register value is not a
    genuine use.  This refinement is exact on x86-64 and keeps the liveness
    check conservative: every other read stays.
    """
    reads = set(it.get("reads", set()))
    ops = it.get("operands", [])
    if it.get("mnem") in ("sub", "subq", "sbb", "sbbq", "xor") and len(ops) >= 2:
        r0, _ = _canon_reg(ops[0])
        r1, _ = _canon_reg(ops[1])
        if r0 is not None and r0 == r1:
            reads.discard(r0)
    return reads


def liveness(items):
    """Conservative backward register/flag liveness over the decoded CFG.

    Returns (live_out_regs, live_out_flags, unknown).  An unknown instruction
    or unresolved branch target makes ``unknown`` true; callers must refuse to
    emit a rewrite that relies on liveness then.
    """
    instr_idx, successors, unknown = build_cfg(items)
    live_in_r = {i: set() for i in instr_idx}
    live_in_f = {i: set() for i in instr_idx}
    live_out_r = {i: set() for i in instr_idx}
    live_out_f = {i: set() for i in instr_idx}
    all_regs = set(am.REGS64)
    changed = True
    while changed:
        changed = False
        for i in reversed(instr_idx):
            it = items[i]
            out_r, out_f = set(), set()
            for s in successors.get(i, []):
                if s is None:
                    unknown = True
                    out_r |= all_regs
                    out_f |= FLAGS
                else:
                    out_r |= live_in_r[s]
                    out_f |= live_in_f[s]
            if unknown:
                out_r |= all_regs
                out_f |= FLAGS
            live_out_r[i] = out_r
            live_out_f[i] = out_f
            in_r = _effective_reads(it) | (out_r - set(it.get("writes", set())))
            in_f = (set(it.get("reads_flags", set()))
                    | (out_f - set(it.get("writes_flags", set()))))
            if in_r != live_in_r[i] or in_f != live_in_f[i]:
                live_in_r[i] = in_r
                live_in_f[i] = in_f
                changed = True
    return live_out_r, live_out_f, unknown


def raw_substitution_candidates(items):
    """Enumerate every catalogue rewrite candidate, sound or not."""
    candidates = []

    def add(form, kind, index, it, replacement, required_dead_flags,
            clobbered_regs, equivalence, extra=None):
        cand = {
            "id": f"{kind}:{index}",
            "form": form,
            "kind": kind,
            "index": index,
            "original": it["text"].strip(),
            "replacement": [line.rstrip() for line in replacement],
            "required_dead_flags": sorted(required_dead_flags),
            "clobbered_regs": sorted(clobbered_regs),
            "equivalence": equivalence,
        }
        if extra:
            cand.update(extra)
        candidates.append(cand)

    for index, it in enumerate(items):
        if it["kind"] != "instr" or it["control"]:
            continue
        mnem = it["mnem"]
        ops = it.get("operands", [])
        indent = _indent(it["text"])
        # ---- zeroing idioms -------------------------------------------------
        if mnem == "xor" and len(ops) == 2:
            r0, tok0 = _canon_reg(ops[0])
            r1, tok1 = _canon_reg(ops[1])
            if r0 is not None and r0 == r1 and r0 != "rsp":
                reg = r0
                add("zeroing_idiom", "xor_to_mov64", index, it,
                    [f"{indent}mov {reg}, 0"], FLAGS, [],
                    "xor r,r zeroes r; replacement zeroes r and touches no flags, "
                    "so the flags the original clears must be dead",
                    {"reg": reg})
                add("zeroing_idiom", "xor_to_mov32", index, it,
                    [f"{indent}mov {alias32(reg)}, 0"], FLAGS, [],
                    "mov r32,0 zero-extends to r=0 on x86-64 and touches no flags; "
                    "the flags the original clears must be dead",
                    {"reg": reg, "alias32": alias32(reg)})
                add("zeroing_idiom", "xor_to_sub", index, it,
                    [f"{indent}sub {reg}, {reg}"], FLAGS, [],
                    "sub r,r zeroes r and writes flags; the original xor also "
                    "writes flags, so all flags that differ must be dead",
                    {"reg": reg})
                add("zeroing_idiom", "xor_to_and0", index, it,
                    [f"{indent}and {reg}, 0"], FLAGS, [],
                    "and r,0 zeroes r and writes flags; all differing flags must "
                    "be dead",
                    {"reg": reg})
        if mnem in ("mov", "movq") and len(ops) == 2:
            dst, dst_tok = _canon_reg(ops[0])
            if dst is not None and _is_zero_literal(ops[1]) and dst != "rsp":
                if dst_tok != dst:  # 32-bit or narrower zero-extending form
                    add("zeroing_idiom", "mov32_zero_to_mov64", index, it,
                        [f"{indent}mov {dst}, 0"], frozenset(), [],
                        "mov r32,0 and mov r64,0 both set the full 64-bit "
                        "register to zero and touch no flags",
                        {"reg": dst, "alias32": dst_tok})
                    add("zeroing_idiom", "mov32_zero_to_xor", index, it,
                        [f"{indent}xor {dst}, {dst}"], FLAGS, [],
                        "xor r,r zeroes r but writes flags; the original mov "
                        "wrote none, so every flag must be dead",
                        {"reg": dst, "alias32": dst_tok})
                else:
                    add("zeroing_idiom", "mov64_zero_to_xor", index, it,
                        [f"{indent}xor {dst}, {dst}"], FLAGS, [],
                        "xor r,r zeroes r but writes flags; the original mov "
                        "wrote none, so every flag must be dead",
                        {"reg": dst})
        # ---- lea/add address arithmetic ------------------------------------
        if mnem in ("inc", "dec") and len(ops) == 1:
            reg, _ = _canon_reg(ops[0])
            if reg is not None and reg != "rsp":
                delta = "+1" if mnem == "inc" else "-1"
                add("lea_add_arithmetic", f"{mnem}_to_lea", index, it,
                    [f"{indent}lea {reg}, [{reg}{delta}]"], NON_CF_FLAGS, [],
                    f"{mnem} writes all flags except CF and preserves CF; lea "
                    "writes no flags and preserves CF, so every non-CF flag must "
                    "be dead",
                    {"reg": reg, "delta": 1 if mnem == "inc" else -1})
        if mnem in ("add", "addq") and len(ops) == 2:
            d, _ = _canon_reg(ops[0])
            s, _ = _canon_reg(ops[1])
            if d is not None and s is not None and d != "rsp" and s != "rsp":
                add("lea_add_arithmetic", "add_to_lea", index, it,
                    [f"{indent}lea {d}, [{d}+{s}]"], FLAGS, [],
                    "lea d,[d+s] computes the same sum without flags; the add's "
                    "flags must all be dead",
                    {"dest": d, "src": s})
            # A memory-destination add cannot be expressed by lea (which writes
            # no memory); it is recorded as inapplicable rather than a candidate.
        # ---- sub -> neg + add ----------------------------------------------
        if mnem in ("sub", "subq") and len(ops) == 2:
            d, _ = _canon_reg(ops[0])
            s, _ = _canon_reg(ops[1])
            if d is not None and s is not None and d != s and d != "rsp" and s != "rsp":
                add("sub_neg_add", "sub_to_neg_add", index, it,
                    [f"{indent}neg {s}", f"{indent}add {d}, {s}"], FLAGS, [s],
                    "d := d + (-s) equals d - s modulo 2^64; s is overwritten, "
                    "so s must be dead after the site, and all flags must be dead",
                    {"dest": d, "src": s})
        # ---- test -> and / or ----------------------------------------------
        if mnem == "test" and len(ops) == 2:
            r0, _ = _canon_reg(ops[0])
            r1, _ = _canon_reg(ops[1])
            if r0 is not None and r0 == r1 and r0 != "rsp":
                add("test_and", "test_to_and", index, it,
                    [f"{indent}and {r0}, {r0}"], frozenset(), [],
                    "and r,r writes the same value r and identical ZF/SF/PF/CF/OF "
                    "as test r,r (AF undefined in both)",
                    {"reg": r0})
                add("test_and", "test_to_or", index, it,
                    [f"{indent}or {r0}, {r0}"], frozenset(), [],
                    "or r,r writes the same value r and identical ZF/SF/PF/CF/OF "
                    "as test r,r (AF undefined in both)",
                    {"reg": r0})
    return candidates


def apply_substitution_candidate(items, candidate):
    out = []
    for i, it in enumerate(items):
        if i == candidate["index"]:
            for line in candidate["replacement"]:
                new_item = am.analyze(line)
                new_item["site"] = candidate["id"]
                out.append(new_item)
        else:
            out.append(it)
    return out


def verify_substitution_candidate(items, candidate):
    """Conservative soundness check on the rewritten CFG."""
    mutated = apply_substitution_candidate(items, candidate)
    live_out_r, live_out_f, unknown = liveness(mutated)
    if unknown:
        return False, "liveness-unknown-instruction-or-target"
    tagged = [(i, it.get("site")) for i, it in enumerate(mutated)
              if it.get("site") == candidate["id"]]
    if not tagged:
        return False, "replacement-not-found"
    last_index = tagged[-1][0]
    required = set(candidate["required_dead_flags"])
    live_flags = required & live_out_f.get(last_index, set())
    if live_flags:
        return False, "live-flags:" + ",".join(sorted(live_flags))
    clobbered = set(candidate["clobbered_regs"])
    live_regs = clobbered & live_out_r.get(last_index, set())
    if live_regs:
        return False, "clobbered-register-live:" + ",".join(sorted(live_regs))
    # Equivalent forms must preserve the original destination/value; the
    # catalogue guarantees that by construction, so liveness is the check.
    return True, "sound"


def substitution_catalogue(plain_text):
    items = am.parse(plain_text)
    raw = raw_substitution_candidates(items)
    sound = []
    refused = []
    for cand in raw:
        ok, reason = verify_substitution_candidate(items, cand)
        entry = dict(cand)
        entry["sound"] = ok
        entry["soundness_reason"] = reason
        if ok:
            sound.append(entry)
        else:
            refused.append(entry)
    forms = {}
    for cand in raw:
        forms.setdefault(cand["form"], {
            "candidates": 0, "sound": 0, "refused": 0, "refusal_reasons": {},
        })
        forms[cand["form"]]["candidates"] += 1
    for cand in sound:
        forms[cand["form"]]["sound"] += 1
    for cand in refused:
        forms[cand["form"]]["refused"] += 1
        key = cand["soundness_reason"]
        forms[cand["form"]]["refusal_reasons"][key] = (
            forms[cand["form"]]["refusal_reasons"].get(key, 0) + 1)
    return {
        "items": items,
        "candidates": raw,
        "sound": sound,
        "refused": refused,
        "forms": forms,
        "stage_reasons": {
            "zeroing_idiom": "xor/mov zeroing including 32-bit aliases, sub, and and-zero",
            "lea_add_arithmetic": (
                "inc/dec/add -> lea address arithmetic; memory-destination add "
                "has no lea equivalent and is inapplicable"),
            "sub_neg_add": "sub -> neg + add with source-register liveness",
            "test_and": "test r,r -> and/or r,r exact flag equivalence",
        },
    }


def instruction_substitution_specs(plain_text, seed):
    catalogue = substitution_catalogue(plain_text)
    items = catalogue["items"]
    sound = list(catalogue["sound"])
    rng = random.Random(seed)
    # Group sound alternatives by site and pick one primary per sound site so
    # the target population covers every sound distinct site (up to 8), with
    # the remaining alternatives as seeded fallbacks.  The known prior-duplicate
    # xor->mov64 alternative stays in the catalogue but is never a primary.
    by_site = {}
    for cand in sound:
        by_site.setdefault(cand["index"], []).append(cand)
    site_indices = sorted(by_site)
    rng.shuffle(site_indices)
    primaries = []
    fallbacks = []
    for site in site_indices:
        alternatives = list(by_site[site])
        rng.shuffle(alternatives)
        chosen = None
        rest = []
        for cand in alternatives:
            if chosen is None and cand["kind"] != "xor_to_mov64":
                chosen = cand
            else:
                rest.append(cand)
        if chosen is None:
            chosen = rest.pop(0)
        primaries.append(chosen)
        fallbacks.extend(rest)
    ordered = primaries + fallbacks
    for candidate_index, cand in enumerate(ordered):
        mutated = apply_substitution_candidate(items, cand)
        source = "\n".join(it["text"] for it in mutated) + "\n"
        meta = {
            "operator": "instruction_substitution",
            "candidate_index": candidate_index,
            "form": cand["form"],
            "kind": cand["kind"],
            "index": cand["index"],
            "original": cand["original"],
            "replacement": cand["replacement"],
            "required_dead_flags": cand["required_dead_flags"],
            "clobbered_regs": cand["clobbered_regs"],
            "equivalence": cand["equivalence"],
            "soundness_reason": cand["soundness_reason"],
            "source_diff": "".join(difflib.unified_diff(
                plain_text.splitlines(keepends=True),
                source.splitlines(keepends=True),
                fromfile="bignum_cmadd.clean.S",
                tofile=f"bignum_cmadd_subst_{cand['kind']}_{cand['index']}.S",
            )),
        }
        for key in ("reg", "alias32", "dest", "src", "delta"):
            if key in cand:
                meta[key] = cand[key]
        yield {"source": source, "meta": meta}


# ---------------------------------------------------------------------------
# Control-flow and label integrity checks
# ---------------------------------------------------------------------------


def source_control_signature(items):
    labels = []
    control = []
    for item in items:
        text = item["text"].strip()
        if item["kind"] == "fixed" and text.endswith(":") and not text.startswith("."):
            labels.append(text[:-1])
        if item["kind"] == "instr" and item.get("control"):
            control.append((item["mnem"], tuple(item.get("operands", []))))
    return {"labels": labels, "control": control}


def object_control_signature(obj_path):
    proc = subprocess.run(
        [gv.OBJDUMP, "-d", "--no-show-raw-insn", str(obj_path)],
        capture_output=True, text=True)
    if proc.returncode != 0:
        raise RuntimeError(f"objdump failed for {obj_path}: {proc.stderr}")
    labels, edges = [], []
    for line in proc.stdout.splitlines():
        m = LABEL_LINE_RE.match(line.strip())
        if m:
            labels.append(m.group(2))
            continue
        m = INSN_LINE_RE.match(line)
        if not m:
            continue
        mnem, rest = m.group(2).lower(), m.group(3)
        if mnem.startswith("j") or mnem in {"call", "ret", "retq", "loop"}:
            target = None
            tm = re.search(r"<([^>]+)>", rest)
            if tm:
                target = tm.group(1)
            edges.append((mnem, target))
    return {"labels": labels, "edges": edges}


def preprocess_clean(src_path):
    proc = subprocess.run([gv.GCC, "-E", f"-I{INCLUDE}", str(src_path)],
                          capture_output=True)
    if proc.returncode != 0:
        raise RuntimeError(proc.stderr.decode(errors="replace"))
    return am.clean_preprocessed(proc.stdout.decode(errors="replace"))


# ---------------------------------------------------------------------------
# Population generation
# ---------------------------------------------------------------------------


def process_operator(name, description, specs, target, base_items, base_obj_sig,
                     base_source_sig, global_seen, base_text_size, base_ret):
    variants = []
    duplicates = []
    assemble_failures = []
    source_checks_failures = []
    layout_failures = []
    control_flow_failures = []
    attempted = 0
    consumed = 0

    for cand_index, spec in enumerate(specs):
        if target is not None and len(variants) >= target:
            break
        attempted += 1
        consumed = cand_index + 1
        index = len(variants)
        src_path = SRC_DIR / f"{name}_{index:03d}.S"
        obj_path = OBJ_DIR / f"{name}_{index:03d}.o"
        src_path.write_text(spec["source"])

        ok, err = gv.assemble(src_path, obj_path)
        if not ok:
            assemble_failures.append({
                "candidate_index": cand_index,
                "error": err.strip(),
                "meta": spec["meta"],
            })
            continue
        obj_sha = sha256_file(obj_path)
        if obj_sha in global_seen:
            prior_sources = sorted(PRIOR_DIGEST_SOURCES.get(obj_sha, []))
            if obj_sha == base_obj_sig["sha256"]:
                dup_kind = "original"
            elif prior_sources:
                dup_kind = "prior-manifest"
            else:
                dup_kind = "previously-selected-this-run"
            duplicates.append({
                "candidate_index": cand_index,
                "object_sha256": obj_sha,
                "kind": dup_kind,
                "prior_manifest_sources": prior_sources,
                "meta": spec["meta"],
            })
            continue

        try:
            clean_text = preprocess_clean(src_path)
            var_items = am.parse(clean_text)
            var_source_sig = source_control_signature(var_items)
            base_labels, base_targets = gv.labels_and_targets(base_items)
            var_labels, var_targets = gv.labels_and_targets(var_items)
        except Exception as exc:  # noqa: BLE001
            source_checks_failures.append({
                "candidate_index": cand_index,
                "error": str(exc),
                "meta": spec["meta"],
            })
            continue
        if (var_labels != base_labels or var_targets != base_targets
                or var_source_sig != base_source_sig):
            source_checks_failures.append({
                "candidate_index": cand_index,
                "error": "labels-targets-or-control-changed",
                "meta": spec["meta"],
            })
            continue

        try:
            layout = derive_layout(obj_path)
        except Exception as exc:  # noqa: BLE001
            layout_failures.append({
                "candidate_index": cand_index,
                "error": str(exc),
                "meta": spec["meta"],
            })
            continue

        try:
            var_obj_sig = object_control_signature(obj_path)
        except Exception as exc:  # noqa: BLE001
            control_flow_failures.append({
                "candidate_index": cand_index,
                "error": str(exc),
                "meta": spec["meta"],
            })
            continue
        if (var_obj_sig["labels"] != base_obj_sig["labels"]
                or var_obj_sig["edges"] != base_obj_sig["edges"]):
            control_flow_failures.append({
                "candidate_index": cand_index,
                "error": "object-labels-or-control-flow-changed",
                "meta": spec["meta"],
            })
            continue

        global_seen.add(obj_sha)
        staged_obj = S2N_OBJ_DIR / f"bignum_cmadd_{TAG}_{name}_{index:03d}.o"
        staged_obj.write_bytes(obj_path.read_bytes())
        query_path = QUERY_DIR / f"{name}_{index:03d}.query"
        frozen_text = FROZEN_QUERY.read_text()
        role_map = spec["meta"].get("role_map") or {}
        save_slot = spec["meta"].get("save_slot")
        maychange_add = []
        for reg in list(role_map.values()) + ([save_slot] if save_slot else []):
            upper = str(reg).upper()
            if upper and upper not in maychange_add:
                maychange_add.append(upper)
        maychange_add.sort()
        gen_query_text = generate_cmadd_query(
            frozen_text, layout["span"], layout["exit_label"],
            entry_label=layout["entry_label"],
            maychange_add_regs=maychange_add)
        _, entry_round, exit_round = parse_query_layout(gen_query_text)
        _, maychange_round = parse_maychange_register_list(gen_query_text)
        _, old_maychange = parse_maychange_register_list(frozen_text)
        maychange_added = [r for r in maychange_round if r not in old_maychange]
        if (entry_round != layout["entry_label"]
                or exit_round != layout["exit_label"]):
            raise RuntimeError("generated query layout did not round-trip")
        if set(maychange_add) - set(maychange_round):
            raise RuntimeError("generated query MAYCHANGE omitted a mutated register")
        query_path.write_text(gen_query_text)

        answer_path = ANS_DIR / f"{name}_{index:03d}.generated.answer"
        cmd, rc, out, err = run_emitter_cmadd(staged_obj, query_path, answer_path)
        (LOG_DIR / f"{name}_{index:03d}.generated.out").write_text(out)
        (LOG_DIR / f"{name}_{index:03d}.generated.err").write_text(err)
        route_lines = [line for line in out.splitlines()
                       if line.startswith("ROUTE_REASON")]
        wrote = next((line for line in out.splitlines()
                      if line.startswith("wrote ")), None)
        answer_sha = answer_bytes = None
        if rc == 0 and answer_path.is_file():
            data = answer_path.read_bytes()
            answer_sha = sha256_bytes(data)
            answer_bytes = len(data)
        elif answer_path.exists():
            answer_path.unlink()
        refusal_class = None if rc == 0 else classify_refusal(err)
        refusal_text = None if rc == 0 else err.strip()

        entry = {
            "operator": name,
            "index": index,
            "candidate_index": cand_index,
            "attempt": attempted - 1,
            "source": rel(src_path),
            "source_sha256": sha256_file(src_path),
            "local_object": rel(obj_path),
            "object": rel(staged_obj),
            "object_sha256": obj_sha,
            "object_bytes": staged_obj.stat().st_size,
            "text_size": f"0x{layout['text_size']:x}",
            "ret_full_offset": f"0x{layout['ret_full']:x}",
            "ret_stripped_offset": f"0x{layout['ret_stripped']:x}",
            "derived_code_span": f"0x{layout['span']:x}",
            "derived_entry_label": f"0x{layout['entry_label']:x}",
            "derived_exit_label": f"0x{layout['exit_label']:x}",
            "epilogue_pop_count": layout["epilogue_pop_count"],
            "epilogue_pops": layout["epilogue_pops"],
            "instruction_count": layout["instruction_count"],
            "layout_changed": not (
                layout["text_size"] == base_text_size
                and layout["ret_stripped"] == base_ret),
            "generated_query": rel(query_path),
            "generated_query_sha256": sha256_file(query_path),
            "generated_query_equals_frozen": gen_query_text == frozen_text,
            "maychange_added_regs": maychange_added,
            "statement_adaptation": {
                "entry_offset_changed": layout["entry_label"] != 1,
                "entry_label": f"0x{layout['entry_label']:x}",
                "maychange_added_regs": maychange_added,
                "reason": (
                    "2-byte push save slot shifts the post-push entry offset; "
                    "MAYCHANGE register clobber list widened to a sound superset "
                    "of the original list plus the mutated role registers"),
            },
            "emitter_command": [str(Path(c).resolve()) if i == 0 else (
                rel(c) if os.path.exists(str(c)) else c)
                for i, c in enumerate(cmd)],
            "emitter_rc": rc,
            "emitter_stdout": rel(LOG_DIR / f"{name}_{index:03d}.generated.out"),
            "emitter_stderr": rel(LOG_DIR / f"{name}_{index:03d}.generated.err"),
            "route_lines": route_lines,
            "wrote": wrote,
            "answer": rel(answer_path) if rc == 0 else None,
            "answer_sha256": answer_sha,
            "answer_bytes": answer_bytes,
            "refusal_class": refusal_class,
            "refusal_text": refusal_text,
            "metadata": spec["meta"],
            "labels_and_targets_preserved": True,
            "object_control_flow_preserved": True,
        }
        variants.append(entry)

        status = "emitted" if rc == 0 else (refusal_class or "refused")
        print(f"[{name}] variant {index:03d} (cand {cand_index:03d}): "
              f"ret=0x{layout['ret_stripped']:x} span=0x{layout['span']:x} "
              f"entry=0x{layout['entry_label']:x} "
              f"exit=0x{layout['exit_label']:x} "
              f"maychange_add={maychange_added} object={obj_sha[:12]} "
              f"{status}", flush=True)

    if target is not None and len(variants) < target:
        print(f"generate_cmadd_variants: WARNING {name}: only {len(variants)}/"
              f"{target} sound distinct variants from {len(specs)} candidates",
              file=sys.stderr)

    emitted = [v for v in variants if v["emitter_rc"] == 0]
    refused = [v for v in variants if v["emitter_rc"] != 0]
    refusal_counts = {}
    for v in refused:
        key = v["refusal_class"]
        refusal_counts[key] = refusal_counts.get(key, 0) + 1
    answer_hashes = {}
    for v in emitted:
        answer_hashes.setdefault(v["answer_sha256"], []).append(v["index"])
    duplicate_answers = {h: idx for h, idx in answer_hashes.items() if len(idx) > 1}

    result = {
        "description": description,
        "target": target,
        "candidates_generated": len(specs),
        "candidates_consumed": consumed,
        "attempts": attempted,
        "assembled_ok": attempted - len(assemble_failures),
        "distinct_selected": len(variants),
        "skipped_total": (len(duplicates) + len(assemble_failures)
                          + len(source_checks_failures) + len(layout_failures)
                          + len(control_flow_failures)),
        "duplicates_skipped": duplicates,
        "assemble_failures": assemble_failures,
        "source_checks_failures": source_checks_failures,
        "layout_failures": layout_failures,
        "control_flow_failures": control_flow_failures,
        "emitted": len(emitted),
        "refused": len(refused),
        "emission_pass_rate": {
            "emitted_over_total": f"{len(emitted)}/{len(variants)}",
            "percent": round(100.0 * len(emitted) / len(variants), 2)
            if variants else 0.0,
        },
        "refusal_class_counts": refusal_counts,
        "distinct_answer_hashes": len(answer_hashes),
        "answer_sha_groups": {
            sha: indices for sha, indices in sorted(answer_hashes.items())
        },
        "duplicate_answer_groups": duplicate_answers,
        "variants": variants,
    }
    return result


# ---------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------


def parse_args(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--seed-register", type=int,
                        default=_env_int("TEKMERION_SEED_REGISTER", SEED_REGISTER))
    parser.add_argument("--seed-substitution", type=int,
                        default=_env_int("TEKMERION_SEED_SUBSTITUTION",
                                         SEED_SUBSTITUTION))
    parser.add_argument("--out-root", default=os.environ.get("TEKMERION_OUT_ROOT"))
    parser.add_argument("--manifest", default=os.environ.get("TEKMERION_MANIFEST"))
    return parser.parse_args(argv)


def _env_int(name, default):
    value = os.environ.get(name)
    return default if value is None else int(value)


def main(argv=None):
    args = parse_args(argv)
    configure_paths(args.out_root, args.manifest)
    if args.seed_register not in (SEED_REGISTER,):
        die("seed override is not supported for the frozen XCII.704 population")
    if args.seed_register in PRIOR_SEEDS:
        die("fresh seed collides with a prior experiment seed")

    check_inputs()
    for directory in (SRC_DIR, OBJ_DIR, ANS_DIR, LOG_DIR, QUERY_DIR, PRE_DIR,
                      S2N_OBJ_DIR):
        directory.mkdir(parents=True, exist_ok=True)
    MANIFEST.parent.mkdir(parents=True, exist_ok=True)

    for stale in S2N_OBJ_DIR.glob(f"bignum_cmadd_{TAG}_*.o"):
        stale.unlink()
    for directory, pattern in (
        (SRC_DIR, "*.S"), (OBJ_DIR, "*.o"), (ANS_DIR, "*.answer"),
        (LOG_DIR, "*"), (QUERY_DIR, "*.query"), (PRE_DIR, "*"),
    ):
        for stale in directory.glob(pattern):
            if stale.is_file():
                stale.unlink()

    freeze_before = verify_frozen()
    if sha256_file(ORIGINAL_SRC) != EXPECTED_ORIGINAL_SRC_SHA256:
        die("original bignum_cmadd.S sha256 differs from the brief")
    if sha256_file(ORIGINAL_OBJ) != EXPECTED_ORIGINAL_OBJ_SHA256:
        die("original bignum_cmadd.o sha256 differs from the brief")
    if sha256_file(FROZEN_QUERY) != EXPECTED_FROZEN_QUERY_SHA256:
        die("frozen cmadd statement sha256 differs from the brief")

    original_text = ORIGINAL_SRC.read_text()
    frozen_text = FROZEN_QUERY.read_text()
    original_obj_sha = sha256_file(ORIGINAL_OBJ)

    base_layout = derive_layout(ORIGINAL_OBJ)
    frozen_span, frozen_entry, frozen_exit = parse_query_layout(frozen_text)
    if base_layout["ret_full"] != 0x83 or base_layout["ret_stripped"] != 0x7f:
        die(f"unexpected original ret offsets: {base_layout}")
    if (frozen_span != base_layout["span"]
            or frozen_entry != base_layout["entry_label"]
            or frozen_exit != base_layout["exit_label"]):
        die(f"original layout does not match frozen query: "
            f"object=({base_layout['span']:#x},{base_layout['entry_label']:#x},"
            f"{base_layout['exit_label']:#x}) "
            f"query=({frozen_span:#x},{frozen_entry:#x},{frozen_exit:#x})")
    if generate_cmadd_query(frozen_text, frozen_span, frozen_exit) != frozen_text:
        die("generated original query is not byte-identical to the frozen query")
    if base_layout["text_size"] - ENDBR64_BYTES != frozen_span:
        die("original .text size minus endbr64 does not equal the frozen span")

    pre = subprocess.run([gv.GCC, "-E", f"-I{INCLUDE}", str(ORIGINAL_SRC)],
                         capture_output=True)
    if pre.returncode != 0:
        die(f"preprocessing failed: {pre.stderr.decode(errors='replace')}")
    plain_text = am.clean_preprocessed(pre.stdout.decode(errors="replace"))
    plain_path = PRE_DIR / "original.clean.S"
    plain_path.write_text(plain_text)
    pre_obj = PRE_DIR / "original.clean.o"
    ok, err = gv.assemble(plain_path, pre_obj)
    if not ok:
        die(f"preprocessed original failed to assemble: {err}")
    if sha256_file(pre_obj) != original_obj_sha:
        die("preprocessed original does not assemble byte-identically to the sealed object")

    base_items = am.parse(plain_text)
    base_source_sig = source_control_signature(base_items)
    base_obj_sig = object_control_signature(ORIGINAL_OBJ)
    base_obj_sig["sha256"] = original_obj_sha

    baseline_answer = ANS_DIR / "original.answer"
    base_cmd, base_rc, base_out, base_err = run_emitter_cmadd(
        ORIGINAL_OBJ, FROZEN_QUERY, baseline_answer)
    (LOG_DIR / "original.out").write_text(base_out)
    (LOG_DIR / "original.err").write_text(base_err)
    if base_rc != 0:
        die(f"baseline emitter failed rc={base_rc}: {base_err.strip()}")
    base_answer_sha = sha256_file(baseline_answer)
    base_answer_bytes = baseline_answer.stat().st_size
    if base_answer_sha != EXPECTED_BASELINE_ANSWER_SHA256:
        die(f"baseline answer sha256 {base_answer_sha} differs from sealed original "
            f"{EXPECTED_BASELINE_ANSWER_SHA256}")
    if base_answer_bytes != EXPECTED_BASELINE_ANSWER_BYTES:
        die(f"baseline answer bytes {base_answer_bytes} differ from sealed original "
            f"{EXPECTED_BASELINE_ANSWER_BYTES}")

    global PRIOR_DIGESTS, PRIOR_DIGEST_SOURCES, PRIOR_MANIFEST_FILES
    prior_sources, prior_per_file, manifest_meta = load_prior_digest_sources()
    PRIOR_DIGEST_SOURCES = prior_sources
    PRIOR_DIGESTS = set(prior_sources)
    PRIOR_MANIFEST_FILES = manifest_meta
    prior_digests = PRIOR_DIGESTS
    global_seen = {original_obj_sha} | prior_digests

    pool_info = decode_register_pool(original_text, ORIGINAL_OBJ)
    fresh_assignments = fresh_register_assignments(pool_info)

    register_specs = list(register_permutation_specs(
        original_text, args.seed_register, pool_info))

    print(f"register_permutation: pool={pool_info['allocatable_pool']} "
          f"caller={pool_info['caller_saved_pool']} "
          f"callee={pool_info['callee_saved_pool']} "
          f"safe_total={pool_info['safe_assignments_total']} "
          f"fresh={len(fresh_assignments)} "
          f"entry=0x{base_layout['entry_label']:x} "
          f"frozen_entry=0x{frozen_entry:x}", flush=True)

    operators = {}
    operators["register_permutation"] = process_operator(
        "register_permutation",
        "fresh ABI-safe register permutations over the decoded pool "
        "{r10,r11} + one callee-saved save slot chosen from {rbx,r12,r13,r14,r15}, "
        "rebinding the entry push/pop and 32-bit aliases; assignments outside "
        "the original, the prior exhaustive five over {r10,r11,rbx}, and the "
        "XCII.691/XCII.692/XCII.703 prior selected objects; variant statements "
        "adapt the post-push entry offset and widen MAYCHANGE conservatively",
        register_specs, REGISTER_TARGET, base_items, base_obj_sig,
        base_source_sig, global_seen, base_layout["text_size"],
        base_layout["ret_stripped"])

    freeze_after = verify_frozen()
    freeze_identical = (
        [c["live_sha256"] for c in freeze_before["checks"]]
        == [c["live_sha256"] for c in freeze_after["checks"]]
        and freeze_before["git_revision"] == freeze_after["git_revision"]
    )
    if not freeze_identical:
        die("live freeze changed during generation")
    if freeze_before["git_revision"] != freeze_after["git_revision"]:
        die("git revision changed during generation")

    all_variants = [v for op in operators.values() for v in op["variants"]]
    all_digests = [v["object_sha256"] for v in all_variants]
    digest_counts = Counter(all_digests)
    repeated = {d: n for d, n in digest_counts.items() if n > 1}
    if repeated:
        die(f"duplicate object digests across selected variants: {repeated}")
    if original_obj_sha in all_digests:
        die("a mutated variant object equals the original object digest")

    manifest = {
        "experiment": EXPERIMENT,
        "task": ("XCII.704 fresh-seed 6923 register-role/frame independent cmadd "
                 "population for x86.bignum_cmadd.BIGNUM_CMADD_CORRECT under "
                 "the final refrozen release engine (emission only)"),
        "generator": rel(HERE),
        "generator_sha256": sha256_file(HERE),
        "operators_order": ["register_permutation"],
        "seeds": {
            "register_permutation": args.seed_register,
            "prior_seeds": sorted(PRIOR_SEEDS),
            "fresh_seed_note": (
                "seed 6923 distinct from all prior madd/cmadd seeds in the "
                "experiment manifests and the brief: {464, 4641, 4661, "
                "5331-5336, 6551-6553, 6641-6643, 6661-6663, 6691, 6692, "
                "6721, 6911, 6912, 6921, 6922}"),
        },
        "targets": {
            "register_permutation": REGISTER_TARGET,
        },
        "fixed_abi": FIXED_ABI,
        "register_pool": {
            "x86_gpr64": pool_info["x86_gpr64"],
            "fixed_abi_bindings": pool_info["fixed_abi_bindings"],
            "fixed_reasoning": pool_info["fixed_reasoning"],
            "fixed_registers": pool_info["fixed_registers"],
            "allocatable_pool": pool_info["allocatable_pool"],
            "caller_saved_pool": pool_info["caller_saved_pool"],
            "callee_saved_pool": pool_info["callee_saved_pool"],
            "existing_save_slots": pool_info["existing_save_slots"],
            "save_slot_capacity": pool_info["save_slot_capacity"],
            "alias32": pool_info["alias32"],
            "safe_assignments_total": pool_info["safe_assignments_total"],
            "safe_assignments": [
                {"role_map": item["role_map"], "save_slot": item["save_slot"]}
                for item in pool_info["safe_assignments"]
            ],
            "excluded_original": ORIGINAL_FREE,
            "excluded_prior_exhaustive_five": [
                d for d in prior_exhaustive_role_maps()
                if d != ORIGINAL_FREE
            ],
            "excluded_count": 6,
            "fresh_assignments_count": len(fresh_assignments),
            "fresh_assignments": [
                {"role_map": item["role_map"], "save_slot": item["save_slot"]}
                for item in fresh_assignments
            ],
        },
        "statement_adaptation": {
            "scope": "register_permutation variants only",
            "entry_offset": (
                "the frozen query enters at pc+1 after the 1-byte push rbx; "
                "variants whose 2-byte push r12-r15 save slot shifts the "
                "post-push entry to pc+2 adapt the entry token"),
            "maychange": (
                "the single MAYCHANGE register-clobber list is widened to a "
                "sound superset: original allowed registers plus every role "
                "register written by the mutated object; no original allowed "
                "register is removed"),
            "other_terms": "unchanged; reverse-substitution round-trip checked",
        },
        "provenance": {
            "original_source": rel(ORIGINAL_SRC),
            "original_source_sha256": sha256_file(ORIGINAL_SRC),
            "original_object": rel(ORIGINAL_OBJ),
            "original_object_sha256": original_obj_sha,
            "frozen_query": rel(FROZEN_QUERY),
            "frozen_query_sha256": sha256_file(FROZEN_QUERY),
            "include_dir": rel(INCLUDE),
            "emitter": rel(EMIT),
            "emitter_sha256": sha256_file(EMIT),
            "emitter_bytes": EMIT.stat().st_size,
            "emit_x86_cli": ("emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT "
                             "--query <query> --object <object> --mode answer --out <out>"),
            "preprocessed_plain": rel(plain_path),
            "preprocessed_sha256": sha256_file(plain_path),
            "preprocessed_assembles_byte_identical": True,
        },
        "freeze_before": freeze_before,
        "freeze_after": freeze_after,
        "freeze_identical_before_after": freeze_identical,
        "layout_derivation": {
            "endbr64_bytes_stripped": ENDBR64_BYTES,
            "exit_rule": ("exit = first address of the trailing pop epilogue "
                          "before ret, else ret itself (decoded from disassembly)"),
            "original_ret_full_offset": f"0x{base_layout['ret_full']:x}",
            "original_ret_stripped_offset": f"0x{base_layout['ret_stripped']:x}",
            "original_text_size": f"0x{base_layout['text_size']:x}",
            "span_delta": "span = ret_stripped + 1",
            "original_entry_label": f"0x{base_layout['entry_label']:x}",
            "original_exit_label": f"0x{base_layout['exit_label']:x}",
            "original_epilogue_pops": base_layout["epilogue_pops"],
            "frozen_span": f"0x{frozen_span:x}",
            "frozen_entry": f"0x{frozen_entry:x}",
            "frozen_exit": f"0x{frozen_exit:x}",
            "entry_rule": (
                "entry offset = trimmed address of the first instruction after "
                "the single leading push prologue (1 for push rbx, 2 for "
                "push r12-r15), decoded from disassembly"),
            "verified_on_original": True,
            "original_generated_query_equals_frozen": True,
        },
        "baseline_original": {
            "object": rel(ORIGINAL_OBJ),
            "object_sha256": original_obj_sha,
            "query": rel(FROZEN_QUERY),
            "query_sha256": sha256_file(FROZEN_QUERY),
            "emitter_command": [str(Path(c).resolve()) if i == 0 else (
                rel(c) if os.path.exists(str(c)) else c)
                for i, c in enumerate(base_cmd)],
            "rc": base_rc,
            "answer": rel(baseline_answer),
            "answer_sha256": base_answer_sha,
            "answer_bytes": base_answer_bytes,
        },
        "operators": operators,
        "dedupe": {
            "global_initial_digest": original_obj_sha,
            "prior_manifest_scan_root": rel(PRIOR_EXPERIMENTS_ROOT) + "/xcii*/**/*.json",
            "files_scanned": len(manifest_meta),
            "files_with_digests": len(prior_per_file),
            "prior_manifests": [manifest_meta[k] for k in sorted(manifest_meta)
                                if manifest_meta[k]["digests_count"] > 0],
            "prior_manifests_note": (
                "object-digest dedupe against every JSON manifest with object "
                "digests under research/experiments/xcii*/ (excluding xcii704, "
                "including xcii691, xcii692 and xcii703) and the original object"),
            "prior_digests_count": len(prior_digests),
            "prior_digests_union_count": len(prior_digests),
            "prior_digests": sorted(prior_digests),
            "total_selected": len(all_variants),
            "distinct_object_digests": len(digest_counts),
            "all_distinct": not repeated,
            "original_not_in_variants": original_obj_sha not in all_digests,
            "prior_overlap_selected": len(set(all_digests) & prior_digests),
            "duplicates_skipped_by_kind": {
                kind: sum(1 for op in operators.values()
                          for dup in op["duplicates_skipped"]
                          if dup["kind"] == kind)
                for kind in ("original", "prior-manifest",
                             "previously-selected-this-run")
            },
        },
        "kernel_verdict": ("NOT RUN here -- emission only; the sequential sealed "
                           "kernel sweep is run by run_sweep.py"),
    }
    MANIFEST.write_text(json.dumps(manifest, indent=2) + "\n")

    print()
    for name in manifest["operators_order"]:
        block = operators[name]
        print(f"{name:26s} attempts={block['attempts']} "
              f"generated={block['candidates_generated']} "
              f"consumed={block['candidates_consumed']} "
              f"selected={block['distinct_selected']} "
              f"emitted={block['emitted']} refused={block['refused']} "
              f"duplicates={len(block['duplicates_skipped'])} "
              f"skipped={block['skipped_total']} "
              f"classes={block['refusal_class_counts']}")
    print(f"total_variants={len(all_variants)} distinct={len(digest_counts)}")
    print(f"manifest={rel(MANIFEST)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
