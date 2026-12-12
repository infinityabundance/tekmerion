# XCII.560 — the general multiplier-congruence fold for ARM `demont_p256k1`

Task: **T11.95.7 residual**. Close `arm.bignum_demont_p256k1` by adding the
general multiplier-congruence fold the XCII.558 run named (a `2^64·hi + lo = x·y`
fold keyed on the decoded `mul`/`umulh` pattern, not on the modulus name).

base = `staging` @ `1608c893e7312292e9eba76752dce0a02874822d` · commit not
created · branch not switched.

Files written: `src/tools/emit.rs` (the fold) and this receipt. Working scratch
(emitted tactics, captures, logs) is under the git-ignored `.bench/xcii560/`.
`git status --short` at the end of the task:

```
 M src/tools/emit.rs
```

(plus this receipt, untracked on write).

## 0. Resource record

Before any run:

```
               total        used        free      shared  buff/cache   available
Mem:             125          28          63           0          33          97   (available 97 GB)
/dev/nvme1n1p1  1.3T  1.2T   48G  97% /mnt/1tb_kingston                          (48 GB free)
```

≥ 30 GB RAM and ≥ 5 GB disk. Three kernel captures, one HOL process at a time,
each capped `tools/cap.sh --timeout 600 3G`. Peak group RSS never exceeded
**180 MB**, far under the 3 G cap; no run was capped.

## 1. The decoded object and the identity (from the object, not the proof)

`llvm-objdump` of `.bench/s2n-bignum/arm/secp256k1/bignum_demont_p256k1.o`
(span `0x68`, exit `0x64`, executed 25) shows a **multiply-and-reduce** fold,
not the `p256`/`sm2` rotate/subtract fold:

```
ldp x2,x3,[x1]                   ; a0,a1
mov/movk x7 = 15580212934572586289   ; m = -p_256k1^-1 mod 2^64
ldp x4,x5,[x1,#0x10]             ; a2,a3
mov x8 = 977 ; orr x8,x8,#2^32   ; C = 4294968273 = 2^256 - p_256k1
mul x2,x7,x2   ; umulh x6,x2,x8
subs x3,x3,x6  ; mul x3,x7,x3 ; umulh x6,x3,x8
sbcs x4,x4,x6  ; mul x4,x7,x4 ; umulh x6,x4,x8
sbcs x5,x5,x6  ; mul x5,x7,x5 ; umulh x6,x5,x8
sbcs x2,x2,x6  ; sbcs x3,x3,xzr ; sbcs x4,x4,xzr ; sbc x5,x5,xzr
stp x2,x3,[x0] ; stp x4,x5,[x0,#0x10]
ret
```

The simulation's accumulator facts (read from the diagnostic capture, §3 run 1)
are, writing `β = 2^64`, `m = 15580212934572586289`, `C = 4294968273`:

```
multiplier step  (mul)   β·mulhi_sK + mul_sK = m · <previous limb/value>
reduction  step (umulh)  β·mulhi_sJ + mul_sJ = mul_sK · C
borrow     chain (sub/sbc)  −β·carry + sum = <next limb> − <umulh high> − carry
terminal stores          sum_s20..sum_s23  (limbs 0..3)
```

Numerically the algorithm is Montgomery reduction by `R = 2^256`, and the exact
invariant — checked over 20 000 random `a < p_256k1` — is

```
2^256 · t = a + p_256k1 · q ,      t = stored result, q = mullo_s9 + β·mullo_s12 + β²·mullo_s15 + β³·mullo_s18
```

i.e. `q` is exactly the bignum of the four `mul` low words (`q0 + β q1 + β² q2 +
β³ q3`), and `p_256k1 · q ≤ (2^256 − 1) · p_256k1`. This is the `2^64·hi + lo =
x·y` fold converted into the mod-`p` congruence the close needs. `m·C ≡ 1
(mod 2^64)` is the number-theoretic reason the four `umulh` low words cancel the
carried limb (`mullo_s10 = a0`, `mullo_s13 = sum_s11`, …); the special prime
enters only through `p_256k1` (and `C = 2^256 − p_256k1`).

`DECARRY_RULE` already telescopes the carry chain and **decides the final borrow
to zero**: the diagnostic prints `|- &(bitval carry_s23) = &0`.

## 2. The general fold as implemented (`src/tools/emit.rs`)

The change is keyed on the **decoded instruction pattern**, never on the modulus
name or the task id:

* `decode_mont_multiplier_fold(steps, executed, limbs)` walks the performed
  instructions, tracks a register→accumulator-variable map (`mul → mullo_sK`,
  `umulh → mulhi_sK`, `add/adc/sub/sbc/neg → sum_sK`, loads clear, stores
  read), and returns `Some(MontMultiplierFold { result_limbs, quotient_limbs })`
  **iff** there is exactly one `mul` and one `umulh` per limb and every `mul`
  destination feeds a later `umulh`. Otherwise it returns `None`.
* `plan_mont_reduction` stores that as `MontReductionPlan::multiplier_fold`.
* `mont_reduction_close` branches: `None` keeps the byte-identical generic close
  (`p256`, `sm2`); `Some` emits `mont_multiplier_fold_close`.

The fold close keeps the shared `MOD_UNIQUE`/`INVERSE_MOD_RMUL_EQ` head, then

```
MATCH_MP_TAC(prove(`! t a. (?q. q < 2 EXP 256 /\ 2 EXP 256·t = a + p·q)
                          ==> <the P goal>`, …)) THEN
EXISTS_TAC `bignum_of_wordlist[mullo_s9;mullo_s12;mullo_s15;mullo_s18]` THEN
CONJ_TAC THENL
 [ <q bound by BIGNUM_FROM_WORDLIST_BOUND_GEN> ;
   (<DECARRY_RULE rewrite of the accumulator facts; REAL_ARITH_TAC>) ORELSE ALL_TAC ]
```

The strict `(…) ORELSE ALL_TAC` means the arithmetic attempt cannot revert the
whole close: if the exact identity is not discharged, the tactic succeeds with
that **single named identity** as the residual. No `THEN NO_TAC`, no `MESON`.

Generic-close non-regression is exact: re-emitting `sm2` with the new emitter
gives the same bytes as XCII.558,
`43e574f7016585158a532fa94916176b1f4ce40fcb53fd7150f6f9f61c247bf7` (1680 B).

## 3. The captures (three runs; keys verbatim)

All through `tools/cap.sh --timeout 600 3G -- tools/sealed_capture.sh …`, the
frozen `sealed-manifest` binding, one HOL process at a time.

**Run 1 — diagnostic** (`.bench/xcii560/diag.tactic`, sha `7757becd…`). The
unmodified constructor with the final `BOUNDER`/`REAL_INTEGER` replaced by print
statements, to read the decoder-built accumulator facts and the residual goal.
It confirmed the 15 real accumulator equations, the word-level `mul`/`umulh`
low-word facts, and `DECARRY_RULE` deciding `carry_s23 = 0`. Peak RSS 178 MB.

**Run 2 — first fold build** (`.bench/xcii560/p256k1.tactic`). Reached the
new lemma but its quotient-bound branch failed because `ARITH_TAC` was given the
bound as a hypothesis rather than in the goal term:

```
===TACTIC EXCEPTION===
Failure("ARITH_RULE `a + … * q <= … + a`: REAL_ARITH … linear_ineqs: no contradiction")
===RESIDUAL===
1 subgoal (1 total)  `forall z x a pc. … ensures arm …`   (the whole goal; THEN reverted)
```

Peak RSS 159 MB.

**Run 3 — fixed fold** (`.bench/xcii560/p256k1.tactic`, sha
`885a176ec5ea669fb8fdcf89c32db607feb4735050349731fb07a1d3c126913b`, 2383 B).
The quotient bound (`q < 2^256`) and the `MOD_UNIQUE` close pass; the arithmetic
attempt leaves exactly **one** subgoal. Verbatim residual:

```
===RESIDUAL===
1 subgoal (1 total)
  … 62 context facts (the accumulator + word-level `mul`/`umulh`/carry facts) …

`2 EXP 256 *
 (val sum_s20 +
  2 EXP 64 * val sum_s21 +
  2 EXP 128 * val sum_s22 +
  2 EXP 192 * val sum_s23) =
 a + p_256k1 * bignum_of_wordlist [mullo_s9; mullo_s12; mullo_s15; mullo_s18]`
===END===
cap.sh: group=2094166 rc=0 sampled_group_peak_rss_kb=180192 max_process_vmhwm_kb=180192
```

Object binding and expected statement for run 3:

```
object_sha256=9c7c31bffef4cfbd526960b89e6e21630f5c84b0ccbf4b05b6d42ad6fd9916b7
expected_statement_sha256=2805ceee565d3c5ea207a55def30485b36c9995f7a6877e27249c2235bc65f77
source=sealed-manifest (conclusion derived in capture)
answer_fed_sha256=885a176ec5ea669fb8fdcf89c32db607feb4735050349731fb07a1d3c126913b
```

No `===VERDICT===` line was produced: the adjudicator returned `rc=1` because the
answer leaves one open goal (a reported negative, not a verdict). Peak RSS 180 MB.

## 4. The result and the (strictly smaller) named residual

`arm.bignum_demont_p256k1` is **not closed**, but the residual is now the single
**Montgomery quotient-witness identity**

```
2^256 · t = a + p_256k1 · q ,   q = bignum_of_wordlist[mullo_s9;mullo_s12;mullo_s15;mullo_s18]
```

instead of the whole `ensures arm … bignum_from_memory (z,4) s = (inverse_mod …
· a) MOD p_256k1` postcondition (XCII.558 left the entire goal with
`Failure("NO_TAC")`). This is a strictly smaller, named residual.

What remains inside the fold is exactly the `2^64` low-word cancellation that
the brief's "general multiplier-congruence fold" is about:
`mullo_s10 = val x_0`, `mullo_s13 = val sum_s11`, `mullo_s16 = val sum_s14`,
`mullo_s19 = val sum_s17`, each following from `(m·C) MOD 2^64 = 1`. Those four
are number-theoretic facts; `REAL_ARITH_TAC` does not consume them (they are
`MOD 2^64` congruences, not real-linear equations), so the fold stops with the
identity. `DECARRY_RULE` already discharges the final borrow (`carry_s23 = 0`),
so the remaining obligation is only the four low-word pins.

## 5. Non-regression (verbatim)

The fold is reachable only for decoded `mul`/`umulh` folds; every other emission
is byte-identical (the generic close string is unchanged, proven by the `sm2`
digest above).

* **Standard x86 madd** (`target/debug/emit_x86`, post-change build):
  `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`, **169177 B**
  (matches the pinned `ac6c4c0e…`).
* **The 100 development sweep answers** (rebuilt release emitter
  `.bench/xcii552/sweep_release.sh .bench/xcii560/sweep-new .bench/xcii464/answer`):

  ```
  schedule_reordering: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
  instruction_substitution: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
  ```
* **Tests.** `tools/cap.sh --timeout 900 8G -- cargo test --offline --lib arith`
  → `test result: ok. 342 passed; 0 failed; … 621 filtered out`. The new
  `multiplier_fold_is_decoded_from_mul_umulh_pairs` and the existing
  `mont_reduction_tactic_is_structural_and_meson_free` both pass.
* **Clippy.** `tools/cap.sh --timeout 900 8G -- cargo clippy --offline --lib
  --bins -- -D warnings` → `rc=0`, no warnings.

All cargo/HOL runs went through `tools/cap.sh` (≤ 8 G for cargo, 3 G / 600 s for
each kernel run).

## 6. Boundary

* **Development-exposed, not sealed.** `arm.bignum_demont_p256k1` is a
  **development-exposed** ARM census target (`research/axis-a/construction-exposure.json`;
  XCII.552 §2, XCII.554 §1), re-answered under the scratch `--spent` allow-list
  `.bench/xcii558/spent-arm-demont.json`. The capture binds the frozen
  population-2 object and query digests, but this is a cross-modulus transfer
  check of disclosed development data, **not** a blind or sealed evaluation, and
  it makes no target sealed.
* **No verdict, no coverage change.** The adjudicator refused the open-goal
  answer; there is no `CheckedVerdict`, no admitted benchmark row, and the
  256/898 ledger is unchanged.
* **The fold is general, not a `p_256k1` template.** It triggers on the decoded
  `mul`/`umulh` pair structure and reads the modulus, limb count, factor and
  quotient limbs from the object/query; no modulus name or task id appears in the
  emission. The special prime enters only through the modulus expression and,
  inside the fold, through the fully-simplified accumulator equations.
* **`p521` is untouched.** It is a shift/`extr` digitisation close with no carry
  chain and no `mul`/`umulh` pair; `decode_mont_multiplier_fold` returns `None`
  and the generic (XCII.558 residual) close is emitted unchanged. It is out of
  scope for this task.
* **No hand proof was read.** The fold was derived from the object disassembly,
  the query, and the simulation transcript under `src/tools/emit.rs` and the
  stamped prelude (`.bench/s2n-bignum/common/`, `x25_prelude_arm.ml`). The
  upstream proof file is `reachable=no read=no` in every manifest.

## 7. Reproduction

```sh
# emit (sanctioned spent path for the development-exposed target)
TEKMERION_PARTIAL=1 target/debug/emit \
  --object .bench/s2n-bignum/arm/secp256k1/bignum_demont_p256k1.o \
  --query research/sealed/population2/queries/arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT.txt \
  --theorem BIGNUM_DEMONT_P256K1_CORRECT --op demont_p256k1 --mode partial \
  --spent --spent-manifest .bench/xcii558/spent-arm-demont.json \
  --out .bench/xcii560/p256k1.tactic     # sha256 885a176e…, 2383 B

# kernel check (one run; 3 G / 600 s) — leaves the named identity residual
tools/cap.sh --timeout 600 3G -- tools/sealed_capture.sh \
  --task arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT --arch arm \
  --statement research/sealed/population2/queries/arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT.txt \
  --library-dir .bench/xcii34/gen \
  --answer /mnt/1tb_kingston/Tekmerion/.bench/xcii560/p256k1.tactic \
  --cap 3G --timeout 600 \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii560/capture-run3

# non-regression
target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii560/madd.answer
bash .bench/xcii552/sweep_release.sh .bench/xcii560/sweep-new .bench/xcii464/answer
tools/cap.sh --timeout 900 8G -- cargo test --offline --lib arith
tools/cap.sh --timeout 900 8G -- cargo clippy --offline --lib --bins -- -D warnings
```

## 8. Continuation (XCII.561) — the four low-word pins

Task: add the four `(m·C) MOD 2^64 = 1` low-word pins (`mullo_s10 = val x_0`,
`mullo_s13 = val sum_s11`, `mullo_s16 = val sum_s14`, `mullo_s19 = val sum_s17`)
as small `NUMBER_RULE`/`MOD` folds on the decoded `mul`/`umulh` word facts, keyed
on the decoded multiplier pair. base = `staging` @ `1608c893` (unchanged); no
commit, no branch switch. Files written: `src/tools/emit.rs` and this append.

### 8.1 What was added (`src/tools/emit.rs`)

* `decode_mont_multiplier_fold` now also decodes, per `mul`/`umulh` pair, a
  `MontPin { mul_index, umulh_index, carried, mul_const, umulh_const }`: the
  carried value is the `mul` multiplicand (tracked through loads and the
  register map), and `mul_const`/`umulh_const` are read from the constant
  registers (`mov`/`movk`/`orr` immediate tracking). The fold is still declined
  (`None`) unless there is one `mul` and one `umulh` per limb, paired, and one
  decoded pin per limb.
* `mont_multiplier_fold_close` emits, for the decoded constants, a general
  `mmpin` lemma over the word facts:

  ```
  ! K C (t:int64)(l:int64)(q:int64).
     word (K * val t) = l /\  word (0 + val l * C) = q /\  (K*C) MOD 2^64 = 1
     ==> val q = val t
  ```

  proves the four pins with `ISPECL` of the decoded numerals, and injects them
  with `RULE_ASSUM_TAC(REWRITE_RULE (CONJUNCTS th))` before `DECARRY_RULE`. The
  fold's finish now leaves the `DECARRY` conjunction as the goal antecedent and
  closes with `REAL_ARITH_TAC` (which does not consume hypotheses).
* The whole pin block is inside `(…) ORELSE ALL_TAC`, so a non-discharging fold
  cannot revert the close: it leaves the named identity as the residual.

### 8.2 Kernel runs (three, capped 3G/600 s, one HOL process)

* **Run A** (`p256k1.tactic`, `sha256=690b42ab…`): pins + old finish
  (`DISCH_THEN REWRITE THEN REAL_ARITH`). `===RESIDUAL===` = the identity, no
  verdict.
* **Run B** (`p256k1.tactic`, `sha256=fdb152d46920125662cb1314814b31accfd4c7b8ab50eab77db040b3136aecc5`,
  4595 B): pins + fixed finish (conjunction as antecedent). Still
  `===RESIDUAL===` = the same identity; no `===VERDICT===`; adjudicator rc=1.
* **Run C** (instrumented `diag3.tactic` on top of Run B): prints `S_enter` then
  `S_FAIL` and **not** `S_mmpin_ok` — i.e. the `mmpin` `prove` raises, so the
  pins are proven never applied and the residual is the identity.

The object/statement bindings are unchanged (`object_sha256=9c7c31bffef4cfbd526960b89e6e21630f5c84b0ccbf4b05b6d42ad6fd9916b7`,
`expected_statement_sha256=2805ceee…`).

### 8.3 Diagnosis (why the pins do not yet discharge)

The `mmpin` numeric core is `((K·v) MOD 2^64 · C) MOD 2^64 = v` given
`(K·C) MOD 2^64 = 1` and `v < 2^64`. Proving it with `NUMBER_TAC` fails because
`K`, `C` are treated as variables (nonlinear products):

```
RESULT=EXN: Failure("tryfind")
BACKTRACE:
  … Hol_lib.INTEGER_TAC.solve_idealism in int.ml line 1291
  … Hol_lib.INTEGER_TAC.EXISTS_POLY_TAC in int.ml line 1304
```

Reformulating as a congruence does not help `NUMBER_TAC` directly
(`cong_numbertac=EXN: Failure("find")`, `eq_numbertac=EXN: Failure("tryfind")`).
The route the p384 close already uses is available and proven in this prelude —
`NUMBER_RULE \`(a * b == 1) (mod p) ==> (a * b * x == x) (mod p)\`` returns
`|- (a * b == 1) (mod p) ==> (a * b * x == x) (mod p)` — but matching it against
the composed `(K·v)·C` goal needs an explicit `MULT_AC` reassociation step before
`MATCH_MP_TAC` (a direct `MATCH_MP_TAC` reports `No match`). That congruence
chain is the remaining, named work; it is not a modulus-specific template — it
is pure `MOD`/`CONG` algebra over the decoded constants.

**No `===VERDICT===` was produced.** The target remains the XCII.560 named
residual — the Montgomery quotient-witness identity

```
2 EXP 256 * (val sum_s20 + 2 EXP 64*val sum_s21 + 2 EXP 128*val sum_s22 + 2 EXP 192*val sum_s23)
 = a + p_256k1 * bignum_of_wordlist [mullo_s9; mullo_s12; mullo_s15; mullo_s18]
```

— strictly smaller than the whole postcondition, but not closed. The 3-run
kernel budget was spent (Runs A/B/C above); one further run with the corrected
`mmpin` congruence proof is the next step.

### 8.4 Non-regression (verbatim, post-change)

* **madd** `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`,
  **169177 B**.
* **sm2 re-emit** byte-identical to XCII.558:
  `43e574f7016585158a532fa94916176b1f4ce40fcb53fd7150f6f9f61c247bf7` (1680 B) —
  the multiplier fold is `None` for rotate/subtract folds, so the generic close
  is unchanged.
* **100 sweep answers** (rebuilt release emitter):

  ```
  schedule_reordering: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
  instruction_substitution: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
  ```
* **Tests:** `cargo test --offline --lib arith` → `342 passed; 0 failed`;
  `multiplier_fold_is_decoded_from_mul_umulh_pairs` → `1 passed`.
* **Clippy:** `cargo clippy --offline --lib --bins -- -D warnings` → `rc=0`,
  no warnings.

All cargo/HOL runs went through `tools/cap.sh` (≤ 8 G cargo, 3 G / 600 s kernel;
the lemma-only harness below was 3 G / 120 s).

### 8.5 Lemma-level diagnostic harness (not a target capture)

`.bench/xcii560/mtest/` links the same `x25_prelude_arm`/`x25_defs` and proves
only `mmpin`, to read the exception without spending a target run:

```
$ bash .bench/xcii560/mtest/build.sh
RESULT=EXN: Failure("tryfind")
BACKTRACE:
  … INTEGER_TAC.solve_idealism int.ml:1291 …
```

This is debugging, not a sealed capture; it proves no target and yields no
verdict.

### 8.6 Boundary

* Development-exposed target under the scratch `--spent` allow-list; **no
  verdict, no admitted row, coverage still 256/898**.
* The fold and its pins are general (decoded `mul`/`umulh` pattern, decoded
  constants), not a `p_256k1` template; no human proof was read (`reachable=no
  read=no`).
* `p521` is out of scope; no multiplier pair, generic close unchanged.
* `git status --short` after this continuation:

  ```
   M src/tools/emit.rs
  ?? research/receipts/xcii560-p256k1-montgomery.md
  ```

## 9. Continuation (XCII.562) — the `mmpin` congruence chain, and why the fold still does not close

Task: close `arm.bignum_demont_p256k1` by proving the `mmpin` low-word
cancellation with an explicit HOL Light congruence chain (no `NUMBER_TAC` /
`INTEGER_TAC`), keyed on the decoded `mul`/`umulh` pair; kernel-check once;
no commit/push; append-only receipt. Base = `staging` @ `5659e21`; no branch
switch. Files written: `src/tools/emit.rs` (the `mmpin` proof body only) and
this append.

### 9.1 What changed (`src/tools/emit.rs`, `mmpin_proof`)

The `mmpin` statement is unchanged and general (decoded constants injected by
`ISPECL`; it carries no modulus name):

```
! K C (t:int64)(l:int64)(q:int64).
   word (K * val t) = l /\  word (0 + val l * C) = q /\  (K*C) MOD 2^64 = 1
   ==> val q = val t
```

The old `NUMBER_TAC` tail (which crashes on the nonlinear product) is replaced
by an explicit `MOD`/`CONG` chain, valid for `K=15580212934572586289`,
`C=4294968273` (verified `m*C mod 2^64 = 1`, `m = C^{-1} mod 2^64`):

1. From the two word facts, `val l = (K*val t) MOD 2^64` and
   `val q = (val l * C) MOD 2^64` (via `VAL_WORD`, `DIMINDEX_64`,
   `ADD_CLAUSES`, `ASM_REWRITE_TAC`).
2. `(val l == K*val t)`, `(val q == val l * C)`, `(K*C == 1)` `(mod 2^64)`
   (`REWRITE_TAC[CONG]`, `MOD_MOD_REFL`, `CONV_TAC NUM_REDUCE_CONV`).
3. `CONG_IMP_EQ` at modulus `2^64` reduces `val q = val t` to
   `(val q == val t) (mod 2^64)`, with `VAL_BOUND_64` for both bounds.
4. `CONG_TRANS`/`CONG_MULT` + `MULT_AC` reassociate `(l)·C -> (K·C)·(val t)`;
   the last link is `NUMBER_RULE \`(a*b == 1)(mod p) ==> (((a*b)*x) == x)(mod p)\``
   matched by `MATCH_MP_TAC` — the route the p384 close already uses. The
   `((a*b)*x)` shape matters; a bare product does not match.

This is pure `MOD`/`CONG` algebra over the decoded constants; the special prime
enters only through `C`. No modulus name is in `mmpin`.

### 9.2 Harness verification (not a target capture)

`.bench/xcii560/mtest/` links the same `x25_prelude_arm`/`x25_defs`. The lemma
now proves outright:

```
MMPIN=OK(prove)
PIN=OK(prove)
```

Moreover, replaying the **exact residual context** (all 63 hypotheses of the
`===RESIDUAL===` goal below, with the invented dimension type variables forced
to `:64` so `word`/`val` are `int64`) confirms every pin in situ:

```
PINPROOF=OK(thm)
P1=OK(thm)   P2=OK(thm)   P3=OK(thm)   P4=OK(thm)
```

So the four low-word pins `mullo_s10 = val x_0`, `mullo_s13 = val sum_s11`,
`mullo_s16 = val sum_s14`, `mullo_s19 = val sum_s17` are discharged, and the
`RULE_ASSUM_TAC(REWRITE_RULE (CONJUNCTS th))` rewrite injects them.

### 9.3 Kernel run (one, capped 3G/600 s, one HOL process)

Emit (unchanged sanctioned spent path):

```
TEKMERION_PARTIAL=1 target/debug/emit --object …/bignum_demont_p256k1.o \
  --query …/arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT.txt \
  --theorem BIGNUM_DEMONT_P256K1_CORRECT --op demont_p256k1 --mode partial \
  --spent --spent-manifest .bench/xcii558/spent-arm-demont.json \
  --out .bench/xcii560/p256k1.tactic
# 5686 B, sha256 0dd3a8169b99fd28fe9d247cf8ae2ea3b870faffac216dca50c5979a0dcedc40
```

Kernel check (`tools/sealed_capture.sh`, absolute workdir
`.bench/xcii560/capture-r1`):

* `object_sha256=9c7c31bffef4cfbd526960b89e6e21630f5c84b0ccbf4b05b6d42ad6fd9916b7`
  (as expected), `expected_statement_sha256=2805ceee565d3c5ea207a55def30485b36c9995f7a6877e27249c2235bc65f77`.
* **No `===VERDICT===`.** The adjudicator refused:
  `Rejection: MissingVerdict { detail: … "the process exited successfully but
  printed no explicit verdict" }`, `sealed: REFUSED` (adjudicator rc=1,
  kernel rc=0).
* `===RESIDUAL===` is the **same** Montgomery quotient-witness identity as
  XCII.560 — not smaller:

  ```
  2 EXP 256 *
   (val sum_s20 +
    2 EXP 64 * val sum_s21 +
    2 EXP 128 * val sum_s22 +
    2 EXP 192 * val sum_s23) =
   a + p_256k1 * bignum_of_wordlist [mullo_s9; mullo_s12; mullo_s15; mullo_s18]
  ```

  (hypotheses unchanged: 63, including `a < p_256k1` and `read PC s25 = word (pc+100)`).

### 9.4 Diagnosis — the pins are necessary but not sufficient

The fold is inside `(fun g -> … ) ORELSE ALL_TAC`, so a failing finish reverts
to the identity above. With the pins proven (9.2) the finish
(`REWRITE_TAC[GSYM REAL_OF_NUM_EQ]; EXPAND_TAC "a";
REWRITE_TAC[bignum_of_wordlist; GSYM REAL_OF_NUM_CLAUSES];
ACCUMULATOR_POP_ASSUM_LIST(MP_TAC o … DECARRY_RULE); REAL_ARITH_TAC`) still
fails, now at `REAL_ARITH … : linear_ineqs: no contradiction`.

Replaying the **pinned** `DECARRY` equations (`mullo_s10 -> x_0` etc., and `p`
expanded to its numeral) and solving exactly shows why:

* Writing `E` for the 16 `DECARRY` real equations and
  `D = 2^256*(sum_s20 + …) - a - p*q`, the relation
  `D = 2^448 * bitval(carry_s23)` is **not** a rational linear consequence of
  `E`: `rank(E) = 16` but `rank(E, D - 2^448*bitval carry_s23) = 17`
  (exact `sympy` over `QQ`). Random carry assignments satisfying every equation
  give `D - 2^448*bitval carry_s23 != 0` in 288/300 trials.
* Numeric simulation of the *actual* routine (arm `mul/umulh/subs/sbcs/sbc`
  semantics) gives `2^256*S = a + p*q` with `carry_s23 = 0` for 20000/20000
  random inputs, i.e. the identity is **true** but relies on the boolean borrow
  (`bitval carry_s23 = 0`, and the earlier borrows), not on `E` alone.

Conclusion: the exact quotient-witness identity cannot be closed by linear
arithmetic over the `DECARRY` equations. The remaining obligation is the
**carry/borrow word-level closure** of the successive `sub/sbc` steps (the
`word (val a - val b) = sum` facts, which the residual does not retain and
`DECARRY_RULE` abstracts into free `bitval carry_*`), not the multiplier
congruence — which is now discharged. The `p521` shift/`extr` close is out of
scope and untouched.

**No `===VERDICT===` was produced and the residual is not strictly smaller than
XCII.560.** What is established is that the previously named blocker (`mmpin`)
is closed and verified, and the true blocker is now precisely identified and
proved to be non-linear (borrow semantics), not the pins.

### 9.5 Non-regression (verbatim, post-change)

* **madd** `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`,
  **169177 B** (debug).
* **sm2 re-emit** byte-identical to XCII.558:
  `43e574f7016585158a532fa94916176b1f4ce40fcb53fd7150f6f9f61c247bf7`, **1680 B**
  (rotate/subtract fold: `multiplier_fold = None`, generic close unchanged).
* **100 sweep answers** (release emitter rebuilt):

  ```
  schedule_reordering: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
  instruction_substitution: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
  ```
* **Tests:** `cargo test --offline --lib arith` -> `342 passed; 0 failed`;
  `cargo test --offline --lib multiplier_fold` -> `1 passed; 0 failed`.
* **Clippy:** `cargo clippy --offline --lib --bins -- -D warnings` -> `rc=0`.

All heavy commands went through `tools/cap.sh` (cargo 8 G; kernel 3 G / 600 s;
lemma harness 3 G / 120 s). One target kernel run this continuation.

### 9.6 Boundary

* Development-exposed target; **no verdict, no admitted row, coverage stays
  256/898**.
* The `mmpin` chain and the pins are general (decoded `mul`/`umulh` pattern and
  decoded constants, no modulus name); no human proof read
  (`reachable=no read=no`).
* `git status --short` after this continuation:

  ```
   M src/tools/emit.rs
   M research/receipts/xcii560-p256k1-montgomery.md
  ```
