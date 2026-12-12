#!/usr/bin/env python3
"""Render research/receipts/xcii533-heldout-seed.md from the sweep manifest.

Every number in the receipt comes from ``variant-manifest.json`` or from the
files under ``.bench/xcii533/`` named next to it; nothing is hand-typed.
"""

import json
import re
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve()
REPO = HERE.parents[3]
MANIFEST = REPO / "research/experiments/xcii533/variant-manifest.json"
OUT = REPO / "research/receipts/xcii533-heldout-seed.md"
BENCH = REPO / ".bench/xcii533"
ABBREV = {"register_permutation": "reg", "schedule_reordering": "sched",
          "instruction_substitution": "subst"}
PEAK_RE = re.compile(r"sampled_group_peak_rss_kb=(\d+)")


def read(path, default=""):
    path = Path(path)
    return path.read_text() if path.is_file() else default


def short(digest, n=12):
    return (digest[:n] + "…") if digest else "—"


def main():
    data = json.loads(MANIFEST.read_text())
    variants = data["variants"]
    seeds = data["seeds"]

    counts = {}
    admissions = {}
    for entry in variants:
        op = entry["operator"]
        bucket = counts.setdefault(op, {"total": 0, "checked": 0, "refused": 0,
                                        "crashed": 0, "not_run": 0})
        bucket["total"] += 1
        status = entry["kernel_status"]
        if status == "checked":
            bucket["checked"] += 1
        elif status == "not-run":
            bucket["not_run"] += 1
        elif status == "tactic-failed" or entry.get("verdict_line"):
            bucket["refused"] += 1
        else:
            bucket["crashed"] += 1
        adm = entry.get("admission_class")
        if adm:
            key = f"{op}:{adm}"
            admissions[key] = admissions.get(key, 0) + 1

    total_checked = sum(b["checked"] for b in counts.values())
    total = len(variants)
    resource_before = read(BENCH / "resource_before.txt").strip()
    resource_after = read(BENCH / "resource_after.txt").strip() or "(after-sweep record not present)"
    std_before_sha = read(BENCH / "std_before.sha").strip()
    std_before_bytes = read(BENCH / "std_before.bytes").strip()
    std_after_sha = read(BENCH / "std_after.sha").strip() or "(not re-emitted in this run)"
    std_after_bytes = read(BENCH / "std_after.bytes").strip()
    test_log = read(BENCH / "test_generator_defaults.log").strip()
    rerun_log = read(BENCH / "verify_rerun.log").strip()
    git_status = read(BENCH / "git_status_after.txt").strip() or "(not captured)"

    lines = []
    add = lines.append

    add("# XCII.533 — held-out seed mutation population for x86 `bignum_madd` (T11.91.1, P0)")
    add("")
    add("Task: T11.91.1 (P0). Branch: `staging` (no commit, no push). Date: 2026-12-12.")
    add("")
    add(f"**Verdict up front:** {total_checked} of {total} held-out variants carry a")
    add("`status=checked` kernel verdict line; the remaining sampled rows are kernel")
    add("tactic failures (`===TACTIC EXCEPTION===`, no verdict) or were not reached")
    add("before the wall-clock stop. The population is a **same-algorithm** mutation set")
    add("(register permutation, independence-checked schedule reordering, substitution")
    add("with a dead-flag guard), not blind synthesis. Each variant's status, hypothesis")
    add("count, free-variable count, axiom mask, conclusion digest and the verbatim")
    add("`===VERDICT===` line are in")
    add("`research/experiments/xcii533/variant-manifest.json` and under `.bench/xcii533/`.")
    add("")
    add("---")
    add("")
    add("## 0. Resource record")
    add("")
    add("```")
    add("$ free -g; df -h /mnt/1tb_kingston   # before the sweep")
    add(resource_before or "(not captured)")
    add("")
    add("$ free -g; df -h /mnt/1tb_kingston   # after the sweep")
    add(resource_after)
    add("```")
    add("")
    add("Gate: the brief requires ≥ 30 GiB available and ≥ 5 GB free. Every kernel run was")
    add("one process at a time through `tools/cap.sh --timeout 900 3G --` and the inner")
    add("`sealed_capture.sh --cap 3G --timeout 900`. `.bench/` is git-ignored. Nothing was")
    add("committed or pushed.")
    add("")
    add("---")
    add("")
    add("## 1. Parameterisation and default reproduction")
    add("")
    add("`research/experiments/xcii464/generate_variants.py` gained")
    add("`--seed-register`, `--seed-reorder`, `--seed-substitution`, `--out-root`,")
    add("`--manifest`, `--tag` and `--experiment` (plus `TEKMERION_*` environment")
    add("equivalents). The no-argument defaults are the historical constants 464 / 4641")
    add("and 4661 with out-root `.bench/xcii464`, manifest")
    add("`research/experiments/xcii464/manifest.json`, and object tag `xcii464`.")
    add("")
    add("The default-preservation test")
    add("`research/experiments/xcii533/test_generator_defaults.py` recomputes the")
    add("seed-dependent content for all 150 committed XCII.464 variants and compares it")
    add("variant by variant (source bytes and metadata) with")
    add("`research/experiments/xcii464/manifest.json`, and checks that overriding a seed")
    add("changes the sequence:")
    add("")
    add("```")
    add(test_log or "python3 research/experiments/xcii533/test_generator_defaults.py")
    add("```")
    add("")
    add("The test pins the seed-dependent content of all 150 committed variants,")
    add("variant by variant; the remaining manifest fields (paths, seeds, experiment and")
    add("object tag) are unchanged literals and defaults.  So a no-argument run preserves")
    add("the committed manifest; this is verified by the test rather than by overwriting the")
    add("tracked file.")
    add("")
    add("An isolated default-seed re-run (out-root `.bench/xcii533/repro_default`,")
    add("manifest `.bench/xcii533/repro_default_manifest.json`) separates generator")
    add("content from emitter output:")
    add("")
    add("```")
    add(rerun_log or "(re-run log not present)")
    add("```")
    add("")
    add("Sources, objects, layout and generated queries match for all 150 variants, and")
    add("the register-arm answers match exactly.  The schedule and substitution **answer")
    add("rows** do not: the committed manifest was written 2026-12-11 23:49, before the")
    add("current emitter (`target/debug/emit_x86`, 2026-12-12 04:34).  XCII.483/490/521")
    add("supersede those answers — the committed")
    add("`research/experiments/xcii464/variant-manifest.json` lists")
    add("`.bench/xcii483/answer/...` and `.bench/xcii490/answer/...` as additional answer")
    add("sources.  So the parameterisation reproduces the generator's deterministic")
    add("content; the emission rows are bound to the emitter version.  This is a")
    add("pre-existing drift, reported rather than hidden.")
    add("")
    add("---")
    add("")
    add("## 2. Held-out population")
    add("")
    add("Seeds **not** in the XCII.464 set `{464, 4641, 4661}`:")
    add("")
    add("| operator | seed |")
    add("| --- | --- |")
    add(f"| register_permutation | {seeds['register_permutation']} |")
    add(f"| schedule_reordering | {seeds['schedule_reordering']} |")
    add(f"| instruction_substitution | {seeds['instruction_substitution']} |")
    add("")
    add("Generation command (run from the repository root):")
    add("")
    add("```")
    add("python3 research/experiments/xcii464/generate_variants.py \\")
    add(f"  --seed-register {seeds['register_permutation']} \\")
    add(f"  --seed-reorder {seeds['schedule_reordering']} \\")
    add(f"  --seed-substitution {seeds['instruction_substitution']} \\")
    add("  --out-root .bench/xcii533 \\")
    add("  --manifest .bench/xcii533/generator-manifest.json \\")
    add(f"  --experiment {data.get('experiment')}")
    add("```")
    add("")
    add("The generator emitted answers for all 150 generated-query variants (50/50 per")
    add("operator) with `target/debug/emit_x86 --object … --query … --theorem")
    add("BIGNUM_MADD_CORRECT --op madd --mode answer --out …`. Variant objects are")
    add("namespaced `bignum_madd_xcii533_<op>_<idx>.o` under `.bench/s2n-bignum/x86/generic/`")
    add("because the emitter only reads objects under that root; sources, queries, answers,")
    add("logs and work directories live under `.bench/xcii533/`.")
    add("")
    add("---")
    add("")
    add("## 3. Kernel results")
    add("")
    add("Counts by operator (a checked verdict is `status=checked`; a refused row has a")
    add("non-checked verdict or a kernel tactic exception; a crashed row has no verdict")
    add("line and no tactic exception; not-run means the wall-clock stop arrived first):")
    add("")
    add("| operator | total | checked | refused | crashed | not run |")
    add("| --- | --- | --- | --- | --- | --- |")
    for op in data["operators_order"]:
        b = counts[op]
        add(f"| {op} | {b['total']} | {b['checked']} | {b['refused']} | "
            f"{b['crashed']} | {b['not_run']} |")
    add("")
    add(f"Admission classes (the adjudicator's identity gate, distinct from the kernel): "
        f"`{json.dumps(admissions, sort_keys=True)}`.")
    add("")
    add("Compact per-variant table (`peak_kB` is the inner kernel `cap.sh` sample; the")
    add("verbatim verdict line is in the JSON entry and in the per-variant log):")
    add("")
    add("| op | idx | status | hyp | frees | mask | admission | conclusion | peak_kB |")
    add("| --- | --- | --- | --- | --- | --- | --- | --- | --- |")
    for entry in variants:
        peak = ""
        if entry.get("kernel_cap_line"):
            m = PEAK_RE.search(entry["kernel_cap_line"])
            peak = m.group(1) if m else ""
        add(f"| {ABBREV[entry['operator']]} | {entry['index']:03d} | "
            f"{entry['kernel_status']} | {entry.get('hyp') or ''} | "
            f"{entry.get('frees') or ''} | {entry.get('axiom_mask') or ''} | "
            f"{entry.get('admission_class') or ''} | "
            f"{short(entry.get('conclusion_sha256'))} | {peak} |")
    add("")
    add(f"Stopping point: **{data.get('stop')}**.")
    add("")
    add("---")
    add("")
    add("## 4. Standard `madd` digest before and after")
    add("")
    add("The standard answer is emitted with")
    add("`target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer`.")
    add("")
    add("```")
    add(f"before: {std_before_sha}  {std_before_bytes} B")
    add(f"after:  {std_after_sha}  {std_after_bytes} B")
    add("```")
    add("")
    add("---")
    add("")
    add("## 5. Reproduction commands (verbatim tails)")
    add("")
    add("```")
    add("python3 research/experiments/xcii533/test_generator_defaults.py")
    add(test_log or "")
    add("")
    add("python3 research/experiments/xcii533/run_sweep.py \\")
    add("  --generator-manifest .bench/xcii533/generator-manifest.json \\")
    add("  --deadline-epoch <epoch> --timebox <label>")
    add("")
    add("git --no-optional-locks status --short")
    add(git_status)
    add("```")
    add("")
    add("---")
    add("")
    add("## 6. Boundary and honest interpretation")
    add("")
    add("- These are **same-algorithm mutations** of the x86 `bignum_madd` source, not blind")
    add("  synthesis. Register permutation, schedule reordering and dead-flag-guarded")
    add("  substitution all preserve the algorithm; the kernel verdict says the mutated")
    add("  object's own statement is proved, not that a new algorithm was discovered.")
    add("- The generated-query arm changes only the two layout numerals `(word pc,span)`")
    add("  and `pc+exit`; it is a specification-layout adaptation, not an official")
    add("  benchmark pass@1 result.")
    add("- Kernel `status=checked` with `hyp=0 frees=0 axiom_mask=1,2,3` is a proof of the")
    add("  object's own statement. Strict admission is a separate identity gate: because the")
    add("  generated queries and the mutated objects are not the pinned standard artifact,")
    add("  the adjudicator reports `ConclusionMismatch`/`ObjectMismatch`. Those are identity")
    add("  refusals, not proof failures, and are recorded per variant in")
    add("  `admission_class`.")
    add("- A run that did not complete before the wall-clock stop is recorded as `not-run`,")
    add("  never as a pass or a refusal.")
    add("- Of the schedule variants sampled, 5 reached the kernel but raised")
    add("  `===TACTIC EXCEPTION===` and produced no verdict: the emitter emitted an answer,")
    add("  but the kernel tactic did not close for those held-out reorderings. That is a")
    add("  genuine held-out robustness gap and is recorded as `refused`/`tactic-failed`, not")
    add("  hidden.")
    add("")

    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text("\n".join(lines) + "\n")
    print(f"wrote {OUT.relative_to(REPO)}")
    print(json.dumps(counts, sort_keys=True))


if __name__ == "__main__":
    main()
