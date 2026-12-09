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

---

# Append 2026-12-09 — T11.62.6.1 (promotion compares the whole checked object)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, HEAD `31165bb`
- `supersedes`: [] (this is an append to the same receipt, not a replacement)
- `superseded_by`: null
- Scope: promotion now compares the relation, **context**, **certificate** and
  checker digests; the promoted label retains all four; `AdmissionWitness` is
  bound with the same identity fields and checked at promotion. No `TODO.md`
  or `research/axis-a/**` change. No commit, no push.

## 16. Resource record (`AGENTS.md` §7a)

At task start:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          58          51           0          12          66
Swap:            125          43          82
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.2T  117G  91% /mnt/1tb_kingston
```

Available memory (66 G) is above 3× the 8 G cap; 117 G disk free. Every run went
through `tools/cap.sh` at 8 G, one at a time; none fired. No HOL Light proof
build ran — these are Rust test/lint runs only.

## 17. What changed

Before this task the witness carried four fields
(`relation_digest`, `context_digest`, `certificate_digest`, `checker_identity`),
but `DiscoveryLabel` retained only `level` and `relation_digest`, and `promote`
compared only the relation and the checker. A label claiming one context could
therefore be promoted by a witness checked under another, and the promoted label
lost the assumptions. This task closes that gap.

### 17.1 `DiscoveryLabel` carries the whole checked object

```rust
pub struct DiscoveryLabel {
    level: CertificationLevel,
    relation_digest: Option<String>,
    context_digest: Option<String>,
    certificate_digest: Option<String>,
    checker_identity: Option<&'static str>,
}
```

Three candidate constructors, all still `DerivedCandidate`:

- `DiscoveryLabel::derived_candidate()` — names nothing; no witness can promote it.
- `DiscoveryLabel::for_relation(&LinearEquation)` — names only the relation (the
  construction-site label used by `fold.rs` and `montgomery.rs`). It makes no
  context or certificate claim, so promotion adopts those from the witness that
  verifies the relation.
- `check::EliminationCertificate::candidate_label()` — binds the **whole** object
  the certificate names: result relation, context, certificate digest and checker
  identity (`certification::DiscoveryLabel::for_checked_object`, `pub(crate)`).

Accessors `relation_digest`, `context_digest`, `certificate_digest`,
`checker_identity` return `Option`, and `is_fully_bound()` is true only when all
four are present. A promoted label is always fully bound.

### 17.2 Promotion compares relation, context, certificate and checker

`DiscoveryLabel::promote` now, in order:

1. refuses an unbound candidate (`CandidateIsUnbound`);
2. refuses a witness whose identity is not the transition's required checker
   (`CheckerMismatch`);
3. refuses a different relation (`RelationMismatch`);
4. refuses a different context, when the label claims one (`ContextMismatch`);
5. refuses a different certificate, when the label claims one
   (`CertificateMismatch`);
6. refuses a different checker identity, when the label claims one
   (`CheckerMismatch`).

On success the promoted label keeps `relation_digest`, `context_digest`,
`certificate_digest` and `checker_identity` **all** taken from the witness, so a
downstream reader cannot lose the assumptions the check was made under.

### 17.3 `AdmissionWitness` is bound like the other witnesses

```rust
pub struct AdmissionWitness {
    relation_digest: String,
    context_digest: String,
    certificate_digest: String,
    admission_identity: &'static str,
}
```

It is no longer `Copy`/`Clone` and no longer an identity-free `_minted: ()`
placeholder. `ADMISSION_RECORD_IDENTITY` is a reserved identity, the
`pub(crate)` constructor takes all four values, and `admitted_theorem` now
returns `Result<DiscoveryLabel, PromotionRefusal>` and runs the same promotion
check as certification (required identity `ADMISSION_RECORD_IDENTITY`). No
public path mints one; admission is still a reviewed decision.

### 17.4 `MachineSemanticWitness`

It now also carries `context_digest` and `certificate_digest`, so a future
machine-semantic checker cannot mint a token that skips the context/certificate
comparison. The path remains reserved (`pub(crate)`, `#[allow(dead_code)]`).

## 18. Regression tests

Unit (`certification.rs`):

- `a_witness_for_one_context_cannot_promote_a_label_claiming_another` — same
  relation, different claimed context → `ContextMismatch`.
- `a_witness_for_one_certificate_cannot_promote_a_label_claiming_another` — same
  relation and context, different claimed certificate → `CertificateMismatch`.
- `a_fully_matching_checked_object_is_admitted_and_retained` — relation, context,
  certificate and checker all match → promoted, and all four are retained.
- `a_relation_only_candidate_adopts_the_verified_object` — `for_relation` is
  promoted and becomes fully bound from the witness.
- `a_witness_cannot_be_reused_for_a_different_certificate` — a witness minted for
  one certificate is refused by a label claiming another.
- `an_admission_witness_is_checked_at_promotion` — unbound, relation, context,
  certificate and identity mismatches are each refused.

Integration (`tests/tools_arith_derive.rs`):

- `a_certificate_under_another_context_cannot_promote_the_genuine_label` — a
  second certificate for the *same* result relation (one redundant equation with
  a zero multiplier, which replays) has a different context and certificate
  digest; the genuine label promoted by that witness is refused with
  `ContextMismatch`, and the genuine promotion retains all four digests.
- `a_witness_cannot_be_reused_for_a_different_certificate` — both directions
  (genuine label / extended witness and extended label / genuine witness) refuse.
- `the_promoted_label_retains_the_complete_checked_object` — the promoted label's
  relation, context, certificate and checker equal the witness's.

`tests/xcii364_mont_discovery.rs`: a construction-site fold label names only the
relation — `context_digest`, `certificate_digest` and `checker_identity` are
`None`, and `is_fully_bound()` is false.

## 19. Commands and output (verbatim)

Captured complete output follows each command; nothing in the logs below is
elided.

### 19.1 `tools/cap.sh 8G -- cargo test --offline --lib arith_derive`

```
$ tools/cap.sh 8G -- cargo test --offline --lib arith_derive
    Blocking waiting for file lock on build directory
   Compiling tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `test` profile [optimized + debuginfo] target(s) in 12.82s
     Running unittests src/lib.rs (target/debug/deps/tekmerion-13d280ac31288049)

running 185 tests
test tools::arith_derive::certification::tests::a_publicly_constructed_label_is_only_a_candidate ... ok
test tools::arith_derive::certification::tests::a_machine_semantic_certificate_counts_as_an_accepted_proof ... ok
test tools::arith_derive::certification::tests::a_fully_matching_checked_object_is_admitted_and_retained ... ok
test tools::arith_derive::certification::tests::a_relation_bound_candidate_is_still_only_a_candidate ... ok
test tools::arith_derive::certification::tests::a_relation_only_candidate_adopts_the_verified_object ... ok
test tools::arith_derive::certification::tests::a_witness_for_one_certificate_cannot_promote_a_label_claiming_another ... ok
test tools::arith_derive::certification::tests::a_witness_for_one_context_cannot_promote_a_label_claiming_another ... ok
test tools::arith_derive::certification::tests::a_witness_cannot_be_reused_for_a_different_certificate ... ok
test tools::arith_derive::accumulator::tests::the_identity_has_the_constant_solver_coefficients ... ok
test tools::arith_derive::certification::tests::a_witness_from_the_wrong_checker_is_refused ... ok
test tools::arith_derive::certification::tests::a_witness_for_one_relation_cannot_promote_another ... ok
test tools::arith_derive::certification::tests::an_admission_witness_is_checked_at_promotion ... ok
test tools::arith_derive::certification::tests::an_admitted_theorem_counts_as_both ... ok
test tools::arith_derive::certification::tests::an_algebraic_certified_derivation_counts_as_a_discovery_but_not_a_proof ... ok
test tools::arith_derive::certification::tests::an_unbound_candidate_cannot_be_promoted ... ok
test tools::arith_derive::certification::tests::candidate_is_below_certified_is_below_machine_semantic_is_below_admitted ... ok
test tools::arith_derive::certification::tests::relation_digests_are_canonical_and_distinguishing ... ok
test tools::arith_derive::certification::tests::the_metrics_are_distinct_dimensions ... ok
test tools::arith_derive::certification::tests::tokens_round_trip ... ok
test tools::arith_derive::coarsen::tests::the_lattice_prefixes_are_ordered ... ok
test tools::arith_derive::destination::tests::the_coarse_signature_ignores_register_names ... ok
test tools::arith_derive::eliminate::tests::a_cmp_operand_swap_with_the_inverted_branch_is_refused ... ok
test tools::arith_derive::eliminate::tests::a_flat_copy_body_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::a_clobbered_pointer_base_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_missing_loop_back_branch_refuses_the_muladd_const_plan ... ok
test tools::arith_derive::eliminate::tests::a_bound_clobbered_inside_the_outer_loop_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::a_missing_pointer_induction_refuses_the_x86_rmw_role ... ok
test tools::arith_derive::eliminate::tests::a_bound_clobbered_inside_the_loop_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_counter_stepped_outside_the_tail_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_malformed_unrolled_copy_is_refused ... ok
test tools::arith_derive::eliminate::tests::a_mov_only_body_refuses_the_muladd_const_plan ... ok
test tools::arith_derive::eliminate::tests::a_mov_to_the_base_only_operand_is_not_an_rmw_add ... ok
test tools::arith_derive::eliminate::tests::a_modulus_aliasing_the_destination_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::a_non_below_loop_branch_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_partial_width_limb_load_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_non_rdx_rax_low_half_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_partial_width_limb_store_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_second_destination_store_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_second_memory_write_refuses_the_x86_rmw_role ... ok
test tools::arith_derive::eliminate::tests::a_separate_add_is_recognised_as_the_x86_pointer_post_increment ... ok
test tools::arith_derive::eliminate::tests::a_stream_without_the_shifted_store_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::a_stream_without_the_outer_loop_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::a_w_width_limb_access_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::a_register_permutation_of_the_montredc_stream_is_accepted ... ok
test tools::arith_derive::eliminate::tests::a_wrong_adc_consumer_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_wrong_carry_source_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_wrong_shift_amount_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::a_register_permutation_of_the_muladd_stream_is_accepted ... ok
test tools::arith_derive::eliminate::tests::a_wrong_stride_limb_load_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_wrong_stride_limb_access_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::an_indexed_arm_store_is_not_the_x86_rmw_role ... ok
test tools::arith_derive::eliminate::tests::a_wrong_outer_branch_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::an_arm_stream_with_a_base_only_store_still_refuses_the_indexed_store ... ok
test tools::arith_derive::eliminate::tests::an_inverted_inner_branch_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::an_off_by_one_loop_bound_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::an_x86_pure_write_does_not_read_its_destination ... ok
test tools::arith_derive::eliminate::tests::an_intervening_write_to_the_montgomery_inverse_refuses_the_plan ... ok
test tools::arith_derive::eliminate::tests::an_inner_index_sum_that_misses_the_destination_is_refused ... ok
test tools::arith_derive::eliminate::tests::an_x86_two_operand_alu_form_reads_its_destination ... ok
test tools::arith_derive::eliminate::tests::an_intervening_write_to_the_multiplier_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_partially_unrolled_muladd_body_is_accepted ... ok
test tools::arith_derive::eliminate::tests::consuming_rax_as_the_high_word_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::an_independent_mov_rescheduled_across_the_counter_clear_is_accepted ... ok
test tools::arith_derive::eliminate::tests::the_arm_repeated_source_still_marks_the_destination_read ... ok
test tools::arith_derive::eliminate::tests::the_arm_indexed_store_derives_a_zero_positional_offset ... ok
test tools::arith_derive::eliminate::tests::the_arm_inner_loads_are_not_parsed_as_x86_memory ... ok
test tools::arith_derive::eliminate::tests::the_muladd_answer_gate_refuses_a_second_destination_store ... ok
test tools::arith_derive::eliminate::tests::the_montredc_plan_is_decoded_from_the_step_stream ... ok
test tools::arith_derive::eliminate::tests::the_muladd_decoder_refuses_a_stride_mismatch ... ok
test tools::arith_derive::eliminate::tests::the_muladd_answer_gate_accepts_the_single_store_footprint ... ok
test tools::arith_derive::eliminate::tests::the_jb_alias_jc_is_accepted_by_the_muladd_decoder ... ok
test tools::arith_derive::eliminate::tests::the_montredc_equivalent_carry_clear_branch_form_is_accepted ... ok
test tools::arith_derive::eliminate::tests::the_muladd_const_plan_is_decoded_from_the_step_stream ... ok
test tools::arith_derive::eliminate::tests::the_x86_base_only_inner_load_has_no_index ... ok
test tools::arith_derive::eliminate::tests::the_muladd_answer_gate_refuses_an_unexpected_memory_write ... ok
test tools::arith_derive::eliminate::tests::the_x86_memory_parser_ignores_displacement_and_rejects_other_forms ... ok
test tools::arith_derive::eliminate::tests::the_x86_indexed_inner_load_exposes_its_base_index_and_scale ... ok
test tools::arith_derive::eliminate::tests::the_multiplier_is_read_from_the_seeding_mov ... ok
test tools::arith_derive::eliminate::tests::the_x86_pointer_stride_rmw_footprint_is_decoded ... ok
test tools::arith_derive::eliminate::tests::the_x86_zeroing_idiom_is_a_pure_write_for_the_carried_scan ... ok
test tools::arith_derive::fold::tests::a_cofactor_without_a_preservation_certificate_is_refused ... ok
test tools::arith_derive::fold::tests::a_clobber_on_an_arm_that_cannot_reach_the_use_is_not_a_clobber ... ok
test tools::arith_derive::fold::tests::a_destination_array_mismatch_is_refused ... ok
test tools::arith_derive::fold::tests::a_clobbered_exponent_is_refused ... ok
test tools::arith_derive::fold::tests::a_conditional_clobber_reachable_from_the_use_is_refused ... ok
test tools::arith_derive::fold::tests::a_forward_shifted_store_is_refused ... ok
test tools::arith_derive::fold::tests::a_general_ratio_carried_pair_uses_the_weighted_correction ... ok
test tools::arith_derive::fold::tests::a_common_positional_factor_is_normalised ... ok
test tools::arith_derive::fold::tests::a_loop_variant_value_is_refused_as_a_coefficient ... ok
test tools::arith_derive::fold::tests::a_misroled_store_pair_is_refused ... ok
test tools::arith_derive::fold::tests::a_non_constant_cofactor_is_refused ... ok
test tools::arith_derive::fold::tests::a_product_without_a_variant_factor_is_refused ... ok
test tools::arith_derive::fold::tests::a_positional_product_factors_out_its_invariant_cofactor ... ok
test tools::arith_derive::fold::tests::a_shift_that_does_not_carry_is_refused ... ok
test tools::arith_derive::fold::tests::a_fold_substitutes_into_a_composed_outer_body ... ok
test tools::arith_derive::fold::tests::a_second_shared_boundary_from_one_equation_is_not_eliminated ... ok
test tools::arith_derive::fold::tests::a_ratio_b_carry_pair_telescopes_geometrically ... ok
test tools::arith_derive::fold::tests::a_top_word_store_on_another_array_is_refused ... ok
test tools::arith_derive::fold::tests::a_variant_cofactor_is_refused ... ok
test tools::arith_derive::fold::tests::a_store_reload_pair_is_summed_positionally ... ok
test tools::arith_derive::fold::tests::an_outer_sum_without_a_contribution_is_refused ... ok
test tools::arith_derive::fold::tests::a_true_carried_value_still_telescopes ... ok
test tools::arith_derive::fold::tests::an_undecoded_factor_is_refused ... ok
test tools::arith_derive::fold::tests::a_unit_carried_pair_with_unit_radix_is_the_plain_difference ... ok
test tools::arith_derive::fold::tests::a_unit_carried_pair_is_not_the_plain_difference ... ok
test tools::arith_derive::fold::tests::the_conditional_source_block_is_encoded ... ok
test tools::arith_derive::fold::tests::the_conditional_source_block_composes_both_paths ... ok
test tools::arith_derive::fold::tests::an_index_clobbered_before_the_access_is_refused ... ok
test tools::arith_derive::fold::tests::the_guarded_source_prefix_is_a_positional_sum ... ok
test tools::arith_derive::fold::tests::the_discovered_fold_is_labelled_at_its_construction_site ... ok
test tools::arith_derive::fold::tests::the_loop_carried_frame_identifies_the_next_pass_reload ... ok
test tools::arith_derive::fold::tests::an_unclosable_top_carry_is_named ... ok
test tools::arith_derive::fold::tests::the_inner_exit_elimination_names_the_cross_weighting_block ... ok
test tools::arith_derive::fold::tests::an_outer_body_that_does_not_read_the_fold_exit_is_refused ... ok
test tools::arith_derive::fold::tests::the_modulus_is_a_coefficient_indeterminate ... ok
test tools::arith_derive::fold::tests::the_multiplier_is_invariant_across_the_inner_loop ... ok
test tools::arith_derive::fold::tests::the_positional_correspondence_is_decoded ... ok
test tools::arith_derive::fold::tests::the_outer_ratio_b_sum_forms_n_times_q ... ok
test tools::arith_derive::fold::tests::the_top_carry_is_closed_where_a_relation_licenses_it ... ok
test tools::arith_derive::fold::tests::the_top_word_store_cancels_the_outer_exit_term ... ok
test tools::arith_derive::fold::tests::the_shift_frame_derives_the_ratio_b_store_equation ... ok
test tools::arith_derive::fold::tests::the_scoped_power_aligns_the_weighted_exit_for_exact_elimination ... ok
test tools::arith_derive::fold::tests::the_top_word_store_completes_the_successor ... ok
test tools::arith_derive::fold::tests::two_named_parameters_do_not_collapse ... ok
test tools::arith_derive::fold::tests::two_independent_moduli_do_not_collapse ... ok
test tools::arith_derive::fold::tests::univariate_projections_refuse_a_multivariate_coefficient ... ok
test tools::arith_derive::montgomery::tests::the_combined_accumulator_defines_the_destination_plus_high_carry ... ok
test tools::arith_derive::montgomery::tests::a_wrong_entry_cancellation_is_refused ... ok
test tools::arith_derive::montgomery::tests::the_guarded_source_is_zero_on_the_taken_path ... ok
test tools::arith_derive::montgomery::tests::the_combined_pass_is_a_ratio_b_front ... ok
test tools::arith_derive::multiflag::tests::a_clobbered_live_chain_is_refused ... ok
test tools::arith_derive::montgomery::tests::the_inverse_precondition_gives_the_entry_cancellation ... ok
test tools::arith_derive::multiflag::tests::one_flag_chain_has_no_of_term ... ok
test tools::arith_derive::positional::reindex_tests::an_unsupported_offset_is_refused ... ok
test tools::arith_derive::positional::reindex_tests::the_minus_one_offset_reindexes_the_positional_sum ... ok
test tools::arith_derive::multiflag::tests::two_flag_chains_compose_into_one_carry ... ok
test tools::arith_derive::positional::reindex_tests::the_minus_one_offset_shifts_a_bare_counter_index ... ok
test tools::arith_derive::positional::xcii340_tests::the_x86_diagonal_uses_the_decoded_offset_and_not_matching_indices ... ok
test tools::arith_derive::positional::xcii340_tests::the_x86_product_operands_map_to_their_arrays ... ok
test tools::arith_derive::solve::tests::a_missing_monomial_is_a_certificate ... ok
test tools::arith_derive::solve::tests::an_inexact_division_is_unsupported_not_inconsistent ... ok
test tools::arith_derive::montgomery::tests::the_transport_telescopes_with_the_general_weighted_recurrence ... ok
test tools::arith_derive::positional::reindex_tests::the_zero_offset_renders_the_bare_counter ... ok
test tools::arith_derive::positional::xcii340_tests::an_x86_self_xor_zeroes_the_entry_words ... ok
test tools::arith_derive::solve::tests::zero_budget_is_budget_exhausted ... ok
test tools::arith_derive::solve::tests::the_complete_solver_recovers_the_integer_counterexample ... ok
test tools::arith_derive::positional::xcii340_tests::reserved_binders_are_not_shadowed ... ok
test tools::arith_derive::tests::a_chain_without_a_carry_is_refused ... ok
test tools::arith_derive::tests::a_polynomial_larger_than_i64_round_trips_through_the_certificate ... ok
test tools::arith_derive::tests::an_adcs_lifts_to_the_add_recurrence ... ok
test tools::arith_derive::positional::xcii340_tests::the_inner_index_relation_accepts_both_orientations ... ok
test tools::arith_derive::tests::a_pending_in_proof_witness_is_distinguishable_from_a_checked_by_kernel_witness ... ok
test tools::arith_derive::tests::b_squared_is_two_to_the_128 ... ok
test tools::arith_derive::tests::an_established_carry_names_its_discharge_and_omits_c_0 ... ok
test tools::arith_derive::tests::conflicting_forms_are_refused ... ok
test tools::arith_derive::tests::the_square_of_two_to_the_thirty_two_is_exact ... ok
test tools::arith_derive::tests::unestablished_retains_c_0 ... ok
test tools::arith_derive::weighted_sum::tests::a_non_unit_index_step_is_refused ... ok
test tools::arith_derive::weighted_sum::tests::a_nonzero_initial_index_and_a_non_unit_step_are_kept_apart ... ok
test tools::arith_derive::tests::the_composed_coefficient_b_minus_one_is_exact ... ok
test tools::arith_derive::weighted_sum::tests::a_residual_without_the_weighted_shape_refuses ... ok
test tools::arith_derive::weighted_sum::tests::a_weighted_sum_separates_prefix_length_from_terminal_extent ... ok
test tools::arith_derive::weighted_sum::tests::a_varying_coefficient_is_refused_until_discharged ... ok
test tools::arith_derive::weighted_sum::tests::competing_weighted_monomials_are_refused ... ok
test tools::arith_derive::weighted_sum::tests::the_accumulator_invariant_has_the_proposed_shape ... ok
test tools::arith_derive::weighted_sum::tests::the_boundary_shape_is_read_from_the_residual ... ok
test tools::arith_derive::weighted_sum::tests::a_wrongly_claimed_sign_is_refused ... ok
test tools::arith_derive::weighted_sum::tests::the_ghost_telescopes_to_the_weighted_partial_sum ... ok
test tools::arith_derive::weighted_sum::tests::the_cancellation_certificate_rejects_a_changed_scalar ... ok
test tools::arith_derive::weighted_sum::tests::the_factor_tri_state_gates_certified_extraction ... ok
test tools::arith_derive::weighted_sum::tests::the_introduction_reads_the_coefficient_from_the_residual ... ok
test tools::arith_derive::weighted_sum::tests::the_shift_invariant_is_weighted_value_minus_n_q ... ok
test tools::arith_derive::weighted_sum::tests::the_potential_sign_is_pinned_by_the_certificate ... ok
test tools::arith_derive::weighted_sum::tests::the_introduction_preserves_the_residual_scalar ... ok
test tools::arith_derive::weighted_sum::tests::the_weighted_sum_ghost_steps_by_the_weighted_contribution ... ok
test tools::arith_derive::weighted_sum::tests::the_weighted_sum_coarsening_replays_exactly ... ok
test tools::arith_derive::weighted_sum::tests::the_weighted_sum_ghost_unfolds_to_the_positional_sum ... ok
test tools::arith_derive::weighted_sum::tests::the_refinement_exposes_the_remaining_residual ... ok
test tools::arith_derive::eliminate::tests::the_x86_madd_decodes_the_three_word_accumulator_and_its_carried_pair_if_the_bench_is_present ... ok
test tools::arith_derive::eliminate::tests::the_x86_madd_object_recognises_the_two_inner_loads_if_the_bench_is_present ... ok
test tools::arith_derive::eliminate::tests::the_x86_madd_object_decodes_if_the_bench_is_present ... ok
test tools::arith_derive::eliminate::tests::the_x86_madd_object_reaches_past_the_store_stage_if_the_bench_is_present ... ok
test tools::arith_derive::eliminate::tests::the_x86_muladd10_object_decodes_if_the_bench_is_present ... ok
test tools::arith_derive::eliminate::tests::the_x86_madd_object_derives_the_offset_diagonal_if_the_bench_is_present ... ok
test tools::arith_derive::eliminate::tests::the_arm_montredc_object_decodes_if_the_bench_is_present ... ok

test result: ok. 185 passed; 0 failed; 0 ignored; 0 measured; 550 filtered out; finished in 0.02s

cap.sh: group=1396776 rc=0 sampled_group_peak_rss_kb=1547520 max_process_vmhwm_kb=1651880
```

### 19.2 `tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive`

```
$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
   Compiling tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `test` profile [optimized + debuginfo] target(s) in 7.08s
     Running tests/tools_arith_derive.rs (target/debug/deps/tools_arith_derive-45c3689ea8d23f07)

running 152 tests
test a_carried_value_is_bounded_by_its_word_count ... ok
test a_carry_clobbered_while_live_still_invalidates ... ok
test a_derived_candidate_is_not_a_certified_discovery ... ok
test a_difference_exit_test_certifies_a_counted_loop ... ok
test a_different_abi_register_is_supported_without_a_new_architecture ... ok
test a_certificate_replays_to_the_same_identity ... ok
test a_generated_misaligned_unrolled_copy_is_refused ... ok
test a_generated_unrolled_copy_with_a_wrong_register_is_refused ... ok
test a_generated_unrolled_copy_with_a_wrong_stride_is_refused ... ok
test a_hand_constructed_zero_carry_witness_is_rejected ... ok
test a_kernel_checked_witness_binds_the_verdict ... ok
test a_load_between_a_pair_invalidates_the_pairing ... ok
test a_flag_only_compare_lifts_and_the_outer_carry_chain_composes ... ok
test a_context_mismatch_is_refused ... ok
test a_limb_is_bounded_by_the_base ... ok
test a_checked_verdict_discharges_the_matching_obligation ... ok
test a_loop_invariant_operand_may_stay_unindexed_and_records_why ... ok
test a_certificate_under_another_context_cannot_promote_the_genuine_label ... ok
test a_certificate_with_a_wrong_lemma_id_is_refused ... ok
test a_generated_single_copy_muladd_stream_still_decodes_as_k_one ... ok
test a_loop_test_does_not_become_a_digit_add ... ok
test a_loop_with_no_conditional_exit_is_refused ... ok
test a_hand_constructed_candidate_cannot_masquerade_as_certified ... ok
test a_move_between_a_mul_and_an_umulh_invalidates_the_pairing ... ok
test a_move_that_does_not_touch_the_operands_does_not_invalidate ... ok
test a_discharged_bound_condition_clears_the_obligation ... ok
test a_matching_verdict_discharges_the_range_condition ... ok
test a_hand_constructed_obligation_witness_is_rejected ... ok
test a_mul_umulh_pair_yields_low_and_high_channels ... ok
test a_non_unique_correction_reports_its_free_directions ... ok
test a_persistent_contribution_accumulates_instead_of_refusing ... ok
test a_literal_zero_source_is_dropped_from_the_x86_accumulator_relation ... ok
test a_region_scoped_bound_disambiguates_a_reused_counter ... ok
test a_statement_digest_changes_when_the_formal_statement_changes_not_when_prose_changes ... ok
test a_proved_range_condition_eliminates_the_overflow_channel ... ok
test a_pre_built_corrected_relation_is_not_required ... ok
test a_subtraction_chain_lifts_to_the_borrow_form ... ok
test a_repeated_destination_composes_or_refuses ... ok
test a_terminating_countdown_loop_yields_a_certificate ... ok
test a_signed_sum_cannot_use_the_natural_number_lemma ... ok
test a_validated_witness_omits_the_initial_boundary ... ok
test a_replayed_certificate_yields_a_counted_certification ... ok
test a_signed_sum_uses_the_integer_telescope ... ok
test a_wraparound_risk_is_refused ... ok
test a_verdict_for_a_different_proposition_cannot_discharge_a_range_condition ... ok
test an_empty_classification_is_a_typed_refusal_not_a_guess ... ok
test an_extent_wider_than_the_result_is_refused ... ok
test an_exit_predicate_on_an_unrelated_register_is_refused ... ok
test a_tampered_certificate_is_refused ... ok
test an_insufficient_bound_is_not_reported_as_proved ... ok
test a_verdict_for_a_different_proposition_does_not_discharge_it ... ok
test a_generated_two_and_four_copy_muladd_stream_decodes_with_the_right_weight ... ok
test an_unbounded_or_non_monotone_counter_is_refused ... ok
test an_uncorrectable_defect_reports_no_correction ... ok
test an_interior_accumulator_state_still_telescopes ... ok
test a_witness_for_one_relation_cannot_promote_another ... ok
test an_unpaired_widening_multiply_is_refused ... ok
test an_outer_counter_without_a_certified_bound_is_refused ... ok
test an_unvalidated_obligation_retains_the_initial_boundary ... ok
test a_tampered_intermediate_premise_is_refused ... ok
test every_instruction_contributes_a_typed_state_effect ... ok
test compose_body_returns_composed_for_two_consecutive_adcs ... ok
test a_three_equation_chain_checks_against_the_original_equations ... ok
test composing_two_writes_eliminates_the_intermediate_and_keeps_the_weighted_carry ... ok
test a_witness_cannot_be_reused_for_a_different_certificate ... ok
test sbb_r_other_is_a_subtraction_not_a_mask ... ok
test sbb_r_r_materialises_a_mask ... ok
test multi_channel_reads_the_weights_from_the_composed_system ... ok
test one_evidence_model_is_used_for_range_and_initialisation ... ok
test substitution_avoids_capture ... ok
test reduction_eliminates_both_state_versions ... ok
test bound_conditions_are_pending_not_discharged ... ok
test summation_yields_the_weighted_invariant ... ok
test the_accumulator_bound_is_initial_plus_n_times_the_product_bound ... ok
test summation_telescopes_the_intermediate_accumulator ... ok
test is_fully_checked_is_false_without_evidence ... ok
test the_carried_madd_window_is_proved_from_the_real_premises ... ok
test a_summation_certificate_names_the_kernel_telescoping_lemma ... ok
test the_body_certificate_replays ... ok
test removing_a_required_bound_condition_from_both_lists_is_still_refused ... ok
test the_bound_certificate_records_initial_exit_and_direction ... ok
test the_composed_body_relation_eliminates_the_intermediate_register ... ok
test the_construction_record_records_its_certification_level ... ok
test a_minus_one_positional_offset_no_longer_refuses_at_the_renderer ... ok
test the_decoded_diagonal_extent_is_bounded_by_min_m_n ... ok
test the_certificate_checks_its_side_conditions ... ok
test the_consolidated_lifter_still_composes_the_two_adcs_body ... ok
test the_declared_x86_overflow_carry_is_absorbed_by_the_window ... ok
test the_certificate_records_the_index_and_the_invariance_fact ... ok
test the_defect_of_a_conserved_expression_is_zero ... ok
test the_general_shape_rejects_a_non_positional_weight ... ok
test the_defect_of_the_accumulator_without_overflow_is_minus_b_cubed_q ... ok
test the_inner_loop_bound_is_the_decoded_counter ... ok
test the_inner_operand_indices_are_derived_from_the_decoded_addresses ... ok
test the_lift_of_an_adcs_step_is_the_carry_recurrence ... ok
test the_indexed_sum_renders_to_the_kernel_form ... ok
test the_lowering_is_general_over_a_single_loop_product ... ok
test the_lowering_refuses_an_unbound_array ... ok
test the_body_split_has_both_branches_and_the_empty_sum ... ok
test the_defect_operator_recovers_the_overflow_correction ... ok
test the_composed_relation_carries_the_propagated_top_word ... ok
test the_madd_decoded_window_threads_the_real_extent ... ok
test the_madd_returned_carry_propagates_the_exact_result ... ok
test the_kernel_steps_are_both_emitted ... ok
test the_madd_top_word_can_be_nonzero_and_is_propagated ... ok
test the_inner_recursion_uses_the_decoded_diagonal ... ok
test the_invariant_carries_the_addend_bound_from_the_limb_structure ... ok
test the_emit_path_uses_the_shared_close ... ok
test the_madd_window_is_not_provable_from_the_stated_widths ... ok
test the_inner_summary_is_a_premise_of_the_outer_certificate ... ok
test the_outer_index_relationship_is_derived_from_the_decoded_addresses ... ok
test the_product_certificate_records_its_semantics ... ok
test the_overflow_channel_is_not_dropped_without_a_range_proof ... ok
test the_inner_summary_lowers_the_operands_at_their_derived_indices ... ok
test the_lowering_maps_registers_and_memory_to_state ... ok
test the_outer_certificate_records_the_positional_weight ... ok
test the_inner_recursion_emits_the_paired_invariant_the_p_rule_requires ... ok
test the_product_is_linear_in_its_decomposition ... ok
test the_product_certificate_replays ... ok
test the_overflow_correction_is_discovered_from_primitive_facts ... ok
test the_promoted_label_retains_the_complete_checked_object ... ok
test the_five_madd_obligations_are_emitted_from_the_decoded_plan ... ok
test the_range_certificate_replays_exactly ... ok
test the_range_engine_adopts_the_existing_range_fact_layer ... ok
test the_remainder_complement_is_state_parametric ... ok
test the_range_replay_is_not_a_witness_but_a_checked_verdict_is ... ok
test the_rendered_invariant_is_byte_identical_to_the_previous_text ... ok
test the_summand_of_a_varying_operand_depends_on_the_index ... ok
test the_signed_high_word_of_minus_one_times_one_differs_from_unsigned ... ok
test the_outer_initial_obligation_selects_the_x86_simulation_vocabulary ... ok
test the_madd_close_cites_the_library_lemmas_at_their_goals ... ok
test the_returned_register_is_derived_from_the_endpoint ... ok
test the_required_set_is_computed_from_the_rule_and_inputs ... ok
test the_terminal_carry_is_binary_under_the_width_guard ... ok
test the_three_word_accumulator_carries_an_overflow_channel ... ok
test the_outer_invariant_carries_the_register_frame ... ok
test the_window_overflow_condition_is_derived_from_the_bound ... ok
test the_unreduced_difference_retains_both_state_versions ... ok
test two_different_binaries_with_the_same_bound_shape_have_different_contexts ... ok
test the_positional_relation_renders_from_typed_terms ... ok
test the_summed_certificate_replays ... ok
test two_opposing_updates_are_refused ... ok
test two_independent_carry_writers_are_not_reduced_to_one ... ok
test the_signed_decomposition_reproduces_minus_one ... ok
test umulh_and_smulh_are_not_the_same_semantics ... ok
test two_writes_to_one_register_get_distinct_versions ... ok
test the_outer_body_uses_the_lowered_invariant_and_the_inner_summary ... ok
test the_outer_exit_names_the_operand_reads_for_bridge_pos ... ok
test the_relation_covers_the_carried_top_word ... ok
test the_terminal_bridge_names_the_genuine_lemmas_and_goal ... ok
test the_committed_lemma_digest_matches_the_script ... ok
test the_live_x86_madd_route_moves_past_the_positional_offset_refusal ... ok

test result: ok. 152 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.25s

cap.sh: group=1400650 rc=0 sampled_group_peak_rss_kb=4716236 max_process_vmhwm_kb=1373528
```

### 19.3 `tools/cap.sh 8G -- cargo test --offline --test xcii364_mont_discovery`

```
$ tools/cap.sh 8G -- cargo test --offline --test xcii364_mont_discovery
   Compiling tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `test` profile [optimized + debuginfo] target(s) in 0.61s
     Running tests/xcii364_mont_discovery.rs (target/debug/deps/xcii364_mont_discovery-8e11e5d557e522a4)

running 14 tests
test a_symbolic_weighted_atom_is_not_a_ghost_product ... ok
test a_misaligned_unrolled_montredc_window_is_refused ... ok
test a_disagreeing_unrolled_montredc_window_is_refused ... ok
test the_range_engine_refuses_the_montgomery_top_carry_with_its_exact_goal ... ok
test the_outer_pass_is_not_part_of_the_inner_fold ... ok
test the_weighted_sum_introduction_would_close_the_constructed_residual ... ok
test the_unrolled_inner_montredc_window_decodes_with_k_two ... ok
test the_composed_inner_relation_is_not_a_unit_ratio_front ... ok
test the_decoded_montredc_fold_uses_only_the_ratio_b_carry_rule ... ok
test the_decoded_montredc_inner_recurrence_folds_positionally ... ok
test the_fold_consuming_outer_composition_forms_and_a_candidate_is_sought ... ok
test the_weighted_sum_ghost_applies_to_the_real_decoded_madd_chain ... ok
test the_factoring_and_ratio_b_outer_sum_yield_the_candidate ... ok
test the_montredc_plan_decodes_and_names_the_weighted_structure ... ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

cap.sh: group=1403196 rc=0 sampled_group_peak_rss_kb=493900 max_process_vmhwm_kb=525380
```

### 19.4 `tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings`

```
$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 7.22s
cap.sh: group=1403350 rc=0 sampled_group_peak_rss_kb=2926456 max_process_vmhwm_kb=859664
```

## 20. `git --no-pager diff --stat`

Taken before this receipt append was written to the tree:

```
$ git --no-pager diff --stat
 src/tools/arith_derive/certification.rs | 496 ++++++++++++++++++++++++++++++++++++++++++++++++----
 src/tools/arith_derive/check.rs         |  25 ++-
 tests/tools_arith_derive.rs             | 172 ++++++++++++++++--
 tests/xcii364_mont_discovery.rs         |   7 +
 4 files changed, 651 insertions(+), 49 deletions(-)
```

This receipt file is appended after that stat was taken, so its own change does
not appear in the block above. No commit, no push.

## 21. Honest scope

- **A relation-only label does not claim a context.** `for_relation` (the
  construction-site binder in `fold.rs` and `montgomery.rs`) names the relation
  and nothing else, so promotion adopts the witness's context, certificate and
  checker. That is sound — the promoted label then states exactly the object
  that was checked — but the context/certificate comparison only refuses a
  mismatch when the label made the claim, i.e. when it was built by
  `EliminationCertificate::candidate_label()`.
- **The certificate digest is a function of the checker, context and result**
  (`check::EliminationCertificate::certificate_digest`). Two certificates that
  name the same result relation and the same context therefore cannot have
  different certificate digests under the current encoding; an integration test
  for "different certificate" necessarily differs in the context first. The
  certificate comparison is still enforced and is exercised at unit level with
  witnesses minted from explicit digests; it keeps force if the digest definition
  later covers more of the object.
- `DiscoveryLabel::for_checked_object` is `pub(crate)`; the public ways to bind a
  candidate are `for_relation` and `EliminationCertificate::candidate_label()`.
- `admitted_theorem` changed from `fn(...) -> DiscoveryLabel` to
  `fn(...) -> Result<DiscoveryLabel, PromotionRefusal>`. Its only callers were
  in-crate tests; an outside caller must now handle the refusal.
- `AdmissionWitness::mint` is still `pub(crate)` and unused outside tests: no
  admission decision record exists in this task, so no live record is promoted
  to `AdmittedTheorem`.
- The digest encoding is unchanged (SHA-256 over canonical, length-prefixed
  parts), with the same `Debug`-based caveat recorded in §15.
## 22. T11.63.2 — accumulated certification evidence

The single mutable `level` on `DiscoveryLabel` has been replaced by an
accumulated `VerificationEvidence` record:

```text
VerificationEvidence {
    subject,                      // relation digest this evidence is about
    construction,                 // construction provenance
    algebraic: Option<CheckedDerivation>,
    machine: Option<CheckedMachineTheorem>,
    admission: Option<AdmissionRecord>,
}
```

Each stage owns the certificate/checker identity that authenticated it and
references the same subject; promotion *adds* a stage instead of replacing the
previous one.  A `DiscoveryLabel` is now a view over this record: `level()` is
derived from the highest stage present, while the public constructors still
record only construction provenance, so existing records are not reclassified.

`prepare_promotion` compares a witness against (a) the same-stage evidence if it
already exists, or (b) the candidate claim, but never against a preceding stage
of a different kind.  This is what lets a genuine
`CertifiedDerivation → MachineSemanticCertified → AdmittedTheorem` progression
succeed even though the checker identity changes at every step.

### 22.1 Canonical digest encoding (T11.63.2.4)

All `Debug`-based digest material has been replaced by explicit, fixed-order,
length-prefixed encoders: `push_field` (shared), `encode_quantity`,
`encode_monomial`, `encode_base_poly` (in `certification.rs`), and
`encode_side_condition` (in `check.rs`).  The relation domain moved to
`tekmerion.relation.v2`; the elimination context and certificate domains moved
to `v2`.  A regression pins
`relation_digest({a: 2, b: B}) = f0fb9f47d55677ef2f2691e03a80063bdd69dbde6a661e9830c3e3ac08ff0ff0`,
and a second regression constructs the same relation in the opposite term order,
shows the `Debug` rendering differs, and asserts the canonical digest does not
move.

### 22.2 Regression tests (T11.63.2.3)

- `the_certification_ladder_accumulates_evidence_without_a_checker_mismatch`
  builds a genuine one-equation elimination certificate, certifies it, then adds
  the machine-semantic stage (reserved checker) and the admission stage.  It
  asserts the algebraic stage is byte-for-byte preserved, each later stage is
  authenticated by its own checker identity, and no `CheckerMismatch` occurs.
- `relation_digest_is_pinned_to_the_canonical_encoding` pins the known digest.
- `relation_digest_does_not_move_with_term_order_or_debug` pins the
  derive/field-order invariance.

## 22.3 Commands and output (verbatim)

### 22.3.1 `tools/cap.sh 8G -- cargo test --offline --lib arith_derive`

```
$ tools/cap.sh 8G -- cargo test --offline --lib arith_derive
    Finished `test` profile [optimized + debuginfo] target(s) in 0.08s
     Running unittests src/lib.rs (target/debug/deps/tekmerion-13d280ac31288049)

running 211 tests
test tools::arith_derive::certification::tests::a_publicly_constructed_label_is_only_a_candidate ... ok
test tools::arith_derive::certification::tests::a_fully_matching_checked_object_is_admitted_and_retained ... ok
test tools::arith_derive::certification::tests::a_machine_semantic_certificate_counts_as_an_accepted_proof ... ok
test tools::arith_derive::certification::tests::a_relation_bound_candidate_is_still_only_a_candidate ... ok
test tools::arith_derive::certification::tests::a_relation_only_candidate_adopts_the_verified_object ... ok
test tools::arith_derive::accumulator::tests::the_identity_has_the_constant_solver_coefficients ... ok
test tools::arith_derive::certification::tests::a_witness_cannot_be_reused_for_a_different_certificate ... ok
test tools::arith_derive::certification::tests::a_witness_for_one_certificate_cannot_promote_a_label_claiming_another ... ok
test tools::arith_derive::certification::tests::a_witness_for_one_context_cannot_promote_a_label_claiming_another ... ok
test tools::arith_derive::certification::tests::a_witness_for_one_relation_cannot_promote_another ... ok
test tools::arith_derive::certification::tests::a_witness_from_the_wrong_checker_is_refused ... ok
test tools::arith_derive::certification::tests::an_admission_witness_is_checked_at_promotion ... ok
test tools::arith_derive::certification::tests::an_admitted_theorem_counts_as_both ... ok
test tools::arith_derive::certification::tests::an_algebraic_certified_derivation_counts_as_a_discovery_but_not_a_proof ... ok
test tools::arith_derive::certification::tests::an_unbound_candidate_cannot_be_promoted ... ok
test tools::arith_derive::certification::tests::candidate_is_below_certified_is_below_machine_semantic_is_below_admitted ... ok
test tools::arith_derive::certification::tests::relation_digest_is_pinned_to_the_canonical_encoding ... ok
test tools::arith_derive::certification::tests::relation_digest_does_not_move_with_term_order_or_debug ... ok
test tools::arith_derive::certification::tests::relation_digests_are_canonical_and_distinguishing ... ok
test tools::arith_derive::certification::tests::the_metrics_are_distinct_dimensions ... ok
test tools::arith_derive::certification::tests::tokens_round_trip ... ok
test tools::arith_derive::certification::tests::the_certification_ladder_accumulates_evidence_without_a_checker_mismatch ... ok
test tools::arith_derive::coarsen::tests::the_lattice_prefixes_are_ordered ... ok
test tools::arith_derive::destination::tests::the_coarse_signature_ignores_register_names ... ok
test tools::arith_derive::eliminate::tests::a_cmp_operand_swap_with_the_inverted_branch_is_refused ... ok
test tools::arith_derive::eliminate::tests::a_flat_copy_body_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::a_clobbered_pointer_base_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_bound_clobbered_inside_the_outer_loop_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::a_missing_loop_back_branch_refuses_the_muladd_const_plan ... ok
test tools::arith_derive::eliminate::tests::a_bound_clobbered_inside_the_loop_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_missing_pointer_induction_refuses_the_x86_rmw_role ... ok
test tools::arith_derive::eliminate::tests::a_malformed_unrolled_copy_is_refused ... ok
test tools::arith_derive::eliminate::tests::a_mov_only_body_refuses_the_muladd_const_plan ... ok
test tools::arith_derive::eliminate::tests::a_counter_stepped_outside_the_tail_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_mov_to_the_base_only_operand_is_not_an_rmw_add ... ok
test tools::arith_derive::eliminate::tests::a_modulus_aliasing_the_destination_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::a_non_below_loop_branch_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_partial_width_limb_load_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_non_rdx_rax_low_half_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_partial_width_limb_store_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_second_destination_store_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_second_memory_write_refuses_the_x86_rmw_role ... ok
test tools::arith_derive::eliminate::tests::a_separate_add_is_recognised_as_the_x86_pointer_post_increment ... ok
test tools::arith_derive::eliminate::tests::a_register_permutation_of_the_montredc_stream_is_accepted ... ok
test tools::arith_derive::eliminate::tests::a_stream_without_the_outer_loop_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::a_stream_without_the_shifted_store_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::a_w_width_limb_access_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::a_wrong_carry_source_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_wrong_adc_consumer_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::a_register_permutation_of_the_muladd_stream_is_accepted ... ok
test tools::arith_derive::eliminate::tests::a_wrong_shift_amount_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::a_wrong_outer_branch_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::a_wrong_stride_limb_access_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::a_wrong_stride_limb_load_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::an_indexed_arm_store_is_not_the_x86_rmw_role ... ok
test tools::arith_derive::eliminate::tests::an_arm_stream_with_a_base_only_store_still_refuses_the_indexed_store ... ok
test tools::arith_derive::eliminate::tests::an_off_by_one_loop_bound_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::an_intervening_write_to_the_montgomery_inverse_refuses_the_plan ... ok
test tools::arith_derive::eliminate::tests::an_x86_pure_write_does_not_read_its_destination ... ok
test tools::arith_derive::eliminate::tests::a_partially_unrolled_muladd_body_is_accepted ... ok
test tools::arith_derive::eliminate::tests::an_inverted_inner_branch_refuses_the_montredc_plan ... ok
test tools::arith_derive::eliminate::tests::an_x86_two_operand_alu_form_reads_its_destination ... ok
test tools::arith_derive::eliminate::tests::an_inner_index_sum_that_misses_the_destination_is_refused ... ok
test tools::arith_derive::eliminate::tests::an_intervening_write_to_the_multiplier_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::an_independent_mov_rescheduled_across_the_counter_clear_is_accepted ... ok
test tools::arith_derive::eliminate::tests::the_arm_repeated_source_still_marks_the_destination_read ... ok
test tools::arith_derive::eliminate::tests::the_arm_inner_loads_are_not_parsed_as_x86_memory ... ok
test tools::arith_derive::eliminate::tests::consuming_rax_as_the_high_word_refuses_the_muladd_plan ... ok
test tools::arith_derive::eliminate::tests::the_arm_indexed_store_derives_a_zero_positional_offset ... ok
test tools::arith_derive::eliminate::tests::the_muladd_answer_gate_refuses_a_second_destination_store ... ok
test tools::arith_derive::eliminate::tests::the_montredc_plan_is_decoded_from_the_step_stream ... ok
test tools::arith_derive::eliminate::tests::the_muladd_decoder_refuses_a_stride_mismatch ... ok
test tools::arith_derive::eliminate::tests::the_x86_base_only_inner_load_has_no_index ... ok
test tools::arith_derive::eliminate::tests::the_montredc_equivalent_carry_clear_branch_form_is_accepted ... ok
test tools::arith_derive::eliminate::tests::the_x86_indexed_inner_load_exposes_its_base_index_and_scale ... ok
test tools::arith_derive::eliminate::tests::the_muladd_answer_gate_accepts_the_single_store_footprint ... ok
test tools::arith_derive::eliminate::tests::the_muladd_const_plan_is_decoded_from_the_step_stream ... ok
test tools::arith_derive::eliminate::tests::the_jb_alias_jc_is_accepted_by_the_muladd_decoder ... ok
test tools::arith_derive::eliminate::tests::the_multiplier_is_read_from_the_seeding_mov ... ok
test tools::arith_derive::eliminate::tests::the_x86_memory_parser_ignores_displacement_and_rejects_other_forms ... ok
test tools::arith_derive::eliminate::tests::the_muladd_answer_gate_refuses_an_unexpected_memory_write ... ok
test tools::arith_derive::eliminate::tests::the_x86_zeroing_idiom_is_a_pure_write_for_the_carried_scan ... ok
test tools::arith_derive::eliminate::tests::the_x86_pointer_stride_rmw_footprint_is_decoded ... ok
test tools::arith_derive::flags::tests::inc_dec_write_of_and_leave_cf_alone ... ok
test tools::arith_derive::flags::tests::adc_reads_and_writes_cf_and_also_writes_of ... ok
test tools::arith_derive::flags::tests::mulx_touches_no_flags_and_mul_defines_cf_of ... ok
test tools::arith_derive::flags::tests::memory_operands_have_structural_identity ... ok
test tools::arith_derive::flags::tests::add_sub_neg_write_of_as_well_as_cf ... ok
test tools::arith_derive::flags::tests::shifts_define_cf_and_leave_of_undefined ... ok
test tools::arith_derive::flags::tests::operand_widths_are_decoded_and_not_fixed_at_64 ... ok
test tools::arith_derive::flags::tests::unknown_and_width_suffixed_mnemonics ... ok
test tools::arith_derive::flags::tests::logical_forms_clear_cf_and_of ... ok
test tools::arith_derive::fold::tests::a_conditional_clobber_reachable_from_the_use_is_refused ... ok
test tools::arith_derive::fold::tests::a_clobber_on_an_arm_that_cannot_reach_the_use_is_not_a_clobber ... ok
test tools::arith_derive::fold::tests::a_common_positional_factor_is_normalised ... ok
test tools::arith_derive::fold::tests::a_cofactor_without_a_preservation_certificate_is_refused ... ok
test tools::arith_derive::fold::tests::a_forward_shifted_store_is_refused ... ok
test tools::arith_derive::fold::tests::a_clobbered_exponent_is_refused ... ok
test tools::arith_derive::fold::tests::a_destination_array_mismatch_is_refused ... ok
test tools::arith_derive::fold::tests::a_loop_variant_value_is_refused_as_a_coefficient ... ok
test tools::arith_derive::fold::tests::a_misroled_store_pair_is_refused ... ok
test tools::arith_derive::fold::tests::a_product_without_a_variant_factor_is_refused ... ok
test tools::arith_derive::fold::tests::a_non_constant_cofactor_is_refused ... ok
test tools::arith_derive::fold::tests::a_shift_that_does_not_carry_is_refused ... ok
test tools::arith_derive::fold::tests::a_positional_product_factors_out_its_invariant_cofactor ... ok
test tools::arith_derive::fold::tests::a_ratio_b_carry_pair_telescopes_geometrically ... ok
test tools::arith_derive::fold::tests::a_top_word_store_on_another_array_is_refused ... ok
test tools::arith_derive::fold::tests::a_fold_substitutes_into_a_composed_outer_body ... ok
test tools::arith_derive::fold::tests::a_second_shared_boundary_from_one_equation_is_not_eliminated ... ok
test tools::arith_derive::fold::tests::a_general_ratio_carried_pair_uses_the_weighted_correction ... ok
test tools::arith_derive::fold::tests::a_variant_cofactor_is_refused ... ok
test tools::arith_derive::fold::tests::an_outer_sum_without_a_contribution_is_refused ... ok
test tools::arith_derive::fold::tests::a_unit_carried_pair_is_not_the_plain_difference ... ok
test tools::arith_derive::fold::tests::a_unit_carried_pair_with_unit_radix_is_the_plain_difference ... ok
test tools::arith_derive::fold::tests::an_index_clobbered_before_the_access_is_refused ... ok
test tools::arith_derive::fold::tests::a_store_reload_pair_is_summed_positionally ... ok
test tools::arith_derive::fold::tests::an_undecoded_factor_is_refused ... ok
test tools::arith_derive::fold::tests::a_true_carried_value_still_telescopes ... ok
test tools::arith_derive::fold::tests::an_unclosable_top_carry_is_named ... ok
test tools::arith_derive::fold::tests::the_conditional_source_block_is_encoded ... ok
test tools::arith_derive::fold::tests::the_conditional_source_block_composes_both_paths ... ok
test tools::arith_derive::fold::tests::the_guarded_source_prefix_is_a_positional_sum ... ok
test tools::arith_derive::fold::tests::the_discovered_fold_is_labelled_at_its_construction_site ... ok
test tools::arith_derive::fold::tests::the_loop_carried_frame_identifies_the_next_pass_reload ... ok
test tools::arith_derive::fold::tests::an_outer_body_that_does_not_read_the_fold_exit_is_refused ... ok
test tools::arith_derive::fold::tests::the_modulus_is_a_coefficient_indeterminate ... ok
test tools::arith_derive::fold::tests::the_inner_exit_elimination_names_the_cross_weighting_block ... ok
test tools::arith_derive::fold::tests::the_multiplier_is_invariant_across_the_inner_loop ... ok
test tools::arith_derive::fold::tests::the_positional_correspondence_is_decoded ... ok
test tools::arith_derive::fold::tests::the_outer_ratio_b_sum_forms_n_times_q ... ok
test tools::arith_derive::fold::tests::the_top_carry_is_closed_where_a_relation_licenses_it ... ok
test tools::arith_derive::fold::tests::the_top_word_store_cancels_the_outer_exit_term ... ok
test tools::arith_derive::fold::tests::the_shift_frame_derives_the_ratio_b_store_equation ... ok
test tools::arith_derive::fold::tests::the_top_word_store_completes_the_successor ... ok
test tools::arith_derive::fold::tests::the_scoped_power_aligns_the_weighted_exit_for_exact_elimination ... ok
test tools::arith_derive::fold::tests::univariate_projections_refuse_a_multivariate_coefficient ... ok
test tools::arith_derive::fold::tests::two_independent_moduli_do_not_collapse ... ok
test tools::arith_derive::fold::tests::two_named_parameters_do_not_collapse ... ok
test tools::arith_derive::montgomery::tests::the_combined_accumulator_defines_the_destination_plus_high_carry ... ok
test tools::arith_derive::montgomery::tests::a_wrong_entry_cancellation_is_refused ... ok
test tools::arith_derive::montgomery::tests::the_combined_pass_is_a_ratio_b_front ... ok
test tools::arith_derive::montgomery::tests::the_guarded_source_is_zero_on_the_taken_path ... ok
test tools::arith_derive::montgomery::tests::the_first_limb_composes_positionally_with_the_inner_fold ... ok
test tools::arith_derive::montgomery::tests::the_old_entry_carry_is_refused_without_the_exact_truncation_premise ... ok
test tools::arith_derive::montgomery::tests::the_truncated_entry_carry_holds_exhaustively_at_small_radix ... ok
test tools::arith_derive::montgomery::tests::the_inverse_precondition_gives_the_truncated_entry_cancellation ... ok
test tools::arith_derive::multiflag::tests::adc_writes_cf_and_of ... ok
test tools::arith_derive::montgomery::tests::the_named_small_radix_cases_replay_symbolically ... ok
test tools::arith_derive::multiflag::tests::add_sub_neg_write_of ... ok
test tools::arith_derive::multiflag::tests::inc_dec_write_of_and_break_an_of_chain ... ok
test tools::arith_derive::multiflag::tests::memory_operands_keep_structural_identity_in_the_lift ... ok
test tools::arith_derive::multiflag::tests::a_clobbered_live_chain_is_refused ... ok
test tools::arith_derive::multiflag::tests::one_flag_chain_has_no_of_term ... ok
test tools::arith_derive::montgomery::tests::the_transport_telescopes_with_the_general_weighted_recurrence ... ok
test tools::arith_derive::multiflag::tests::adox_add_adox_is_not_one_uninterrupted_of_chain ... ok
test tools::arith_derive::multiflag::tests::nonzeroing_xor_clears_flags_and_updates_destination ... ok
test tools::arith_derive::multiflag::tests::two_flag_chains_compose_into_one_carry ... ok
test tools::arith_derive::multiflag::tests::thirty_two_bit_operands_compose_at_32_bits ... ok
test tools::arith_derive::positional::reindex_tests::an_unsupported_offset_is_refused ... ok
test tools::arith_derive::montgomery::tests::the_telescope_check_does_not_discriminate_the_truncation ... ok
test tools::arith_derive::positional::reindex_tests::the_minus_one_offset_reindexes_the_positional_sum ... ok
test tools::arith_derive::positional::reindex_tests::the_minus_one_offset_shifts_a_bare_counter_index ... ok
test tools::arith_derive::multiflag::tests::unsupported_instruction_is_refused ... ok
test tools::arith_derive::positional::reindex_tests::the_zero_offset_renders_the_bare_counter ... ok
test tools::arith_derive::multiflag::tests::zeroing_xor_defines_destination_zero ... ok
test tools::arith_derive::positional::xcii340_tests::an_x86_self_xor_zeroes_the_entry_words ... ok
test tools::arith_derive::positional::xcii340_tests::reserved_binders_are_not_shadowed ... ok
test tools::arith_derive::positional::xcii340_tests::the_inner_index_relation_accepts_both_orientations ... ok
test tools::arith_derive::positional::xcii340_tests::the_x86_diagonal_uses_the_decoded_offset_and_not_matching_indices ... ok
test tools::arith_derive::solve::tests::a_missing_monomial_is_a_certificate ... ok
test tools::arith_derive::positional::xcii340_tests::the_x86_product_operands_map_to_their_arrays ... ok
test tools::arith_derive::solve::tests::an_inexact_division_is_unsupported_not_inconsistent ... ok
test tools::arith_derive::solve::tests::zero_budget_is_budget_exhausted ... ok
test tools::arith_derive::tests::a_chain_without_a_carry_is_refused ... ok
test tools::arith_derive::solve::tests::the_complete_solver_recovers_the_integer_counterexample ... ok
test tools::arith_derive::tests::a_polynomial_larger_than_i64_round_trips_through_the_certificate ... ok
test tools::arith_derive::tests::a_pending_in_proof_witness_is_distinguishable_from_a_checked_by_kernel_witness ... ok
test tools::arith_derive::tests::an_adcs_lifts_to_the_add_recurrence ... ok
test tools::arith_derive::tests::b_squared_is_two_to_the_128 ... ok
test tools::arith_derive::tests::an_established_carry_names_its_discharge_and_omits_c_0 ... ok
test tools::arith_derive::tests::conflicting_forms_are_refused ... ok
test tools::arith_derive::tests::the_square_of_two_to_the_thirty_two_is_exact ... ok
test tools::arith_derive::tests::unestablished_retains_c_0 ... ok
test tools::arith_derive::weighted_sum::tests::a_non_unit_index_step_is_refused ... ok
test tools::arith_derive::tests::the_composed_coefficient_b_minus_one_is_exact ... ok
test tools::arith_derive::weighted_sum::tests::a_nonzero_initial_index_and_a_non_unit_step_are_kept_apart ... ok
test tools::arith_derive::weighted_sum::tests::a_residual_without_the_weighted_shape_refuses ... ok
test tools::arith_derive::weighted_sum::tests::a_weighted_sum_separates_prefix_length_from_terminal_extent ... ok
test tools::arith_derive::weighted_sum::tests::competing_weighted_monomials_are_refused ... ok
test tools::arith_derive::weighted_sum::tests::the_accumulator_invariant_has_the_proposed_shape ... ok
test tools::arith_derive::weighted_sum::tests::the_boundary_shape_is_read_from_the_residual ... ok
test tools::arith_derive::weighted_sum::tests::a_varying_coefficient_is_refused_until_discharged ... ok
test tools::arith_derive::weighted_sum::tests::the_ghost_telescopes_to_the_weighted_partial_sum ... ok
test tools::arith_derive::weighted_sum::tests::a_wrongly_claimed_sign_is_refused ... ok
test tools::arith_derive::weighted_sum::tests::the_cancellation_certificate_rejects_a_changed_scalar ... ok
test tools::arith_derive::weighted_sum::tests::the_factor_tri_state_gates_certified_extraction ... ok
test tools::arith_derive::weighted_sum::tests::the_introduction_reads_the_coefficient_from_the_residual ... ok
test tools::arith_derive::weighted_sum::tests::the_shift_invariant_is_weighted_value_minus_n_q ... ok
test tools::arith_derive::weighted_sum::tests::the_introduction_preserves_the_residual_scalar ... ok
test tools::arith_derive::weighted_sum::tests::the_potential_sign_is_pinned_by_the_certificate ... ok
test tools::arith_derive::weighted_sum::tests::the_weighted_sum_coarsening_replays_exactly ... ok
test tools::arith_derive::weighted_sum::tests::the_weighted_sum_ghost_steps_by_the_weighted_contribution ... ok
test tools::arith_derive::weighted_sum::tests::the_weighted_sum_ghost_unfolds_to_the_positional_sum ... ok
test tools::arith_derive::weighted_sum::tests::the_refinement_exposes_the_remaining_residual ... ok
test tools::arith_derive::eliminate::tests::the_x86_madd_object_reaches_past_the_store_stage_if_the_bench_is_present ... ok
test tools::arith_derive::eliminate::tests::the_x86_madd_object_recognises_the_two_inner_loads_if_the_bench_is_present ... ok
test tools::arith_derive::eliminate::tests::the_x86_madd_decodes_the_three_word_accumulator_and_its_carried_pair_if_the_bench_is_present ... ok
test tools::arith_derive::eliminate::tests::the_x86_madd_object_decodes_if_the_bench_is_present ... ok
test tools::arith_derive::eliminate::tests::the_x86_muladd10_object_decodes_if_the_bench_is_present ... ok
test tools::arith_derive::eliminate::tests::the_x86_madd_object_derives_the_offset_diagonal_if_the_bench_is_present ... ok
test tools::arith_derive::eliminate::tests::the_arm_montredc_object_decodes_if_the_bench_is_present ... ok

test result: ok. 211 passed; 0 failed; 0 ignored; 0 measured; 550 filtered out; finished in 0.02s

cap.sh: group=1628650 rc=0 sampled_group_peak_rss_kb=25468 max_process_vmhwm_kb=25468
```

### 22.3.2 `tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive`

```
$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
    Finished `test` profile [optimized + debuginfo] target(s) in 0.00s
     Running tests/tools_arith_derive.rs (target/debug/deps/tools_arith_derive-45c3689ea8d23f07)

running 152 tests
test a_carried_value_is_bounded_by_its_word_count ... ok
test a_carry_clobbered_while_live_still_invalidates ... ok
test a_derived_candidate_is_not_a_certified_discovery ... ok
test a_different_abi_register_is_supported_without_a_new_architecture ... ok
test a_difference_exit_test_certifies_a_counted_loop ... ok
test a_certificate_replays_to_the_same_identity ... ok
test a_generated_misaligned_unrolled_copy_is_refused ... ok
test a_generated_unrolled_copy_with_a_wrong_stride_is_refused ... ok
test a_generated_unrolled_copy_with_a_wrong_register_is_refused ... ok
test a_hand_constructed_zero_carry_witness_is_rejected ... ok
test a_kernel_checked_witness_binds_the_verdict ... ok
test a_certificate_with_a_wrong_lemma_id_is_refused ... ok
test a_limb_is_bounded_by_the_base ... ok
test a_context_mismatch_is_refused ... ok
test a_flag_only_compare_lifts_and_the_outer_carry_chain_composes ... ok
test a_loop_invariant_operand_may_stay_unindexed_and_records_why ... ok
test a_load_between_a_pair_invalidates_the_pairing ... ok
test a_loop_test_does_not_become_a_digit_add ... ok
test a_checked_verdict_discharges_the_matching_obligation ... ok
test a_generated_single_copy_muladd_stream_still_decodes_as_k_one ... ok
test a_loop_with_no_conditional_exit_is_refused ... ok
test a_move_that_does_not_touch_the_operands_does_not_invalidate ... ok
test a_certificate_under_another_context_cannot_promote_the_genuine_label ... ok
test a_mul_umulh_pair_yields_low_and_high_channels ... ok
test a_hand_constructed_obligation_witness_is_rejected ... ok
test a_matching_verdict_discharges_the_range_condition ... ok
test a_discharged_bound_condition_clears_the_obligation ... ok
test a_move_between_a_mul_and_an_umulh_invalidates_the_pairing ... ok
test a_non_unique_correction_reports_its_free_directions ... ok
test a_hand_constructed_candidate_cannot_masquerade_as_certified ... ok
test a_region_scoped_bound_disambiguates_a_reused_counter ... ok
test a_persistent_contribution_accumulates_instead_of_refusing ... ok
test a_repeated_destination_composes_or_refuses ... ok
test a_literal_zero_source_is_dropped_from_the_x86_accumulator_relation ... ok
test a_statement_digest_changes_when_the_formal_statement_changes_not_when_prose_changes ... ok
test a_proved_range_condition_eliminates_the_overflow_channel ... ok
test a_subtraction_chain_lifts_to_the_borrow_form ... ok
test a_terminating_countdown_loop_yields_a_certificate ... ok
test a_validated_witness_omits_the_initial_boundary ... ok
test a_replayed_certificate_yields_a_counted_certification ... ok
test a_signed_sum_cannot_use_the_natural_number_lemma ... ok
test a_pre_built_corrected_relation_is_not_required ... ok
test a_wraparound_risk_is_refused ... ok
test a_signed_sum_uses_the_integer_telescope ... ok
test an_extent_wider_than_the_result_is_refused ... ok
test an_exit_predicate_on_an_unrelated_register_is_refused ... ok
test a_verdict_for_a_different_proposition_cannot_discharge_a_range_condition ... ok
test an_insufficient_bound_is_not_reported_as_proved ... ok
test a_tampered_certificate_is_refused ... ok
test an_empty_classification_is_a_typed_refusal_not_a_guess ... ok
test an_unbounded_or_non_monotone_counter_is_refused ... ok
test a_verdict_for_a_different_proposition_does_not_discharge_it ... ok
test an_uncorrectable_defect_reports_no_correction ... ok
test a_witness_for_one_relation_cannot_promote_another ... ok
test an_unpaired_widening_multiply_is_refused ... ok
test an_unvalidated_obligation_retains_the_initial_boundary ... ok
test an_interior_accumulator_state_still_telescopes ... ok
test a_generated_two_and_four_copy_muladd_stream_decodes_with_the_right_weight ... ok
test every_instruction_contributes_a_typed_state_effect ... ok
test a_tampered_intermediate_premise_is_refused ... ok
test an_outer_counter_without_a_certified_bound_is_refused ... ok
test compose_body_returns_composed_for_two_consecutive_adcs ... ok
test composing_two_writes_eliminates_the_intermediate_and_keeps_the_weighted_carry ... ok
test a_witness_cannot_be_reused_for_a_different_certificate ... ok
test sbb_r_other_is_a_subtraction_not_a_mask ... ok
test sbb_r_r_materialises_a_mask ... ok
test a_three_equation_chain_checks_against_the_original_equations ... ok
test substitution_avoids_capture ... ok
test multi_channel_reads_the_weights_from_the_composed_system ... ok
test reduction_eliminates_both_state_versions ... ok
test one_evidence_model_is_used_for_range_and_initialisation ... ok
test summation_yields_the_weighted_invariant ... ok
test bound_conditions_are_pending_not_discharged ... ok
test summation_telescopes_the_intermediate_accumulator ... ok
test the_accumulator_bound_is_initial_plus_n_times_the_product_bound ... ok
test a_summation_certificate_names_the_kernel_telescoping_lemma ... ok
test the_carried_madd_window_is_proved_from_the_real_premises ... ok
test the_body_certificate_replays ... ok
test is_fully_checked_is_false_without_evidence ... ok
test removing_a_required_bound_condition_from_both_lists_is_still_refused ... ok
test the_bound_certificate_records_initial_exit_and_direction ... ok
test the_decoded_diagonal_extent_is_bounded_by_min_m_n ... ok
test the_construction_record_records_its_certification_level ... ok
test the_composed_body_relation_eliminates_the_intermediate_register ... ok
test the_certificate_checks_its_side_conditions ... ok
test the_consolidated_lifter_still_composes_the_two_adcs_body ... ok
test the_certificate_records_the_index_and_the_invariance_fact ... ok
test the_declared_x86_overflow_carry_is_absorbed_by_the_window ... ok
test the_general_shape_rejects_a_non_positional_weight ... ok
test the_defect_of_a_conserved_expression_is_zero ... ok
test the_defect_of_the_accumulator_without_overflow_is_minus_b_cubed_q ... ok
test the_inner_loop_bound_is_the_decoded_counter ... ok
test the_lift_of_an_adcs_step_is_the_carry_recurrence ... ok
test the_indexed_sum_renders_to_the_kernel_form ... ok
test the_committed_lemma_digest_matches_the_script ... ok
test a_minus_one_positional_offset_no_longer_refuses_at_the_renderer ... ok
test the_inner_operand_indices_are_derived_from_the_decoded_addresses ... ok
test the_lowering_refuses_an_unbound_array ... ok
test the_lowering_is_general_over_a_single_loop_product ... ok
test the_defect_operator_recovers_the_overflow_correction ... ok
test the_body_split_has_both_branches_and_the_empty_sum ... ok
test the_inner_recursion_uses_the_decoded_diagonal ... ok
test the_composed_relation_carries_the_propagated_top_word ... ok
test the_invariant_carries_the_addend_bound_from_the_limb_structure ... ok
test the_madd_returned_carry_propagates_the_exact_result ... ok
test the_kernel_steps_are_both_emitted ... ok
test the_madd_top_word_can_be_nonzero_and_is_propagated ... ok
test the_madd_window_is_not_provable_from_the_stated_widths ... ok
test the_emit_path_uses_the_shared_close ... ok
test the_madd_decoded_window_threads_the_real_extent ... ok
test the_inner_summary_is_a_premise_of_the_outer_certificate ... ok
test the_outer_index_relationship_is_derived_from_the_decoded_addresses ... ok
test the_product_certificate_records_its_semantics ... ok
test the_overflow_channel_is_not_dropped_without_a_range_proof ... ok
test the_lowering_maps_registers_and_memory_to_state ... ok
test the_overflow_correction_is_discovered_from_primitive_facts ... ok
test the_inner_summary_lowers_the_operands_at_their_derived_indices ... ok
test the_five_madd_obligations_are_emitted_from_the_decoded_plan ... ok
test the_inner_recursion_emits_the_paired_invariant_the_p_rule_requires ... ok
test the_range_certificate_replays_exactly ... ok
test the_outer_exit_names_the_operand_reads_for_bridge_pos ... ok
test the_range_engine_adopts_the_existing_range_fact_layer ... ok
test the_outer_initial_obligation_selects_the_x86_simulation_vocabulary ... ok
test the_range_replay_is_not_a_witness_but_a_checked_verdict_is ... ok
test the_remainder_complement_is_state_parametric ... ok
test the_outer_certificate_records_the_positional_weight ... ok
test the_outer_body_uses_the_lowered_invariant_and_the_inner_summary ... ok
test the_product_is_linear_in_its_decomposition ... ok
test the_product_certificate_replays ... ok
test the_promoted_label_retains_the_complete_checked_object ... ok
test the_rendered_invariant_is_byte_identical_to_the_previous_text ... ok
test the_returned_register_is_derived_from_the_endpoint ... ok
test the_outer_invariant_carries_the_register_frame ... ok
test the_summand_of_a_varying_operand_depends_on_the_index ... ok
test the_signed_high_word_of_minus_one_times_one_differs_from_unsigned ... ok
test the_terminal_carry_is_binary_under_the_width_guard ... ok
test the_unreduced_difference_retains_both_state_versions ... ok
test the_three_word_accumulator_carries_an_overflow_channel ... ok
test the_window_overflow_condition_is_derived_from_the_bound ... ok
test the_positional_relation_renders_from_typed_terms ... ok
test two_different_binaries_with_the_same_bound_shape_have_different_contexts ... ok
test the_required_set_is_computed_from_the_rule_and_inputs ... ok
test two_independent_carry_writers_are_not_reduced_to_one ... ok
test two_opposing_updates_are_refused ... ok
test the_summed_certificate_replays ... ok
test the_signed_decomposition_reproduces_minus_one ... ok
test umulh_and_smulh_are_not_the_same_semantics ... ok
test two_writes_to_one_register_get_distinct_versions ... ok
test the_madd_close_cites_the_library_lemmas_at_their_goals ... ok
test the_relation_covers_the_carried_top_word ... ok
test the_terminal_bridge_names_the_genuine_lemmas_and_goal ... ok
test the_live_x86_madd_route_moves_past_the_positional_offset_refusal ... ok

test result: ok. 152 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.25s

cap.sh: group=1628933 rc=0 sampled_group_peak_rss_kb=94300 max_process_vmhwm_kb=66972
```

### 22.3.3 `tools/cap.sh 8G -- cargo test --offline --test xcii364_mont_discovery`

```
$ tools/cap.sh 8G -- cargo test --offline --test xcii364_mont_discovery
    Finished `test` profile [optimized + debuginfo] target(s) in 0.00s
     Running tests/xcii364_mont_discovery.rs (target/debug/deps/xcii364_mont_discovery-8e11e5d557e522a4)

running 14 tests
test a_symbolic_weighted_atom_is_not_a_ghost_product ... ok
test a_misaligned_unrolled_montredc_window_is_refused ... ok
test a_disagreeing_unrolled_montredc_window_is_refused ... ok
test the_range_engine_refuses_the_montgomery_top_carry_with_its_exact_goal ... ok
test the_outer_pass_is_not_part_of_the_inner_fold ... ok
test the_weighted_sum_introduction_would_close_the_constructed_residual ... ok
test the_unrolled_inner_montredc_window_decodes_with_k_two ... ok
test the_composed_inner_relation_is_not_a_unit_ratio_front ... ok
test the_decoded_montredc_fold_uses_only_the_ratio_b_carry_rule ... ok
test the_decoded_montredc_inner_recurrence_folds_positionally ... ok
test the_fold_consuming_outer_composition_forms_and_a_candidate_is_sought ... ok
test the_weighted_sum_ghost_applies_to_the_real_decoded_madd_chain ... ok
test the_factoring_and_ratio_b_outer_sum_yield_the_candidate ... ok
test the_montredc_plan_decodes_and_names_the_weighted_structure ... ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s

cap.sh: group=1629143 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

### 22.3.4 `tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings`

```
$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.04s
cap.sh: group=1629202 rc=0 sampled_group_peak_rss_kb=76580 max_process_vmhwm_kb=50620
```

## 22.4 `git --no-pager diff --stat`

```
$ git --no-pager diff --stat
 src/tools/arith_derive/certification.rs | 828 ++++++++++++++++++++++++++++++++++++++++++++--------
 src/tools/arith_derive/check.rs         |  76 ++++-
 2 files changed, 778 insertions(+), 126 deletions(-)
```

This receipt section is appended after that stat was taken, so its own change
does not appear in the block above.  No commit, no push.

## 22.5 Honest scope

- The level is derived, not stored: a label with no authenticated stage is a
  `DerivedCandidate` regardless of what a caller claims.
- A same-stage re-promotion is still refused when it names a different context,
  certificate or checker; only a *different* stage is allowed to carry a
  different checker identity.
- The machine-semantic and admission checkers remain reserved identities: no
  production checker or decision record exists in this task, so the ladder is
  exercised at unit level with witnesses minted by the reserved paths.
- `encode_base_poly` includes the ordered parameter list, the ordered coefficient
  multiset and the canonical rendering; this is an explicit encoding, but it is
  not a full term-by-term structural serialization of the private `BasePoly`
  map.

## Repository-state correction (T11.63.6, 2026-12-09)

The "no commit, no push" lines above were true when written. They are not the
current repository state: the work in this receipt (through §22, T11.63.2) was
subsequently committed. The historical lines are left intact; this section
records the commit.

- Commit containing the work: `b0e7b1d` — T11.63.2: accumulate certification
  evidence and canonicalize digests
- Full SHA: `b0e7b1d08b94c5786e740373c62c84260653b02d`
- Branch at writing: `staging`; HEAD at writing: `60141a7`

This correction is itself uncommitted at the time of writing; regenerate the
state after committing with `tools/receipt_state.sh`.
