# LXIV — P3: the general two-carry residue theorem is proved

- **Date:** 2026-11-29
- **Branch:** `staging`, HEAD `440a600` + this change. Work under `.bench/twocarry/` (git-ignored);
  no tracked file touched. Orchestrator re-ran the proof itself (§3).
- **Result:** `TWO_CARRY_RESIDUE`, kernel-checked, **0 hypotheses**, axioms 3 before and 3 after. It
  drops the `2 * p <= E` restriction of the shipped `ADD_RESIDUE_FOLD` and keeps **both** carries, so it
  covers the band `E/2 < p < E` that the shipped lemma cannot express. Everything else in the shipped
  hypothesis set is retained.

## 1. The theorem

```
|- !p K M N S T E (c0:bool) (c1:bool).
     0 < p /\ p < E /\ p + K = E /\
     M < p /\ N < p /\
     M + N = S + E * bitval c0 /\
     S + K = T + E * bitval c1 /\
     S < E /\ T < E
     ==> ~(c0 /\ c1) /\
         (M + N) MOD p = (if c0 \/ c1 then T else S)
```

A corollary in the same file states the `R`-form used in the literature
(`S + (R - p) = T + R * bitval c1`), also with 0 hypotheses.

The proof splits on `c0` then `c1`; the four surviving linear shapes (`TC_FF`, `TC_FT`, `TC_TF`, `TC_TT`)
close with `MOD_UNIQ` at witness 0 or 1, and the `c0 = c1 = T` branch is impossible because it forces
`S < p` and `p <= S`.

## 2. It is a strict generalisation, and why

| | shipped `ADD_RESIDUE_FOLD` | `TWO_CARRY_RESIDUE` |
|---|---|---|
| `0 < p` | yes | yes |
| `p + K = E` | yes | yes |
| `M < p`, `N < p` | yes | yes |
| first chain `M+N = S + E*c0` | yes | yes |
| correction chain | `S+K = Z+E*c1` | `S+K = T+E*c1` |
| bounds | `S<E`, `Z<E` | `S<E`, `T<E` |
| **`2*p <= E`** | **required** | **dropped** |
| `p < E` | implied (`p < 2p <= E`) | stated |
| conclusion | `(M+N) MOD p = if c1 then Z else S` | `~(c0/\c1) /\ (M+N) MOD p = if c0\/c1 then T else S` |

Every instance of the shipped lemma satisfies the new hypothesis set, and when `2p <= E` the shipped
conclusion follows: `M+N < 2p <= E` forces `c0 = F`, so `c0 \/ c1 ≡ c1`. The new statement also covers
`E/2 < p < E`, where `c0` can be `T`.

## 3. Verification (orchestrator's own run)

```
sh .bench/twocarry/run.sh .bench/twocarry/two-carry.ml /tmp/orch_twocarry.log   → RC=0
# AX0 3
# TWO_CARRY_HYPS 0
# TWO_CARRY_INF 5976
# HELPERS_INF 44962
# SUPPORT_INF 50938
# TWO_CARRY_R_HYPS 0
# AX1 3
cap.sh: group=2104533 rc=0 sampled_group_peak_rss_kb=1032444 max_process_vmhwm_kb=1032444
```

Cost, one-time in the support library: **50,938 inferences** (5,976 for the theorem, 44,962 for the four
linear carry shapes and the `R`-form). Kernel user-CPU 0.0045 s.

## 4. What integration actually requires — and it is not a lemma swap

This is the finding that matters for the cross-field programme. `tools/bridge.ml` currently:

- guards `p < E` (line ~6332) and `2*p <= E` (~6334);
- requires the emitted written value's selector to be **exactly `~c13`** (`if not (is_neg cond && aconv
  (rand cond) c13) then failwith "selector is not the negation of the correction carry"`, ~6373);
- rewrites the right-hand side to `if c13 then tflat else sflat` (~6377) and applies `ADD_RESIDUE_FOLD`.

Under `2p <= E`, `c8 = F` always, so `c13` and `c8 \/ c13` coincide and the check is adequate. For a
full-width prime `c8` can be `T`, so the selector must be the **union** carry `~(c8 \/ c13)`. Replacing
the lemma therefore also requires the *emitter* to denote the union carry in the written value; the
lemma alone is necessary but not sufficient.

Whether the real p256 / p384 / p521 / secp256k1 / SM2 routines already realise a union-carry selector is
**unmeasured**. That is the next experiment, and it is cheap to run on the existing emitted chains
before any `tools/bridge.ml` change: inspect each task's final `cond` and the two carry flags.

A second, separate caution: `tools/bridge.ml` is inlined into **all 27 answer fixtures**, so any change
there re-stamps every fixture and every `STAMP_INFERENCES`. The 50,938 must be netted against whatever
`ADD_RESIDUE_FOLD` and its helpers currently cost if the new lemma *replaces* rather than *adds* — that
netting has not been measured and must be, before the support library grows.

## 5. Limits

- This is a lemma, not a route. Nothing here shows that any additional field takes the algebraic close;
  §LVIII.4's 1.004-billion-inference prize is untouched by this result.
- The 0-hypothesis status is kernel-verified; the *usefulness* of the statement depends on a machine
  selector that the p25519 route does not need and the other routes have not been checked for.
- The `R`-form corollary is proved but unused.
