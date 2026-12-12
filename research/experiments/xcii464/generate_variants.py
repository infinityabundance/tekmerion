#!/usr/bin/env python3
"""XCII.464 / T11.77.20 mutation-operator suite (emission only).

Three independent mutation operators over x86 ``bignum_madd``:

* ``register_permutation`` — the seeded register-role sweep from T11.77.20.
* ``schedule_reordering`` — reorder only instructions proved independent by a
  conservative register/flag/memory checker (adjacent swaps and small window
  moves), keeping every instruction, label and branch target.
* ``instruction_substitution`` — ``xor r,r`` -> ``mov r,0`` and
  ``lea r,[base+index*scale]`` -> an equivalent ``mov``/``add`` sequence, only
  when the written flags are proved dead by a conservative forward scan.

Every operator is run under two query arms:

* ``frozen_query`` — the frozen statement unchanged (layout-coupled);
* ``generated_query`` — a per-variant query that changes only the two layout
  numerals ``(word pc,span)`` and ``pc+exit``, derived from the object's
  decoded ``ret`` (minus the 4-byte ``endbr64`` strip).

The generated-query arm is a specification-layout adaptation for a generality
test, NOT an official benchmark pass@1 result.  No HOL is run and no kernel
verdict is claimed.  Emitter runs are ~140 MB; no ``cargo`` is run.
"""

import argparse
import hashlib
import itertools
import json
import os
import random
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import asm_mutations as am  # noqa: E402

# --------------------------------------------------------------------------
# Fixed provenance / seeds
# --------------------------------------------------------------------------

SEED = 464
SEED_REORDER = 4641
SEED_SUBST = 4661
N_WANTED = 50
ENDBR64_BYTES = 4
REORDER_WINDOW = 3

# Defaults for the parameterised run.  The no-argument invocation must keep
# reproducing ``research/experiments/xcii464/manifest.json`` byte-for-byte, so
# every default below is exactly the historical constant.
DEFAULT_TAG = "xcii464"
DEFAULT_EXPERIMENT = "XCII.464"

ROLES = ["c", "h", "l", "x", "y", "i", "k", "m"]
REGISTERS = ["rbx", "rbp", "r10", "r11", "r12", "r13", "r14", "r15"]
ORIGINAL_ROLE_MAP = {
    "c": "r15", "h": "r14", "l": "r13", "x": "r12",
    "y": "r11", "i": "rbx", "k": "r10", "m": "rbp",
}

HERE = Path(__file__).resolve()
REPO = HERE.parents[3]

ORIGINAL_SRC = REPO / ".bench/s2n-bignum/x86/generic/bignum_madd.S"
ORIGINAL_OBJ = REPO / ".bench/s2n-bignum/x86/generic/bignum_madd.o"
INCLUDE = REPO / ".bench/s2n-bignum/include"
QUERY = REPO / ".bench/xcii339/x86madd/query.txt"
EMIT = REPO / "target/debug/emit_x86"
HARNESS = REPO / "research/experiments/xcii460/madd_harness.c"
PASS_CLOSE = REPO / "src/tools/arith_derive/pass_close.rs"

DEFAULT_OUT_ROOT = REPO / ".bench/xcii464"
DEFAULT_MANIFEST = REPO / "research/experiments/xcii464/manifest.json"
DEFAULT_S2N_OBJ_DIR = REPO / ".bench/s2n-bignum/x86/generic"

BENCH = DEFAULT_OUT_ROOT
SRC_DIR = BENCH / "src"
OBJ_DIR = BENCH / "obj"
ANS_DIR = BENCH / "answer"
LOG_DIR = BENCH / "logs"
SEM_DIR = BENCH / "sem"
QUERY_DIR = BENCH / "query"
S2N_OBJ_DIR = DEFAULT_S2N_OBJ_DIR
TAG = DEFAULT_TAG
MANIFEST = DEFAULT_MANIFEST
EXPERIMENT = DEFAULT_EXPERIMENT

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


DIGEST_RE = re.compile(r"[0-9a-f]{64}")


def load_object_digests(paths):
    """Collect every 64-hex object digest recorded in the given manifests.

    Used by the held-out path to make object-digest dedupe mandatory: a
    generated variant whose object was already recorded (in any prior
    manifest) is a repeat and must be skipped, not silently re-emitted.
    """
    digests = set()
    for path in paths:
        path = Path(path)
        if not path.is_file():
            continue
        data = json.loads(path.read_text())
        for variant in data.get("variants", []):
            value = variant.get("object_sha256")
            if isinstance(value, str) and DIGEST_RE.fullmatch(value):
                digests.add(value)
    return digests


def rel(path):
    try:
        return str(Path(path).resolve().relative_to(REPO))
    except ValueError:
        return str(path)


def _abspath(path):
    """Resolve a CLI path: absolute stays; relative is taken against the repo."""
    path = Path(path)
    return path.resolve() if path.is_absolute() else (REPO / path).resolve()


def configure_paths(out_root=None, manifest_path=None, tag=None):
    """Redirect the generator's output tree and manifest.

    The defaults are the historical constants, so ``configure_paths()`` with no
    arguments leaves every path exactly where it was before parameterisation.
    """
    global BENCH, SRC_DIR, OBJ_DIR, ANS_DIR, LOG_DIR, SEM_DIR, QUERY_DIR
    global S2N_OBJ_DIR, TAG, MANIFEST

    if out_root is None:
        BENCH = DEFAULT_OUT_ROOT
    else:
        BENCH = _abspath(out_root)

    SRC_DIR = BENCH / "src"
    OBJ_DIR = BENCH / "obj"
    ANS_DIR = BENCH / "answer"
    LOG_DIR = BENCH / "logs"
    SEM_DIR = BENCH / "sem"
    QUERY_DIR = BENCH / "query"

    if BENCH == DEFAULT_OUT_ROOT:
        S2N_OBJ_DIR = DEFAULT_S2N_OBJ_DIR
        TAG = DEFAULT_TAG
        if manifest_path is None:
            MANIFEST = DEFAULT_MANIFEST
    else:
        # The emitter only reads objects under .bench/s2n-bignum, so the
        # namespaced variant objects stay there (tag = experiment root name).
        S2N_OBJ_DIR = DEFAULT_S2N_OBJ_DIR
        TAG = tag or BENCH.name
        if manifest_path is None:
            MANIFEST = BENCH / "generator-manifest.json"

    if manifest_path is not None:
        MANIFEST = _abspath(manifest_path)


def check_inputs():
    need_file(ORIGINAL_SRC)
    need_file(ORIGINAL_OBJ)
    need_file(INCLUDE / "_internal_s2n_bignum_x86.h")
    need_file(QUERY)
    need_tool(EMIT)
    if not HARNESS.is_file():
        print(f"generate_variants: harness {HARNESS} absent; semantics will be skipped",
              file=sys.stderr)
    for tool in (GCC, AS, OBJCOPY, OBJDUMP):
        need_tool(tool)


# --------------------------------------------------------------------------
# Register-permutation sources
# --------------------------------------------------------------------------


def permutation_sequence(seed=SEED):
    canonical = list(itertools.permutations(REGISTERS))
    order = list(canonical)
    random.Random(seed).shuffle(order)
    index_of = {perm: i for i, perm in enumerate(canonical)}
    return [(index_of[perm], perm) for perm in order]


def rewrite_source(text, assignment):
    lines = text.splitlines(keepends=True)
    new_lines = list(lines)
    changed = []
    for i, line in enumerate(lines):
        match = ROLE_DEFINE.fullmatch(line.rstrip("\n"))
        if match:
            role = match.group(1)
            new_lines[i] = f"#define {role} {assignment[role]}\n"
            changed.append(i)
    if len(changed) != 8:
        raise RuntimeError(f"expected 8 role #define lines, found {len(changed)}")
    for i, line in enumerate(lines):
        if i not in changed and new_lines[i] != line:
            raise RuntimeError(f"unexpected change on line {i + 1}")
    return "".join(new_lines)


def register_permutation_specs(original_text, seed=SEED):
    for canonical_index, perm in permutation_sequence(seed):
        assignment = dict(zip(ROLES, perm))
        yield {
            "source": rewrite_source(original_text, assignment),
            "meta": {
                "operator": "register_permutation",
                "canonical_perm_index": canonical_index,
                "role_map": {role: assignment[role] for role in ROLES},
            },
        }


def schedule_reordering_specs(plain_text, seed=SEED_REORDER):
    items = am.parse(plain_text)
    for spec in am.generate_reorders(items, seed, N_WANTED * 2, REORDER_WINDOW):
        spec["meta"]["operator"] = "schedule_reordering"
        yield spec


def instruction_substitution_specs(plain_text, seed=SEED_SUBST):
    items = am.parse(plain_text)
    for spec in am.generate_substitutions(items, seed, N_WANTED * 2):
        spec["meta"]["operator"] = "instruction_substitution"
        yield spec


# --------------------------------------------------------------------------
# Layout derivation, assembly, emission
# --------------------------------------------------------------------------


def decode_layout(obj_path):
    out = subprocess.run([OBJDUMP, "-d", "--no-show-raw-insn", str(obj_path)],
                         capture_output=True, text=True)
    if out.returncode != 0:
        raise RuntimeError(f"objdump failed for {obj_path}: {out.stderr}")
    text = out.stdout
    if "\tendbr64" not in text and " endbr64" not in text:
        raise RuntimeError(f"{obj_path}: no endbr64 in disassembly")
    rets = [int(m.group(1), 16) for m in RET_LINE.finditer(text)]
    if len(rets) != 1:
        raise RuntimeError(f"{obj_path}: expected exactly one ret, found {rets}")
    ret_full = rets[0]
    return ret_full, ret_full - ENDBR64_BYTES, ret_full + 1


def parse_frozen_layout(query_text):
    span = re.search(r"\(word pc,(0x[0-9a-f]+)\)", query_text)
    exit_label = re.search(r"read RIP s = word \(pc \+ (0x[0-9a-f]+)\)", query_text)
    if not span or not exit_label:
        raise RuntimeError("frozen query layout numerals not found")
    return int(span.group(1), 16), int(exit_label.group(1), 16)


def generate_query(frozen_text, span, exit_label):
    old_span, old_exit = parse_frozen_layout(frozen_text)
    span_token = f"(word pc,0x{old_span:x})"
    exit_token = f"pc + 0x{old_exit:x}"
    if frozen_text.count(span_token) != 1 or frozen_text.count(exit_token) != 1:
        raise RuntimeError("frozen layout tokens are not unique")
    query = frozen_text.replace(span_token, f"(word pc,0x{span:x})")
    query = query.replace(exit_token, f"pc + 0x{exit_label:x}")
    changed = sum(1 for a, b in zip(frozen_text.splitlines(), query.splitlines()) if a != b)
    same = span == old_span and exit_label == old_exit
    if changed != (0 if same else 2):
        raise RuntimeError(f"generated query changed {changed} lines")
    return query


def assemble(src_path, obj_path):
    pre = subprocess.run([GCC, "-E", f"-I{INCLUDE}", str(src_path)], capture_output=True)
    if pre.returncode != 0:
        return False, pre.stderr.decode(errors="replace")
    asm = subprocess.run([AS, "-o", str(obj_path), "-"], input=pre.stdout, capture_output=True)
    if asm.returncode != 0:
        return False, asm.stderr.decode(errors="replace")
    return True, ""


def run_emitter(obj_path, query_path, out_path):
    proc = subprocess.run(
        [str(EMIT), "--object", str(obj_path), "--query", str(query_path),
         "--theorem", "BIGNUM_MADD_CORRECT", "--op", "madd", "--mode", "answer",
         "--out", str(out_path)],
        cwd=str(REPO), capture_output=True,
    )
    return (proc.returncode, proc.stdout.decode(errors="replace"),
            proc.stderr.decode(errors="replace"))


def classify_refusal(stderr):
    text = stderr.strip()
    if not text:
        return "none"
    if "is not an instruction boundary" in text or "short-exit-mismatch" in text:
        return "exit-offset-mismatch"
    if "outer contract refuses" in text:
        return "outer-composition-refused"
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
    wrote = next((line for line in out.splitlines() if line.startswith("wrote ")), None)
    answer_sha = answer_bytes = None
    contains_close = contains_literal = False
    if rc == 0 and answer_path.is_file():
        data = answer_path.read_bytes()
        answer_sha = sha256_bytes(data)
        answer_bytes = len(data)
        contains_close = b"MADD_PASS_CARRIES" in data
        contains_literal = b"PASS_CLOSE_TACTIC" in data
    elif answer_path.exists():
        answer_path.unlink()
    return {
        "index": index,
        "emitter_rc": rc,
        "route_lines": route_lines,
        "wrote": wrote,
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
            for r in results:
                if r["index"] in indices:
                    r["duplicate_of"] = [i for i in indices if i != r["index"]]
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
        "duplicate_answer_groups": {d: idx for d, idx in by_hash.items() if len(idx) > 1},
    }


# --------------------------------------------------------------------------
# Semantics
# --------------------------------------------------------------------------


def run_semantics(index, variant_obj, tag):
    renamed = SEM_DIR / f"{tag}_{index:03d}_renamed.o"
    rename = subprocess.run(
        [OBJCOPY, "--redefine-sym", "bignum_madd=bignum_madd_variant",
         str(variant_obj), str(renamed)], capture_output=True)
    if rename.returncode != 0:
        return {"index": index, "ran": False, "stage": "objcopy",
                "output": rename.stderr.decode(errors="replace")}
    exe = SEM_DIR / f"{tag}_{index:03d}"
    link = subprocess.run(
        [GCC, "-O2", "-Wall", "-Wextra", "-o", str(exe), str(HARNESS),
         str(ORIGINAL_OBJ), str(renamed)], capture_output=True)
    if link.returncode != 0:
        return {"index": index, "ran": False, "stage": "link",
                "output": link.stderr.decode(errors="replace")}
    run = subprocess.run([str(exe)], capture_output=True)
    out = run.stdout.decode(errors="replace")
    err = run.stderr.decode(errors="replace")
    return {"index": index, "ran": True, "exit_code": run.returncode,
            "output": out + err,
            "semantics_pass": "SEMANTICS_PASS" in out and "SEMANTICS_FAIL" not in out}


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
# Labels / targets integrity
# --------------------------------------------------------------------------


def labels_and_targets(items):
    labels, targets = set(), set()
    for item in items:
        text = item["text"].strip()
        if item["kind"] == "fixed" and text.endswith(":") and not text.startswith("."):
            labels.add(text[:-1])
        if item["kind"] == "instr" and item.get("control") and item.get("operands"):
            target = item["operands"][-1].strip()
            if target and not target.startswith("[") and target not in {"rsp"}:
                targets.add(target)
    return labels, targets


# --------------------------------------------------------------------------
# Generic operator runner
# --------------------------------------------------------------------------


def run_operator(name, description, spec_iter, base_items, base_text_size, base_ret,
                 dedupe_digests=None):
    variants, frozen_results, generated_results = [], [], []
    assemble_failures = []
    duplicates = []
    seen_objects = set()
    known_objects = set(dedupe_digests) if dedupe_digests is not None else set()
    attempts = 0

    for spec in spec_iter:
        if len(variants) >= N_WANTED:
            break
        attempts += 1
        index = len(variants)
        src_path = SRC_DIR / f"{name}_{index:03d}.S"
        obj_path = OBJ_DIR / f"{name}_{index:03d}.o"
        src_path.write_text(spec["source"])

        ok, err = assemble(src_path, obj_path)
        if not ok:
            assemble_failures.append({"attempt": attempts - 1, "meta": spec["meta"],
                                      "error": err.strip()})
            continue
        obj_sha = sha256_file(obj_path)
        repeated = obj_sha in seen_objects or (
            dedupe_digests is not None and obj_sha in known_objects)
        if repeated:
            if dedupe_digests is not None:
                # Mandatory dedupe: a repeat is counted and skipped, never
                # emitted.  No silent repeats.
                duplicates.append({
                    "attempt": attempts - 1,
                    "meta": spec["meta"],
                    "object_sha256": obj_sha,
                    "kind": "known" if obj_sha in known_objects else "within-run",
                })
            else:
                assemble_failures.append({"attempt": attempts - 1, "meta": spec["meta"],
                                          "error": "duplicate-object"})
            continue
        seen_objects.add(obj_sha)

        if base_items is not None:
            variant_items = am.parse(spec["source"])
            base_labels, base_targets = labels_and_targets(base_items)
            var_labels, var_targets = labels_and_targets(variant_items)
            if var_labels != base_labels or var_targets != base_targets:
                assemble_failures.append({"attempt": attempts - 1, "meta": spec["meta"],
                                          "error": "labels-or-targets-changed"})
                continue

        s2n_obj = S2N_OBJ_DIR / f"bignum_madd_{TAG}_{name}_{index:03d}.o"
        s2n_obj.write_bytes(obj_path.read_bytes())

        ret_full, ret_stripped, text_size = decode_layout(s2n_obj)
        span, exit_label = ret_stripped + 1, ret_stripped - 10
        gen_text = generate_query(QUERY.read_text(), span, exit_label)
        gen_query_path = QUERY_DIR / f"{name}_{index:03d}.query"
        gen_query_path.write_text(gen_text)

        f_answer = ANS_DIR / f"{name}_{index:03d}.answer"
        f_rc, f_out, f_err = run_emitter(s2n_obj, QUERY, f_answer)
        (LOG_DIR / f"{name}_{index:03d}.out").write_text(f_out)
        (LOG_DIR / f"{name}_{index:03d}.err").write_text(f_err)
        frozen_results.append(arm_result(index, f_rc, f_out, f_err, f_answer))

        g_answer = ANS_DIR / f"{name}_{index:03d}.generated.answer"
        g_rc, g_out, g_err = run_emitter(s2n_obj, gen_query_path, g_answer)
        (LOG_DIR / f"{name}_{index:03d}.generated.out").write_text(g_out)
        (LOG_DIR / f"{name}_{index:03d}.generated.err").write_text(g_err)
        generated_results.append(arm_result(index, g_rc, g_out, g_err, g_answer))

        entry = {
            "index": index,
            "attempt": attempts - 1,
            "source": rel(src_path),
            "source_sha256": sha256_file(src_path),
            "object": rel(s2n_obj),
            "object_sha256": obj_sha,
            "object_bytes": s2n_obj.stat().st_size,
            "text_size": f"0x{text_size:x}",
            "ret_full_offset": f"0x{ret_full:x}",
            "ret_stripped_offset": f"0x{ret_stripped:x}",
            "derived_code_span": f"0x{span:x}",
            "derived_exit_label": f"0x{exit_label:x}",
            "layout_changed": not (text_size == base_text_size and ret_stripped == base_ret),
            "generated_query": rel(gen_query_path),
            "generated_query_sha256": sha256_file(gen_query_path),
            "generated_query_equals_frozen": gen_text == QUERY.read_text(),
            "metadata": spec["meta"],
        }
        if "role_map" in spec["meta"]:
            entry["role_map"] = spec["meta"]["role_map"]
        variants.append(entry)

        f_class = "emitted" if f_rc == 0 else frozen_results[-1]["refusal_class"]
        g_class = "emitted" if g_rc == 0 else generated_results[-1]["refusal_class"]
        print(f"[{name}] variant {index:03d}: ret=0x{ret_stripped:x} "
              f"text=0x{text_size:x} | frozen {f_class} | generated {g_class}")

    frozen_summary = summarise(frozen_results)
    generated_summary = summarise(generated_results)

    semantics = {"frozen_query": [], "generated_query": []}
    frozen_selected = select_semantics(frozen_results)
    generated_selected = select_semantics(generated_results)
    for arm_name, selected, tag in (
        ("frozen_query", frozen_selected, f"{name}_frozen"),
        ("generated_query", generated_selected, f"{name}_generated"),
    ):
        if not HARNESS.is_file():
            break
        for index in selected:
            obj = REPO / variants[index]["object"]
            result = run_semantics(index, obj, tag)
            semantics[arm_name].append(result)
            print(f"[{name}] semantics [{arm_name}] variant {index:03d}: "
                  f"{'PASS' if result.get('semantics_pass') else 'FAIL/not-run'}")

    if dedupe_digests is not None:
        leaked = [v["index"] for v in variants
                  if v["object_sha256"] in known_objects]
        if leaked:
            raise RuntimeError(
                f"{name}: dedupe leaked known objects at indices {leaked}")

    result = {
        "description": description,
        "requested": N_WANTED,
        "assembled": len(variants),
        "assemble_failures": assemble_failures,
        "variants": variants,
        "arms": {
            "frozen_query": {
                "query": rel(QUERY),
                "query_sha256": sha256_file(QUERY),
                **frozen_summary,
                "results": frozen_results,
                "semantics_selected": frozen_selected,
                "semantics": semantics["frozen_query"],
            },
            "generated_query": {
                "query": "per-variant, derived by changing only the two layout numerals",
                "note": ("specification-layout adaptation for a generality test; "
                         "NOT an official benchmark pass@1 result"),
                **generated_summary,
                "results": generated_results,
                "semantics_selected": generated_selected,
                "semantics": semantics["generated_query"],
            },
        },
    }
    if dedupe_digests is not None:
        result["dedupe"] = {
            "enabled": True,
            "known_digest_count": len(known_objects),
            "new": len(variants),
            "repeated": len(duplicates),
            "repeated_objects": duplicates,
        }
    return result


# --------------------------------------------------------------------------
# Main
# --------------------------------------------------------------------------


def _env_int(name, default):
    value = os.environ.get(name)
    return default if value is None else int(value)


def parse_args(argv=None):
    parser = argparse.ArgumentParser(
        description=("Generate x86 bignum_madd mutation variants.  With no "
                     "arguments the output and seeds reproduce XCII.464."))
    parser.add_argument("--seed-register", type=int,
                        default=_env_int("TEKMERION_SEED_REGISTER", SEED))
    parser.add_argument("--seed-reorder", type=int,
                        default=_env_int("TEKMERION_SEED_REORDER", SEED_REORDER))
    parser.add_argument("--seed-substitution", type=int,
                        default=_env_int("TEKMERION_SEED_SUBSTITUTION", SEED_SUBST))
    parser.add_argument("--out-root", default=os.environ.get("TEKMERION_OUT_ROOT"))
    parser.add_argument("--manifest", default=os.environ.get("TEKMERION_MANIFEST"))
    parser.add_argument("--tag", default=os.environ.get("TEKMERION_TAG"))
    parser.add_argument("--experiment", default=os.environ.get(
        "TEKMERION_EXPERIMENT", DEFAULT_EXPERIMENT))
    return parser.parse_args(argv)


def main(argv=None):
    args = parse_args(argv)
    configure_paths(args.out_root, args.manifest, args.tag)
    global EXPERIMENT
    EXPERIMENT = args.experiment
    seed_register = args.seed_register
    seed_reorder = args.seed_reorder
    seed_substitution = args.seed_substitution

    check_inputs()
    for directory in (SRC_DIR, OBJ_DIR, ANS_DIR, LOG_DIR, SEM_DIR, QUERY_DIR, S2N_OBJ_DIR):
        directory.mkdir(parents=True, exist_ok=True)
    MANIFEST.parent.mkdir(parents=True, exist_ok=True)

    for stale in S2N_OBJ_DIR.glob(f"bignum_madd_{TAG}_*.o"):
        stale.unlink()
    for directory, pattern in (
        (SRC_DIR, "*.S"), (OBJ_DIR, "*.o"), (ANS_DIR, "*.answer"),
        (LOG_DIR, "*"), (SEM_DIR, "*"), (QUERY_DIR, "*.query"),
    ):
        for stale in directory.glob(pattern):
            if stale.is_file():
                stale.unlink()
    for stale in (BENCH / "pre").glob("*"):
        if stale.is_file():
            stale.unlink()

    original_text = ORIGINAL_SRC.read_text()
    frozen_text = QUERY.read_text()
    original_obj_sha = sha256_file(ORIGINAL_OBJ)

    # Baseline + layout verification on the sealed object.
    base_ret_full, base_ret, base_text_size = decode_layout(ORIGINAL_OBJ)
    frozen_span, frozen_exit = parse_frozen_layout(frozen_text)
    if base_ret != 0x8e or frozen_span != base_ret + 1 or frozen_exit != base_ret - 10:
        die("original layout deltas do not match the frozen query")
    if base_text_size - ENDBR64_BYTES != frozen_span:
        die("original .text size minus endbr64 does not equal the frozen span")
    if generate_query(frozen_text, frozen_span, frozen_exit) != frozen_text:
        die("generated original query is not byte-identical to the frozen query")

    baseline_answer = ANS_DIR / "original.answer"
    base_rc, base_out, base_err = run_emitter(ORIGINAL_OBJ, QUERY, baseline_answer)
    (LOG_DIR / "original.out").write_text(base_out)
    (LOG_DIR / "original.err").write_text(base_err)

    # Preprocess the original into clean plain Intel assembly for the new
    # operators.  It assembles byte-identically to the sealed object.
    pre = subprocess.run([GCC, "-E", f"-I{INCLUDE}", str(ORIGINAL_SRC)],
                         capture_output=True)
    if pre.returncode != 0:
        die(f"preprocessing failed: {pre.stderr.decode(errors='replace')}")
    plain_text = am.clean_preprocessed(pre.stdout.decode(errors="replace"))
    (BENCH / "pre").mkdir(parents=True, exist_ok=True)
    (BENCH / "pre" / "original.clean.S").write_text(plain_text)
    base_items = am.parse(plain_text)

    operators = {}
    operators["register_permutation"] = run_operator(
        "register_permutation",
        "seeded register-role permutation of the implementation (T11.77.20)",
        register_permutation_specs(original_text, seed_register),
        None, base_text_size, base_ret,
    )
    operators["schedule_reordering"] = run_operator(
        "schedule_reordering",
        "conservative independence-checked instruction reordering",
        schedule_reordering_specs(plain_text, seed_reorder),
        base_items, base_text_size, base_ret,
    )
    operators["instruction_substitution"] = run_operator(
        "instruction_substitution",
        "xor->mov / lea->mov+add with dead-flag guard",
        instruction_substitution_specs(plain_text, seed_substitution),
        base_items, base_text_size, base_ret,
    )

    manifest = {
        "experiment": EXPERIMENT,
        "task": ("T11.77.20 mutation operators: register permutation, schedule "
                 "reordering, instruction substitution (emission only)"),
        "generator": rel(HERE),
        "operators_order": ["register_permutation", "schedule_reordering",
                            "instruction_substitution"],
        "seeds": {
            "register_permutation": seed_register,
            "schedule_reordering": seed_reorder,
            "instruction_substitution": seed_substitution,
            "reorder_window": REORDER_WINDOW,
        },
        "role_order": ROLES,
        "registers": REGISTERS,
        "original_role_map": ORIGINAL_ROLE_MAP,
        "fixed_abi": {"p": "rdi", "z": "rsi", "n": "r8", "a": "rax", "d": "rdx"},
        "provenance": {
            "original_source": rel(ORIGINAL_SRC),
            "original_source_sha256": sha256_file(ORIGINAL_SRC),
            "original_object": rel(ORIGINAL_OBJ),
            "original_object_sha256": original_obj_sha,
            "frozen_query": rel(QUERY),
            "frozen_query_sha256": sha256_file(QUERY),
            "pass_close": rel(PASS_CLOSE),
            "pass_close_sha256": sha256_file(PASS_CLOSE) if PASS_CLOSE.is_file() else None,
            "harness": rel(HARNESS),
            "preprocessed_plain": rel(BENCH / "pre" / "original.clean.S"),
            "preprocessed_sha256": sha256_file(BENCH / "pre" / "original.clean.S"),
        },
        "layout_derivation": {
            "endbr64_bytes_stripped": ENDBR64_BYTES,
            "original_ret_full_offset": f"0x{base_ret_full:x}",
            "original_ret_stripped_offset": f"0x{base_ret:x}",
            "original_text_size": f"0x{base_text_size:x}",
            "span_delta": "span = ret_stripped + 1",
            "exit_delta": "exit = ret_stripped - 10 (six fixed pops)",
            "frozen_span": f"0x{frozen_span:x}",
            "frozen_exit": f"0x{frozen_exit:x}",
            "verified_on_original": True,
            "original_generated_query_equals_frozen": True,
        },
        "baseline_original": {
            "object": rel(ORIGINAL_OBJ),
            "object_sha256": original_obj_sha,
            "rc": base_rc,
            "answer_sha256": sha256_file(baseline_answer) if base_rc == 0 else None,
            "answer_bytes": baseline_answer.stat().st_size if base_rc == 0 else None,
        },
        "operators": operators,
        "kernel_verdict": "NOT RUN — no HOL; emission-level test only",
    }
    MANIFEST.write_text(json.dumps(manifest, indent=2) + "\n")

    print()
    for name in manifest["operators_order"]:
        block = operators[name]
        for arm in ("frozen_query", "generated_query"):
            a = block["arms"][arm]
            print(f"{name:26s} {arm:16s} assembled={a['assembled']} "
                  f"emitted={a['emitted']} refused={a['refused']} "
                  f"classes={a['refusal_class_counts']}")
    print(f"manifest={rel(MANIFEST)}")


if __name__ == "__main__":
    main()
