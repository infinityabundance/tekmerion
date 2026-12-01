# XCII.2 — tripling: width-parametric short-reduction lemma, kernel-checked

- **Date:** 2026-12-01
- **Branch:** `staging`
- **Artifact:** `tools/bridge_triple.ml` — `TRIPLE_SHORT_RED`, proven with **0 hypotheses**.
- **Status:** a reusable certificate for the `3n` reduction step of tripling. It is **not** wired into a
  close yet, so coverage stays **48/898** (see *Scope*).

## Why this lemma

The human tripling proofs introduce a per-width lemma with a fixed prime and limb base
(`p256genshortredlemma`, `p384genshortredlemma`, `p256k1veryshortredlemma`, `sm2genshortredlemma`), all of
the shape

```
n < 3*E  ==>  let q = n DIV E + 1 in  q <= 3  /\  q*p <= n+p  /\  n < q*p+p
```

with `E` the limb base and `p` the prime. This is the single **parametric** statement that subsumes them
for a *dense* prime (`p` in `(3E/4, E]`), which is exactly the reviewer's "independent of ... specific
prime" requirement.

## The lemma (`tools/bridge_triple.ml`, verbatim statement)

```
TRIPLE_SHORT_RED : thm =
  |- !p E n.
       0 < p /\ p <= E /\ 3 * E <= 4 * p /\ n < 3 * E
       ==> (let q = n DIV E + 1 in
            q <= 3 /\ q * p <= n + p /\ n < q * p + p)
```

## Kernel check (command run, verbatim output)

The committed file is checked **verbatim**: `tools/bridge_triple_check.ml` is `open Hol_lib;; open
Hol_loader;;` + the exact bytes of `tools/bridge_triple.ml` + a print. Compiled against the pinned HOL
Light and run:

```
$ ./tcheck.exe
TRIPLE_SHORT_RED hyps=0
```

`hyps=0` = a genuine theorem checked by HOL Light's kernel. Only core HOL lemmas are used
(`DIVISION_0`, `MOD_LT_EQ`, `LE_LDIV_EQ`), so the file is self-contained.

## Instantiation scope (measured)

The hypotheses `p <= E` and `3*E <= 4*p` against each prime's limb base:

| curve | E | p <= E | 3E <= 4p | instance of TRIPLE_SHORT_RED |
|---|---|---|---|---|
| p256 | 2^256 | yes | **yes** | yes |
| p384 | 2^384 | yes | **yes** | yes |
| p256k1 | 2^256 | yes | **yes** | yes |
| sm2 | 2^256 | yes | **yes** | yes |
| p521 | 2^576 | yes | **no** | no |

So it instantiates the short-reduction lemma for the four *dense* primes. **p521 is sparse**
(`p ≈ 2^521 ≪ 2^576`, so `3n` never reaches `E`); its tripling uses a different *overflow-bit* route
(`x86.bignum_triple_p521.overflowbit8lemma`) and is not an instance of this lemma. Stated so the scope is
not overclaimed.

## Scope — what is and is not done

- **Done:** the width-parametric short-reduction certificate, kernel-checked, committed as
  `tools/bridge_triple.ml`, with a reproducible check.
- **Outstanding:** the rest of the tripling close — the fused `lsl`/`adds` 3n telescope over the machine
  accumulator, connecting it to `3*n`, the subtract-mask correction (a borrow-select on the limb base, the
  same family as the D2 wrap work), and then re-proving the 15 tripling tasks under it. Until that close
  exists, tripling is not attempted and no tripling task is counted.
- **Unchanged numbers:** coverage stays **48/898**; this receipt claims a proven reusable lemma, not a
  closed route.

## The generic residue certificate (second, `SMALL_MULTIPLE_RESIDUE`)

The short-reduction lemma supplies the quotient witness; the residue identity itself is the single generic
theorem the programme needs for any small multiple:

```
SMALL_MULTIPLE_RESIDUE : thm =
  |- !p k x q r.
        0 < p /\ 0 < k /\ x < p /\ k * x = q * p + r /\ r < p
        ==> q < k /\ (k * x) MOD p = r
```

Given a checked quotient witness `k*x = q*p + r` with `0 <= r < p`, this derives both the residue
identity `(k*x) MOD p = r` (via `MOD_UNIQ`) and the bound `q < k` (via `LT_MULT_RCANCEL`), independent of
the machine-code pattern that supplies the witness and independent of `k`. The machine-specific layer
(fused `lsl`/`adds`, carry chains, mask/borrow correction) need only produce the witness and its range;
this theorem does the arithmetic. Kernel-checked with **0 hypotheses**, verified verbatim by
`tools/bridge_triple_check.ml`:

```
$ ./tcheck.exe
TRIPLE_SHORT_RED hyps=0
SMALL_MULTIPLE_RESIDUE hyps=0
```

Together these two are the "single generic mathematical theorem that justifies the residue identity" plus
the per-width reduction bounds: coefficient-parametric and prime-parametric, aimed at tripling and
transferable to any `k*x MOD p` shape.

## Noncanonical-input generalisation (addressing the review)

The tripling theorem has **no** `x < p` assumption, but `SMALL_MULTIPLE_RESIDUE` requires it. Two further
kernel-checked lemmas (0 hypotheses each) separate that dependency:

```
SMALL_MULTIPLE_RESIDUE_NOCANON
  |- !p k x q r. 0<p /\ k*x = q*p + r /\ r<p ==> (k*x) MOD p = r      (* no x<p needed *)

SMALL_MULTIPLE_QUOTIENT_BOUND
  |- !p k x E q r. 0<p /\ 0<k /\ x<E /\ k*x = q*p + r /\ r<p
       ==> q <= (k * (E - 1)) DIV p                                   (* bound from x<E, not x<p *)
```

The residue identity needs only the quotient witness and `0 <= r < p` — never a canonical input. The
quotient bound is derived from the machine representation `x < E` (`E = 2^(w*L)`) as
`q <= floor(k*(E-1)/p)`, exactly the bound the review requires, so a machine that only knows `x` is an
`L`-limb value still gets a valid quotient bound. Verified verbatim (all four, `hyps=0`) by
`tools/bridge_triple_check.ml`:

```
$ ./tcheck.exe
TRIPLE_SHORT_RED hyps=0
SMALL_MULTIPLE_RESIDUE hyps=0
SMALL_MULTIPLE_RESIDUE_NOCANON hyps=0
SMALL_MULTIPLE_QUOTIENT_BOUND hyps=0
```

## Why a separate file

Appending to `bridge.ml` moves every inlined-answer digest and recorded golden; the LXXIII
`bridge_seeded.ml` precedent keeps prepared closes in their own `bridge_*.ml`, inlined only when an answer
uses them. `TRIPLE_SHORT_RED` follows that precedent (as `D2_RESIDUE_FOLD` did).
