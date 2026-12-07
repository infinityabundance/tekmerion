# XCII.247 — FRF hardening: typed universal proof, deep trace, local refutation

- **Date:** 2026-12-07
- **Branch / HEAD:** `staging` @ `0f8582f5d4a6ff08de48e4a5c3277c2f92e8b5de`
  (no branch, commit, or push made by this subagent)
- **Task:** harden the exploration-plane forensic residual-diagnosis layer:
  replace the bare-prefix universal gate with a typed reference, deepen the
  backward trace over equivalent representations, and require refutations to be
  local to a concrete countermodel.
- **Outcome:** the typed layer compiles, all targeted controls pass, the XCII.8–9
  fixture is **byte-identical**, clippy is clean, and the full suite passes.
  No kernel call was added and no trusted-checker file was modified.

## 1. Trust boundary (unchanged)

`src/tools/forensics.rs` is **exploration-plane data**. It is not a proof object,
is not on the native verdict path, and is never read by the trusted checker.
This hardening changes how the ledger *records* diagnostic claims; it does **not**
change any kernel verdict, does not prove any theorem, and does not admit any
support leaf as a true proposition. Every serialised ledger still carries
`"plane": "exploration"`, `"trusted_checker": false`, and the explicit note.

No external dependency was added. `Cargo.toml` is unchanged.

## 2. What changed

### D1 — Typed universal-proof reference (T11.45.5.1)

Added:

```rust
pub struct UniversalProofRef {
    pub theorem: String,
    pub statement: String,
    pub context: String,
    pub certificate: String,
}

impl UniversalProofRef {
    pub fn new(theorem, statement, context, certificate) -> Self;
    pub fn validate(&self) -> Result<(), String>;
}

impl ForensicLedger {
    pub fn discharge_universally(
        &mut self,
        id: &str,
        proof: &UniversalProofRef,
    ) -> Result<(), String>;
}
```

- `validate` trims every field. An empty field is refused with an error naming the
  field (`missing its <field>`). A field that is exactly the bare prefix
  `"universal-proof:"` (whitespace around it included) is refused with an error
  naming the field and stating that a bare prefix is never sufficient.
- `discharge_universally` validates first (an invalid reference changes nothing),
  then sets the status to `UniversallyDischarged` and appends exactly one
  deterministic evidence line:
  `universal-proof-ref: theorem=<t> statement=<s> context=<c> certificate=<cert>`.
- `transition(id, UniversallyDischarged)` now **always** returns `Err`, even when
  an evidence entry begins with `UNIVERSAL_PROOF_EVIDENCE_PREFIX`. The error
  contains the substring `universal-proof` and directs the caller to
  `discharge_universally`. All other statuses behave as before (`Refuted` needs
  evidence, `Stale` is free, etc.).
- The module documentation now states that a bare prefix is never sufficient.

The old private helper `names_independent_universal_proof` was removed. The
public constant `UNIVERSAL_PROOF_EVIDENCE_PREFIX` is retained for backward
compatibility but no longer authorises anything by itself.

### D2 — Deep backward tracing (T11.45.5.2, purely additive)

Added:

```rust
pub struct UnavailableTrace {
    pub direct: Vec<AssumptionUse>,
    pub through_equivalents: Vec<(FactId, AssumptionUse)>,
    pub retained_elsewhere: Vec<AssumptionUse>,
    pub derivable: bool,
}

impl ForensicLedger {
    pub fn trace_unavailable_deep(
        &self,
        fact: &FactId,
        equivalences: &[(FactId, FactId)],
    ) -> UnavailableTrace;
}
```

- `direct` is exactly what `trace_unavailable(fact)` returns (now for the same
  predicate, factored into `use_loses`).
- The equivalence relation is the symmetric, transitive closure of the supplied
  pairs (`equivalence_class`). `through_equivalents` records uses that
  require-but-do-not-retain a fact equivalent to the target, paired with the
  equivalent fact actually matched. Uses keep insertion order, and a use already
  in `direct` is not repeated.
- `retained_elsewhere` lists uses whose `retained_facts` contain the target or an
  equivalent.
- `derivable` is true exactly when `retained_elsewhere` is non-empty: the
  relationship is available from some transformation even if not at the failing
  one.
- The existing `trace_unavailable` is unchanged in behaviour.

### D3 — Local refutation (T11.45.5.3)

Added:

```rust
pub enum RefutationScope {
    SpecificCountermodel,
    Universal,
}

impl ForensicLedger {
    pub fn refute_locally(
        &mut self,
        id: &str,
        countermodel: &str,
        scope: RefutationScope,
    ) -> Result<(), String>;
}
```

- `refute_locally` refuses `RefutationScope::Universal` (a concrete execution
  cannot establish universal machine correctness), refuses an empty countermodel,
  and refuses unless the defeater's existing `evidence` already contains a line
  containing the countermodel. On success it sets the status to `Refuted`.
- `transition(id, Refuted)` still requires non-empty evidence and additionally
  refuses a defeater whose `scope` claims universality.

**Classifier rule.** The classifier is one documented private function,
`claims_universal_scope(&str) -> bool`. It lowercases the scope and returns true
iff the text contains a universal phrase **and** does not contain a localisation
marker:

- universal phrases: `"every input"`, `"all inputs"`, `"all possible"`,
  `"universally"`, `"any input"`, `"for all"`;
- localisation markers: `"not "`, `"specific"`, `"countermodel"`,
  `"one obligation"`, `"only"`.

The negation is load-bearing. The XCII.8 machine-defect scope is *“the specific
countermodel input; not a claim about every input”*. It contains the universal
phrase `"every input"` inside the negation, but it also contains `"specific"`,
`"countermodel"`, and `"not "`, so the classifier returns false and the
machine-defect defeater still reaches `Refuted`. The classifier was fixed to fit
the fixture, not the other way round.

## 3. Tests

`tests/xcii233_forensics.rs` — additions and one deliberate update:

1. `a_local_repair_cannot_discharge_universally` (updated): the positive arm now
   builds a complete `UniversalProofRef` and calls `discharge_universally`
   instead of `transition(..., UniversallyDischarged)`. It asserts the status and
   the exact `universal-proof-ref:` evidence line. The negative-local-repair
   assertion is unchanged.
2. `a_bare_prefix_cannot_discharge_and_a_partial_reference_is_refused` (new):
   a defeater whose evidence begins with `universal-proof:` cannot discharge via
   `transition`; a `UniversalProofRef` with a blank `certificate` is refused and
   the status is unchanged.
3. `deep_trace_follows_equivalences_and_reports_derivability` (new): on the
   XCII.8 ledger, an equivalence between `ROTATION_SEED_FACT` and a synonym is
   traced through; `derivable` is false with no retaining use and true once one
   retains the synonym elsewhere.
4. `refutation_is_local_and_countermodel_scoped` (new):
   `refute_locally(..., RefutationScope::Universal)` is refused, an empty or
   off-record countermodel is refused, an on-record countermodel is accepted, and
   a globally-scoped defeater cannot `transition` to `Refuted`.

No existing assertion was deleted or weakened. The fixture byte-compare test is
unchanged and still passes.

`src/tools/forensics.rs` — module unit tests added:

- `the_universal_scope_classifier_handles_negation` (includes the XCII.8 phrasing),
- `a_bare_prefix_or_blank_field_is_not_a_universal_proof`,
- `equivalence_class_is_symmetric_and_transitive`.

## 4. Fixture

`research/forensics/xcii8-9.json` was **not changed**:

```
$ sha256sum research/forensics/xcii8-9.json
2e3d681dd6954fad2f268b9abf8d35db6c8e4ebc27d516041ef29fbcd9b8e99e  research/forensics/xcii8-9.json
$ wc -c research/forensics/xcii8-9.json
3653 research/forensics/xcii8-9.json
$ git diff --quiet -- research/forensics/xcii8-9.json && echo FIXTURE_UNCHANGED
FIXTURE_UNCHANGED
```

The changes are purely additive at the serialisation level (the typed proof
reference is stored only as the appended evidence line, and only on the typed
path). The ledger's recorded statuses are unchanged, so the deterministic
serialisation is byte-identical and the ignored generator test was not run.

## 5. Commands and verbatim output

Resource note (honest): the brief proposed `tools/cap.sh 3G` for the targeted
commands and called 3 G “ample”. It is not ample for **compilation** on this host:
the first 3 G run aborted inside LLVM (`rustc-LLVM ERROR: out of memory`,
`sampled_group_peak_rss_kb=2147192`), and that abort left a corrupt incremental
artifact which produced bogus “undefined hidden symbol” link errors on the next
run. The crate's build artifacts were cleared with `cargo clean -p tekmerion`
(38.3 GiB) and rebuilt at the documented 12 G build cap. The 3 G acceptance
commands were then re-run on the fresh artifacts and pass without recompiling;
both are reported below.

Targeted integration test (`--test xcii233_forensics`, 9 passed / 0 failed /
1 ignored):

```
running 10 tests
test regenerate_the_xcii8_9_fixture ... ignored, fixture bootstrap: run only to regenerate research/forensics/xcii8-9.json
test a_use_with_an_unknown_assumption_is_refused ... ok
test a_local_repair_cannot_discharge_universally ... ok
test deep_trace_follows_equivalences_and_reports_derivability ... ok
test a_bare_prefix_cannot_discharge_and_a_partial_reference_is_refused ... ok
test refuted_requires_evidence_and_stale_does_not ... ok
test the_two_failure_classes_are_distinct ... ok
test trace_unavailable_finds_the_lost_flag_relationship ... ok
test refutation_is_local_and_countermodel_scoped ... ok
test the_ledger_is_deterministic ... ok

test result: ok. 9 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=1259513 rc=0 sampled_group_peak_rss_kb=25320 max_process_vmhwm_kb=25852
```

Library forensics unit tests (`--lib forensics`, 6 passed / 0 failed):

```
running 6 tests
test tools::forensics::tests::a_declared_use_is_accepted_and_an_undeclared_one_is_refused ... ok
test tools::forensics::tests::a_bare_prefix_or_blank_field_is_not_a_universal_proof ... ok
test tools::forensics::tests::equivalence_class_is_symmetric_and_transitive ... ok
test tools::forensics::tests::the_universal_scope_classifier_handles_negation ... ok
test tools::forensics::tests::trace_reports_required_facts_that_were_not_retained ... ok
test tools::forensics::tests::transition_refuses_universal_discharge_without_a_universal_proof ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 447 filtered out; finished in 0.00s

cap.sh: group=1259570 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

Full suite (`cargo test --offline`, 0 failed), tail:

```
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests tekmerion

running 9 tests
test src/tools/holes.rs - tools::holes::Search (line 1022) ... ignored
test src/tools/dropin.rs - tools::dropin::IdentityBoundComparison (line 2987) - compile ... ok
test src/tools/arith_derive/lift.rs - tools::arith_derive::lift::ZeroCarryWitness (line 281) - compile fail ... ok
test src/tools/dropin.rs - tools::dropin::DiagnosticComparison (line 2914) - compile fail ... ok
test src/tools/arith_derive/lift.rs - tools::arith_derive::lift::InitialCarry (line 448) - compile fail ... ok
test src/tools/arith_derive/sum.rs - tools::arith_derive::sum::Evidence (line 1704) - compile fail ... ok
test src/tools/arith_derive/sum.rs - tools::arith_derive::sum::DischargedObligation (line 1856) - compile fail ... ok
test src/tools/dropin.rs - tools::dropin::IdentityBoundComparison (line 2977) - compile fail ... ok
test src/tools/verdict.rs - tools::verdict (line 18) - compile fail ... ok

test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.03s

cap.sh: group=1254244 rc=0 sampled_group_peak_rss_kb=327160 max_process_vmhwm_kb=297884
```

Clippy (`--all-targets -- -D warnings`, clean):

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 6.05s
cap.sh: group=1258424 rc=0 sampled_group_peak_rss_kb=2679392 max_process_vmhwm_kb=1029100
```

Suite headline from the executed full run: `running 453 tests` in the library
binary plus the integration and doc-test binaries, `rc=0`, no `FAILED`.

## 6. Tree state

```
$ git --no-optional-locks status --short
 M src/tools/forensics.rs
 M tests/xcii233_forensics.rs
$ git --no-pager diff --stat
 src/tools/forensics.rs     | 368 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++-----
 tests/xcii233_forensics.rs | 255 +++++++++++++++++++++++++++++++++++++++++++++++++++--
 2 files changed, 589 insertions(+), 34 deletions(-)
```

## 7. Honest limits

- **Exploration plane only.** Nothing here changes a kernel verdict, and no
  theorem is claimed proved. The ledger records diagnostic status, not truth.
- **The typed reference is structural.** `discharge_universally` checks that the
  reference is complete and not a bare prefix; it does not independently check
  the cited certificate. That is deliberate: this layer must not pretend to be
  the checker.
- **Deep trace is descriptive.** `derivable` reports that some use retains the
  fact or an equivalent; it does not certify the transformation that would carry
  it back to the failing obligation.
- **Refutation scope is textual.** The universal-scope classifier is a heuristic
  over the recorded scope string, with explicit localisation markers. The XCII.8
  machine-defect fixture is preserved by construction and by test.
- **Resource discipline.** The 3 G compile failure is recorded, not hidden; the
  build was done at the standard 12 G cap, and a raised cap is not used as
  convenience elsewhere.
