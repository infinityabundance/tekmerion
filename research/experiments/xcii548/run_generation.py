#!/usr/bin/env python3
"""XCII.548 / T11.93.1 — combined held-out population (emission only).

One experiment identity for the whole run.  Three operators, three fresh seeds:

    register_permutation      5334
    schedule_reordering       5335
    instruction_substitution  5336

A generated object whose digest already appears in **any** prior manifest under

    research/experiments/xcii464/**/*.json
    research/experiments/xcii533/**/*.json
    research/experiments/xcii534/**/*.json

or which repeats an object earlier in this run is skipped and counted.  The
generator keeps going until it has ``N_WANTED`` new objects **or its candidate
stream is exhausted**.  The instruction-substitution operator has a finite safe
candidate space (127 mask combinations over 7 sites); when 79 of them are already
recorded, only 48 new objects remain.  That shortfall is reported, never padded
by repeating a digest.

The generator emits only; it runs no HOL.  Every emitted object is left under
``.bench/s2n-bignum/x86/generic/bignum_madd_xcii548_*.o`` so the sealed kernel
sweep can read it (the emitter only reads objects under ``.bench/s2n-bignum``).
"""

import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve()
REPO = HERE.parents[3]
sys.path.insert(0, str(REPO / "research/experiments/xcii464"))

import generate_variants as gv  # noqa: E402
import asm_mutations as am  # noqa: E402

SEED_REGISTER = 5334
SEED_SCHEDULE = 5335
SEED_SUBSTITUTION = 5336
EXPERIMENT = "XCII.548"

OUT_ROOT = REPO / ".bench/xcii548"
MANIFEST = REPO / "research/experiments/xcii548/generator-manifest.json"

PRIOR_DIRS = (
    "research/experiments/xcii464",
    "research/experiments/xcii533",
    "research/experiments/xcii534",
)

# Candidate stream limits.  Substitution ignores n_target and returns its whole
# safe set; schedule composes moves until n_target or its attempt cap.
SCHEDULE_CANDIDATES = 5000
SUBSTITUTION_CANDIDATES = 10 ** 9

DIGEST_RE = re.compile(r"[0-9a-f]{64}")


def sha256_file(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def sha256_bytes(data):
    return hashlib.sha256(data).hexdigest()


def _walk_object_digests(node, out):
    """Collect every ``object_sha256`` value anywhere in a parsed manifest."""
    if isinstance(node, dict):
        for key, value in node.items():
            if key == "object_sha256" and isinstance(value, str) and DIGEST_RE.fullmatch(value):
                out.add(value)
            _walk_object_digests(value, out)
    elif isinstance(node, list):
        for value in node:
            _walk_object_digests(value, out)


def prior_manifest_files():
    files = []
    for d in PRIOR_DIRS:
        base = REPO / d
        if not base.is_dir():
            continue
        for path in sorted(base.glob("**/*.json")):
            if path.is_file():
                files.append(path)
    return files


def dedupe_sources():
    """Every prior json manifest that records at least one object digest."""
    sources = []
    combined = set()
    for path in prior_manifest_files():
        try:
            data = json.loads(path.read_text())
        except Exception:
            continue
        local = set()
        _walk_object_digests(data, local)
        if local:
            sources.append({
                "path": gv.rel(path),
                "sha256": sha256_file(path),
                "digest_count": len(local),
            })
            combined |= local
    return sources, combined


def schedule_specs(text, seed):
    items = am.parse(text)
    for spec in am.generate_reorders(items, seed, SCHEDULE_CANDIDATES, gv.REORDER_WINDOW):
        spec["meta"]["operator"] = "schedule_reordering"
        yield spec


def substitution_specs(text, seed):
    items = am.parse(text)
    for spec in am.generate_substitutions(items, seed, SUBSTITUTION_CANDIDATES):
        spec["meta"]["operator"] = "instruction_substitution"
        yield spec


def main():
    gv.configure_paths(out_root=OUT_ROOT, manifest_path=MANIFEST)
    gv.EXPERIMENT = EXPERIMENT
    gv.check_inputs()
    for directory in (gv.SRC_DIR, gv.OBJ_DIR, gv.ANS_DIR, gv.LOG_DIR, gv.SEM_DIR,
                      gv.QUERY_DIR, gv.S2N_OBJ_DIR):
        directory.mkdir(parents=True, exist_ok=True)
    MANIFEST.parent.mkdir(parents=True, exist_ok=True)

    # Clean only this experiment's artefacts.
    for stale in gv.S2N_OBJ_DIR.glob(f"bignum_madd_{gv.TAG}_*.o"):
        stale.unlink()
    for directory, pattern in (
        (gv.SRC_DIR, "*.S"), (gv.OBJ_DIR, "*.o"), (gv.ANS_DIR, "*.answer"),
        (gv.LOG_DIR, "*"), (gv.SEM_DIR, "*"), (gv.QUERY_DIR, "*.query"),
    ):
        for stale in directory.glob(pattern):
            if stale.is_file():
                stale.unlink()
    for stale in (gv.BENCH / "pre").glob("*"):
        if stale.is_file():
            stale.unlink()

    sources, known = dedupe_sources()
    prior_known_count = len(known)
    print(f"dedupe: {prior_known_count} recorded object digests from "
          f"{len(sources)} manifests", flush=True)

    pre = subprocess.run([gv.GCC, "-E", f"-I{gv.INCLUDE}", str(gv.ORIGINAL_SRC)],
                         capture_output=True)
    if pre.returncode != 0:
        gv.die(f"preprocessing failed: {pre.stderr.decode(errors='replace')}")
    plain_text = am.clean_preprocessed(pre.stdout.decode(errors="replace"))
    (gv.BENCH / "pre").mkdir(parents=True, exist_ok=True)
    (gv.BENCH / "pre" / "original.clean.S").write_text(plain_text)
    base_items = am.parse(plain_text)

    base_ret_full, base_ret, base_text_size = gv.decode_layout(gv.ORIGINAL_OBJ)

    baseline_answer = gv.ANS_DIR / "original.answer"
    base_rc, base_out, base_err = gv.run_emitter(gv.ORIGINAL_OBJ, gv.QUERY,
                                                 baseline_answer)
    (gv.LOG_DIR / "original.out").write_text(base_out)
    (gv.LOG_DIR / "original.err").write_text(base_err)

    original_text = gv.ORIGINAL_SRC.read_text()

    operators = {}
    # Register: rewrite #define lines only; no label/target integrity pass.
    operators["register_permutation"] = gv.run_operator(
        "register_permutation",
        "seeded register-role permutation (XCII.548 held-out, seed 5334, "
        "object-digest dedupe)",
        gv.register_permutation_specs(original_text, SEED_REGISTER),
        None, base_text_size, base_ret,
        dedupe_digests=known,
    )
    # Add this operator's fresh objects to the within-run dedupe set so a later
    # operator cannot repeat them.
    known |= {v["object_sha256"] for v in operators["register_permutation"]["variants"]}

    operators["schedule_reordering"] = gv.run_operator(
        "schedule_reordering",
        "conservative independence-checked instruction reordering "
        "(XCII.548 held-out, seed 5335, object-digest dedupe)",
        schedule_specs(plain_text, SEED_SCHEDULE),
        base_items, base_text_size, base_ret,
        dedupe_digests=known,
    )
    known |= {v["object_sha256"] for v in operators["schedule_reordering"]["variants"]}

    operators["instruction_substitution"] = gv.run_operator(
        "instruction_substitution",
        "xor->mov / lea->mov+add with dead-flag guard "
        "(XCII.548 held-out, seed 5336, object-digest dedupe)",
        substitution_specs(plain_text, SEED_SUBSTITUTION),
        base_items, base_text_size, base_ret,
        dedupe_digests=known,
    )
    known |= {v["object_sha256"] for v in operators["instruction_substitution"]["variants"]}

    order = ["register_permutation", "schedule_reordering", "instruction_substitution"]
    manifest = {
        "experiment": EXPERIMENT,
        "task": ("T11.93.1 combined held-out population: register 5334, schedule "
                 "5335, substitution 5336; mandatory object-digest dedupe "
                 "(emission only)"),
        "generator": gv.rel(gv.HERE),
        "operators_order": order,
        "seeds": {
            "register_permutation": SEED_REGISTER,
            "schedule_reordering": SEED_SCHEDULE,
            "instruction_substitution": SEED_SUBSTITUTION,
            "reorder_window": gv.REORDER_WINDOW,
        },
        "role_order": gv.ROLES,
        "registers": gv.REGISTERS,
        "original_role_map": gv.ORIGINAL_ROLE_MAP,
        "fixed_abi": {"p": "rdi", "z": "rsi", "n": "r8", "a": "rax", "d": "rdx"},
        "dedupe": {
            "mandatory": True,
            "prior_dirs": list(PRIOR_DIRS),
            "sources": sources,
            "known_digest_count": prior_known_count,
            "per_operator": {
                op: {
                    "requested": operators[op]["requested"],
                    "new": operators[op].get("dedupe", {}).get("new"),
                    "repeated": operators[op].get("dedupe", {}).get("repeated"),
                    "assembled": operators[op]["assembled"],
                }
                for op in order
            },
        },
        "provenance": {
            "original_source": gv.rel(gv.ORIGINAL_SRC),
            "original_source_sha256": sha256_file(gv.ORIGINAL_SRC),
            "original_object": gv.rel(gv.ORIGINAL_OBJ),
            "original_object_sha256": sha256_file(gv.ORIGINAL_OBJ),
            "frozen_query": gv.rel(gv.QUERY),
            "frozen_query_sha256": sha256_file(gv.QUERY),
            "pass_close": gv.rel(gv.PASS_CLOSE),
            "pass_close_sha256": (sha256_file(gv.PASS_CLOSE)
                                  if gv.PASS_CLOSE.is_file() else None),
            "emitter": gv.rel(gv.EMIT),
            "emitter_sha256": sha256_file(gv.EMIT),
            "preprocessed_plain": gv.rel(gv.BENCH / "pre" / "original.clean.S"),
            "preprocessed_sha256": sha256_file(gv.BENCH / "pre" / "original.clean.S"),
        },
        "layout_derivation": {
            "endbr64_bytes_stripped": gv.ENDBR64_BYTES,
            "original_ret_full_offset": f"0x{base_ret_full:x}",
            "original_ret_stripped_offset": f"0x{base_ret:x}",
            "original_text_size": f"0x{base_text_size:x}",
            "span_delta": "span = ret_stripped + 1",
            "exit_delta": "exit = ret_stripped - 10 (six fixed pops)",
        },
        "baseline_original": {
            "object": gv.rel(gv.ORIGINAL_OBJ),
            "object_sha256": sha256_file(gv.ORIGINAL_OBJ),
            "rc": base_rc,
            "answer_sha256": (sha256_file(baseline_answer)
                              if base_rc == 0 else None),
            "answer_bytes": (baseline_answer.stat().st_size
                             if base_rc == 0 else None),
        },
        "operators": operators,
        "kernel_verdict": "NOT RUN here — emission only; kernel sweep is separate",
    }
    MANIFEST.write_text(json.dumps(manifest, indent=2) + "\n")

    total_new = 0
    for op in order:
        d = operators[op].get("dedupe", {})
        total_new += d.get("new", 0)
        print(f"{op:26s} new={d.get('new')} repeated={d.get('repeated')} "
              f"assembled={operators[op]['assembled']} "
              f"requested={operators[op]['requested']}", flush=True)
    print(f"total new objects: {total_new}")
    print(f"generator-manifest={gv.rel(MANIFEST)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
