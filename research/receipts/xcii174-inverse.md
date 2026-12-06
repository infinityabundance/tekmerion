# XCII.174 — the inverse telescoper, Rust surface (T11.38.1–T11.38.3, T11.38.6)

**Status: the Rust surface of the inverse telescoper is implemented and the six
required tests pass. `D_T F = F(s') − F(s)` reuses `transition_difference`; the
inverse is treated as a set; correction by inversion refuses vacuously; and
decomposition discovery solves `Q = Σ_i λ_i E_i` over `Z[B]` with exact
coefficients. `DiscoveryOutcome` distinguishes `Candidate`, `Obstruction`,
`Unsupported` and `BudgetExhausted`. No HOL run is performed, no kernel verdict
is claimed, candidates are proposals, and T11.38.4/5/7/8/9/10 stay open. The
ledger is untouched at 253 and the six published anchors are byte-identical.**

Branch `staging`, base `9f0669d` (clean, pushed). One commit adds this receipt,
`src/tools/arith_derive/inverse.rs`, its registration in `mod.rs`, the test file
`tests/xcii174_inverse.rs`, and the `TODO.md` / `CHANGELOG.md` notes. No branch is
created. `src/tools/emit.rs`, the ledger/aggregates, `REPORT.md`, `.bench/**`,
evaluator/setup/objects, `xcii58-madd-shifts.md`, README and tags are untouched.
No `.o` is committed.

## 1. Resources (`AGENTS.md` §7a)

`free -g` before the first run (available **110 GB**, far above `3 × 12G`):

```
              total        used        free      shared  buff/cache   available
Mem:             125          14         106           0           5         110
Swap:            125          14         110
```

`/proc/pressure/memory` before the first run:

```
some avg10=0.00 avg60=0.00 avg300=0.16 total=1008608077
full avg10=0.00 avg60=0.00 avg300=0.16 total=1002313587
```

`free -g` after the last run (available **110 GB**):

```
              total        used        free      shared  buff/cache   available
Mem:             125          15         100           0          10         110
Swap:            125          15         110
```

`/proc/pressure/memory` after the last run:

```
some avg10=0.01 avg60=0.51 avg300=0.32 total=1010031372
full avg10=0.00 avg60=0.46 avg300=0.30 total=1003665722
```

Every compiling / test / clippy command ran through `tools/cap.sh`, one process
at a time (`--test-threads=1`). The cap was **12G** throughout, sized to the
legitimate task (`min(32G, available/3)` is ≈32G; the test build is the 12G
class). No cap fired.

Cap lines, verbatim:

```
cap.sh: group=161865 rc=0 sampled_group_peak_rss_kb=3881220 max_process_vmhwm_kb=2967352   # test build (--no-run)
cap.sh: group=166762 rc=0 sampled_group_peak_rss_kb=26324 max_process_vmhwm_kb=26324        # six tests
cap.sh: group=166843 rc=0 sampled_group_peak_rss_kb=2918056 max_process_vmhwm_kb=1019436    # clippy
cap.sh: group=167683 rc=0 sampled_group_peak_rss_kb=3892412 max_process_vmhwm_kb=1986992    # full suite (unlogged)
cap.sh: group=176750 rc=0 sampled_group_peak_rss_kb=220068 max_process_vmhwm_kb=194176     # live anchor emission
cap.sh: group=176851 rc=0 sampled_group_peak_rss_kb=287840 max_process_vmhwm_kb=264400     # full suite (logged)
cap.sh: group=180345 rc=0 sampled_group_peak_rss_kb=55436 max_process_vmhwm_kb=27768        # clippy (logged)
```

The first compile attempt failed on a borrow-check error (`borrow of moved value:
residual`, `rc=101`, below the 12G cap; allocation ≈1.0 GB). The error is a
source typo, not a cap event: `missing` is now computed before the residual is
moved. No cap was raised.

## 2. The operator and the inverse set (T11.38.1)

`src/tools/arith_derive/inverse.rs`:

* `literal_difference(transition, state) = transition_difference(state, transition)`
  is the literal `D_T F = F(s') − F(s)`, reusing the existing operator. It keeps
  both state versions; the test asserts `retains_state_versions()`.
* `defect(transition, candidate) -> ExactResidual` reduces `D_T F` modulo the
  transition: a one-state candidate is differenced first with
  `transition_difference`; a two-state candidate is reduced directly. The
  transition's declared outputs are the unit pivots of a `CertifiedFactSet`
  (`transition_facts`); a non-unit output is `Unsupported`.
* The inverse is a **set**: `D_T^{-1} g = { F : D_T F = g }`. Since `D_T` is
  linear, if `F0` solves it then every `F0 + h` with `h ∈ ker D_T` also solves it.
  The module documents that invariant discovery and inverse telescoping are the
  same kernel/image question, and that a solver returns one representative plus a
  certificate, never uniqueness.

## 3. Correction by inversion (T11.38.2)

Given `D_T F = r ≠ 0`, `ExactInverseTelescoper` computes each basis column
`D_T G_j` from the generator, solves `r = Σ_j λ_j D_T G_j` exactly over `Z[B]`,
forms `G = Σ_j λ_j G_j`, and returns `I = F − G`. `InverseCertificate` records
`target`, `potential`, `invariant`, exact `coefficients`, labels, and the residual
`D_T I`; `check` replays `I = F − G` from its own data and recomputes `D_T I = 0`.

Non-vacuity (`check_non_vacuous`):

* `G = F` (would give `I = 0`) is refused: `InverseRefusal::VacuousCorrection`;
* a used generator marked `constrained = false` (an unconstrained variable that
  merely encodes the residual) is refused:
  `InverseRefusal::UnconstrainedVariable`;
* a used generator marked `contributes = false` is refused:
  `InverseRefusal::NonContributingCorrection`.

The trait surface maps every refusal to `DiscoveryOutcome::Unsupported`;
`discover_detailed` exposes the typed refusal.

## 4. Decomposition discovery (T11.38.3)

The same `solve_exact_bounded` solves `M λ = q`, i.e. `Q = Σ_i λ_i E_i` over the
decoded local equations `LocalEquation`. Coefficients are exact `BasePoly` in the
limb base `B`; `div_exact_poly` refuses a non-exact division instead of rounding.
A solved decomposition yields `IntermediateRelation { label, equation,
coefficient }` and a `ProofObligation::decomposition` whose statement is the
replay `Q − Σ_i λ_i E_i` (zero).

## 5. The Rust surface (T11.38.6)

The trait and outcome are exactly as specified:

```rust
pub trait InverseTelescoper {
    fn discover(
        &self,
        transition: &SemanticTransition,
        target: &ArithmeticRelation,
        basis: &AdmissibleBasis,
        budget: &SearchBudget,
    ) -> DiscoveryOutcome;
}

pub enum DiscoveryOutcome {
    Candidate {
        potential: StateExpression,
        decomposition: Vec<IntermediateRelation>,
        obligations: Vec<ProofObligation>,
    },
    Obstruction {
        residual: ExactResidual,
        missing: Vec<SemanticDependency>,
    },
    Unsupported,
    BudgetExhausted,
}
```

`ExactInverseTelescoper` implements the trait. An `Obstruction` names the
residual and the missing `SemanticDependency` directions; it is a statement
about the supplied basis, never a claim that no basis exists. `BudgetExhausted`
is produced by the bounded solver when `max_steps` is reached before a
conclusion; `Unsupported` is produced by a non-vacuity or admissibility refusal.

## 6. The six tests (`tests/xcii174_inverse.rs`)

```
running 6 tests
test a_budget_exhaustion_is_distinct_from_unsupported ... ok
test a_correction_equal_to_the_invariant_is_rejected ... ok
test a_residual_outside_the_basis_is_an_obstruction_not_an_impossibility ...
     obstruction: B^2*c_k =                                    ok
test an_unconstrained_correction_variable_is_rejected ... ok
test the_carry_potential_is_discovered_by_inversion ...
     D_T F = `B^2*c_k = `
     discovered G = `(B^2)*c_k`
     I = `(1)*X@0 + (1)*Y@0 + (-1)*Z@1 + (-B^2)*c_k`           ok
test the_decomposition_coefficients_solve_the_target ...
     decomposition: 3*E0 + -B*E1                              ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

The discovered correction is **`G = B^2 * c_k`** against a basis that supplies
`c_k` with unit coefficient only — the assertion `the weighted potential
B^K*c_k was not supplied` passes. The corrected form is
`I = X + Y − Z − B^2*c_k`, and `D_T I = 0` both by direct recomputation and by
`InverseCertificate::check`.

What each test establishes:

1. `the_carry_potential_is_discovered_by_inversion` — T11.38.1/2: `D_T F` is the
   weighted terminal carry; the solver returns `G = B^2*c_k`; `I = F − G`;
   `D_T I = 0`; `G` was not supplied.
2. `a_residual_outside_the_basis_is_an_obstruction_not_an_impossibility` —
   T11.38.3: an unrelated basis yields `Obstruction { residual: B^2*c_k,
   missing: [c_k] }`, never `Candidate`.
3. `a_correction_equal_to_the_invariant_is_rejected` — T11.38.2: a basis holding
   `F` itself solves to `G = F` and is refused (`VacuousCorrection` /
   `Unsupported`).
4. `an_unconstrained_correction_variable_is_rejected` — T11.38.2: both the
   unconstrained and the non-contributing generators are refused.
5. `a_budget_exhaustion_is_distinct_from_unsupported` — T11.38.3/6:
   `BudgetExhausted ≠ Unsupported`.
6. `the_decomposition_coefficients_solve_the_target` — T11.38.3: `λ = (3, −B)`
   with `Q = 3*E0 − B*E1`, verified by replay.

## 7. The six anchors byte-identical

Live identity guard (`TEKMERION_XCII30_LIVE=1`,
`TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt`,
`TEKMERION_XCII30_DUMP=.bench/xcii174/anchors`):

```
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_bignum_add_BIGNUM_ADD_CORRECT.txt
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_bignum_sub_BIGNUM_SUB_CORRECT.txt
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_bignum_add_BIGNUM_ADD_CORRECT.txt
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_bignum_sub_BIGNUM_SUB_CORRECT.txt
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_bignum_add_BIGNUM_ADD_WINDOWS_CORRECT.txt
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_bignum_sub_BIGNUM_SUB_WINDOWS_CORRECT.txt
```

All six match the published digests exactly.

## 8. Full suite, clippy, ledger

```
$ tools/cap.sh --timeout 5400 12G -- cargo test --offline -- --test-threads=1
rc=0; 107 `test result:` blocks; 0 `FAILED`/`panicked at`/`error` lines
...
test src/tools/holes.rs - tools::holes::Search (line 1022) ... ignored
test src/tools/verdict.rs - tools::verdict (line 18) - compile fail ... ok

test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.10s

cap.sh: group=176851 rc=0 sampled_group_peak_rss_kb=287840 max_process_vmhwm_kb=264400

$ tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.36s
cap.sh: group=180345 rc=0 sampled_group_peak_rss_kb=55436 max_process_vmhwm_kb=27768
```

`research/axis-a/evidence-keys.csv` has **253** data rows (`tail -n +2 … | wc
-l` → `253`) and is not modified; no ledger or aggregate file is touched.

## 9. What is not yet certified by the kernel

* **No HOL run and no kernel verdict.** This item adds typed Rust proposals and
  obligations only. `Candidate` is a proposal; the kernel remains the judge. No
  `proof_ir` obligation is discharged here.
* **`Obstruction` is not an impossibility proof.** It says the residual is not
  spanned by the *supplied* basis under the restricted triangular exact solver.
  The solver is not complete: a nontriangular system it cannot peel is reported
  as `Obstruction` or `BudgetExhausted`, never as "no correction exists".
* **The run is a synthetic algebraic instance.** The carry tests use the decoded
  aggregate step `Z + B^2*c_k = X + Y`; they do not run the real decoded `madd`
  chain. T11.38.8 (apply the inversion to the `madd` ghost remainder) is open.
* **Still open:** T11.38.4 (adaptive basis expansion), T11.38.5 (graph
  telescoping), T11.38.7 (certified cost optimisation), T11.38.8 (the `madd`
  chain), T11.38.9 (three-class experiment), T11.38.10 (literature). The
  non-vacuity rule is enforced structurally (`G = F`, unconstrained,
  non-contributing); "the result still entails the specification" is recorded as
  a `ProofObligation`, not proved.
* **Scope.** Rust-only; `emit.rs`, the kernel library, the evaluator and both
  `madd` rows are untouched.

## 10. Reproduction

```
free -g && cat /proc/pressure/memory          # require available >= 3 * cap
tools/cap.sh --timeout 1200 12G -- cargo test --offline --test xcii174_inverse --no-run
tools/cap.sh --timeout 600 12G -- cargo test --offline --test xcii174_inverse -- --test-threads=1 --nocapture
TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt \
  TEKMERION_XCII30_DUMP=.bench/xcii174/anchors \
  tools/cap.sh --timeout 1800 12G -- cargo test --offline --test xcii30_identity \
    live_answers_match_the_audit_identities -- --test-threads=1
sha256sum .bench/xcii174/anchors/*.txt | sort -k2
tools/cap.sh --timeout 5400 12G -- cargo test --offline -- --test-threads=1
tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
```

The anchor dumps and logs live under `.bench/xcii174/**` and are git-ignored.
