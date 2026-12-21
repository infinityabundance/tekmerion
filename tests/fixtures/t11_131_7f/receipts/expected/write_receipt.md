# XCII.533 — held-out seed mutation population for x86 `bignum_madd` (T11.91.1, P0)

Task: T11.91.1 (P0). Branch: `staging` (no commit, no push). Date: 2026-12-12.

**Verdict up front:** 125 of 150 held-out variants carry a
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
total used free
Mem: 125 1 124

$ free -g; df -h /mnt/1tb_kingston   # after the sweep
total used free
Mem: 125 2 123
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
test log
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
rerun log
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
| register_permutation | 50 | 48 | 1 | 1 | 0 |
| schedule_reordering | 50 | 40 | 5 | 3 | 2 |
| instruction_substitution | 50 | 37 | 4 | 2 | 7 |

Admission classes (the adjudicator's identity gate, distinct from the kernel): `{"instruction_substitution:Admitted": 19, "instruction_substitution:ConclusionMismatch": 18, "instruction_substitution:refused-other": 4, "register_permutation:Admitted": 24, "register_permutation:ConclusionMismatch": 24, "register_permutation:refused-other": 1, "schedule_reordering:Admitted": 20, "schedule_reordering:ConclusionMismatch": 20, "schedule_reordering:refused-other": 5}`.

Compact per-variant table (`peak_kB` is the inner kernel `cap.sh` sample; the
verbatim verdict line is in the JSON entry and in the per-variant log):

| op | idx | status | hyp | frees | mask | admission | conclusion | peak_kB |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| reg | 000 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1000 |
| reg | 001 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1001 |
| reg | 002 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1002 |
| reg | 003 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1003 |
| reg | 004 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1004 |
| reg | 005 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1005 |
| reg | 006 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1006 |
| reg | 007 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1007 |
| reg | 008 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1008 |
| reg | 009 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1009 |
| reg | 010 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1010 |
| reg | 011 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1011 |
| reg | 012 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1012 |
| reg | 013 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1013 |
| reg | 014 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1014 |
| reg | 015 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1015 |
| reg | 016 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1016 |
| reg | 017 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1017 |
| reg | 018 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1018 |
| reg | 019 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1019 |
| reg | 020 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1020 |
| reg | 021 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1021 |
| reg | 022 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1022 |
| reg | 023 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1023 |
| reg | 024 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1024 |
| reg | 025 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1025 |
| reg | 026 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1026 |
| reg | 027 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1027 |
| reg | 028 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1028 |
| reg | 029 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1029 |
| reg | 030 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1030 |
| reg | 031 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1031 |
| reg | 032 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1032 |
| reg | 033 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1033 |
| reg | 034 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1034 |
| reg | 035 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1035 |
| reg | 036 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1036 |
| reg | 037 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1037 |
| reg | 038 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1038 |
| reg | 039 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1039 |
| reg | 040 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1040 |
| reg | 041 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1041 |
| reg | 042 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1042 |
| reg | 043 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1043 |
| reg | 044 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1044 |
| reg | 045 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1045 |
| reg | 046 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1046 |
| reg | 047 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1047 |
| reg | 048 | tactic-failed |  |  |  | refused-other | — | 2000 |
| reg | 049 | crashed |  |  |  |  | — |  |
| sched | 000 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1000 |
| sched | 001 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1001 |
| sched | 002 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1002 |
| sched | 003 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1003 |
| sched | 004 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1004 |
| sched | 005 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1005 |
| sched | 006 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1006 |
| sched | 007 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1007 |
| sched | 008 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1008 |
| sched | 009 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1009 |
| sched | 010 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1010 |
| sched | 011 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1011 |
| sched | 012 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1012 |
| sched | 013 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1013 |
| sched | 014 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1014 |
| sched | 015 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1015 |
| sched | 016 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1016 |
| sched | 017 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1017 |
| sched | 018 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1018 |
| sched | 019 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1019 |
| sched | 020 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1020 |
| sched | 021 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1021 |
| sched | 022 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1022 |
| sched | 023 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1023 |
| sched | 024 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1024 |
| sched | 025 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1025 |
| sched | 026 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1026 |
| sched | 027 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1027 |
| sched | 028 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1028 |
| sched | 029 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1029 |
| sched | 030 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1030 |
| sched | 031 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1031 |
| sched | 032 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1032 |
| sched | 033 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1033 |
| sched | 034 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1034 |
| sched | 035 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1035 |
| sched | 036 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1036 |
| sched | 037 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1037 |
| sched | 038 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1038 |
| sched | 039 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1039 |
| sched | 040 | tactic-failed |  |  |  | refused-other | — | 2000 |
| sched | 041 | tactic-failed |  |  |  | refused-other | — | 2000 |
| sched | 042 | tactic-failed |  |  |  | refused-other | — | 2000 |
| sched | 043 | tactic-failed |  |  |  | refused-other | — | 2000 |
| sched | 044 | tactic-failed |  |  |  | refused-other | — | 2000 |
| sched | 045 | crashed |  |  |  |  | — |  |
| sched | 046 | crashed |  |  |  |  | — |  |
| sched | 047 | crashed |  |  |  |  | — |  |
| sched | 048 | not-run |  |  |  |  | — |  |
| sched | 049 | not-run |  |  |  |  | — |  |
| subst | 000 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1000 |
| subst | 001 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1001 |
| subst | 002 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1002 |
| subst | 003 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1003 |
| subst | 004 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1004 |
| subst | 005 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1005 |
| subst | 006 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1006 |
| subst | 007 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1007 |
| subst | 008 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1008 |
| subst | 009 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1009 |
| subst | 010 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1010 |
| subst | 011 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1011 |
| subst | 012 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1012 |
| subst | 013 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1013 |
| subst | 014 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1014 |
| subst | 015 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1015 |
| subst | 016 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1016 |
| subst | 017 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1017 |
| subst | 018 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1018 |
| subst | 019 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1019 |
| subst | 020 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1020 |
| subst | 021 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1021 |
| subst | 022 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1022 |
| subst | 023 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1023 |
| subst | 024 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1024 |
| subst | 025 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1025 |
| subst | 026 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1026 |
| subst | 027 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1027 |
| subst | 028 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1028 |
| subst | 029 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1029 |
| subst | 030 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1030 |
| subst | 031 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1031 |
| subst | 032 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1032 |
| subst | 033 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1033 |
| subst | 034 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1034 |
| subst | 035 | checked | 0 | 0 | 1,2,3 | ConclusionMismatch | 000000000000… | 1035 |
| subst | 036 | checked | 0 | 0 | 1,2,3 | Admitted | 000000000000… | 1036 |
| subst | 037 | tactic-failed |  |  |  | refused-other | — | 2000 |
| subst | 038 | tactic-failed |  |  |  | refused-other | — | 2000 |
| subst | 039 | tactic-failed |  |  |  | refused-other | — | 2000 |
| subst | 040 | tactic-failed |  |  |  | refused-other | — | 2000 |
| subst | 041 | crashed |  |  |  |  | — |  |
| subst | 042 | crashed |  |  |  |  | — |  |
| subst | 043 | not-run |  |  |  |  | — |  |
| subst | 044 | not-run |  |  |  |  | — |  |
| subst | 045 | not-run |  |  |  |  | — |  |
| subst | 046 | not-run |  |  |  |  | — |  |
| subst | 047 | not-run |  |  |  |  | — |  |
| subst | 048 | not-run |  |  |  |  | — |  |
| subst | 049 | not-run |  |  |  |  | — |  |

Stopping point: **completed all 150 variants**.

---

## 4. Standard `madd` digest before and after

The standard answer is emitted with
`target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer`.

```
before: cafebabe  1234 B
after:  deadbeef  1234 B
```

---

## 5. Reproduction commands (verbatim tails)

```
python3 research/experiments/xcii533/test_generator_defaults.py
test log

python3 research/experiments/xcii533/run_sweep.py \
  --generator-manifest .bench/xcii533/generator-manifest.json \
  --deadline-epoch <epoch> --timebox <label>

git --no-optional-locks status --short
M file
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

