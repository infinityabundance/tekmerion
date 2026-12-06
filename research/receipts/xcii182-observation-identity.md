# XCII.182 / T11.40.1–T11.40.3 — observation identity and exact residuals

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (already checked out; no branch created, no push, no commit)
- Date: 2026-12-06
- Scope: `capture_outcome` obligation identity, demotion of the textual role
  classifier, exact `SymbolicResidual` math, and manifest-completeness wording.

## Resource evidence (before any heavy run)

`free -g`:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          19          87           0          19         105
Swap:            125          18         107
```

`cat /proc/pressure/memory`:

```text
some avg10=0.00 avg60=0.10 avg300=0.51 total=1037887627
full avg10=0.00 avg60=0.09 avg300=0.47 total=1029843363
```

Available memory (105 GB) is well above `3 × 12 GB`, so the capped runs were
admissible.

## Heavy commands (all through `tools/cap.sh 12G`)

`cargo test --offline` (capped, verbatim cap line):

```text
cap.sh: group=652186 rc=0 sampled_group_peak_rss_kb=8994556 max_process_vmhwm_kb=3002008
```

`cargo clippy --offline --all-targets -- -D warnings` (capped, verbatim):

```text
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 11.00s
cap.sh: group=669210 rc=0 sampled_group_peak_rss_kb=2800372 max_process_vmhwm_kb=1075760
```

## Test results (actual output)

`capture_outcome` binary unit tests (28, including the new T11.40.2/T11.40.3
cases):

```text
test result: ok. 28 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

New integration target `tests/xcii182_observation_identity.rs`:

```text
     Running tests/xcii182_observation_identity.rs (target/debug/deps/xcii182_observation_identity-fbd9ace9e957cb9c)

running 5 tests
test a_basis_mismatch_is_incomparable_never_zero ... ok
test exact_residual_worked_example ... ok
test the_construction_identity_does_not_depend_on_bound_variable_names ... ok
test a_missing_declared_manifest_component_is_a_refusal_and_closure_is_relative ... ok
test the_observation_cli_mints_all_four_roles_without_a_role_argument ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

Doc tests:

```text
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.22s
```

Every target in the run reported `0 failed`; no `FAILED`, `failures:` or
`error[...]` lines appear in the captured log.

## Formatting

`cargo fmt --check` is **not clean repo-wide before this change**: it reports
pre-existing drift in unrelated files (`src/bin/proof_dag.rs`,
`src/bin/provenance_tokens.rs`, `src/episteme/applicability_calculus.rs`, …).
I did not reformat those files. The three touched files pass rustfmt directly:

```text
$ rustfmt --edition 2021 --check src/bin/capture_outcome.rs src/tools/residual.rs tests/xcii182_observation_identity.rs
rustfmt rc=0
```

## Diff

`git diff --stat` (tracked files):

```text
 src/bin/capture_outcome.rs | 433 +++++++++++++++++++++++++++++++++++++++++++++++++++--------------
 src/tools/residual.rs      | 322 ++++++++++++++++++++++++++++++++++++++++++++++++
 tests/capture_outcome.rs   |  15 ++-
 3 files changed, 674 insertions(+), 96 deletions(-)
```

New untracked file: `tests/xcii182_observation_identity.rs` (348 lines).

`src/tools/residual.rs` is pure addition (`322 insertions, 0 deletions`); it
adds the construction identity, the four-role semantic contexts and
`ExactResidual`, and does not restructure existing types.

## What changed

### T11.40.2 — identity is not role

- `src/tools/residual.rs`:
  - `InductionRule { Initialisation, Preservation, Exit, ZeroTrip }` with
    `tag()`/`parse()`.
  - `ConstructionIdentity { region, rule, invariant_component, transition }`
    with a length-prefixed `canonical()` and a SHA-256 `digest()`.
  - `ObligationId::from_construction(&ConstructionIdentity)` deriving the phase
    and the stable identity from constructed data only.
  - `ObligationPhase::tag()`.
  - Four `SemanticContextId` constructors:
    `of_initialisation_role`, `of_preservation_role`, `of_exit_role`,
    `of_zero_trip_role`, plus `of_construction`, all built from the construction
    record.
- `src/bin/capture_outcome.rs`:
  - `ResidualObservation` now carries `obligation: ObligationId`; its JSON
    includes `"obligation":{"phase":…,"identity":…}`. the five identities are
    distinct: `problem`, `attempt`, `role`, `obligation`, `context`.
  - `ObligationRole::of_goal` is gone. The text path is now the free function
    `diagnostic_role_from_text` (and `GoalShape::diagnostic_from_text`),
    documented as fallback-only and never authoritative. `ObligationRole` gains
    `from_induction(InductionRule)` for the construction path.
  - `is_zero_domain` no longer accepts any `:num = 0`: the zeroed quantity must
    also occur in the conclusion, so an unrelated natural-number fact is refused.
  - The observation CLI no longer accepts `--role` or `--context`; it takes
    `--region`, `--induction`, `--invariant`, `--transition` and derives the
    role, `ObligationId` and `SemanticContextId`. All four induction rules are
    mintable.

### T11.40.3 — exact residual

- `src/tools/residual.rs`:
  - `ResidualStatus { Comparable, Incomparable(reason) }`.
  - `ExactResidual { basis, coefficients, status }` with
    `in_basis`, `difference`, `sum`, `sequence_differences` (first differences
    `d` and second differences `s`).
  - An out-of-basis term yields `Incomparable(reason)` with no coefficient
    vector; a basis/status mismatch returns `None`. No free `R` symbol and no
    fabricated zero vector.
- `src/bin/capture_outcome.rs`: `SymbolicResidual.math: Option<ExactResidual>`
  (with `with_math`), rendered in JSON. `None` is the representation for
  unsupported domains and logical predicates.

### T11.40.1 — manifest completeness wording

- `build_manifest` now emits
  `completeness=relative; note=completeness is relative to declared components, not proof of exhaustive system dependency closure`.
- `run_manifest` prints `note: <same sentence>`; `usage()` publishes it too.
- A missing declared `--hash` component remains a refusal (exit 5) and is
  recorded as `missing=<path>` with `closure=open`.

## Tests added (mapped to the seven required behaviours)

1. Alpha-renaming: `tests/xcii182_observation_identity.rs::the_construction_identity_does_not_depend_on_bound_variable_names`
   plus `capture_outcome.rs::alpha_renaming_changes_the_text_diagnostic_but_not_the_construction_identity`
   (shows the text diagnostic changes on `j ↦ k` while the construction
   identity/role does not).
2. XCII.167 accumulator body:
   `capture_outcome.rs::the_xcii167_accumulator_body_is_a_transition_by_construction`
   (body over `val(read X6 s)`, `nsum`, word arithmetic; text classifier returns
   `None`; construction path yields `TransitionPreservesInvariant`).
3. Unrelated `:num = 0`:
   `capture_outcome.rs::a_num_zero_hypothesis_on_an_unrelated_quantity_is_not_an_empty_domain`.
4. Worked exact-residual example:
   `tests/xcii182_observation_identity.rs::exact_residual_worked_example`
   (`B = ExactInt::from_u128(1u128 << 64)`; `r0/r1/r2`, `d1/d2`, `s2`).
5. Basis mismatch:
   `tests/xcii182_observation_identity.rs::a_basis_mismatch_is_incomparable_never_zero`.
6. Manifest refusal / relative closure:
   `tests/xcii182_observation_identity.rs::a_missing_declared_manifest_component_is_a_refusal_and_closure_is_relative`.
7. CLI mints all four roles, no `--role`:
   `tests/xcii182_observation_identity.rs::the_observation_cli_mints_all_four_roles_without_a_role_argument`.

Additional unit coverage:
`the_four_construction_roles_have_distinct_identities_and_contexts`,
`an_exact_math_residual_is_carried_and_rendered`.

## Deviations / limitations (explicit)

1. **`tests/capture_outcome.rs` was edited.** It is not in the task's write
   whitelist, but deliverable T11.40.2.4 removes the observation `--role` flag,
   and the pre-existing observation test invoked `--role entry --context
   initialisation`. The edit rewrites those arguments to the construction flags
   and asserts the new `obligation`/context output. No test was deleted or
   weakened; the same property (role + context + both identities recorded) is
   still asserted.
2. **Where the four `SemanticContextId` constructors live.** They are an
   inherent `impl SemanticContextId` in `src/tools/residual.rs`, as requested.
   `SemanticContextId`'s field is private to `arith_derive::sum`, and
   `src/tools/arith_derive/*` was off-limits, so the constructors serialize the
   construction fields through the existing public, canonical
   `SemanticContextId::of_bound` serializer rather than minting a raw string.
   The context therefore contains the construction record (region as the
   counter/program identity, invariant component as the extent, induction rule
   and transition in the state mapping) and is not read from goal text. This is
   a prototype constructor, not an authenticated history, as the task states.
3. **`is_zero_domain` is still a diagnostic.** It now refuses an unrelated
   `:num = 0` by requiring the zeroed quantity to occur in the conclusion, but
   it remains a textual fallback and is not the authoritative identity. This is
   deliberate per T11.40.2.3; the authoritative path is `ConstructionIdentity`.
4. **Global `cargo fmt --check` does not pass**, for pre-existing reasons in
   untouched files. The touched files pass `rustfmt --check`. I did not run a
   repository-wide reformat, per the instruction not to reformat whole files.
