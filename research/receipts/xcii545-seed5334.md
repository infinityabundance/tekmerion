# T11.92.9 + T11.92.12 — held-out seed 5334, deduplicated schedule_reordering sweep

**Date:** 2026-12-12
**Branch:** `staging` (no branch switch, no commit, no push)
**Experiment:** XCII.534
**Scope:** one honest held-out measurement on a fresh seed, with mandatory
object-digest deduplication and a pre-run freeze. `src/` was not changed and the
emitter was not rebuilt.

Every number below is derived from a file or command output in this repository;
the command that produces each is named. Nothing is hand-typed.

---

## 1. Resource check (before the run)

`free -g` (first command of the task):

```
              total        used        free      shared  buff/cache   available
Mem:             125          17          94           0          15         108
Swap:            125          20         105
```

`df -h /mnt/1tb_kingston/Tekmerion` → `66G` available. Available RAM (108 GiB) is
≥ 30 GiB and disk free is ≥ 5 GB. The generator ran under
`tools/cap.sh --timeout 2400 3G`; every kernel check ran under
`tools/cap.sh --timeout 900 3G`, one HOL process at a time.

---

## 2. Frozen inputs (before **and** after the run)

The freeze file is `research/experiments/xcii534/sweep-freeze.json`, written by
`research/experiments/xcii534/freeze_run.py --write` after the population was
generated and before the first variant. It was re-checked after the last variant.

| key | value |
|---|---|
| emitter `target/debug/emit_x86` sha256 | `143b2799197ffd784868dee8f00546384db7180cb30be18616773c55bbd1d478` |
| `src/tools/arith_derive/pass_close.rs` sha256 | `627134d201aa618894e4682ccdb4669f9381f0d946087441e95339528d62637a` |
| git revision (HEAD) | `4d8de54a8ddd7436f72d3cce2c1682aee0695adc` |
| population manifest | `research/experiments/xcii534/generator-manifest.json` sha256 `b151fc898ab44f48e71ce3b5228517ba5ca319610e754b36b6b408ce0762c595` |
| seed | `schedule_reordering = 5334` |

Reported by the sweep at start:

```
sweep: freeze ok emitter=143b2799197f… pass_close=627134d201aa… rev=4d8de54a8ddd
```

Reported at end, and independently re-run:

```
freeze: unchanged after run
freeze matches: {"emitter_sha256": "143b2799…", "git_revision": "4d8de54a…",
  "pass_close_sha256": "627134d2…",
  "population_manifest_sha256": "b151fc89…", "seeds": {"schedule_reordering": 5334}}
```

Both live digests are identical to the frozen values; the run is **not** void.
The standard x86 madd answer is also unchanged: the frozen-query baseline emitted
`ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` (169177 B),
read from `generator-manifest.json → baseline_original`.

> Note on `admission_class`: the adjudicator's `expected_object_sha256` is the
> **sealed original** object `2cd7c6ce…` (verified in the transcript), so every
> mutated object necessarily reports `Rejection: ObjectMismatch`. This is an
> object-identity admission refusal, not a proof failure; the kernel's own
> `===VERDICT=== status=checked` is what the `checked` column below counts. It is
> the same pattern recorded for XCII.533 (25 checked / 25 tactic-failed, all
> checked rows `ObjectMismatch`).

---

## 3. Deduplication (mandatory, object digests)

`research/experiments/xcii464/generate_variants.py` gained a `dedupe_digests`
parameter and a `load_object_digests()` helper. With the parameter absent the
historical XCII.464 behaviour is unchanged (defaults preserved). When it is
supplied, the held-out path hashes every generated object and skips any digest
already recorded or already seen in the run; a leak raises instead of emitting.
The run therefore cannot silently include a repeat.

Recorded digests used as the dedupe set (union = **263** distinct objects):

| source manifest | recorded object digests | sha256 |
|---|---:|---|
| `research/experiments/xcii464/variant-manifest.json` | 150 | `8663d2f9a01b84b9…` |
| `research/experiments/xcii464/variant-manifest-reconciled.json` | 150 | `a480a50c52ddb8c2…` |
| `research/experiments/xcii464/variant-manifest-superseded-xcii495.json` | 150 | `f7c3a44dfb48f567…` |
| `research/experiments/xcii533/variant-manifest.json` | 150 | `2205894fb38fe836…` |

Per-operator result for this population (from
`generator-manifest.json → operators.schedule_reordering.dedupe`):

| operator | new | repeated | known digests |
|---|---:|---:|---:|
| `schedule_reordering` | **50** | **20** | 263 |

The 20 repeats occurred among the first 70 candidates consumed (50 new + 20
repeated); the 100-candidate stream was not exhausted, so the target of 50 new
objects was met. All 50 emitted objects are distinct and **0** overlap the 263
recorded digests (verified by set intersection).

Generated population: `research/experiments/xcii534/generator-manifest.json`
(sha256 `b151fc898ab44f48e71ce3b5228517ba5ca319610e754b36b6b408ce0762c595`).
Per-variant kernel manifest: `research/experiments/xcii534/variant-manifest.json`
(sha256 `d105a20653919ce6aea56ea9ec2da8e4110703ddd28be7ce99e373c2acfc519f`).

---

## 4. Kernel sweep

Command (one variant at a time):

```
python3 research/experiments/xcii534/run_sweep.py \
  --deadline-epoch 1797091948 --max 50 --timebox "150 min from generation start"
```

Each variant ran as

```
tools/cap.sh --timeout 900 3G -- tools/sealed_capture.sh \
  --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
  --statement <generated query> --library-dir .bench/xcii34/gen \
  --object <variant .o> --answer <generated .answer> \
  --exec-ctor X86_MK_CORE_EXEC_RULE --cap 3G --timeout 900 --workdir …
```

Per-variant wall time was 123–129 s. Verbatim transcripts are under
`.bench/xcii534/logs/kernel_sched_<idx>.log`; each manifest row carries the
sha256 of its transcript (`transcript_sha256`).

**Stop condition:** all 50 attempted — `stop: completed all 50 variants`.

**Counts** (`variant-manifest.json → counts`):

| operator | total | checked | refused (tactic-failed) | crashed | not-run |
|---|---:|---:|---:|---:|---:|
| `schedule_reordering` | 50 | 14 | 36 | 0 | 0 |

**Honest rate:** `checked / attempted = 14 / 50 = 28.0%`.

The 36 non-checked variants reached the kernel but raised a tactic
(`admission_class=TacticException`, no `===VERDICT===` line) — the same
Exit/tactic failure mode seen on seed 5332, not an infrastructure crash. There
were no capped runs, no `no-verdict`, and no compile/link failures.

### Per-variant manifest (verdict line bound to object digest)

Each row's `verdict_line` embeds `status`, `hyp`, `frees`, `axiom_mask`,
`conclusion_sha256` and `object_sha256`; the manifest additionally records
`object_sha256`, `verdict_object_sha256`, `conclusion_sha256` and
`transcript_sha256`. For every checked row
`verdict_object_sha256 == object_sha256` (0 binding mismatches). All 14 checked
rows conclude with `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f`.

| idx | object sha256 (16) | status | hyp | frees | axiom_mask | conclusion sha256 (12) | transcript sha256 (12) |
|---:|---|---|---:|---:|---|---|---|---|
| 000 | `d54aae8ab059acdc` | checked | 0 | 0 | 1,2,3 | `00dd0e494676` | `12348c334a1b` |
| 001 | `f3b7f3b413dd74a7` | checked | 0 | 0 | 1,2,3 | `00dd0e494676` | `defc204bef09` |
| 002 | `55776bc2f09b6ac6` | checked | 0 | 0 | 1,2,3 | `00dd0e494676` | `55d12f9c6bca` |
| 003 | `2229b7f948a4c49c` | checked | 0 | 0 | 1,2,3 | `00dd0e494676` | `66734edef8df` |
| 004 | `75c68cf7e24694af` | checked | 0 | 0 | 1,2,3 | `00dd0e494676` | `65a4ebcce4bc` |
| 005 | `1c5c8b6c5f8f9ae9` | tactic-failed | — | — | — | — | `307a9317638d` |
| 006 | `adc687a28181eb9b` | tactic-failed | — | — | — | — | `a4b5baa36754` |
| 007 | `69c11c6849f23ba7` | tactic-failed | — | — | — | — | `0cdeb9694608` |
| 008 | `038fee890bcfeb77` | tactic-failed | — | — | — | — | `5fac530a9525` |
| 009 | `266d7484b2acde66` | checked | 0 | 0 | 1,2,3 | `00dd0e494676` | `983f6777be59` |
| 010 | `eefb1ea6d6da8611` | checked | 0 | 0 | 1,2,3 | `00dd0e494676` | `c593ef925048` |
| 011 | `0e7061948303929a` | tactic-failed | — | — | — | — | `f89d818ef65a` |
| 012 | `b2a2c41f4bac2fbb` | tactic-failed | — | — | — | — | `de0e005c3dac` |
| 013 | `b0615100fb6432ff` | tactic-failed | — | — | — | — | `53902c70abc8` |
| 014 | `d054ac5681bbb79c` | tactic-failed | — | — | — | — | `07d22df28888` |
| 015 | `d5c2e148c520c45b` | checked | 0 | 0 | 1,2,3 | `00dd0e494676` | `c0816fb96b8f` |
| 016 | `e9384c3ca7693789` | checked | 0 | 0 | 1,2,3 | `00dd0e494676` | `fe36c85e8fd4` |
| 017 | `9e6cb213ac1192d5` | checked | 0 | 0 | 1,2,3 | `00dd0e494676` | `981877d248a1` |
| 018 | `9504956be8564991` | tactic-failed | — | — | — | — | `077d14eea867` |
| 019 | `57098e9c893ebc32` | tactic-failed | — | — | — | — | `376ae2fd0cef` |
| 020 | `a997c2b4e04a8fdc` | tactic-failed | — | — | — | — | `0772df30fba9` |
| 021 | `c92b72b7e231957c` | tactic-failed | — | — | — | — | `9e139c92f5c3` |
| 022 | `e214ca8ae50283e9` | tactic-failed | — | — | — | — | `a2b218dda6d1` |
| 023 | `132a53f176d32983` | tactic-failed | — | — | — | — | `af435934c58f` |
| 024 | `254fb141bc103237` | tactic-failed | — | — | — | — | `ccbc61073cc9` |
| 025 | `3f704528d33e0cf7` | tactic-failed | — | — | — | — | `286f8ffb920f` |
| 026 | `19d65647e1c09f0a` | tactic-failed | — | — | — | — | `466b103dfa18` |
| 027 | `0768c0f05b43b3c6` | tactic-failed | — | — | — | — | `ff3aad49a054` |
| 028 | `8f3fb4c0430c45db` | tactic-failed | — | — | — | — | `7af9779c3e33` |
| 029 | `e40ade24c76182ba` | tactic-failed | — | — | — | — | `addf3cd518d6` |
| 030 | `ee10ebe0a08a80a4` | tactic-failed | — | — | — | — | `db8b3aacb5ae` |
| 031 | `672986c4e4dd61b8` | tactic-failed | — | — | — | — | `7f9a801192fd` |
| 032 | `fcfd557032c9d606` | tactic-failed | — | — | — | — | `8516e8ec722d` |
| 033 | `5e5f1d8a45a129c6` | tactic-failed | — | — | — | — | `83165743a2a1` |
| 034 | `5adfa64c82ec1bcb` | tactic-failed | — | — | — | — | `6f0b85851161` |
| 035 | `b467d7791c3ad378` | tactic-failed | — | — | — | — | `e336c26e8ace` |
| 036 | `2d775145998fb3a6` | tactic-failed | — | — | — | — | `0774c105a579` |
| 037 | `27885ea8442a7315` | tactic-failed | — | — | — | — | `3cd696b4c580` |
| 038 | `f54b76dc91b03287` | checked | 0 | 0 | 1,2,3 | `00dd0e494676` | `c022d87d4fbb` |
| 039 | `d715f0b48a9b719b` | checked | 0 | 0 | 1,2,3 | `00dd0e494676` | `781493e00afc` |
| 040 | `2ca810f43243b845` | tactic-failed | — | — | — | — | `32dcade090a2` |
| 041 | `377bf9cf50aeb750` | tactic-failed | — | — | — | — | `0dc1d043ac3a` |
| 042 | `c6207cd6a0eb3bf8` | tactic-failed | — | — | — | — | `dd9892db9fd4` |
| 043 | `0789a9c9a1af6c8c` | tactic-failed | — | — | — | — | `fbcaaa53cc5b` |
| 044 | `35109d3722d17d58` | tactic-failed | — | — | — | — | `9dede0a3928d` |
| 045 | `00397cf6e1e5b771` | tactic-failed | — | — | — | — | `7b8b9d772a05` |
| 046 | `ece72fdae687bed7` | tactic-failed | — | — | — | — | `20071c01396d` |
| 047 | `05f7052801d421fe` | checked | 0 | 0 | 1,2,3 | `00dd0e494676` | `d5e90f57ae85` |
| 048 | `8f66753ff2626f07` | checked | 0 | 0 | 1,2,3 | `00dd0e494676` | `8864f26b7167` |
| 049 | `0937fbcae459d939` | tactic-failed | — | — | — | — | `80ff1df7ee74` |

---

## 5. Boundary and next seed

Seed **5334 is now development-exposed** by this measurement and must not be used
to develop a fix. Any fix motivated by these 36 tactic failures must be developed
only where that is permitted and then measured on a **fresh** seed; the next
honest held-out number is **5335**. Seed 5332 remains a development seed.

No source, tool, `TODO.md`, `Cargo.*`, existing XCII.464/XCII.533 manifest or
transcript, `.bench/s2n-bignum/**/proofs/**`, `.bench/ml_files/**`, or
`proofs/**` was changed. The only edits are the dedupe parameter in
`research/experiments/xcii464/generate_variants.py` (defaults preserved) and the
new `research/experiments/xcii534/**` tree.

## 6. Repository state (not committed)

```
 M research/experiments/xcii464/generate_variants.py
?? research/experiments/xcii534/
?? research/receipts/xcii544-exit-generalisation.md   (pre-existing, not this task)
```

The `.bench/xcii534/**` artefacts and the namespaced variant objects under
`.bench/s2n-bignum/x86/generic/bignum_madd_xcii534_*.o` are git-ignored.

---

## Addendum — emitter binary digest vs the 5332 sweep (orchestrator, 2026-12-12)

The 5332 sweep froze `target/debug/emit_x86` at `a81d2bd1…`; this run froze the rebuilt binary at
`143b2799…`. The **source is identical**: `git diff 12db16a..HEAD -- src/` is empty, so no
construction change separates the two runs. The binary digest differs because the binary was
rebuilt after the reverted Exit-guard experiment and Cargo's output is not byte-reproducible across
incremental builds here. Each sweep's freeze records the binary that actually ran; the honest
comparison between 5332 (25/50) and 5334 (14/50) is therefore source-identical but not
binary-identical, and both numbers stand on their own frozen runs. This is a reproducibility
limitation to address at release time, not evidence of a construction difference.
