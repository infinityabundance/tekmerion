# TELOS.033 — small-multiple composition certificates (3 lemmas, 0-hyp)

- **Date:** 2026-12-01 · **Branch:** `staging`
- **Artefact:** `tools/bridge_carry.ml`, verified verbatim by `tools/bridge_carry_check.ml`.
- **Status:** three proven, reusable arithmetic steps for the reduction/tripling telescopes.
  Not yet wired into a machine-level close; coverage stays **48/898**.

## Why these lemmas (mathematics, not registry infra)

Once quotient/remainder witnesses exist limb-by-limb, the recurring missing steps are: rewrite
`(k+1)·x`, compose witnesses across a **sum**, and take the `k → k+1` step. These are exactly what a
`3n = n + n + n` fold (tripling) and limb accumulations (multiplication/reduction) need.

## The certificates (`tools/bridge_carry.ml`, all `hyps=0`)

```
MUL_SUC : |- !k x. (k + 1) * x = k * x + x

RESIDUE_SUM : |- !p a b qa ra qb rb q r.
    0 < p /\ a = qa*p+ra /\ ra < p /\ b = qb*p+rb /\ rb < p /\
    ra+rb = q*p+r /\ r < p  ==> (a+b) MOD p = r

SMALL_MULTIPLE_STEP : |- !p k x qk rk q r.
    0 < p /\ x < p /\ k*x = qk*p+rk /\ rk < p /\
    rk + x = q*p+r /\ r < p  ==> ((k+1)*x) MOD p = r
```

- **`RESIDUE_SUM`** composes two witnesses across a sum; needs **no `a<p`/`b<p` and no gcd**, so it
  folds non-canonical intermediates for any modulus.
- **`SMALL_MULTIPLE_STEP`** is the **`n → 2n → 3n` inductive step**: given the residue of `k·x` and the
  residue of `rk + x`, it yields the residue of `(k+1)·x`. This is the number-theoretic core of the
  tripling close's `3n` computation, and it composes with `SMALL_MULTIPLE_RESIDUE[_NOCANON]`
  (`tools/bridge_triple.ml`).

Both use only `MOD_UNIQ`, `MOD_LT`, `MOD_ADD_MOD`, `RIGHT_ADD_DISTRIB` and arithmetic.

## Kernel check (command run, verbatim)

```
$ tools/cap.sh --timeout 600 12G -- .bench/tcheck-triple/check.exe
MUL_SUC hyps=0
RESIDUE_SUM hyps=0
SMALL_MULTIPLE_STEP hyps=0
cap.sh: group=634687 rc=0 sampled_group_peak_rss_kb=57772 max_process_vmhwm_kb=57772
```

The committed file is checked **verbatim** by `tools/bridge_carry_check.ml` (`open Hol_lib;;
open Hol_loader;;` + exact bytes + a print).

## The route that worked (for the record)

`SMALL_MULTIPLE_STEP` first failed two ways: (1) `(k+1)*x = k*x + x` is **not** proved by
`MULT_CLAUSES` alone — it needs `RIGHT_ADD_DISTRIB`; (2) composing through `MOD_ADD_MOD` hit tool-shape
issues. The working proof avoids both: rewrite with `MUL_SUC`, then give `MOD_UNIQ` an explicit
**value witness** `k*x + x = (qk+q)*p + r` (from `k*x = qk*p+rk` and `rk+x = q*p+r`, via
`RIGHT_ADD_DISTRIB` + `ARITH_TAC`).

## Scope

- Proven: the arithmetic steps. Not done: the machine-level telescope that *produces* the witnesses
  (`3n = low + E·h`, the p256 `q·p` correction) and the emitter wiring — those need the full word
  environment (measured: `VAL_WORD_ADD`/`ref_add` absent from the fast harness). No coverage change.
