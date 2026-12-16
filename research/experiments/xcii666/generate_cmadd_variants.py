#!/usr/bin/env python3
"""XCII.666 -- fresh-seed held-out mutation generality test for x86 ``bignum_cmadd``.

This is the fresh-seed out-of-sample follow-up to XCII.655 and XCII.664, run
under the newly built and refrozen release engine that includes the XCII.665
late-``adc`` schedule canonicalization fix (commit 31bb06f).  It derives from
the XCII.664 generator (left untouched) and reuses the conservative mutation
helpers in ``research/experiments/xcii464/asm_mutations.py`` and the layout /
assembly / refusal helpers in
``research/experiments/xcii464/generate_variants.py``.

Three mutation operators are generated from the frozen x86 ``bignum_cmadd``
source/object:

* ``register_permutation`` -- exhaustive control: all non-identity permutations
  of the three free local roles ``i/h/r`` over ``{r10, r11, rbx}``.  Every
  object is expected to duplicate an XCII.655 object and is skipped/counted.
* ``schedule_reordering`` -- ``asm_mutations.generate_reorders`` on the
  cpp-preprocessed cmadd text, window 3, a new fresh seed, target 20 distinct
  sound objects, with object-digest deduplication against the original object
  **and every object digest in both the XCII.655 and XCII.664 generator
  manifests**.
* ``instruction_substitution`` -- exhaustive control:
  ``asm_mutations.generate_substitutions``; every sound site object is expected
  to duplicate a prior object and is skipped/counted.

Every selected variant is assembled (``gcc -E -I.bench/s2n-bignum/include``
then ``as``), its decoded layout is derived from the object (``ret`` full offset
minus the 4-byte ``endbr64`` strip; ``span = ret_stripped + 1``,
``exit = ret_stripped - 1``), and its generated query changes only the two
layout numerals ``(word pc,span)`` and ``pc + exit`` in the frozen statement.
The frozen emitter is run once per variant with the generated query using the
same ``--task`` invocation as the sealed original.  No kernel proof is run here.

Scratch output goes under ``.bench/xcii666/**`` (git-ignored); variant objects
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

EXPERIMENT = "XCII.666"
TAG = "xcii666"

# Fresh seeds, distinct from the madd dev seeds {464, 4641, 4661}, the
# XCII.533/534 seeds {5331, 5332, 5333, 5334}, XCII.655 cmadd seeds
# {6551, 6552, 6553}, and XCII.664 cmadd seeds {6641, 6642, 6643}.
SEED_REGISTER = 6661
SEED_REORDER = 6662
SEED_SUBSTITUTION = 6663

REORDER_WINDOW = 3
REORDER_TARGET = 20
REORDER_CANDIDATE_TARGET = 200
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

DEFAULT_OUT_ROOT = REPO / ".bench/xcii666"
DEFAULT_MANIFEST = HERE.parent / "generator-manifest.json"
DEFAULT_S2N_OBJ_DIR = REPO / ".bench/s2n-bignum/x86/generic"
PRIOR_655_MANIFEST = (
    REPO / "research/experiments/xcii655/generator-manifest.json"
)
PRIOR_664_MANIFEST = (
    REPO / "research/experiments/xcii664/generator-manifest.json"
)
PRIOR_MANIFESTS = {
    "prior-xcii655": PRIOR_655_MANIFEST,
    "prior-xcii664": PRIOR_664_MANIFEST,
}

EXPECTED_ORIGINAL_SRC_SHA256 = (
    "01ac6659eab10b656c00859cd14ccd699d525aca3d06e7210913845973904abf"
)
EXPECTED_ORIGINAL_OBJ_SHA256 = (
    "88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1"
)
EXPECTED_FROZEN_QUERY_SHA256 = (
    "662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8"
)
EXPECTED_EMITTER_SHA256 = (
    "02ea0280d89683db65010723871ea07e8c51076fa28913222dcec391d4d0fc29"
)
EXPECTED_CARGO_LOCK_SHA256 = (
    "259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d"
)
EXPECTED_BASELINE_ANSWER_SHA256 = (
    "316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4"
)
EXPECTED_BASELINE_ANSWER_BYTES = 249701

FIXED_ROLES = ["p", "z", "c", "n", "x"]
FIXED_ABI = {"p": "rdi", "z": "rsi", "c": "r9", "n": "rcx", "x": "r8"}
FREE_ROLES = ["i", "h", "r"]
FREE_REGS = ["r10", "r11", "rbx"]
ORIGINAL_FREE = {"i": "r10", "h": "r11", "r": "rbx"}
ALIAS32 = {"r10": "r10d", "r11": "r11d", "rbx": "ebx"}
MUTABLE_DEFINE_NAMES = ("i", "h", "r", "hshort", "ishort")

MUTABLE_DEFINE_RE = re.compile(r"^(\s*#define\s+)([a-z][a-z0-9]*)(\s+)(\S+)(\s*)$")
FIXED_DEFINE_RE = re.compile(r"^\s*#define\s+([a-z][a-z0-9]*)\s+(\S+)\s*$")

SPAN_RE = re.compile(r"\(word pc,(0x[0-9a-f]+)\)")
RIP_RE = re.compile(r"read RIP s = word\s*\(\s*pc\s*\+\s*(0x[0-9a-f]+)\s*\)")

LABEL_LINE_RE = re.compile(r"^([0-9a-f]+) <([^>]+)>:$")
INSN_LINE_RE = re.compile(r"^\s*([0-9a-f]+):\s+([A-Za-z0-9_.]+)\s*(.*)$")

# Defaults (kept for the reproducible no-argument run).
OUT_ROOT = DEFAULT_OUT_ROOT
MANIFEST = DEFAULT_MANIFEST
PRIOR_DIGESTS = set()
PRIOR_DIGEST_SOURCES = {}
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
    for kind, manifest in PRIOR_MANIFESTS.items():
        need_file(manifest, f"prior generator manifest ({kind})")
    need_tool(EMIT, "frozen emit_x86")
    for tool, label in ((gv.GCC, "gcc"), (gv.AS, "as"),
                        (gv.OBJDUMP, "objdump")):
        need_tool(tool, label)


def load_prior_digest_sources(manifests=None):
    """Object digests selected in prior manifests (all operators), by source."""
    manifests = PRIOR_MANIFESTS if manifests is None else manifests
    per_manifest = {}
    sources = {}
    for kind, path in manifests.items():
        if not Path(path).is_file():
            die(f"missing prior manifest ({kind}): {path}")
        data = json.loads(Path(path).read_text())
        digests = set()
        for block in data.get("operators", {}).values():
            for variant in block.get("variants", []):
                sha = variant.get("object_sha256")
                if sha:
                    digests.add(sha)
        if not digests:
            die(f"prior manifest names no object digests ({kind}): {path}")
        per_manifest[kind] = digests
        for sha in digests:
            sources.setdefault(sha, set()).add(kind)
    return sources, per_manifest


def load_prior_digests(manifests=None):
    """Union of every object digest selected in the prior manifests."""
    sources, _ = load_prior_digest_sources(manifests)
    return set(sources)


# ---------------------------------------------------------------------------
# Freeze verification
# ---------------------------------------------------------------------------


def verify_frozen():
    """Verify the live frozen binaries/lock match research/sealed/frozen.json."""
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
        "frozen_json_sha256": sha256_file(FROZEN_JSON),
        "git_revision": rev.stdout.strip() if rev.returncode == 0 else None,
        "checks": checks,
        "match": True,
    }


# ---------------------------------------------------------------------------
# cmadd layout derivation and generated query
# ---------------------------------------------------------------------------


def parse_frozen_layout(text):
    spans = SPAN_RE.findall(text)
    if len(spans) != 1:
        raise RuntimeError(f"expected one (word pc,0x...) span token, found {spans}")
    rips = RIP_RE.findall(text)
    if len(rips) != 2:
        raise RuntimeError(f"expected two read-RIP offset tokens, found {rips}")
    entry, exit_label = int(rips[0], 16), int(rips[1], 16)
    if entry != 1:
        raise RuntimeError(f"expected entry pc + 0x1, found 0x{entry:x}")
    return int(spans[0], 16), exit_label


def generate_cmadd_query(frozen_text, span, exit_label):
    old_span, old_exit = parse_frozen_layout(frozen_text)
    span_token = f"(word pc,0x{old_span:x})"
    exit_token = f"pc + 0x{old_exit:x}"
    if frozen_text.count(span_token) != 1 or frozen_text.count(exit_token) != 1:
        raise RuntimeError("frozen layout tokens are not unique")
    query = frozen_text.replace(span_token, f"(word pc,0x{span:x})")
    query = query.replace(exit_token, f"pc + 0x{exit_label:x}")
    changed = sum(1 for a, b in zip(frozen_text.splitlines(), query.splitlines())
                  if a != b)
    if len(query.splitlines()) != len(frozen_text.splitlines()):
        raise RuntimeError("generated query changed the line count")
    same = span == old_span and exit_label == old_exit
    if changed != (0 if same else 2):
        raise RuntimeError(f"generated query changed {changed} lines")
    # The entry offset and every other term must be untouched.
    new_span, new_exit = parse_frozen_layout(query)
    if new_span != span or new_exit != exit_label:
        raise RuntimeError("generated query layout numerals did not round-trip")
    if query.replace(f"(word pc,0x{span:x})", span_token).replace(
            f"pc + 0x{exit_label:x}", exit_token) != frozen_text:
        raise RuntimeError("generated query changed terms other than the two layout numerals")
    return query


def derive_layout(obj_path):
    ret_full, ret_stripped, text_size = gv.decode_layout(obj_path)
    return {
        "ret_full": ret_full,
        "ret_stripped": ret_stripped,
        "text_size": text_size,
        "span": ret_stripped + 1,
        "exit_label": ret_stripped - 1,
    }


# ---------------------------------------------------------------------------
# Emitter invocation (same CLI as the sealed original / live tests)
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
# Register-permutation source rewriting
# ---------------------------------------------------------------------------


def _value_for_define(name, assignment):
    if name in FREE_ROLES:
        return assignment[name]
    if name == "hshort":
        return ALIAS32[assignment["h"]]
    if name == "ishort":
        return ALIAS32[assignment["i"]]
    raise ValueError(f"unexpected mutable define {name}")


def rewrite_cmadd_source(text, assignment):
    if set(assignment) != set(FREE_ROLES):
        raise RuntimeError("assignment must cover exactly i, h, r")
    if sorted(assignment.values()) != sorted(FREE_REGS):
        raise RuntimeError("assignment must permute {r10, r11, rbx}")
    if any(reg in FIXED_ABI.values() for reg in assignment.values()):
        raise RuntimeError("assignment touches a fixed ABI register")
    if assignment == ORIGINAL_FREE:
        raise RuntimeError("identity register assignment is not a mutation")

    lines = text.splitlines(keepends=True)
    new_lines = list(lines)
    seen = Counter()
    changed = []
    mutable_lines = set()
    for i, line in enumerate(lines):
        body = line.rstrip("\r\n")
        ending = line[len(body):]
        m = MUTABLE_DEFINE_RE.fullmatch(body)
        if m and m.group(2) in MUTABLE_DEFINE_NAMES:
            prefix, name, sep, old_value, suffix = m.groups()
            new_value = _value_for_define(name, assignment)
            seen[name] += 1
            mutable_lines.add(i)
            new_line = f"{prefix}{name}{sep}{new_value}{suffix}{ending}"
            new_lines[i] = new_line
            if new_line != line:
                changed.append({
                    "line": i + 1,
                    "name": name,
                    "old": old_value,
                    "new": new_value,
                    "text": new_line.rstrip("\n"),
                })
    missing = [n for n in MUTABLE_DEFINE_NAMES if seen[n] != 1]
    if missing:
        raise RuntimeError(f"expected one define line for each of "
                           f"{MUTABLE_DEFINE_NAMES}, missing/extra: {missing}")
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
        if i not in mutable_lines and new_lines[i] != line:
            raise RuntimeError(f"unexpected change outside role define lines at line {i + 1}")
    if not changed:
        raise RuntimeError("register rewrite changed no lines")
    return "".join(new_lines), changed


def register_permutation_specs(original_text, seed):
    perms = [perm for perm in itertools.permutations(FREE_REGS)
             if dict(zip(FREE_ROLES, perm)) != ORIGINAL_FREE]
    if len(perms) != 5:
        raise RuntimeError(f"expected 5 non-identity permutations, got {len(perms)}")
    random.Random(seed).shuffle(perms)
    for perm in perms:
        assignment = dict(zip(FREE_ROLES, perm))
        mutated, changed = rewrite_cmadd_source(original_text, assignment)
        diff = "".join(difflib.unified_diff(
            original_text.splitlines(keepends=True),
            mutated.splitlines(keepends=True),
            fromfile="bignum_cmadd.S",
            tofile=f"bignum_cmadd_reg_{assignment['i']}_{assignment['h']}_{assignment['r']}.S",
        ))
        yield {
            "source": mutated,
            "meta": {
                "operator": "register_permutation",
                "role_map": assignment,
                "fixed_abi": FIXED_ABI,
                "alias_map": {
                    "hshort": ALIAS32[assignment["h"]],
                    "ishort": ALIAS32[assignment["i"]],
                },
                "changed_define_lines": changed,
                "changed_define_line_count": len(changed),
                "source_diff": diff,
            },
        }


# ---------------------------------------------------------------------------
# Conservative schedule / substitution specs (reuse asm_mutations)
# ---------------------------------------------------------------------------


def schedule_reordering_specs(plain_text, seed, window, n_candidates):
    items = am.parse(plain_text)
    for spec in am.generate_reorders(items, seed, n_candidates, window):
        spec["meta"]["operator"] = "schedule_reordering"
        spec["meta"]["window"] = window
        spec["meta"]["seed"] = seed
        spec["meta"]["source_diff"] = "".join(difflib.unified_diff(
            plain_text.splitlines(keepends=True),
            spec["source"].splitlines(keepends=True),
            fromfile="bignum_cmadd.clean.S",
            tofile="bignum_cmadd_reordered.S",
        ))
        yield spec


def instruction_substitution_specs(plain_text, seed):
    items = am.parse(plain_text)
    for spec in am.generate_substitutions(items, seed, 0):
        spec["meta"]["operator"] = "instruction_substitution"
        spec["meta"]["seed"] = seed
        spec["meta"]["source_diff"] = "".join(difflib.unified_diff(
            plain_text.splitlines(keepends=True),
            spec["source"].splitlines(keepends=True),
            fromfile="bignum_cmadd.clean.S",
            tofile="bignum_cmadd_substituted.S",
        ))
        yield spec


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
            prior_kinds = sorted(PRIOR_DIGEST_SOURCES.get(obj_sha, []))
            if obj_sha == base_obj_sig["sha256"]:
                dup_kind = "original"
            elif prior_kinds:
                # Prefer the earliest manifest for a single-kind label.
                dup_kind = ("prior-xcii655" if "prior-xcii655" in prior_kinds
                            else prior_kinds[0])
            else:
                dup_kind = "previously-selected-this-run"
            duplicates.append({
                "candidate_index": cand_index,
                "object_sha256": obj_sha,
                "kind": dup_kind,
                "prior_manifest_kinds": prior_kinds,
                "meta": spec["meta"],
            })
            continue

        # Source-level labels / branch targets / control instructions must be
        # exactly those of the original preprocessed cmadd.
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

        # Decoded layout (requires endbr64 and exactly one ret).
        try:
            layout = derive_layout(obj_path)
        except Exception as exc:  # noqa: BLE001
            layout_failures.append({
                "candidate_index": cand_index,
                "error": str(exc),
                "meta": spec["meta"],
            })
            continue

        # Disassembly-level control-flow / label preservation.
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

        # Selected: register the digest globally, stage under .bench/s2n-bignum,
        # generate the query and run the frozen emitter once.
        global_seen.add(obj_sha)
        staged_obj = S2N_OBJ_DIR / f"bignum_cmadd_{TAG}_{name}_{index:03d}.o"
        staged_obj.write_bytes(obj_path.read_bytes())
        query_path = QUERY_DIR / f"{name}_{index:03d}.query"
        frozen_text = FROZEN_QUERY.read_text()
        gen_query_text = generate_cmadd_query(
            frozen_text, layout["span"], layout["exit_label"])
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
            "derived_exit_label": f"0x{layout['exit_label']:x}",
            "layout_changed": not (
                layout["text_size"] == base_text_size
                and layout["ret_stripped"] == base_ret),
            "generated_query": rel(query_path),
            "generated_query_sha256": sha256_file(query_path),
            "generated_query_equals_frozen": gen_query_text == frozen_text,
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
              f"exit=0x{layout['exit_label']:x} object={obj_sha[:12]} "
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
    parser.add_argument("--seed-reorder", type=int,
                        default=_env_int("TEKMERION_SEED_REORDER", SEED_REORDER))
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

    check_inputs()
    for directory in (SRC_DIR, OBJ_DIR, ANS_DIR, LOG_DIR, QUERY_DIR, PRE_DIR,
                      S2N_OBJ_DIR):
        directory.mkdir(parents=True, exist_ok=True)
    MANIFEST.parent.mkdir(parents=True, exist_ok=True)

    # Clean only this experiment's artefacts.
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

    # Layout derivation on the original object vs the frozen query.
    base_layout = derive_layout(ORIGINAL_OBJ)
    frozen_span, frozen_exit = parse_frozen_layout(frozen_text)
    if base_layout["ret_full"] != 0x83 or base_layout["ret_stripped"] != 0x7f:
        die(f"unexpected original ret offsets: {base_layout}")
    if frozen_span != base_layout["span"] or frozen_exit != base_layout["exit_label"]:
        die(f"original layout does not match frozen query: "
            f"object=({base_layout['span']:#x},{base_layout['exit_label']:#x}) "
            f"query=({frozen_span:#x},{frozen_exit:#x})")
    if generate_cmadd_query(frozen_text, frozen_span, frozen_exit) != frozen_text:
        die("generated original query is not byte-identical to the frozen query")
    if base_layout["text_size"] - ENDBR64_BYTES != frozen_span:
        die("original .text size minus endbr64 does not equal the frozen span")

    # Preprocess original: must assemble byte-identically to the sealed object.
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

    # Baseline emission with the frozen query.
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

    global PRIOR_DIGESTS, PRIOR_DIGEST_SOURCES
    prior_sources, prior_per_manifest = load_prior_digest_sources()
    PRIOR_DIGEST_SOURCES = prior_sources
    PRIOR_DIGESTS = set(prior_sources)
    prior_digests = PRIOR_DIGESTS
    global_seen = {original_obj_sha} | prior_digests

    register_specs = list(register_permutation_specs(original_text, args.seed_register))
    reorder_specs = list(schedule_reordering_specs(
        plain_text, args.seed_reorder, REORDER_WINDOW, REORDER_CANDIDATE_TARGET))
    subst_items = am.parse(plain_text)
    subst_sites = am.substitution_sites(subst_items)
    subst_specs = list(instruction_substitution_specs(
        plain_text, args.seed_substitution))

    print(f"register_permutation: {len(register_specs)} non-identity permutations",
          flush=True)
    print(f"schedule_reordering: {len(reorder_specs)} candidates "
          f"(seed={args.seed_reorder}, window={REORDER_WINDOW}, "
          f"target={REORDER_TARGET})", flush=True)
    print(f"instruction_substitution: {len(subst_sites)} sound site(s), "
          f"{len(subst_specs)} candidate(s)", flush=True)

    operators = {}
    operators["register_permutation"] = process_operator(
        "register_permutation",
        "all non-identity permutations of free roles i,h,r over {r10,r11,rbx} "
        "with matching 32-bit aliases (fixed ABI roles untouched)",
        register_specs, None, base_items, base_obj_sig, base_source_sig,
        global_seen, base_layout["text_size"], base_layout["ret_stripped"])
    operators["schedule_reordering"] = process_operator(
        "schedule_reordering",
        "asm_mutations.generate_reorders with conservative independence "
        "checker, window 3, fresh held-out seed, object-digest dedupe against "
        "the original object and the XCII.655 and XCII.664 manifests",
        reorder_specs, REORDER_TARGET, base_items, base_obj_sig,
        base_source_sig, global_seen, base_layout["text_size"],
        base_layout["ret_stripped"])
    operators["instruction_substitution"] = process_operator(
        "instruction_substitution",
        "asm_mutations.generate_substitutions with forward dead-flag guard "
        "(all sound substitutions found)",
        subst_specs, None, base_items, base_obj_sig, base_source_sig,
        global_seen, base_layout["text_size"], base_layout["ret_stripped"])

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
        "task": ("XCII.666 fresh-seed held-out out-of-sample mutation test for "
                 "x86.bignum_cmadd.BIGNUM_CMADD_CORRECT under the post-XCII.665 "
                 "refrozen release engine (emission only)"),
        "generator": rel(HERE),
        "generator_sha256": sha256_file(HERE),
        "operators_order": ["register_permutation", "schedule_reordering",
                            "instruction_substitution"],
        "seeds": {
            "register_permutation": args.seed_register,
            "schedule_reordering": args.seed_reorder,
            "instruction_substitution": args.seed_substitution,
            "reorder_window": REORDER_WINDOW,
            "fresh_seed_note": ("distinct from madd dev seeds {464, 4641, 4661}, "
                                "XCII.533/534 seeds {5331, 5332, 5333, 5334}, "
                                "XCII.655 cmadd seeds {6551, 6552, 6553}, and "
                                "XCII.664 cmadd seeds {6641, 6642, 6643}"),
        },
        "targets": {
            "register_permutation": "all 5 non-identity permutations",
            "schedule_reordering": REORDER_TARGET,
            "instruction_substitution": "all sound substitutions",
        },
        "fixed_abi": FIXED_ABI,
        "free_roles": {
            "roles": FREE_ROLES,
            "original_registers": ORIGINAL_FREE,
            "register_pool": FREE_REGS,
            "aliases_32bit": ALIAS32,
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
            "emitter_cli_note": ("same --task invocation as the sealed original "
                                 "(research/receipts/xcii635-cmadd-emitter.md and "
                                 "tests/tools_arith_derive.rs); --theorem/--op not needed"),
            "preprocessed_plain": rel(plain_path),
            "preprocessed_sha256": sha256_file(plain_path),
            "preprocessed_assembles_byte_identical": True,
        },
        "freeze_before": freeze_before,
        "freeze_after": freeze_after,
        "freeze_identical_before_after": freeze_identical,
        "layout_derivation": {
            "endbr64_bytes_stripped": ENDBR64_BYTES,
            "original_ret_full_offset": f"0x{base_layout['ret_full']:x}",
            "original_ret_stripped_offset": f"0x{base_layout['ret_stripped']:x}",
            "original_text_size": f"0x{base_layout['text_size']:x}",
            "span_delta": "span = ret_stripped + 1",
            "exit_delta": "exit = ret_stripped - 1",
            "frozen_span": f"0x{frozen_span:x}",
            "frozen_exit": f"0x{frozen_exit:x}",
            "entry_token_unchanged": "pc + 0x1",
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
        "substitution_sites": [am.site_metadata(site) for site in subst_sites],
        "operators": operators,
        "dedupe": {
            "global_initial_digest": original_obj_sha,
            "prior_manifests": [
                {
                    "kind": kind,
                    "path": rel(path),
                    "sha256": sha256_file(path),
                    "digests_count": len(prior_per_manifest[kind]),
                }
                for kind, path in PRIOR_MANIFESTS.items()
            ],
            "prior_manifests_note": ("object-digest dedupe against both the "
                                     "XCII.655 and XCII.664 generator manifests "
                                     "and the original object"),
            "prior_digests_count": len(prior_digests),
            "prior_digests_per_manifest": {
                kind: sorted(prior_per_manifest[kind])
                for kind in PRIOR_MANIFESTS
            },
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
                for kind in ("original", "prior-xcii655", "prior-xcii664",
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
    sys.exit(main())
