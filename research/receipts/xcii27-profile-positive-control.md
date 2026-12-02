# XCII.27 — positive control: the inference profile against the 27 ported closes

- **Date:** 2026-12-02
- **Branch:** `staging`, HEAD `4919e50`, working tree clean at start.
- **Purpose:** calibrate the XCII.26 inference-profile instrument against a
  *positive control* — the 27 accepted tasks whose ledger `provenance` is
  `ported` — and replace the ratio-as-verdict guard with a recorded profile
  comparison. The contiguous-text detector stays the classifier.
- **No branching, commit or push.** Only the files listed in §11 were written.

## 1. Instrument

XCII.26 counted primitive inferences but not their kinds. This receipt adds a
measurement-only kernel, `.bench/hol-light-hist`: a byte copy of
`.bench/hol-light-stamp2` with `fusion.ml` instrumented to increment one counter
per primitive rule. `inference_count` is still incremented in exactly the same
places, so the total is unchanged.

```
REFL TRANS MK_COMB ABS BETA ASSUME EQ_MP DEDUCT_ANTISYM_RULE INST_TYPE INST
NEW_AXIOM NEW_BASIC_DEFINITION NEW_BASIC_TYPE_DEFINITION
```

The first ten are HOL Light's primitive inference rules. The last three are
definitional extensions; they are counted separately and are 0 or 1–4 per body.
`DISCH` is a derived rule, not a kernel primitive, so it is not a counter here.

Validation of the instrument: the two XCII.26 tasks reproduce the XCII.26
totals **exactly**, despite the added counters:

| task | XCII.26 `STAMP_INF_BODY` | this run |
|---|---:|---:|
| `arm.bignum_mul_4_8` human | 11 550 253 | **11 550 253** |
| `arm.bignum_mul_4_8` generated | 12 786 347 | **12 786 347** |
| `arm.bignum_sqr_4_8` human | 8 360 396 | **8 360 396** |
| `arm.bignum_sqr_4_8` generated | 19 158 169 | **19 158 169** |

The kernel was rebuilt once (`make hol_lib.cmxa`, capped at 12 G, rc=0); every
proof build afterwards ran through `tools/cap.sh`, one target at a time, `-j1`.

## 2. Scope and method

For each measured task there are **two** builds with the same kernel and the same
text region:

- **human:** the upstream s2n-bignum proof file, unchanged.
- **generated:** the same file with *only* the measured theorem's tactic replaced
  by the emitted answer (`emit`/`emit_x86 --mode answer`). The `needs` line, the
  object definition, `ARM_MK_EXEC_RULE`, the subroutine blocks and, for x86, the
  safety blocks are kept byte-identical.

Both files get a whole-file mark on line 1 and a body mark plus a rule snapshot
immediately after the first `needs` line. `STAMP_INF_BODY` is therefore the same
region as XCII.26: primitive inferences from just after `needs` to the end of
the file. For x86 files that include the subroutine and `SAFE` blocks, both
sides carry those blocks; only the selected theorem differs.

All 29 answers used here were emitted by the current `target/debug` binaries and
their SHA-256 matches the XCII.22 audit entry exactly (27 ported + the 2
de-ported tasks). Two ARM `p256k1` tasks are held-out markers in develop mode,
so a scratch, git-ignored *spent* allowance under `.bench/xcii27/` was used for
them; it lists only those two ids, both already accepted and published. It is
not an evaluator input.

Generic build command (scratch scripts under `.bench/xcii27/`, git-ignored):

```
$ python3 .bench/xcii27/build_proof.py human <arch> <base> <theorem> <out.ml>
$ python3 .bench/xcii27/build_proof.py gen   <arch> <base> <theorem> <answer> <out.ml>
$ ( cd .bench/dropin/<arch> && tools/cap.sh --timeout 3600 12G -- \
      opam exec --switch /mnt/1tb_kingston/Tekmerion/.bench/hol-light-hist -- \
      make -j1 HOLDIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-hist \
      <objdir>/<base>.correct )
```

The driver ran one build at a time and stored each `.correct` output. After the
run every touched live proof file was verified byte-identical to the pristine
`.bench/s2n-bignum/<arch>/proofs/<base>.ml`.

## 3. Measurements — 27 ported + 2 de-ported

The ratio is `generated_body / human_body`. `TV distance` is the total variation
`0.5 * L1` between the normalised histograms of the ten primitive rules.
`near @0.05` is the pre-stated shape tolerance (95 % common probability mass);
it is evidence, not a verdict.

| task | provenance | human body | generated body | ratio | TV distance | near @0.05 |
|---|---|---:|---:|---:|---:|---|
| `arm.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT` | ported | 33,957,487 | 35,574,414 | 1.047616 | 0.009971 | yes |
| `arm.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT` | ported | 33,957,487 | 35,530,842 | 1.046333 | 0.009726 | yes |
| `arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | ported | 121,004,195 | 122,752,172 | 1.014446 | 0.003538 | yes |
| `arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | ported | 121,004,195 | 122,549,789 | 1.012773 | 0.003119 | yes |
| `arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` | ported | 147,337,011 | 149,045,334 | 1.011595 | 0.003220 | yes |
| `arm.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT` | ported | 24,644,144 | 26,217,499 | 1.063843 | 0.013108 | yes |
| `arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | ported | 86,092,669 | 87,575,519 | 1.017224 | 0.004352 | yes |
| `arm.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` | ported | 74,432,389 | 76,148,280 | 1.023053 | 0.006387 | yes |
| `arm.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT` | ported | 84,333,675 | 86,016,798 | 1.019958 | 0.005263 | yes |
| `arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT` | ported | 14,050,233 | 15,723,616 | 1.119100 | 0.023808 | yes |
| `arm.bignum_mul_p521_alt.BIGNUM_MUL_P521_ALT_CORRECT` | ported | 163,871,159 | 165,682,003 | 1.011050 | 0.002893 | yes |
| `arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT` | ported | 10,118,488 | 11,791,871 | 1.165379 | 0.031179 | yes |
| `arm.bignum_sqr_p521_alt.BIGNUM_SQR_P521_ALT_CORRECT` | ported | 78,642,357 | 80,278,505 | 1.020805 | 0.005300 | yes |
| `x86.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT` | ported | 66,496,569 | 68,066,784 | 1.023613 | 0.004698 | yes |
| `x86.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT` | ported | 64,874,081 | 66,518,753 | 1.025352 | 0.004617 | yes |
| `x86.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT` | ported | 64,874,081 | 66,471,051 | 1.024616 | 0.004475 | yes |
| `x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT` | ported | 153,099,910 | 154,719,295 | 1.010577 | 0.002415 | yes |
| `x86.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | ported | 193,337,023 | 194,980,618 | 1.008501 | 0.001692 | yes |
| `x86.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | ported | 193,337,023 | 194,963,485 | 1.008413 | 0.001673 | yes |
| `x86.bignum_montmul_p521.BIGNUM_MONTMUL_P521_CORRECT` | ported | 137,370,008 | 139,799,818 | 1.017688 | 0.004753 | yes |
| `x86.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` | ported | 297,394,465 | 299,827,369 | 1.008181 | 0.002235 | yes |
| `x86.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_CORRECT` | ported | 61,281,493 | 62,874,490 | 1.025995 | 0.005337 | yes |
| `x86.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT` | ported | 52,628,192 | 54,225,162 | 1.030344 | 0.005737 | yes |
| `x86.bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT` | ported | 124,152,418 | 125,859,970 | 1.013754 | 0.003292 | yes |
| `x86.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | ported | 156,693,396 | 158,347,927 | 1.010559 | 0.002302 | yes |
| `x86.bignum_montsqr_p521.BIGNUM_MONTSQR_P521_CORRECT` | ported | 80,384,763 | 82,816,491 | 1.030251 | 0.007073 | yes |
| `x86.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` | ported | 143,493,101 | 145,930,577 | 1.016987 | 0.003767 | yes |
| `arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` | structural | 11,550,253 | 12,786,347 | 1.107019 | 0.027864 | yes |
| `arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT` | structural | 8,360,396 | 19,158,169 | 2.291538 | 0.112039 | no |

All 27 ported tasks were measured (27/27); none are listed as not run.

Summary:

| population | ratio min | ratio median | ratio max | TV min | TV median | TV max |
|---|---:|---:|---:|---:|---:|---:|
| ported (27) | 1.008181 | 1.019958 | 1.165379 | 0.001673 | 0.004617 | 0.031179 |
| structural (2) | 1.107019 | — | 2.291538 | 0.027864 | — | 0.112039 |

## 4. The total ratios are not 1.00 — and why

Only 3 of 27 ported answers exceed the human total by more than 5 %; 24 are
within 5 %. The median is +2.0 %, the maximum +16.5 %. This is **not** a
different derivation. The emitted
answers inline a preamble of helper lemmas (`let … = prove` blocks, e.g.
`ADD_MOD_LT`, `SUB_REM_LT`, the `BRIDGE_*` certificates) that the human proof
does not carry; those helpers execute inside the body scope. The `sqr_p256k1`
answer is 7,372 lines for this reason. The ported main tactic itself is the
upstream text.

The normalized shape is much less affected than the total: the ported TV
distances are 0.0017–0.0312. Across the 27 ported tasks,

```
pearson(total_ratio - 1, histogram_distance) = 0.996289
```

so almost all of the measured shape change is the padding, not a change in the
core derivation. Padding changes the total strongly and the normalized shape
weakly; that is the sense in which "the histogram is the metric that matters".

## 5. Rule histograms

### 5.1 Aggregate over the 27 ported closes

| rule | human count | human prop | generated count | generated prop | delta pp |
|---|---:|---:|---:|---:|---:|
| `REFL` | 455,859,368 | 0.163810 | 467,841,980 | 0.165298 | +0.149 |
| `TRANS` | 204,360,270 | 0.073435 | 211,105,953 | 0.074588 | +0.115 |
| `MK_COMB` | 156,674,667 | 0.056300 | 162,931,409 | 0.057567 | +0.127 |
| `ABS` | 20,269,245 | 0.007284 | 20,308,411 | 0.007175 | -0.011 |
| `BETA` | 105,774,208 | 0.038009 | 107,226,857 | 0.037885 | -0.012 |
| `ASSUME` | 69,341,511 | 0.024917 | 69,467,582 | 0.024544 | -0.037 |
| `EQ_MP` | 880,401,758 | 0.316366 | 889,992,403 | 0.314453 | -0.191 |
| `DEDUCT_ANTISYM_RULE` | 137,780,326 | 0.049510 | 140,363,933 | 0.049594 | +0.008 |
| `INST_TYPE` | 98,574,886 | 0.035422 | 98,790,099 | 0.034905 | -0.052 |
| `INST` | 653,825,666 | 0.234947 | 662,259,617 | 0.233990 | -0.096 |
| **total** | **2,782,861,905** | **1.000000** | **2,830,288,244** | **1.000000** | |

### 5.2 Aggregate over the 2 de-ported closes

| rule | human count | human prop | generated count | generated prop | delta pp |
|---|---:|---:|---:|---:|---:|
| `REFL` | 3,874,171 | 0.194578 | 5,777,267 | 0.180853 | -1.372 |
| `TRANS` | 1,749,943 | 0.087890 | 2,978,003 | 0.093224 | +0.533 |
| `MK_COMB` | 1,325,662 | 0.066581 | 2,394,948 | 0.074972 | +0.839 |
| `ABS` | 156,092 | 0.007840 | 152,220 | 0.004765 | -0.307 |
| `BETA` | 688,055 | 0.034557 | 714,641 | 0.022371 | -1.219 |
| `ASSUME` | 605,674 | 0.030420 | 595,309 | 0.018636 | -1.178 |
| `EQ_MP` | 5,702,676 | 0.286413 | 9,418,720 | 0.294846 | +0.843 |
| `DEDUCT_ANTISYM_RULE` | 1,197,522 | 0.060145 | 1,426,793 | 0.044665 | -1.548 |
| `INST_TYPE` | 834,425 | 0.041908 | 766,412 | 0.023992 | -1.792 |
| `INST` | 3,776,427 | 0.189669 | 7,720,195 | 0.241675 | +5.201 |
| **total** | **19,910,647** | **1.000000** | **31,944,508** | **1.000000** | |

The structural aggregate is visibly different: `INST` grows by 5.2 percentage
points while `INST_TYPE`, `DEDUCT_ANTISYM_RULE`, `REFL` and `BETA` shrink. This
is the *aggregate*; it does not imply that every individual structural close is
outside the ported range, as §6 shows.

### 5.3 Per-task proportions

Rules in order: `REFL TRANS MK_COMB ABS BETA ASSUME EQ_MP DEDUCT_ANTISYM_RULE
INST_TYPE INST`.

```
bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT
  human 0.1705 0.0780 0.0631 0.0055 0.0322 0.0238 0.3106 0.0507 0.0325 0.2331
  gen   0.1742 0.0810 0.0662 0.0053 0.0322 0.0228 0.3056 0.0510 0.0312 0.2306
bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT
  human 0.1705 0.0780 0.0631 0.0055 0.0322 0.0238 0.3106 0.0507 0.0325 0.2331
  gen   0.1741 0.0809 0.0661 0.0053 0.0322 0.0228 0.3057 0.0510 0.0312 0.2306
bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT
  human 0.1561 0.0692 0.0597 0.0060 0.0338 0.0256 0.3214 0.0500 0.0316 0.2468
  gen   0.1575 0.0702 0.0607 0.0059 0.0337 0.0252 0.3197 0.0500 0.0312 0.2458
bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT
  human 0.1561 0.0692 0.0597 0.0060 0.0338 0.0256 0.3214 0.0500 0.0316 0.2468
  gen   0.1573 0.0701 0.0606 0.0059 0.0337 0.0253 0.3199 0.0500 0.0313 0.2459
bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT
  human 0.1398 0.0635 0.0531 0.0043 0.0332 0.0191 0.3393 0.0457 0.0297 0.2722
  gen   0.1411 0.0645 0.0540 0.0043 0.0332 0.0190 0.3377 0.0458 0.0294 0.2711
bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT
  human 0.1719 0.0784 0.0633 0.0062 0.0311 0.0259 0.3086 0.0511 0.0335 0.2300
  gen   0.1767 0.0823 0.0673 0.0059 0.0312 0.0245 0.3021 0.0514 0.0317 0.2269
bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT
  human 0.1536 0.0683 0.0597 0.0063 0.0303 0.0262 0.3245 0.0466 0.0297 0.2547
  gen   0.1552 0.0695 0.0609 0.0062 0.0304 0.0258 0.3224 0.0468 0.0293 0.2534
bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT
  human 0.1389 0.0640 0.0553 0.0051 0.0324 0.0206 0.3375 0.0410 0.0271 0.2783
  gen   0.1414 0.0658 0.0570 0.0050 0.0323 0.0202 0.3344 0.0413 0.0265 0.2760
bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT
  human 0.1558 0.0833 0.0599 0.0027 0.0160 0.0106 0.3323 0.0294 0.0182 0.2919
  gen   0.1576 0.0845 0.0613 0.0027 0.0163 0.0105 0.3298 0.0299 0.0179 0.2896
bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT
  human 0.1667 0.0783 0.0612 0.0049 0.0361 0.0207 0.3106 0.0529 0.0347 0.2339
  gen   0.1757 0.0853 0.0686 0.0045 0.0355 0.0188 0.2990 0.0533 0.0315 0.2279
bignum_mul_p521_alt.BIGNUM_MUL_P521_ALT_CORRECT
  human 0.1483 0.0652 0.0555 0.0060 0.0349 0.0247 0.3290 0.0489 0.0335 0.2539
  gen   0.1494 0.0661 0.0563 0.0060 0.0349 0.0245 0.3276 0.0490 0.0332 0.2531
bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT
  human 0.1686 0.0790 0.0614 0.0058 0.0363 0.0230 0.3071 0.0541 0.0364 0.2284
  gen   0.1804 0.0882 0.0712 0.0050 0.0355 0.0201 0.2921 0.0544 0.0318 0.2212
bignum_sqr_p521_alt.BIGNUM_SQR_P521_ALT_CORRECT
  human 0.1513 0.0664 0.0579 0.0072 0.0353 0.0280 0.3233 0.0469 0.0330 0.2508
  gen   0.1533 0.0680 0.0594 0.0071 0.0353 0.0274 0.3208 0.0471 0.0324 0.2493
bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT
  human 0.1804 0.0788 0.0598 0.0108 0.0564 0.0324 0.2868 0.0604 0.0448 0.1894
  gen   0.1820 0.0803 0.0614 0.0106 0.0558 0.0317 0.2848 0.0603 0.0439 0.1891
bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT
  human 0.1947 0.0845 0.0613 0.0105 0.0534 0.0323 0.2811 0.0606 0.0485 0.1731
  gen   0.1961 0.0860 0.0629 0.0103 0.0529 0.0316 0.2792 0.0605 0.0474 0.1732
bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT
  human 0.1947 0.0845 0.0613 0.0105 0.0534 0.0323 0.2811 0.0606 0.0485 0.1731
  gen   0.1960 0.0859 0.0629 0.0103 0.0529 0.0316 0.2792 0.0605 0.0474 0.1732
bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT
  human 0.1676 0.0753 0.0554 0.0083 0.0406 0.0260 0.3120 0.0508 0.0357 0.2283
  gen   0.1685 0.0760 0.0562 0.0082 0.0405 0.0258 0.3109 0.0508 0.0353 0.2278
bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT
  human 0.1840 0.0802 0.0587 0.0094 0.0438 0.0298 0.2976 0.0564 0.0419 0.1982
  gen   0.1846 0.0807 0.0593 0.0093 0.0437 0.0296 0.2968 0.0564 0.0416 0.1980
bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT
  human 0.1840 0.0802 0.0587 0.0094 0.0438 0.0298 0.2976 0.0564 0.0419 0.1982
  gen   0.1846 0.0807 0.0593 0.0093 0.0438 0.0296 0.2968 0.0564 0.0416 0.1980
bignum_montmul_p521.BIGNUM_MONTMUL_P521_CORRECT
  human 0.1488 0.0701 0.0500 0.0053 0.0286 0.0171 0.3401 0.0386 0.0261 0.2753
  gen   0.1507 0.0713 0.0515 0.0053 0.0286 0.0168 0.3378 0.0387 0.0258 0.2737
bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT
  human 0.1496 0.0694 0.0476 0.0048 0.0284 0.0159 0.3437 0.0389 0.0288 0.2728
  gen   0.1505 0.0699 0.0484 0.0048 0.0284 0.0158 0.3426 0.0389 0.0287 0.2721
bignum_montsqr_p256.BIGNUM_MONTSQR_P256_CORRECT
  human 0.1768 0.0766 0.0587 0.0114 0.0625 0.0338 0.2849 0.0625 0.0465 0.1864
  gen   0.1786 0.0783 0.0604 0.0111 0.0617 0.0330 0.2828 0.0624 0.0455 0.1861
bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT
  human 0.1862 0.0801 0.0618 0.0114 0.0558 0.0345 0.2819 0.0604 0.0492 0.1786
  gen   0.1881 0.0820 0.0637 0.0110 0.0551 0.0336 0.2795 0.0603 0.0479 0.1786
bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT
  human 0.1582 0.0702 0.0558 0.0091 0.0441 0.0283 0.3119 0.0536 0.0381 0.2307
  gen   0.1595 0.0712 0.0568 0.0090 0.0440 0.0279 0.3104 0.0537 0.0377 0.2299
bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT
  human 0.1715 0.0742 0.0579 0.0100 0.0454 0.0312 0.3021 0.0561 0.0428 0.2090
  gen   0.1723 0.0749 0.0587 0.0099 0.0453 0.0309 0.3010 0.0561 0.0424 0.2086
bignum_montsqr_p521.BIGNUM_MONTSQR_P521_CORRECT
  human 0.1646 0.0754 0.0541 0.0073 0.0367 0.0225 0.3189 0.0466 0.0343 0.2396
  gen   0.1674 0.0772 0.0566 0.0071 0.0364 0.0219 0.3156 0.0466 0.0334 0.2379
bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT
  human 0.1767 0.0783 0.0543 0.0078 0.0382 0.0251 0.3117 0.0502 0.0399 0.2178
  gen   0.1781 0.0793 0.0557 0.0077 0.0380 0.0248 0.3099 0.0501 0.0393 0.2172
bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT
  human 0.1970 0.0891 0.0669 0.0075 0.0332 0.0296 0.2868 0.0590 0.0407 0.1902
  gen   0.1958 0.0939 0.0771 0.0066 0.0300 0.0261 0.2790 0.0563 0.0322 0.2029
bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT
  human 0.1913 0.0863 0.0662 0.0083 0.0364 0.0316 0.2858 0.0618 0.0435 0.1889
  gen   0.1709 0.0927 0.0735 0.0035 0.0173 0.0137 0.3054 0.0369 0.0185 0.2675
```

The full integer counts and the same proportions are in the `inference_profiles`
block of `research/receipts/xcii22-provenance-audit.json`.

## 6. Does the shape identify the port? — no clean separation

At the pre-stated tolerance of **TV ≤ 0.05** all 27 ported closes are
near-identical, but so is the de-ported `arm.bignum_mul_4_8` (0.027864). Only the
de-ported `arm.bignum_sqr_4_8` is outside (0.112039). The largest ported
distance (`arm.bignum_sqr_p256k1_alt`, 0.031179) is **above** the smallest
de-ported distance (`arm.bignum_mul_4_8`, 0.027864). The populations overlap.

Threshold sweep (a task is "near" when its TV distance is ≤ the row):

| threshold | ported near | de-ported near |
|---:|---:|---:|
| 0.005 | 16/27 | 0/2 |
| 0.010 | 24/27 | 0/2 |
| 0.015 | 25/27 | 0/2 |
| 0.020 | 25/27 | 0/2 |
| 0.025 | 26/27 | 0/2 |
| 0.030 | 26/27 | 1/2 |
| 0.035 | 27/27 | 1/2 |
| 0.050 | 27/27 | 1/2 |

The best achievable threshold is 26/27 ported and 0/2 de-ported (e.g. 0.025),
which is a false negative for `arm.bignum_sqr_p256k1_alt`; raising the threshold
to 0.032 to catch it admits the de-ported `mul_4_8` (0.027864). There is no
threshold that gets 29/29.

The total ratio fails in the same direction: the de-ported `mul_4_8` ratio
(1.107019) is below the largest ported ratio (`sqr_p256k1_alt`, 1.165379), so a
ratio bar cannot separate them either.

**Alternative shape metrics were checked, and none is shipped.** Hellinger
distance and the square root of Jensen–Shannon divergence separate the observed
29 by a razor-thin margin:

```
Hellinger:   ported max 0.025939 (sqr_p256k1_alt) < de-ported min 0.026914 (mul_4_8)
             gap 0.000975 (3.8 % of the ported max)
log-ratio:   ported max 0.841179 (sqr_p256k1_alt) < de-ported min 0.930464 (mul_4_8)
             gap 0.089285 (10.6 % of the ported max)
```

Both gaps rest entirely on one pair and on the choice of metric; the
total-variation metric, the one this receipt specified, does not separate. The
same 27 tasks also support an exploratory residual:

```
TV = 0.188267 * (ratio - 1) + 0.000742      (least squares on the 27 ported)
ported |residual| max 0.001304; de-ported |residual| min 0.006974
```

That is a >5× gap, but it is fitted post hoc on the same 27, has n=2 structural
points, and extrapolates `sqr_4_8` (ratio 2.29) far beyond the ported range
(1.008–1.165). It is reported as an observation and **not shipped**.

**Decision.** The kernel profile is recorded as corroborating evidence per task.
No threshold on the ratio or on the histogram turns it into a provenance or
autonomous-synthesis verdict. The contiguous-text detector remains the
classifier. This is the honest result: on this sample the shape metric cannot
separate a padded copy from a differently-derived close.

## 7. Guard change (what was removed and what replaced it)

Removed from `tests/provenance_span.rs`:

- `NEAR_IDENTICAL_PCT = 5` and `profile_is_clearly_different`, which turned a
  total within 5 % of human into a `structural`-laundering verdict. A padded
  copy passes that bar; an optimised genuine proof below 95 % fails it. It was
  measuring padding, not provenance.
- `structural_profiles_are_not_near_identical_to_the_human_baseline`, which
  enforced that verdict.

Added:

- `profile_comparison_is_recorded_for_every_accepted_task`: every accepted task
  has an entry; the 29 measured entries are internally consistent (rule counts
  sum to the stamped body; proportions recompute the stored TV distance); the
  92 unmeasured tasks carry no ratio or distance; `classification` is always the
  text detector's label.
- `shape_metric_cannot_separate_ported_from_structural`: 27/27 ported are
  near-identical at 0.05, `mul_4_8` is also near, `sqr_4_8` is not, and the
  largest ported distance exceeds the smallest de-ported distance. If a future
  measurement does separate them, this test fails on purpose: the finding must
  be changed deliberately, not by widening a threshold.
- `total_variation_is_bounded_and_zero_on_identical_histograms`.
- `profile_block_matches_fresh_generation_when_measurements_are_present`: runs
  the generator's `--check`; when `.bench` is absent it says so and the hermetic
  test above still fails closed if the block is missing or inconsistent.

## 8. JSON generation

The `inference_profiles` block is no longer hand-maintained. It is generated
from the measurement run by `tools/provenance_profiles.sh`:

```
# regenerate after a measurement run (writes xcii22-provenance-audit.json)
$ tools/provenance_profiles.sh --write

# fail if the committed block differs from a fresh generation
$ tools/provenance_profiles.sh --check
$ tools/provenance_profiles.sh --print     # print the block only
```

The generator reads `.bench/xcii27/measurements.json` (override with
`TEKMERION_PROFILE_MEASUREMENTS`) and the audit's own `tasks` list. It embeds the
SHA-256 of the measurement file, so a stale image is detectable. Without the
measurement file it **fails closed** and refuses to invent a profile. The block
covers all 121 accepted tasks: 29 are measured entries in `tasks`; the other 92
are listed in `unmeasured` with a note that no profile is claimed.

## 9. Cost axis — "structural" is not "cheaper"

The two de-ported closes are **more** expensive than the human proofs in
primitive inferences:

| task | human body | generated body | ratio |
|---|---:|---:|---:|
| `arm.bignum_mul_4_8` (structural) | 11,550,253 | 12,786,347 | **1.107×** |
| `arm.bignum_sqr_4_8` (structural) | 8,360,396 | 19,158,169 | **2.292×** |

Both are larger, not smaller. A structural close is a different derivation, not
a cheaper one; nothing in this receipt supports a cost claim for `structural`
answers, and the 27 ported closes also sit above their human totals
(median 1.020×) because of the answer preamble.

## 10. What was not measured, stated plainly

- **92 of the 121 accepted tasks were not measured** (all structural). They are
  listed in the JSON with `measured: false`; no profile is claimed for them.
  Measuring them would need 92 more human+generated builds.
- **One run per task.** Determinism is anchored by the exact reproduction of the
  four XCII.26 totals and by all 29 answer SHA-256 matches; it is not an
  independent repeat of every build.
- **Primitive rules only.** `DISCH`, `CONJ`, `SPEC` etc. are derived rules and
  are not kernel counters. `NEW_AXIOM`/definitions are counted separately.
- **x86 scope.** x86 proof files contain the theorem, subroutine and `SAFE`
  blocks; the post-`needs` scope includes all of them on both sides. Only the
  selected theorem's tactic is substituted.
- **No per-phase breakdown.** The XCII.26 phase-transformer limitation on
  answers with local `prove` calls still applies.
- **Measurement needs `.bench`.** The kernel and the emitted answers are
  git-ignored, so the freshness test can only run where `.bench` exists; it
  skips with an explicit message otherwise.

## 11. Files

- `tools/provenance_profiles.sh` (new): canonical generator/checker.
- `research/receipts/xcii22-provenance-audit.{md,json}`: §7 and the
  `inference_profiles` block regenerated.
- `research/receipts/xcii26-inference-profile.md`: guard section corrected,
  positive control and cost axis added.
- `research/receipts/xcii27-profile-positive-control.md` (this file).
- `tests/provenance_span.rs`: ratio verdict removed; evidence and
  non-separation tests added.

Nothing under `src/`, `Cargo.*`, `research/axis-a/**`, the evaluator or the
held-out manifests was changed.
