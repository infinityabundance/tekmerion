#!/usr/bin/env python3
"""XCII.464 / T11.77.20 mechanical register-permutation generalisation test.

Two clearly separate arms over one deterministic set of register-permutation
variants of x86 ``bignum_madd``:

* **frozen_query** — the frozen statement
  ``.bench/xcii339/x86madd/query.txt`` is used unchanged.  A register rename
  that changes x86 instruction lengths shifts the trimmed span / exit label, so
  the emitter refuses those variants at ``short-exit-mismatch``.
* **generated_query** — for each assembled object the decoded ``ret`` offset is
  read from ``objdump -d`` (the same object the emitter consumes, minus the
  4-byte ``endbr64`` strip), and a per-variant query is derived that changes
  only the two layout numerals ``(word pc,0x8f)`` and ``pc + 0x84``.  The
  theorem, ABI, memory and arithmetic postcondition are byte-identical.

The generated-query arm is a specification-layout adaptation for a generality
test, **not** an official benchmark pass@1 result.

This is an emission-level test only.  It does NOT run HOL and claims no kernel
verdict for any variant.

Design constraints (see the task brief and AGENTS.md):

* no network access; every input must already exist or the script refuses;
* only the eight role ``#define`` lines are rewritten; the licence header and
  every instruction are kept verbatim;
* a fixed seed enumerates the permutations; no permutation is hand-picked or
  rejected for being "hard";
* assembled objects, answers, generated queries and logs live under the
  git-ignored .bench tree; only this script and ``manifest.json`` are tracked.

Run from anywhere:

    python3 research/experiments/xcii464/generate_variants.py
"""

import hashlib
import itertools
import json
import os
import random
import re
import subprocess
import sys
from pathlib import Path

# --------------------------------------------------------------------------
# Fixed provenance
# --------------------------------------------------------------------------

SEED = 464
N_WANTED = 50
ENDBR64_BYTES = 4  # the emitter trims the leading endbr64 before numbering

ROLES = ["c", "h", "l", "x", "y", "i", "k", "m"]
REGISTERS = ["rbx", "rbp", "r10", "r11", "r12", "r13", "r14", "r15"]
ORIGINAL_ROLE_MAP = {
    "c": "r15",
    "h": "r14",
    "l": "r13",
    "x": "r12",
    "y": "r11",
    "i": "rbx",
    "k": "r10",
    "m": "rbp",
}

HERE = Path(__file__).resolve()
REPO = HERE.parents[3]  # research/experiments/xcii464/generate_variants.py

ORIGINAL_SRC = REPO / ".bench/s2n-bignum/x86/generic/bignum_madd.S"
ORIGINAL_OBJ = REPO / ".bench/s2n-bignum/x86/generic/bignum_madd.o"
INCLUDE = REPO / ".bench/s2n-bignum/include"
QUERY = REPO / ".bench/xcii339/x86madd/query.txt"
EMIT = REPO / "target/debug/emit_x86"
HARNESS = REPO / "research/experiments/xcii460/madd_harness.c"
PASS_CLOSE = REPO / "src/tools/arith_derive/pass_close.rs"

BENCH = REPO / ".bench/xcii464"
SRC_DIR = BENCH / "src"
OBJ_DIR = BENCH / "obj"
ANS_DIR = BENCH / "answer"
LOG_DIR = BENCH / "logs"
SEM_DIR = BENCH / "sem"
QUERY_DIR = BENCH / "query"
# The emitter authorises input objects only under .bench/s2n-bignum.
S2N_OBJ_DIR = REPO / ".bench/s2n-bignum/x86/generic"
MANIFEST = REPO / "research/experiments/xcii464/manifest.json"

GCC = "/usr/bin/gcc"
AS = "/usr/bin/as"
OBJCOPY = "/usr/bin/objcopy"
OBJDUMP = "/usr/bin/objdump"

ROLE_DEFINE = re.compile(r"#define (c|h|l|x|y|i|k|m) (\S+)")
RET_LINE = re.compile(r"^\s*([0-9a-f]+):\s*retq?\s*$", re.MULTILINE)


def die(message):
    print(f"generate_variants: {message} (refusing; nothing is fetched)", file=sys.stderr)
    raise SystemExit(2)


def need_file(path):
    if not path.is_file():
        die(f"missing input {path}")


def need_tool(path):
    if not (os.path.isfile(path) and os.access(path, os.X_OK)):
        die(f"missing executable {path}")


def sha256_bytes(data):
    return hashlib.sha256(data).hexdigest()


def sha256_file(path):
    return sha256_bytes(Path(path).read_bytes())


def rel(path):
    try:
        return str(Path(path).resolve().relative_to(REPO))
    except ValueError:
        return str(path)


# --------------------------------------------------------------------------
# Preconditions: refuse if anything is absent, never fetch.
# --------------------------------------------------------------------------


def check_inputs():
    need_file(ORIGINAL_SRC)
    need_file(ORIGINAL_OBJ)
    need_file(INCLUDE / "_internal_s2n_bignum_x86.h")
    need_file(QUERY)
    need_tool(EMIT)
    if not HARNESS.is_file():
        print(
            f"generate_variants: semantic harness {HARNESS} absent; "
            "the emission sweeps can still run, but semantics will be reported "
            "as not run",
            file=sys.stderr,
        )
    need_tool(GCC)
    need_tool(AS)
    need_tool(OBJCOPY)
    need_tool(OBJDUMP)


# --------------------------------------------------------------------------
# Deterministic permutation sequence
# --------------------------------------------------------------------------


def permutation_sequence():
    """All 8! role->register bijections, deterministically shuffled by SEED."""
    canonical = list(itertools.permutations(REGISTERS))
    order = list(canonical)
    random.Random(SEED).shuffle(order)
    # canonical index so the chosen maps are reconstructible without the RNG.
    index_of = {perm: i for i, perm in enumerate(canonical)}
    return [(index_of[perm], perm) for perm in order]


def rewrite_source(text, assignment):
    """Rewrite exactly the eight role #define lines; assert nothing else moves."""
    lines = text.splitlines(keepends=True)
    new_lines = list(lines)
    changed = []
    for i, line in enumerate(lines):
        body = line.rstrip("\n")
        match = ROLE_DEFINE.fullmatch(body)
        if match:
            role = match.group(1)
            new_lines[i] = f"#define {role} {assignment[role]}\n"
            changed.append(i)
    if len(changed) != 8:
        raise RuntimeError(f"expected 8 role #define lines, found {len(changed)}")
    for i, line in enumerate(lines):
        if i not in changed and new_lines[i] != line:
            raise RuntimeError(f"unexpected change on line {i + 1}")
    return "".join(new_lines), len(changed)


# --------------------------------------------------------------------------
# Layout derivation (objdump ret -> trimmed span / exit label)
# --------------------------------------------------------------------------


def decode_layout(obj_path):
    """Return (ret_full, ret_stripped, .text size) from objdump on the object."""
    out = subprocess.run(
        [OBJDUMP, "-d", "--no-show-raw-insn", str(obj_path)],
        capture_output=True,
        text=True,
    )
    if out.returncode != 0:
        raise RuntimeError(f"objdump failed for {obj_path}: {out.stderr}")
    text = out.stdout
    if "\tendbr64" not in text and " endbr64" not in text:
        raise RuntimeError(f"{obj_path}: no endbr64 in disassembly")
    rets = [int(m.group(1), 16) for m in RET_LINE.finditer(text)]
    if len(rets) != 1:
        raise RuntimeError(f"{obj_path}: expected exactly one ret, found {rets}")
    ret_full = rets[0]
    # Section size from objdump's own header is more work than needed: the ret
    # is the last byte of .text here, so size = ret_full + 1.
    text_size = ret_full + 1
    return ret_full, ret_full - ENDBR64_BYTES, text_size


def parse_frozen_layout(query_text):
    span = re.search(r"\(word pc,(0x[0-9a-f]+)\)", query_text)
    exit_label = re.search(r"read RIP s = word \(pc \+ (0x[0-9a-f]+)\)", query_text)
    if not span or not exit_label:
        raise RuntimeError("frozen query layout numerals not found")
    return int(span.group(1), 16), int(exit_label.group(1), 16)


def generate_query(frozen_text, span, exit_label):
    """Change only the two layout numerals; assert everything else is unchanged."""
    old_span, old_exit = parse_frozen_layout(frozen_text)
    span_token = f"(word pc,0x{old_span:x})"
    exit_token = f"pc + 0x{old_exit:x}"
    if frozen_text.count(span_token) != 1:
        raise RuntimeError(f"expected one {span_token!r} in frozen query")
    if frozen_text.count(exit_token) != 1:
        raise RuntimeError(f"expected one {exit_token!r} in frozen query")
    query = frozen_text.replace(span_token, f"(word pc,0x{span:x})")
    query = query.replace(exit_token, f"pc + 0x{exit_label:x}")
    # The only differences must be those two numerals.  The original layout is
    # the fixed point, so there it must change nothing at all.
    changed = [
        (a, b)
        for a, b in zip(frozen_text.splitlines(), query.splitlines())
        if a != b
    ]
    same = span == old_span and exit_label == old_exit
    expected = 0 if same else 2
    if len(changed) != expected:
        raise RuntimeError(
            f"generated query changed {len(changed)} lines, expected {expected}"
        )
    if same and query != frozen_text:
        raise RuntimeError("fixed-point generated query is not byte-identical")
    return query



# --------------------------------------------------------------------------
# Assembly and emission
# --------------------------------------------------------------------------


def assemble(src_path, obj_path):
    pre = subprocess.run(
        [GCC, "-E", f"-I{INCLUDE}", str(src_path)],
        capture_output=True,
    )
    if pre.returncode != 0:
        return False, pre.stderr.decode(errors="replace")
    asm = subprocess.run(
        [AS, "-o", str(obj_path), "-"],
        input=pre.stdout,
        capture_output=True,
    )
    if asm.returncode != 0:
        return False, asm.stderr.decode(errors="replace")
    return True, ""


def run_emitter(obj_path, query_path, out_path):
    proc = subprocess.run(
        [
            str(EMIT),
            "--object",
            str(obj_path),
            "--query",
            str(query_path),
            "--theorem",
            "BIGNUM_MADD_CORRECT",
            "--op",
            "madd",
            "--mode",
            "answer",
            "--out",
            str(out_path),
        ],
        cwd=str(REPO),
        capture_output=True,
    )
    return proc.returncode, proc.stdout.decode(errors="replace"), proc.stderr.decode(
        errors="replace"
    )


def classify_refusal(stderr):
    text = stderr.strip()
    if not text:
        return "none"
    if "is not an instruction boundary" in text or "short-exit-mismatch" in text:
        return "exit-offset-mismatch"
    if "EXIT_CONSERVATION_UNCLOSED" in text:
        return "exit-conservation-unclosed"
    if "REFUSED at close" in text:
        return "refused-at-close"
    if "REFUSED by structure" in text:
        return "refused-by-structure"
    if "REFUSED" in text:
        return "refused-other"
    return "other-error"


def arm_result(index, rc, out, err, answer_path):
    route_lines = [line for line in out.splitlines() if line.startswith("ROUTE_REASON")]
    answer_sha = None
    answer_bytes = None
    contains_close = False
    contains_literal = False
    if rc == 0 and answer_path.is_file():
        data = answer_path.read_bytes()
        answer_sha = sha256_bytes(data)
        answer_bytes = len(data)
        contains_close = b"MADD_PASS_CARRIES" in data
        contains_literal = b"PASS_CLOSE_TACTIC" in data
    elif answer_path.exists():
        # No answer is serialised on refusal; make sure no stale file lies.
        answer_path.unlink()
    return {
        "index": index,
        "emitter_rc": rc,
        "route_lines": route_lines,
        "emitter_stdout": out,
        "answer": rel(answer_path) if rc == 0 else None,
        "answer_sha256": answer_sha,
        "answer_bytes": answer_bytes,
        "contains_MADD_PASS_CARRIES": contains_close,
        "contains_literal_PASS_CLOSE_TACTIC": contains_literal,
        "refusal_class": None if rc == 0 else classify_refusal(err),
        "refusal_text": None if rc == 0 else err.strip(),
        "duplicate_of": [],
    }


def summarise(results):
    emitted = [r for r in results if r["emitter_rc"] == 0]
    refused = [r for r in results if r["emitter_rc"] != 0]
    counts = {}
    for r in refused:
        counts[r["refusal_class"]] = counts.get(r["refusal_class"], 0) + 1
    by_hash = {}
    for r in emitted:
        by_hash.setdefault(r["answer_sha256"], []).append(r["index"])
    for digest, indices in by_hash.items():
        if len(indices) > 1:
            for index in indices:
                for r in results:
                    if r["index"] == index:
                        r["duplicate_of"] = [i for i in indices if i != index]
    total = len(results)
    return {
        "assembled": total,
        "emitted": len(emitted),
        "refused": len(refused),
        "pass_rate": {
            "emitted_over_assembled": f"{len(emitted)}/{total}",
            "percent": round(100.0 * len(emitted) / total, 2) if total else 0.0,
        },
        "refusal_rate": {
            "refused_over_assembled": f"{len(refused)}/{total}",
            "percent": round(100.0 * len(refused) / total, 2) if total else 0.0,
        },
        "refusal_class_counts": counts,
        "distinct_answer_hashes": len(by_hash),
        "duplicate_answer_groups": {
            d: idx for d, idx in by_hash.items() if len(idx) > 1
        },
    }


# --------------------------------------------------------------------------
# Semantic harness (128-bit schoolbook a*b+c)
# --------------------------------------------------------------------------


def run_semantics(index, variant_obj, tag):
    renamed = SEM_DIR / f"{tag}_{index:03d}_renamed.o"
    rename = subprocess.run(
        [OBJCOPY, "--redefine-sym", "bignum_madd=bignum_madd_variant",
         str(variant_obj), str(renamed)],
        capture_output=True,
    )
    if rename.returncode != 0:
        return {
            "index": index,
            "ran": False,
            "stage": "objcopy",
            "output": rename.stderr.decode(errors="replace"),
        }
    exe = SEM_DIR / f"{tag}_{index:03d}"
    link = subprocess.run(
        [GCC, "-O2", "-Wall", "-Wextra", "-o", str(exe), str(HARNESS),
         str(ORIGINAL_OBJ), str(renamed)],
        capture_output=True,
    )
    if link.returncode != 0:
        return {
            "index": index,
            "ran": False,
            "stage": "link",
            "output": link.stderr.decode(errors="replace"),
        }
    run = subprocess.run([str(exe)], capture_output=True)
    out = run.stdout.decode(errors="replace")
    err = run.stderr.decode(errors="replace")
    return {
        "index": index,
        "ran": True,
        "exit_code": run.returncode,
        "output": out + err,
        "semantics_pass": "SEMANTICS_PASS" in out and "SEMANTICS_FAIL" not in out,
    }


def select_semantics(results, prefer=None):
    emitted = [r["index"] for r in results if r["emitter_rc"] == 0]
    refused = [r["index"] for r in results if r["emitter_rc"] != 0]
    selected = []

    def add(index):
        if index not in selected:
            selected.append(index)

    for index in (prefer or []):
        add(index)
    if emitted:
        add(emitted[0])
    if refused:
        add(refused[0])
    for r in results:
        if len(selected) >= 5:
            break
        add(r["index"])
    return selected[:5]


# --------------------------------------------------------------------------
# Main
# --------------------------------------------------------------------------


def main():
    check_inputs()

    for directory in (SRC_DIR, OBJ_DIR, ANS_DIR, LOG_DIR, SEM_DIR, QUERY_DIR):
        directory.mkdir(parents=True, exist_ok=True)
    MANIFEST.parent.mkdir(parents=True, exist_ok=True)

    # Remove stale outputs from an earlier run of this generator (never the
    # sealed original object, whose name we never use).
    for stale in S2N_OBJ_DIR.glob("bignum_madd_xcii464_*.o"):
        stale.unlink()
    for pattern in ("variant_*", "generated_variant_*"):
        for stale in list(SRC_DIR.glob(pattern)) + list(OBJ_DIR.glob(pattern)):
            if stale.is_file():
                stale.unlink()
    for pattern in ("variant_*.answer", "generated_variant_*.answer", "original*.answer"):
        for stale in ANS_DIR.glob(pattern):
            if stale.is_file():
                stale.unlink()
    for stale in LOG_DIR.glob("*"):
        if stale.is_file():
            stale.unlink()
    for stale in SEM_DIR.glob("*"):
        if stale.is_file():
            stale.unlink()
    for stale in QUERY_DIR.glob("*.query"):
        stale.unlink()

    original_text = ORIGINAL_SRC.read_text()
    frozen_text = QUERY.read_text()
    query_sha = sha256_file(QUERY)
    original_src_sha = sha256_file(ORIGINAL_SRC)
    original_obj_sha = sha256_file(ORIGINAL_OBJ)

    # --- verify the ret -> (span, exit) derivation on the sealed original ---
    orig_ret_full, orig_ret_stripped, orig_text_size = decode_layout(ORIGINAL_OBJ)
    frozen_span, frozen_exit = parse_frozen_layout(frozen_text)
    if orig_ret_stripped != 0x8e:
        die(f"original stripped ret is 0x{orig_ret_stripped:x}, expected 0x8e")
    if frozen_span != orig_ret_stripped + 1:
        die(f"frozen span 0x{frozen_span:x} != stripped ret + 1")
    if frozen_exit != orig_ret_stripped - 10:
        die(f"frozen exit 0x{frozen_exit:x} != stripped ret - 10")
    if orig_text_size - ENDBR64_BYTES != frozen_span:
        die("original .text size - endbr64 does not equal the frozen span")
    orig_generated_query = generate_query(frozen_text, frozen_span, frozen_exit)
    if orig_generated_query != frozen_text:
        die("generated query for the original is not byte-identical to the frozen one")
    layout = {
        "endbr64_bytes_stripped": ENDBR64_BYTES,
        "original_ret_full_offset": f"0x{orig_ret_full:x}",
        "original_ret_stripped_offset": f"0x{orig_ret_stripped:x}",
        "original_text_size": f"0x{orig_text_size:x}",
        "span_delta": "span = ret_stripped + 1",
        "exit_delta": "exit = ret_stripped - 10 (six fixed pops)",
        "frozen_span": f"0x{frozen_span:x}",
        "frozen_exit": f"0x{frozen_exit:x}",
        "verified_on_original": True,
        "original_generated_query_equals_frozen": True,
    }

    # Baseline: the unmodified emitter on the sealed original object.
    baseline_answer = ANS_DIR / "original.answer"
    base_rc, base_out, base_err = run_emitter(ORIGINAL_OBJ, QUERY, baseline_answer)
    (LOG_DIR / "original.out").write_text(base_out)
    (LOG_DIR / "original.err").write_text(base_err)
    baseline = {
        "arm": "frozen_query",
        "object": rel(ORIGINAL_OBJ),
        "object_sha256": original_obj_sha,
        "rc": base_rc,
        "answer": rel(baseline_answer) if base_rc == 0 else None,
        "answer_sha256": sha256_file(baseline_answer) if base_rc == 0 and baseline_answer.is_file() else None,
        "answer_bytes": baseline_answer.stat().st_size if base_rc == 0 and baseline_answer.is_file() else None,
        "stderr": base_err,
    }

    sequence = permutation_sequence()
    variants = []
    frozen_results = []
    generated_results = []
    assemble_failures = []
    attempts = 0

    for canonical_index, perm in sequence:
        if len(variants) >= N_WANTED:
            break
        attempts += 1
        assignment = dict(zip(ROLES, perm))
        index = len(variants)

        text, _ = rewrite_source(original_text, assignment)
        src_path = SRC_DIR / f"variant_{index:03d}.S"
        obj_path = OBJ_DIR / f"variant_{index:03d}.o"
        src_path.write_text(text)

        ok, asm_err = assemble(src_path, obj_path)
        if not ok:
            assemble_failures.append(
                {
                    "sequence_position": attempts - 1,
                    "canonical_perm_index": canonical_index,
                    "role_map": assignment,
                    "error": asm_err,
                }
            )
            continue

        # Copy under .bench/s2n-bignum with a new filename (never bignum_madd.o).
        s2n_obj = S2N_OBJ_DIR / f"bignum_madd_xcii464_{index:03d}.o"
        s2n_obj.write_bytes(obj_path.read_bytes())

        # Derive the per-variant layout from the object the emitter consumes.
        ret_full, ret_stripped, text_size = decode_layout(s2n_obj)
        span, exit_label = ret_stripped + 1, ret_stripped - 10
        if span < 1 or exit_label < 0:
            die(f"variant {index}: degenerate derived layout")
        gen_text = generate_query(frozen_text, span, exit_label)
        gen_query_path = QUERY_DIR / f"variant_{index:03d}.query"
        gen_query_path.write_text(gen_text)

        # Frozen-query arm.
        f_answer = ANS_DIR / f"variant_{index:03d}.answer"
        f_rc, f_out, f_err = run_emitter(s2n_obj, QUERY, f_answer)
        (LOG_DIR / f"variant_{index:03d}.out").write_text(f_out)
        (LOG_DIR / f"variant_{index:03d}.err").write_text(f_err)
        frozen_results.append(arm_result(index, f_rc, f_out, f_err, f_answer))

        # Generated-query arm.
        g_answer = ANS_DIR / f"generated_variant_{index:03d}.answer"
        g_rc, g_out, g_err = run_emitter(s2n_obj, gen_query_path, g_answer)
        (LOG_DIR / f"generated_variant_{index:03d}.out").write_text(g_out)
        (LOG_DIR / f"generated_variant_{index:03d}.err").write_text(g_err)
        generated_results.append(arm_result(index, g_rc, g_out, g_err, g_answer))

        variants.append(
            {
                "index": index,
                "sequence_position": attempts - 1,
                "canonical_perm_index": canonical_index,
                "role_map": {role: assignment[role] for role in ROLES},
                "source": rel(src_path),
                "source_sha256": sha256_file(src_path),
                "object": rel(s2n_obj),
                "object_sha256": sha256_file(s2n_obj),
                "object_bytes": s2n_obj.stat().st_size,
                "text_size": f"0x{text_size:x}",
                "ret_full_offset": f"0x{ret_full:x}",
                "ret_stripped_offset": f"0x{ret_stripped:x}",
                "derived_code_span": f"0x{span:x}",
                "derived_exit_label": f"0x{exit_label:x}",
                "generated_query": rel(gen_query_path),
                "generated_query_sha256": sha256_file(gen_query_path),
            }
        )
        g_class = "emitted" if g_rc == 0 else generated_results[-1]["refusal_class"]
        f_class = "emitted" if f_rc == 0 else frozen_results[-1]["refusal_class"]
        print(
            f"variant {index:03d}: ret=0x{ret_stripped:x} span=0x{span:x} "
            f"exit=0x{exit_label:x} | frozen {f_class} | generated {g_class} "
            f"| c={assignment['c']} h={assignment['h']} l={assignment['l']} "
            f"x={assignment['x']} y={assignment['y']} i={assignment['i']} "
            f"k={assignment['k']} m={assignment['m']}"
        )

    if len(variants) < N_WANTED:
        die(f"only {len(variants)} variants assembled, wanted {N_WANTED}")

    frozen_summary = summarise(frozen_results)
    generated_summary = summarise(generated_results)

    # Per-arm duplicate detection is already folded into summarise().
    frozen_by_index = {r["index"]: r for r in frozen_results}
    generated_by_index = {r["index"]: r for r in generated_results}
    newly_emitted = [
        index for index in range(len(variants))
        if frozen_by_index[index]["emitter_rc"] != 0
        and generated_by_index[index]["emitter_rc"] == 0
    ]
    newly_refused = [
        index for index in range(len(variants))
        if frozen_by_index[index]["emitter_rc"] == 0
        and generated_by_index[index]["emitter_rc"] != 0
    ]

    # Semantics: 5 per arm; the generated arm must include a newly-emitted one.
    semantics = {"frozen_query": [], "generated_query": []}
    frozen_selected = select_semantics(frozen_results)
    generated_selected = select_semantics(generated_results, prefer=newly_emitted[:1])
    for arm_name, selected, tag in (
        ("frozen_query", frozen_selected, "frozen"),
        ("generated_query", generated_selected, "generated"),
    ):
        if not HARNESS.is_file():
            break
        for index in selected:
            variant_obj = REPO / variants[index]["object"]
            result = run_semantics(index, variant_obj, tag)
            semantics[arm_name].append(result)
            print(
                f"semantics [{arm_name}] variant {index:03d}: "
                f"{'PASS' if result.get('semantics_pass') else 'FAIL/not-run'} "
                f"{result.get('output', '').strip().splitlines()[-1:]}"
            )

    manifest = {
        "experiment": "XCII.464",
        "task": "T11.77.20 register-permutation generalisation (emission only, two query arms)",
        "generator": rel(HERE),
        "seed": SEED,
        "permutation_sequence": (
            "python random.Random(SEED).shuffle over itertools.permutations("
            "['rbx','rbp','r10','r11','r12','r13','r14','r15'])"
        ),
        "n_wanted": N_WANTED,
        "role_order": ROLES,
        "registers": REGISTERS,
        "original_role_map": ORIGINAL_ROLE_MAP,
        "fixed_abi": {"p": "rdi", "z": "rsi", "n": "r8", "a": "rax", "d": "rdx"},
        "provenance": {
            "original_source": rel(ORIGINAL_SRC),
            "original_source_sha256": original_src_sha,
            "original_object": rel(ORIGINAL_OBJ),
            "original_object_sha256": original_obj_sha,
            "frozen_query": rel(QUERY),
            "frozen_query_sha256": query_sha,
            "pass_close": rel(PASS_CLOSE),
            "pass_close_sha256": sha256_file(PASS_CLOSE) if PASS_CLOSE.is_file() else None,
            "harness": rel(HARNESS),
        },
        "layout_derivation": layout,
        "baseline_original": baseline,
        "attempts_total": attempts,
        "assemble_failures": assemble_failures,
        "assembled": len(variants),
        "variants": variants,
        "arms": {
            "frozen_query": {
                "query": rel(QUERY),
                "query_sha256": query_sha,
                "note": "frozen statement used unchanged; layout-coupled",
                **frozen_summary,
                "results": frozen_results,
                "semantics_selected": frozen_selected,
                "semantics": semantics["frozen_query"],
            },
            "generated_query": {
                "query": "per-variant, derived from the frozen query by changing only (word pc,span) and pc+exit",
                "note": (
                    "specification-layout adaptation for a generality test; "
                    "NOT an official benchmark pass@1 result"
                ),
                **generated_summary,
                "newly_emitted_vs_frozen": newly_emitted,
                "newly_refused_vs_frozen": newly_refused,
                "results": generated_results,
                "semantics_selected": generated_selected,
                "semantics": semantics["generated_query"],
            },
        },
        "kernel_verdict": "NOT RUN — no HOL; emission-level test only",
    }
    MANIFEST.write_text(json.dumps(manifest, indent=2) + "\n")

    print()
    print(
        f"frozen_query:    assembled={frozen_summary['assembled']} "
        f"emitted={frozen_summary['emitted']} refused={frozen_summary['refused']} "
        f"classes={frozen_summary['refusal_class_counts']}"
    )
    print(
        f"generated_query: assembled={generated_summary['assembled']} "
        f"emitted={generated_summary['emitted']} refused={generated_summary['refused']} "
        f"classes={generated_summary['refusal_class_counts']}"
    )
    print(f"newly_emitted_vs_frozen={newly_emitted}")
    print(f"assemble_failures={len(assemble_failures)}")
    print(f"manifest={rel(MANIFEST)}")


if __name__ == "__main__":
    main()
