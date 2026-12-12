# XCII.548 — single-engine held-out run for x86 `bignum_madd` (T11.93.1)

Task: T11.93.1. Repository: `/mnt/1tb_kingston/Tekmerion`. Branch: `staging`
(not switched, not committed, not pushed). Date: 2026-12-12.

**Result up front.** One experiment identity (`03ce66dc…`) covers the whole run.
The combined population is **148** new objects (register 50, schedule 50,
substitution 48), not 150 — the instruction-substitution safe-candidate space is
exhausted (see §6). Within the 150-minute window **68 variants were attempted**
(schedule 000–049, substitution 000–017), of which **47 carry a kernel
`===VERDICT=== status=checked`** and 21 are kernel tactic failures; the remaining
80 were not reached and carry `kernel_status = "not-run"` with the exact stopping
point. The freeze is byte-identical before and after the run (`--check` rc=0 at
both ends). This is the single-engine held-out number; coverage is unchanged
(same-algorithm mutation set, generated-query spec-layout adaptation, standard
close — not blind synthesis).

---

## 0. Experiment identity and freeze

`experiment_id = 03ce66dc32bc6921e68e44591a9c9022c03ebba3f40b8fb5a9cf69a0063166a1`

Freeze: `research/experiments/xcii548/sweep-freeze.json`
(sha256 `12feb2b2e2c3549e897978ab205374bae57d28cbf95cb81abb03d3bc92a39fb2`).

```
$ python3 research/experiments/xcii548/freeze_run.py --write
wrote freeze: {"experiment_id": "03ce66dc32bc6921e68e44591a9c9022c03ebba3f40b8fb5a9cf69a0063166a1"}

$ python3 research/experiments/xcii548/freeze_run.py --check
freeze matches experiment_id=03ce66dc32bc6921e68e44591a9c9022c03ebba3f40b8fb5a9cf69a0063166a1
rc=0
```

Identity leaves (bound to the frozen engine, not rebuilt):

| field | value |
|---|---|
| emitter_sha256 | `4ea1f9fe4f4a9e37e5aa8e49fabc82438904e33ef8b7f1ea382315b980f573f5` |
| pass_close_sha256 | `627134d201aa618894e4682ccdb4669f9381f0d946087441e95339528d62637a` |
| git_revision | `1ce08bc49c9fc2d8345cf08f3272b058809da6ce` |
| generator_sha256 | `d669fb60bf9428cf07acecfa1b0153c61da48a85c1a015dfed4ee27e91577d27` |
| population_manifest_sha256 | `ef60ddd95455636d89ae74dfa4598ceb262fe151f5aa1e60f216cef45f54be2d` |
| seeds | register `5334`, schedule `5335`, substitution `5336` |
| budgets | cap `3G`, timeout `900` |
| kernel · HOL entry | `.bench/hol-light-stamp3/hol.sh`, `.bench/hol-light-stamp3/hol_lib.cmxa` |
| kernel · library | `.bench/xcii34/gen/x25_prelude_x86.{cmx,ml}`, `.bench/xcii34/gen/x25_defs.{cmx,ml}` |
| configuration | every declared `TEKMERION_*` unset (`null`) |

The population manifest (combined) is
`research/experiments/xcii548/generator-manifest.json`
(sha256 `ef60ddd9…`, the value above). It records all 148 variants and the three
seeds; `--check` cross-checks the seeds against it.

---

## 1. Resource record

```
$ free -g; df -h /mnt/1tb_kingston   # before the sweep
               total        used        free      shared  buff/cache   available
Mem:             125          16          98           0          11         108
Swap:            125          25          99
/dev/nvme1n1p1  1.3T  1.2T   63G  96% /mnt/1tb_kingston

$ free -g; df -h /mnt/1tb_kingston   # after the sweep
               total        used        free      shared  buff/cache   available
Mem:             125          16          96           0          13         109
Swap:            125          26          98
/dev/nvme1n1p1  1.3T  1.2T   61G  96% /mnt/1tb_kingston
```

Gate: ≥ 30 GiB available and ≥ 5 GB free held throughout. Every kernel run was
one process at a time through `tools/cap.sh --timeout 900 3G --` and the inner
`sealed_capture.sh --cap 3G --timeout 900`; a single HOL process, `-j1`
sequential. `.bench/` is git-ignored. Nothing was committed or pushed.

---

## 2. Population generation (deduplicating, emission only)

```
$ python3 research/experiments/xcii548/run_generation.py
register_permutation       new=50 repeated=0  assembled=50 requested=50
schedule_reordering        new=50 repeated=23 assembled=50 requested=50
instruction_substitution   new=48 repeated=79 assembled=48 requested=50
total new objects: 148
generator-manifest=research/experiments/xcii548/generator-manifest.json
```

The dedupe set is every `object_sha256` recorded in any prior manifest under
`research/experiments/xcii464/`, `xcii533/` and `xcii534/` (9 files, **314**
distinct object digests), plus every object earlier in this run. A generated
object whose digest is already recorded is counted and skipped, never re-emitted.

| operator | requested | new | repeated | assembled |
|---|---|---|---|---|
| register_permutation | 50 | **50** | 0 | 50 |
| schedule_reordering | 50 | **50** | 23 | 50 |
| instruction_substitution | 50 | **48** | 79 | 48 |

All 148 variants carry distinct object digests; none collides with the 314
prior digests.

---

## 3. Sweep order and freeze enforcement

Check order was fixed: **schedule 5335 → substitution 5336 → register 5334**
(`--order operator-prefix`).

```
$ setsid nohup python3 research/experiments/xcii548/run_sweep.py \
    --deadline-epoch 1797100117 --timebox 150min --order operator-prefix > … &
sweep: freeze ok emitter=4ea1f9fe4f4a… pass_close=627134d201aa… \
       rev=1ce08bc49c9f experiment_id=03ce66dc32bc6921e68e44591a9c9022c03ebba3f40b8fb5a9cf69a0063166a1
sweep: 148 variants, 0 already recorded, deadline in 8937s
…
stop: wall-clock deadline reached at instruction_substitution index 018 (150min); \
      182s remained, below the 240s reserve
manifest: research/experiments/xcii548/variant-manifest.json
freeze: unchanged after run
```

`run_sweep.py` refuses to start unless the freeze matches the live tree, and
re-checks it after the last variant. Both checks passed.

---

## 4. Per-operator results

`variant-manifest.json` (148 rows) binds every row to `experiment_id` and the
object digest. For each checked row `verdict_object_sha256 == object_sha256`
(0 binding mismatches) and the verbatim `===VERDICT===` line is stored.

| operator | population | attempted | checked | failed (tactic) | crashed | not-run |
|---|---|---|---|---|---|---|
| schedule_reordering | 50 | 50 | **29** | 21 | 0 | 0 |
| instruction_substitution | 48 | 18 | **18** | 0 | 0 | 30 |
| register_permutation | 50 | 0 | **0** | 0 | 0 | 50 |
| **total** | **148** | **68** | **47** | **21** | **0** | **80** |

Rates (receipted, not tuned):

- schedule checked / attempted = `29 / 50 = 58.0%`; failed / attempted = `21 / 50 = 42.0%`.
- substitution checked / attempted = `18 / 18 = 100%` (of the 18 attempted).
- overall checked / attempted = `47 / 68 = 69.1%`.
- overall checked / population = `47 / 148 = 31.8%`.
- crashes: **0**. not-run: **80** (`substitution 018–047`, `register 000–049`).

Checked rows are the kernel's own verdict:

```
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT \
  conclusion_sha256=… hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=…
```

Every checked row has `hyp=0`, `frees=0`, `axiom_mask=1,2,3` (standard
`bignum_madd` close). Sample checked substitution row: index 000, object
`aad0b60ddbb26461…`, conclusion `b3c213621e2b…`.

> Note on `admission_class`. The outer adjudicator's `expected_object_sha256` /
> expected conclusion are bound to the original object. Each mutated object
> therefore reports `Rejection: ObjectMismatch` (schedule — layout unchanged but
> object digest differs) or `Rejection: ConclusionMismatch` (substitution — the
> layout change moves the conclusion digest). These are object/conclusion
> *identity* admission refusals (adjudicator rc=1, kernel rc=0), **not** proof
> failures. The `checked` column counts the kernel's `===VERDICT===
> status=checked`. This is the same pattern recorded for XCII.533 and XCII.534.

---

## 5. Freeze before / after

| | sha256 |
|---|---|
| before first variant | `12feb2b2e2c3549e897978ab205374bae57d28cbf95cb81abb03d3bc92a39fb2` |
| after last variant | `12feb2b2e2c3549e897978ab205374bae57d28cbf95cb81abb03d3bc92a39fb2` |

Identical; `freeze_run.py --check` returned `rc=0` at both ends and the final
sweep line was `freeze: unchanged after run`. The freeze was written once and
never re-written.

---

## 6. The substitution shortfall (148, not 150)

The instruction-substitution operator enumerates the `2^n − 1` masks over its
safe substitution sites. `bignum_madd` has **7** sites, so there are **127** safe
substitution candidates in total. Of these, **79** object digests are already
recorded in the prior populations (XCII.464 seed 4661 and XCII.533 seed 5333),
leaving exactly **48** new objects. Reaching 50 would require re-emitting a
digest that is already recorded, which the mandatory object-digest dedupe
forbids. The population is therefore 148 rows (register 50 + schedule 50 +
substitution 48); the two missing substitution objects do not exist without a
repeat. This is reported, not padded.

---

## 7. Boundary

- This is the **single-engine held-out number** under one identity
  (`03ce66dc…`): one emitter (`4ea1f9fe…`), one `pass_close.rs`
  (`627134d2…`), one revision (`1ce08bc4…`), one population
  (`ef60ddd9…`), three seeded operators, one kernel, one budget. It is not a
  blend of phases; the freeze binds every row.
- Coverage is unchanged from XCII.533/534: a **same-algorithm** mutation set
  (register permutation, independence-checked schedule reordering, dead-flag
  guarded substitution) checked against the sealed kernel with a generated-query
  spec-layout adaptation and the standard close. It is a generality/soundness
  measurement over the population, not a blind-synthesis pass@1.
- The clean prefix stops at substitution index 018 because the 150-minute
  wall-clock limit was reached (182 s remaining, below the 240 s reserve). The
  freeze still covers all 148 rows; a continuation should reuse this freeze
  unchanged (`run_sweep.py` skips rows already in `results.jsonl`).
- The three seeds `5334/5335/5336` are held out from the development seeds
  (XCII.464 `{464,4641,4661}` and the XCII.533 `{5331,5332,5333}`, XCII.534
  `{5334}`-schedule). No row from any of them is reused as development data.

---

## 8. git state

```
$ git --no-pager status --short
?? research/experiments/xcii548/
```

Only the new, untracked `research/experiments/xcii548/` directory appears;
`.bench/xcii548/` is git-ignored. No `src/`, `tools/`, `TODO.md`, `Cargo.*`, or
prior xcii464/533/534 file was modified. Nothing was committed or pushed; the
branch remains `staging`.

---

## Drift notice (orchestrator, 2026-12-12) — the continuation ran across commits

The first phase (schedule 000–049, substitution 000–017) completed under the frozen revision
`1ce08bc4…`. The continuation process then kept running after the task was cancelled, while two
commits landed (`d49d9a4` reproducible build, `c7b0d0d` answer versioning). It was stopped by the
orchestrator at substitution 048 / register 026.

Therefore:

* **Pre-drift and usable:** schedule_reordering **29/50 checked, 21 tactic failures**;
  substitution 000–017 **18/18 checked**. These are the single-engine rows cited as XCII.548.
* **Post-drift and not usable as a frozen measurement:** substitution 018–047 (30 checked) and
  register 000–026 (21 checked, 29 not run). They are retained as diagnostic evidence only; they are
  not counted in any rate.

The freeze was never re-written during the run. The drift is recorded here rather than repaired by
back-dating a freeze.
