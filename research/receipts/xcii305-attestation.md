# XCII.305 — judge attestation for the reduced `Empty` answers

## 1. What this is

XCII.304 §7.1 lists **54** `Empty`-selection tasks that XCII.302 did not reach
before its wall timeout. Those tasks already default to the reduced, dependency-
addressed answer and had passed the syntactic check, but had **no judge
attestation**. This receipt runs the official evaluator over exactly those 54
answers and records every verdict.

**Scope — what this is and is not.** This is a *correctness attestation of the
already-default reduced artifacts*. It is **not** a coverage change: these 54
tasks were already accepted and already default to these answers. No default
answer, golden, coverage row, or frozen manifest was modified. The verdicts
below attest that the new artifacts pass the official evaluator.

## 2. Provenance

- Source list: `research/receipts/xcii304-structural-dependency-default.md` §7.1 (54 ids).
- Eval stamp: `eval-20261207_125518`.
- Emitters: `target/release/emit` (arm), `target/release/emit_x86` (x86),
  invoked as `--task <task> --mode answer --out <f>`.
- Environment: `TEKMERION_DEPENDENCY_ASSEMBLY` **unset**, so the current
  default (structural dependency-addressed) answer is emitted.
- Two task ids contain the always-present held-out marker `25519`
  (`arm.bignum_double_p25519`, `arm.bignum_sub_p25519`). The emitter refuses
  those ids under the plain default guard, exactly as XCII.304's re-emission
  did (`research/axis-a/heldout-reemission.json`). They were re-emitted with
  the sanctioned `--spent --spent-manifest` path — the env flag stays unset, so
  the answer is still the current default. Manifests used:
  `research/protocols/xcii1-arm-doubling-spent.json` and
  `research/receipts/spent-r4-arm.json`.

## 3. Memory / cap lines (verbatim)

`free -g` before the evaluator (available 61 GB ≥ 36 GB required):

```
               total        used        free      shared  buff/cache   available
Mem:             125          64          54           0           8          61
Swap:            125          62          62
```

Syntactic-check / combine step (`tools/cap.sh --timeout 1800 12G`):

```
cap.sh: group=3730690 rc=0 sampled_group_peak_rss_kb=324704 max_process_vmhwm_kb=182916
```

Official evaluator (`tools/cap.sh --timeout 3600 12G -- bash run-answers.sh <stamp> 1`),
one process at a time, parallelism 1:

```
cap.sh: group=3735258 rc=0 sampled_group_peak_rss_kb=980472 max_process_vmhwm_kb=919064
```

The evaluator finished well inside the 3600 s wall; it was **not** capped and
**not** timed out. Peak group RSS (~0.98 GB) is far below the 12 G cap.

## 4. Emit summary

All 54 tasks emitted with rc=0 and non-zero output; answer bytes range
369–181554 (sum 801528). Every answer was placed at
`/tmp/attest/judge/<task>/answer.txt`. The per-task `bytes` and `sha256` are in
`research/axis-a/dependency-attestation.json`.

## 5. Syntactic check

`combine-answer-and-setup.py /tmp/attest/judge 1` produced
`eval-20261207_125518` and reported **54 PASSED, 0 FAILED**. No task was
removed as `syntactic-refused`.

## 6. Verdicts

Every `.judge.txt` was checked with `od -c`; all 54 are exactly `O K`
(two bytes `4f 4b`, no trailing newline). Per-task verdicts:

| # | task | bytes | verdict |
|---|------|-------|---------|
| 1 | `arm.bignum_cld.BIGNUM_CLD_CORRECT` | 7085 | OK |
| 2 | `arm.bignum_clz.BIGNUM_CLZ_CORRECT` | 7815 | OK |
| 3 | `arm.bignum_ctz.BIGNUM_CTZ_CORRECT` | 5159 | OK |
| 4 | `arm.bignum_digitsize.BIGNUM_DIGITSIZE_CORRECT` | 6888 | OK |
| 5 | `arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT` | 178765 | OK |
| 6 | `arm.bignum_eq.BIGNUM_EQ_CORRECT` | 9207 | OK |
| 7 | `arm.bignum_ge.BIGNUM_GE_CORRECT` | 12811 | OK |
| 8 | `arm.bignum_gt.BIGNUM_GT_CORRECT` | 12811 | OK |
| 9 | `arm.bignum_le.BIGNUM_LE_CORRECT` | 12811 | OK |
| 10 | `arm.bignum_littleendian_4.BIGNUM_FROMLEBYTES_4_CORRECT` | 709 | OK |
| 11 | `arm.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT` | 691 | OK |
| 12 | `arm.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT` | 713 | OK |
| 13 | `arm.bignum_mod_p256_4.BIGNUM_MOD_P256_4_CORRECT` | 34367 | OK |
| 14 | `arm.bignum_mux.BIGNUM_MUX_CORRECT` | 3287 | OK |
| 15 | `arm.bignum_mux_4.BIGNUM_MUX_4_CORRECT` | 848 | OK |
| 16 | `arm.bignum_mux_6.BIGNUM_MUX_6_CORRECT` | 848 | OK |
| 17 | `arm.bignum_nonzero.BIGNUM_NONZERO_CORRECT` | 1666 | OK |
| 18 | `arm.bignum_nonzero_4.BIGNUM_NONZERO_4_CORRECT` | 704 | OK |
| 19 | `arm.bignum_nonzero_6.BIGNUM_NONZERO_6_CORRECT` | 705 | OK |
| 20 | `arm.bignum_of_word.BIGNUM_OF_WORD_CORRECT` | 3670 | OK |
| 21 | `arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT` | 10444 | OK |
| 22 | `arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT` | 50215 | OK |
| 23 | `arm.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT` | 33141 | OK |
| 24 | `arm.bignum_sub.BIGNUM_SUB_CORRECT` | 29988 | OK |
| 25 | `arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT` | 181554 | OK |
| 26 | `arm.word_max.WORD_MAX_CORRECT` | 369 | OK |
| 27 | `x86.bignum_bitsize.BIGNUM_BITSIZE_CORRECT` | 7505 | OK |
| 28 | `x86.bignum_clz.BIGNUM_CLZ_CORRECT` | 8034 | OK |
| 29 | `x86.bignum_copy.BIGNUM_COPY_CORRECT` | 5067 | OK |
| 30 | `x86.bignum_digitsize.BIGNUM_DIGITSIZE_CORRECT` | 6766 | OK |
| 31 | `x86.bignum_even.BIGNUM_EVEN_CORRECT` | 912 | OK |
| 32 | `x86.bignum_fromlebytes_p521.BIGNUM_FROMLEBYTES_P521_CORRECT` | 1387 | OK |
| 33 | `x86.bignum_ge.BIGNUM_GE_CORRECT` | 14303 | OK |
| 34 | `x86.bignum_ge.BIGNUM_GE_WINDOWS_CORRECT` | 14206 | OK |
| 35 | `x86.bignum_gt.BIGNUM_GT_CORRECT` | 14413 | OK |
| 36 | `x86.bignum_gt.BIGNUM_GT_WINDOWS_CORRECT` | 14316 | OK |
| 37 | `x86.bignum_iszero.BIGNUM_ISZERO_CORRECT` | 1773 | OK |
| 38 | `x86.bignum_le.BIGNUM_LE_CORRECT` | 14303 | OK |
| 39 | `x86.bignum_le.BIGNUM_LE_WINDOWS_CORRECT` | 14206 | OK |
| 40 | `x86.bignum_littleendian_4.BIGNUM_FROMLEBYTES_4_CORRECT` | 1177 | OK |
| 41 | `x86.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT` | 691 | OK |
| 42 | `x86.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT` | 713 | OK |
| 43 | `x86.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT` | 2457 | OK |
| 44 | `x86.bignum_mul_6_12_alt.BIGNUM_MUL_6_12_ALT_CORRECT` | 1527 | OK |
| 45 | `x86.bignum_mux_6.BIGNUM_MUX_6_CORRECT` | 848 | OK |
| 46 | `x86.bignum_nonzero.BIGNUM_NONZERO_CORRECT` | 1708 | OK |
| 47 | `x86.bignum_nonzero_4.BIGNUM_NONZERO_4_CORRECT` | 755 | OK |
| 48 | `x86.bignum_pow2.BIGNUM_POW2_CORRECT` | 3372 | OK |
| 49 | `x86.bignum_sqr_6_12.BIGNUM_SQR_6_12_CORRECT` | 1224 | OK |
| 50 | `x86.bignum_sqr_6_12_alt.BIGNUM_SQR_6_12_ALT_CORRECT` | 1298 | OK |
| 51 | `x86.bignum_sub.BIGNUM_SUB_CORRECT` | 29796 | OK |
| 52 | `x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT` | 30550 | OK |
| 53 | `x86.word_bytereverse.WORD_BYTEREVERSE_CORRECT` | 581 | OK |
| 54 | `x86.word_max.WORD_MAX_CORRECT` | 369 | OK |

## 7. Totals

| outcome | count |
|---------|-------|
| OK | 54 |
| fail | 0 |
| missing | 0 |
| syntactic-refused | 0 |
| **attempted** | **54** |

No failures and no missing tasks. No task was silently dropped.

## 8. The 54 task ids

```
arm.bignum_cld.BIGNUM_CLD_CORRECT
arm.bignum_clz.BIGNUM_CLZ_CORRECT
arm.bignum_ctz.BIGNUM_CTZ_CORRECT
arm.bignum_digitsize.BIGNUM_DIGITSIZE_CORRECT
arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT
arm.bignum_eq.BIGNUM_EQ_CORRECT
arm.bignum_ge.BIGNUM_GE_CORRECT
arm.bignum_gt.BIGNUM_GT_CORRECT
arm.bignum_le.BIGNUM_LE_CORRECT
arm.bignum_littleendian_4.BIGNUM_FROMLEBYTES_4_CORRECT
arm.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT
arm.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT
arm.bignum_mod_p256_4.BIGNUM_MOD_P256_4_CORRECT
arm.bignum_mux.BIGNUM_MUX_CORRECT
arm.bignum_mux_4.BIGNUM_MUX_4_CORRECT
arm.bignum_mux_6.BIGNUM_MUX_6_CORRECT
arm.bignum_nonzero.BIGNUM_NONZERO_CORRECT
arm.bignum_nonzero_4.BIGNUM_NONZERO_4_CORRECT
arm.bignum_nonzero_6.BIGNUM_NONZERO_6_CORRECT
arm.bignum_of_word.BIGNUM_OF_WORD_CORRECT
arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT
arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT
arm.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT
arm.bignum_sub.BIGNUM_SUB_CORRECT
arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT
arm.word_max.WORD_MAX_CORRECT
x86.bignum_bitsize.BIGNUM_BITSIZE_CORRECT
x86.bignum_clz.BIGNUM_CLZ_CORRECT
x86.bignum_copy.BIGNUM_COPY_CORRECT
x86.bignum_digitsize.BIGNUM_DIGITSIZE_CORRECT
x86.bignum_even.BIGNUM_EVEN_CORRECT
x86.bignum_fromlebytes_p521.BIGNUM_FROMLEBYTES_P521_CORRECT
x86.bignum_ge.BIGNUM_GE_CORRECT
x86.bignum_ge.BIGNUM_GE_WINDOWS_CORRECT
x86.bignum_gt.BIGNUM_GT_CORRECT
x86.bignum_gt.BIGNUM_GT_WINDOWS_CORRECT
x86.bignum_iszero.BIGNUM_ISZERO_CORRECT
x86.bignum_le.BIGNUM_LE_CORRECT
x86.bignum_le.BIGNUM_LE_WINDOWS_CORRECT
x86.bignum_littleendian_4.BIGNUM_FROMLEBYTES_4_CORRECT
x86.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT
x86.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT
x86.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT
x86.bignum_mul_6_12_alt.BIGNUM_MUL_6_12_ALT_CORRECT
x86.bignum_mux_6.BIGNUM_MUX_6_CORRECT
x86.bignum_nonzero.BIGNUM_NONZERO_CORRECT
x86.bignum_nonzero_4.BIGNUM_NONZERO_4_CORRECT
x86.bignum_pow2.BIGNUM_POW2_CORRECT
x86.bignum_sqr_6_12.BIGNUM_SQR_6_12_CORRECT
x86.bignum_sqr_6_12_alt.BIGNUM_SQR_6_12_ALT_CORRECT
x86.bignum_sub.BIGNUM_SUB_CORRECT
x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT
x86.word_bytereverse.WORD_BYTEREVERSE_CORRECT
x86.word_max.WORD_MAX_CORRECT
```

## 9. Artefacts

- `research/axis-a/dependency-attestation.json` — deterministic, sorted by task
  (`task`, `bytes`, `sha256`, `verdict`, `judge_bytes`).
- `research/receipts/xcii305-attestation.md` — this receipt.
- `.bench/eval-20261207_125518/` — git-ignored evaluator output, not committed.
- `/tmp/attest/` — scratch (answers, emit.tsv, logs, verdicts.csv), not committed.

