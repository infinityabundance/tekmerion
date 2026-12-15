# XCII.633 — `cmadd` tail initialisation closed via `p - MIN p n` exit-route split (residual 3 → 1)

**Outcome (one line):** the principal-exit route is split on `p - MIN p n = 0` / `= 1` / `>= 2`, the `= 0` and `= 1` straight-line branches to `pc+126` are kernel-closed, the `>= 2` tail-loop initialisation (`pc+78` → `pc+107`) is kernel-closed using the carried `a < 2^(64n)` and `R11 + CF < 2^64` bounds, and the tail boundary closes by arithmetic, so the **residual drops from 3 to 1** (only the pre-existing `MIN p n = 1` (`pc+1` → `pc+126`) goal remains). All eight new helper lemmas report `hyps=0 mask=[1,2,3]`.

Work branch `staging`, HEAD `5617d9b` (dispatch HEAD). **No commit, push, branch or tag**; changes are left in the working tree. `src/**`, `tests/**`, `TODO.md`, `README.md`, `research/axis-a/**`, `research/sealed/**`, `tools/cmadd_principal_check.ml`, existing receipts and `.bench/s2n-bignum/**` were not modified. The only tracked-tree change is this new receipt; all answer/log/scratch work is in git-ignored `.bench/xcii633/**` (base `.bench/xcii625/main.answer` sha256 `d07884ee58b405eb3aa5dda2808f93175aa44079e7dbfee01cb9bd9815a5e146` copied to `.bench/xcii633/base.answer`).

---

## 0. Resource record

`free -g` at the start of this round (`.bench/xcii633/resources.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          50          32           1          40          75
Swap:            125          34          90
```

Available memory (75 G) was over 3× the 3 G cap. Every HOL process ran one at a time under `tools/cap.sh` (3 G; `--timeout 180` for main1, `--timeout 240` for main2–main19; capture wrapper invoked with `--cap 3G --timeout 180/240`). Peak RSS in the final run was ≈ 0.35 GiB (`364752` KB max process VmHWM), far below 3 G. Three intermediate runs (main6, main7, main9) aborted inside the kernel at `2879–2880 MB` (`Fatal error: allocation failure during minor GC`, rc=134) from aggressive simplifier/arithmetic tactics; those were localised and replaced (see §3) and no cap timeout occurred.

### Verbatim `cap.sh:` lines (all runs this round)

From `.bench/xcii633/main1.log` … `main19.log`:

```text
# main1.log  (compile error: Unbound value CMADD_ROUTE0_HIGH)
cap.sh: group=2326867 rc=2 sampled_group_peak_rss_kb=42400 max_process_vmhwm_kb=42592
cap.sh: group=2326812 rc=1 sampled_group_peak_rss_kb=23296 max_process_vmhwm_kb=6208

# main2.log  (compile error: Unbound value VAL_PN)
cap.sh: group=2327119 rc=2 sampled_group_peak_rss_kb=42532 max_process_vmhwm_kb=42692
cap.sh: group=2327027 rc=1 sampled_group_peak_rss_kb=23460 max_process_vmhwm_kb=6248

# main3.log  (runtime typecheck error: variable top collided with component `top`)
cap.sh: group=2327729 rc=0 sampled_group_peak_rss_kb=308152 max_process_vmhwm_kb=308152
cap.sh: group=2327245 rc=5 sampled_group_peak_rss_kb=39796 max_process_vmhwm_kb=6208

# main4.log  (NUM_RING Failure("find") on 2 EXP 64 / bool var in tail-init algebra lemma)
cap.sh: group=2331537 rc=0 sampled_group_peak_rss_kb=309052 max_process_vmhwm_kb=309052
cap.sh: group=2331044 rc=5 sampled_group_peak_rss_kb=39868 max_process_vmhwm_kb=6308

# main5.log  (same Failure("find") before isolating B = 2 EXP 64)
cap.sh: group=2335546 rc=0 sampled_group_peak_rss_kb=307940 max_process_vmhwm_kb=307940
cap.sh: group=2334824 rc=5 sampled_group_peak_rss_kb=39676 max_process_vmhwm_kb=6228

# main6.log  (route0 simulation and marker reached; allocation failure 2.88 GiB)
cap.sh: group=2339219 rc=134 sampled_group_peak_rss_kb=2879492 max_process_vmhwm_kb=2879492
cap.sh: group=2338733 rc=5 sampled_group_peak_rss_kb=39932 max_process_vmhwm_kb=6220

# main7.log  (same allocation failure after adding route0 branch markers)
cap.sh: group=2345072 rc=134 sampled_group_peak_rss_kb=2879484 max_process_vmhwm_kb=2879484
cap.sh: group=2344586 rc=5 sampled_group_peak_rss_kb=40168 max_process_vmhwm_kb=6264

# main8.log  (new CMADD_WORD_ADD_BITVAL lemma proof unsolved goals)
cap.sh: group=2350999 rc=0 sampled_group_peak_rss_kb=308600 max_process_vmhwm_kb=308600
cap.sh: group=2350505 rc=5 sampled_group_peak_rss_kb=39752 max_process_vmhwm_kb=6212

# main9.log  (same allocation failure after lemma fixed; localised to ASM_ARITH_TAC)
cap.sh: group=2354738 rc=134 sampled_group_peak_rss_kb=2880020 max_process_vmhwm_kb=2880020
cap.sh: group=2354255 rc=5 sampled_group_peak_rss_kb=39796 max_process_vmhwm_kb=6248

# main10.log (split active; route0/1/2 failed: Bad theorem / Length mismatch; residual 4)
cap.sh: group=2360588 rc=0 sampled_group_peak_rss_kb=356040 max_process_vmhwm_kb=356040
cap.sh: group=2360103 rc=5 sampled_group_peak_rss_kb=39912 max_process_vmhwm_kb=6204

# main11.log (route0 CONJ_TAC; route1/2 Length mismatch from unfilled MIN=n branch; residual 4)
cap.sh: group=2366559 rc=0 sampled_group_peak_rss_kb=368204 max_process_vmhwm_kb=368204
cap.sh: group=2366040 rc=5 sampled_group_peak_rss_kb=39800 max_process_vmhwm_kb=6228

# main12.log (route0 p=n No match; route1/2 Accept in ADDREL construction; residual 4)
cap.sh: group=2372358 rc=0 sampled_group_peak_rss_kb=355872 max_process_vmhwm_kb=355872
cap.sh: group=2371833 rc=5 sampled_group_peak_rss_kb=39752 max_process_vmhwm_kb=6212

# main13.log (new VAL_WORD_ADD_BITVAL lemma No match; prelude exception)
cap.sh: group=2377872 rc=0 sampled_group_peak_rss_kb=308084 max_process_vmhwm_kb=308084
cap.sh: group=2377345 rc=5 sampled_group_peak_rss_kb=39912 max_process_vmhwm_kb=6340

# main14.log (route0 closed; route1/2 No match at tail-init algebra; residual 3)
cap.sh: group=2381656 rc=0 sampled_group_peak_rss_kb=364988 max_process_vmhwm_kb=364988
cap.sh: group=2381150 rc=5 sampled_group_peak_rss_kb=39820 max_process_vmhwm_kb=6244

# main15.log (route1/2 algebra No match due right-assoc +; residual 3)
cap.sh: group=2386937 rc=0 sampled_group_peak_rss_kb=362084 max_process_vmhwm_kb=362084
cap.sh: group=2386414 rc=5 sampled_group_peak_rss_kb=39668 max_process_vmhwm_kb=6440

# main16.log (INV9 closed; route0 closed; route1 final branch MATCH_MP_TAC; route2 RIP conditional)
cap.sh: group=2392678 rc=0 sampled_group_peak_rss_kb=365684 max_process_vmhwm_kb=365684
cap.sh: group=2392072 rc=5 sampled_group_peak_rss_kb=39772 max_process_vmhwm_kb=6220

# main17.log (route2 closed; route1 low/FRAME s5 mismatch; residual 2)
cap.sh: group=2398777 rc=0 sampled_group_peak_rss_kb=365196 max_process_vmhwm_kb=365196
cap.sh: group=2398259 rc=5 sampled_group_peak_rss_kb=39848 max_process_vmhwm_kb=6224

# main18.log (all split routes closed; residual 1 — only MIN p n = 1)
cap.sh: group=2404083 rc=0 sampled_group_peak_rss_kb=365460 max_process_vmhwm_kb=365460
cap.sh: group=2403567 rc=5 sampled_group_peak_rss_kb=39712 max_process_vmhwm_kb=6188

# main19.log (final: new lemmas reported hyps=0 mask=[1,2,3]; residual 1)
cap.sh: group=2409435 rc=0 sampled_group_peak_rss_kb=364752 max_process_vmhwm_kb=364752
cap.sh: group=2408920 rc=5 sampled_group_peak_rss_kb=39780 max_process_vmhwm_kb=6656
```

---

## 1. Kernel-checked helper lemmas added to the scratch answer

All proved in the answer prelude and reported in the final kernel run (`main19.log`, kernel `rc=0`):

```text
CMADD_ROUTE0_LOW hyps=0 mask=[1,2,3]
CMADD_FINAL_LOW hyps=0 mask=[1,2,3]
CMADD_FINAL_HIGH hyps=0 mask=[1,2,3]
CMADD_WORD_ADD_BITVAL hyps=0 mask=[1,2,3]
CMADD_VAL_WORD_ADD_BITVAL hyps=0 mask=[1,2,3]
CMADD_NE0_OF_GE2 hyps=0 mask=[1,2,3]
CMADD_NE0_OF_GE1 hyps=0 mask=[1,2,3]
CMADD_TAIL_INIT_ALGEBRA hyps=0 mask=[1,2,3]
```

Exact statements:

```hol
CMADD_ROUTE0_LOW:
  !p d c a b carry:num.
     b < 2 EXP (64 * p) /\
     (b + 2 EXP (64 * p) * carry = d + c * (a MOD 2 EXP (64 * p)))
     ==> (d + c * a) MOD (2 EXP (64 * p)) = b

CMADD_FINAL_LOW:
  !p d c a b carry:num.
     b < 2 EXP (64 * p) /\
     (b + 2 EXP (64 * p) * carry = d + c * a)
     ==> (d + c * a) MOD (2 EXP (64 * p)) = b

CMADD_FINAL_HIGH:
  !p d c a b carry:num.
     b < 2 EXP (64 * p) /\
     (b + 2 EXP (64 * p) * carry = d + c * a)
     ==> (d + c * a) DIV (2 EXP (64 * p)) = carry

CMADD_WORD_ADD_BITVAL:
  !x:int64 (b:bool).
     val x + bitval b < 2 EXP 64
     ==> word_add x (word (bitval b)) = word (val x + bitval b)

CMADD_VAL_WORD_ADD_BITVAL:
  !x:int64 (b:bool).
     val x + bitval b < 2 EXP 64
     ==> val (word_add x (word (bitval b))) = val x + bitval b

CMADD_NE0_OF_GE2:   !x:num. 2 <= x ==> ~(x = 0)
CMADD_NE0_OF_GE1:   !x:num. 1 <= x ==> ~(x = 0)

CMADD_TAIL_INIT_ALGEBRA:
  !Q Q1 B topv R low rest topnew bc d ca:num.
     B = 2 EXP 64 /\ Q1 = Q * B /\
     B * bc + topnew = topv + R /\
     (Q * topv + (low + Q1 * rest)) + Q * R = d + ca
     ==> (Q * topnew + (low + Q1 * rest)) + Q1 * bc = d + ca
```

All XCII.621/622/623/624/625 helpers re-check in the same prelude (`hyps=0 mask=[1,2,3]`): `CMADD_WORD_ADD_WORD`, `CMADD_SUB_NEG_BITVAL`, `CMADD_HIGH_BOUND`, `CMADD_PRES_ALGEBRA`, `CMADD_STORE_STABILITY_CROSS`, `CMADD_LIMBS_NONOVERLAPPING_CROSS`, `CMADD_BIGNUM_NSUM`, `CMADD_BIGNUM_SPLIT_LIMB`, `CMADD_TAIL_ALGEBRA`, `CMADD_SNEXT_BOUND_HARD`, `CMADD_SNEXT_BOUND`.

---

## 2. What changed in the scratch answer

Scratch answer `.bench/xcii633/main.answer` (sha256 `58c0ded09396fa57cafb15fdb18c9440f1d0434ebea85850b5199b78dd0ee21e`, `131590` bytes; generated from `.bench/xcii633/base.answer` by `.bench/xcii633/build.py`). No theorem/goal/lemma statement was weakened.

The principal exit tactic (fifth branch of the principal `ENSURES_WHILE_PADOWN_TAC`) now splits on `p - MIN p n`:

1. **`p - MIN p n = 0` straight-line route (`pc+78` → `pc+126`).** Derives `MIN p n = p` (`MIN <= p` from `MIN`, branch equation), substitutes, then `ENSURES_INIT_TAC "s0"` and keep-steps `jne` (not taken; `ZF` from `RCX = 0`), `adc $0,r11`, `test rdi,rdi`, `je` (taken), `mov r11,rax` to `pc+126`. Uses `BIGDIGITSUM_WORKS_GEN` for `nsum = a MOD 2^(64p)`, `CMADD_ROUTE0_LOW` for `lowdigits`, and on `n <= p` derives `p = n`, `a < 2^(64p)`, `BIGDIGITSUM_WORKS` (`nsum = a`), `CMADD_FINAL_HIGH`, and `CMADD_WORD_ADD_BITVAL` for the return word.
2. **`p - MIN p n = 1` straight-line route (`pc+78` → `pc+126`).** Derives `MIN p n = n` and substitutes `p = n + 1`. Keep-steps through `jne` (not taken), `adc $0,r11`, `test`, `je` (not taken), `add %r11,(mem[n])` (via keep-stepper), `mov $0,r11d`, `inc r10`, `dec rdi`, `je` (taken), `adc $0,r11`, `mov r11,rax`. Splits `bignum` at limb `n` with `CMADD_BIGNUM_SPLIT_LIMB`, frames the single-limb store with `WITHIN_ARRAY_NONOVERLAPPING` + `CMADD_FLIP_WRITES_TAC` + `CMADD_POINTWISE_FRAME`, derives the store algebra with `ACCUMULATE_ADD`/`CMADD_VAL_WORD_ADD_BITVAL`, closes the invariant update with `CMADD_TAIL_INIT_ALGEBRA`, and closes the final `lowdigits`/`highdigits` with `CMADD_FINAL_LOW`/`CMADD_FINAL_HIGH`.
3. **`p - MIN p n >= 2` tail-loop initialisation (`pc+78` → `pc+107`).** Same store/frame algebra as route 1, without substituting `p`; derives `MIN p n = n` and `2 <= p - n`, `word` identities for `RDI` (`p - n - 1`) and `R10` (`n + 1`), resolves the final `je` with an explicit `(p - n <= 1) <=> F` assumption, and closes the tail invariant `read mem + 2^(64*(p - (p-n-1))) * bitval CF = d + c*a` with `CMADD_TAIL_INIT_ALGEBRA` (weight rewritten by `p - (p - n - 1) = n + 1`). The inner `ENSURES_WHILE_PADOWN_TAC` boundary `0 < (p - MIN p n) - 1` is closed by `ASM_ARITH_TAC` from `2 <= p - MIN p n`.

Debug markers (`CMADD_MARK` etc.) remain in the scratch answer; they do not alter any obligation.

---

## 3. Verbatim final kernel output (run main19)

Log `.bench/xcii633/main19.log` (kernel `rc=0`):

```text
H_CMADD_ROUTE0_LOW_OK
H_CMADD_FINAL_LOW_OK
H_CMADD_FINAL_HIGH_OK
H_CMADD_WORD_ADD_BITVAL_OK
H_CMADD_VAL_WORD_ADD_BITVAL_OK
H_CMADD_TAIL_INIT_ALGEBRA_OK
CMADD_ROUTE0_LOW hyps=0 mask=[1,2,3]
CMADD_FINAL_LOW hyps=0 mask=[1,2,3]
CMADD_FINAL_HIGH hyps=0 mask=[1,2,3]
CMADD_WORD_ADD_BITVAL hyps=0 mask=[1,2,3]
CMADD_VAL_WORD_ADD_BITVAL hyps=0 mask=[1,2,3]
CMADD_NE0_OF_GE2 hyps=0 mask=[1,2,3]
CMADD_NE0_OF_GE1 hyps=0 mask=[1,2,3]
CMADD_TAIL_INIT_ALGEBRA hyps=0 mask=[1,2,3]
...
MARK R0_INIT
MARK R0_PRE
MARK R0_S2
MARK R0_S3
MARK R0_S5
MARK R0_FINAL
MARK R0_LOW_START
MARK R0_HIGH_START
MARK R0_H2
MARK R0_H3
MARK R0_H4
MARK R0_H5
MARK R0_H1
MARK R1_START
MARK R1_P2
MARK R1_P3
MARK R1_P4
MARK R1_P5
MARK R1_P6
MARK R1_INIT
MARK R1_PRE
MARK R1_S2
MARK R1_S3
MARK R1_S4
MARK R1_S5
MARK R1_ADDREL
MARK R1_S8
MARK R1_S9
MARK R1_S11
MARK R1_OTHER
MARK R1_FRAME
MARK R1_Q1REL
MARK R1_HSTEP2
MARK R1_HINV3
MARK R1_INV9
MARK R1_FINAL
MARK R1_LOW
MARK R1_HIGH
MARK R1_HIGHDIV
MARK R2_START
MARK R2_P1
MARK R2_P2
MARK R2_P3
MARK R2_P4
MARK R2_P5
MARK R2_INIT
MARK R2_PRE
MARK R2_S2
MARK R2_S3
MARK R2_S4
MARK R2_S5
MARK R2_ADDREL
MARK R2_S8
MARK R2_S9
MARK R2_R11
MARK R2_WADD
MARK R2_JLT
MARK R2_OTHER
MARK R2_FRAME
MARK R2_Q1REL
MARK R2_HSTEP2
MARK R2_HINV3
MARK R2_INV9
===RESIDUAL===
1 subgoal (1 total)
...
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2409435 rc=0 sampled_group_peak_rss_kb=364752 max_process_vmhwm_kb=364752
cap.sh: group=2408920 rc=5 sampled_group_peak_rss_kb=39780 max_process_vmhwm_kb=6656
```

The residual file `.bench/xcii633/main19.residual.txt` has exactly 1 goal (verbatim):

```text
===RESIDUAL===
1 subgoal (1 total)

  0 [`p < 2 EXP 64`]
  1 [`val (word p) = p`]
  2 [`z < 2 EXP 64`]
  3 [`val (word z) = z`]
  4 [`c < 2 EXP 64`]
  5 [`val (word c) = c`]
  6 [`n < 2 EXP 64`]
  7 [`val (word n) = n`]
  8 [`x < 2 EXP 64`]
  9 [`val (word x) = x`]
 10 [`nonoverlapping_modulo (2 EXP 64) (pc,128) (z,8 * p)`]
 11 [`word x = word z \/ nonoverlapping_modulo (2 EXP 64) (x,8 * n) (z,8 * p)`]
 12 [`~(MIN p n = 0)`]
 13 [`MIN p n = 1`]

`ensures x86
 (\s.
      bytes_loaded s (word pc) (BUTLAST bignum_cmadd_tmc) /\
      read RIP s = word (pc + 1) /\
      (read RDI s = word p /\
       read RSI s = word z /\
       read RDX s = word c /\
       read RCX s = word n /\
       read R8 s = word x) /\
      bignum_from_memory (word z,p) s = d /\
      bignum_from_memory (word x,n) s = a)
 (\s.
      read RIP s = word (pc + 126) /\
      bignum_from_memory (word z,p) s = lowdigits (d + c * a) p /\
      (n <= p ==> read RAX s = word (highdigits (d + c * a) p)))
 (MAYCHANGE [RIP; RAX; RDI; RCX; RDX; R9; R10; R11; RBX] ,,
  MAYCHANGE [CF; PF; AF; ZF; SF; OF] ,,
  MAYCHANGE [events] ,,
  MAYCHANGE [memory :> bignum (word z,p)])`
===END===
```

No `CMADD_R0_FAIL`, `CMADD_R1_FAIL`, `CMADD_R2_FAIL`, `CMADD_PINIT_FAIL`, `CMADD_PRES_FAIL`, `CMADD_PBACK_FAIL`, `CMADD_TPRES_FAIL`, `CMADD_TBACK_FAIL`, `CMADD_TERMINAL_FAIL`, or `CMADD_EXIT_ROUTE_REFUSED` line appears in `main19.log`. The capture wrapper still refuses with `MissingVerdict` (`kernel rc=0`, wrapper `rc=5`) because the one pre-existing `MIN p n = 1` subgoal remains.

---

## 4. Run table and failures (verbatim)

Command shape (capture harness; timeout 180 for main1, 240 for main2–main19):

```sh
tools/cap.sh --timeout 240 3G -- .bench/xcii522/capture.sh \
  --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 \
  --statement .bench/xcii522/cmadd.statement.txt \
  --library-dir .bench/xcii34/gen \
  --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
  --answer .bench/xcii633/main.answer --exec-ctor X86_MK_CORE_EXEC_RULE \
  --cap 3G --timeout 240 \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii633/sealed_mainN
```

| run | change | result |
|---|---|---|
| main1 | added helper lemmas, route0/1/2 tactics, exit split | compile error: `Error: Unbound value CMADD_ROUTE0_HIGH` |
| main2 | fixed lemma name; removed HOL label names from simp lists | compile error: `Error: Unbound value VAL_PN` |
| main3 | fixed route2 simp list | runtime `Failure("typechecking error ... top has type ... component ...")` — `top` name collision in new algebra lemma |
| main4 | renamed `top` → `topv` | runtime `Failure("find")` inside `CMADD_TAIL_INIT_ALGEBRA` `NUM_RING` |
| main5 | replaced bool `cf` variable with `bc:num` in algebra lemma | same `Failure("find")`; `2 EXP 64` still inside `NUM_RING` term |
| main6 | added `B = 2 EXP 64` hypothesis to algebra lemma | kernel reached `GOAL R0_GOAL`; `Fatal error: allocation failure during minor GC` (rc=134) |
| main7 | added route0 low/high markers | same allocation failure after `MARK R0_HIGH_START` |
| main8 | added `CMADD_WORD_ADD_BITVAL` proof using `REWRITE_TAC[GSYM VAL_EQ; ...]` | `Failure("TAC_PROOF: Unsolved goals")` in new lemma |
| main9 | lemma proof uses `ASM_SIMP_TAC` with explicit lemmas | same allocation failure in high branch before `R0_H2` (localised to `ASM_ARITH_TAC` on `p = n`) |
| main10 | replaced high-branch arithmetic with `LE_ANTISYM`/`ARITH_RULE`; split markers | **split active**, residual **4**; `CMADD_R0_FAIL: Failure("MATCH_MP_TAC: Bad theorem")`, `CMADD_R1_FAIL: Failure("seqapply: Length mismatch")`, `CMADD_R2_FAIL: Failure("seqapply: Length mismatch")` |
| main11 | attempted `GSYM LE_ANTISYM`; route1/2 branch markers | `CMADD_R0_FAIL: Failure("CONJ_TAC")`; route1/2 `Failure("seqapply: Length mismatch")` (unclosed `MIN = n` proof) |
| main12 | `COND_CASES_TAC` proof of `MIN = n`; route0 `p = n` via `ARITH_RULE` without type annotation; `ADDREL` construction | `CMADD_R0_FAIL: Failure("MATCH_MP_TAC: No match")` (free-variable type of `p = n`); `CMADD_R1_FAIL`/`R2_FAIL: Failure("ACCEPT_TAC")` in `ADDREL` |
| main13 | added `CMADD_VAL_WORD_ADD_BITVAL`, `BND_CARRY`, `p = n:num`, rebuilt `ADDREL` using s0 terms | prelude `Failure("MATCH_MP_TAC: No match")` in new lemma proof |
| main14 | fixed new lemma proof with typed `word` annotation | route0 closed; residual **3**; `CMADD_R1_FAIL: Failure("MATCH_MP_TAC: No match")` and `CMADD_R2_FAIL: Failure("ACCEPT_TAC")` |
| main15 | fixed route2 `JLT` to `n < p`; markers around INV9 | both route1/2 reached `GOAL R1_INV9_PRE`/`R2_INV9_PRE`; `CMADD_R1_FAIL`/`R2_FAIL: Failure("MATCH_MP_TAC: No match")` (right-associative `+` mismatch) |
| main16 | parenthesised algebra lemma conclusion/hypothesis left-associatively | `MARK R1_INV9`, `R2_INV9`; route1 `MATCH_MP_TAC: No match` at final branch; route2 `GOAL R2_GOAL: (if p - n <= 1 then ...)` (RIP conditional) |
| main17 | removed `FRAME` after INV9; added `(p - n <= 1) <=> F` assumption before step9 | route2 closed; residual **2**; route1 `Failure("ACCEPT_TAC")` at final low branch (`s5` vs `s9` memory state) |
| main18 | added `MEM95`/`BND_MEM5`/`INV5`, low branch uses `s5`, high final adds `2 EXP 64` normalization | route1 closed; **residual 1** (only `MIN p n = 1`) |
| main19 | added `report` lines for the eight new lemmas | **kernel rc=0; 8 new lemmas `hyps=0 mask=[1,2,3]`; residual 1** |

Verbatim key failure lines retained in `.bench/xcii633/main*.log`:

```text
main1:  Error: Unbound value CMADD_ROUTE0_HIGH
main2:  Error: Unbound value VAL_PN
main3:  Failure("typechecking error (initial type assignment): top has type ((?271854)list,?271854)component, it cannot be used with type num")
main4:  Failure("find")
main5:  Failure("find")
main6:  Fatal error: allocation failure during minor GC
main7:  Fatal error: allocation failure during minor GC
main8:  Failure("TAC_PROOF: Unsolved goals")
main9:  Fatal error: allocation failure during minor GC
main10: CMADD_R0_FAIL: Failure("MATCH_MP_TAC: Bad theorem")
        CMADD_R1_FAIL: Failure("seqapply: Length mismatch")
        CMADD_R2_FAIL: Failure("seqapply: Length mismatch")
main11: CMADD_R0_FAIL: Failure("CONJ_TAC")
        CMADD_R1_FAIL: Failure("seqapply: Length mismatch")
        CMADD_R2_FAIL: Failure("seqapply: Length mismatch")
main12: CMADD_R0_FAIL: Failure("MATCH_MP_TAC: No match")
        CMADD_R1_FAIL: Failure("ACCEPT_TAC")
        CMADD_R2_FAIL: Failure("ACCEPT_TAC")
main13: Failure("MATCH_MP_TAC: No match")
main14: CMADD_R1_FAIL: Failure("MATCH_MP_TAC: No match")
        CMADD_R2_FAIL: Failure("ACCEPT_TAC")
main15: CMADD_R1_FAIL: Failure("MATCH_MP_TAC: No match")
        CMADD_R2_FAIL: Failure("MATCH_MP_TAC: No match")
main16: CMADD_R1_FAIL: Failure("MATCH_MP_TAC: No match")
main17: CMADD_R1_FAIL: Failure("ACCEPT_TAC")
main18: (no route failures; 1 subgoal)
main19: (no route failures; 1 subgoal)
```

No attempt weakened a theorem or helper statement.

---

## 5. Per-transition status

| transition | status | evidence / residual |
|---|---|---|
| principal initialisation (`pc+1` → `pc+45`) | **kernel-closed** (XCII.621/623, with carried bounds XCII.625) | no `CMADD_PINIT_FAIL`; `P_SRCL7` markers present |
| principal preservation (`pc+45` → `pc+78`) | **kernel-closed** (XCII.623/625) | `MARK SB_1` … `SB_373`; no `CMADD_PRES_FAIL` |
| principal back edge | settled (XCII.590) | no `CMADD_PBACK_FAIL` |
| principal-exit `p - MIN p n = 0` (`pc+78` → `pc+126`) | **kernel-closed this round** | `MARK R0_INIT` … `R0_H1`; no `CMADD_R0_FAIL` |
| principal-exit `p - MIN p n = 1` (`pc+78` → `pc+126`) | **kernel-closed this round** | `MARK R1_START` … `R1_HIGHDIV`; no `CMADD_R1_FAIL` |
| tail initialisation (`pc+78` → `pc+107`, `p - MIN p n >= 2`) | **kernel-closed this round** | `MARK R2_START` … `R2_INV9`; residual goal `pc+78 → pc+107` no longer present |
| tail boundary (`0 < p - MIN p n - 1`) | **kernel-closed this round** | inner `ENSURES_WHILE_PADOWN_TAC` boundary discharged by `ASM_ARITH_TAC` from `2 <= p - MIN p n`; no boundary goal in residual |
| tail preservation (`pc+107` → `pc+117`) | **kernel-closed** (XCII.624) | markers through `TAIL_POSTINV`; no `CMADD_TPRES_FAIL` |
| tail back edge / tail terminal exit | settled (XCII.590/XCII.623–624) | no `CMADD_TBACK_FAIL` / `CMADD_TERMINAL_FAIL` |
| `MIN p n = 1` (`pc+1` → `pc+126`) | **open, sole residual** | residual 1 subgoal |

---

## 6. Files and git state

Files written this round:

* `research/receipts/xcii633-cmadd-tail-init-close.md` (this new receipt)
* `.bench/xcii633/**` (git-ignored scratch): `resources.txt`, `base.answer`, `base.residual.txt`, `build.py`, `main.answer`, `main1.log` … `main19.log`, `main19.residual.txt`, and `sealed_main1/**` … `sealed_main19/**`.

`src/**`, `tests/**`, `tools/cmadd_principal_check.ml`, `research/axis-a/**`, `research/sealed/**`, `TODO.md`, `README.md`, existing receipts and `.bench/s2n-bignum/**` were not modified. Therefore no `cargo build/test/clippy`, no 30-answer non-regression, and no census refresh apply or are claimed.

```text
$ git --no-optional-locks status --short
?? research/receipts/xcii633-cmadd-tail-init-close.md
```

(Scratch `.bench/xcii633/**` is git-ignored.)

---

## 7. Honest boundary

* **Established in-kernel:** the eight new helpers (`hyps=0 mask=[1,2,3]`), together with all XCII.621–625 helpers re-checked; the `p - MIN p n` exit split; both straight-line exit branches (`= 0`, `= 1`) to `pc+126`; the `>= 2` tail-initialisation transition `pc+78 → pc+107`; and the tail boundary arithmetic. The residual is **1 subgoal**, the untouched `MIN p n = 1` (`pc+1` → `pc+126`) obligation.
* **Not established:** no full `BIGNUM_CMADD_CORRECT` verdict; `MIN p n = 1` remains open. No `src/**` change, non-regression, or census refresh. The scratch answer still carries debug marker tactics and per-route fail-closed `CMADD_R*_FAIL` wrappers. Final kernel peak ≈ 0.35 GiB under the 3 G cap; intermediate simplifier blow-ups (main6/7/9) are recorded verbatim above.
