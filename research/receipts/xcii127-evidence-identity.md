# XCII.127 — evidence bound to the exact proposition and the exact program (T11.25.3, T11.25.4)

Scope: make range evidence carry the range condition's canonical proposition, route
initialisation, range and loop bound through one evidence record, and make
`SemanticContextId` identify the program rather than only a loop shape. Base commit
`be5cfdc` (`staging`). No HOL rebuild, no proof construction, no network.
`src/tools/emit.rs` was not touched; the ledger was not read or written.

## Resources

`free -g` before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          59          20           0          39          65
Swap:            125           6         119
```

Cap = min(12 GiB, 65/3 = 21.6 GiB) = **12 GiB**. Every build, test and clippy
invocation below ran through `tools/cap.sh`. Sample wrapper lines:

```
cap.sh: group=1604066 rc=0 sampled_group_peak_rss_kb=313468 max_process_vmhwm_kb=287256   # full cargo test
cap.sh: group=1607236 rc=0 sampled_group_peak_rss_kb=1966100 max_process_vmhwm_kb=999712   # clippy
```

One build at a time; no proof build; no HOL image was rebuilt.

## The unified evidence model (T11.25.3)

`src/tools/arith_derive.rs` now has one evidence record:

```rust
pub struct Evidence {
    obligation: ObligationId,          // stable id, derived from the typed statement
    proposition: PropositionDigest,    // SHA-256 of the canonical formal statement
    context: SemanticContextId,        // the program-bound semantic context
    discharge: Discharge,              // CheckedByKernel | PendingInProof
}

pub struct DischargedObligation { evidence: Evidence }  // the checked view
```

Fields are private; the only constructors are `Evidence::checked`,
`Evidence::from_checked_theorem`, `Evidence::pending_in_proof`, and the
`DischargedObligation` wrappers. Every constructor verifies the conclusion digest
and the context against the typed obligation.

The bridge from an obligation to the model is one trait:

```rust
pub trait PropositionSource {
    fn formal_proposition(&self) -> FormalProposition;
    fn obligation_id(&self) -> ObligationId;   // derived, never named
}
```

It is implemented for:

- `SummationObligation` (the five loop-bound obligations: monotone, bounded,
  advanced, no-wrap, terminates-at-bound);
- `RangeCondition` (the `lhs < B^exponent` proposition);
- `InitialisationObligation` (the preamble `c_0 = 0` proposition).

`ZeroCarryWitness` now holds an `Evidence` internally, so the initialisation
witness, range evidence (`RangeEvidence::checked` / `from_discharge`), and the
loop-bound witnesses (`DischargedObligation`) are the same model. Semantic
lifting and induction do not yet have a separate checked obligation; when they
do, they mint the same `Evidence` (`pending_in_proof` is already the pending half
used by the initialisation path).

### The range defect and its gate

Before this change, `RangeEvidence::checked(condition, verdict)` ignored the
verdict's conclusion. `RangeEvidence` is now:

```rust
pub struct RangeEvidence {
    condition: RangeCondition,
    discharge: Option<DischargedObligation>,
}
```

`RangeEvidence::checked(condition, verdict, context)` mints the discharge over the
condition's canonical proposition. `Transition::eliminate_overflow` then:

1. checks the positional weight;
2. re-checks the discharge's proposition digest and obligation id against the
   condition (`DefectRefusal::RangeEvidenceMismatch` otherwise);
3. only then drops the `B^w * q` term.

A checked theorem about any other proposition is refused with
`ObligationRefusal::PropositionMismatch`; a verdict checked in another context is
refused with `ContextMismatch`.

## The context fields (T11.25.4)

`SemanticContextId::of_bound(base_bits, bound, program)` binds the loop shape
(counter, direction, extent, block count, update offset) **and** a
`ProgramIdentity`:

```rust
pub struct ProgramIdentity {
    pub binary_digest: String,                 // binary/object SHA-256
    pub region_start: u64,                     // verification span start
    pub region_end: u64,                       // verification span end (exclusive)
    pub region_entry: u64,                     // verification entry
    pub entry_assumptions: Vec<String>,        // preconditions assumed at entry
    pub isa_model: String,                     // e.g. the decoder model id
    pub isa_version: String,                   // model version
    pub dependencies: Vec<String>,             // lemma/decode identities and digests
    pub state_mapping: Vec<(String, String)>,  // register/flag/memory roles
}
```

`ProgramIdentity::canonical()` sorts the set-like fields and the state mapping, so
two callers that insert the same data in a different order get the same context.
`SummationCertificate` carries `program` and exposes
`with_program(ProgramIdentity)`. The production path still uses
`ProgramIdentity::unknown()` until a caller supplies the binary digest; this is
explicit in the context string (`binary=unknown`) and is not treated as a real
program.

## The canonical formal statement

`PropositionDigest` is now computed from a canonical typed `FormalProposition`,
not from prose:

```text
ob.monotone.v1{counter=...,direction=up|down}
ob.bounded.v1{counter=...,blocks=...}
ob.advanced.v1{counter=...}
ob.no_wrap.v1{counter=...,width=...}
ob.terminates.v1{counter=...,extent=...}
ob.range.v1{lhs={[q](c0,c1,...);...},exponent=...}
ob.init_zero.v1{boundary=...,state=...}
```

The range left-hand side is reduced with `LinearEquation::canonical()` (a
`BTreeMap`, ordered by `Quantity`) and each `BasePoly` is serialized by its exact
coefficient list, so insertion order and prose cannot change the digest.
`FormalProposition::render()` is the descriptive sentence and is not hashed.

**What remains descriptive.** The schema-v1 statement is a canonical typed
serialization, not a HOL term. The five predicates have not been translated to
HOL and their formal semantics are not kernel-checked here. The human
`render()` text remains descriptive by design. The production summation path
still names `ProgramIdentity::unknown()`; `with_program` is the hook for a caller
that holds the binary digest and the other identity fields.

## Fail → pass assertions

The baseline was checked out in a throwaway worktree at `be5cfdc`
(`.bench/t1125-baseline`, removed after the run). Two assertions fail there:

```
running 2 tests
test an_unrelated_checked_verdict_must_not_discharge_a_range_condition ... FAILED
test the_semantic_context_must_name_the_program ... FAILED

---- an_unrelated_checked_verdict_must_not_discharge_a_range_condition stdout ----
thread '...' panicked at ...:
an unrelated checked verdict must not discharge the range condition

---- the_semantic_context_must_name_the_program stdout ----
thread '...' panicked at ...:
the context must bind the program, not only the loop shape: base=64;counter=X13;direction=up;extent=N;region=5

test result: FAILED. 0 passed; 2 failed; ...
```

The first failed because the baseline `RangeEvidence::checked` returned `Checked`
for any verdict. The second failed because the baseline context string has no
program field. The corresponding new tests pass:

```
test a_verdict_for_a_different_proposition_cannot_discharge_a_range_condition ... ok
test a_matching_verdict_discharges_the_range_condition ... ok
test one_evidence_model_is_used_for_range_and_initialisation ... ok
test two_different_binaries_with_the_same_bound_shape_have_different_contexts ... ok
test a_statement_digest_changes_when_the_formal_statement_changes_not_when_prose_changes ... ok
test a_context_mismatch_is_refused ... ok
```

The key assertions:

- `a_verdict_for_a_different_proposition_cannot_discharge_a_range_condition`
  builds a verdict for `lhs < B^(exponent+1)` and requires
  `RangeEvidence::checked` to return `PropositionMismatch`.
- `a_matching_verdict_discharges_the_range_condition` checks the discharge's
  proposition digest equals the condition's and its context equals the supplied
  context.
- `one_evidence_model_is_used_for_range_and_initialisation` constructs a range
  discharge and an initialisation discharge through the same
  `DischargedObligation::from_checked_verdict`.
- `two_different_binaries_with_the_same_bound_shape_have_different_contexts`
  changes only the binary digest (and separately the region entry and the state
  mapping) and requires a different `SemanticContextId`.
- `a_statement_digest_changes_when_the_formal_statement_changes_not_when_prose_changes`
  asserts the digest is the SHA-256 of the canonical statement, is not the
  SHA-256 of `render()`, and changes when the extent changes.
- `a_context_mismatch_is_refused` mints a verdict in context A and requires the
  same obligation in context B to be refused for both the loop-bound and range
  paths.

## Targeted suite

```
running 64 tests
...
test result: ok. 64 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## Non-regression

`cargo test --offline`, aggregated over all suites:

```
passed=1178 failed=0 ignored=7
```

Doc tests:

```
running 9 tests
test src/tools/arith_derive.rs - tools::arith_derive::Evidence (line 5214) - compile fail ... ok
test src/tools/arith_derive.rs - tools::arith_derive::ZeroCarryWitness (line 327) - compile fail ... ok
test src/tools/arith_derive.rs - tools::arith_derive::DischargedObligation (line 5366) - compile fail ... ok
test src/tools/arith_derive.rs - tools::arith_derive::InitialCarry (line 494) - compile fail ... ok
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.03s
```

`cargo clippy --offline --all-targets -- -D warnings`:

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.81s
cap.sh: group=1607236 rc=0 sampled_group_peak_rss_kb=1966100 max_process_vmhwm_kb=999712
```

The six anchors, re-hashed from the recorded anchor files
(`.bench/xcii123/anchors/`):

| anchor | task | bytes | SHA-256 |
|---|---|---:|---|
| `fec6d538…` | `arm.bignum_add` | 376129 | `fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5` |
| `74f29f03…` | `arm.bignum_sub` | 376644 | `74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9` |
| `04a6a56e…` | `x86.bignum_add` | 372319 | `04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479` |
| `674d3ed9…` | `x86.bignum_sub` | 376452 | `674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355` |
| `9e5fe2d5…` | `x86.bignum_add` (`BIGNUM_ADD_WINDOWS_CORRECT`) | 373177 | `9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc` |
| `035e1634…` | `x86.bignum_sub` (`BIGNUM_SUB_WINDOWS_CORRECT`) | 377206 | `035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc` |

`src/tools/emit.rs` is untouched, so the byte-identical emission tests pass in
the full suite. The ledger `research/axis-a/coverage-summary.json` still reads
`"official_accepted": 253` and was not modified. No proof ran; no evaluator ran.

## What remains

- **HOL translation of the canonical statements.** The schema-v1 records are
  typed and canonically ordered, but they are not yet HOL terms and the five
  predicates are not formally defined or checked.
- **Binding the real binary in production.** `with_program` exists, but the
  summation path defaults to `ProgramIdentity::unknown()`. A caller that holds
  the object digest, verification region, entry assumptions, ISA model,
  dependencies and state mapping must supply them.
- **Evidence for semantic lifting and induction.** The unified `Evidence`
  record is in place; those two kinds do not yet mint a checked obligation of
  their own.
