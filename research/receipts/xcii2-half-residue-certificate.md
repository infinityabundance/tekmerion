# XCII.2 — halving residue certificate (odd-prime-parametric), kernel-checked

- **Date:** 2026-12-01
- **Branch:** `staging`
- **Artefacts:** `tools/bridge_half.ml` (certificates, 0 hypotheses each) and
  `tools/bridge_half_check.ml` (verbatim body + prints).
- **Status:** the **arithmetic core** of the halving close is proven and checkable in the fast
  `num` harness. It is **not yet wired into a machine-word close**, so coverage stays
  **48/898** (see *Scope*). This advances the "finish halving" priority (10 tasks:
  `arm/x86.bignum_half_{p256,p256k1,p384,p521,sm2}`).

## The spec being served

`bignum_half_*` has postcondition (`problems.json`, verbatim for p256):

```
(n < p_256 ==> bignum_from_memory (z,4) s = (inverse_mod p_256 2 * n) MOD p_256)
```

All five halving curves are odd primes, so `inverse_mod p 2` is the unique `m < p` with
`2*m ≡ 1 (mod p)`, i.e. `(p+1) DIV 2`. The machine computes the parity-conditioned half
`h = (n + (if ODD n then p else 0)) DIV 2` (add `p` when odd, then shift right; the ARM/x86
routines implement exactly this).

## The certificates (`tools/bridge_half.ml`, verbatim statements, all 0-hyp)

```
EVEN_NOT_SUC2 : |- !x y. ~(2 * x = 2 * y + 1)

MOD_TWICE : |- !p x. 0 < p /\ x < p
    ==> (2 * x) MOD p = (if 2 * x < p then 2 * x else 2 * x - p)

MOD_CANCEL_2 : |- !p a b.
    ODD p /\ a < p /\ b < p /\ (2 * a) MOD p = (2 * b) MOD p ==> a = b

HALF_SUM_EVEN : |- !p n. ODD p ==> EVEN (n + (if ODD n then p else 0))

HALF_RESIDUE : |- !p n. 0 < p /\ ODD p /\ n < p
    ==> (n + (if ODD n then p else 0)) DIV 2 = (n * ((p + 1) DIV 2)) MOD p
```

- **`MOD_CANCEL_2`** is the general statement that **2 is invertible modulo any odd `p`**:
  equal doubled residues give equal values. It is prime-parametric (no curve constants) and is
  reusable for any halving / odd-modulus select, not only the 10 half tasks.
- **`HALF_RESIDUE`** is the whole number-theoretic content of the halving close: the
  parity-conditioned half equals `(n * ((p+1) DIV 2)) MOD p`, i.e. `(inverse_mod p 2 * n) MOD p`
  once `inverse_mod p 2 = (p+1) DIV 2` is used. It is stated and proven for **every odd prime**,
  so it instantiates p256/p384/p256k1/sm2/p521 and any future odd modulus without change.

## Kernel check (commands run, verbatim output)

`tools/bridge_half_check.ml` is `open Hol_lib;; open Hol_loader;;` + the exact bytes of
`tools/bridge_half.ml` + a print per certificate. Built against the pinned fast `num` harness
(`.bench/s2n-bignum-bench/hol-light/hol_lib.cmxa`, camlp5 quotation filter) and run under the
mandatory cap:

```
$ tools/cap.sh --timeout 600 12G -- .bench/tcheck-triple/check.exe
EVEN_NOT_SUC2 hyps=0
MOD_TWICE hyps=0
MOD_CANCEL_2 hyps=0
HALF_SUM_EVEN hyps=0
HALF_RESIDUE hyps=0
cap.sh: group=400619 rc=0 sampled_group_peak_rss_kb=59116 max_process_vmhwm_kb=59116
```

`hyps=0` = genuine HOL Light kernel theorems (no assumptions beyond the stated antecedent). Only
core `num` lemmas are used (`EVEN_DOUBLE`, `ODD_DOUBLE`, `EVEN_AND_ODD`, `EVEN_ADD`, `EVEN_MOD`,
`NOT_ODD`, `ODD_EXISTS`, `MOD_UNIQ`, `MOD_MULT_LMOD`, `MOD_LT`, `MOD_LT_EQ`, `DIVISION_0`,
`MULT_AC`, `LEFT_ADD_DISTRIB`), so the file is self-contained for the fast harness.

## Scope — what is and is not done

- **Done:** the halving residue identity and its modular-cancellation core, prime-parametric,
  kernel-checked, with a reproducible verbatim check.
- **Outstanding (the word-level close):** folding the machine add-`p&1`/shift telescope to
  `2*h = n + (if ODD n then p else 0)`, and connecting `inverse_mod p 2 = (p+1) DIV 2`. Both sit in
  the s2n-bignum word environment (`val`, `ref_*`, `inverse_mod`), which the fast `num` harness
  does **not** provide (measured: `VAL_WORD_ADD`/`ref_add` are absent from `hol_lib`). This is a
  full-build session, the same class of blocker as the tripling close.
- **Unchanged numbers:** coverage stays **48/898**. This receipt claims a proven reusable
  arithmetic certificate, not a closed route.

## Why a separate file

Appending to `tools/bridge.ml` moves every inlined-answer digest and recorded golden. The LXXIII
`bridge_seeded.ml` precedent keeps prepared closes in their own `bridge_*.ml`, inlined only when
an answer calls their entry point, so `tools/bridge.ml` stays byte-identical. `bridge_half.ml`
follows it (as `bridge_triple.ml` and `bridge_d2.ml` did). Rendering a half answer that uses it
will inline `bridge_half.ml` and move only that answer.
