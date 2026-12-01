# XCII.2 — measured triple-p256 accumulator (input to `TRIPLE_RESIDUE_FOLD`)

- **Date:** 2026-12-01
- **Purpose:** record the exact post-simulation goal and accumulator hypotheses for
  `arm.bignum_triple_p256`, obtained by forcing the structural path and dumping the residue plan's
  context (temporary instrumentation, reverted; `bridge.ml` digest restored). This is the concrete
  shape a tripling close must fold; it corrects the "small-multiple close is a small composition"
  assumption with measurement.

## Goal (as seen by the residue dispatch)

```
(3 * (val n_0 + 2^64 n_1 + 2^128 n_2 + 2^192 n_3)) MOD p_256
  = val sum_s24 + 2^64 * val sum_s27 + 2^128 * val sum_s28 + 2^192 * val sum_s30
```

So the goal is `(3*n) MOD p = <4-limb written value>`. `bridge_add_residue_plan` fails immediately
(`dest_binop`) because it destructures `(M + N) MOD p`, and here the multiplicand is `3 * n`, not a sum.

## Accumulator hypotheses (verbatim)

```
&2 pow 64 * &(bitval carry_s4)  + &(val sum_s4)  = &(val (word_shl n_0 1)) + &(val n_0)
&2 pow 64 * &(bitval carry_s6)  + &(val sum_s6)  = &(val (word_subword (word_join n_1 n_0) (63,64))) + &(val n_1) + &(bitval carry_s4)
&2 pow 64 * &(bitval carry_s8)  + &(val sum_s8)  = &(val (word_subword (word_join n_2 n_1) (63,64))) + &(val n_2) + &(bitval carry_s6)
&2 pow 64 * &(bitval carry_s10) + &(val sum_s10) = &(val (word_subword (word_join n_3 n_2) (63,64))) + &(val n_3) + &(bitval carry_s8)
&2 pow 64 * &(bitval carry_s12) + &(val sum_s12) = &(val (word_ushr n_3 63)) + &(bitval carry_s10)
&2 pow 64 * &(bitval carry_s15) + &(val sum_s15) = &(val sum_s10) + &(val (word_shl (word_add sum_s12 (word 1)) 32))
&2 pow 64 * &(bitval carry_s16) + &(val sum_s16) = &(val sum_s12) + &(bitval carry_s15)
--(&2 pow 64) * &(bitval carry_s19) + &(val sum_s19) = &(val sum_s4)  - &(val (word_sub (word 0) (word_add sum_s12 (word 1))))
--(&2 pow 64) * &(bitval carry_s20) + &(val sum_s20) = &(val sum_s6)  - &(val (word_sub (word_shl (word_add sum_s12 (word 1)) 32) (word 1))) - &(bitval carry_s19)
--(&2 pow 64) * &(bitval carry_s21) + &(val sum_s21) = &(val sum_s8)  - &0 - &(bitval carry_s20)
--(&2 pow 64) * &(bitval carry_s22) + &(val sum_s22) = &(val sum_s15) - &(val (word_add sum_s12 (word 1))) - &(bitval carry_s21)
--(&2 pow 64) * &(bitval carry_s23) + &(val sum_s23) = &(val sum_s16) - &(val (word_add sum_s12 (word 1))) - &(bitval carry_s22)
&2 pow 64 * &(bitval carry_s24) + &(val sum_s24) = &(val sum_s19) + &(val sum_s23)
&2 pow 64 * &(bitval carry_s27) + &(val sum_s27) = &(val sum_s20) + &(val (word_and (word 4294967295) sum_s23)) + &(bitval carry_s24)
&2 pow 64 * &(bitval carry_s28) + &(val sum_s28) = &(val sum_s21) + &(bitval carry_s27)
&2 pow 64 * &(bitval carry_s30) + &(val sum_s30) = &(val sum_s22) + &(val (word_sub (word 0) (word_and (word 4294967295) sum_s23))) + &(bitval carry_s28)
```

## Decoding

- **3n computation (`s4`–`s12`).** The chain is `3n = 2n + n` done as a fused shift-add: `word_shl n_0 1`
  and the `word_subword (word_join _ _) (63,64)` terms produce the carried double, plus `n_i`; the top
  goes through `word_ushr n_3 63`. So `sum_s12` holds `h = (3n) DIV 2^256 ∈ {0,1,2}` and `carry_s12` its
  bit-256 carry-out. This is the flat `3n = low + E*h` telescope — foldable in principle.
- **Correction (`s15`–`s23`).** The routine sets `q = sum_s12 + 1` (`word_add sum_s12 (word 1)`) and
  subtracts `q·p` using shifts that mirror p256's sparse form: `word_shl (word_add sum_s12 (word 1)) 32`
  is `q·2^32`, and the low-limb `word_sub (word 0) (word_add sum_s12 (word 1))` is `−q`; the `word_and
  (word 4294967295) _` masks are the `2^32` slices of the p256 shape `2^256 − 2^224 + 2^192 + 2^96 − 1`.
  So the subtraction is a **modulus-specific** `q·p` decomposition, not a generic subtract-p limb chain.

## Why this is not a small composition

`SMALL_MULTIPLE_RESIDUE` and `TRIPLE_SHORT_RED` supply the arithmetic (`3n = q·p + r`, `r < p`,
`q = h+1 ≤ 3`). What the measured accumulator shows is that the **machine side** is two things: (a) the
`2n+n` shift-add telescope (foldable), and (b) a **`q·p` subtraction written out in p256's specific limb
idiom** (`q<<32`, `q<<... —` encoded against `2^256 − 2^224 + 2^192 + 2^96 − 1`). A recogniser for (b) is
prime-specific by construction, so the tripling close is a per-prime recogniser plus the two shared
lemmas — larger than the doubling D2 wrap and not mechanically derivable from the goal alone.

This is recorded so the next tripling attempt starts from the real accumulator (folds `s4..s12` for the
witness, then matches the p256 `q·p` subtraction for the selector/residue) rather than the `(m+n)` shape
the additive residue plan assumes. No tripling task is counted; coverage stays 48/898.

## Reuse design for the machine-word close (derived 2026-12-01)

`BRIDGE_ADD_REF_TAC` cannot be reused as-is: it `dest_binop (+)`s the multiplicand, and the tripling
multiplicand is `3·n`. The cheap fix is a *reference function* over `ref_add` (which already handles a
value that overflows the word, via its `word_ult s x` overflow check):

```
ref_triple (pw:W word) (x:W word) = ref_add pw (ref_add pw x x) x

TRIPLE_REF_VAL:
  !pw x. 0 < val pw /\ val x < val pw
    ==> val(ref_triple pw x) = (3 * val x) MOD val pw
```

`TRIPLE_REF_VAL` follows by composing `ADD_REF_VAL` twice:
`val(ref_add pw x x) = (2·val x) MOD pw`, then `val(ref_add pw (·) x) = (((2·val x) MOD pw) + val x) MOD pw`,
and `(a MOD p + b) MOD p = (a + b) MOD p` (`ADD_MOD`) collapses it to `(3·val x) MOD pw`. Every intermediate
is `< pw`, so the whole computation stays inside a 256-bit word even though `3·val x` exceeds it — no wider
word is needed.

Then `BRIDGE_TRIPLE_REF_TAC` mirrors `BRIDGE_ADD_REF_TAC`: rewrite `(3·val x) MOD p` to
`val(ref_triple (word p) xw)` with `SYM TRIPLE_REF_VAL_WORD`, unfold `ref_triple` (`ref_add … ref_add`) and
`LET_*`, and hand the resulting word equation to the CSAT finish (`BRIDGE_FINISH_KEEP_TAC`), which is what
closed the D2 doubles. This is provable and checked by the kernel; it is not yet written because the word
library and `ref_add` are only present in a real proof build (not the pure-`num` fast harness), so it must
be driven through full HOL builds.

## Fast-harness limitation (measured)

`VAL_WORD_ADD` / `ref_add` are **not** in `hol_lib` (the compiled core): a probe
`prove(\`val(word_add x y) = (val x + val y) MOD 2 EXP 64\`, ...)` fails `Unbound value VAL_WORD_ADD`. The
pure-`num` certificates (`TRIPLE_SHORT_RED`, `SMALL_MULTIPLE_RESIDUE`, `D2_RESIDUE_FOLD`) check because they
use only `MOD`/`DIV` core lemmas. The word-level tripling close therefore requires full builds, which is
why it is a multi-build session rather than a fast-harness lemma.
