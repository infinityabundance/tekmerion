# XCII.286 — the emitted accumulator lemma is the standalone theorem

- **Date:** 2026-12-07
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`
- **Item:** T11.49.3.1 (wire `MADD_ACC_FOLD_STATEFREE` by `MATCH_MP`).
- **Deliverable:** a provenance binding and a decision record. **No proof was run, no answer
  changed, coverage is unchanged at 254/898.**

## 1. What was in doubt

T11.49.3.1 said the emitter "still applies an inline `ISPECL` fold of `MADD_ACC_FOLD`, not
`MADD_ACC_FOLD_STATEFREE`", and asked for the standalone theorem to be wired in with `MATCH_MP`
so the close is general rather than `madd`-shaped. The concern is provenance: the statement the
close applies should be the one independently checked in `tools/accum_closure_check.ml`, not a
look-alike copy.

## 2. What the tree actually contains

The independently checked theorem is in `tools/accum_closure_check.ml`:

```
let MADD_ACC_FOLD_STATEFREE = prove
 (`!h0 l0 Z b2 b3 s2 s3:num.
      h0 < 2 EXP 64 /\ l0 < 2 EXP 64 /\ Z < 2 EXP 64 /\
      b2 = bitval (2 EXP 64 <= l0 + Z) /\
      b3 = bitval (2 EXP 64 <= h0 + b2) /\
      s2 = (l0 + Z) MOD 2 EXP 64 /\
      s3 = (h0 + b2) MOD 2 EXP 64
      ==> s2 + 2 EXP 64 * s3 + 2 EXP (2 * 64) * b3 =
          2 EXP 64 * h0 + l0 + Z`, …)
```

The emitter carries the **same statement** twice, in `MADD_ACC_CLOSE_HELPERS` and
`MADD_ZERO_TRIP_HELPERS` (a self-contained answer cannot add a library root). Extracting the
statement literal from `src/tools/emit.rs` and from `tools/accum_closure_check.ml` and
normalising whitespace gives identical strings:

```
emit: !h0 l0 Z b2 b3 s2 s3:num. h0 < 2 EXP 64 /\ l0 < 2 EXP 64 /\ Z < 2 EXP 64 /\ b2 = bitval (2 EXP 64 <= …
chk : !h0 l0 Z b2 b3 s2 s3:num. h0 < 2 EXP 64 /\ l0 < 2 EXP 64 /\ Z < 2 EXP 64 /\ b2 = bitval (2 EXP 64 <= …
equal: True
```

So the applied theorem *is* the standalone theorem; the only difference is the local binding
name `MADD_ACC_FOLD`.

## 3. How it is applied

`prologue_accumulator_close` already asserts each named hypothesis with `SUBGOAL_THEN … ASSUME_TAC`
(the digit equations, the two `MOD` facts, the word-valued carry fact) and then:

```
MATCH_MP_TAC (ISPECL [`val (read {mid} s0)`; `val (read {low} s0)`; `{zreg}`; `{b2}`; `{b3}`;
                      `val (sum_s2:int64)`; `val (sum_s3:int64)`] MADD_ACC_FOLD) THEN
ASM_REWRITE_TAC[VAL_BOUND_64; VAL_WORD_BITVAL]
```

`ISPECL` is the instantiation of the seven universally quantified variables; `MATCH_MP_TAC`
consumes the implication and leaves the hypotheses to the rewrite. This is **not** the XCII.239
defect (seven `EXISTS_TAC` after the match), and the close does not reconstruct the modular result
through an unrelated route.

## 4. Evidence (new regression test)

`tests/xcii286_accum_provenance.rs`:

```
$ tools/cap.sh 12G -- cargo test --offline --test xcii286_accum_provenance
running 3 tests
test emitted_prologue_lemma_is_the_standalone_theorem ... ok
test emitted_zero_trip_lemma_is_the_standalone_theorem ... ok
test the_fold_is_applied_by_matching_the_standalone_theorem ... ok
test result: ok. 3 passed; 0 failed; 0 ignored
```

The three assertions: both emitted helper blocks are the standalone statement; the fold block
instantiates it by `MATCH_MP_TAC (ISPECL … MADD_ACC_FOLD)` and contains no `EXISTS_TAC`.

## 5. Decision: no byte-changing rename

Renaming the emitted helper to `MADD_ACC_FOLD_STATEFREE` would change the `arm.bignum_madd`
answer (`9b72b5a0…`), forcing a new golden, a fresh kernel capture, a rebind of the dependency
closure and a re-run of the evaluator and replay. It would add **no semantic content**: the
statement already applied is the standalone statement (§2), and the instantiation already uses
`MATCH_MP_TAC` (§3). That rebinding cost is exactly the fragility T11.49.10.1 is meant to remove;
incurring it for a local name is not justified. The certificate ledger (XCII.280) already records
the obligation with `certificate = "MADD_ACC_FOLD_STATEFREE"`, so the provenance is visible
outside the tactic text.

## 6. What remains genuinely general

The *statement* is 64-bit / two-limb. `tools/accum_closure_general_check.ml` (XCII.264) proves
`DIGIT_SPLIT`, `ACC_FOLD_RADIX` (arbitrary `B`) and `ACC_FOLD_N` (arbitrary limb count), each with
`hyps=0` and mask `[1;2;3]`, but the emitter does not yet use them. Wiring the general fold into
the close is the real generality step; it changes the emitted proof and must be a deliberate
library-change event (new golden, capture, rebind, re-freeze). It is left open as such.

## 7. Scope

This receipt closes the **provenance** question of T11.49.3.1, not the general-radix wiring. No
kernel run was made here; the kernel result is the recorded XCII.254 check
(`===ACCUM_CLOSURE_OK===`, both theorems `hyps=0`, mask `[1;2;3]`). Coverage remains **254/898**.
