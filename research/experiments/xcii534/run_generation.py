#!/usr/bin/env python3
"""XCII.534 — generate the deduplicated schedule_reordering population (seed 5334).

This is the held-out generation path for seed 5334.  It reuses the XCII.464
generator engine (``run_operator``) but runs only ``schedule_reordering`` and
passes the object digests already recorded in

* ``research/experiments/xcii464/variant-manifest*.json``, and
* ``research/experiments/xcii533/variant-manifest.json``

as a mandatory dedupe set.  A generated object whose digest is already recorded,
or which repeats an object earlier in this run, is skipped and counted; the
generator keeps going until it has ``N_WANTED`` new objects or the candidate
stream is exhausted.

The generator emits only; it does not run HOL.  Every emitted object is left
under ``.bench/s2n-bignum/x86/generic/bignum_madd_xcii534_*.o`` so the sealed
kernel sweep can read it (the emitter only reads objects under
``.bench/s2n-bignum``).
"""

import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve()
REPO = HERE.parents[3]
sys.path.insert(0, str(REPO / "research/experiments/xcii464"))

import generate_variants as gv  # noqa: E402
import asm_mutations as am  # noqa: E402

SEED = 5334
EXPERIMENT = "XCII.534"
OUT_ROOT = REPO / ".bench/xcii534"
MANIFEST = REPO / "research/experiments/xcii534/generator-manifest.json"
DEDUPE_GLOBS = [
    "research/experiments/xcii464/variant-manifest*.json",
    "research/experiments/xcii533/variant-manifest.json",
]


def dedupe_sources():
    paths = []
    for pattern in DEDUPE_GLOBS:
        if "*" in pattern:
            paths.extend(sorted(REPO.glob(pattern)))
        else:
            candidate = REPO / pattern
            if candidate.is_file():
                paths.append(candidate)
    return paths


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

    sources = dedupe_sources()
    known = gv.load_object_digests(sources)
    print(f"dedupe: {len(known)} recorded object digests from "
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

    block = gv.run_operator(
        "schedule_reordering",
        "conservative independence-checked instruction reordering "
        "(XCII.534 held-out, seed 5334, object-digest dedupe)",
        gv.schedule_reordering_specs(plain_text, SEED),
        base_items, base_text_size, base_ret,
        dedupe_digests=known,
    )

    manifest = {
        "experiment": EXPERIMENT,
        "task": ("T11.92.12 held-out schedule_reordering population, seed 5334, "
                 "mandatory object-digest dedupe (emission only)"),
        "generator": gv.rel(gv.HERE),
        "operators_order": ["schedule_reordering"],
        "seeds": {"schedule_reordering": SEED, "reorder_window": gv.REORDER_WINDOW},
        "role_order": gv.ROLES,
        "registers": gv.REGISTERS,
        "original_role_map": gv.ORIGINAL_ROLE_MAP,
        "fixed_abi": {"p": "rdi", "z": "rsi", "n": "r8", "a": "rax", "d": "rdx"},
        "dedupe": {
            "mandatory": True,
            "sources": [
                {"path": gv.rel(path), "sha256": gv.sha256_file(path),
                 "digest_count": len(gv.load_object_digests([path]))}
                for path in sources
            ],
            "known_digest_count": len(known),
            "new": block.get("dedupe", {}).get("new"),
            "repeated": block.get("dedupe", {}).get("repeated"),
        },
        "provenance": {
            "original_source": gv.rel(gv.ORIGINAL_SRC),
            "original_source_sha256": gv.sha256_file(gv.ORIGINAL_SRC),
            "original_object": gv.rel(gv.ORIGINAL_OBJ),
            "original_object_sha256": gv.sha256_file(gv.ORIGINAL_OBJ),
            "frozen_query": gv.rel(gv.QUERY),
            "frozen_query_sha256": gv.sha256_file(gv.QUERY),
            "pass_close": gv.rel(gv.PASS_CLOSE),
            "pass_close_sha256": (gv.sha256_file(gv.PASS_CLOSE)
                                  if gv.PASS_CLOSE.is_file() else None),
            "emitter": gv.rel(gv.EMIT),
            "emitter_sha256": gv.sha256_file(gv.EMIT),
            "preprocessed_plain": gv.rel(gv.BENCH / "pre" / "original.clean.S"),
            "preprocessed_sha256": gv.sha256_file(gv.BENCH / "pre" / "original.clean.S"),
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
            "object_sha256": gv.sha256_file(gv.ORIGINAL_OBJ),
            "rc": base_rc,
            "answer_sha256": (gv.sha256_file(baseline_answer)
                              if base_rc == 0 else None),
            "answer_bytes": (baseline_answer.stat().st_size
                             if base_rc == 0 else None),
        },
        "operators": {"schedule_reordering": block},
        "kernel_verdict": "NOT RUN here — emission only; kernel sweep is separate",
    }
    MANIFEST.write_text(json.dumps(manifest, indent=2) + "\n")

    d = block["dedupe"]
    print(f"new={d['new']} repeated={d['repeated']} "
          f"known={d['known_digest_count']} assembled={block['assembled']}")
    print(f"generator-manifest={gv.rel(MANIFEST)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
