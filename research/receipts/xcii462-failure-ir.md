# XCII.462 — first-class typed failure IR, failure graph, and negative-knowledge registry

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`, HEAD `9ae0b7ae3177518a8e9c17d5ca9ea9b0090fc393`.
- **Task:** T11.81.1, T11.81.2 and T11.81.3 only. The edits are left for
  orchestrator review; nothing was committed, pushed or tagged.
- **Status:** types and focused tests only. No discovery run, no proof, no kernel
  call, no coverage change, no production integration.

## 1. Boundary

This is an **exploration-plane** module. It is not integrated into DSFB (residual-directed discovery), the
emitter, the native verdict path, or any production API, and `native::check`
never calls it. Nothing in the module is a theorem, a certificate or a verdict.

New files:

| Path | Purpose |
|---|---|
| `src/tools/failure.rs` | `FailureEvent` / `FailureOutcome` IR, appended `Diagnosis` records, `FailureGraph`, `NegativeKnowledgeRegistry`. |
| `tests/failure_ir.rs` | Eight focused integration tests. |
| `research/receipts/xcii462-failure-ir.md` | This receipt. |

Changed existing file:

| Path | Change |
|---|---|
| `src/tools/mod.rs` | One line: `pub mod failure;`. |

No other module was edited. `TODO.md`, `README.md`, `CLAIMS.md`, proof/evidence/
frozen files, `Cargo.toml` and the existing residual/forensics modules were not
touched. No dependency was added.

## 2. What was implemented

### 2.1 Typed observations (T11.81.1)

- Identifiers are string newtypes: `FailureId`, `AttemptId`, `EventId`,
  `ObligationId`, `SemanticContextId`, `BackendId`, `ProofStateId`, `ResidualId`
  (opaque handle to an existing `residual::Residual`), `DiagnosisId`,
  `KnowledgeId`.
- `FailureOutcome` has the eight required variants: `Residual`,
  `MissingPremise`, `Counterexample` (with typed `WitnessValidation`),
  `RepresentationMismatch`, `UnsupportedSemantics`, `ResourceExhausted` (with
  typed `ResourceLimit` / `ResourceKind`), `BackendException`, `PolicyRefusal`.
- `FailureEvent` carries the required fields: id, attempt, parent event,
  obligation, semantic context, backend, before proof-state, outcome, operation,
  dependencies, cost, provenance, retention.
- Observations are immutable. A later reading is an appended `Diagnosis` with a
  relation (`Confirms`, `Corrects`, `Supersedes`) and an explicit `supersedes`
  target. `FailureLedger::diagnose` refuses an orphan correction and never edits
  the event.

### 2.2 Taxonomy decision

The brief's phrase list names fourteen objects. The module implements the first
thirteen as `FailureKind` causes:

`mathematical_residual`, `missing_premise`, `incorrect_invariant`,
`missing_range_bound`, `missing_witness`, `representation_mismatch`,
`semantic_gap`, `abstraction_gap`, `verified_counterexample`, `tactic_failure`,
`resource_exhaustion`, `implementation_defect`, `assurance_refusal`.

`regression` is **not** a cause: it is a temporal relation over attempts. It is
modelled by `FailureEdgeKind::RecursIn` together with `Supersedes` /
`InvalidatedBy`, so the cause taxonomy has thirteen classes. This is the
documented consolidation and is tested.

`FailureOutcome::classify` always returns evidence and a confidence. Its
honesty rules:

- `ResourceExhausted` classifies as `ResourceExhaustion`, with the caveat that it
  neither refutes nor confirms the proposition.
- A `Counterexample` is `VerifiedCounterexample` only when its validation names
  both a checker and a domain. `Unvalidated`, `Rejected`, or a checked label with
  no checker/domain classify as `MissingWitness`.
- A backend exception classifies as `ImplementationDefect`; unsupported
  semantics as `SemanticGap`; a policy refusal as `AssuranceRefusal`.

### 2.3 Failure graph (T11.81.2)

- `FailureEdgeKind` has all nine required relations.
- `FailureEdge` has `status: Hypothesis | Established` and evidence.
- `FailureGraph::add_edge` stores an edge exactly as given; it refuses a
  duplicate `(from, to, kind)` and never promotes a hypothesis.
- `FailureGraph::establish` is the explicit promotion path and requires
  evidence.
- `causes` reads established `CausedBy` edges only. `cluster` is undirected,
  sorted, and insertion-order independent. `cycle` reports a directed cycle
  deterministically; `topological_order` refuses one.

### 2.4 Negative knowledge (T11.81.3)

- `NegativeKnowledge` distinguishes `Authority::CertifiedImpossibility` from
  `Authority::EmpiricalStrategyFailure`.
- `may_exclude` is true only when the candidate is in the requested domain and a
  certified impossibility has an exactly matching domain. Domain matching is
  exact; no subsumption is inferred without a proved inclusion certificate.
- An empirical failure always returns `false` from `may_exclude` and contributes
  only `scheduling_weight`.
- `add` refuses a certified impossibility without evidence and an empirical
  failure with zero recorded attempts.

## 3. Environment

- `free -g` before the first test build:

```
               total        used        free      shared  buff/cache   available
Mem:             125         118           5           0           2           7
Swap:            125          98          26
```

- `free -g` at receipt time (after the runs):

```
               total        used        free      shared  buff/cache   available
Mem:             125         101          23           0           2          24
Swap:            125         124           0
```

- Disk `/mnt/1tb_kingston`: 85 GB free (94% used), above the 3 GB floor.
- Every run went through `tools/cap.sh 8G`. `cap.sh` caps one process via
  `RLIMIT_AS`; it does not cap the aggregate. The test-build group sample was
  10,573,416 KB and the largest observed per-process `VmHWM` was 3,889,724 KB.
  This is recorded plainly: available memory was 7 GB before the first run, below
  the 24 GB (3 × 8 GB) guideline, and the runs completed because they are
  compile/test jobs rather than HOL proof builds. No proof build was run.
- No network. No HOL invocation. No kernel call.

## 4. Commands and verbatim output

### 4.1 Library tests

```
$ tools/cap.sh 8G -- cargo test --offline --lib
```

Tail of the output:

```
test tools::emit::backend_tests::the_madd_query_declares_the_trimmed_code_span ... ok
test tools::emit::backend_tests::the_default_madd_answer_is_byte_identical_without_the_baseline_flag ... ok

test result: ok. 869 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.42s

cap.sh: group=2700190 rc=0 sampled_group_peak_rss_kb=2419988 max_process_vmhwm_kb=2440408
```

### 4.2 Focused failure-IR tests

```
$ tools/cap.sh 8G -- cargo test --offline --test failure_ir
```

Verbatim output:

This is the final run, after the clippy fix to `RetentionTier` (the first run
was 8/8 on the same tests and took 1m 35s to compile).

```
Compiling tekmerion v0.5.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `test` profile [optimized + debuginfo] target(s) in 40.20s
     Running tests/failure_ir.rs (target/debug/deps/failure_ir-1628f3f146df3139)

running 8 tests
test a_cluster_shares_a_checked_origin_independent_of_insertion_order ... ok
test a_corrected_diagnosis_preserves_the_original_observation ... ok
test a_directed_cycle_is_reported_and_topological_order_refused ... ok
test negative_knowledge_authority_split_is_enforced ... ok
test edges_are_hypotheses_until_independently_established ... ok
test the_cause_taxonomy_has_thirteen_documented_classes ... ok
test resource_exhaustion_and_invalid_certificates_are_not_false_theorems ... ok
test each_outcome_round_trips_and_classifies ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=2702962 rc=0 sampled_group_peak_rss_kb=5698260 max_process_vmhwm_kb=4041484
```

Formatting was checked without modification:

```
$ rustfmt --edition 2021 --check src/tools/failure.rs tests/failure_ir.rs
$ echo $?
0
```

### 4.3 Clippy

```
$ tools/cap.sh 8G -- cargo clippy --offline --lib -- -D warnings
```

The command exits 101. The first run also reported one issue in the new file
(`derivable_impls` on `RetentionTier`); that was fixed by deriving `Default` with
`#[default]` on `Occurrence`. The final run reports **only** five pre-existing
errors in files this task did not touch:

```
error: very complex type used. Consider factoring parts into `type` definitions
    --> src/tools/arith_derive/eliminate.rs:1564:52

error: very complex type used. Consider factoring parts into `type` definitions
    --> src/tools/arith_derive/eliminate.rs:1574:49

error: this block may be rewritten with the `?` operator
   --> src/tools/arith_derive/inner_addend.rs:314:12

error: using `contains()` instead of `iter().any()` is more efficient
   --> src/tools/arith_derive/pass_conservation.rs:164:44

error: called `Iterator::last` on a `DoubleEndedIterator`; this will needlessly iterate the entire iterator
   --> src/tools/arith_derive/sequential.rs:615:17

error: could not compile `tekmerion` (lib) due to 5 previous errors
cap.sh: group=2696213 rc=101 sampled_group_peak_rss_kb=1079664 max_process_vmhwm_kb=1052168
```

The five lints are `clippy::type_complexity` (twice), `clippy::question_mark`,
`clippy::manual_contains` and `clippy::double_ended_iterator_last`. They are
pre-existing and unrelated; they were not fixed.

To show that the new module contributes no other warning, the same command was
run with those five pre-existing lints allowed:

```
$ tools/cap.sh 8G -- cargo clippy --offline --lib -- -D warnings -A clippy::type_complexity -A clippy::question_mark -A clippy::manual_contains -A clippy::double_ended_iterator_last
```

```
Checking tekmerion v0.5.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 7.18s
cap.sh: group=2702176 rc=0 sampled_group_peak_rss_kb=1157756 max_process_vmhwm_kb=1109984
```

### 4.4 Working tree

```
$ git status --short
 M src/tools/mod.rs
?? research/receipts/xcii462-failure-ir.md
?? src/tools/failure.rs
?? tests/failure_ir.rs
```

```
$ git --no-pager diff --stat
 src/tools/mod.rs | 1 +
 1 file changed, 1 insertion(+)
```

## 5. Test coverage mapped to the acceptance lines

| Requirement | Test |
|---|---|
| One event for every `FailureOutcome`, JSON round-trip, classified with evidence/confidence | `each_outcome_round_trips_and_classifies` |
| Thirteen documented cause classes; `regression` is a relation | `the_cause_taxonomy_has_thirteen_documented_classes` |
| A corrected diagnosis preserves the original observation and refuses an orphan correction | `a_corrected_diagnosis_preserves_the_original_observation` |
| Edges stay hypotheses until established; `add_edge` does not promote; `causes` ignores hypotheses | `edges_are_hypotheses_until_independently_established` |
| A cluster shares a checked mathematical origin, independent of insertion order; `causes` is established-only | `a_cluster_shares_a_checked_origin_independent_of_insertion_order` |
| A directed cycle is reported and `topological_order` refuses it | `a_directed_cycle_is_reported_and_topological_order_refused` |
| Certified impossibility excludes in its domain; a thrice-failed tactic only schedules; domain mismatch does not exclude | `negative_knowledge_authority_split_is_enforced` |
| Resource exhaustion and an invalid/rejected certificate are not false theorems | `resource_exhaustion_and_invalid_certificates_are_not_false_theorems` |

## 6. What is not claimed

- No theorem was proved. No kernel, HOL Light, solver or checker was invoked.
- No discovery run was performed; the tests use synthetic typed facts.
- No coverage row was added or changed. The committed `256 / 898` figure is not
  touched by this work.
- No DSFB, emitter, verdict, proof-object or other production path was changed.
- The failure graph and negative-knowledge registry are not wired into
  scheduling; T11.81.4 and later items were not started.
- The five clippy failures listed in §4.3 remain; they are in untouched
  `arith_derive` files and are reported, not fixed.
