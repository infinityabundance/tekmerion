# SUB.1 — early borrow characterisation, bridge unchanged (probe)

- **Date:** 2026-11-28
- **Branch:** `staging`, HEAD `f96f22e`
- **Question:** Harrison proves `carry_s8 ⇔ m < n` after the first eight instructions and substitutes
  it. How much does that single fact buy on the generated `arm.bignum_sub_p25519` proof **with the
  existing bridge unchanged**?
- **Verdict:** it builds, passes, and is deterministic: **strict 4,138,534 → 3,970,612 (−167,922,
  −6.36 %)**; task-only **2,641,937 → 2,474,015**; ratio to human **2.0589× → 1.9280×**. The close
  bucket collapses, but the reference/aggregate/branch machinery still runs, so the SUB.0 lower bound
  (449,653) is **not** realised. This is a genuine, bounded positive for the fact and a clear signal
  that the structural path must also be replaced.

## 1. The edit (one line of the proof body)

Baseline reproduction: the stored `.bench/ix89/gen/arm_sub_p25519.plain.answer`
(sha256 `b61fe2eb…`) is reproduced byte-for-byte by

```
TEKMERION_ALG_CLOSE=arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT \
  ./target/release/emit --task … --mode phase --out … --spent --spent-manifest …
```

(the emitter has no `--mode plain`; the `ALG_CLOSE` route is what `run_gen.sh` measures). The only
edit is the simulation line:

```diff
- csat_mark "06 play" THEN TEKMERION_ARM_ACCSTEPS_TAC BIGNUM_SUB_P25519_EXEC [3;4;7;8;11;12;13;14] (1--17) THEN
+ csat_mark "06 play" THEN TEKMERION_ARM_ACCSTEPS_TAC BIGNUM_SUB_P25519_EXEC [3;4;7;8] (1--8) THEN
+ csat_mark "06a flag" THEN
+ SUBGOAL_THEN `carry_s8 <=> m < n` SUBST_ALL_TAC THENL
+  [MATCH_MP_TAC FLAG_FROM_CARRY_LT THEN EXISTS_TAC `256` THEN
+   MAP_EVERY EXPAND_TAC ["m"; "n"] THEN REWRITE_TAC[GSYM REAL_OF_NUM_ADD] THEN
+   REWRITE_TAC[GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW] THEN
+   ACCUMULATOR_ASSUM_LIST(MP_TAC o end_itlist CONJ o DECARRY_RULE) THEN
+   DISCH_THEN(fun th -> REWRITE_TAC[th]) THEN BOUNDER_TAC[];
+   ALL_TAC] THEN
+ csat_mark "06b postflag" THEN TEKMERION_ARM_ACCSTEPS_TAC BIGNUM_SUB_P25519_EXEC [11;12;13;14] (9--17) THEN
```

The accumulator classification is unchanged; the characterisation text is the human proof's own
(`tests/ix89/bodies/sub.tac`, instrumentation removed); no name adaptation was needed (`m`, `n`,
`carry_s8` already mean the same). The rest of the proof, including `BRIDGE_SUB_REF_ALG_TAC`, is
byte-identical. The two `06a/06b` marks are inference-neutral (the instrumented run matches the
uninstrumented 3,970,612 exactly).

## 2. Measured

| | baseline (SUB.0) | SUB.1 | Δ |
|---|---:|---:|---:|
| strict `STAMP_INFERENCES` | 4,138,534 | **3,970,612** | **−167,922** |
| task-only (strict − L7 1,496,597) | 2,641,937 | **2,474,015** | **−167,922 (−6.36 %)** |
| leaves | 24 (8/8/4/4) | **24 (8/8/4/4)** | unchanged |
| aggregate builds / cache hits | 8 / 50 | 8 / 50 | unchanged |
| ratio to human (task-only) | 2.0589× | **1.9280×** | −0.131× |

Three uninstrumented runs and one instrumented run all return **3,970,612**; `STATEMENT_OK
task=arm.bignum_sub_p25519 aconv=1 hyps=0 axioms=3`; cap never fired
(`sampled_group_peak_rss_kb` ≈ 1.98–2.08 GB); 29 s per build.

## 3. Where the 167,922 came from (reconciled, sum asserted)

| bucket | SUB.0 | SUB.1 | Δ |
|---|---:|---:|---:|
| simulation (now includes the characterisation) | 428,089 | 687,023 | **+258,934** |
| — of which borrow characterisation | — | 258,897 | +258,897 |
| per-leaf close | 832,726 | 275,100 | **−557,626** |
| per-leaf flattening / oracle input | 460,360 | 550,576 | +90,216 |
| group hoist fact setup | 87,188 | 102,224 | +15,036 |
| pre-split aggregate construction | 21,412 | 35,044 | +13,632 |
| wrapper canon/TO_WORD/NORM | 14,733 | 25,799 | +11,066 |
| branch setup (split + preamble) | 327,572 | 328,412 | +840 |
| carry certificate | 44,053 | 44,097 | +44 |
| library window | 1,497,979 | 1,498,278 | +299 |
| tail | 12,766 | 12,787 | +21 |
| reference reduction | 28,958 | 28,954 | −4 |
| inter-branch gaps | 4,562 | 4,182 | −380 |
| aggregate construction / facts | 75,352 / 0 | 75,352 / 0 | 0 / 0 |
| **total** | **4,138,534** | **3,970,612** | **−167,922** |

The six heavy closes fall from **799,679 to 254,251** on the same six leaves; twelve leaves switch to
`prop-kind=ac` closes at 197. But the characterisation costs **258,897**, flattening grows 90,216, and
the hoist/wrapper/aggregate path grows ~40 k — so the gross close saving (557,626) nets to 167,922.

## 4. Consistency with the SUB.0 bound

SUB.0 measured the four structural buckets absent from the human proof (reference reduction 28,958 +
wrapper 17,771 + aggregate construction 75,352 + branch setup 327,572) at **449,653**, and called that
a lower bound on what early characterisation removes **outright**. With the bridge unchanged none of
those stages is removed — they run verbatim — so the realised saving (167,922) is **below** the bound
by 281,731. That is not a contradiction; it confirms SUB.0's own caveat: the reference/aggregate/branch
region must also be **replaced**, not merely bypassed at the close.

## 5. What this establishes

1. The early borrow fact is **real and cheap to use**: −557,626 in the close bucket for +258,897 to
   state it, and the pathological full-`INT_ARITH` closes disappear.
2. The remaining cost is the *general path itself*: 24 leaves, 8 aggregate builds, the reference
   reduction and the flatten/antecedent machinery, all unchanged.
3. The next experiment must replace that path with a direct residue close, not tune it. The generated
   simulation is already 316,069 cheaper than the human's; a human-like final arithmetic (≈532,997)
   on the generated simulation gives a target near **0.96 M**, comfortably below 1,283,174.

## 6. Integrity

- `.bench/dropin/arm/proofs/bignum_sub_p25519.ml` restored (sha256 `bc54029e…`, matches backup).
- `tests/ix89/framework_check.sh hashes` → `UPSTREAM_UNCHANGED 1`.
- `git status --short` empty. Artefacts under `.bench/xxxvi-sub1/` (git-ignored).

## 7. One-line verdict

```
SUB.1 early borrow, bridge unchanged: 4,138,534 -> 3,970,612 (-167,922, -6.36%); task-only 2,474,015 (1.928x human). Close -557,626 (six heavy closes 799,679 -> 254,251); characterisation +258,897; flatten +90,216; structural path unchanged. SUB.0 lower bound not realised, as predicted; the general path must be replaced.
```
