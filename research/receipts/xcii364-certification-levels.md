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
