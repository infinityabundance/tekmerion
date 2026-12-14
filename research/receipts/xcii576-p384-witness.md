# XCII.576 — the p384 Montgomery close as a quotient witness

Branch `staging`, starting HEAD `0f3cb44`, tree clean. No commit, push, branch
switch or tag was made. Allowed writes only: `src/tools/emit.rs` and this
receipt; scratch under `.bench/xcii576/**` (git-ignored). Nothing under
`research/axis-a/**`, `research/sealed/**`, `coverage.csv`, `TODO.md`,
`README.md`, the other `src/` files, `.bench/s2n-bignum/**` or `.bench/ml_files/**`
was touched, and no human proof (`proofs/`, `*.ml` proof) was read. p384
exposure remains `unknown`.

## 0. Resource record

* `free -g` before the first run: `total 125 used 36 free 66 available 88`
  (≥ 3× every cap used). Later check: `available 86`.
* Every allocating command through `tools/cap.sh`:
  * cargo test / debug build: `tools/cap.sh 8G -- cargo …`;
  * release build: `tools/cap.sh 16G -- cargo build --release --offline --bin emit --bin emit_x86`;
  * each HOL capture: `tools/cap.sh --timeout 900 6G -- tools/sealed_capture.sh …`,
    one process, `--cap 6G`. No cap fired; no `12G` run was needed.
* Kernel captures: **2** (budget 8), each one process, `-j1`:

  ```
  capture-diag-rawacc   cap.sh: group=2612313 rc=5 sampled_group_peak_rss_kb=39868 max_process_vmhwm_kb=6264
  capture-p384-witness  cap.sh: group=2632136 rc=5 sampled_group_peak_rss_kb=39852 max_process_vmhwm_kb=6228
  ```

  (the inner kernel process is the `rc=0` line in the receipt body; the outer
  wrapper reports the adjudicator's `rc=5`).

## 1. The exact residual before the change

XCII.572 / XCII.572b / XCII.572c all end at the same place: the emitted answer
(for `emit_x86`, `a81faf22308208c106ebf22c385528c036e46505fa0828c72ecfaf7afa8db881`,
1972 B) leaves `BOUNDER_TAC[]` to prove the cleared bound

```
2^768·(2^384·t − a) ≤ 2^768·(2^384−1)·p_384
```

over the 18 distinct `int64` words `mullo_s{12,30,48,66,84,102}`,
`sum_s{18,27,36,45,54,63,72,81,90,9}` and `x_0`. That inequality is **false**
under independent word bounds (`BOUNDER` max LHS exceeds RHS by ~463 digits,
XCII.572b §16), so `BOUNDER_TAC` returns `NO_TAC`, the wrapper reverts, and the
`===RESIDUAL===` in the transcript is the *whole postcondition* (`forall z x a
pc. … ensures …`). The congruence branch is never reached.

## 2. The witness expression and where it comes from

The p384 `demont` fold is the s2n-bignum special-prime routine; each round
computes the low limb `u = d + (d << 32)` (the x86 triple
`mov d,w ; shl w,0x20 ; add w,d`), then multiplies `u` by the two decoded
field constants `0xffffffff00000001` and `0xffffffff`. The Montgomery quotient
is the wordlist of those six `u` limbs:

```
q = bignum_of_wordlist[sum_s9; sum_s27; sum_s45; sum_s63; sum_s81; sum_s99]
```

and the algorithm's exact integer relation is

```
2 EXP 384 * t = a + p_384 * q ,   q < 2 EXP 384 ,
```

where `t = sum_s108 + 2^64·sum_s109 + … + 2^320·sum_s114`.

Two independent confirmations that this — and not `mullo` — is the quotient:

* **Numeric, from the disassembly.** A literal register simulation of
  `bignum_demont_p384.o` (AT&T `mulx src,lo,hi`) over random 6-limb inputs gives
  `t = a·2^-384 mod p_384` and `q = (2^384·t − a)/p_384`, and `q`'s base-2^64
  digits are **exactly** `u_0 … u_5` (`.bench/xcii576/algo3.py`). The `mul`
  low words (`mullo`) are *not* `q`.
* **Kernel, from the accumulator.** The captured raw accumulator conjunction
  (`.bench/xcii576/rawacc.txt`, capture `capture-diag-rawacc`) shows each `u`
  word as the plain add result
  `2^64·bitval carry_s9 + val sum_s9 = val(word_shl x_0 32) + val x_0`, and the
  round products as `2^64·val(mulhi) + val(mullo) = val(sum) · C` (the exact
  integer multiply, not a dropped `MOD`).

The decode in `emit.rs` (`decode_mont_quotient_words`) finds the
`mov/shl 32/add` triple in the performed slice and names its accumulator word
`sum_s{k}` with `k = steps_index_0based + 1 − prologue_pushes`; for these two
objects (two leading `push`, `enter_at` entry 4) that is `k = i`-offset giving
`9, 27, 45, 63, 81, 99` for `p384` and `9, 28, 47, 66, 85, 104` for `p384_alt`
(one extra instruction per round in the `mul` variant). It is keyed on the
decoded triple and the leading `push` count only — no task id, object path or
modulus string — and returns `None` (keeping the old close) unless the triple
occurs exactly `limbs` times on x86.

## 3. The emitted tactic (excerpt, `p384`)

```
… ALL_TAC] THEN
MATCH_MP_TAC(prove(`! (t:num) (a:num).
(?q. q < 2 EXP 384 /\ 2 EXP 384 * t = a + p_384 * q)
==> 2 EXP 384 * t <= (2 EXP 384 - 1) * p_384 + a /\
(2 EXP 384 * t == a) (mod p_384)`, … )) THEN
EXISTS_TAC `bignum_of_wordlist[sum_s9:int64;sum_s27:int64;sum_s45:int64;sum_s63:int64;sum_s81:int64;sum_s99:int64]` THEN
CONJ_TAC THENL
[MATCH_MP_TAC BIGNUM_FROM_WORDLIST_BOUND_GEN THEN REWRITE_TAC[LENGTH] THEN ARITH_TAC;
((fun g ->
(REWRITE_TAC[GSYM REAL_OF_NUM_EQ] THEN
EXPAND_TAC "a" THEN
REWRITE_TAC[bignum_of_wordlist; GSYM REAL_OF_NUM_CLAUSES] THEN
ACCUMULATOR_POP_ASSUM_LIST(MP_TAC o end_itlist CONJ o DECARRY_RULE) THEN
REAL_ARITH_TAC) g) ORELSE ALL_TAC)]
```

The outer lemma (both original conjuncts from `q < 2^384` and
`2^384·t = a + p_384·q`) and the wordlist bound both close. The identity is
attempted over the retained `DECARRY` conjunction, guarded by `ORELSE ALL_TAC`
so a failure leaves the **named identity** as the residual, not the reverted
postcondition.

## 4. Kernel verdict and the new (smaller) residual

`capture-p384-witness`, `p384` (`x86.bignum_demont_p384`), `--exec-ctor
X86_MK_CORE_EXEC_RULE`, cap 6 G / 900 s:

```
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
```

`MissingVerdict` (not a tactic exception, not `NO_TAC`): the proof *reduced* and
left exactly one subgoal. The residual is now the single, exactly-named
integer identity

```
2 EXP 384 *
 (val sum_s108 + 2^64·val sum_s109 + … + 2^320·val sum_s114)
 = a + p_384 *
   bignum_of_wordlist [sum_s9; sum_s27; sum_s45; sum_s63; sum_s81; sum_s99]
```

(`.bench/xcii576/capture-p384-witness/verdict.transcript`, `===RESIDUAL===`,
1 subgoal, with the raw accumulator equations and `a = Σ 2^64i·val x_i` as its
117 hypotheses). This is strictly smaller than the whole `forall … ensures`
postcondition and names the failure precisely. Nothing settled; no
`===CLOSED===` / `===VERDICT===`.

Emission `p384`:
`target/release/emit_x86 … --out .bench/xcii576/p384.answer` →
sha256 `8a77bb6da178c02d49643dd65ed2f9cae25a1cfe0264056b87c57521221a32e0`,
2528 B (was `a81faf22…`, 1972 B). Emission `p384_alt` uses the witness close
too (words `sum_s9,28,47,66,85,104`), sha256
`24a661ca63bfbf39357d17292b4098902a48d60aa6c4c06a82a4966a3a392692`, 2533 B; it
was **not** re-run through the kernel.

## 5. Why the identity is the floor for a close-only change

The identity is a true integer identity of the routine, but it is **not a
linear consequence** of the retained `DECARRY`/raw accumulator equations. An
exact rational rank test over the 78 captured raw accumulator equations
(the 78 equations over 168 `val`/`bitval`/`word_shl` symbols):

```
equations 78  vars 168
rank(A) = 78   rank([A; E]) = 79   E in row space: False
```

Adding `E = 2^384·t − a − p_384·q = 0` as one row raises the rank by one, so
`E` is not in the span of the equations (`.bench/xcii576/rankcheck.py`). Therefore
no linear real-arithmetic tactic — `REAL_ARITH`, `ASM_REAL_ARITH`, `BOUNDER` on
independent word bounds, or `REAL_POLY_CONV` — can ever discharge it. The
missing degree of freedom is the *product*: the raw equations carry
`2^64·val(mulhi) + val(mullo) = val(sum)·C` (linear), but the fact that
`val(mullo) = (val(sum)·C) MOD 2^64` follows only by pairing that with the word
bound `val(mullo) < 2^64` and `MOD_UNIQUE`. Closing needs a **modular**
derivation (`MOD`/`DIV` uniqueness over each round product) and a telescoping
reassembly of `2^384·t = a + p_384·q` — a close/simulation change larger than
this run, and the same wall XCII.572c §21 found from the other side.

This is reported as a negative result, per the operating rules: the quotient
witness is correctly constructed and the bound genuinely closes, but the
identity does not settle a target.

## 6. Non-regression (verbatim)

* **x86 madd.**
  `target/release/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer`
  → `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`, **169177 B**.
* **Four ARM `demont` emissions** (`target/debug/emit`, `TEKMERION_PARTIAL=1 …
  --mode partial --spent --spent-manifest .bench/xcii558/spent-arm-demont.json`),
  `cmp -s` IDENTICAL to the XCII.570 goldens:

  ```
  p256    f9e95c242bebbfd62c1c89dd4da49dee66ad24e943d311e95d7ea5a9d0790638
  p256k1  0dd3a8169b99fd28fe9d247cf8ae2ea3b870faffac216dca50c5979a0dcedc40
  sm2     43e574f7016585158a532fa94916176b1f4ce40fcb53fd7150f6f9f61c247bf7
  p521    eb8d0c4e6abca7f424c92b50389d5e9782bca48465a97e3b308425c0ad87d3a7
  ```
* **x86 `demont_p256_alt`**
  `bd4904baaff7ae9d79034190d672db1978a30982baaffb5d54ce02a844bb6ab7`, **2054 B**.
* **100 sweep** (`.bench/xcii570/sweep_debug.sh .bench/xcii576/sweep .bench/xcii464/answer`):

  ```
  schedule_reordering: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
  instruction_substitution: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
  ```
* **Tests.** `cargo test --offline --lib arith` → `342 passed; 0 failed`.
  `cargo test --offline --lib constructive_shape_tests` → `21 passed; 0 failed`
  (adds `x86_quotient_words_follow_the_shl32_add_triple`).
* **Clippy.** `cargo clippy --offline --all-targets -- -D warnings` → `rc=0`.

## 7. Outcome and boundary

* Nothing settled. Neither `x86.bignum_demont_p384` nor `_alt` closes, and
  `arm.bignum_demont_p384` was not attempted (it fails the same close per
  XCII.575 §A and would face the identical modular wall). No `===CLOSED===`.
* The **constructor/close changed, the simulation did not**. `src/tools/emit.rs`
  adds the quotient-witness close and the `mov/shl 32/add` decode (+164 lines,
  0 deletions), keyed on the decoded x86 bulk route and the decoded triple. The
  ARM, `neg`/`cmov`, multiplier-fold, shift-fold and generic routes are
  byte-identical (all goldens above reproduce).
* The residual is now the single named identity of §4 — strictly smaller than
  the whole postcondition and exactly the object a modular close must prove.
* Exposure stays **unknown** for p384; these targets are development-exposed and
  the p384 pair has been kernel-adjudicated before. No sealed-census,
  clean-exposure, benchmark or `kernel_checked_by_constructor` claim.

## 8. Working tree

```
$ git --no-optional-locks status --short
 M src/tools/emit.rs

$ git --no-pager diff --stat
 src/tools/emit.rs | 164 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 1 file changed, 164 insertions(+)
```

`.bench/xcii576/**` is git-ignored scratch (`algo3.py`, `rankcheck.py`,
`rawacc.txt`, the two captures, `nonreg/`, `sweep/`). No commit or push.

---

# XCII.576b — the modular step: product `MOD` facts derived, telescope not closed

Continuation on `staging`. The first session (the witness reduction) was committed
by the orchestrator as `eea8052` (`T11.98.5`); HEAD is now `eea8052`, tree clean.
This continuation changes only `src/tools/emit.rs` and this receipt; scratch under
`.bench/xcii576/**`. No human proof read; p384 exposure stays `unknown`.

## 9. What this step implements (step 1: the product `MOD` facts)

The quotient identity `2^384 * t = a + p_384 * q` is not a linear consequence of
the raw accumulator equations (XCII.576 §5: `rank(A)=78`, `rank([A;E])=79`). The
missing nonlinearity is, per round, the exact integer multiply

```
2^64 * val(mulhi_i) + val(mullo_i) = val(sum_i) * C_i        (C_i in {M, C})
```

which only pins `mullo_i` once paired with the word bound `val(mullo_i) < 2^64`.
The emitted identity proof now (a) keeps the **raw** accumulator conjunction
(`ACCUMULATOR_POP_ASSUM_LIST(MP_TAC o end_itlist CONJ)`), (b) scans its real
product equations in OCaml (`dest_eq`/`dest_binop`) and, for each, derives the
modular fact via `MOD_UNIQUE`'s content —

```
val(mullo_i) = (val(sum_i) * C_i) MOD 2 EXP 64
```

— proven by the closed lemmas `mont_prodmod` and `mont_r2n`:

```
mont_prodmod: !l s C h. 2 EXP 64 * h + val l = val s * C
             ==> val l = (val s * C) MOD 2 EXP 64
             (* from val l < 2 EXP 64 and val l == val s * C (mod 2^64):
                val s*C = h*2^64 + val l, then MOD_MULT_ADD, then MOD_LT *)
mont_r2n:    !h l s C. (&2 pow 64 * &(val h) + &(val l) = &(val s) * &C)
             ==> 2 EXP 64 * val h + val l = val s * C   (* real -> num *)
```

Both were validated standalone on the stamp image (`PRODMOD_OK`, `REAL2NUM_OK`,
`COMPOSITE_OK`, all with 0 extra hypotheses), then the scanner on a synthetic
two-product goal (`TEST_OK`). Keying is on the *shape of the hypotheses*
(`&2 pow 64 * &(val h) + &(val l) = &(val s) * &C`) — no task id, modulus string
or disassembly offset is used; it fires only on the x86 bulk route.

## 10. The kernel run (step 2 attempt) — still not closed

`capture-p384-mod`, `x86.bignum_demont_p384`, `--exec-ctor X86_MK_CORE_EXEC_RULE`,
cap 6 G / 900 s, `available 92 GB` (> 3× cap):

```
PRODMODS=12
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
cap.sh: group=2908095 rc=5 ...        # outer wrapper
cap.sh: group=2908326 rc=0 sampled_group_peak_rss_kb=328024 max_process_vmhwm_kb=328024   # inner HOL kernel
```

So all **12** product `MOD` facts were derived and kernel-checked **inside the
live goal** (residual hypotheses 118–129), e.g.

```
117 [`val mullo_s84 = (val sum_s81 * 18446744069414584321) MOD 2 EXP 64`]
118 [`val mullo_s86 = (val sum_s81 * 4294967295) MOD 2 EXP 64`]
...
129 [`val mullo_s104 = (val sum_s99 * 4294967295) MOD 2 EXP 64`]
```

The step-2 telescope attempt (`RULE_ASSUM_TAC` real→num on all facts, then
`ASM_REWRITE_TAC[VAL_WORD_SHL; DIMINDEX_64; bignum_of_wordlist]`, then
`ARITH_TAC ORELSE ALL_TAC`) did **not** reduce the identity: `REWRITE` oriented
the raw carry equations to keep `val sum_s1xx` on the LHS, so the goal text is
unchanged except `q` expanded. The residual goal is again

```
2 EXP 384 *
 (val sum_s108 + 2^64·val sum_s109 + … + 2^320·val sum_s114)
 = a + p_384 *
   (val sum_s9 + 2^64·(val sum_s27 + … + 2^64·(val sum_s99 + 2^64·0)))
```

but now with the 12 product-`MOD` facts as hypotheses (so the product
nonlinearity is discharged; only the per-round reassembly `2^64·P_{j+1} =
P_j + u_j·p_384` remains). Still no `===CLOSED===` / `===VERDICT===`.

## 11. Why the telescope still does not close (measured)

* **`ARITH_TAC` cannot do the `DIV`/`MOD` composition the telescope needs.** A
  microlemma of exactly the reassembly shape fails on the stamp image:

  ```
  prove(`! u mhi mlo. 2 EXP 64 * mhi + mlo = u * 3 /\ mlo < 2 EXP 64
                     ==> mhi = (u * 3) DIV 2 EXP 64`, ... ARITH_TAC)
  ==> Failure "ARITH_RULE `mhi = (u*3) DIV 2 EXP 64`: REAL_ARITH …"
  ```

  `ARITH` lowers `DIV` to uninterpreted real arithmetic and cannot recover the
  quotient. So a one-shot `ARITH`/`REAL_ARITH` telescope is impossible; each
  round needs an explicit `MOD_UNIQUE`/`DIV_UNIQUE` reassembly.
* **The raw equations attach `val sum_s1xx` on the wrong side for rewriting.**
  `sum_s108 = sum_s91 − sum_s105 + 2^64·carry_s108` is oriented (by the rewriter)
  to keep the product/borrow form, so `ASM_REWRITE_TAC` does not substitute the
  result limbs. A useful telescope must rewrite with the DECARRY-directed
  `sum_s1xx = …` forms *and* the product `MOD`/`DIV` facts in `num` together.

What remains is therefore a bounded, hand-built per-round lemma (XCII.576b §3 of
the brief): prove `2^64 · P_{j+1} = P_j + u_j · p_384` for one round from its
`2^64·mulhi + mullo = sum·C` products (via `MOD_UNIQUE`/`DIV_UNIQUE`), the
`word_shl` value `val(word_shl d 32) = (d·2^32) MOD 2^64`, and the borrow chain —
then chain it six times with `REWRITE_TAC` and close the linear combination. That
lemma is the next mechanism; per the brief it is **not started here**.

## 12. Non-regression (verbatim)

* **x86 madd.** `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`, **169177 B**.
* **Four ARM `demont` emissions** (`cmp -s` IDENTICAL to the XCII.570 goldens):

  ```
  p256    f9e95c242bebbfd62c1c89dd4da49dee66ad24e943d311e95d7ea5a9d0790638
  p256k1  0dd3a8169b99fd28fe9d247cf8ae2ea3b870faffac216dca50c5979a0dcedc40
  sm2     43e574f7016585158a532fa94916176b1f4ce40fcb53fd7150f6f9f61c247bf7
  p521    eb8d0c4e6abca7f424c92b50389d5e9782bca48465a97e3b308425c0ad87d3a7
  ```
* **x86 `demont_p256_alt`** `bd4904baaff7ae9d79034190d672db1978a30982baaffb5d54ce02a844bb6ab7`, **2054 B**.
* **100 sweep:** `schedule_reordering: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0`;
  `instruction_substitution: … identical_compare=50 differ_compare=0`.
* **Tests.** `cargo test --offline --lib arith` → `342 passed; 0 failed`;
  `--lib constructive_shape_tests` → `21 passed; 0 failed`.
* **Clippy.** `cargo clippy --offline --all-targets -- -D warnings` → `rc=0`.

p256/p256k1/sm2/p521 are non-bulk routes, so they take the unchanged generic
close; only the `x86` bulk route (`p384`/`p384_alt`) emits the new witness close.

## 13. Emissions and working tree

```
p384     f244e12f89c2a2c297f7a33c2c94d90a09dd845196e6030ca7c3b0f39cb5a996   3983 B
p384_alt 56af16273ad64a6fbe35841db5e0dc37c75826f625d486fe48c8fbcefeff04c2   3988 B   (not kernel-run)
```

```
$ git --no-optional-locks status --short
 M src/tools/emit.rs
 M research/receipts/xcii576-p384-witness.md

$ git --no-pager diff --stat
 src/tools/emit.rs | 16 ++++++++++------
 1 file changed, 10 insertions(+), 6 deletions(-)
```

Outcome: **the constructor/close changed, the simulation did not.** Step 1 (the
12 product `MOD` facts) is implemented and kernel-verified; step 2 (the per-round
`DIV`/`MOD` telescope) is not closed and is the named remainder. Nothing settled;
p384 exposure remains `unknown`; no sealed, clean-exposure or
`kernel_checked_by_constructor` claim. One kernel capture used this session (of 4).

---

# XCII.576c — the bounded per-round lemma: attempted, not closed by automation

Continuation on `staging`. Working tree started from `eea8052` (XCII.576 witness
reduction, committed) plus the uncommitted XCII.576b modular-step scanner change
(12 product `MOD` facts). This session attempts the *per-round* mechanism the
brief names; it does **not** settle, so per the brief it stops and reports. No
new `src/` change was made this session (the mechanism could not be proved, and
emitting an unproven lemma skeleton would only relocate the residual); the
receipt is the only write.

## 14. The intended per-round recurrence (verified numerically)

With `P_j = (arr[j][j] + 2^64·arr[j][j+1] + … + 2^320·arr[j][j+5])` (the limb
array at the start of round `j`, rotated so round `j`'s low limb is weight 1),
`P_0 = a`, `P_6 = t`, `u_j = sum_s{9+18j}`:

```
2^64 * P_{j+1} = P_j + u_j * p_384          (j = 0..5)
```

Telescoping six of these is linear and gives `2^384 * t = a + p_384 * q` with
`q = Σ u_j 2^{64j}`.  The recurrence was checked against a literal register
simulation of `bignum_demont_p384.o` on random inputs **and** on the boundary
`x = 0` (`u = 0`) where the final borrow `carry_s22` fires: all hold with
`remainder 0` (`.bench/xcii576/algo3.py`).

## 15. Why the per-round lemma does not close with `MOD_UNIQUE`/`ARITH`

**(a) The recurrence is not a linear consequence of the round's accumulator
equations.**  An exact rational rank test over round 0's eleven linear equations
(the `u`-carry, the two products `2^64·mhi+mlo = u·{M,C}`, the `adc` amount
`sum_s15/sum_s16`, and the six borrow limbs `sum_s18…sum_s24`) over 29 free
symbols (`x_0…x_5`, `u`, `mhi/mlo`, `carry_s{9,15,…,24}`, `sum_s{15,…,24}`,
`wshl`):

```
round0 facts: 11   vars: 29
rank(A) = 11   rank([A; E0]) = 12   E0 in span: False
```

so `2^64·P1 − P0 − u·p` is **not** in the span of the linear facts
(`.bench/xcii576/round0rank.py`).  Reducing it by those facts leaves a residual
carrying `wshl`, `carry_s9` and the borrow carries — i.e. the missing relations
are exactly the nonlinear `word_shl` value and the product `MOD`/`DIV`.

**(b) Rewriting `u·p` linearly via the `C`-product still leaves a nonlinear
part.**  Since `u·C = 2^64·mhi14 + mlo14` and `C = 2^32−1`,
`u·2^32 = u·C + u`, so `u·p` is a linear combination of `{u, mhi14, mlo14}`:

```
u·p = u·(T^6 − T^2 − T) + mhi14·(T − T^2) + mlo14·(1 − T),   T = 2^64.
```

But `2^64·P1 − P0 − (that)` is still not in the span (`E0' in span: False`,
`round0rank2.py`); the residual is the borrow/`word_shl` part.

**(c) In HOL the round-0 recurrence does not close by automation even with the
`MOD`/`DIV` definitions and word bounds present as hypotheses.**  Stated as a
closed `prove(...)` over `num` (facts = the `u`/`word_shl` value
`wshl = (x0·2^32) MOD 2^64`, `mlo12=(u·M) MOD 2^64`, `mhi12=(u·M) DIV 2^64`,
`mlo14=(u·C) MOD 2^64`, `mhi14=(u·C) DIV 2^64`, the `adc`/borrow equations, and
all word bounds `< 2^64`):

```
ARITH_TAC                    -> A_FAIL  Failure("ARITH_RULE … : REAL_ARITH …")
REWRITE_TAC[DIVISION]; ARITH -> B_FAIL  Failure("ARITH_RULE … : REAL_ARITH …")
```

(`.bench/xcii576/round0_proof.ml`).  The blocker is that `(u·M) MOD 2^64`,
`(u·M) DIV 2^64` and `(x0·2^32) MOD 2^64` are MOD/DIV of *variable* products;
`ARITH` treats them as uninterpreted and `DIVISION` only reintroduces the linear
facts the rank test already exhausted.  Closing it needs a digit-by-digit carry
proof that pushes `MOD_MULT_ADD`/`DIV_MULT_ADD` through the special-form constant
`p = 2^384 − 2^128 − 2^96 + 2^32 − 1` (the s2n-bignum REDC step) — a genuine
hand proof, not an `ARITH`/`MOD_UNIQUE` one-liner.

## 16. New residual

Unchanged from XCII.576b: the identity, with the twelve product-`MOD` facts in
context.  The per-round decomposition has not been discharged, so the residual
is still

```
2 EXP 384 *
 (val sum_s108 + 2^64·val sum_s109 + … + 2^320·val sum_s114)
 = a + p_384 * bignum_of_wordlist [sum_s9; sum_s27; sum_s45; sum_s63; sum_s81; sum_s99]
```

The next mechanism is the digit-level special-form round proof of
`2^64·P_{j+1} = P_j + u_j·p_384` (equivalently `u = (x0·(2^32+1)) MOD 2^64`,
`mlo_i = (u·C_i) MOD 2^64`, `mhi_i = (u·C_i) DIV 2^64`, then the limb telescope).
Per the brief this is **not started**.

## 17. Non-regression (unchanged — no `src/` change this session)

The working tree's `src/tools/emit.rs` is the XCII.576b scanner (10 insertions,
6 deletions vs `eea8052`), whose gates were verified in XCII.576b and are
unchanged: madd `ac6c4c0e…` / 169177 B; the four ARM `demont` partial answers
`f9e95c24…`, `0dd3a816…`, `43e574f7…`, `eb8d0c4e…`; x86 p256_alt `bd4904ba…`
(2054 B); the 100-sweep `50/50 + 50/50`; `arith` 342 and shape 21 green; clippy
`-D warnings` rc=0.  Kernel captures this session: **0 of 4** (the wall was
established offline on the stamp image, not on a target).

## 18. Working tree

```
$ git --no-optional-locks status --short
 M research/receipts/xcii576-p384-witness.md
 M src/tools/emit.rs            # XCII.576b scanner, unchanged this session

$ git --no-pager diff --stat
 research/receipts/xcii576-p384-witness.md | (this append)
 src/tools/emit.rs                         |  16 +++--
```

Nothing settled. p384 exposure stays `unknown`; no sealed, clean-exposure or
`kernel_checked_by_constructor` claim.  The constructor/close is unchanged from
XCII.576b; the simulation is unchanged.

---

## Repository-state correction (T11.64.10, appended)

<!-- receipt-state-lint: corrected -->
The earlier sentence "No commit or push" was true when written and is not the
current state; it is superseded by this appended record. Checked with `git log`
and `git ls-files`:

- The receipt itself is tracked: it entered the repository in commit `eea8052`
  ("T11.98.5: reduce the 6-limb Montgomery obligation to one witnessed quotient identity").
- The work described above was committed; the historical negative claim keeps its
  place (append-only).
- Current repository state is generated, not typed: run `tools/receipt_state.sh`
  after the commit. The historical text above is unchanged.
