# XCII.149 — the remaining `madd` obligations, emitted and attempted (T11.26.1 / T11.7.1)

**Task.** XCII.148 removed the three named blockers on `arm.bignum_madd`: the carrier
is core `nsum`, the split is scoped to the rule's body variable `i`, and the `P*` rule
receives the pair `P /\ Q` and applies with no tactic exception.  What remained was the
proof plumbing: the inner initial, the per-iteration body, the inner exit, the outer
prologue/epilogue simulations and the outer exit.  This task emits those five
obligations from typed data and the decoded plan, fixes the derivation defects that
made them unprovable, and attempts the close.

**Verdict.** The five obligations are emitted and the partial-range rule applies to the
decoded body **with no tactic exception**.  The close does **not** complete: a sealed
capture leaves **five** residual subgoals (the outer loop's initial, body, back edge and
exit, and the inner-rule bundle of five obligations).  `emit --mode answer` still
refuses (`rc=1`, no `answer.txt`), so the evaluator was not run: no judge `OK`, no
`PROFILE`.  Both `madd` rows stay `superseded`; ledger untouched at **253**.

Four emission defects were found and fixed on the way (none of them the mathematics):

1. **The inner operand index dropped the diagonal start.**  The decoded first operand
   starts at `x[a]` with `a = max(0, k+1-n)` (the `x11` computed at `pc+0x2c..0x30`), so
   its limb index is `a + j`, not `j`.  XCII.147/148 emitted `x[j]*y[k-j]`, which reads
   the wrong limb on every diagonal with `a > 0` (for `m=n=2`, `k=2` gave `x0*y2 = 0`
   instead of `x1*y1`).  `inner_operand_indices` now builds `a + j` and
   `i - (a + j)`, with `a = (i + 1) - n` (truncated `num` subtraction is `max(0, …)`).
2. **The inner entry accumulator named a discarded word.**  The prologue's `ldr x8`
   loads the destination limb (overwriting `x8`), then `adds/adcs/adc` add it with carry;
   the inner loop entry is `V_i + z[i]`, not `l0 + B*h0 + B²*c0`.  XCII.148 emitted the
   `c0` form, so the entry constant was an arbitrary pre-prologue word.  The new
   `inner_entry_accumulator` derives `l0 + B*h0 + z[i]` from the carried endpoint plus
   the destination limb.
3. **The inner invariant did not depend on the loop progress.**  It stated the full
   diagonal at every pass, so the entry obligation asked for the whole sum with an empty
   accumulator.  The partial sum is now `nsum {j | j < extent - p}` for the rule's
   descending remaining count `p`: empty at entry, full at exit.
4. **The `P /\ Q` split put the counter in `Q`.**  The `P*` rule's step precondition is
   `P (i+1)` only, so the counter must be carried in `P`; `Q` is the `ZF` fact the test
   point exposes.  The invariant is now `((accumulator relation) /\ (read X10 s = word p))
   /\ (read ZF s <=> p = 0)`.  The capture's step precondition now fixes `X10`.

---

## 1. Environment (`AGENTS.md` §7)

`free -g` before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          39          52           0          35          86
Swap:            125          34          90
```

`free -g` after the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          39          48           0          38          86
Swap:            125          34          90
```

Cap = `min(12 G, available/3) = min(12 G, 28 G) = 12 G`.  Every cargo, emission, anchor
and kernel run went through `tools/cap.sh`, one process at a time: 8 G for cargo, 4 G
for `emit`/anchors, 12 G for the sealed capture.  No cap was raised; no HOL rebuild; no
network.

Disk:

```
$ df -h /mnt/1tb_kingston
/dev/nvme1n1p1  1.3T  1.1T  153G  88% /mnt/1tb_kingston
```

---

## 2. The decoded body

`llvm-objdump -d --arch-name=aarch64 .bench/s2n-bignum/arm/generic/bignum_madd.o`
(1-based decoded steps):

```
 5  0x10  ldr  x8, [x1, x9, lsl #3]        ; destination limb z[k]
 6  0x14  adds x6, x6, x8
 7  0x18  adcs x7, x7, xzr
 8  0x1c  adc  x8, xzr, xzr
 9  0x20  add  x11, x9, #1
10  0x24  cmp  x11, x2                       ; m
11  0x28  csel x12, x11, x2, lo              ; b = min(k+1, m)
12  0x2c  subs x11, x11, x4                  ; n
13  0x30  csel x11, x11, xzr, hs             ; a = max(0, k+1-n)
14  0x34  subs x10, x12, x11                 ; N = b - a
15  0x38  b.ls 0x74                           ; zero-trip when N = 0
16  0x3c  lsl  x14, x11, #3                  ; &x[a]
17  0x40  add  x14, x14, x3
18  0x44  sub  x15, x9, x12                  ; k - b
19  0x48  lsl  x15, x15, #3
20  0x4c  add  x15, x15, x5                  ; &y[k-b]
21  0x50  ldr  x11, [x14], #8                ; x[a + s]
22  0x54  ldr  x12, [x15, x10, lsl #3]       ; y[k - a - s]
23  0x58  mul  x13, x11, x12
24  0x5c  umulh x11, x11, x12
25  0x60  adds x6, x6, x13
26  0x64  adcs x7, x7, x11
27  0x68  adc  x8, x8, xzr
28  0x6c  subs x10, x10, #1
29  0x70  b.ne 0x50
30  0x74  str  x6, [x1, x9, lsl #3]          ; z'[k] = x6
31  0x78  mov  x6, x7
32  0x7c  mov  x7, x8
33  0x80  add  x9, x9, #1                    ; k+1
34  0x84  cmp  x9, x0                         ; p
35  0x88  b.lo 0x10
36  0x8c  mov  x0, x6                         ; C_RETURN
37  0x90  ret
```

Decoded ranges: prologue `(5--20)`, inner `(21--29)`, epilogue `(30--34)`.

The accumulator is three words inside the body (`A = x6 + B·x7 + B²·x8`) and two words
at the outer head (`V = x6 + B·x7`, because the epilogue rotates `x7,x8` into `x6,x7`).
The prologue turns `V` into `A = V + z[k]` (the `ldr` overwrites `x8`, then the
`adds/adcs/adc` propagate the carry); the inner loop adds `Σ x[a+s]·y[k-a-s]`; the
epilogue splits `A = z'[k] + B·V'`.

---

## 3. The five emitted obligations (verbatim, from `emit149-final.log`)

Emitted by `PositionalRelation::discharge_obligations` (inner initial, inner body,
inner exit, outer prologue/epilogue, outer exit).  They are obligations, not a closed
proof, and they are generated from the typed relation, the decoded plan and the decoded
body ranges; `n` and the offsets are parameters, not literals.

```
(* (1) inner initial obligation (progress 0): the decoded prologue steps establish *)
(*     (val (read X6 s) + 2 EXP 64*val (read X7 s) + 2 EXP (2 * 64)*val (read X8 s) = 2 EXP 64*h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * (i))))) s) + nsum {j | j < 0} (\j. (val (read (memory :> bytes64 (word_add (word x) (word (8 * ((((i + 1) - n) + j)))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * ((i - (((i + 1) - n) + j))))))) s)))) /\ (read X10 s = word (MIN (i + 1) m) - ((i + 1) - n)) *)
(* the empty partial sum is core `NSUM_CLAUSES_NUMSEG_LT`; the accumulator constant *)
(* is the derived inner-entry value (carried ``l0 + B*h0`` plus the loaded destination limb). *)
(* (2) inner body step, decoded instructions 21--28 (ldr; ldr; mul; umulh; adds; adcs; adc; subs) *)
(*     before: val (read X6 s) + 2 EXP 64*val (read X7 s) + 2 EXP (2 * 64)*val (read X8 s) = 2 EXP 64*h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * (i))))) s) + nsum {j | j < ((MIN (i + 1) m) - ((i + 1) - n)) - (p)} (\j. (val (read (memory :> bytes64 (word_add (word x) (word (8 * ((((i + 1) - n) + j)))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * ((i - (((i + 1) - n) + j))))))) s))) *)
(*     after : val (read X6 s) + 2 EXP 64*val (read X7 s) + 2 EXP (2 * 64)*val (read X8 s) = 2 EXP 64*h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * (i))))) s) + nsum {j | j < ((MIN (i + 1) m) - ((i + 1) - n)) - (p - 1)} (\j. (val (read (memory :> bytes64 (word_add (word x) (word (8 * ((((i + 1) - n) + j)))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * ((i - (((i + 1) - n) + j))))))) s))) *)
ENSURES_INIT_TAC "s0" THEN ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [1;2;3;4;5;6;7;8;9] (1--8) THEN
ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[GSYM ACCUMULATE_ADC; GSYM ACCUMULATE_MUL]
(* the product and the carry window are the setup's ACCUMULATE_* lemmas; no arithmetic is restated *)
(* (3a) inner exit, zero-trip (N = 0): the diagonal is empty, so the partial sum is 0 *)
(*     val (read X6 s) + 2 EXP 64*val (read X7 s) + 2 EXP (2 * 64)*val (read X8 s) = 2 EXP 64*h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * (i))))) s) + nsum {j | j < 0} (\j. (val (read (memory :> bytes64 (word_add (word x) (word (8 * ((((i + 1) - n) + j)))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * ((i - (((i + 1) - n) + j))))))) s))) *)
ASM_REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT]
(* (3b) inner exit, general: the full diagonal accumulator is carried out at p = 0 *)
(*     (val (read X6 s) + 2 EXP 64*val (read X7 s) + 2 EXP (2 * 64)*val (read X8 s) = 2 EXP 64*h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * (i))))) s) + nsum {j | j < (MIN (i + 1) m) - ((i + 1) - n)} (\j. (val (read (memory :> bytes64 (word_add (word x) (word (8 * ((((i + 1) - n) + j)))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * ((i - (((i + 1) - n) + j))))))) s)))) /\ (read X10 s = word 0) -> outer invariant at i + 1 *)
(* (4a) outer prologue pc + 0x10 -> pc + 0x50: decoded steps 5--20 consume the destination limb and build the diagonal window *)
ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [1;2;3;4;5;6;7;8;9;10;11;12;13;14;15;16] (1--16) THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[]
(* (4b) outer epilogue pc + 0x70 -> pc + 0x84: fall-through `b.ne`, store the low limb, rotate the carried pair *)
ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [1;2;3;4;5] (1--6) THEN REWRITE_TAC[LOWDIGITS_CLAUSES; BIGNUM_FROM_MEMORY_STEP] THEN ASM_REWRITE_TAC[]
(* (5) outer exit at i = p: at pc + 0x84 the invariant gives C_RETURN = x6 = V_p, with V_p < B under m + n <= p; the terminal bridge follows *)
(* terminal bridge: the exact exit goal shape *)
(*   bignum_from_memory(z,val p) = lowdigits (a * b + c) (val p) *)
REWRITE_TAC[BIGNUM_FROM_MEMORY_EQ_LOWDIGITS] THEN
MP_TAC(ISPECL [`a:num`; `m:num`] BIGDIGITSUM_WORKS) THEN
MP_TAC(ISPECL [`b:num`; `n:num`] BIGDIGITSUM_WORKS) THEN
REWRITE_TAC[NSUM_NSUM_PRODUCT; FINITE_NUMSEG_LT] THEN
MATCH_MP_TAC NSUM_SUPERSET THEN
REWRITE_TAC[SUBSET; LOWDIGITS_CLAUSES; FINITE_NUMSEG_LT] THEN
REPEAT STRIP_TAC THEN ASM_ARITH_TAC
```

The genuine/cheated split is unchanged from XCII.140: `BIGDIGITSUM_WORKS` is proved
upstream in `common/bignum.ml` (the retrieve prefix's copy is `CHEAT_TAC`), and
`NSUM_NSUM_PRODUCT` / `NSUM_SUPERSET` / `NSUM_CLAUSES_NUMSEG_LT` are genuine core.  The
product (`mul`/`umulh`) is `ACCUMULATE_MUL`; the carry window (`adds/adcs/adc`) is
`ACCUMULATE_ADC`; neither is restated.  `SINGLE_LIMB_*` is the x86 error-bounded form and
is not used by this ARM proof.

The lowered inner invariant the rule receives (from the same log) is

```
ENSURES_WHILE_PADOWN_TAC `(MIN (i + 1) m) - ((i + 1) - n):num` `0`
  `pc + 0x50` `pc + 0x70`
  `\p:num s.
      ((val (read X6 s) + 2 EXP 64*val (read X7 s) + 2 EXP (2 * 64)*val (read X8 s)
        = 2 EXP 64*h0 + l0
          + val (read (memory :> bytes64 (word_add (word z) (word (8 * (i))))) s)
          + nsum {j | j < ((MIN (i + 1) m) - ((i + 1) - n)) - (p)}
              (\j. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((((i + 1) - n) + j)))))) s)
                * val (read (memory :> bytes64 (word_add (word y) (word (8 * ((i - (((i + 1) - n) + j))))))) s)))
       /\ (read X10 s = word p))
      /\ (read ZF s <=> p = 0)`
```

---

## 4. The close attempt

### 4.1 `emit --mode answer` (the brief's exact command)

```
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii149/madd/wd \
    --name arm.bignum_madd.BIGNUM_MADD_CORRECT
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out ../../.bench/xcii149/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/answer.txt
emit_rc=1        answer.txt ABSENT
```

Because `answer.txt` is absent, `combine-answer-and-setup.py` and `run-answers.sh` were
correctly **not** run: no judge `OK`, no `PROFILE`, no answer size/SHA.

### 4.2 Sealed capture

The candidate (`.bench/xcii149/madd/candidate_obligations.txt`) destructures the
statement, splits `p = 0`, applies `ENSURES_WHILE_UP_TAC` over `p` (`pc+0x10`/`pc+0x84`),
and in the body applies `ENSURES_WHILE_PADOWN_TAC` **directly** to the body goal with the
invariant above (no `ENSURES_SEQUENCE_TAC`).  Run against the stamp3 kernel + genuine
prelude (`capture.sh`; the upstream proof file is not read):

```
$ .bench/xcii149/madd/capture.sh .bench/xcii149/madd/candidate_obligations.txt
rc=0
===RESIDUAL===
5 subgoals (5 total)
```

There is **no tactic exception**.  The five subgoals are (common frame elided: the
`p,m,n,z,x,y` bounds, the `C_ARGUMENTS`/`ALL nonoverlapping` facts, and `~(p = 0)`):

**(1) outer loop exit** `pc+132 -> pc+144`:

```
ensures arm
 (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\
      read PC s = word (pc + 132) /\
      2 EXP (64 * p) * (2 EXP 64 * val (read X7 s) + val (read X6 s)) +
      bignum_from_memory (word z,p) s =
      c + nsum {x9 | x9 < p}
           (\x9. 2 EXP (64 * x9) *
                 nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)}
                      (\k1. val (read (memory :> bytes64
                              (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s) *
                            val (read (memory :> bytes64
                              (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s))))
 (\s. read PC s = word (pc + 144) /\
      bignum_from_memory (word z,p) s = lowdigits (a * b + c) p /\
      (m + n <= p
       ==> 2 EXP (64 * p) * val (read X0 s) +
           bignum_from_memory (word z,p) s = a * b + c))
 C
```

**(2) outer back edge** `forall i. 0 < i /\ i < p /\ ... ==> pc+132 -> pc+16`, preserving
the invariant at `i`.

**(3) the inner-rule bundle** (the `PADOWN` rule's side condition and four ensures):

```
0 < MIN (i + 1) m - ((i + 1) - n) /\
 ensures arm                                                  (* (3.1) initial, pc+16 -> pc+80 *)
  (\s. ... inv i ... /\ val (read X6 s) = l0 /\ val (read X7 s) = h0)
  (\s. read PC s = word (pc + 80) /\
       val (read X6 s) + 2 EXP 64*val (read X7 s) + 2 EXP (2*64)*val (read X8 s) =
       2 EXP 64*h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * i))))) s
       + nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - (MIN (i + 1) m - ((i + 1) - n))}
              (\j. x[((i + 1) - n) + j] * y[i - ((i + 1) - n) - j]) /\
       read X10 s = word (MIN (i + 1) m - ((i + 1) - n)))
  C /\
 (forall i'. 0 <= i' /\ i' < N_i /\ ...
   ==> ensures arm                                           (* (3.2) per-iteration body, pc+80 -> pc+112 *)
        (\s. ... acc = A0 + nsum {j | j < N_i - (i' + 1)} (\j. x[a+j]*y[i-a-j]) /\
             read X10 s = word (i' + 1))
        (\s. ... (acc = A0 + nsum {j | j < N_i - i'} (\j. x[a+j]*y[i-a-j]) /\
                  read X10 s = word i') /\ (read ZF s <=> i' = 0))
        C) /\
 (forall i'. 0 < i' /\ ... ==> ensures arm                   (* (3.3) back edge, pc+112 -> pc+80 *)
        (\s. ... (acc = A0 + nsum {j | j < N_i - i'} (...)) /\ read X10 s = word i') /\
        (read ZF s <=> i' = 0))
        (\s. ... acc = A0 + nsum {j | j < N_i - i'} (...) /\ read X10 s = word i')
        C) /\
 ensures arm                                                 (* (3.4) inner exit, pc+112 -> pc+132 *)
  (\s. ... (acc = A0 + nsum {j | j < N_i} (\j. x[a+j]*y[i-a-j]) /\ read X10 s = word 0) /\
       (read ZF s <=> 0 = 0))
  (\s. ... outer invariant at i + 1)
  C
where  a = (i + 1) - n,  N_i = MIN (i + 1) m - ((i + 1) - n),  A0 = l0 + B*h0 + z[i]
```

**(4) outer loop initial** `pc -> pc+16`: from the full precondition, the preamble
`cbz; mov x6,xzr; mov x7,xzr; mov x9,xzr` establishes the invariant at `k = 0`.

**(5) the `p = 0` case** `pc -> pc+144`: the `cbz x0` at `pc` jumps straight to the end;
the postcondition with `p = 0` (both `bignum_from_memory(z,0) = 0 = lowdigits(...)0`).

The full verbatim transcript (485 lines, including every hypothesis) is
`.bench/xcii149/madd/residual_obligations.txt` (git-ignored); the goal terms above are
transcribed from it.

---

## 5. Six anchors byte-identical

`emit` and `emit_x86` rebuilt from this tree, then all six anchors re-emitted, one capped
process at a time, into `/tmp/anchors149/` (nothing under `.bench/s2n-bignum-bench` was
written):

```
$ sha256sum /tmp/anchors149/{arm_add,arm_sub,x86_add,x86_sub,x86_add_windows,x86_sub_windows}.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt           (376129 B)
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt           (376644 B)
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt           (372319 B)
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt           (376452 B)
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt   (373177 B)
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt   (377206 B)
```

All six match the published identities and byte counts.

---

## 6. Tests and clippy

`cargo test --offline` (all suites; `.bench/xcii149/madd/cargo-test.log`):

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 2400 8G -- cargo test --offline
test result: ok. 121 passed; 0 failed; 0 ignored; ...   (tools_arith_derive)
... 104 `test result: ok` lines, every suite 0 failed ...
test accepted_count_matches_the_verdict_csvs ... ok
cap.sh: group=2689520 rc=0 sampled_group_peak_rss_kb=3419268 max_process_vmhwm_kb=1023872
```

`accepted_count_matches_the_verdict_csvs` passes, so the ledger is untouched at **253**.

New/changed tests in `tests/tools_arith_derive.rs`:

- `the_inner_operand_indices_are_derived_from_the_decoded_addresses` now pins the
  diagonal-start offset: `x` index `(i+1)-n + j`, `y` index `i - ((i+1)-n + j)`.
- `the_inner_summary_lowers_the_operands_at_their_derived_indices` pins the offset limbs
  and the derived destination-limb term.
- `the_inner_recursion_emits_the_paired_invariant_the_p_rule_requires` pins
  `(relation /\ counter) /\ (ZF <=> p = 0)`, the ghosts `l0/h0`, the absence of `c0`, and
  the progress-dependent bound.
- `the_five_madd_obligations_are_emitted_from_the_decoded_plan` pins the five sections,
  the `ACCUMULATE_*` citations, `NSUM_CLAUSES_NUMSEG_LT`, the derived indices, the
  terminal bridge, and that the emission follows the decoded ranges (mutating the
  epilogue range or `n` changes the text).

Clippy:

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 8G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s)
cap.sh: group=2698620 rc=0 sampled_group_peak_rss_kb=2273308 max_process_vmhwm_kb=667456
```

rc = 0, no warning.

---

## 7. Code change

| file | change |
|---|---|
| `src/tools/arith_derive/positional.rs` | `IndexExpr::Term` (a raw surrounding term); `inner_operand_indices(index, len_n)` derives `a + j` / `i - (a + j)` with `a = (i+1)-n`; `inner_summary_lowered` takes an explicit partial-sum bound and derives the inner-entry accumulator; `inner_entry_accumulator` (`V + z[i]`); `inner_recursion_lowered` emits `(relation /\ counter) /\ (ZF <=> p = 0)` with the progress-dependent sum; new `inner_initial_obligation`, `inner_body_obligation`, `inner_exit_obligation`, `outer_prologue_obligation`, `outer_epilogue_obligation`, `outer_exit_obligation`, `discharge_obligations`; `StateRoleMap::lower_flag` |
| `src/tools/emit.rs` | the `VarArith::Madd` arm passes `kernel.len_n` to the derived indices and emits `discharge_obligations`; the stale XCII.148 diagnostic sentence is refreshed.  24 insertions, 1 deletion, confined to the arm |
| `tests/tools_arith_derive.rs` | the offset and obligation tests above (+174/−26) |

`git diff --stat` (final):

```
 src/tools/arith_derive/positional.rs | 358 +++++++++++++++++++++++++++++++++++----
 src/tools/emit.rs                    |  24 +-
 tests/tools_arith_derive.rs          | 200 +++++++++++++++++++++++++++++++----
 3 files changed, ...
```

No whole-file reformat of `emit.rs`: the change is 24 lines in the madd arm; no anchor
path reaches it.

---

## 8. What this does **not** prove

- **No answer was emitted.** `emit --mode answer` refuses (`rc=1`), so the evaluator was
  not run: no judge `OK`, no `PROFILE`, no answer size/SHA.
- **The body is not closed.** The `P*` rule applies with no exception, but the five
  residual subgoals (§4.2) are still unproved; in particular the per-iteration body's
  arithmetic (from `P (i+1)` to `P i /\ Q i`) and the prologue/epilogue simulations are
  emitted, not discharged.
- **The four derivation defects are corrected, not merely re-stated.** The XCII.147/148
  emission read the wrong inner limb when `a > 0`, named `B²·c0` instead of `z[i]`, used
  the full diagonal at every pass, and put the counter in `Q`.  The receipt records the
  corrections; the applied rule now reaches the intended obligations.
- **Scope.** Base `B = 2^64`, `p` a 64-bit word count, equality case `m+n <= p`.  Nothing
  is claimed for `m+n > p` beyond the `lowdigits` clause.
- **Rows.** Both `madd` rows stay `superseded`; the ledger is untouched at 253.

## 9. Reproduce

```
$ free -g
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii149/madd/wd \
    --name arm.bignum_madd.BIGNUM_MADD_CORRECT
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out ../../.bench/xcii149/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/answer.txt  # rc=1, absent
$ .bench/xcii149/madd/capture.sh .bench/xcii149/madd/candidate_obligations.txt  # 5 subgoals, no exception
$ sha256sum /tmp/anchors149/*.txt
$ tools/cap.sh --timeout 2400 8G -- cargo test --offline
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 8G -- \
    cargo clippy --offline --all-targets -- -D warnings
```
