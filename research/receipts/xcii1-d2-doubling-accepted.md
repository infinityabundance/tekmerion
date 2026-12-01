# XCII.1 / 4.7 — D2 doubling accepted: p256, p384, sm2

- **Date:** 2026-12-01
- **Branch:** `staging`
- **Seal base (C1):** `3a4997ef38b335810e1a77c1cbd0bfeb83fb9db8`
- **Seal closure (C2, tag `freeze-xcii1-d2`):** `50b724c034deb5bde66d782d6645d07740c7aea4`
- **Seal record (C3):** `c119007bab67a3bd4db4458eab188d91e20ca553`
- **Protocol:** `research/protocols/structure-dispatch-preregistration.md` §4.7
- **Closure:** `research/protocols/structure-dispatch-d2-freeze-closure.json` (112 source files,
  `source_digest 0c2becf8…`); `freeze verify` and `freeze check-tag` both OK.

## Result

**3 of 3 D2 tasks accepted. Corpus 37 → 40 of 898.**

The subtract-modulus class (D2) routes to the **unchanged** `BRIDGE_ADD_REF_TAC` with the doubled
goal normalised by `REWRITE_TAC[MULT_2]`. No routine name or curve constant selects the route;
`tools/bridge.ml` is unchanged.

| task | class | limbs | emitted (sealed) | proof run | `STATEMENT_OK` |
|---|---|---|---|---|---|
| `arm.bignum_double_p256` | D2 subtract-modulus | 4 | 382,247 B `fab0dade…` | cap peak ≈ 2.04 GB | **yes** |
| `arm.bignum_double_p384` | D2 subtract-modulus | 6 | 382,258 B `d844c8d5…` | cap peak ≈ 2.08 GB | **yes** |
| `arm.bignum_double_sm2` | D2 subtract-modulus | 4 | 382,244 B `c9f70d29…` | cap peak ≈ 2.14 GB | **yes** |

## Evidence, verbatim

```
STATEMENT_OK task=arm.bignum_double_p256 aconv=1 hyps=0 axioms=3
STATEMENT_CHECK_COMPLETE task=arm.bignum_double_p256
STATEMENT_OK task=arm.bignum_double_p384 aconv=1 hyps=0 axioms=3
STATEMENT_CHECK_COMPLETE task=arm.bignum_double_p384
STATEMENT_OK task=arm.bignum_double_sm2 aconv=1 hyps=0 axioms=3
STATEMENT_CHECK_COMPLETE task=arm.bignum_double_sm2
```

Proved conclusions (verbatim tails):

```
==> bignum_from_memory (z,4) s = (2 * n) MOD p_256))
==> bignum_from_memory (z,6) s = (2 * n) MOD p_384))
==> bignum_from_memory (z,4) s = (2 * n) MOD p_sm2))
```

Each `.correct` has 0 `STATEMENT_FAIL` lines.

## Artifacts (paths and digests; `.bench/` is git-ignored)

| artifact | size | sha256 |
|---|---|---|
| `.bench/dropin/arm/p256/bignum_double_p256.correct` | 801,731 B | `3f3549297182d30f2551f6cab14860e5ef8fe81aee6dcb2edb32c3a1a4e41f63` |
| `.bench/dropin/arm/p384/bignum_double_p384.correct` | 804,714 B | `ce6c52e47093f22b545331c71cfef05d4f2d476a0cf78ddcce9642e5741afd1a` |
| `.bench/dropin/arm/sm2/bignum_double_sm2.correct` | 801,707 B | `9c246fb30fbabfc59a1403630fe8a8dab84baddbd627e948f56353f4623cb52d` |
| `.bench/dropin/arm/proofs/bignum_double_p256.ml` (injected) | 391,489 B | `e0edaff7…` |
| `.bench/dropin/arm/proofs/bignum_double_p384.ml` (injected) | 393,081 B | `26365a6b…` |
| `.bench/dropin/arm/proofs/bignum_double_sm2.ml` (injected) | 391,438 B | `191e54e0…` |

## Reproduction

Re-ran the sealed p256 phase-A emission at the seal and compared bytes:

```
wrote /tmp/xcii1-d2-h2.repro.answer … bytes=382247
fab0dade311eb3baa6bad02ecdd0cd98063259cab2dc0edf30a1d1d32355fd04  recorded
BYTE_IDENTICAL
```

The proof runs were not re-executed in this receipt; the recorded `.correct` files carry
`STATEMENT_OK … aconv=1 hyps=0 axioms=3`.

## Build environment (recorded because it is easy to lose)

The phase-B build needs the aarch64 assembler and the opam switch on the path, and the assembler's
`libopcodes` on `LD_LIBRARY_PATH` (the trap hit here twice):

```
PATH=<toolchain-aarch64>/bin:<hol-light/_opam>/bin:/usr/local/bin:/usr/bin:/bin:/usr/bin/core_perl
LD_LIBRARY_PATH=<toolchain-aarch64>/lib
CAML_LD_LIBRARY_PATH=<hol-light/_opam>/lib/stublibs:<…>/lib/ocaml/stublibs:<…>/lib/ocaml
make -j1 -B HOLDIR=<hol-light-stamp2> <dir>/bignum_double_<curve>.correct
```

## Scope and residual risks

- D2 **development** run, disclosed in §4.7.1: the class was known from the §9.2 classifier (decoded
  objects only), so this is coverage evidence for the mechanism, not a fresh held-out test.
- `double_p256k1` (D3) and `double_p521` (D4) remain unrouted; they need different closes.
- The D2 close is the SAT/reference route, not the algebraic residue close, so no
  `TEKMERION_RESIDUE_CLOSE` marker is expected (and none is required by the §4.7.4 rule).
- Trusted base unchanged: HOL Light kernel, OCaml runtime, aarch64 assembler, the statement-extraction
  oracle (reads each task's own `_CORRECT` conclusion only), and the emitted-answer/object
  correspondence.
