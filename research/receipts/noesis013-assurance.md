# NOESIS.013/.014/.015 — continuing assurance over the applicability judgment

Status: **implemented and checked**. This receipt records the admission ledger that
makes a checked applicability judgment *continue*: evidence typing (NOESIS.014),
source-retirement and locality (NOESIS.013), and append-only revalidation with
history preservation (NOESIS.015). It records the exact commands run, their real
output, the case-study states, the evidence-category matrix, the cycle and
fail-closed controls, and the trust boundary.

It does **not** establish any cryptographic security conclusion, it does not put
Episteme on the native verdict path, and it does not claim that a source change
makes a logical theorem false.

Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `e65217d`.
No Lean/HOL build, no evaluator run, no network fetch. `--offline` succeeded; no
online retry was needed. The only crate dependency remains `sha2`; no dependency
was added or changed.

---

## 1. Environment

`free -g` captured immediately before the final test runs:

```
               total        used        free      shared  buff/cache   available
Mem:             125          33          80           0           8          92
Swap:            125          48          76
```

Available memory (92 GB) is far above the 12 G cap, so the runs proceeded.

---

## 2. Files written

```
7432e2200878cb47d964f00bb25e1035a62ab5a2f42f30419d15e717aed47df9  src/episteme/assurance_closure.rs
287ebca555ba9f437fc8f348c83c8507ea5403e0e599ca30e65f6cc9e616f901  src/episteme/mod.rs
2fa3c8aa9ba558c7c2a2a25acef0f33662a00f1ea1bcf1e3d24c3d4a5ff9142c  tests/assurance_closure.rs
```

`git status --porcelain` after the work:

```
 M src/episteme/mod.rs
?? src/episteme/assurance_closure.rs
?? tests/assurance_closure.rs
```

No other tracked file changed. `src/episteme/mod.rs` received only
`pub mod assurance_closure;` and the re-exports; `applicability_calculus.rs`,
`src/native/**`, `src/tools/**`, `Cargo.toml`, `Cargo.lock` and every existing
test were untouched.

### Reachability from the native verdict path

```
$ grep -rn "episteme\|assurance_closure" src/native/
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
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.32s
cap.sh: group=1090673 rc=0 sampled_group_peak_rss_kb=2745696 max_process_vmhwm_kb=1335352
```

### 3.2 The new test target

```
$ tools/cap.sh 12G -- cargo test --offline --test assurance_closure
   Compiling tekmerion v0.3.3 (/mnt/1tb_kingston/Tekmerion)
    Finished `test` profile [optimized + debuginfo] target(s) in 0.57s
     Running tests/assurance_closure.rs (target/debug/deps/assurance_closure-8c87780c80280d9a)

running 8 tests
test a_deployed_mlkem_is_recorded_inadmissible_with_the_violated_degree ... ok
test f_missing_witness_or_opaque_hypothesis_is_unresolved ... ok
test g_issuances_and_reports_round_trip_through_json ... ok
test c_retiring_the_degree_source_marks_exactly_the_citing_claims_stale ... ok
test e_cyclic_and_self_support_are_refused ... ok
test d_revalidation_after_retirement_appends_and_preserves_history ... ok
test b_synthetic_is_admissible_only_with_derivational_evidence ... ok
test h_mutation_controls ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=1096750 rc=0 sampled_group_peak_rss_kb=246720 max_process_vmhwm_kb=235380
```

### 3.3 Existing applicability-calculus target (unchanged by this task)

```
$ tools/cap.sh 12G -- cargo test --offline --test applicability_calculus
running 15 tests
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
cap.sh: group=1095447 rc=0 sampled_group_peak_rss_kb=427644 max_process_vmhwm_kb=294500
```

### 3.4 Library unit tests

```
$ tools/cap.sh 12G -- cargo test --offline --lib
test result: ok. 202 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.05s
cap.sh: group=1096188 rc=0 sampled_group_peak_rss_kb=40932 max_process_vmhwm_kb=25040
```

### 3.5 Existing Episteme integration target

```
$ tools/cap.sh 12G -- cargo test --offline --test episteme
test result: ok. 32 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=1096447 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

---

## 4. What was built

`src/episteme/assurance_closure.rs` — an append-only admission ledger over the
verdicts produced by [`check`](../src/episteme/applicability_calculus.rs).

* `EvidenceCategory` (NOESIS.014) with `may_support_applicable()` true only for
  `FoundationalDerivation` and `ConditionalTheorem`.
* `EvidenceItem { category, reference }`.
* `SourceSnapshot { label, sources, digest }` — the sorted `file:line` set the
  antecedent cited, with a SHA-256 content address over `{label, sources}`.
  Consistent with `check`, the module reads no files, so the snapshot is *which
  sources*, not a hash of their bytes.
* `Issuance { claim_id, seq, state, verdict, evidence, source_snapshot,
  supersedes, note }` — immutable; `history(claim_id)` returns every issuance.
* `AdmissionState` = `Admissible | Stale | Inadmissible | Unresolved`.
* `Claim { id, antecedent, subject, witnesses, evidence }` — carries **no**
  verdict.
* `AdmissionLedger::{issue, revalidate, retire_source, add_dependency, history,
  current, current_state, supports_of, dependencies_of, is_well_founded,
  claim_ids}`.
* `AdmissionError` and `RevalidationReport`, both JSON round-tripped.

`issue` and `revalidate` call `check` themselves. A caller cannot pass a
precomputed verdict. Re-issuing or revalidating appends a new `Issuance` with a
higher global `seq` and a `supersedes` back-pointer; nothing is mutated.

---

## 5. Case-study state table

Real P01 antecedents from `applicability_calculus::p01` (deployed ML-KEM
`(256, 3329)`, deployed ML-DSA `(256, 8_380_417)`, synthetic
`n = 2^29, q = 6_979_321_901`). Retirement is
`retire_source(p01::source_at(513))`; the ML-DSA claim cites line 542.

| claim id | antecedent (subject) | initial state | after `retire_source(:513)` | after revalidation |
|---|---|---|---|---|
| `mlkem-deployed` | P01 ML-KEM numeric `(256, 3329)` | `Inadmissible` (checked violation: `n ≥ 2^29`) | `Stale` | — |
| `synthetic-num` | P01 ML-KEM numeric `(2^29, 6_979_321_901)` | `Admissible` (`FoundationalDerivation`) | `Stale` | `Admissible` (threshold lowered to `2^20`, new `seq`, supersedes the stale issuance) |
| `mldsa-deployed` | P01 ML-DSA numeric `(256, 8_380_417)` | `Inadmissible` (checked violation: `n ≥ 2^30`) | `Inadmissible` (**unaffected**: cites `:542`) | — |
| `synthetic-missing-prime-witness` | P01 ML-KEM numeric | `Unresolved` (`Prime` pending) | — | — |
| `synthetic-with-opaque` | P01 ML-KEM full | `Unresolved` (2 opaque pending) | — | — |

The retirement report from test C, verbatim:

```
report.source    = "lattices/PaperDefs/P01/Cases.lean:513"
report.affected  = ["mlkem-deployed", "synthetic-num"]
report.unaffected= ["mldsa-deployed"]
report.logical_theorem_unchanged = true
```

Retirement appends a `Stale` issuance; the checked verdict is retained (test C
asserts the ML-KEM issuance is still `Inapplicable`), so a source change is not
reported as a refutation. In test D the original `Admissible` issuance is
re-encoded after retirement and revalidation and compared byte-for-byte
(`encode(&history[0].to_json()) == initial_bytes`).

---

## 6. Evidence-category matrix outcome (NOESIS.014)

| category | may support `Applicable`? | exercised |
|---|:---:|---|
| `FoundationalDerivation` | yes | test B: `synthetic-num` → `Admissible` |
| `ConditionalTheorem` | yes | test B: `synthetic-conditional` → `Admissible` |
| `Conjecture` | no | test B matrix assertion |
| `ComputationalExperiment` | no | test B: `synthetic-experiment` → `Inadmissible` |
| `StatisticalEvidence` | no | test B matrix assertion |
| `CryptanalyticResult` | no | test B matrix assertion |
| `ConcreteSecurityEstimate` | no | test B matrix assertion |
| `ExpertAssessment` | no | test B: re-issued `synthetic-num` → `Inadmissible` |
| `NormativeStandard` | no | test B matrix assertion |
| `OperationalPolicy` | no | test B matrix assertion |

`ConditionalTheorem` is permitted only because the antecedent being checked *is*
the theorem's assumption list and `check` discharges it. The category is a
**typing gate**, not a verification of the cited derivation: the ledger verifies
the numeric antecedent and trusts the citation to name what the category claims.

---

## 7. Cycle and fail-closed controls

Well-foundedness (test E):

```
add_dependency("a", "b")        -> Ok       (a supports b)
add_dependency("b", "a")        -> Err(DependencyCycle { edge: ("b", "a") })
add_dependency("a", "a")        -> Err(SelfDependency("a"))
add_dependency("a", "missing")  -> Err(UnknownClaim("missing"))
```

Refused edges leave both claims `Admissible`. `is_well_founded("b")` is true; a
claim is well founded only if it and its whole support closure are `Admissible`.

Fail-closed (test F):

| scenario | verdict | state |
|---|---|---|
| `Prime` witness removed | `Unresolved` (`Prime` pending) | `Unresolved` |
| `Opaque` hypothesis present (`mlkem_key_recovery_full`) | `Unresolved` (exactly the opaque hypotheses pending) | `Unresolved` |

A claim is `Admissible` only when the verdict is `Applicable`, the evidence list
is non-empty, every evidence reference is non-empty, and at least one item has a
permitted category. An `Applicable` verdict with no evidence records
`Unresolved`; with only non-permitted evidence it records `Inadmissible`.

Mutation controls (test H):

* retracting evidence on re-issue: `Admissible` → `Unresolved`, earlier issuance
  preserved;
* retiring an unrelated source (`:999`): `affected = []`, every state unchanged;
* raising the degree threshold to `2^40` and revalidating: `check` re-runs and
  returns `Inapplicable`, so the state becomes `Inadmissible` — the ledger cannot
  copy the old `Applicable` verdict.

---

## 8. Properties, and the test that enforces each

| property | enforced by |
|---|---|
| Evidence typing / permitted support | test B (`may_support_applicable`, ExpertAssessment and ComputationalExperiment refused) |
| Locality of source change | test C (`mlkem-deployed`, `synthetic-num` stale; `mldsa-deployed` untouched) |
| Historical preservation (byte-for-byte) | test D (`history[0]` re-encoded equal; three issuances kept) |
| Non-refutation on retirement | test C (stale issuance still holds `Inapplicable`) |
| Well-foundedness / no cycles | test E (`DependencyCycle`, `SelfDependency`, `UnknownClaim`) |
| Fail-closed | test F (missing `Prime` witness; `Opaque` present) |
| JSON round-trip | test G (`Issuance` Admissible + Inadmissible, `RevalidationReport`) |
| No upgrade through a change | test H (i) retraction → `Unresolved`; (iii) raised threshold re-checked → `Inadmissible` |

---

## 9. What this does and does not establish

**Does establish, within the represented numeric fragment:**

* An `Admissible` state means every numeric hypothesis of the antecedent was
  discharged by an exact checked computation, and at least one evidence item of a
  category permitted to support `Applicable` was cited. This is scoped to the
  represented numeric fragment only.
* Retiring a source marks exactly the claims whose current source snapshot cites
  it as `Stale`, and leaves every other claim untouched (asserted on specific
  claim ids and states).
* Earlier issuances are never overwritten; revalidation appends and preserves the
  full history byte-for-byte.
* Cyclic support and self-support are refused, so support is well founded.
* An `Unresolved` verdict, a missing `Pow2Le`/`Prime` witness, or a present
  `Opaque` hypothesis is never `Admissible`.

**Does not establish:**

* **No cryptographic security conclusion.** Nothing here shows that ML-KEM,
  ML-DSA or any scheme is secure, or that a bound holds for an unrepresented
  premise (family membership, `∀ message`, distributions, computational models).
* **A source change does not make the theorem false.** Retirement invalidates
  *admission/applicability* for claims that cited the changed source; it appends a
  `Stale` issuance and retains the last checked verdict. The logical theorem is
  untouched, and the report says so (`logical_theorem_unchanged = true`).
* **The evidence category is not verified.** The ledger checks the numeric
  antecedent; it does not open the cited derivation. The citation remains a named
  trust edge, exactly as `check` trusts the source `file:line` it was given.
* **The snapshot is not a file-content hash.** It records which `file:line`
  references the antecedent cited plus a content address over that set and the
  label. The module reads no files.

---

## 10. Obstructed or narrowed items

None. Every requested property was implemented and tested without weakening a
rule. In particular: a caller still cannot supply a verdict, an `Unresolved`
verdict cannot become `Admissible`, retirement never upgrades a state, and cycle
edges are refused rather than recorded.
