# XCII.364 — discovery certification levels (T11.60.7.1) and append-only receipts (T11.60.7.2)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, HEAD `bab4dee` (checked out; **no commit, no push**)
- supersedes: []
- superseded_by: null
- Scope: add `CertificationLevel` to the discovery/construction types, make a
  construction-site label a `DerivedCandidate`, count only
  `CertifiedDerivation` / `AdmittedTheorem`, and state the append-only receipt
  policy. No `TODO.md`, sealed target, or `research/axis-a/**` change.

## 1. Resource record (`AGENTS.md` §7a)

At task start:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          14         101           0          11         111
Swap:            125          23         101
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.2T  119G  91% /mnt/1tb_kingston
```

Available memory (~111 G) is far above 3× the 8 G cap; disk had 119 G free. All
four commands ran through `tools/cap.sh` at 8 G, one at a time; none fired. No
HOL Light proof build ran — these are Rust test/lint runs only.

## 2. What was added

### 2.1 `CertificationLevel` (`src/tools/arith_derive/certification.rs`, new)

```rust
pub enum CertificationLevel {
    DerivedCandidate,
    CertifiedDerivation,
    AdmittedTheorem,
}
```

- `counts_as_certified_discovery()` is true only for
  `CertifiedDerivation | AdmittedTheorem`; `counts_as_accepted_proof()` uses the
  same rule. `certified_discovery_count` / `accepted_proof_count` implement the
  metrics over a sequence of recorded levels.

### 2.2 `DiscoveryLabel` is opaque; construction yields a candidate

`DiscoveryLabel` moved from `fold.rs` into `certification.rs` as a struct with a
**private** `level`. The only publicly constructible value is
`DiscoveryLabel::derived_candidate()`. Raising it requires a
`CertificationWitness` (minted only by a successful replay) or an
`AdmissionWitness` (reserved for the trusted-base admission path). A label built
by hand is therefore always `DerivedCandidate`; constructing a label is not proof
of discovery.

`sum_weighted_fold` now sets `label: DiscoveryLabel::derived_candidate()`. Its
`LabelledRelation` record exposes `level()` and `counts_as_certified_discovery()`.

### 2.3 Certificate and construction-ledger wiring (feasible path)

- `check::EliminationCertificate::certify()` replays the certificate and, only on
  success, mints the `CertificationWitness`. `certification_level()` returns
  `CertifiedDerivation` iff `check()` succeeds, otherwise `DerivedCandidate`. The
  certificate is publicly constructible, so holding one proves nothing; the
  witness is the certification.
- `remainder::Derivation::certification_level()` maps the construction
  provenance: `Discovered` (a machine-checked substitution) is
  `CertifiedDerivation`; `Fallback` / `Unchecked` / `Unsupported` are
  `DerivedCandidate`.
- `remainder::DerivationRecord` gains `pub certification: CertificationLevel`
  **next to** `pub construction: Derivation`. The existing `construction` value is
  unchanged; the level is an explicit companion field, so no record is silently
  reclassified.

**Scope note.** The crate-level emitter certificate ledger
(`src/tools/certificate.rs`, `Provenance` / `CertificateRecord`) is **not** in
this task's permitted edit set, so it is unchanged. `provenance = discovered` in
`research/axis-a/route-census.json` therefore remains a construction-site label;
per §2.2 that is a `DerivedCandidate`, and no level is inferred or rewritten for
it. This is the "where feasible" part of the brief.

## 3. CLAIMS construction-split wording (T11.60.7.1)

`research/CLAIMS.md`, construction-split row: the row now states that the
`discovered 1` is the madd P3 certificate-ledger record **at its recorded level**;
the emitter writes the construction-site token `discovered`, which is a
`DerivedCandidate`; the route census records no certification level, so it yields
**0 certified discoveries**; a `DerivedCandidate` alone is not a certified
discovery. **The count stays 1** — it is not changed without a record.

## 4. Append-only receipts (T11.60.7.2)

Added `research/receipts/README.md`: receipts are append-only; corrections are
appended, never rewritten; each new experiment receipt declares `supersedes` and
`superseded_by`. The Montgomery discovery receipt
(`xcii364-mont-discovery.md`) remains appended-to, not rewritten. This receipt
uses the policy (`supersedes: []`, `superseded_by: null`).

## 5. Commands and output (verbatim)

### 5.1 `cargo test --offline --lib arith_derive`

```
$ tools/cap.sh 8G -- cargo test --offline --lib arith_derive
...
test result: ok. 153 passed; 0 failed; 0 ignored; 0 measured; 547 filtered out; finished in 0.01s

cap.sh: group=338460 rc=0 sampled_group_peak_rss_kb=2943204 max_process_vmhwm_kb=3009948
```

### 5.2 `cargo test --offline --test tools_arith_derive`

```
$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
...
test result: ok. 147 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.24s

cap.sh: group=339170 rc=0 sampled_group_peak_rss_kb=4840000 max_process_vmhwm_kb=3197104
```

The four new tests are listed by the binary:

```
$ cargo test --offline --test tools_arith_derive -- --list | grep -E "candidate|certification|masquerade|replayed_certificate"
a_derived_candidate_is_not_a_certified_discovery: test
a_hand_constructed_candidate_cannot_masquerade_as_certified: test
a_replayed_certificate_yields_a_counted_certification: test
the_construction_record_records_its_certification_level: test
```

### 5.3 `cargo test --offline --test xcii364_mont_discovery`

```
$ tools/cap.sh 8G -- cargo test --offline --test xcii364_mont_discovery
...
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

cap.sh: group=341812 rc=0 sampled_group_peak_rss_kb=299452 max_process_vmhwm_kb=273360
```

### 5.4 `cargo clippy --offline --all-targets -- -D warnings`

```
$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.41s
cap.sh: group=341936 rc=0 sampled_group_peak_rss_kb=2611744 max_process_vmhwm_kb=849340
```

## 6. Tests added

`src/tools/arith_derive/certification.rs` (unit): candidate is not counted;
certified derivation counts; admitted theorem counts; the metric skips
candidates; level ordering; token round-trip.

`tests/tools_arith_derive.rs` (integration):

- `a_derived_candidate_is_not_a_certified_discovery` — a public label is
  `DerivedCandidate` and contributes 0.
- `a_replayed_certificate_yields_a_counted_certification` — a replayed
  `EliminationCertificate` mints the witness; the resulting label is
  `CertifiedDerivation` and counts 1.
- `a_hand_constructed_candidate_cannot_masquerade_as_certified` — a tampered
  certificate yields `Err` from `certify()`, and a hand-built label stays a
  candidate.
- `the_construction_record_records_its_certification_level` — `Derivation`
  levels and the `DerivationRecord.certification` companion field, next to the
  unchanged `construction`.

`tests/xcii364_mont_discovery.rs`: the fold's construction-site label assertion
now requires `CertificationLevel::DerivedCandidate` and
`!counts_as_certified_discovery()`.

## 7. `git --no-pager diff --stat`

```
$ git --no-pager diff --stat
research/CLAIMS.md                  |   2 +-
src/tools/arith_derive/check.rs     |  21 ++++++++++
src/tools/arith_derive/fold.rs      |  37 +++++++++++-------
src/tools/arith_derive/mod.rs       |   2 +
src/tools/arith_derive/remainder.rs |  24 ++++++++++++
tests/tools_arith_derive.rs         | 116 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++
tests/xcii364_mont_discovery.rs     |  15 +++++---
7 files changed, 197 insertions(+), 20 deletions(-)
```

Untracked (not in the diff): `src/tools/arith_derive/certification.rs`,
`research/receipts/README.md`, and this receipt.

```
$ git --no-optional-locks status --short
 M research/CLAIMS.md
 M src/tools/arith_derive/check.rs
 M src/tools/arith_derive/fold.rs
 M src/tools/arith_derive/mod.rs
 M src/tools/arith_derive/remainder.rs
 M tests/tools_arith_derive.rs
 M tests/xcii364_mont_discovery.rs
?? research/receipts/README.md
?? research/receipts/xcii364-certification-levels.md
?? src/tools/arith_derive/certification.rs
```

No commit, no push.

## 8. Honest scope

- The taxonomy is explicit and the metric rule is tested, but the top-level
  emitter ledger (`src/tools/certificate.rs`) is unchanged because it is outside
  the permitted edit set. The madd P3 `discovered` record therefore remains a
  construction-site `DerivedCandidate`; the CLAIMS wording says so and the count
  is unchanged.
- `AdmittedTheorem` has no public minting path: admission is a reviewed decision
  and no decision record exists in this task. It is exercised in-crate to prove
  the metric rule; it is not claimed for any live theorem.
- `Derivation::Discovered` is mapped to `CertifiedDerivation` because its
  documented meaning is a machine-checked substitution that reproduced the
  relation. That is a property of the recorded replay, not of the emitted
  `discovered` token.
- The `sampled_group_peak_rss_kb` values are the 0.5 s sampler; these runs finish
  in under a second, so they are indicative only. `rc=0` in every case.

---

# Append 2026-12-08 — T11.61.1.1 / T11.61.1.2 (witness identity, separated metrics)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, HEAD `c3acac0` (checked out; **no commit, no push**)
- `supersedes`: [] (this is an append to the same receipt, not a replacement)
- `superseded_by`: null
- Scope: replace the identity-free `CertificationWitness` with an object-bound
  checked result; separate algebraic certification from machine-semantic
  certification and from accepted proofs; add a cross-relation reuse regression.
  No `TODO.md`, sealed target, or `research/axis-a/**` change. The pre-existing
  `TODO.md` modification (63 lines) was already present at task start and was
  not touched.

## 9. Resource record (`AGENTS.md` §7a)

At task start:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          25          82           0          18         100
Swap:            125          30          94
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.2T  118G  91% /mnt/1tb_kingston
```

Available memory (~100 G) is above 3× the 8 G cap; disk had 118 G free. Every
run went through `tools/cap.sh` at 8 G, one at a time; none fired. No HOL Light
proof build ran — these are Rust test/lint runs only.

## 10. `CertificationWitness` is object-bound (T11.61.1.1)

`src/tools/arith_derive/certification.rs` replaces

```rust
pub struct CertificationWitness { _minted: () } // Copy + Clone
```

with a checked result that carries the object the checker verified:

```rust
pub struct CertificationWitness {
    relation_digest: String,     // canonical digest of the verified result relation
    context_digest: String,      // base, equations, multipliers, eliminated, side conditions
    certificate_digest: String,  // checker identity + context + result
    checker_identity: &'static str,
}
```

- Neither `Copy` nor `Clone`: a successful replay yields one witness for one
  verified object. The fields are private; only `check.rs` can call the
  `pub(crate)` constructor.
- `ELIMINATION_CHECKER_IDENTITY` is a stable string recorded in every witness;
  a promotion additionally refuses a witness whose checker identity is not the
  one the transition requires.
- `relation_digest` is SHA-256 over a canonical, order-independent encoding of
  `LinearEquation::canonical_monomials()` (`certification::relation_digest`).
- `check::EliminationCertificate::certify()` now computes all four values from
  `self.result` (the relation the replay actually checks) and mints the witness
  only after `check()` succeeds.

A `DiscoveryLabel` is now either unbound (`derived_candidate()`, unchanged
signature) or bound to a relation digest (`for_relation(&LinearEquation)`).
`certified_derivation(witness)` returns
`Result<DiscoveryLabel, PromotionRefusal>` and refuses:

- `CandidateIsUnbound` — the label names no relation, so no witness can promote
  it;
- `RelationMismatch { candidate, witness }` — the witness verified a different
  relation (the required cross-candidate regression);
- `CheckerMismatch { expected, found }` — a witness from another checker.

Construction sites now bind their label: `sum_weighted_fold` and
`telescope_loop_carried` call `DiscoveryLabel::for_relation` on the relation they
produced. `tests/go_adx_streams.rs` (outside the permitted edit set) compiles
unchanged: it only uses `derived_candidate()`, whose level and metrics are as
before.

## 11. Four distinct dimensions, two distinct metrics (T11.61.1.2)

`CertificationLevel` keeps every existing token and gains one level:

| level | token | dimension |
| --- | --- | --- |
| `DerivedCandidate` | `derived-candidate` | construction provenance |
| `CertifiedDerivation` | `certified-derivation` | algebraic certification (replay) |
| `MachineSemanticCertified` | `machine-semantic-certified` | machine-code correctness theorem |
| `AdmittedTheorem` | `admitted-theorem` | trusted-base admission |

Metric rules:

```rust
counts_as_construction_provenance()        // every level (trivially true)
counts_as_algebraic_certification()        // >= CertifiedDerivation
counts_as_machine_semantic_certification() // >= MachineSemanticCertified
counts_as_certified_discovery()            // == counts_as_algebraic_certification()
counts_as_accepted_proof()                 // == counts_as_machine_semantic_certification()
```

So `counts_as_accepted_proof()` is **not** an alias of
`counts_as_certified_discovery()`: an algebraic elimination certificate counts
as a certified discovery but not as an accepted proof. `accepted_proof_count`,
`certified_discovery_count`, `algebraic_certification_count` and
`machine_semantic_certification_count` implement the four dimensions over a
sequence of recorded levels.

**No silent reclassification.** The levels already recorded in this receipt
(`DerivedCandidate`, `CertifiedDerivation`, `AdmittedTheorem`) keep their names
and tokens. Only the *derived* metric changed: a recorded
`certified-derivation` remains an algebraic certification and now correctly
does not count as an accepted proof. No record's level is rewritten.

`MachineSemanticWitness` is a distinct witness type so an algebraic witness
cannot be presented as machine-semantic. No machine-semantic checker is wired
in this task: `MachineSemanticWitness::mint` is `pub(crate)` and reserved, and
its promotion is exercised only in-crate to prove the dimension is distinct.
`AdmissionWitness` is unchanged and still has no public minting path.

`remainder::Derivation::certification_level()` is unchanged in mapping but
re-documented as the **algebraic** dimension: `Derivation::Discovered` (a
checked substitution) is `CertifiedDerivation`, the rest remain
`DerivedCandidate`. `DerivationRecord` still records the level next to the
unchanged `construction` field.

## 12. Regression tests

Unit (`certification.rs`): a public/unbound candidate counts nowhere; a
relation-bound candidate is still a candidate; an algebraic derivation counts
as a discovery but **not** an accepted proof; a machine-semantic certificate
counts as an accepted proof; admission counts as both; a witness for relation
`a` cannot promote a candidate for `b` (`RelationMismatch`); an unbound candidate
cannot be promoted; a witness from another checker is refused; the two metrics
differ on the four-level sequence; level ordering; token round-trip; canonical
relation digests.

Integration (`tests/tools_arith_derive.rs`):

- `a_replayed_certificate_yields_a_counted_certification` — the witness digest
  equals `relation_digest(&result)`, the promoted label is
  `CertifiedDerivation`, `counts_as_certified_discovery()` is true and
  `counts_as_accepted_proof()` is false.
- `a_witness_for_one_relation_cannot_promote_another` — a valid witness for the
  composed certificate presented with an unrelated relation is refused with
  `PromotionRefusal::RelationMismatch`; the two digests are distinct.
- `a_hand_constructed_candidate_cannot_masquerade_as_certified` — a tampered
  certificate mints nothing, and even a genuine witness cannot promote an
  unbound `derived_candidate()` (`CandidateIsUnbound`).
- `the_construction_record_records_its_certification_level` — unchanged mapping,
  no reclassification.

`tests/xcii364_mont_discovery.rs`: the fold and telescope labels are also
asserted to carry a relation digest and to be neither certified discoveries nor
accepted proofs.

## 13. Commands and output (verbatim)

### 13.1 `tools/cap.sh 8G -- cargo test --offline --lib arith_derive`

```
$ tools/cap.sh 8G -- cargo test --offline --lib arith_derive
...
test result: ok. 167 passed; 0 failed; 0 ignored; 0 measured; 550 filtered out; finished in 0.02s

cap.sh: group=622513 rc=0 sampled_group_peak_rss_kb=25960 max_process_vmhwm_kb=25960
```

(The first, compiling run reported `Compiling tekmerion v0.4.1` and a `Finished`
line for the `test` profile in 15.45s; the rerun above is the cached 0.02 s run.)

### 13.2 `tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive`

```
$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
...
test result: ok. 148 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.24s

cap.sh: group=622752 rc=0 sampled_group_peak_rss_kb=6152576 max_process_vmhwm_kb=3742316
```

### 13.3 `tools/cap.sh 8G -- cargo test --offline --test xcii364_mont_discovery`

```
$ tools/cap.sh 8G -- cargo test --offline --test xcii364_mont_discovery
...
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

cap.sh: group=625809 rc=0 sampled_group_peak_rss_kb=307764 max_process_vmhwm_kb=317320
```

### 13.4 `tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings`

```
$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 5.65s
cap.sh: group=625961 rc=0 sampled_group_peak_rss_kb=3391168 max_process_vmhwm_kb=1322592
```

## 14. `git --no-pager diff --stat`

```
$ git --no-pager diff --stat
TODO.md                                 |  63 ++++++
src/tools/arith_derive/certification.rs | 597 ++++++++++++++++++++++++++++++++++++++++++++++------
src/tools/arith_derive/check.rs         |  66 +++++-
src/tools/arith_derive/fold.rs          |  18 +-
src/tools/arith_derive/remainder.rs     |  14 +-
tests/tools_arith_derive.rs             |  75 ++++++-
tests/xcii364_mont_discovery.rs         |   8 +
7 files changed, 761 insertions(+), 80 deletions(-)
```

The `TODO.md` row was already modified at task start and was not touched by
this task. This receipt is appended after the diff was taken, so it does not
appear in the stat above. No commit, no push.

## 15. Honest scope

- The machine-semantic dimension has no checker in this task. It exists as a
  distinct level and a distinct witness type; no live theorem is claimed at
  that level, and no existing record is promoted to it.
- `AdmissionWitness` remains unreachable from public code; admission is still a
  reviewed decision with no decision record in this task.
- The digest encoding is canonical over `LinearEquation::canonical_monomials()`
  and uses Rust `Debug` for the monomial and coefficient components. It is a
  binding device between a witness and the object checked, not a claim of
  collision resistance against an adversary who can choose `Debug`-ambiguous
  names.
- `Derivation::Discovered` remains `CertifiedDerivation` (algebraic). It is not
  promoted to machine-semantic or admitted, and it no longer counts as an
  accepted proof.
