# XCII.367 — the Montgomery prologue limb absorbed into the inner fold

Task: T11.64.2 (P0). Branch `staging`. This receipt records (A) the
kernel-checked HOL fact `MONT_PROLOGUE_FOLD`, (B) the Rust substitution that
derives the absorbed per-pass relation and its two negative controls, and (C)
the live promotion to the project's first `CertifiedDerivation`.

---

## A. Kernel fact: `MONT_PROLOGUE_FOLD`

Added to `tools/conservation_check.ml` and derived by instantiating the already
proved `OUTER_SHIFT_FOLD` (no fresh induction). Exact printed statement:

```
|- forall B N q Z n z0.
       0 < B /\
       Z 0 = z0 /\
       B * Z 1 = z0 + N * q 0 /\
       (forall k. 0 < k /\ k < n ==> B * Z (k + 1) = Z k + N * q k)
       ==> B EXP n * Z n = N * nsum {k | k < n} (\k. B EXP k * q k) + z0
```

The prologue is iteration 0 of the inner fold. The hypothesis
`B * Z 1 = z0 + N * q 0` is exactly the truncated machine boundary
`z0 + q*n0 = B*e` of `MONT_ENTRY_CARRY` (`N := n0`, `q 0 := q`, `Z 1 := e`); the
discarded high word `u` is already cancelled there and does not appear. With
`Z 0 = z0` as the carry-in (the entry value, not 0) and `d := q`, the surviving
relation is the outer shift, and the weighted sum over all limbs — the prologue
included — carries `q` at `k = 0`. No residual term is left over.

Reported line (verbatim from the kernel run):

```
MONT_PROLOGUE_FOLD hyps=0 stamp=[1; 2; 3]
```

So: **no hypotheses**, axiom mask exactly `[1; 2; 3]` (the three permitted
axioms `ETA_AX`, `SELECT_AX`, `INFINITY_AX`).

Command (one process, capped, `-j1` semantics):

```
free -g
tools/cap.sh --timeout 1800 12G -- bash -c \
  'cat tools/conservation_check.ml | LINE_EDITOR=env .bench/hol-light-stamp3/hol.sh > .bench/mont-prologue-fold.log 2>&1'
```

`free -g` before the run reported `available = 95` GiB. Output tail:

```
MONT_INVERSE_PRECONDITION hyps=0 stamp=[1; 2; 3]
MONT_ENTRY_CARRY hyps=0 stamp=[1; 2; 3]
MONT_PROLOGUE_FOLD hyps=0 stamp=[1; 2; 3]
ADD_CONSERVATION hyps=0 stamp=[1; 2; 3]
MULADD_CONSERVATION hyps=0 stamp=[1; 2; 3]
MULADD_FOLD_N hyps=0 stamp=[1; 2; 3]
MONT_CONSERVATION hyps=0 stamp=[1; 2; 3]
MONT_FOLD_N hyps=0 stamp=[1; 2; 3]
===CONSERVATION_FOLD_OK===
===WEIGHTED_RECURRENCE_OK===
```

`tools/cap.sh` summary line:

```
cap.sh: group=1858763 rc=0 sampled_group_peak_rss_kb=247296 max_process_vmhwm_kb=235480
```

`tools/montredc_check.ml` was not touched.

---

## B. The Rust fold change

File: `src/tools/arith_derive/montgomery.rs`. Entry point:
`FirstLimbComposition::absorb_prologue() -> PrologueFold` (also
`PrologueFold::absorb(&FirstLimbComposition)`).

The absorbed combined pass has the relation

```
B*Z_next - Z - q*N = 0
```

and the printed promotion line renders it as `B*Z_next = Z + q*N`. The entry
carry `e` is absent: it is internal to the fold (the carry out of limb 0), and
the quotient definition carries it into `Z_next`.

### Checked substitution

The substitution is a real `EliminationCertificate` replayed by the existing
elimination checker (`arith_derive::check::EliminationCertificate::check/v1`).
The four decoded originals, all degree 1 over their atoms, are:

```
E1:  Z - z0 - B*Z_hi                 = 0    (accumulator split)
E2:  q*N - q*n0 - B*q*n_hi           = 0    (modulus split, scaled by q)
E3:  z0 + q*n0 - B*e                 = 0    (prologue limb, iteration 0)
E4:  Z_next - e - Z_hi - q*n_hi      = 0    (shifted accumulator)
```

with multipliers `(-1, -1, -1, +B)`:

```
- E1 - E2 - E3 + B*E4 = B*Z_next - Z - q*N.
```

`e` is the only eliminated quantity; it appears in `E3` and `E4` and cancels.
`Eligibility` and the exact result are checked by `EliminationCertificate::check`
(`combined.same_as(result)`), not asserted.

**Representation note (so the claim is exact, not approximate).** The product
`q*N` (and the limbs `q*n0`, `q*n_hi`) is carried as the project's typed
product atom (`Quantity::Product`, rendered `q*N`), because the elimination
checker replays degree-1 relations. This is the same mathematical monomial as
the existing degree-2 `Monomial::product(q, N)` used by
`FirstLimbComposition::composition`; the test
`the_prologue_limb_absorbs_into_the_inner_fold_and_promotes_to_a_certified_derivation`
checks the bridge `matches_positional_composition`, which expands the atom back
to `q*n` and compares the (sign-reversed) relation to
`composition.composition`.

### Negative controls (ordinary `#[test]`, default `--lib` suite)

Both are in `src/tools/arith_derive/montgomery.rs` and pass in the default
suite.

1. `without_prologue_absorption_the_entry_carry_survives_and_is_not_the_absorbed_relation`.
   The unabsorbed transcription (`B*Z_next = Z + q*N + e`) keeps `e` as an
   additive residual, is **not** `same_as` the absorbed relation, and a bare
   label for it is `DerivedCandidate`. Removing the prologue equation `E3` from
   the certificate makes the replay fail with
   `CertificateError::ResultMismatch` — the absorbed relation is not reproduced.

2. `forcing_exact_truncation_does_not_reproduce_the_absorbed_relation`.
   Forcing `u = 0` replaces the machine low word `q` by the untruncated product
   `z0*w` and the corrected carry `e` by `z0*C_inv`. That route yields
   `B*Z_next = Z + (z0*w)*N`, not `B*Z_next = Z + q*N`; claiming the machine
   absorbed relation from the `u = 0` equations is refused with
   `CertificateError::ResultMismatch`. The test also checks numerically on the
   `B = 10` / `B = 16` grid that `q = (z0*w) MOD B` differs from `z0*w`
   whenever the discarded high word `u` is nonzero.

A third test, `the_source_term_is_placed_by_the_outer_weighted_sum_not_the_absorbed_pass`,
confirms the placement clause: the per-pass relation mentions neither `R` nor
the source `a`; the displacement `N*Q` and the source `R*A` appear in
`weighted_transport_contribution` (the outer weighted sum), exactly where the
transport puts them.

### Live promotion

`PrologueFold::build` mints the witness through
`EliminationCertificate::certify()`, takes `candidate_label()`, and promotes
with `DiscoveryLabel::certified_derivation(witness)`. There is no hand-written
level and no bypass: on a refused replay the outcome is
`Derivation::Unchecked(reason)` and the label stays `DerivedCandidate`.

Observed output of the promotion test (`--nocapture --exact`):

```
T11.64.2 absorption: relation=B*Z_next = Z + q*N ; derivation=Discovered ; level=certified-derivation ; evidence.level=certified-derivation ; checker=Some("arith_derive::check::EliminationCertificate::check/v1")
```

The test additionally asserts `label.evidence().algebraic().is_some()`,
`label.checker_identity() == Some(ELIMINATION_CHECKER_IDENTITY)`,
`label.counts_as_certified_discovery() == true`, and
`label.counts_as_accepted_proof() == false`.

The external integration test
`the_montgomery_prologue_is_absorbed_and_promoted_to_a_certified_derivation` in
`tests/xcii364_mont_discovery.rs` repeats the construction through the public
API and asserts the same level, so the promotion is live from outside the
crate as well.

The kernel fact is recorded in `src/tools/arith_derive/library_fact.rs` as
`MONT_PROLOGUE_FOLD` with the exact statement and the provenance
`tools/conservation_check.ml (from OUTER_SHIFT_FOLD; T11.64.2)`.

---

## C. Honest scope

This is an **algebraic** `CertifiedDerivation`: a linear substitution over the
decoded relations was replayed exactly by the elimination checker and reproduces
`B*Z_next - Z - q*N = 0` with the prologue carry `e` internal. It is **not** a
machine-code correctness theorem, it is **not** a `MachineSemanticCertified`
result, and it is **not** a 255→256 benchmark claim. No trusted-base admission
is claimed or performed: the evidence record reaches
`CertificationLevel::CertifiedDerivation` (algebraic certification) and stops
there. The kernel fact `MONT_PROLOGUE_FOLD` is an instance of `OUTER_SHIFT_FOLD`
and is reported at `hyps=0`, mask `[1; 2; 3]`.

---

## Appendix — correction (T11.65.4, appended after the original record)

The bound variable printed as `z0` in section A above has been renamed to
`Z0`.  `z0` already denotes the LOW LIMB in the entry-carry work
(`MONT_ENTRY_CARRY`, and `montgomery.rs`); using it for the fold's entry value
was an overload.  The hypothesis is

```
Z 0 = Z0
```

i.e. the **entry value** of the fold, and it is **not** "carry-in 0".  (The
`RADIX_FOLD` instance over limbs `0..K-1` is the separate object whose own
carry-in is 0.)  The kernel statement now reads:

```
|- forall B N q Z n Z0.
       0 < B /\
       Z 0 = Z0 /\
       B * Z 1 = Z0 + N * q 0 /\
       (forall k. 0 < k /\ k < n ==> B * Z (k + 1) = Z k + N * q k)
       ==> B EXP n * Z n = N * nsum {k | k < n} (\k. B EXP k * q k) + Z0
```

and still reports `MONT_PROLOGUE_FOLD hyps=0 stamp=[1; 2; 3]`.  This appendix
corrects the quotation without altering the original record.  See
`research/receipts/xcii376-fold-entry-and-m5.md` for the run.
