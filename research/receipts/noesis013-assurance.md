# NOESIS.013/.014/.015 — continuing assurance over the applicability judgment

Status: **implemented and checked**, revision R2 (defect repair). This receipt
records the admission ledger that makes a checked applicability judgment
*continue*: evidence typing (NOESIS.014), source retirement, locality, effective
admission, explicit reauthorisation, and append-only revalidation with history
preservation (NOESIS.013/.015). It records the exact commands run, their real
output, the case-study states, the capability model, the retirement graph, the
snapshot identity, and the trust boundary.

It does **not** establish any cryptographic security conclusion, does not put
Episteme on the native verdict path, and does not claim durable or tamper-evident
storage. It does not replay an external theorem.

Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `3f4156f`.
No Lean/HOL build, no evaluator run, no network fetch. `--offline` succeeded; no
online retry was needed. The only crate dependency remains `sha2`; no dependency
was added or changed.

R2 supersedes the earlier 8-test count and the category-as-authority rule. The
changes and the updated test expectations are recorded in §6–§10.

---

## 1. Environment

`free -g` captured immediately before the final runs:

```
total        used        free      shared  buff/cache   available
Mem:             125          34          84           0           6          90
Swap:            125          48          77
```

Available memory (90 GB) is far above the 12 G cap, so the runs proceeded.

---

## 2. Files written

```
42cb3f790632916c4d02c8358d3db00da20586f3164e9734d5b22ded48189f55  src/episteme/assurance_closure.rs
60d4528a062db327e6869e555d457e302c1d2b08a810f6cc71fb5baca2cc09ae  src/episteme/mod.rs
dcfed6080744310fa20a2e1471898c8a0a279f15123ba023f50cb09acb4ebc0a  tests/assurance_closure.rs
```

`git status --porcelain` after the work:

```
 M src/episteme/applicability_calculus.rs
 M src/episteme/assurance_closure.rs
 M src/episteme/mod.rs
 M tests/applicability_calculus.rs
 M tests/assurance_closure.rs
```

The three files above are this task's assurance artefacts; the two
applicability files are recorded in the companion receipt
`noesis009-applicability.md`. No other tracked file changed.

### Reachability from the native verdict path

```
$ grep -rn "episteme" src/native/
rc=1
```

`grep` exited `1` (no matches). `crate::native::check` does not reference
`episteme` at all, so `assurance_closure` is not reachable from the native
verdict path.

---

## 3. Commands and real output

### 3.1 Build

```
$ tools/cap.sh 12G -- cargo build --offline
   Compiling tekmerion v0.3.3 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.44s
cap.sh: group=1163782 rc=0 sampled_group_peak_rss_kb=3993004 max_process_vmhwm_kb=510396
```

### 3.2 Clippy (library and tests, warnings denied)

```
$ tools/cap.sh 12G -- cargo clippy --offline --lib --tests -- -D warnings
    Checking tekmerion v0.3.3 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.27s
cap.sh: group=1163366 rc=0 sampled_group_peak_rss_kb=709208 max_process_vmhwm_kb=629388
```

### 3.3 The assurance-closure test target (13 tests)

```
$ tools/cap.sh 12G -- cargo test --offline --test assurance_closure
running 13 tests
test a_deployed_mlkem_is_recorded_inadmissible_with_the_violated_degree ... ok
test k_only_an_applicable_verdict_can_mint_a_capability ... ok
test f_missing_witness_or_opaque_hypothesis_is_unresolved ... ok
test l_effective_state_propagates_retirement_and_reauthorisation ... ok
test m_snapshot_digest_binds_the_antecedent_ast ... ok
test g_issuances_and_reports_round_trip_through_json ... ok
test c_retiring_the_degree_source_marks_exactly_the_citing_claims_stale ... ok
test e_cyclic_and_self_support_are_refused ... ok
test j_a_capability_is_bound_to_its_statement_and_subject ... ok
test d_revalidation_after_retirement_requires_reauthorisation ... ok
test i_a_declared_category_confers_no_admission ... ok
test b_synthetic_is_admissible_only_with_a_validated_capability ... ok
test h_mutation_controls ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=1166924 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

### 3.4 The applicability-calculus target (16 tests)

```
$ tools/cap.sh 12G -- cargo test --offline --test applicability_calculus
running 16 tests
test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
cap.sh: group=1166875 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

### 3.5 Library unit tests

```
$ tools/cap.sh 12G -- cargo test --offline --lib
test result: ok. 207 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.16s
cap.sh: group=1166379 rc=0 sampled_group_peak_rss_kb=737928 max_process_vmhwm_kb=712756
```

The earlier receipt recorded 202 library unit tests at an older base; the current
base has 207. This task added no library unit tests.

### 3.6 Existing Episteme integration target

```
$ tools/cap.sh 12G -- cargo test --offline --test episteme
test result: ok. 32 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=1166972 rc=0 sampled_group_peak_rss_kb=296468 max_process_vmhwm_kb=286388
```

---

## 4. What was built

`src/episteme/assurance_closure.rs` — an append-only admission ledger over the
verdicts produced by [`check`](../src/episteme/applicability_calculus.rs).

### 4.1 Admission authority is a capability (defect 2)

* `ValidatedDerivation` — an opaque capability. Its fields are **private**, and
  there is no public constructor, no `Default`, and no `from_json`. The only
  minting path is `validate_derivation(antecedent, subject, witnesses)`, which
  runs `check` itself and refuses anything other than `Applicable`.
* The capability is bound to:
  * the **statement identity** (the antecedent label),
  * the **subject identity** (SHA-256 of the canonical subject encoding),
  * the **antecedent identity** (SHA-256 of the canonical antecedent AST),
  * the **exact verdict** (SHA-256 of its canonical encoding),
  * the **checker identity/version** (`CHECKER_IDENTITY`).
* `EvidenceCategory` / `EvidenceItem` are **classification labels only**. The
  ledger records them but never consults them for admission.
  `EvidenceCategory::is_derivational_classification` is reporting metadata.
* `Issuance` stores a `DerivationRecord` (data, not a capability) so the binding
  is inspectable after the fact. `Issuance::from_json` reconstructs the historical
  record only; it cannot mint a `ValidatedDerivation`. Re-admission requires
  calling `issue`/`revalidate`, which re-run `check`.

### 4.2 Local state versus effective admission (defect 3)

* `RecordedLocalState` is the state on the last issuance.
  `recorded_local_state(claim_id)` returns it and is explicitly non-authoritative.
  The old `current_state` accessor was removed.
* `EffectiveAdmissionState` is recomputed by `effective_state(claim_id)` over the
  whole support closure and over retired sources. A claim is effectively
  admissible only when its local record is `Admissible`, every transitive
  dependency is effectively admissible, and no source in its snapshot is retired
  without a recorded reauthorisation. The join is
  `Inadmissible > Stale > Unresolved > Admissible`.
* `retire_source` records the retired source identity in the ledger and appends a
  `Stale` issuance to every claim whose current snapshot cites it.
* `revalidate` (and `issue`) refuse an antecedent that cites a retired source
  unless `reauthorise_source` has recorded an explicit, logged reauthorisation.
  A caller cannot restore `Admissible` by resubmitting the same retired source.
* A fresh retirement clears any earlier reauthorisation of that source.

### 4.3 Snapshot identity is a storage identity (defect 4)

* `SourceSnapshot { label, sources, canonical, digest }`. `canonical` is the
  canonical JSON encoding of the **antecedent AST** (hypotheses and their
  structure, including constants), the **subject** and the **witnesses**;
  `u128` values are encoded as decimal strings so they are never rounded through
  `f64`. `digest` is SHA-256 of `canonical`.
* `SourceSnapshot::from_json` recomputes the digest and the source set from
  `canonical` and refuses a mismatch. A supplied digest is never trusted.
* This is a *storage identity*, not a semantic-equivalence proof. A writer that
  rewrites both `canonical` and `digest` produces a different, self-consistent
  record; there is no durable or tamper-evident storage.

### 4.4 Surface

* `Claim { id, antecedent, subject, witnesses, evidence, derivation }`;
  `Claim::with_derivation`.
* `AdmissionLedger::{issue, revalidate, retire_source, reauthorise_source,
  add_dependency, history, current, recorded_local_state, effective_state,
  supports_of, dependencies_of, is_well_founded, claim_ids, retired_sources,
  is_source_retired, reauthorisations}`.
* `AdmissionError`, `RevalidationReport`, `Reauthorisation`, `DerivationRecord`,
  all round-tripped where they are data.

`issue` and `revalidate` call `check` themselves. A caller cannot pass a
precomputed verdict. Re-issuing or revalidating appends a new `Issuance` with a
higher global `seq` and a `supersedes` back-pointer; nothing is mutated.

---

## 5. Case-study state table

Real P01 antecedents from `applicability_calculus::p01` (deployed ML-KEM
`(256, 3329)`, deployed ML-DSA `(256, 8_380_417)`, synthetic
`n = 2^29, q = 6_979_321_901`). Retirement is
`retire_source(p01::source_at(513))`; the ML-DSA claim cites line 542.

| claim id | antecedent (subject) | initial local state | after `retire_source(:513)` | effective after retirement |
|---|---|---|---|---|
| `mlkem-deployed` | P01 ML-KEM numeric `(256, 3329)` | `Inadmissible` (checked violation: `n ≥ 2^29`) | `Stale` | `Stale` |
| `synthetic-num` | P01 ML-KEM numeric `(2^29, 6_979_321_901)` | `Admissible` (capability) | `Stale` | `Stale` |
| `mldsa-deployed` | P01 ML-DSA numeric `(256, 8_380_417)` | `Inadmissible` (checked violation: `n ≥ 2^30`) | `Inadmissible` (**unaffected**: cites `:542`) | `Inadmissible` |
| `synthetic-missing-prime-witness` | P01 ML-KEM numeric | `Unresolved` (`Prime` pending) | — | — |
| `synthetic-with-correspondence` | P01 ML-KEM full (projected antecedent) | `Unresolved` (2 correspondence obligations pending) | — | — |

The retirement report from test C, verbatim:

```
report.source    = "lattices/PaperDefs/P01/Cases.lean:513"
report.affected  = ["mlkem-deployed", "synthetic-num"]
report.unaffected= ["mldsa-deployed"]
report.logical_theorem_unchanged = true
```

Retirement appends a `Stale` issuance; the checked verdict is retained, so a
source change is not reported as a refutation. In test D the original
`Admissible` issuance is re-encoded after retirement and revalidation and
compared byte-for-byte (`encode(&history[0].to_json()) == initial_bytes`).

`revalidate` with the same retired source is refused; after
`reauthorise_source(:513, "reviewer approved …")` the revalidation with the same
source succeeds and is logged. Test D asserts the refusal, the log entry, and the
successful revalidation.

---

## 6. Evidence categories are classification, not authority (NOESIS.014)

| category | derivational classification? | admits a claim? |
|---|:---:|:---:|
| `FoundationalDerivation` | yes (label) | **no** — only a capability admits |
| `ConditionalTheorem` | yes (label) | **no** |
| `Conjecture` | no | no |
| `ComputationalExperiment` | no | no |
| `StatisticalEvidence` | no | no |
| `CryptanalyticResult` | no | no |
| `ConcreteSecurityEstimate` | no | no |
| `ExpertAssessment` | no | no |
| `NormativeStandard` | no | no |
| `OperationalPolicy` | no | no |

Negative controls (defect 2):

* `i_a_declared_category_confers_no_admission` — (a) a hand-built
  `EvidenceItem::foundational` with no capability is `Unresolved`, even though
  the verdict is `Applicable`; (d) a JSON blob
  `{"category":"foundational_derivation", …}` decodes as a record and is still
  `Unresolved`. A claim with a capability and no category is `Admissible`.
* `j_a_capability_is_bound_to_its_statement_and_subject` — (b) a capability
  minted for theorem X cannot admit a claim for theorem Y; (c) a capability for
  subject `n = 1` cannot admit subject `n = 2`; a mutated antecedent with the same
  label but a different constant is also refused. All three verdicts are
  `Applicable`, so the refusal is the binding, not a check failure.
* `k_only_an_applicable_verdict_can_mint_a_capability` — (e)
  `validate_derivation` returns `AdmissionError::NotApplicable { verdict:
  "Inapplicable" }` for the deployed ML-KEM profile and
  `NotApplicable { verdict: "Unresolved" }` for a missing witness.

---

## 7. Effective admission over an A → B → C support graph (defect 3)

`l_effective_state_propagates_retirement_and_reauthorisation` constructs four
claims, each with a distinct source line, and adds `A supports B`, `B supports C`:

1. all four are `Admissible` locally and effectively;
2. `retire_source(:100)` (A's source) marks only A `Stale`
   (`affected = ["A"]`, `unaffected = ["B", "C", "D"]`);
3. B and C still **record** `Admissible` locally, but
   `effective_state(B) = effective_state(C) = Stale`; D is unaffected and
   remains `Admissible`;
4. `revalidate("A", …)` with the same retired source is refused with
   `RetiredSource`;
5. `reauthorise_source(:100, …)` logs one reauthorisation;
6. `revalidate("A", …)` with the same source then succeeds, and A, B, C, D are
   all effectively `Admissible` again.

This is the review's A→B→C reproduction. The local-only accessor is
`recorded_local_state`; no consumer can see a local success and mistake it for
effective admission.

---

## 8. Cycle and fail-closed controls

Well-foundedness (test E):

```
add_dependency("a", "b")        -> Ok       (a supports b)
add_dependency("b", "a")        -> Err(DependencyCycle { edge: ("b", "a") })
add_dependency("a", "a")        -> Err(SelfDependency("a"))
add_dependency("a", "missing")  -> Err(UnknownClaim("missing"))
```

Refused edges leave both claims `Admissible`. `is_well_founded` is true exactly
when `effective_state` is `Admissible`.

Fail-closed (test F):

| scenario | verdict | state |
|---|---|---|
| `Prime` witness removed | `Unresolved` (`Prime` pending) | `Unresolved` |
| correspondence obligations present (`mlkem_key_recovery_full`) | `Unresolved` (the correspondence obligations pending; the conclusion is absent) | `Unresolved` |

Mutation controls (test H):

* retracting the capability on re-issue: `Admissible` → `Unresolved`, earlier
  issuance preserved;
* retiring an unrelated source (`:999`): `affected = []`, every state unchanged;
* raising the degree threshold to `2^40` and revalidating: `check` re-runs and
  returns `Inapplicable`, so the state becomes `Inadmissible` — the ledger cannot
  copy the old `Applicable` verdict, and no capability can be minted for the
  refuted antecedent.

---

## 9. Snapshot identity (defect 4)

`m_snapshot_digest_binds_the_antecedent_ast` asserts:

* changing `n ≥ 2^29` to `n ≥ 2^28` changes the canonical encoding **and** the
  digest (the old label+`file:line` digest did not);
* a valid snapshot round-trips;
* tampering with the stored `digest` is refused by `SourceSnapshot::from_json`
  (`SchemaError::BadDigest`);
* changing the subject or the witnesses also changes the digest.

The digest is documented as **storage identity**, not semantic equivalence, and
the module claims no durability or tamper-evidence.

---

## 10. Properties, and the test that enforces each

| property | enforced by |
|---|---|
| Capability, not category, admits | test B (`synthetic-*`), test I (forged category, JSON category) |
| Capability binding | test J (statement, subject, mutated constant) |
| Inapplicable/Unresolved cannot mint | test K |
| Local vs effective admission | test L (A→B→C), test C |
| Retirement is durable and blocks reuse | test D (refusal), test L |
| Explicit reauthorisation is logged | test D, test L |
| Locality of source change | test C |
| Historical preservation (byte-for-byte) | test D |
| Well-foundedness / no cycles | test E |
| Fail-closed | test F |
| Snapshot AST identity | test M |
| JSON round-trip | test G |

---

## 11. What this does and does not establish

**Does establish, within the represented numeric fragment:**

* An `Admissible` state means every numeric hypothesis of the antecedent was
  discharged by an exact checked computation and a `ValidatedDerivation`
  capability binding the statement, subject, exact verdict and checker was
  supplied. This is scoped to the represented numeric fragment only.
* A classification label alone never admits; a capability that does not bind to
  this statement/subject/verdict is `Inadmissible`.
* `effective_state` recomputes over the whole support closure and retired
  sources, so a transitive stale dependency is visible.
* Retiring a source records its identity; revalidation citing it is refused
  until an explicit, logged reauthorisation. Resubmitting the same retired
  source does not restore `Admissible`.
* Earlier issuances are never overwritten; revalidation appends and preserves
  the full history byte-for-byte.
* The snapshot digest binds the antecedent AST, subject and witnesses; `from_json`
  recomputes it and refuses a mismatch.

**Does not establish:**

* **No cryptographic security conclusion.** Nothing here shows that ML-KEM,
  ML-DSA or any scheme is secure, or that a bound holds for a correspondence
  obligation.
* **No durable or tamper-evident storage.** The ledger is in memory. The snapshot
  digest detects a corrupted stored digest but is not anchored externally; a
  writer able to rewrite the canonical encoding and digest produces a different
  self-consistent record.
* **No external theorem replay.** The ledger checks the numeric antecedent; it
  does not open the cited derivation or replay a Lean/HOL development. The
  validation requirement remains open.
* **No Lean semantics.** The `q ≤ 2^n` decision procedure and the rest of the
  fragment are Rust computations; a Lean soundness theorem for the fragment is a
  separate, still-open obligation.
* **A source change does not make the theorem false.** Retirement invalidates
  *admission/applicability*; it appends a `Stale` issuance and retains the last
  checked verdict. The logical theorem is untouched, and the report says so
  (`logical_theorem_unchanged = true`).

---

## 12. Obstructed or narrowed items

None. Every requested defect repair was implemented and tested without weakening
a rule: a caller still cannot supply a verdict or a capability, an
`Unresolved`/`Inapplicable` verdict cannot become `Admissible`, retirement never
upgrades a state, and cycle edges are refused rather than recorded.
