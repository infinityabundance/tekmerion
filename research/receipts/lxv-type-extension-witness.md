# LXV — the type-extension witness is part of the identity: a soundness hole closed

- **Date:** 2026-11-29
- **Branch:** `staging`, HEAD `a5a86dd` + this change. `src/tools/proof_object.rs`, `src/bin/proof_object.rs`,
  and the LXIII wording.
- **Origin:** external review of `440a600`. The reviewer read the fix in LXIII and observed that the
  extension registry stored only two booleans, so nothing tied a second half to the *defining predicate*
  of the first. The finding is correct. It is fixed here, before any further benchmark work.

## 1. The defect

`new_basic_type_definition` returns two theorems from a **single** closed existence witness `|- P x`:

- `abs (rep a) = a` (the abs half), and
- `P r = (rep (abs r) = r)` (the rep half).

The object records them as two nodes under one `(type, abs, rep)` triple. After LXIII the checker
accepted the second half whenever the triple had been seen — but it never compared the halves' **parents**.
So an object could supply:

- `abs (rep a) = a` justified by `|- P1 x`, and
- `P2 r = (rep (abs r) = r)` justified by a different witness `|- P2 x`,

and the checker would treat them as one type extension. That is unsound: in the type defined by `P1`,
`rep (abs r) = r` holds everywhere, so the second theorem forces `P2 r` for every `r`. With
`P1 = \n. T` (witnessed by `0`) and `P2 = \n. n = 0` (also witnessed by `0`), that yields `r = 0` for all
`r : rty` — a falsehood. Both parents are legitimate theorems; only the *pairing* is illegitimate.

This was latent before LXIII as well, for any single-half object, but LXIII's relaxation made the pairing
reachable, so the reviewer is right that it had to be closed rather than assumed.

## 2. The fix

The registry value is no longer `(bool, bool)`. It is

```rust
#[derive(Debug, Default)]
struct TypeExtension {
    /// The parent theorem's conclusion (`P x`), set by the first half seen.
    witness: Option<TermRef>,
    abs_seen: bool,
    rep_seen: bool,
}
```

- On the **first** half of a triple: freshness, authorisation, registration, and the witness is recorded.
- On any **later** half: `alpha_eq(witness, parent.concl)` must hold, otherwise
  `Error::TypeExtensionMismatch { tyname }` — `refused: type definition {tyname} is justified twice by
  different witnesses`.

Alpha-equivalence (not node identity) is the right test: it binds `P`, the witness term and the
representation type, while tolerating bound-variable renaming. It accepts the real traces (both halves
carry the same parent node) and refuses a swap.

The `finish_validation` loop no longer requires both halves — that was withdrawn in LXIII and the
reviewer correctly flagged the receipt as still saying otherwise; LXIII is corrected. The loop is now an
explicit fail-closed invariant: an entry with neither half set is impossible by construction.

## 3. Hostile regression test

`g1_4_type_definition_halves_must_share_the_witness` builds two different closed predicates
`P1, P2 : bool -> bool`, each with its own witness theorem `|- P1 x` / `|- P2 x`, and asserts
`TypeExtensionMismatch` for **three** orderings:

| first half | second half | result |
|---|---|---|
| Abs from `P1` | Rep from `P2` | refused |
| Rep from `P2` | Abs from `P1` | refused |
| Abs from `P1` | Abs from `P2` | refused |

The same-witness path stays accepted (`g1_4_type_definition_rep_half_replays`), and a single half is still
accepted (`g1_4_type_definition_single_half_is_accepted`), because a pruned closure may legitimately
carry only one.

## 4. Verification

- `cargo test --offline`: **484 passed, 0 failed** (23 in the `proof_object` module, including the new
  hostile test).
- `cargo clippy --offline --all-targets -- -D warnings`: clean.
- The real converted trace still validates, which is the check that the fix did not over-refuse:

```
VALIDATED … "node_count":869725,"reachable":869725,"raw_nodes":872821,"imports":0,
"wall_ms":1375,"peak_rss_kb":141380,"axioms":["8b87f0cf","397b0b82","3af16d5f"]
cap.sh: group=2123547 rc=0 sampled_group_peak_rss_kb=133420 max_process_vmhwm_kb=141380   RC=0
```

## 5. What remains open on this path

- The reviewer's suggested richer record (predicate, representation type, type parameters, half flags)
  is realised here in the part that carries soundness weight — the witness conclusion already determines
  `P`, the representation type and the type variables (`tyvars` are computed from `P`). No separate
  `TypeId`/`TermId` bookkeeping is needed because the object's terms are interned and compared
  alpha-equivalently.
- Not audited in this pass: whether `Rule::Definition` and `Rule::Axiom` have analogous
  "second act under an existing name" holes. `Definition` refuses any rebinding outright (`G1.3`), and
  `Axiom` keys on the statement digest, so neither has a two-half structure; this is by inspection, not
  by hostile test.
- The remaining reviewer priorities — KF.02 profiling, canonical arenas, and the recorder interning that
  LXII identified as the blocker for self-contained export — are unchanged and untouched by this fix.
