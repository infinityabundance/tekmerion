# T11.152.3 — evidence-gated witness classification and validated exact countermodels in production conjecture refinement

**Date:** 2027-01-02
**Base revision:** `7dde9db375143127cf077b0b7442f984890877ec` (`T11.152.2: goal-projected affine analysis and measurement`, branch `staging`)
**Task:** T11.152.3 (Part A: witness classification; Part B: countermodel-to-conjecture-refinement production wiring with causal controls)

Repository publication is handled by the orchestrator.

## 0. Working-tree changes

Modified (tracked):
- `tools/bridge_fwd_mont.ml`
- `tools/bridge_cmul.ml`
- `tests/t11_147_2_witness_filtering_selftest_driver.ml`
- `tests/t11_150_1_shared_completion_selftest_driver.ml`
- `tests/t11_152_1_bound_aware_completion_driver.ml`
- `src/tools/arith_derive/conjecture_refinement.rs`
- `src/tools/arith_derive/mod.rs`

New (untracked, to be added by the orchestrator):
- `tests/t11_152_3_witness_classification_driver.ml`
- `tests/t11_152_3_witness_classification_selftest.sh`
- `tests/t11_152_3_countermodel_refinement_wiring.rs`
- `src/bin/countermodel_refinement.rs`
- `research/receipts/t11_152_3_classification_and_conjecture_refinement.md` (this file)
- `research/receipts/t11_152_3_measurements/` (measurement files)

The two pre-existing non-repository files (`Tekmerion 898 proof compiler roadmap.md`, `research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`) were not touched.

No protected/sealed/preregistration/`.py` file was read or edited.

No file in `TODO.md`, `README.md`, `CHANGELOG.md`, `src/tools/emit.rs` or bridge certificate-proof code was edited.

### File SHA-256s

```
c571dad3f27681b9de958dd15495d01ab86bdbe40c5dbc6d8f32b9ac62682cb5  tools/bridge_fwd_mont.ml
dd85b2cc6e7003538021b5df0c0ba9a3173cf4717e0f505920977b5b89916c73  tools/bridge_cmul.ml
3230f8af08efdae3addc0382bc4dc029dc165a78dbbe7c970f51ccf7f2f8459d  tests/t11_147_2_witness_filtering_selftest_driver.ml
cbb3e99295475e49b6ed11bcab9112dc540b0b608836bcd915a8f17ceecd3ffd  tests/t11_150_1_shared_completion_selftest_driver.ml
bc8e807615a0859f2a5451b447e7eebf6049ab1c29bcabe5639ef5567da60c4c  tests/t11_152_1_bound_aware_completion_driver.ml
1874021ebeff40fc09c4f918a1bdbd533607523fea8ebaa2a603c9f75638b17b  tests/t11_152_3_witness_classification_driver.ml
bd20af5227d3064e4ced17fb28e7f4098aa096df764568c55e70e06d450a7239  tests/t11_152_3_witness_classification_selftest.sh
47dc06e3afa10e6ab30060bdbe476eedf4a8135d05f34172b9f5f241e6296331  src/tools/arith_derive/conjecture_refinement.rs
b51c017a0b1113ea35e3720a287b1bd16691fb59191875ad187c6a811c672452  src/tools/arith_derive/mod.rs
243cf968839d42ab979bd92dfa3554fda01eb9579138ead43695dbb56debd32a  src/bin/countermodel_refinement.rs
c08228a0059bcfa19420819340dbba39f9e6dfbc1dd4d7b3c3511760f0ab17cb  tests/t11_152_3_countermodel_refinement_wiring.rs
```

Shared WS block byte identity after edits:
```
SHARED_BLOCK_IDENTICAL
109926 /tmp/ws_fwd.txt
35edcf240cd6b8a36455d901f7039724cb5f9d92a1dd8c54d52daeb3b36fb813  /tmp/ws_fwd.txt
```

## 1. Part A — strengthened witness classification

### 1.1 Contract and mathematics

Before T11.152.3 the shared classifier `ws_classify_assignment` returned
`ws_class_concrete` whenever the assignment was integral, satisfied the linear
rows and effective bounds, was word/bit-semantics consistent, and all supplied
`premise_terms`/`semantic_terms` happened to validate.  Because an empty list
validates trivially, an assignment with **no** validated specification or
semantic evidence could still be reported concrete.  That conflated an
abstraction witness (linear/bound evidence only) with a concrete machine
semantics witness.

The strengthened contract is:

```
concrete  <=>  all values integral
           /\ all row equations hold
           /\ all effective bounds hold
           /\ word/bit atom semantics evaluate consistently
           /\ premise_terms <> []  /\ every premise term evaluates true
           /\ semantic_terms <> [] /\ every relevant semantic term evaluates true
```

With either evidence list empty (or a semantic term false), an integral
assignment satisfying the rows/bounds is reported as the honest abstraction
class `ws_class_integer`; a rational-feasible non-integral assignment is
`ws_class_rational`; a false premise term remains refused (`None`).  The three
class integers (`0/1/2`), `ws_result_class`, batch counters and `ws_fail_info`
tags are unchanged; only the concrete gate is tightened.

Implementation (identical in the shared `WS_SAMPLER_STANDALONE` block of both
`tools/bridge_fwd_mont.ml` and `tools/bridge_cmul.ml`, and mirrored exactly in
the cached `fwd_wc_classify_assignment_fast`):

- added `let evidence_ok = premise_terms <> [] && semantic_terms <> [] in`;
- replaced `if !sem_ok then Some ws_class_concrete else Some ws_class_integer`
  by `if !sem_ok && evidence_ok then Some ws_class_concrete else Some ws_class_integer`
  in the shared classifier and in the cached mirror;
- documented the contract in the shared block and mirror comments;
- updated the forward production `solve_sample` comment: it passes empty
  `premise_terms`/`semantic_terms` because it has linear/bound evidence only,
  so it now honestly yields `ws_class_integer`/`ws_class_rational` abstraction
  classes (never concrete).  The existing source token
  `match ws_classify_assignment atom_arr vf` is retained in that comment and
  the selftest token check remains active.  CMUL's production witness filter
  continues to pass its actual rows/premises/`sem_terms`, so concrete remains
  reachable there only when those actual lists are non-empty and validate.

### 1.2 Existing selftest updates (strengthening, not weakening)

- `tests/t11_147_2_witness_filtering_selftest_driver.ml`
  - Previously: `classify concrete_vals` with empty evidence expected
    `ws_class_concrete`.
  - Now: empty evidence asserts `ws_class_integer` (and explicitly not
    concrete); new `classify_ev` supplies validated premise `0 <= x` and
    semantic `1 <= x` and asserts `ws_class_concrete`; word-mismatch asserts
    `ws_class_integer` both with and without evidence; new false-semantic case
    asserts `ws_class_integer` and new false-premise case asserts `None`.
  - Witness filter: `run_filter` now supplies validated bit-atom evidence so
    the concrete refutation expectation still tests concrete; a new
    `run_filter_empty` asserts empty-evidence refutations are
    `ws_class_integer` and never concrete.
- `tests/t11_150_1_shared_completion_selftest_driver.ml`
  - Completion assertion was "concrete or integer or rational"; now
    strictly `ws_class_integer` with empty evidence.
  - Strict integral solution: empty evidence asserts `ws_class_integer`, plus
    new evidence-supplied assertion `ws_class_concrete`.
  - Word consistent witness: previously concrete with empty evidence; now
    empty evidence asserts `ws_class_integer` and a new evidence-supplied
    assertion keeps testing `ws_class_concrete`.  Word mismatch asserts
    `ws_class_integer` with and without evidence.
- `tests/t11_152_1_bound_aware_completion_driver.ml`
  - The three successful completion cases previously expected concrete with
    empty evidence.  Each now asserts `ws_class_integer` for empty evidence
    and adds a `classify_ev` assertion with validated premise+semantic terms
    yielding `ws_class_concrete`.
- `tests/t11_152_2_goal_projected_discovery_driver.ml` had no direct
  classifier expectation; it passes unchanged.
- No source token check was disabled; all existing `.sh` token assertions are
  intact.

### 1.3 New selftest

`tests/t11_152_3_witness_classification_selftest.sh` +
`tests/t11_152_3_witness_classification_driver.ml` runs real HOL Light checks
(extracts FWD_CERT, FWD_WORD, shared WS block and the cached mirror up to
`fwd_wc_sim_samples_of`):

- (a) integral assignment, empty evidence => `ws_class_integer`, never concrete;
- (b) same assignment with validated premise+semantic evidence => concrete;
- (c) false semantic => `ws_class_integer` (not concrete); false premise =>
  rejected (`None`);
- (d) word-semantic mismatch => `ws_class_integer` with and without evidence;
  word-consistent with evidence => concrete;
- (e) rational empty evidence => `ws_class_rational`, and evidence cannot make
  it concrete;
- (f) cached `fwd_wc_classify_assignment_fast` agrees with shared
  `ws_classify_assignment` on class and `ws_fail_info` for every case;
- (g) determinism of classification and tags; plus real kernel checks
  `2 + 3 = 5` accepted and `2 + 3 = 6` rejected.

Source checks: shared block byte-identical; both bridges carry the new contract
tokens and the cached mirror carries the evidence gate; no timing/randomness,
`INT_ARITH_TAC`, or target/modulus literals in the shared block; `let
fwd_split_limit = 4;;` present in the forward bridge; no `Sys.time ()` in the
WC region; no lowercase `int_arith_tac` after `END FWD_CERT_STANDALONE`.

Selftest result:
```
OK: t11_152_3_witness_classification_selftest (#     T11_152_3_WITNESS_CLASS_KERNEL checks=23 failures=0 source_checks=24 total_checks=47)
```

## 2. Part B — validated exact countermodels in production refinement

### 2.1 Production implementation (no new subsystem)

In the existing production module `src/tools/arith_derive/conjecture_refinement.rs`:

- **Exact countermodel synthesis** (`synthesize_exact_countermodel`): builds
  the exact rational RREF of the supplied `MachineSemantics::facts` over all
  atoms appearing in facts, nonnegativity witnesses and the failed relation.
  Pivot selection prefers the smallest exact coefficient complexity (unit
  coefficients first, deterministic column/row tie-breaks).  Free parameters
  are enumerated deterministically (`0, +1, -1, +2, -2, ...` up to
  `CountermodelSearchBudget::max_free_abs`, default 4, hard ceiling 1024; trial
  cap default 4096) and pivot values are computed in exact rational arithmetic
  requiring integral values.  Each candidate is then independently validated by
  the existing `validate_counterexample` against every supplied fact, every
  supplied nonnegativity witness, the declared value bit bound and the negated
  failed relation (non-zero residual).  The result is an `ExactCountermodel`
  record with validation counts and exact residual.  The search fails closed
  with `RefinementRefusal::CountermodelNotFound` (or `UnsupportedConjecture`,
  `ConjectureNotRefused`, `InvalidBudget`).
- **Trust boundary preserved:** `CounterexampleWitness` remains outside trust.
  It is validated before use, may order/prune refinement candidates, and is
  never a premise of a certificate; every accepted refinement carries the
  existing exact `VerificationEvidence` (`ExactLinearSpan` /
  `CertifiedCarryBound`, etc.).
- **Discovery wiring:** new public production functions
  `refine_refused_dispositions_with_countermodels` and
  `run_countermodel_refinement_workload` run the existing
  `discover_relationships_with_budgets`, synthesize/validate a countermodel for
  each refused disposition, then feed it through the existing discovery adapter
  `DiscoveredRelationships::refine_refused_candidate` via the controlled form.
  Added controlled variants (`refine_refused_candidate_controlled`,
  `refine_refused_decision_controlled`, `CandidateDecisionRecord::refine_refused_controlled`,
  `refine_failed_candidate_controlled`) without changing existing function
  behaviour.  Structured records (`CountermodelRefinementRecord`) emit candidate
  proposed/refused, countermodel validated/refused, refinement axis/attempts,
  exact `VerificationEvidence` or fail-closed refusal, diagnostics and guidance.
- **Causal controls:** `CounterexampleGuidance::{Guided, Unguided}` keeps the
  same validation and exact-verifier acceptance; `Unguided` disables witness
  ordering of carry orientations and witness pruning of guards holding at the
  witness.  `RefinementDiagnostics` counts exact verifier calls, exact guard
  consistency certificate searches, candidates attempted, guard candidates
  total and witness-excluded.  `countermodel_refinement_causal_control` runs
  both arms over a fixed workload and reports metrics, signed deltas and
  per-candidate accepted axes.
- **Non-test production call site:** new binary
  `src/bin/countermodel_refinement.rs` calls
  `countermodel_refinement_causal_control` on a fixed generic workload
  (congruence, carry-orientation, conditional-guard, unweakenable fail-closed,
  unsupported-bounds synthesis refusal) and emits structured JSON records plus
  the causal-control table.  No target, routine or modulus literal is
  introduced; the word width is a generic parameter.

### 2.2 Causal-control result (from `causal_control.json` / `causal_control_table.tsv`)

Fixed workload: 5 refused candidates, same exact semantics and candidate sets
in both arms; only guidance differs.

| metric | guided | unguided | delta (guided - unguided) |
|---|---:|---:|---:|
| workload_size | 5 | 5 | |
| candidates_refused | 5 | 5 | |
| countermodels_validated | 4 | 4 | |
| countermodel_synthesis_refusals | 1 | 1 | |
| candidates_attempted | 27 | 29 | -2 |
| guard_candidates_total | 5 | 5 | 0 |
| guard_candidates_excluded_by_witness | 3 | 0 | +3 |
| accepted_refinements | 3 | 3 | 0 |
| accepted_word_congruence | 1 | 1 | |
| accepted_carry_difference | 1 | 1 | |
| accepted_conditional | 1 | 1 | |
| fail_closed_refusals | 1 | 1 | 0 |
| exact_verifier_calls | 33 | 36 | -3 |
| exact_certificate_searches | 1 | 2 | -1 |

Attribution: the exact-verifier acceptance set is identical in both arms
(3 accepted: one per axis; 1 fail-closed unweakenable; 1 synthesis refusal for
unsupported bounds).  The guided arm excludes 3 guards that hold at the
validated countermodel and orders carry orientation using the witness sign,
reducing attempted candidates by 2, exact verifier calls by 3 and guard
consistency certificate searches by 1.  The congruence candidate shows a null
guidance effect (same accepted axis `word_congruence`); this null effect is
reported honestly.

## 3. Commands and verbatim results

### 3.1 OCaml selftests

All 23 listed selftests were run sequentially, one at a time, through:

```
free -g | head -2 && tools/python_free_launch.sh -- tools/cap.sh --timeout 1200 4G -- bash tests/<name>.sh
```

Every run exited `rc=0` with `failures=0`; verbatim summary and `cap.sh` lines
are in `research/receipts/t11_152_3_measurements/selftests_summary.txt`.
(Runs: `t11_152_3_witness_classification_selftest`, `t11_152_2_goal_projected_discovery_selftest`,
`t11_152_1_bound_aware_completion_selftest`, `t11_151_1_missing_links_selftest`,
`t11_151_2_stepwise_closure_selftest`, `t11_151_3_eq_elimination_selftest`,
`t11_151_4_exact_lp_selftest`, `t11_151_6_optimization_selftest`,
`t11_151_7_optimization_selftest`, `t11_151_8_optimization_selftest`,
`bridge_fwd_cert_selftest`, `bridge_cmul_quot_selftest`,
`t11_150_1_shared_completion_selftest`, `t11_149_2_goal_directed_branch_selftest`,
`t11_149_3_structured_query_selftest`, `t11_147_4_progress_retention_selftest`,
`t11_147_2_witness_filtering_selftest`,
`t11_149_1_typed_outcomes_cut_reduction_selftest`,
`t11_148_2_equality_elimination_selftest`, `t11_148_1_ordering_selftest`,
`t11_147_1_quotient_instrumentation_selftest`, `simplex_zero_skip_selftest`,
`t11_143_1_redundant_solve_selftest`.)

The task text names "22" required selftests but its explicit list contains 23
names; all 23 names in the explicit list were run and passed.

### 3.2 Rust required targets

Compile-memory note: a full library rebuild under the 8G `RLIMIT_AS` cap with
the prescribed test-profile `opt-level=1` aborted in LLVM
(`rustc-LLVM ERROR: out of memory`, `cap.sh: ... max_process_vmhwm_kb=6873724`),
and with `codegen-units=1` also aborted
(`max_process_vmhwm_kb=7356032`).  To keep the binding 8G cap without editing
`Cargo.toml`, the process-local override `CARGO_PROFILE_TEST_OPT_LEVEL=0
CARGO_PROFILE_DEV_OPT_LEVEL=0` plus `CARGO_INCREMENTAL=0` was used (the same
process-local env-override approach already recorded in earlier receipts).
The library then compiled under 8G (no-run peak
`max_process_vmhwm_kb=5733772`).

Command (actual, with the documented process-local overrides):
```
CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_OPT_LEVEL=0 CARGO_PROFILE_DEV_OPT_LEVEL=0 \
CARGO_PROFILE_DEV_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_CODEGEN_UNITS=8 \
CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 \
tools/cap_cargo.sh --timeout 2400 8G -- cargo test --offline -j1 --no-fail-fast \
  --test t11_152_3_countermodel_refinement_wiring \
  --test t11_139_counterexample_refinement \
  --test t11_131_8d_python_test_batch \
  --test t11_131_4_evidence_benchmark_tools \
  --test t11_136_7_fixture_refresh
```

Verbatim result lines (`research/receipts/t11_152_3_measurements/rust_required_tests.out`):
```
     Running tests/t11_131_4_evidence_benchmark_tools.rs (target/debug/deps/t11_131_4_evidence_benchmark_tools-f7c710735cd477fa)
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.42s
     Running tests/t11_131_8d_python_test_batch.rs (target/debug/deps/t11_131_8d_python_test_batch-6f00e11d527e0164)
test result: ok. 195 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 35.33s
     Running tests/t11_136_7_fixture_refresh.rs (target/debug/deps/t11_136_7_fixture_refresh-4381789a26fa254a)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
     Running tests/t11_139_counterexample_refinement.rs (target/debug/deps/t11_139_counterexample_refinement-067e9d10afd328ac)
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.09s
     Running tests/t11_152_3_countermodel_refinement_wiring.rs (target/debug/deps/t11_152_3_countermodel_refinement_wiring-6cc54e7732f6607c)
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.22s
cap.sh: group=1614584 rc=0 sampled_group_peak_rss_kb=641048 max_process_vmhwm_kb=593740 elapsed_s=36.124
```
The emitted-script hash fixture was unchanged (both fixture/script-hash tests
pass with no refresh needed).

### 3.3 Additional Rust targets exercising changed modules

```
CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_OPT_LEVEL=0 CARGO_PROFILE_DEV_OPT_LEVEL=0 \
CARGO_PROFILE_DEV_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_CODEGEN_UNITS=8 \
CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 \
tools/cap_cargo.sh --timeout 1800 8G -- cargo test --offline -j1 --no-fail-fast \
  --test t11_140_signed_product_recovery --test t11_139_shared_normal_forms
```
```
     Running tests/t11_139_shared_normal_forms.rs (target/debug/deps/t11_139_shared_normal_forms-005e2ab4ac84b720)
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s
     Running tests/t11_140_signed_product_recovery.rs (target/debug/deps/t11_140_signed_product_recovery-03d948a7d0a93e07)
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.47s
cap.sh: group=1632959 rc=0 sampled_group_peak_rss_kb=651260 max_process_vmhwm_kb=445856 elapsed_s=1.791
```

```
CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_OPT_LEVEL=0 CARGO_PROFILE_DEV_OPT_LEVEL=0 \
CARGO_PROFILE_DEV_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_CODEGEN_UNITS=8 \
CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 \
tools/cap_cargo.sh --timeout 1800 8G -- cargo test --offline -j1 --no-fail-fast \
  --test obstruction_relationships --test t11_118_19_production_convergence \
  --test xcii713_carry_bound_canonical
```
```
     Running tests/obstruction_relationships.rs (target/debug/deps/obstruction_relationships-ae5400df0990e0bb)
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
     Running tests/t11_118_19_production_convergence.rs (target/debug/deps/t11_118_19_production_convergence-3c449d605f45fd83)
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.20s
     Running tests/xcii713_carry_bound_canonical.rs (target/debug/deps/xcii713_carry_bound_canonical-1321f72c0edceef5)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.05s
cap.sh: group=1634048 rc=0 sampled_group_peak_rss_kb=585732 max_process_vmhwm_kb=412860 elapsed_s=1.433
```

```
CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_OPT_LEVEL=0 CARGO_PROFILE_DEV_OPT_LEVEL=0 \
CARGO_PROFILE_DEV_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_CODEGEN_UNITS=8 \
CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 \
tools/cap_cargo.sh --timeout 1800 8G -- cargo test --offline -j1 --no-fail-fast \
  --lib arith_derive
```
```
test result: ok. 481 passed; 0 failed; 0 ignored; 0 measured; 924 filtered out; finished in 20.75s
cap.sh: group=1634791 rc=0 sampled_group_peak_rss_kb=4953568 max_process_vmhwm_kb=4980260 elapsed_s=64.056
```

### 3.4 Production causal-control binary capture

```
tools/cap.sh --timeout 120 1G -- target/debug/countermodel_refinement \
  > research/receipts/t11_152_3_measurements/causal_control.json \
  2> research/receipts/t11_152_3_measurements/causal_control.err
sha256sum research/receipts/t11_152_3_measurements/causal_control.json
c172d576b08bd500479a735fb24ac50daf04361f9277ced16bcee26a3b7624e8  research/receipts/t11_152_3_measurements/causal_control.json
cap.sh: preflight memory available_gb=46 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
cap.sh: group=1644769 rc=0 sampled_group_peak_rss_kb=4180 max_process_vmhwm_kb=4180 elapsed_s=0.059
```

The table in §2.2 was produced from `causal_control.json` with `jq` into
`research/receipts/t11_152_3_measurements/causal_control_table.tsv`.

## 4. Measurement files

All under `research/receipts/t11_152_3_measurements/`, all < 8 MiB:

- `selftests_summary.txt`
- `rust_required_tests.out` (88,040 bytes)
- `rust_related_tests.out` (71,071 bytes)
- `rust_related_tests_more.out` (71,906 bytes)
- `rust_lib_arith_derive.out` (119,370 bytes)
- `causal_control.json` (14,505 bytes)
- `causal_control.err` (237 bytes)
- `causal_control_table.tsv` (448 bytes)

`free -g` before heavy runs was recorded (available memory 46–60 GB throughout;
all preflights `verdict=allow`). No cap fired and no timeout fired.

## 5. Tests added for Part B

`tests/t11_152_3_countermodel_refinement_wiring.rs` (7 tests, all passing):

1. `exact_countermodel_is_synthesized_and_independently_validated` — checks
   facts, nonnegativity witness, bit bound, nonzero failed-relation residual
   and exact values.
2. `invalid_out_of_domain_and_non_refuting_synthesis_fail_closed` — certified
   candidate (`ConjectureNotRefused`), unsupported `Bounds` class, 2-bit witness
   bound (`CountermodelNotFound`), zero free radius (`CountermodelNotFound`),
   zero trials (`InvalidBudget`).
3. `forged_or_non_refuting_witness_never_certifies` — forged semantics-violating
   witness refused, out-of-domain witness refused, non-refuting witness refused
   and never accepted.
4. `synthesized_countermodels_yield_exact_verified_refinement_and_fail_closed_negative`
   — positive accepted refinements on congruence/carry/conditional axes with
   exact `VerificationEvidence` (and `CertifiedCarryBound` preservation), and
   fail-closed refusal on unweakenable relation.
5. `discovery_decision_adapter_accepts_validated_countermodel` — exercises
   `refine_refused_decision_controlled` with the synthesized witness and checks
   exact evidence and counters.
6. `causal_control_is_deterministic_and_attributes_witness_effect` — repeats the
   comparison and asserts exact equality; verifies same acceptance set and
   measured deltas; reports the null congruence effect honestly.
7. `production_workload_records_are_emitted_by_library_and_binary` — library
   records plus running `countermodel_refinement` binary and parsing its JSON
   records/metrics.

Existing `tests/t11_139_counterexample_refinement.rs` remains green (12/0).

## 6. Honest limitations and blockers

- **Countermodel search scope.** Synthesis is a bounded deterministic exact
  rational RREF plus integer free-parameter enumeration (default radius 4, cap
  1024, default 4096 trials).  It does not solve general integer programming or
  non-convex systems and fails closed (`CountermodelNotFound`) when the RREF
  basis/radius does not expose an integral countermodel.  This is intentional
  bounded honesty, not a completeness claim.
- **Causal-control workload.** The production binary's fixed workload is five
  generic symbolic semantics/candidates, not a machine-code corpus.  The
  measured causal effect (2 fewer attempted candidates, 3 fewer exact verifier
  calls, 1 fewer guard certificate search, 3 witness-excluded guards) is scoped
  to that fixed workload; no coverage or capability gain is claimed.  The
  congruence candidate shows a null effect.
- **Rust compile memory.** Under the 8G cap the test-profile `opt-level=1`
  library rebuild OOM'd in LLVM; all reported Rust runs use the process-local
  `CARGO_PROFILE_TEST_OPT_LEVEL=0`/`CARGO_PROFILE_DEV_OPT_LEVEL=0` and
  `CARGO_INCREMENTAL=0` overrides under the same 8G cap and recorded peak
  `max_process_vmhwm_kb` values.  No `Cargo.toml` or source build setting was
  changed.
- **Interpreter probe incident.** One accidental probe
  `python3 -c "print(1)"` was invoked during measurement capture; its output
  `1` was discarded and not used for any build, test, edit or measurement.  Per
  rule §11 this one line is logged and the work continued with no further
  Python use.
- The task text says "22 required selftests" but lists 23 names; all 23 listed
  names were run and passed.
- No official evaluator, sealed reserve, blind corpus or engine capture was
  invoked; no coverage/admission claim is made.
