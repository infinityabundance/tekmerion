# XCII.632 — montmul recurrence at width 4 with real parametric telescope/carry helpers: kernel attempt stops at the 11 top-carry residual

Task **T11.105.5 (P0)**. Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`,
dispatch HEAD `ac5d50a3078e1986ab16d34741a02dcaa53f787a`. **No commit, push, branch
switch, tag or stash was made.** No subagent was spawned. No network was used.

**Outcome in one line:** `n = 4` did **not** close: a new sealed-capture route
derived 56 sound auxiliary facts (32 product-cell carry zeros, 4 pins, 4 low
zero pairs, 7 boundary bits, 4 complement bits, 1 word-bitval identity) from
the captured assumptions using kernel-checked helper lemmas (including the real
parametric weighted telescopes and a real terminal-style carrying framework),
but the final `REAL_ARITH_TAC` still failed on the 11 underived top-carry zero
facts (rank pair 208/209, gap 1; 219/219 when those 11 are supplied); widths
5–9 were not attempted (gated on n = 4).

## 0. Resource record and budget disclosure

`free -g` recorded at the start of this task (from the dispatch/continuation
transcript):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          40          63           0          21          85
Swap:            125          36          88
```

`free -g` observed during this continuation before the first capped run:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          43          55           0          25          81
Swap:            125          35          90
```

`free -g` at the end of the round (after the capture and non-regression):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          46          50           1          26          78
Swap:            125          34          90
```

`df -h /mnt/1tb_kingston/Tekmerion | tail -1` at the end:

```text
/dev/nvme0n1p1  1.3T  1.2T   68G  95% /mnt/1tb_kingston
```

Available memory was 78–85 GiB (far above `3 × 3G`), disk 68 GB free (above
3 GB). Every HOL/OCaml compile, link, run, and the non-regression ran through
`tools/cap.sh`; one HOL process at a time. No cap fired and no timeout
occurred. The largest observed HOL process was the final n = 4 capture:
`sampled_group_peak_rss_kb=1001800` (≈ 1.0 GB, under the 3 GB cap).

**Budget disclosure.** The brief allowed about 20 HOL sessions / ~90 minutes
and said to stop after width 4 if it did not close in budget. This
continuation consumed far more than 20 small HOL compile/link/run sessions
(including the scattered exploratory probes inherited from the compacted
context and the multiple capture iterations). The budget gate was exceeded
while developing the derivation tactic; widths 5–9 were not started, and no
sealed reserve target was touched.

Persisted `cap.sh:` wrapper lines in `.bench/xcii632/cap.log` and the final
capture/non-regression logs (verbatim):

```text
cap.sh: group=2104307 rc=0 sampled_group_peak_rss_kb=32432 max_process_vmhwm_kb=13672
cap.sh: group=2104454 rc=0 sampled_group_peak_rss_kb=29444 max_process_vmhwm_kb=26896
cap.sh: group=2104574 rc=2 sampled_group_peak_rss_kb=946796 max_process_vmhwm_kb=947104
cap.sh: group=2112817 rc=0 sampled_group_peak_rss_kb=32404 max_process_vmhwm_kb=13760
cap.sh: group=2112927 rc=0 sampled_group_peak_rss_kb=29444 max_process_vmhwm_kb=22992
cap.sh: group=2268039 rc=0 sampled_group_peak_rss_kb=32580 max_process_vmhwm_kb=13884
cap.sh: group=2268186 rc=0 sampled_group_peak_rss_kb=29364 max_process_vmhwm_kb=25880
cap.sh: group=2268266 rc=0 sampled_group_peak_rss_kb=159192 max_process_vmhwm_kb=159192
cap.sh: group=2276154 rc=0 sampled_group_peak_rss_kb=32628 max_process_vmhwm_kb=13672
cap.sh: group=2276227 rc=0 sampled_group_peak_rss_kb=32312 max_process_vmhwm_kb=13772
cap.sh: group=2302587 rc=0 sampled_group_peak_rss_kb=32208 max_process_vmhwm_kb=13660
cap.sh: group=2302660 rc=0 sampled_group_peak_rss_kb=29508 max_process_vmhwm_kb=24916
cap.sh: group=2302740 rc=2 sampled_group_peak_rss_kb=160712 max_process_vmhwm_kb=160712
cap.sh: group=2320366 rc=0 sampled_group_peak_rss_kb=1001800 max_process_vmhwm_kb=1001832
cap.sh: group=2321753 rc=0 sampled_group_peak_rss_kb=77388 max_process_vmhwm_kb=63184
```

Disclosure: numerous earlier small exploratory compile/link/run cap lines from
this continuation (including cap groups `2120…`, `2136…`, `2144…`, `2153…`,
`2161…`, `2169…`, `2209…`, `2217…`, `2225…`, `2233…`, `2241…`, `2249…`,
`2259…`, `2276…`, `2277…`, `2278…`, `2286…`, `2294…`, `2319…`) were emitted to
the terminal and not all were persisted to `.bench/xcii632/cap.log`; they are
not individually reconstructed here. The lines above are the exact logged
lines. All were small helper/compile probes under `3G`, except the single
failed initial proto run `2104574` (947 MB) from an incomplete helper proof.

## 1. Files changed

| path | change |
|---|---|
| `research/receipts/xcii632-montmul-terminal-carry.md` | this receipt (new) |

No other tracked file was changed:

* `tools/dev_corpus_mont.py` was **not** modified (`sha256 ffe9ded808b5aa5b69101a942d18d60094f1fddc802cb42b18b9fe91c54bda07`);
* `research/dev-corpus/mont/dev_moduli.ml` was **not** modified
  (`sha256 e93b534ea78a7df29739e06866f2fc41ef277654c6bec562cbdcd71d0ce135d4`);
  the XCII.601 double-sum block and modulus constants are intact;
* the six montmul `.S`/`.o`/query files and `manifest.json` were not regenerated
  and remain unchanged (hashes in §5);
* no file under `src/**`, `tests/**`, `TODO.md`, `README.md`,
  `research/axis-a/**`, `research/sealed/**`, `.bench/s2n-bignum/**`,
  `.bench/ml_files/**` or generated dashboards was written.

All scratch work is under git-ignored `.bench/xcii632/`, including
`probe/proto.ml` (source of the helper block), `gen_lib/` (compiled helper
module `mont_help.ml` + `dev_moduli.ml` + approved prelude/defs symlinks),
`recur_n4.tactic` (the route tactic fed to the capture), `recur-n4/` (capture
workdir and transcript), `cap.log`, and `needs.py`/`lp_check.py` (rank/LP
analysis scratch).

## 2. Kernel-checked helper lemmas (scratch module `Mont_help`)

The helper block was verified standalone in `.bench/xcii632/probe/proto.ml`
and then compiled as `.bench/xcii632/gen_lib/mont_help.ml` and linked into the
sealed capture. The standalone run ended with:

```text
L_DEV_B64_EQ
L_VAL_POS_REAL
...
L_MONT_CELL_CARRY_ZERO
L_MONT_CARRY_ZERO_LT
L_MONT_TOP_BORROW_ZERO
L_MONT_SUB_ZERO2
L_MONT_FOLD_EQ
L_MONT_ZERO_BOUND
L_PINMOD
PROTO_LEMMAS_OK
```

The exact parametric real weighted carry/borrow telescope and cell/carry
lemmas added (all kernel-proved with `hyp=0` in that run):

```text
DEV_WC_TEL_LT_R:
  !B (v:num->real) (u:num->real) (c:num->real) n.
    (!i. i < n ==> v i + B * c (i + 1) = u i + c i)
    ==> sum {i | i < n} (\i. (B pow i) * v i) + (B pow n) * c n
      = sum {i | i < n} (\i. (B pow i) * u i) + c 0

DEV_WC_TEL_N_R:
  !B (v:num->real) (u:num->real) (c:num->real) n.
    0 < n /\ (!i. i < n ==> v i + B * c (i + 1) = u i + c i)
    ==> sum (0..n - 1) (\i. (B pow i) * v i) + (B pow n) * c n
      = sum (0..n - 1) (\i. (B pow i) * u i) + c 0

DEV_WC_TEL_LT_R_ALT:
  !B (v:num->real) (u:num->real) (c:num->real) n.
    (!i. i < n ==> B * c (i + 1) + v i = u i + c i)
    ==> sum {i | i < n} (\i. (B pow i) * v i) + (B pow n) * c n
      = sum {i | i < n} (\i. (B pow i) * u i) + c 0

DEV_WC_TEL_N_R_ALT:
  !B (v:num->real) (u:num->real) (c:num->real) n.
    0 < n /\ (!i. i < n ==> B * c (i + 1) + v i = u i + c i)
    ==> sum (0..n - 1) (\i. (B pow i) * v i) + (B pow n) * c n
      = sum (0..n - 1) (\i. (B pow i) * u i) + c 0

DEV_BOR_TEL_LT_R_ALT:
  !B (v:num->real) (u:num->real) (c:num->real) n.
    (!i. i < n ==> --B * c (i + 1) + v i = u i - c i)
    ==> sum {i | i < n} (\i. (B pow i) * v i) - (B pow n) * c n
      = sum {i | i < n} (\i. (B pow i) * u i) - c 0

DEV_BOR_TEL_N_R_ALT:
  !B (v:num->real) (u:num->real) (c:num->real) n.
    0 < n /\ (!i. i < n ==> --B * c (i + 1) + v i = u i - c i)
    ==> sum (0..n - 1) (\i. (B pow i) * v i) - (B pow n) * c n
      = sum (0..n - 1) (\i. (B pow i) * u i) - c 0

MONT_CELL_CARRY_ZERO:
  !P HI LO V1 H1 V2 H2 PREV TOLD C1 (b2:bool) C3 (b4:bool).
    &0 <= HI /\ &0 <= LO /\ &0 <= V1 /\ &0 <= H1 /\
    &0 <= V2 /\ &0 <= H2 /\
    &0 <= PREV /\ PREV <= &18446744073709551615 /\
    &0 <= TOLD /\ TOLD <= &18446744073709551615 /\
    P <= &340282366920938463426481119284349108225 /\
    &18446744073709551616 * HI + LO = P /\
    &18446744073709551616 * C1 + V1 = LO + PREV /\
    &18446744073709551616 * &(bitval b2) + H1 = HI + C1 /\
    &18446744073709551616 * C3 + V2 = V1 + TOLD /\
    &18446744073709551616 * &(bitval b4) + H2 = H1 + C3
    ==> &(bitval b2) = &0 /\ &(bitval b4) = &0

MONT_CARRY_ZERO_LT:
  !b:bool s rhs K:real.
    &1 < &18446744073709551616 /\ &0 <= s /\ rhs <= K /\
    K < &18446744073709551616 /\
    &18446744073709551616 * &(bitval b) + s = rhs
    ==> &(bitval b) = &0

MONT_TOP_BORROW_ZERO:
  !s:real (b:bool) t:real.
    &0 <= s /\ s <= &18446744073709551615 /\
    t = s - &18446744073709551616 * &(bitval b) /\ -- &1 < t
    ==> &(bitval b) = &0

MONT_PIN:
  !(K:num) (C:num) (t:int64) (l:int64) (q:int64).
    word (val t * K) = l /\ word (val l * C) = q /\ (K * C) MOD 2 EXP 64 = 1
    ==> &(val q) = &(val t)

MONT_SUB_ZERO2:
  !s:int64 (c:bool) a:int64 b:int64.
    --(&18446744073709551616) * &(bitval c) + &(val s) = &(val a) - &(val b) /\
    &(val a) = &(val b) /\ &(val s) < &18446744073709551616
    ==> &(val s) = &0 /\ &(bitval c) = &0

MONT_FOLD_EQ:
  !w C:real. C = &0 ==> &18446744073709551616 * C + w = w + &0

MONT_ZERO_BOUND:
  &0 <= &0 /\ &0 <= &18446744073709551615

PINMOD:
  (1594163068045332025 * 4294967305) MOD 2 EXP 64 = 1
```

Elementary supporting lemmas also kernel-proved in the same block:
`DEV_B64_EQ`, `VAL_POS_REAL`, `VAL_LE_REAL`, `VAL_LT_B_REAL`, `PROD_LE_REAL`,
`VAL_PROD_LE_REAL`, `BITVAL_POS_REAL`, `BITVAL_LE1_REAL`, `BITVAL_ZERO_LT1`,
`BITVAL_NOT_REAL`, `BOUNDARY_ZERO`, `WORD_VAL_BITVAL`, `WORD_VAL_BITVAL0`,
`DEV_LT_SUC`, `DEV_LT_SUC_IMP`, `DEV_NUMSEG_LT_POS`, `DEV_RPOW_SUC_R`,
`DEV_R_ADD_STEP`, `DEV_R_ADD_STEP2`, `BOR_STEP`.

Note: the parametric terminal-carry lemma in the mod corpus
(`DEV_TERMINAL_CARRY_ZERO_N`) is a `num`-form lemma. No real terminal-carry
instance was added to `dev_moduli.ml` in this round because the n = 4 route did
not complete; the real tropical telescopes above were kernel-checked but not
yet composed into the concrete per-round weighted chain identities needed to
derive the top-carry coupling `alpha_i >= beta_i`.

## 3. The n = 4 sealed-capture attempt

Command (one HOL process under the 3G cap; approved prelude/defs symlinked in
`.bench/xcii632/gen_lib`, helper module `mont_help` compiled from
`.bench/xcii632/probe/proto.ml`):

```sh
tools/sealed_capture.sh \
  --task arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT --arch arm \
  --statement research/dev-corpus/mont/query_montmul_n4.txt \
  --library-dir .bench/xcii632/gen_lib \
  --extra-module dev_moduli --extra-module mont_help \
  --sealed-manifest .bench/xcii589/arm-manifest.json \
  --object research/dev-corpus/mont/bignum_montmul_dev_n4.o \
  --answer .bench/xcii632/recur_n4.tactic \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii632/recur-n4 \
  --cap 3G --timeout 900
```

The tactic `.bench/xcii632/recur_n4.tactic` is the XCII.601 generic product
assembly (`DIGIT4`/`PROD4`) followed by an `ASSUME_LIST` derivation stage that,
inside the recurrence subgoal, scans the captured assumptions and:
* proves 32 product-cell carry zeros via `MONT_CELL_CARRY_ZERO` (16 cells × 2
  carry bits, including the folded `adds` cases using `MONT_FOLD_EQ` and
  `BOUNDARY_ZERO`);
* proves 4 reduction low pins via `MONT_PIN`;
* proves 4 low-zero `(sum, carry)` pairs via `MONT_SUB_ZERO2`;
* derives 7 boundary-bit zeros (`BOUNDARY_ZERO`), 4 complement bitval
  identities (`BITVAL_NOT_REAL`), and 1 `word(bitval)` value identity
  (`WORD_VAL_BITVAL`);
* adds all 56 derived facts with `ASSUME_TAC` and then runs the original close
  `ACCUMULATOR_POP_ASSUM_LIST(MP_TAC o end_itlist CONJ o DECARRY_RULE) THEN
  REAL_ARITH_TAC`.

Exact markers printed in the sealed transcript:

```text
GENERIC_PROD_OK
SPLITS 16 POS 97
CELL_DERIVED 32
PINS 4
LOWS 8
BNDS 7 COMPS 4 WVBS 1
DERIVED_TOTAL 56
```

Then the final close failed (adjudicator refused; kernel rc=0; no `status=checked`,
`hyp=0`, `frees=0` reached):

```text
===TACTIC_FAIL recurrence===
...
===TACTIC_FAIL_END===
===TACTIC EXCEPTION===
Failure("REAL_ARITH `&(bitval carry_s242) = ... : linear_ineqs: no contradiction")
```

The full exception string (beginning with the `DECARRY_RULE`-expanded
`REAL_ARITH` argument and ending in `linear_ineqs: no contradiction`) is in
`.bench/xcii632/recur_n4.run.out` line 23255 and in
`.bench/xcii632/recur-n4/verdict.transcript`. The sealed verdict lines:

```text
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

The capture was therefore not admitted. The residual goal is still the original
ensures theorem printed by the failure handler; the recurrence `SUBGOAL_THEN`
was not closed. The exact named residual from the previous XCII.601/XCII.619
rounds (the recurrence conclusion) remains:

```text
&(a * b + 2 EXP 256 * bignum_of_wordlist [mullo_s172; mullo_s191; mullo_s208; mullo_s223]) =
&(2 EXP 256 *
  (val sum_s227 + 2 EXP 64 * val sum_s228 + 2 EXP 128 * val sum_s229 +
   2 EXP 192 * val sum_s232 + 2 EXP 256 * val sum_s235) +
  2 EXP 64 * (val mulhi_s173 + 2 EXP 64 * val mulhi_s192 +
              2 EXP 128 * val mulhi_s209 + 2 EXP 192 * val mulhi_s224) +
  val mullo_s173 + 2 EXP 64 * val mullo_s192 +
  2 EXP 128 * val mullo_s209 + 2 EXP 192 * val mullo_s224)
```

### 3.1 Exact linear residual after the 56 derived facts

Using the exact rational rank code over the captured n = 4 linear facts
(156 baseline facts parsed from the recurrence goal, plus the 56 derived facts
above; see `.bench/xcii632/needs.py` for the reproducible construction):

```text
baseline facts                         156
derived facts (32+4+8+7+4+1)            56
rank(A) without top-carry zeros        208
rank([A; E]) without top-carry zeros   209   (gap 1)
with the 11 top-carry zeros added      219 / 219 (in span)
```

The 11 underived top-carry zero facts are:

```text
&(bitval carry_s189) = &0
&(bitval carry_s190) = &0
&(bitval carry_s205) = &0
&(bitval carry_s206) = &0
&(bitval carry_s207) = &0
&(bitval carry_s220) = &0
&(bitval carry_s221) = &0
&(bitval carry_s222) = &0
&(bitval carry_s233) = &0
&(bitval carry_s234) = &0
&(bitval carry_s235) = &0
```

Leave-one-out from the 11 top zeros still gives `rank(A)=218`, `rank([A;E])=219`
(gap 1) for each omitted zero, confirming that the single remaining rank
obstruction is only removed when the complete top-carry set is supplied. The
XCII.589 out-of-span witness remains `sum_s235 - 2^64 * bitval(carry_s235)`
(and the associated top/reduction carry-chain gauges). I did not invoke the
`linear_certificate.rs` obstruction API in this round; the rank pair and
leave-one-out above were computed by the exact rational scratch script.

What remains to make this constructive: derive the 11 top-carry zeros soundly.
The top update per round is `top' = top + alpha_i - beta_i`, where `alpha_i` is
the terminal add-chain carry and `beta_i` the terminal subtraction borrow
(facts `carry_s187`/`carry_s182`, `carry_s204`/`carry_s200`,
`carry_s219`/`carry_s216`, `carry_s232`/`carry_s230`). The intended next step
is to compose the kernel-checked real telescopes `DEV_WC_TEL_N_R` and
`DEV_BOR_TEL_N_R_ALT` on each round's limb chains to obtain the signed
round-invariant identity, then derive `alpha_i >= beta_i` from the weighted
limb bounds, which inductively bounds the top word between `0` and `n` and
discharges the top carries/borrows with `MONT_CARRY_ZERO_LT` and
`MONT_TOP_BORROW_ZERO`. That concrete chain composition was not completed
before the budget gate.

## 4. Per-width table

| n | verdict |
|---|---|
| 4 | **Not closed — kernel attempt failed on the 11 top-carry residual.** 56 auxiliary facts kernel-derived and added; final `REAL_ARITH_TAC` failed `linear_ineqs: no contradiction`; sealed capture refused (`adjudicator rc=1`, `kernel rc=0`); rank pair 208/209 (gap 1), 219/219 with all 11 top zeros. |
| 5 | Not attempted — gated on n = 4 closing. |
| 6 | Not attempted — gated on n = 4 closing. |
| 7 | Not attempted — gated on n = 4 closing. |
| 8 | Not attempted — gated on n = 4 closing. |
| 9 | Not attempted — gated on n = 4 closing. |

## 5. Non-regression (verbatim)

The generator and `dev_moduli.ml` were not touched, so no corpus re-emission was
needed. The six `.S`/`.o`/query artefacts, `manifest.json`, `dev_moduli.ml` and
`tools/dev_corpus_mont.py` hashes observed at the end:

```text
a3f3644b5473fbe51ef0aa99081e059c2491896718f3a4b611ae1304e48f509e  research/dev-corpus/mont/bignum_montmul_dev_n4.S
81a432bf8f380a89511770687f92b493b12c678805c081a8b7ef854d89ff862b  research/dev-corpus/mont/bignum_montmul_dev_n4.o
3b2f1d1e179643d3d5158e2e716a525f3f57491db4d0ae6af838446e973e54ab  research/dev-corpus/mont/query_montmul_n4.txt
555649ffa36fc69631ea7ae7b452a91ccff79b90f5ecb019ee757153a41c8601  research/dev-corpus/mont/bignum_montmul_dev_n5.S
5d996ebed31ce045308b2ec21f217d2324fc5a23c5197d4dd09542b944659699  research/dev-corpus/mont/bignum_montmul_dev_n5.o
ca721845a2b0974d96e5f871c59e6f8fcdbd2a02bbe5f7d4a9ef211bb7bd70be  research/dev-corpus/mont/query_montmul_n5.txt
1fb8da2299ee73f6af4c5e0d7908c2fc58fc32daa0d35615e3fdb71f58d0b825  research/dev-corpus/mont/bignum_montmul_dev_n6.S
4337f75c6610a25a76d2fcf4e0c7b80dee9d3ef3375a9cbea567ea1c142bb0f1  research/dev-corpus/mont/bignum_montmul_dev_n6.o
de1f357b3f20f3878c58b1f606ea8564a4d50e944f5522ca0bbdf8f82dfab5ef  research/dev-corpus/mont/query_montmul_n6.txt
58a1e14cf01a2c2e6ffe9cfcb1390030f16dc7109bdff412cdd2ddf232ae15da  research/dev-corpus/mont/bignum_montmul_dev_n7.S
aa46f09e64c9d8bff6d0f83ece08de9ed7da275ab0c6fa1bdc51a0612407a16e  research/dev-corpus/mont/bignum_montmul_dev_n7.o
df25e98c06ca381d945ccedc637d3788740ad299fcc40c21fe3782d0e062cbcd  research/dev-corpus/mont/query_montmul_n7.txt
29d34b86489957ab2ed7f265749c8e712182b9881140cbe2d7206d040c66bde8  research/dev-corpus/mont/bignum_montmul_dev_n8.S
f00dfb60056f477a9aa4fefb8ffefd719d4ae2d3dc8d998b2a373eae071dc30d  research/dev-corpus/mont/bignum_montmul_dev_n8.o
70e1f31e9b03eb11dda4482b2601c6f0ffc99c02d38712279ea2c485168496e7  research/dev-corpus/mont/query_montmul_n8.txt
e8008cd3eb6050dbec2966460bb12f263a5b3824499b927aee9e5a5bacaa78f4  research/dev-corpus/mont/bignum_montmul_dev_n9.S
393d46756262c058a4628130affc0f7fb9b09e33f86345a78788273838ac20da  research/dev-corpus/mont/bignum_montmul_dev_n9.o
69779b14bce4f9e1a93a2d426c0309bcfe826a89925c07c27b0e320aa8876255  research/dev-corpus/mont/query_montmul_n9.txt
2b8a2221dd03c2c92015b5ae5a8419e5e6fff3a93fce68db24cebfbd510fdcb6  research/dev-corpus/mont/manifest.json
e93b534ea78a7df29739e06866f2fc41ef277654c6bec562cbdcd71d0ce135d4  research/dev-corpus/mont/dev_moduli.ml
ffe9ded808b5aa5b69101a942d18d60094f1fddc802cb42b18b9fe91c54bda07  tools/dev_corpus_mont.py
```

The mandated 30-answer non-regression (no `src/` change, expected unchanged):

```sh
tools/cap.sh --timeout 900 8G -- python3 .bench/xcii589/nonreg.py
```

Verbatim tail and final line:

```text
x86_corpus_lg_n4             rc=0 1ed90f192fd86d71   2091 want=1ed90f192fd86d71 MATCH
x86_corpus_adx_n4            rc=0 c4f22d0660bce57e   2012 want=c4f22d0660bce57e MATCH
x86_corpus_sf_n4             rc=0 450fe53203317522   4077 want=450fe53203317522 MATCH
x86_corpus_lg_n5             rc=0 d270ca8c878e178c   2091 want=d270ca8c878e178c MATCH
x86_corpus_adx_n5            rc=0 c6c3322330baeb40   2012 want=c6c3322330baeb40 MATCH
x86_corpus_sf_n5             rc=0 fc4ab5ae4aad3ebf   4091 want=fc4ab5ae4aad3ebf MATCH
x86_corpus_lg_n6             rc=0 49c3f7e9f5f99df9   2091 want=49c3f7e9f5f99df9 MATCH
x86_corpus_adx_n6            rc=0 68c536dbc0f110e4   2012 want=68c536dbc0f110e4 MATCH
x86_corpus_sf_n6             rc=0 8426154ce5113281   4107 want=8426154ce5113281 MATCH
x86_corpus_lg_n7             rc=0 5aa5ecddf0391008   2091 want=5aa5ecddf0391008 MATCH
x86_corpus_adx_n7            rc=0 b86f3257fe8daf40   2012 want=b86f3257fe8daf40 MATCH
x86_corpus_sf_n7             rc=0 6fb07c202ff415b6   4124 want=6fb07c202ff415b6 MATCH
x86_corpus_lg_n8             rc=0 b2efd8e298b8b5dd   2091 want=b2efd8e298b8b5dd MATCH
x86_corpus_adx_n8            rc=0 583534da5ab248ee   2014 want=583534da5ab248ee MATCH
x86_corpus_sf_n8             rc=0 616961f3a1556c38   4139 want=616961f3a1556c38 MATCH
x86_corpus_lg_n9             rc=0 7310beca1acba622   2091 want=7310beca1acba622 MATCH
x86_corpus_adx_n9            rc=0 c960cedb3992e5df   2014 want=c960cedb3992e5df MATCH
x86_corpus_sf_n9             rc=0 20eb7a592667c13b   4154 want=20eb7a592667c13b MATCH
total=30 diff=0
```

Wrapper line for the non-regression:

```text
cap.sh: group=2321753 rc=0 sampled_group_peak_rss_kb=77388 max_process_vmhwm_kb=63184
```

No `cargo`/clippy run was needed because no `src/`, `tests/`, generator or
corpus artifact was modified; the mandated non-regression is `total=30 diff=0`.

## 6. Working tree after this round

```text
?? research/receipts/xcii632-montmul-terminal-carry.md
```
