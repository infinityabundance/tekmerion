# XCII.26 — inference-profile provenance for the two de-ported closes

- **Date:** 2026-12-02
- **Branch:** `staging`, HEAD `0d6a667`
- **Tasks:** `arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` (de-ported in
  XCII.24), `arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT` (de-ported in XCII.23).
- **Purpose:** the contiguous-text detector cannot see a *renamed* port. The
  kernel's inference profile can: a renamed port performs essentially the human
  proof's primitive inferences, while a structural close derived through
  Tekmerion's own lemmas does not. This receipt measures the emitted answers and
  records the profiles in the provenance guard.

Nothing under `src/`, `Cargo.*`, the evaluator, or the held-out manifests was
changed. `VERBATIM_THRESHOLD` is still 15.

## 1. Scope, and why it is the same scope as the human baseline

The human baselines are `STAMP_INF_BODY` from
`research/receipts/t2-mul-human-baseline-inferences.md`: primitive inferences
from immediately after `needs "arm/proofs/base.ml"` to the end of the human proof
file, which includes the `_CORRECT` proof **and** the verbatim
`_SUBROUTINE_CORRECT` block. The shared HOL Light bootstrap is excluded.

For each emitted answer I built a proof file that is the upstream human proof
with **only** the `BIGNUM_<BASE>_CORRECT` tactic replaced by the generated
answer. The `needs` line, the object `define_assert_from_elf`, the
`ARM_MK_EXEC_RULE` setup and the `_SUBROUTINE_CORRECT` block are byte-identical
to upstream. The two `inference_count` marks are placed exactly as
`.bench/xcii3-sqr48/instrument_and_measure.sh` places them (whole-file mark on
line 1; body mark immediately after `needs`). Therefore `STAMP_INF_BODY` here is
the same text region, with the same setup and subroutine, as the human number.

Builder and runner are scratch (git-ignored) under `.bench/xcii26-inference/`:
`build_proof.py` and `measure.sh`. The generated answer's own inlined
certificate library is evaluated inside this region, so its cost is counted —
that is part of the generated route's cost, not a harness artefact.

## 2. Instrument and commands (verbatim)

Kernel: `.bench/hol-light-stamp2` (`inference_count` in `fusion.ml`); the same
stamped kernel and marks as the human baseline. `free -g` immediately before
each run was recorded by `measure.sh` (available 69–70 GB; disk 175 G free).

```
$ ./target/debug/emit --task arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT --mode answer --out .bench/xcii26-inference/mul.answer.txt
$ ./target/debug/emit --task arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT --mode answer --out .bench/xcii26-inference/sqr.answer.txt
```

SHA-256 of the emitted answers equals the audit entries exactly:

```
b6b40f58cb969e0b13ea9510f01165c3cff1f1a6412e89f0b7202fc9be8aaa3c  mul.answer.txt
963e8e89be0ea7f2f6de82d2540d40d78f0042e93ebc6b09ac5227415dc06f27  sqr.answer.txt
```

Each build (one at a time, `-j1`, capped):

```
$ bash .bench/xcii26-inference/measure.sh bignum_mul_4_8 BIGNUM_MUL_4_8_CORRECT .bench/xcii26-inference/mul.proof.ml mul-answer
$ bash .bench/xcii26-inference/measure.sh bignum_sqr_4_8 BIGNUM_SQR_4_8_CORRECT .bench/xcii26-inference/sqr.proof.ml sqr-answer
```

Inside `measure.sh` the build line is:

```
( cd .bench/dropin/arm && tools/cap.sh --timeout 1800 12G -- make -j1 HOLDIR=.bench/hol-light-stamp2 fastmul/<base>.correct )
```

The upstream proof is restored after each run and the restore is verified:
`grep -c "stamp_mark_\|STAMP_INFERENCES"` prints `0`.

## 3. Measurements (verbatim from the `.correct` files)

### 3.1 `arm.bignum_mul_4_8`

```
STAMP_INF_BEFORE 14976842
STAMP_INF_AFTER 80368355
STAMP_INFERENCES 65391513
STAMP_INF_BODY_BEFORE 67582008
STAMP_INF_BODY 12786347
Running time: 29.000000 sec, Start unixtime: 1796241482.000000, End unixtime: 1796241511.000000
```

```
cap.sh: group=2986502 rc=0 sampled_group_peak_rss_kb=1995172 max_process_vmhwm_kb=1904824
```

### 3.2 `arm.bignum_sqr_4_8`

```
STAMP_INF_BEFORE 14976842
STAMP_INF_AFTER 86740177
STAMP_INFERENCES 71763335
STAMP_INF_BODY_BEFORE 67582008
STAMP_INF_BODY 19158169
Running time: 31.000000 sec, Start unixtime: 1796241578.000000, End unixtime: 1796241609.000000
```

```
cap.sh: group=2989270 rc=0 sampled_group_peak_rss_kb=1991468 max_process_vmhwm_kb=1904252
```

## 4. Comparison and classification

Human values are from `t2-mul-human-baseline-inferences.md`. The ratio is
`generated / human` for the same `STAMP_INF_BODY` scope.

| task | human body | generated body | absolute Δ | ratio | classification |
|---|---:|---:|---:|---:|---|
| `arm.bignum_mul_4_8` | 11 550 253 | **12 786 347** | +1 236 094 | **1.107019** (+10.70%) | clearly different |
| `arm.bignum_sqr_4_8` | 8 360 396 | **19 158 169** | +10 797 773 | **2.291538** (+129.15%) | clearly different |

Whole-file deltas, shown only to make the scope explicit:

| task | human whole | generated whole | ratio |
|---|---:|---:|---:|
| `arm.bignum_mul_4_8` | 64 155 419 | 65 391 513 | 1.019267 (+1.93%) |
| `arm.bignum_sqr_4_8` | 60 965 562 | 71 763 335 | 1.177113 (+17.71%) |

The whole-file figure includes the shared ~52.6 M bootstrap, which dilutes the
difference; this is precisely why the body scope is the comparable one. Read as
body deltas, neither answer is near its human baseline: mul is +10.7% and sqr is
+129.2%, and both are **larger**, not smaller.

**What the difference consists of.** The generated body carries costs the human
proof does not: the answer inlines and *proves* the certificate library it uses
(`BRIDGE_UMULL32_LIFT`, `BRIDGE_WORD_SPLIT32`, `BRIDGE_KARATSUBA_PRODUCT`,
`BRIDGE_SIGN_MAGNITUDE_DIFF`, `BRIDGE_SIGN_REGISTER`, the `REAL_RING`
recombination identities, and a local `tekmerion_shl32_mod` law), and it closes
each block by an explicit per-goal congruence rather than the upstream staged
script. The human proof instead reuses its own inline block staging and
`SPEC_TAC` replays. The extra primitive inferences are the price of the
independently generated certificates, which is why the generated profile is
larger. `sqr` is much larger because its close expands a single global
congruence plus the inlined certificate set, whereas the human `sqr2` staging is
comparatively cheap in inference count.

**Classification rule.** `near-identical` is defined as within 5% of the human
body in either direction (the guard threshold below). Both tasks exceed 5%, so
both are `clearly different`. `mul` is the closer of the two at +10.7%; it is
still outside the bar and on the larger side.

## 5. Solver status (the receipts omitted it)

By inspection of the applied tail (the text from the last `(fun g ->`) and of
the executed `prove` calls it reaches, there is **no solver** in either proof:
no `CSAT_TAC`, `BRIDGE_CSAT_TAC`, `CSAT_PROVE`, `CSAT_REFUTE`, `LRAT`,
`cadical`, `MESON_TAC` or `METIS`.

Token counts in the applied body:

| token | mul | sqr |
|---|---:|---:|
| `CSAT_TAC` / `BRIDGE_CSAT_TAC` / `CSAT_PROVE` / `CSAT_REFUTE` / `LRAT` / `cadical` | 0 | 0 |
| `MESON_TAC` / `METIS` | 0 | 0 |
| `REAL_RING` | 1 | 0 |
| `ARITH_TAC` | 2 | 3 |
| `REAL_INTEGER_TAC` | 9 | 6 |
| `BOUNDER_TAC` | 20 | 6 |
| `TEKMERION_ARM_ACCSTEPS_TAC` (simulation, not a solver) | 8 | 1 |

The CSAT/LRAT machinery is present in the inlined library as unused
definitions; it is not on either route's executed path.

## 6. What could not be measured, stated plainly

**No per-phase breakdown.** The phase harness exists (`--mode phase` inserts
`csat_mark "<line> <class>"` boundaries and enables
`csat_mark_reader := inference_count`), and both phase answers were emitted.
They do **not** compile: the line-prefix injector prefixes `csat_mark ... THEN`
to every line of the tactic, including inside `let tekmerion_shl32_mod =
prove(<term>, <tactic>)`, which puts a tactic where a term is expected. Verbatim:

```
Error: The function prove has type
         Hol_lib.term * Hol_lib.tactic -> Hol_lib.thm
       It is applied to too many arguments
```

So only totals are available for these two answers. That is a limitation of the
phase transformer on answers that contain local `prove(...)` calls, not a
missing kernel capability.

**Scope caveat.** The comparison is same-scope (same text region, same setup and
subroutine), not same-text: the generated theorem's inlined certificate library
is legitimately part of its body cost. The human baseline does not carry that
library in its body. This is a real difference in derivation, not a measurement
mismatch.

## 7. Guard

`research/receipts/xcii22-provenance-audit.json` now carries an
`inference_profiles` object with both profiles and their classification, and
`tests/provenance_span.rs` has a hermetic test,
`structural_profiles_are_not_near_identical_to_the_human_baseline`, that fails if
any task labelled `structural` has a generated body within 5% of its human
baseline (strict: exactly 5% fails). A companion unit test exercises the
boundary and both directions. The figures above are produced by
`tools/provenance_figures.sh <task>`, which reads the JSON; the prose is
generated from that output, so the run lengths and profiles cannot drift.
