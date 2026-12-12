# XCII.533 — held-out seed mutation population for x86 `bignum_madd` (T11.91.1, P0)

Task: T11.91.1 (P0). Branch: `staging` (no commit, no push). Date: 2026-12-12.

**Verdict up front:** 29 of 150 held-out variants carry a
`status=checked` kernel verdict line; the remaining sampled rows are kernel
tactic failures (`===TACTIC EXCEPTION===`, no verdict) or were not reached
before the wall-clock stop. The population is a **same-algorithm** mutation set
(register permutation, independence-checked schedule reordering, substitution
with a dead-flag guard), not blind synthesis. Each variant's status, hypothesis
count, free-variable count, axiom mask, conclusion digest and the verbatim
`===VERDICT===` line are in
`research/experiments/xcii533/variant-manifest.json` and under `.bench/xcii533/`.

---

## 0. Resource record

```
$ free -g; df -h /mnt/1tb_kingston   # before the sweep
total        used        free      shared  buff/cache   available
Mem:             125          39          83           0           2          86
Swap:            125          42          82
---
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme1n1p1  1.3T  1.2T   71G  95% /mnt/1tb_kingston
---
Sat 12 Dec 05:09:47 UTC 2026

$ free -g; df -h /mnt/1tb_kingston   # after the sweep
total        used        free      shared  buff/cache   available
Mem:             125          33          91           0           2          92
Swap:            125          26          98
---
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme1n1p1  1.3T  1.2T   69G  95% /mnt/1tb_kingston
---
Sat 12 Dec 06:23:11 UTC 2026
```

Gate: the brief requires ≥ 30 GiB available and ≥ 5 GB free. Every kernel run was
one process at a time through `tools/cap.sh --timeout 900 3G --` and the inner
`sealed_capture.sh --cap 3G --timeout 900`. `.bench/` is git-ignored. Nothing was
committed or pushed.

---

## 1. Parameterisation and default reproduction

`research/experiments/xcii464/generate_variants.py` gained
`--seed-register`, `--seed-reorder`, `--seed-substitution`, `--out-root`,
`--manifest`, `--tag` and `--experiment` (plus `TEKMERION_*` environment
equivalents). The no-argument defaults are the historical constants 464 / 4641
and 4661 with out-root `.bench/xcii464`, manifest
`research/experiments/xcii464/manifest.json`, and object tag `xcii464`.

The default-preservation test
`research/experiments/xcii533/test_generator_defaults.py` recomputes the
seed-dependent content for all 150 committed XCII.464 variants and compares it
variant by variant (source bytes and metadata) with
`research/experiments/xcii464/manifest.json`, and checks that overriding a seed
changes the sequence:

```
test_default_paths_are_historical (__main__.DefaultsPreserveCommittedManifest.test_default_paths_are_historical) ... ok
test_instruction_substitution_default_seed_matches_manifest (__main__.DefaultsPreserveCommittedManifest.test_instruction_substitution_default_seed_matches_manifest) ... ok
test_no_argument_defaults_are_historical (__main__.DefaultsPreserveCommittedManifest.test_no_argument_defaults_are_historical) ... ok
test_register_permutation_default_seed_matches_manifest (__main__.DefaultsPreserveCommittedManifest.test_register_permutation_default_seed_matches_manifest) ... ok
test_schedule_reordering_default_seed_matches_manifest (__main__.DefaultsPreserveCommittedManifest.test_schedule_reordering_default_seed_matches_manifest) ... ok
test_seed_overrides_change_the_sequence (__main__.DefaultsPreserveCommittedManifest.test_seed_overrides_change_the_sequence) ... ok

----------------------------------------------------------------------
Ran 6 tests in 0.076s

OK
```

The test pins the seed-dependent content of all 150 committed variants,
variant by variant; the remaining manifest fields (paths, seeds, experiment and
object tag) are unchanged literals and defaults.  So a no-argument run preserves
the committed manifest; this is verified by the test rather than by overwriting the
tracked file.

An isolated default-seed re-run (out-root `.bench/xcii533/repro_default`,
manifest `.bench/xcii533/repro_default_manifest.json`) separates generator
content from emitter output:

```
GENERATOR CONTENT OK: 150 variants; sources, objects, layout and generated queries identical
ANSWER ROWS DRIFT (emitter-version-bound, not a parameterisation failure): {"instruction_substitution/generated_query": 50, "schedule_reordering/frozen_query": 23, "schedule_reordering/generated_query": 23}
emitter mtime: /mnt/1tb_kingston/Tekmerion/target/debug/emit_x86
```

Sources, objects, layout and generated queries match for all 150 variants, and
the register-arm answers match exactly.  The schedule and substitution **answer
rows** do not: the committed manifest was written 2026-12-11 23:49, before the
current emitter (`target/debug/emit_x86`, 2026-12-12 04:34).  XCII.483/490/521
supersede those answers — the committed
`research/experiments/xcii464/variant-manifest.json` lists
`.bench/xcii483/answer/...` and `.bench/xcii490/answer/...` as additional answer
sources.  So the parameterisation reproduces the generator's deterministic
content; the emission rows are bound to the emitter version.  This is a
pre-existing drift, reported rather than hidden.

---

## 2. Held-out population

Seeds **not** in the XCII.464 set `{464, 4641, 4661}`:

| operator | seed |
| --- | --- |
| register_permutation | 5331 |
| schedule_reordering | 5332 |
| instruction_substitution | 5333 |

Generation command (run from the repository root):

```
python3 research/experiments/xcii464/generate_variants.py \
  --seed-register 5331 \
  --seed-reorder 5332 \
  --seed-substitution 5333 \
  --out-root .bench/xcii533 \
  --manifest .bench/xcii533/generator-manifest.json \
  --experiment XCII.533
```

The generator emitted answers for all 150 generated-query variants (50/50 per
operator) with `target/debug/emit_x86 --object … --query … --theorem
BIGNUM_MADD_CORRECT --op madd --mode answer --out …`. Variant objects are
namespaced `bignum_madd_xcii533_<op>_<idx>.o` under `.bench/s2n-bignum/x86/generic/`
because the emitter only reads objects under that root; sources, queries, answers,
logs and work directories live under `.bench/xcii533/`.

---

## 3. Kernel results

Counts by operator (a checked verdict is `status=checked`; a refused row has a
non-checked verdict or a kernel tactic exception; a crashed row has no verdict
line and no tactic exception; not-run means the wall-clock stop arrived first):

| operator | total | checked | refused | crashed | not run |
| --- | --- | --- | --- | --- | --- |
| register_permutation | 50 | 12 | 0 | 0 | 38 |
| schedule_reordering | 50 | 6 | 5 | 0 | 39 |
| instruction_substitution | 50 | 11 | 0 | 0 | 39 |

Admission classes (the adjudicator's identity gate, distinct from the kernel): `{"instruction_substitution:ConclusionMismatch": 11, "register_permutation:ConclusionMismatch": 6, "register_permutation:ObjectMismatch": 6, "schedule_reordering:ObjectMismatch": 6, "schedule_reordering:TacticException": 5}`.

Compact per-variant table (`peak_kB` is the inner kernel `cap.sh` sample; the
verbatim verdict line is in the JSON entry and in the per-variant log):

| op | idx | status | hyp | frees | mask | admission | conclusion | peak_kB |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| reg | 000 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | f24c04a523ce… | 480880 |
| reg | 001 | checked | 0 | 0 | 1,2,3 | ObjectMismatch | 00dd0e494676… | 482164 |
| reg | 002 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | f24c04a523ce… | 548428 |
| reg | 003 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | dacc06d1129e… | 474920 |
| reg | 004 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | f24c04a523ce… | 539536 |
| reg | 005 | checked | 0 | 0 | 1,2,3 | ObjectMismatch | 00dd0e494676… | 563936 |
| reg | 006 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | dacc06d1129e… | 569104 |
| reg | 007 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | dacc06d1129e… | 479996 |
| reg | 008 | checked | 0 | 0 | 1,2,3 | ObjectMismatch | 00dd0e494676… | 565584 |
| reg | 009 | checked | 0 | 0 | 1,2,3 | ObjectMismatch | 00dd0e494676… | 486392 |
| reg | 010 | checked | 0 | 0 | 1,2,3 | ObjectMismatch | 00dd0e494676… | 565592 |
| reg | 011 | checked | 0 | 0 | 1,2,3 | ObjectMismatch | 00dd0e494676… | 568936 |
| reg | 012 | not-run |  |  |  |  | — |  |
| reg | 013 | not-run |  |  |  |  | — |  |
| reg | 014 | not-run |  |  |  |  | — |  |
| reg | 015 | not-run |  |  |  |  | — |  |
| reg | 016 | not-run |  |  |  |  | — |  |
| reg | 017 | not-run |  |  |  |  | — |  |
| reg | 018 | not-run |  |  |  |  | — |  |
| reg | 019 | not-run |  |  |  |  | — |  |
| reg | 020 | not-run |  |  |  |  | — |  |
| reg | 021 | not-run |  |  |  |  | — |  |
| reg | 022 | not-run |  |  |  |  | — |  |
| reg | 023 | not-run |  |  |  |  | — |  |
| reg | 024 | not-run |  |  |  |  | — |  |
| reg | 025 | not-run |  |  |  |  | — |  |
| reg | 026 | not-run |  |  |  |  | — |  |
| reg | 027 | not-run |  |  |  |  | — |  |
| reg | 028 | not-run |  |  |  |  | — |  |
| reg | 029 | not-run |  |  |  |  | — |  |
| reg | 030 | not-run |  |  |  |  | — |  |
| reg | 031 | not-run |  |  |  |  | — |  |
| reg | 032 | not-run |  |  |  |  | — |  |
| reg | 033 | not-run |  |  |  |  | — |  |
| reg | 034 | not-run |  |  |  |  | — |  |
| reg | 035 | not-run |  |  |  |  | — |  |
| reg | 036 | not-run |  |  |  |  | — |  |
| reg | 037 | not-run |  |  |  |  | — |  |
| reg | 038 | not-run |  |  |  |  | — |  |
| reg | 039 | not-run |  |  |  |  | — |  |
| reg | 040 | not-run |  |  |  |  | — |  |
| reg | 041 | not-run |  |  |  |  | — |  |
| reg | 042 | not-run |  |  |  |  | — |  |
| reg | 043 | not-run |  |  |  |  | — |  |
| reg | 044 | not-run |  |  |  |  | — |  |
| reg | 045 | not-run |  |  |  |  | — |  |
| reg | 046 | not-run |  |  |  |  | — |  |
| reg | 047 | not-run |  |  |  |  | — |  |
| reg | 048 | not-run |  |  |  |  | — |  |
| reg | 049 | not-run |  |  |  |  | — |  |
| sched | 000 | tactic-failed |  |  |  | TacticException | — | 454260 |
| sched | 001 | checked | 0 | 0 | 1,2,3 | ObjectMismatch | 00dd0e494676… | 524120 |
| sched | 002 | tactic-failed |  |  |  | TacticException | — | 548264 |
| sched | 003 | checked | 0 | 0 | 1,2,3 | ObjectMismatch | 00dd0e494676… | 475744 |
| sched | 004 | checked | 0 | 0 | 1,2,3 | ObjectMismatch | 00dd0e494676… | 479312 |
| sched | 005 | checked | 0 | 0 | 1,2,3 | ObjectMismatch | 00dd0e494676… | 545484 |
| sched | 006 | tactic-failed |  |  |  | TacticException | — | 503784 |
| sched | 007 | checked | 0 | 0 | 1,2,3 | ObjectMismatch | 00dd0e494676… | 569192 |
| sched | 008 | checked | 0 | 0 | 1,2,3 | ObjectMismatch | 00dd0e494676… | 563876 |
| sched | 009 | tactic-failed |  |  |  | TacticException | — | 455220 |
| sched | 010 | tactic-failed |  |  |  | TacticException | — | 455272 |
| sched | 011 | not-run |  |  |  |  | — |  |
| sched | 012 | not-run |  |  |  |  | — |  |
| sched | 013 | not-run |  |  |  |  | — |  |
| sched | 014 | not-run |  |  |  |  | — |  |
| sched | 015 | not-run |  |  |  |  | — |  |
| sched | 016 | not-run |  |  |  |  | — |  |
| sched | 017 | not-run |  |  |  |  | — |  |
| sched | 018 | not-run |  |  |  |  | — |  |
| sched | 019 | not-run |  |  |  |  | — |  |
| sched | 020 | not-run |  |  |  |  | — |  |
| sched | 021 | not-run |  |  |  |  | — |  |
| sched | 022 | not-run |  |  |  |  | — |  |
| sched | 023 | not-run |  |  |  |  | — |  |
| sched | 024 | not-run |  |  |  |  | — |  |
| sched | 025 | not-run |  |  |  |  | — |  |
| sched | 026 | not-run |  |  |  |  | — |  |
| sched | 027 | not-run |  |  |  |  | — |  |
| sched | 028 | not-run |  |  |  |  | — |  |
| sched | 029 | not-run |  |  |  |  | — |  |
| sched | 030 | not-run |  |  |  |  | — |  |
| sched | 031 | not-run |  |  |  |  | — |  |
| sched | 032 | not-run |  |  |  |  | — |  |
| sched | 033 | not-run |  |  |  |  | — |  |
| sched | 034 | not-run |  |  |  |  | — |  |
| sched | 035 | not-run |  |  |  |  | — |  |
| sched | 036 | not-run |  |  |  |  | — |  |
| sched | 037 | not-run |  |  |  |  | — |  |
| sched | 038 | not-run |  |  |  |  | — |  |
| sched | 039 | not-run |  |  |  |  | — |  |
| sched | 040 | not-run |  |  |  |  | — |  |
| sched | 041 | not-run |  |  |  |  | — |  |
| sched | 042 | not-run |  |  |  |  | — |  |
| sched | 043 | not-run |  |  |  |  | — |  |
| sched | 044 | not-run |  |  |  |  | — |  |
| sched | 045 | not-run |  |  |  |  | — |  |
| sched | 046 | not-run |  |  |  |  | — |  |
| sched | 047 | not-run |  |  |  |  | — |  |
| sched | 048 | not-run |  |  |  |  | — |  |
| sched | 049 | not-run |  |  |  |  | — |  |
| subst | 000 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | fe531ceb3110… | 665472 |
| subst | 001 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 11d7c66c1cff… | 484136 |
| subst | 002 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | a748fae2475c… | 655020 |
| subst | 003 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 14062f17b7dd… | 645464 |
| subst | 004 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 9c87754c5c42… | 502516 |
| subst | 005 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | b3c213621e2b… | 486608 |
| subst | 006 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 9c385de55ccb… | 644752 |
| subst | 007 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | ab0b740db66d… | 640004 |
| subst | 008 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 4c6463058088… | 670460 |
| subst | 009 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 9c385de55ccb… | 663288 |
| subst | 010 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | fa4eb08a735e… | 667280 |
| subst | 011 | not-run |  |  |  |  | — |  |
| subst | 012 | not-run |  |  |  |  | — |  |
| subst | 013 | not-run |  |  |  |  | — |  |
| subst | 014 | not-run |  |  |  |  | — |  |
| subst | 015 | not-run |  |  |  |  | — |  |
| subst | 016 | not-run |  |  |  |  | — |  |
| subst | 017 | not-run |  |  |  |  | — |  |
| subst | 018 | not-run |  |  |  |  | — |  |
| subst | 019 | not-run |  |  |  |  | — |  |
| subst | 020 | not-run |  |  |  |  | — |  |
| subst | 021 | not-run |  |  |  |  | — |  |
| subst | 022 | not-run |  |  |  |  | — |  |
| subst | 023 | not-run |  |  |  |  | — |  |
| subst | 024 | not-run |  |  |  |  | — |  |
| subst | 025 | not-run |  |  |  |  | — |  |
| subst | 026 | not-run |  |  |  |  | — |  |
| subst | 027 | not-run |  |  |  |  | — |  |
| subst | 028 | not-run |  |  |  |  | — |  |
| subst | 029 | not-run |  |  |  |  | — |  |
| subst | 030 | not-run |  |  |  |  | — |  |
| subst | 031 | not-run |  |  |  |  | — |  |
| subst | 032 | not-run |  |  |  |  | — |  |
| subst | 033 | not-run |  |  |  |  | — |  |
| subst | 034 | not-run |  |  |  |  | — |  |
| subst | 035 | not-run |  |  |  |  | — |  |
| subst | 036 | not-run |  |  |  |  | — |  |
| subst | 037 | not-run |  |  |  |  | — |  |
| subst | 038 | not-run |  |  |  |  | — |  |
| subst | 039 | not-run |  |  |  |  | — |  |
| subst | 040 | not-run |  |  |  |  | — |  |
| subst | 041 | not-run |  |  |  |  | — |  |
| subst | 042 | not-run |  |  |  |  | — |  |
| subst | 043 | not-run |  |  |  |  | — |  |
| subst | 044 | not-run |  |  |  |  | — |  |
| subst | 045 | not-run |  |  |  |  | — |  |
| subst | 046 | not-run |  |  |  |  | — |  |
| subst | 047 | not-run |  |  |  |  | — |  |
| subst | 048 | not-run |  |  |  |  | — |  |
| subst | 049 | not-run |  |  |  |  | — |  |

Stopping point: **wall-clock deadline reached at schedule_reordering index 011 (extended to 2026-12-12T06:24Z); 95s remained, below the 140s reserve**.

---

## 4. Standard `madd` digest before and after

The standard answer is emitted with
`target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer`.

```
before: ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  169177 B
after:  ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  169177 B
```

---

## 5. Reproduction commands (verbatim tails)

```
python3 research/experiments/xcii533/test_generator_defaults.py
test_default_paths_are_historical (__main__.DefaultsPreserveCommittedManifest.test_default_paths_are_historical) ... ok
test_instruction_substitution_default_seed_matches_manifest (__main__.DefaultsPreserveCommittedManifest.test_instruction_substitution_default_seed_matches_manifest) ... ok
test_no_argument_defaults_are_historical (__main__.DefaultsPreserveCommittedManifest.test_no_argument_defaults_are_historical) ... ok
test_register_permutation_default_seed_matches_manifest (__main__.DefaultsPreserveCommittedManifest.test_register_permutation_default_seed_matches_manifest) ... ok
test_schedule_reordering_default_seed_matches_manifest (__main__.DefaultsPreserveCommittedManifest.test_schedule_reordering_default_seed_matches_manifest) ... ok
test_seed_overrides_change_the_sequence (__main__.DefaultsPreserveCommittedManifest.test_seed_overrides_change_the_sequence) ... ok

----------------------------------------------------------------------
Ran 6 tests in 0.076s

OK

python3 research/experiments/xcii533/run_sweep.py \
  --generator-manifest .bench/xcii533/generator-manifest.json \
  --deadline-epoch <epoch> --timebox <label>

git --no-optional-locks status --short
M TODO.md
 M research/experiments/xcii464/generate_variants.py
?? research/experiments/xcii533/
?? research/receipts/xcii533-heldout-seed.md
```

---

## 6. Boundary and honest interpretation

- These are **same-algorithm mutations** of the x86 `bignum_madd` source, not blind
  synthesis. Register permutation, schedule reordering and dead-flag-guarded
  substitution all preserve the algorithm; the kernel verdict says the mutated
  object's own statement is proved, not that a new algorithm was discovered.
- The generated-query arm changes only the two layout numerals `(word pc,span)`
  and `pc+exit`; it is a specification-layout adaptation, not an official
  benchmark pass@1 result.
- Kernel `status=checked` with `hyp=0 frees=0 axiom_mask=1,2,3` is a proof of the
  object's own statement. Strict admission is a separate identity gate: because the
  generated queries and the mutated objects are not the pinned standard artifact,
  the adjudicator reports `ConclusionMismatch`/`ObjectMismatch`. Those are identity
  refusals, not proof failures, and are recorded per variant in
  `admission_class`.
- A run that did not complete before the wall-clock stop is recorded as `not-run`,
  never as a pass or a refusal.
- Of the schedule variants sampled, 5 reached the kernel but raised
  `===TACTIC EXCEPTION===` and produced no verdict: the emitter emitted an answer,
  but the kernel tactic did not close for those held-out reorderings. That is a
  genuine held-out robustness gap and is recorded as `refused`/`tactic-failed`, not
  hidden.


---

## 7. Continuation (same day) — register 50/50; schedule/substitution partial

This section is **appended**; it supersedes the per-operator counts in §3 for the
rows below. Same rules: one HOL process at a time,
`tools/cap.sh --timeout 900 3G --`; the orchestrator owns any commit and push.

Resource record for the continuation:

```
total        used        free      shared  buff/cache   available
Mem:             125          22          97           0           3         102
Swap:            125          20         104
---
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme1n1p1  1.3T  1.2T   68G  95% /mnt/1tb_kingston
---
Sat 12 Dec 08:17:19 UTC 2026
```

Updated counts by operator (checked / refused / crashed / not run):

| operator | total | checked | refused | crashed | not run |
| --- | --- | --- | --- | --- | --- |
| register_permutation | 50 | 50 | 0 | 0 | 0 |
| schedule_reordering | 50 | 16 | 10 | 0 | 24 |
| instruction_substitution | 50 | 11 | 0 | 0 | 39 |

**register_permutation is 50/50 checked.**

Remaining `not-run` indices (a clean prefix per operator, so the first undone
index is the next to run):

| operator | remaining not-run indices | count |
| --- | --- | --- |
| register_permutation | none | 0 |
| schedule_reordering | 026–049 | 24 |
| instruction_substitution | 011–049 | 39 |

Kernel tactic failures (a row, not skipped): sched_000, sched_002, sched_006, sched_009, sched_010, sched_021, sched_022, sched_023, sched_024, sched_025.

Total rows with a kernel outcome: 77 checked, 10 refused, 0 crashed, 63 not run.

Stopping point: **wall-clock deadline reached at schedule_reordering index 026 (continuation to 2026-12-12T08:20Z); 199s remained, below the 240s reserve**.

Standard `madd` digest after the continuation:

```
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  169177 B
```

`git --no-optional-locks status --short`:

```
M TODO.md
 M research/experiments/xcii464/generate_variants.py
?? research/experiments/xcii533/
?? research/receipts/xcii533-heldout-seed.md
```

Boundary: still **same-algorithm mutations** (register permutation, independence-checked schedule reordering, dead-flag-guarded substitution), not
blind synthesis. `status=checked hyp=0 frees=0 axiom_mask=1,2,3` proves the
mutated object's own statement; strict admission remains a separate identity gate
(`ConclusionMismatch`/`ObjectMismatch`). The schedule tactic failures are a
held-out robustness gap, recorded as `refused`, not hidden.

---

## 8. Correction (2026-12-12, T11.92.2/.4/.5/.13) — supersedes the top line and §3 counts

This section is **appended**; it does not rewrite the earlier text. It corrects
the receipt's top-line and §3 status in light of §7 and the verdict-transfer
reconciliation.

**(a) Superseded counts.** The top line "**29 of 150** held-out variants carry a
`status=checked` kernel verdict line" and §3's counts (12 register + 6 schedule +
11 substitution = 29 checked, plus 5 schedule failures) are **superseded** by §7.
The current outcomes are:

| outcome | rows |
| --- | --- |
| checked (`status=checked`, `hyp=0`, `frees=0`, mask `1,2,3`) | **77** |
| tactic failures (`===TACTIC EXCEPTION===`, no verdict) | **10** |
| not run (wall-clock stop) | **63** |
| total | 150 |

§3's five schedule failures (000, 002, 006, 009, 010) are a subset of §7's ten
schedule tactic failures (000, 002, 006, 009, 010, 021, 022, 023, 024, 025). The
§3 per-variant table and its "29" are historical, not current.

**(b) Successes on new objects.** 62 of the 77 checked successes are on object
`sha256` digests that do **not** appear in the XCII.464 variant population. The
remaining 15 (9 schedule + 6 substitution) reuse an XCII.464 object digest. The
held-out character of the checked set therefore rests on 62 genuinely new
objects, not on the shared answer digest.

**(c) Per-operator rates, exactly (over attempted rows).**

| operator | attempted | checked | rate | note |
| --- | --- | --- | --- | --- |
| register_permutation | 50 | 50 | **50/50 (100%)** | complete |
| schedule_reordering | 26 | 16 | **16/26 (61.5%)** | 10 attempted rows are tactic failures; 24 not run |
| instruction_substitution | 11 | 11 | **11/11 (100%)** | **provisional** until the remaining 39 rows (011–049) run |

### Correction to the XCII.464 "checked" claim

The XCII.464 development population is **not** 150/150 checked. Only **123** of
its 150 rows have a real per-variant verdict (register 50, schedule 23,
substitution 50). The 27 schedule rows whose answer digest equals the standard
answer `ac6c4c0ed89f…` are `emitted-unchecked (transferred)`: they carry no
per-variant `===VERDICT===` line, so the old `checked` status was inferred from
the shared answer digest, which is not executable-specific verification.
See `research/experiments/xcii533/verdict-reconciliation.md` and
`research/experiments/xcii464/variant-manifest-errata.md`.

### Citation list for the next pass (not mass-edited here)

Places that still state the old 150/150 or 50/50 schedule checked claim:

- `README.md:152` (also 150–152) — schedule **50/50 are kernel-checked**,
  explicitly "the 27 `ac6c4c0e…` baseline plus 23 recovered".
- `README.md:159` — "**All 150 variants** (50 register + 50 schedule + 50
  substitution) are kernel-checked."
- `research/receipts/xcii506-final-evidence-state.md:101` — heading "Post-XCII.521
  regeneration (all 150 variants checked)".
- `research/receipts/xcii506-final-evidence-state.md:113` — "The variant
  population is now **150/150 kernel-checked**".
- `research/receipts/xcii516-conditional-epilogue.md:265` — "**Schedule coverage:
  50/50 checked** (was 41/50)."

`research/axis-a/sealed-report.md` contains no 150/150 or 50/50 schedule claim:
its `checked_theorem=false` entries concern the sealed populations, not the
variant population. The 150-variant `DIFFS: 0` sweeps in XCII.522/524/525 are
answer-emission identity checks, not kernel-status claims. The instruction-
substitution "50/50 checked" lines (`xcii521-pointer-facts.md:7,239,317`) are
backed by per-variant verdict transcripts and are not implicated in this
schedule answer-digest transfer.

---

## 9. Pre-run freeze and completion (T11.92.1 + T11.92.3, 2026-12-12)

The remainder of the held-out sweep ran only after a **pre-run freeze**.
`research/experiments/xcii533/freeze_run.py --write` recorded
`research/experiments/xcii533/sweep-freeze.json`; `run_sweep.py` verifies
it before the first variant and re-verifies it after the last, and
**refuses to start** when the file is missing or any recorded digest or
git revision differs from the live tree. The refusal is covered by
`research/experiments/xcii533/test_freeze_refusal.py` (six cases: missing
file, emitter digest, `pass_close.rs` digest, git revision, a matching
freeze, and an end-to-end `run_sweep.py` refusal that exits 2). No source
was changed before or during the run and the emitter was not rebuilt.

Freeze file: `research/experiments/xcii533/sweep-freeze.json`

| field | frozen value |
| --- | --- |
| `target/debug/emit_x86` sha256 | `a81d2bd182abd917c851c2bebcc41247481359a42b6c2cc783979cc10c790812` |
| `src/tools/arith_derive/pass_close.rs` sha256 | `627134d201aa618894e4682ccdb4669f9381f0d946087441e95339528d62637a` |
| git revision | `12db16a8a9d46ac81c4b783871befe2e67310c11` |
| seeds | register 5331, schedule 5332, substitution 5333 |
| manifest path | `research/experiments/xcii533/variant-manifest.json` |

Freeze digests re-checked against the live tree after the run:

| key | frozen | live | match |
| --- | --- | --- | --- |
| `emitter_sha256` | `a81d2bd182abd917c851c2bebcc41247481359a42b6c2cc783979cc10c790812` | `a81d2bd182abd917c851c2bebcc41247481359a42b6c2cc783979cc10c790812` | yes |
| `pass_close_sha256` | `627134d201aa618894e4682ccdb4669f9381f0d946087441e95339528d62637a` | `627134d201aa618894e4682ccdb4669f9381f0d946087441e95339528d62637a` | yes |
| `git_revision` | `12db16a8a9d46ac81c4b783871befe2e67310c11` | `12db16a8a9d46ac81c4b783871befe2e67310c11` | yes |

The freeze is unchanged before and after: the remaining rows were run
against exactly one emitter and one source revision.

Completed counts by operator (from `variant-manifest.json`):

| operator | total | attempted | checked | refused | crashed | not run |
| --- | --- | --- | --- | --- | --- | --- |
| register_permutation | 50 | 50 | 50 | 0 | 0 | 0 |
| schedule_reordering | 50 | 50 | 25 | 25 | 0 | 0 |
| instruction_substitution | 50 | 50 | 50 | 0 | 0 | 0 |
| **all** | **150** | **150** | **125** | **25** | **0** | **0** |

**Remaining not-run: 0** (asserted; 0 as required).

Remaining not-run indices:

| operator | remaining not-run indices | count |
| --- | --- | --- |
| register_permutation | none | 0 |
| schedule_reordering | none | 0 |
| instruction_substitution | none | 0 |

Exact rates (checked / attempted; attempted = checked + refused + crashed):

| operator | attempted | checked | rate |
| --- | --- | --- | --- |
| register_permutation | 50 | 50 | **50/50 (100.0%)** |
| schedule_reordering | 50 | 25 | **25/50 (50.0%)** |
| instruction_substitution | 50 | 50 | **50/50 (100.0%)** |
| **all attempted** | **150** | **125** | **125/150 (83.3%)** |

Kernel tactic failures (recorded as rows, not retried): sched_000, sched_002, sched_006, sched_009, sched_010, sched_021, sched_022, sched_023, sched_024, sched_025, sched_026, sched_027, sched_028, sched_029, sched_030, sched_031, sched_032, sched_033, sched_037, sched_038, sched_039, sched_042, sched_043, sched_044, sched_045.

Stopping point: **completed all 150 variants**.

Resource record before this continuation:

```
$ date -u +%s; date -u; free -g; df -h /mnt/1tb_kingston/Tekmerion; git rev-parse HEAD   # before T11.92.1 continuation
1797068621
Sat 12 Dec 09:43:41 UTC 2026
               total        used        free      shared  buff/cache   available
Mem:             125          23          90           0          11         101
Swap:            125          22         102
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme1n1p1  1.3T  1.2T   68G  95% /mnt/1tb_kingston
12db16a8a9d46ac81c4b783871befe2e67310c11
```

`git --no-optional-locks status --short` after the run:

```
M research/experiments/xcii533/finalize_sweep.py
 M research/experiments/xcii533/run_sweep.py
 M research/experiments/xcii533/variant-manifest.json
?? research/experiments/xcii533/append_receipt_s9.py
?? research/experiments/xcii533/freeze_run.py
?? research/experiments/xcii533/sweep-freeze.json
?? research/experiments/xcii533/test_freeze_refusal.py
```

Nothing was committed or pushed. The schedule tactic failures remain a
held-out robustness gap recorded as `refused`; the substitution rows are
no longer provisional and the schedule rows are no longer partially run.

## Correction (T11.93.2): XCII.533 is a two-phase blend

The single identity previously recorded for this run was wrong: the freeze file
was written before the final 63 checks, and three source changes landed between
the phases — typed induction routing (XCII.537, commit
`9576562c02391c2bee78f67dc970ecd2121360aa`), typed reaching definitions
(XCII.538, commit `b28009d47408ba914d927337dd01c6993af5675c`) and the inline
cmadd terminal (XCII.541, commit
`391993375894ddf6695a2729e0ed10310e2b38c7`) — so phase 1 (old emitter
`1f7170b5…`, `pass_close.rs` `27ffd799…`) and phase 2 (frozen emitter
`a81d2bd1…`, `pass_close.rs` `627134d2…`) have different `experiment_id`s
(phase 1 `267add983679315659d65e479988ea33a4b81f5dec8acc3bc14f3522c23d4e54`,
phase 2 `58b6ed37b53aea3d2b2bf76f7bb584fbc89c7b78937ca0ac6c332ebfe524867b`).
Phase 1 covered register 000–049, schedule 000–025 and substitution 000–010
(87 attempted: 77 checked + 10 failed); phase 2 covered schedule 026–049 and
substitution 011–049 (63 attempted: 48 checked + 15 failed). The reported
**125/150 is therefore a blend**; the single-engine number must come from a
fresh sweep of the seeds, not from this run.

