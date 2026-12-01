# XCII.1 — D2 two-sided (wrap) residue fold: kernel-checked lemma

- **Date:** 2026-12-01
- **Branch:** `staging`
- **Artifact:** `tools/bridge_d2.ml` — the lemma `D2_RESIDUE_FOLD`, proven with **0 hypotheses**.
- **Status:** the **mathematical core** of the D2 algebraic close is done and kernel-checked. The
  recogniser that consumes it is **not** wired, so this changes **neither coverage nor economy** yet
  (see *Scope*).

## Why a new lemma (not the existing residue close)

`ADD_RESIDUE_FOLD` (`tools/bridge.ml:6136`) carries the premise `2 * p <= E` (checked at
`bridge.ml:6334`). Against each curve's limb base `E = 2^(64*limbs)`:

| curve | limbs | 2p <= E | residue close applies? |
|---|---|---|---|
| p25519 | 4 | yes | yes (D1, solver-free) |
| p521 | 9 | yes | premise yes, but D4 shape (threshold/mask) is refused separately |
| p256 | 4 | **no** | no |
| p384 | 6 | **no** | no |
| p256k1 | 4 | **no** | no |
| sm2 | 4 | **no** | no |

For p256/p384/p256k1/sm2 the sum `M + N` (with `M, N < p`) can exceed `E`, so the carry-out `c8` is
live and the correction is a **two-sided subtract-with-borrow**, not the add-constant correction that
`ADD_RESIDUE_FOLD` recognises and not the `c8 = 0` world its `2*p <= E` premise guarantees.

## The lemma (`tools/bridge_d2.ml`, verbatim statement)

```
D2_RESIDUE_FOLD : thm =
  |- !p M N S Z E c8.
       0 < p /\ p < E /\ M < p /\ N < p /\
       M + N = S + (if c8 then E else 0) /\ S < E /\
       Z + p = S + (if S < p then E else 0) /\ Z < E
       ==> (M + N) MOD p = (if c8 \/ ~(S < p) then Z else S)
```

Reading: `S` is the truncated flat sum and `c8` its carry-out (`M + N = S` or `S + E`); `Z` is the
truncated difference (`Z + p = S`, plus `E` when the value borrowed, i.e. `S < p`); the machine writes
`Z` when `c8` or `S >= p` (no borrow), else `S`. This is the flat-sum lift of the word-level
`MOD_SUB_REF_A1` / `MOD_SUB_REF_A2` / `MOD_KEEP_REF` trio in `bridge.ml`, extended to a signed top
carry.

## Kernel check (command run, verbatim output)

The committed file is checked **verbatim**: `tools/bridge_d2_check.ml` is `open Hol_lib;; open
Hol_loader;;` + the exact bytes of `tools/bridge_d2.ml` + a print. Compiled against the pinned HOL
Light (`s2n-bignum-bench/hol-light/hol_lib.cmxa`) and run:

```
$ ./bridgecheck.exe
D2_RESIDUE_FOLD hyps=0
```

`hyps=0` means a genuine theorem (no assumptions beyond the stated antecedent), proven by `prove`, so
HOL Light's kernel has checked it. Only core HOL lemmas are used (`MOD_UNIQ`, `MOD_LT`,
`MULT_CLAUSES`, `ADD_CLAUSES`), so the file is self-contained and can be inlined on its own.

## Why a separate file (not appended to `bridge.ml`)

Appending the lemma to `tools/bridge.ml` moves the digest of every inlined answer and every recorded
golden (the `inline_answer` part count 390 -> 391, the four mode digests, `BRIDGE_DIGEST`, the
`curve_check` statement count 118 -> 119 and its report, the `instrument` phrase count and its report,
and all 27 answer fixtures). The LXXIII precedent for exactly this situation is `tools/bridge_seeded.ml`:
a prepared close lives in its own `bridge_*.ml`, inlined only into an answer that calls its entry
point, so `tools/bridge.ml` stays byte-identical. `D2_RESIDUE_FOLD` follows that precedent. Rendering an
answer that uses it will inline `bridge_d2.ml` and move only that answer.

## Scope — what is and is not done

- **Done:** the wrap-case residue lemma, kernel-checked, committed as `tools/bridge_d2.ml`, with a
  reproducible check (`tools/bridge_d2_check.ml`).
- **Outstanding (the recogniser):** `bridge_add_residue_plan` must additionally (i) fold the
  subtract-with-borrow telescope to `Z` and its borrow fact, (ii) connect the flat sums to the goal's
  operands `M, N`, (iii) match the selector to `c8 \/ ~(S < p)`, and (iv) apply `D2_RESIDUE_FOLD` in
  place of `ADD_RESIDUE_FOLD` when `2*p > E`. Only then are p256/p384/p256k1/sm2 doubles (and adds)
  solver-free, and only after re-proving those 6 tasks under the new route does the cost ledger move
  from ~47M–121M to ~1M strict inferences.
- **Unchanged numbers:** coverage stays **48/898** and 11/12 doubles stay solver-assisted. This receipt
  claims a proven lemma, not a closed route.

## Diagnostic: the exact shape a D2 recogniser must match (measured 2026-12-01)

Forcing `BRIDGE_ADD_REF_ALG_TAC` on `arm.bignum_double_p256` and dumping the post-simulation
hypotheses (temporary instrumentation, since reverted) gives the sum chain and the correction chain.
The **sum** limbs are self-adds in the `PAT_ADD0` shape, e.g.

```
&2 pow 64 * &(bitval carry_s3) + &(val sum_s3) = &(val n_0) + &(val n_0)
&2 pow 64 * &(bitval carry_s4) + &(val sum_s4) = ...
&2 pow 64 * &(bitval carry_s5) + &(val sum_s5) = ...
&2 pow 64 * &(bitval carry_s6) + &(val sum_s6) = ...
```

so `bridge_add_match_sum` folds them to `M = N = <input>` with carry-out `c8`. The **correction** limbs
are a subtract-with-borrow chain (negated limb base), not an add-constant:

```
--(&2 pow 64) * &(bitval carry_s10) + &(val sum_s10) = ...
--(&2 pow 64) * &(bitval carry_s11) + &(val sum_s11) = ...
--(&2 pow 64) * &(bitval carry_s13) + &(val sum_s13) = ...
--(&2 pow 64) * &(bitval carry_s14) + &(val sum_s14) = ...
```

`bridge_add_residue_plan` fails (its diagnostics fire) because `bridge_add_match_const` looks for an
add-constant telescope and there is none; it returns `None` and the dispatch falls back to the aggregate
close, which then fails `linear_ineqs: no contradiction` (the same fallback failure recorded for x86
doubling). **The recogniser therefore needs exactly:** a `--(&2 pow 64)*&(bitval ...)` subtract-chain
matcher folding to `Z + p = S + (if S < p then E else 0)` (reusing `CARRY_CHAIN_SUB_STEP/BASE` and the
`bridge_sub_*` fold, which already exist for `BRIDGE_SUB_RESIDUE`), plus matching the `CSEL` selector to
`c8 \/ ~(S < p)`, then `D2_RESIDUE_FOLD`. That is the remaining engineering; it is not yet written.

### Correction from the full goal dump (measured)

The complete goal from the same run is

```
((n_0 + 2^64 n_1 + 2^128 n_2 + 2^192 n_3) + (same)) MOD p
  = val(if carry_s14 then sum_s3 else sum_s8)
  + 2^64  * val(if carry_s14 then sum_s4 else sum_s10)
  + 2^128 * val(if carry_s14 then sum_s5 else sum_s11)
  + 2^192 * val(if carry_s14 then sum_s6 else sum_s13)
```

So the selector is **`carry_s14`, the subtract-chain borrow**, applied per limb — *not* the clean
`c8 \/ ~(S < p)` my lemma states. The doubling carry-out is folded away before the subtract by an extra
ripple (`&2 pow 64 * &(bitval carry_s8) + &(val sum_s8) = &(val sum_s3) + &1`, the `s7/s8` step), so at
selection time there is no live `c8`; the machine has already produced a carry-corrected 256-bit operand
and then does a plain borrow-select. Consequence: `D2_RESIDUE_FOLD` is a **true and reusable** wrap lemma,
but the p256/p384/sm2 routines need the recogniser to model 
(i) the `s7/s8` carry-absorption and (ii) a plain borrow-select (`carry_s14`), which is a *different*
combinator than the lemma's `c8 \/ ~(S<p)` selector. This is exactly the kind of machine-specific
choreography that has to be matched against the actual accumulator equations, confirmed by a closing
build — it is not inferable safely by inspection alone, which is why it is recorded here rather than coded
blind.
