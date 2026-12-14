# XCII.619 — montmul carry residual at width 4: budget stop with the exact residual

Task **T11.103.4 (P0)**. Repository `/mnt/1tb_kingston/Tekmerion`, branch
`staging`, dispatch HEAD `ff032b4`. **No commit, push, branch switch or tag was
made.** No subagent was spawned. No network was used.

**Outcome in one line:** the width-4 montmul recurrence did **not** settle in
this round; the sealed-capture residual is the unchanged XCII.601 residual, no
sound route derivation of the top carries was completed, widths 5–9 were not
started, and only scratch-level kernel-checked helper lemmas were proved in
`.bench/xcii619/gen4/helpers.ml`.

## 0. Resource record and stop rule

`free -g` before the first run of this round (recorded in the transcript):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          24          65           0          36         100
Swap:            125          23         102
```

`free -g` immediately before the final non-regression run:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          25          59           0          41         100
Swap:            125          23         102
```

`df -h /mnt/1tb_kingston/Tekmerion | tail -1`:

```text
/dev/nvme0n1p1  1.3T  1.2T   72G  95% /mnt/1tb_kingston
```

Available memory was `100` GiB, far above `3 × 3G`. Disk had `72G` free, above
the 3 GB floor. Every command that could allocate meaningful memory ran
sequentially under `tools/cap.sh --timeout 900 3G --`. No cap fired and no
timeout occurred.

The brief allowed about **15 HOL kernel sessions** and **~90 minutes**, with
the rule: if n = 4 does not settle in that budget, stop, record the exact
residual and what was tried, and do not start widths 5–9. This round consumed
more than 15 small HOL compile/link/run sessions while developing and testing
the scratch helper lemmas and the linear assembly test. **The budget gate was
therefore reached before a sound n = 4 route tactic existed.** No sealed
capture was started in this round; widths 5–9 were not started.

Wrapper lines recorded verbatim in this round's terminal transcript. Earlier
exploratory compiles whose stderr was not persisted to a file are not
individually reconstructed; the lines below are the exact wrapper lines that
were observed:

```text
cap.sh: group=1351810 rc=2 sampled_group_peak_rss_kb=31164 max_process_vmhwm_kb=13744
cap.sh: group=1351849 rc=0 sampled_group_peak_rss_kb=30928 max_process_vmhwm_kb=13700
cap.sh: group=1351888 rc=0 sampled_group_peak_rss_kb=29552 max_process_vmhwm_kb=23092
cap.sh: group=1351929 rc=2 sampled_group_peak_rss_kb=157632 max_process_vmhwm_kb=157696
cap.sh: group=1352568 rc=2 sampled_group_peak_rss_kb=159720 max_process_vmhwm_kb=159720
cap.sh: group=1353221 rc=2 sampled_group_peak_rss_kb=157456 max_process_vmhwm_kb=157456
cap.sh: group=1353866 rc=2 sampled_group_peak_rss_kb=159236 max_process_vmhwm_kb=159236
cap.sh: group=1354516 rc=2 sampled_group_peak_rss_kb=159400 max_process_vmhwm_kb=159400
cap.sh: group=1355175 rc=2 sampled_group_peak_rss_kb=159036 max_process_vmhwm_kb=159036
cap.sh: group=1355748 rc=2 sampled_group_peak_rss_kb=156996 max_process_vmhwm_kb=157060
cap.sh: group=1356398 rc=2 sampled_group_peak_rss_kb=159764 max_process_vmhwm_kb=159764
cap.sh: group=1357052 rc=2 sampled_group_peak_rss_kb=158920 max_process_vmhwm_kb=158920
cap.sh: group=1357629 rc=0 sampled_group_peak_rss_kb=30132 max_process_vmhwm_kb=13764
cap.sh: group=1357706 rc=2 sampled_group_peak_rss_kb=158936 max_process_vmhwm_kb=158936
cap.sh: group=1358282 rc=2 sampled_group_peak_rss_kb=31180 max_process_vmhwm_kb=13944
cap.sh: group=1358344 rc=0 sampled_group_peak_rss_kb=31212 max_process_vmhwm_kb=13876
cap.sh: group=1358421 rc=2 sampled_group_peak_rss_kb=160684 max_process_vmhwm_kb=160684
cap.sh: group=1359087 rc=2 sampled_group_peak_rss_kb=159700 max_process_vmhwm_kb=159700
cap.sh: group=1359737 rc=2 sampled_group_peak_rss_kb=160868 max_process_vmhwm_kb=160868
cap.sh: group=1360320 rc=0 sampled_group_peak_rss_kb=31080 max_process_vmhwm_kb=13880
cap.sh: group=1360397 rc=2 sampled_group_peak_rss_kb=159816 max_process_vmhwm_kb=159816
cap.sh: group=1361047 rc=2 sampled_group_peak_rss_kb=159292 max_process_vmhwm_kb=159292
cap.sh: group=1361700 rc=2 sampled_group_peak_rss_kb=158252 max_process_vmhwm_kb=158284
cap.sh: group=1362403 rc=2 sampled_group_peak_rss_kb=158672 max_process_vmhwm_kb=158704
cap.sh: group=1362998 rc=0 sampled_group_peak_rss_kb=31420 max_process_vmhwm_kb=13716
cap.sh: group=1363077 rc=2 sampled_group_peak_rss_kb=1052296 max_process_vmhwm_kb=1052296
cap.sh: group=1365513 rc=2 sampled_group_peak_rss_kb=1051856 max_process_vmhwm_kb=1051856
cap.sh: group=1367365 rc=2 sampled_group_peak_rss_kb=1052520 max_process_vmhwm_kb=1052520
cap.sh: group=1369215 rc=2 sampled_group_peak_rss_kb=159176 max_process_vmhwm_kb=159176
cap.sh: group=1370514 rc=2 sampled_group_peak_rss_kb=159512 max_process_vmhwm_kb=159576
cap.sh: group=1371156 rc=2 sampled_group_peak_rss_kb=158844 max_process_vmhwm_kb=158844
cap.sh: group=1371739 rc=0 sampled_group_peak_rss_kb=29116 max_process_vmhwm_kb=13668
cap.sh: group=1371818 rc=2 sampled_group_peak_rss_kb=160564 max_process_vmhwm_kb=160564
cap.sh: group=1372392 rc=0 sampled_group_peak_rss_kb=30820 max_process_vmhwm_kb=13808
cap.sh: group=1372467 rc=2 sampled_group_peak_rss_kb=158464 max_process_vmhwm_kb=158496
cap.sh: group=1373043 rc=0 sampled_group_peak_rss_kb=31064 max_process_vmhwm_kb=13672
cap.sh: group=1373122 rc=2 sampled_group_peak_rss_kb=159644 max_process_vmhwm_kb=159644
cap.sh: group=1373781 rc=2 sampled_group_peak_rss_kb=159784 max_process_vmhwm_kb=159784
cap.sh: group=1379825 rc=2 sampled_group_peak_rss_kb=158968 max_process_vmhwm_kb=158968
cap.sh: group=1380479 rc=2 sampled_group_peak_rss_kb=159364 max_process_vmhwm_kb=159364
cap.sh: group=1381129 rc=2 sampled_group_peak_rss_kb=159568 max_process_vmhwm_kb=159568
cap.sh: group=1381781 rc=2 sampled_group_peak_rss_kb=159928 max_process_vmhwm_kb=159928
cap.sh: group=1382430 rc=0 sampled_group_peak_rss_kb=159560 max_process_vmhwm_kb=159560
cap.sh: group=1383048 rc=2 sampled_group_peak_rss_kb=31172 max_process_vmhwm_kb=13792
cap.sh: group=1383219 rc=0 sampled_group_peak_rss_kb=100640 max_process_vmhwm_kb=84828
```

The last line (`1383219`) is the final non-regression Python run. The
`1382430` line is the helper-driver run that printed `HELPERS_OK`. The
`1383048` line is the failed `test1.ml` compile (§3).

## 1. Files changed

| path | change |
|---|---|
| `research/receipts/xcii619-montmul-carry.md` | this receipt (new) |

No other tracked file was changed. In particular:

* `tools/dev_corpus_mont.py` was **not** modified;
* `research/dev-corpus/mont/dev_moduli.ml` was **not** modified (no helper
  lemma was added; the XCII.601 double-sum block and the eighteen modulus
  constants are intact);
* the six montmul `.S`/`.o`/query artefacts and `manifest.json` were **not**
  regenerated and are unchanged, so no byte-identity re-emission claim beyond
  the clean tree is needed;
* no file under `src/**`, `tests/**`, `TODO.md`, `README.md`,
  `research/axis-a/**`, `research/dev-corpus/mod/**`, `research/sealed/**`,
  `.bench/s2n-bignum/**`, `.bench/ml_files/**`, `.bench/xcii589/**` or
  `.bench/xcii601/**` was written.

Digests observed at the end of the round (unchanged from XCII.601 for the
helper module and corpus objects):

```text
e93b534ea78a7df29739e06866f2fc41ef277654c6bec562cbdcd71d0ce135d4  research/dev-corpus/mont/dev_moduli.ml
ffe9ded808b5aa5b69101a942d18d60094f1fddc802cb42b18b9fe91c54bda07  tools/dev_corpus_mont.py
81a432bf8f380a89511770687f92b493b12c678805c081a8b7ef854d89ff862b  research/dev-corpus/mont/bignum_montmul_dev_n4.o
3b2f1d1e179643d3d5158e2e716a525f3f57491db4d0ae6af838446e973e54ab  research/dev-corpus/mont/query_montmul_n4.txt
2b8a2221dd03c2c92015b5ae5a8419e5e6fff3a93fce68db24cebfbd510fdcb6  research/dev-corpus/mont/manifest.json
```

All scratch work stayed under git-ignored `.bench/xcii619/`, including the
analysis scripts, the helper scratch library `.bench/xcii619/gen4/`, the copied
non-regression harness `.bench/xcii619/nonreg.py`, its log
`.bench/xcii619/nonreg.log`, and its answers under
`.bench/xcii619/nonreg/`.

## 2. What was tried at width 4

### 2.1 Existing sealed-capture residual

The existing scratch artefacts named in the brief were verified present under
`.bench/xcii601/` and `.bench/xcii589/`:

* `.bench/xcii601/recur_n4_generic.tactic` (generic double-sum route);
* `.bench/xcii601/recur-n4b/verdict.transcript` and
  `.bench/xcii601/recur-n4b.log`;
* `.bench/xcii589/arm-manifest.json`, `.bench/xcii589/nonreg.py`,
  `.bench/xcii589/lemmas.ml`, `.bench/xcii589/lp/` and captures.

The XCII.589/XCII.601 linear analysis was re-checked with the scratch scripts
under `.bench/xcii619/` (`parse_sys.py`, `rank_full.py`, `rank_signed.py`,
`quotient.py`, `span_test.py`, `span2.py`, `span3.py`, `prod_span.py`,
`sound_classify.py`, `round_id.py`, `lp_check*.py`, `interpret.py`). The
results are consistent with the earlier receipts:

* the product assembly is closed by the generic double-sum lemma
  `SUM_MUL_SUM_WEIGHTED`; it is not the remaining obstruction;
* the captured route target has an out-of-span carry/top residual under the
  sound facts (XCII.589 §12.2/§13.3 records baseline `132/133`, strict sound
  `179/180`, generous `270/271`);
* each reduction round's lower-limb identity closes in the exact linear span
  only when the `q_i*C` split, the low pins and the round borrow/carry facts
  are present; the route target additionally needs the terminal borrow
  `carry_s235` and the top/reduction carry chain;
* a scratch test assuming all eleven top carries zero plus the product-cell
  carry zeros and pins placed the target in the algebraic span, but **that
  assumption is not a sound derivation of those eleven top carries in the
  route**. It therefore is not a kernel close and was not turned into a
  sealed-capture tactic.

The XCII.611 parametric telescope `DEV_WC_TEL_N` / `DEV_TERMINAL_CARRY_ZERO_N`
was read in `research/dev-corpus/mod/dev_moduli_mod.ml`. It was not added to
the mont helper module, because no mont-module composition/tactic using it was
completed. The mont `dev_moduli.ml` remains at the XCII.601 state (digest
`e93b534e…`).

### 2.2 Scratch kernel-checked helper lemmas

File `.bench/xcii619/gen4/helpers.ml` (compiled and linked with the approved
`.bench/xcii34/gen/x25_prelude_arm` and `x25_defs`, using the stamped
`.bench/hol-light-stamp3` toolchain). The following lemmas were kernel-checked
in that one helper session; they are **scratch only** (not in a tracked helper
module, not committed).

Bounds and bitval facts:

```ocaml
VAL_LT_B_NUM   : !w:int64. val w < 18446744073709551616
VAL_LT_B_REAL  : !w:int64. &(val w) < &18446744073709551616
VAL_LE_NUM     : !w:int64. val w <= 18446744073709551615
VAL_LE_REAL    : !w:int64. &(val w) <= &18446744073709551615
VAL_PROD_LE    : !x y:int64. val x * val y <= 18446744073709551615 * 18446744073709551615
VAL_PROD_LE_REAL : !x y:int64. &(val x) * &(val y) <= &340282366920938463426481119284349108225
BITVAL_LE1_REAL : !b:bool. &(bitval b) <= &1
BITVAL_POS_REAL : !b:bool. &0 <= &(bitval b)
BITVAL_NOT_REAL : !b:bool. &(bitval (~b)) = &1 - &(bitval b)
BITVAL_ZERO_LT1 : !b:bool. &(bitval b) < &1 ==> &(bitval b) = &0
BOUNDARY_ZERO   : !w:int64. &(bitval (2 EXP 64 <= val w + 0)) = &0
```

Product-high bound and reduction pins:

```ocaml
MULHI_LIN :
  !hv lo P:real. hv * &18446744073709551616 + lo = P /\
    &0 <= lo /\ P <= &340282366920938463426481119284349108225
    ==> hv < &18446744073709551615

MULHI_LE :
  !x y hi lo:int64.
    &(val hi) * &18446744073709551616 + &(val lo) = &(val x) * &(val y)
    ==> &(val hi) <= &18446744073709551614

MONT_PIN :
  !K C (t:int64) (l:int64) (q:int64).
    word (val t * K) = l /\ word (val l * C) = q /\ (K * C) MOD 2 EXP 64 = 1
    ==> &(val q) = &(val t)

MONT_SUB_ZERO :
  !s:int64 (c:bool).
    --(&18446744073709551616) * &(bitval c) + &(val s) = &0 /\
    &(val s) < &18446744073709551616
    ==> &(val s) = &0 /\ &(bitval c) = &0
```

Product-cell carry zeros (num and real forms):

```ocaml
MONT_CELL_ZEROS_NUM :
  !hi lo s1 s2 s3 s4 co Tk P b1 b3 c2 c4:num.
    hi * 18446744073709551616 + lo = P ==>
    P <= 340282366920938463426481119284349108225 ==>
    18446744073709551616 * b1 + s1 = lo + co ==> co < 18446744073709551616 ==> b1 <= 1 ==>
    18446744073709551616 * c2 + s2 = hi + b1 ==>
    18446744073709551616 * b3 + s3 = s1 + Tk ==> Tk < 18446744073709551616 ==> b3 <= 1 ==>
    18446744073709551616 * c4 + s4 = s2 + b3
    ==> c2 = 0 /\ c4 = 0

MONT_CELL_ZEROS :
  !x y hi lo s1 s2 s3 s4 co Tk:int64
   (b1:bool) (b3:bool) (c2:bool) (c4:bool).
    &(val hi) * &18446744073709551616 + &(val lo) = &(val x) * &(val y) /\
    &18446744073709551616 * &(bitval b1) + &(val s1) = &(val lo) + &(val co) /\
    &18446744073709551616 * &(bitval c2) + &(val s2) = &(val hi) + &(bitval b1) /\
    &18446744073709551616 * &(bitval b3) + &(val s3) = &(val s1) + &(val Tk) /\
    &18446744073709551616 * &(bitval c4) + &(val s4) = &(val s2) + &(bitval b3)
    ==> &(bitval c2) = &0 /\ &(bitval c4) = &0
```

Top-add and top-borrow helpers:

```ocaml
MONT_TOP_ADD_ZERO :
  !w s:int64 (c:bool) (b:bool) K:real.
    &(val w) <= K /\ K + &1 < &18446744073709551616 /\
    &18446744073709551616 * &(bitval c) + &(val s) = &(val w) + &(bitval b)
    ==> &(bitval c) = &0

MONT_TOP_ADD_ZERO2 :
  !w s:int64 (c:bool) (b:bool) K:real.
    &(val w) <= K /\ K + &1 < &18446744073709551616 /\
    &18446744073709551616 * &(bitval c) + &(val s) = &(val w) + &0 + &(bitval (~b))
    ==> &(bitval c) = &0

MONT_TOP_BORROW_ZERO :
  !s:int64 (c:bool).
    &(val s) - &18446744073709551616 * &(bitval c) + &1 > &0
    ==> &(bitval c) = &0
```

The helper session printed, verbatim:

```text
BEFORE_1
BEFORE_2
DONE_BITVAL_ZERO_LT1
DONE_BOUNDARY_ZERO
BEFORE_4
BEFORE_5
BEFORE_6
BEFORE_7
CELL_NUM_OK
CELL_OK
TOP1_OK
TOP2_OK
TOPB_OK
HELPERS_OK
DONE_MONT_TOP_BORROW_ZERO
cap.sh: group=1382430 rc=0 sampled_group_peak_rss_kb=159560 max_process_vmhwm_kb=159560
```

The debug `BEFORE_*`/`DONE_*` markers remain in the scratch file; they are
harmless and the file is git-ignored.

### 2.3 Failed assembly-test compile (negative result)

`.bench/xcii619/gen4/test1.ml` was generated as a scratch test that took the
156 parsed real equality facts from the n = 4 failure goal, rewrote the
accumulator equations through `ACCUMULATOR_DEFAULT_REWRITE_RULE`, and added
assumed pins, low zeros, product-cell carry zeros, eleven top-carry zeros and
complement equalities, then asked `REAL_ARITH` for the route target.

**It did not compile, and therefore never ran the kernel or checked the
target.** The exact compile failure was:

```text
Error: Unbound value REAL_ADD_RZERO
Hint: Did you mean REAL_ABS_ZERO, REAL_MUL_RZERO or REAL_SUB_RZERO?
cap.sh: group=1383048 rc=2 sampled_group_peak_rss_kb=31172 max_process_vmhwm_kb=13792
```

Two further reasons make this test non-decisive even after fixing the typo:
the eleven top-carry zero assumptions were inserted as hypotheses rather than
derived from the captured accumulator chain, and the pins/low zeros were
likewise assumptions in that scratch test. No claim of closure is made from
it.

### 2.4 Sealed capture

No new sealed capture was run in this round. The route tactic was not changed
to incorporate a sound derivation of the missing carries, and the budget gate
was reached. The last sealed capture remains XCII.601 `recur-n4b`; its verdict
and residual are the exact current residual because the route and helper module
are unchanged.

## 3. Exact sealed-capture residual at n = 4 (from XCII.601 `recur-n4b`)

Verdict: `=FAIL` (adjudicator REFUSED, tactic exception); `status=checked`,
`hyp=0`, `frees=0`, mask `1,2,3` were **not** reached.

Transcript excerpt:

```text
GENERIC_PROD_OK
...
===TACTIC_FAIL recurrence===
...
===TACTIC_FAIL_END===
===TACTIC EXCEPTION===
Failure("REAL_ARITH `...`: linear_ineqs: no contradiction")
```

The exact residual conclusion printed by `===TACTIC_FAIL recurrence===` (277
hypotheses; the goal text is also in `.bench/xcii601/recur-n4b/verdict.transcript`
and `.bench/xcii619/recur_n4b_exception.txt`):

```text
&(a * b +
   2 EXP 256 *
   bignum_of_wordlist [mullo_s172; mullo_s191; mullo_s208; mullo_s223]) =
 &(2 EXP 256 *
   (val sum_s227 +
    2 EXP 64 * val sum_s228 +
    2 EXP 128 * val sum_s229 +
    2 EXP 192 * val sum_s232 +
    2 EXP 256 * val sum_s235) +
   2 EXP 64 *
   (val mulhi_s173 +
    2 EXP 64 * val mulhi_s192 +
    2 EXP 128 * val mulhi_s209 +
    2 EXP 192 * val mulhi_s224) +
   val mullo_s173 +
   2 EXP 64 * val mullo_s192 +
   2 EXP 128 * val mullo_s209 +
   2 EXP 192 * val mullo_s224)
```

Named residual: the `st`/accumulator target needs the sound top/reduction carry
chain. In particular the terminal borrow `sum_s235` / `carry_s235` (fact 216:
`--(&2 pow 64) * &(bitval carry_s235) + &(val sum_s235) = &(val sum_s234) - &1`)
and the reduction low pins `lo(q_i*C) = T_i` are not derived in the generic
route, and the previous rank checks leave the target out of the sound span.
The exact witness recorded in XCII.589 remains
`sum_s235 - 2^64 * bitval(carry_s235)`.

## 4. Per-width table

| n | verdict |
|---|---|
| 4 | **Named residual (not kernel-checked).** No new sealed capture this round; residual is the unchanged XCII.601 `recur-n4b` goal above. Scratch helper lemmas kernel-checked separately in `.bench/xcii619/gen4/helpers.ml`; no sound derivation of all top carries completed. |
| 5 | Not attempted — gated on n = 4 settling (budget stop). |
| 6 | Not attempted — gated on n = 4 settling (budget stop). |
| 7 | Not attempted — gated on n = 4 settling (budget stop). |
| 8 | Not attempted — gated on n = 4 settling (budget stop). |
| 9 | Not attempted — gated on n = 4 settling (budget stop). |

## 5. Exact commands (representative; all HOL/OCaml/emitter work capped)

HOL toolchain environment used by the scratch compile/link/run commands:

```sh
export PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin:/usr/bin:/bin
export CAML_LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs
export LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu
export OCAMLPATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib
export HOLLIGHT_DIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3
H=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3
GEN=/mnt/1tb_kingston/Tekmerion/.bench/xcii619/gen4
PP="camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I \"$H\" pa_j.cmo"
```

Compile/link/run of the scratch helper library:

```sh
cd $GEN && /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- ocamlopt.byte -pp "$PP" -I "$H" -I "$GEN" -I +unix -c helpers.ml -w -a
cd $GEN && /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- ocamlfind ocamlopt -package zarith,unix -linkpkg "$H/hol_lib.cmxa" -I "$H" -I "$GEN" "$GEN/x25_prelude_arm.cmx" "$GEN/x25_defs.cmx" "$GEN/helpers.cmx" -o helpers.exe
cd $GEN && /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- ./helpers.exe
```

Failed test compile:

```sh
cd $GEN && /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- ocamlopt.byte -pp "$PP" -I "$H" -I "$GEN" -I +unix -c test1.ml -w -a
```

Non-regression harness (a copy of `.bench/xcii601/nonreg.py` with only the
output directory changed to `.bench/xcii619/nonreg`):

```sh
sed 's|".bench" / "xcii601" / "nonreg"|".bench" / "xcii619" / "nonreg"|' \
  .bench/xcii601/nonreg.py > .bench/xcii619/nonreg.py
tools/cap.sh --timeout 900 3G -- python3 .bench/xcii619/nonreg.py \
  > .bench/xcii619/nonreg.log 2>&1
```

The sealed-capture command shape was **not** executed in this round; it remains
the XCII.601 shape:

```sh
tools/sealed_capture.sh --task arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT \
  --arch arm --statement research/dev-corpus/mont/query_montmul_n4.txt \
  --library-dir .bench/xcii601/gen --extra-module dev_moduli \
  --sealed-manifest .bench/xcii589/arm-manifest.json \
  --object research/dev-corpus/mont/bignum_montmul_dev_n4.o \
  --answer .bench/xcii619/recur_n4.tactic --exec-ctor ARM_MK_EXEC_RULE \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii619/capture-n4 --cap 3G --timeout 900
```

## 6. Non-regression results

The existing non-regression harness was run from `.bench/xcii619/nonreg.py`
with outputs kept under `.bench/xcii619/nonreg/`. Verbatim output
(`.bench/xcii619/nonreg.log`):

```text
name rc sha bytes
x86_madd                     rc=0 ac6c4c0ed89f6988 169177 want=ac6c4c0ed89f6988 MATCH
arm_demont_p256              rc=0 f9e95c242bebbfd6   1681 want=f9e95c242bebbfd6 MATCH
arm_demont_p256k1            rc=0 0dd3a8169b99fd28   5686 want=0dd3a8169b99fd28 MATCH
arm_demont_sm2               rc=0 43e574f701658515   1680 want=43e574f701658515 MATCH
arm_demont_p521              rc=0 eb8d0c4e6abca7f4   6614 want=eb8d0c4e6abca7f4 MATCH
x86_p256_alt                 rc=0 bd4904baaff7ae9d   2054 want=bd4904baaff7ae9d MATCH
arm_corpus_demont_n4         rc=0 0f873a8de4078e6a   8391 want=0f873a8de4078e6a MATCH
arm_corpus_demont_n5         rc=0 e958d3065c03a230   8959 want=e958d3065c03a230 MATCH
arm_corpus_demont_n6         rc=0 8a7820afc58b5680   9512 want=8a7820afc58b5680 MATCH
arm_corpus_demont_n7         rc=0 0cdda523537122f1  10070 want=0cdda523537122f1 MATCH
arm_corpus_demont_n8         rc=0 afab3a12a03112fc  10633 want=afab3a12a03112fc MATCH
arm_corpus_demont_n9         rc=0 5246160e9df83073  11191 want=5246160e9df83073 MATCH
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
montmul_refuse_n4         rc=1 out_exists=no OK
montmul_refuse_n5         rc=1 out_exists=no OK
montmul_refuse_n6         rc=1 out_exists=no OK
montmul_refuse_n7         rc=1 out_exists=no OK
montmul_refuse_n8         rc=1 out_exists=no OK
montmul_refuse_n9         rc=1 out_exists=no OK
montmul refusals: 6 of 6
cap.sh: group=1383219 rc=0 sampled_group_peak_rss_kb=100640 max_process_vmhwm_kb=84828
```

## 7. Working tree status

`git --no-optional-locks status --short` after writing this receipt:

```text
?? research/receipts/xcii619-montmul-carry.md
```

Branch `staging`, HEAD `ff032b4`. No commit, push, branch switch or tag was
made.
