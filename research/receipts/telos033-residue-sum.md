# TELOS.033 — additive residue-composition certificate (`RESIDUE_SUM`)

- **Date:** 2026-12-01 · **Branch:** `staging`
- **Artefact:** `tools/bridge_carry.ml`, verified verbatim by `tools/bridge_carry_check.ml`.
- **Status:** a proven, reusable arithmetic certificate for the *additive* fold of a
  reduction/tripling telescope. Not yet wired into a machine-level close; coverage stays **48/898**.

## Why this lemma (not more registry infra)

The review's demand is mathematical throughput. The recurring missing arithmetic step, once
quotient/remainder witnesses exist limb-by-limb, is **composing two witnesses across a sum**: reduce
the residues, add them, reduce again. `SMALL_MULTIPLE_RESIDUE[_NOCANON]` (`tools/bridge_triple.ml`)
handles `k·x`; `RESIDUE_SUM` handles `a + b`. Together they fold `3n = n + n + n` and limb
accumulations for multiplication/reduction.

## The certificate (`tools/bridge_carry.ml`, verbatim)

```
RESIDUE_SUM : |- !p a b qa ra qb rb q r.
    0 < p /\ a = qa * p + ra /\ ra < p /\
    b = qb * p + rb /\ rb < p /\
    ra + rb = q * p + r /\ r < p
    ==> (a + b) MOD p = r
```

Properties that matter for the machine closes:
- **No `a < p` / `b < p`** — only the residues are bounded, so it composes intermediate (noncanonical)
  values, which is what a running telescope produces.
- **No gcd / coprimality** — it is pure quotient/remainder composition, so it is usable for any
  modulus p (dense, sparse, pseudo-Mersenne).
- Proven by `MOD_UNIQ` + `MOD_ADD_MOD` only, so it is cheap and self-contained.

## Kernel check (command run, verbatim)

```
$ tools/cap.sh --timeout 600 12G -- .bench/tcheck-triple/check.exe
RESIDUE_SUM hyps=0
cap.sh: group=633863 rc=0 sampled_group_peak_rss_kb=57696 max_process_vmhwm_kb=57696
```

`hyps=0` = a genuine HOL Light kernel theorem. The committed file is checked **verbatim** by
`tools/bridge_carry_check.ml` (`open Hol_lib;; open Hol_loader;;` + exact bytes + a print).

## Attempted but not yet proven (honest)

`SMALL_MULTIPLE_STEP` — if `k·x` has residue `rk` and `rk + x` has residue `r`, then `(k+1)·x` has
residue `r` (the `n → 2n → 3n` inductive step). Attempts hit a `MATCH_MP_TAC`/`THENL`
tool-shape problem and a camlp5 quotation-parse problem in the deep nested form. It is **not**
claimed. Next: state it and prove it with the working `MP`+`CONJ` pattern once the parse form is
factored out (e.g., bind the sub-proofs before the `ACCEPT_TAC`).

## Scope

- Proven: the additive residue fold.
- Not done: the machine-level telescope that *produces* the witnesses (`3n = low + E·h`, the p256
  `q·p` correction), and the `SMALL_MULTIPLE_STEP` inductive companion. Those need the full word
  environment. No coverage change: still 48/898.
