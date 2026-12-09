# XCII.364 / T11.60.4 — one general coefficient rule, named parameters, and fallible projections

This receipt records the T11.60.4 follow-up to the Montgomery `N·Q` discovery.
It replaces the pattern-specific modulus detector in
`factor_positional_products` with one rule over decoded definitions and uses,
extends the coefficient ring from `Z[B][N]` to `Z[B][p_1, …, p_r]` with unique
named parameters, and makes the univariate `Z[B]` projections fallible.

No commit or push was made. `TODO.md` and `research/axis-a/**` were not touched.
No sealed target was read, probed, constructed or emitted for. The work is on
`staging` in the working tree only.

## 1. Scope

Only the in-tree derivation code and its tests changed:

- `src/tools/arith_derive/expr.rs` — the coefficient type `BasePoly`;
- `src/tools/arith_derive/fold.rs` — the region def/use oracle, the parameter
  records, and `factor_positional_products`;
- call sites whose univariate projections became fallible:
  `defect.rs`, `sum.rs`, `mod.rs`, `positional.rs`, `multiscale.rs`,
  `src/bin/capture_outcome.rs`, and the affected tests;
- `tests/xcii364_mont_discovery.rs` — the decoded region definitions and the
  parameter assertions.

The kernel, the sealed targets, `sum_weighted_fold`'s telescope, the `R`/shift
frame (`scoped_power_for`, `align_weighted_boundaries`, `shift_frame`), and the
discovery label were not changed.

## 2. The general coefficient rule

`factor_positional_products(relation, memory, bound, region)` classifies each
factor of a positional product `Σ_k B^k (a · b)` with a `RegionDefinitions`
oracle, **not** with a modulus-load pattern:

```text
LoopInvariance::Invariant   reaching definition before the region head,
                            no write inside [head, test]  -> cofactor parameter c
LoopInvariance::Variant     written inside [head, test]   -> positional-sum
                            parameter N (the modulus)
LoopInvariance::Undecoded   neither decoded              -> refuse
```

The classification decisions are:

- one **Invariant** factor and one **Variant** factor → factor out the invariant
  cofactor `c`; the variant factor’s positional sum becomes a named coefficient
  parameter `N`;
- two **Variant** factors → `FoldRefusal::NonConstantCofactor`;
- two **Invariant** factors → `FoldRefusal::NoVariantFactor` (no limb to sum);
- any **Undecoded** factor → `FoldRefusal::UndecodedValue`.

`RegionDefinitions::from_steps` derives the counts from the decoded instructions
with the same instruction-effect model (`step_writes_register`) already used by
`multiplier_invariance`. The multiplier, a factor `y`, and a Montgomery inverse
are all reached by the same `Invariant` branch; the modulus sum is reached by the
same `Variant` branch. The `MemoryRole` is retained only as provenance
(`FactoredModulus::load: Option<MemoryRole>`); it no longer drives the decision.
The old `load_of` closure that matched `MemoryRole::Load` by
`index == counter` is gone. **No Montgomery-specific detector remains in the
factoring.**

## 3. Unique identities and preservation certificates

Every parameter is a `CoefficientParameter`:

```text
CoefficientParameter {
    identity:     ParameterIdentity { value, site },   // value name + defining region
    label:        String,                              // unique ring-labelling key
    kind:         ParameterKind::{Invariant, PositionalSum},
    preservation: ParameterPreservation {
                      region_head, region_test,
                      definitions_before, writes_inside
                  },
}
```

The identity is `(value, site)`, so two different values (or the same value name
defined at different sites) are different ring variables. The factoring assigns
ring labels in first-appearance order: the first modulus is `N`, a second
independent modulus is `N_2`, and so on. `FactoredProducts` carries the distinct
`parameters: Vec<CoefficientParameter>`, deduplicated by identity. Consequently
`M_1·d − M_2·d` is `(M_1 − M_2)·d`, not `0`.

The preservation certificate for the decoded Montgomery fold records:
the multiplier `x9` has `definitions_before ≥ 1` and `writes_inside = 0`
(invariant); the modulus limb `x13` has `writes_inside ≥ 1` (variant). These are
asserted in `tests/xcii364_mont_discovery.rs`.

## 4. The coefficient ring and fallible univariate projections

`BasePoly` is now `Z[B][p_1, …, p_r]`: it stores a `BTreeMap<ParamMonomial,
Vec<ExactInt>>`, where a `ParamMonomial` is a sorted multiset of `(label,
exponent)` pairs and each value is the exact `Z[B]` coefficient. The empty
parameter monomial is the plain `Z[B]` part, so an unparameterised polynomial has
at most one entry and renders and computes exactly as before.

Because a coefficient may be multivariate, the legacy univariate accessors no
longer answer a partial question:

```text
BasePoly::coeffs()         -> Result<&[ExactInt], ProjectionError>
BasePoly::degree()         -> Result<Option<usize>, ProjectionError>
BasePoly::coefficient(d)   -> Result<ExactInt, ProjectionError>
ProjectionError::HasParameters { parameters: Vec<String> }
```

`Ok(None)` from `degree()` is the zero polynomial; `Err(HasParameters)` means the
coefficient is multivariate and has no single `Z[B]` degree. `is_n_free`,
`n_degree` and `n_coefficient` were removed. New total helpers:
`parameters()`, `parameter_degree()`, `base_valuation()`, `all_coefficients()`,
`all_coefficients_nonnegative()`, `has_negative_coefficient()`.
`div_exact_poly` still refuses a parameter-bearing operand rather than guessing a
multivariate quotient. All call sites were updated: where a coefficient is known
to be in `Z[B]` the site asserts it; where it may be multivariate the site uses
the total render.

## 5. Montgomery pipeline: the exact relation is still recovered

Re-running `xcii364_mont_discovery` with `--nocapture` after the change prints
the same relation as the prior receipt (§9.3), byte for byte:

```text
factored inner fold: 2 EXP (64 * 1 * X0) * c@X0 + 2 EXP (64 * 1 * X0) * x10@X0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * store_x11_2 k) = c0 + x10@0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * reload_x11_0 k) + N*x9@0
modulus N = nsum {k | k < X0} (\k. 2 EXP (64 * k) * x13 k) ; cofactor d = x9@0
outer weighted residual N*W*d:  = N*W*x9@0
DISCOVERED coefficient N = -N
DISCOVERED correction N*Q = -N*Q_X7_x9_0
PARAMETERISED shape (Z/C/X placeholders): Z + C*W + N*Q_X7_x9_0 = X
```

The recovered object is therefore unchanged:

```text
N · Q,   N = Σ_{k<X0} B^k · x13_k   (the modulus, a named coefficient parameter),
         Q = Σ_{p<X5} B^p · d_p      (a degree-1 monomial; N·Q is linear in Q),
         d_p = x9                    (the per-pass multiplier, decoded invariant).
```

The sign is `-N`, as before: the fold states `+d·N` on its right-hand side, so the
homogeneous residual is `-N·W·d` and `introduce_weighted_sum` proposes `-N·Q`.
The `R`/shift-frame output (`scoped_power`, `align_weighted_boundaries`,
`shift_frame`) is unchanged.

## 6. New and updated tests

Added in `src/tools/arith_derive/fold.rs`:

- `a_positional_product_factors_out_its_invariant_cofactor` (rewritten for the
  general rule; asserts the cofactor and modulus identities/certificates differ);
- `a_non_constant_cofactor_is_refused` (both factors variant);
- `a_loop_variant_value_is_refused_as_a_coefficient` — `d_{i+1}=d_i+1` writes `d`
  inside the region and is refused as a coefficient; the same product with `d`
  declared invariant is accepted (requirement 5);
- `a_product_without_a_variant_factor_is_refused` (both invariant);
- `an_undecoded_factor_is_refused` (no decoded definition/use);
- `two_independent_moduli_do_not_collapse` — two variant limbs over the same
  cofactor produce two distinct modulus parameters and `(N_1 − N_2)·d ≠ 0`;
- `two_named_parameters_do_not_collapse` — `M_1·d − M_2·d` is not zero and keeps
  both parameters (requirement 2);
- `the_modulus_is_a_coefficient_indeterminate` (updated);
- `univariate_projections_refuse_a_multivariate_coefficient` — the polynomial `N`
  and the mixed monomial `B^2·N` make `coeffs()/degree()/coefficient()` return
  `Err`, while a `Z[B]` polynomial still projects exactly (requirement 3).

Added in `tests/xcii364_mont_discovery.rs`: the decoded `RegionDefinitions` from
`from_steps`, and assertions that the multiplier is the `Invariant` parameter
with `writes_inside = 0`, the modulus limb is the `PositionalSum` parameter with
`writes_inside ≥ 1`, and the two identities differ.

## 7. Files touched

```text
 src/bin/capture_outcome.rs             |  21 +-
 src/tools/arith_derive/defect.rs       |  17 +-
 src/tools/arith_derive/expr.rs         | 519 +++++++++++++++++++++++++++------------
 src/tools/arith_derive/fold.rs         | 697 +++++++++++++++++++++++++++++++++++++++++++++--------
 src/tools/arith_derive/mod.rs          |  20 +-
 src/tools/arith_derive/multiscale.rs   |   2 +-
 src/tools/arith_derive/positional.rs   |  40 +--
 src/tools/arith_derive/sum.rs          |  32 +--
 tests/exact_int.rs                     |   7 +-
 tests/tools_arith_derive.rs            |  14 +-
 tests/xcii217_ablation_deconfounded.rs |   5 +-
 tests/xcii231_ablation_aligned.rs      |  15 +-
 tests/xcii364_mont_discovery.rs        |  50 +++-
 13 files changed, 1118 insertions(+), 321 deletions(-)
```

The diff line is:

```text
13 files changed, 1118 insertions(+), 321 deletions(-)
```

Some pre-existing unformatted lines in `positional.rs` and `capture_outcome.rs`
were reflowed by the editor formatter; these are whitespace-only and carry no
semantic change.

## 8. Verbatim runs

```text
$ tools/cap.sh 8G -- cargo test --offline --lib arith_derive
test result: ok. 136 passed; 0 failed; 0 ignored; 0 measured; 547 filtered out; finished in 0.01s
cap.sh: group=125249 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0

$ tools/cap.sh 8G -- cargo test --offline --test xcii364_mont_discovery
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
cap.sh: group=121606 rc=0 sampled_group_peak_rss_kb=8098084 max_process_vmhwm_kb=1118856

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 143 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.25s
cap.sh: group=123844 rc=0 sampled_group_peak_rss_kb=130224 max_process_vmhwm_kb=138076

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.37s
cap.sh: group=124099 rc=0 sampled_group_peak_rss_kb=2768964 max_process_vmhwm_kb=828444
```

All four commands exited with `rc=0`.

## 9. Acceptance

- one general coefficient rule over decoded definitions/uses;
- unique parameter identities with preservation certificates;
- independent parameters do not collapse (`M_1·d − M_2·d ≠ 0`);
- univariate projections are fallible with a documented reason;
- the Montgomery `N·Q` relation is still recovered exactly;
- the tests pass and clippy is clean;
- no Montgomery-specific modulus detector remains.

No commit or push was performed.

---

## Repository-state correction (T11.64.10, appended)

<!-- receipt-state-lint: corrected -->
The earlier sentences "No commit or push was made" and "No commit or push was
performed" are historical and are superseded by this appended record. Checked
with `git log` and `git ls-files`:

- The receipt itself is tracked: it entered the repository in commit `6909b4a`
  ("T11.60.4: general coefficient parameters with unique identities and fallible
  projections").
- `git show --stat 6909b4a` lists the delivered files, among them `TODO.md`,
  `research/receipts/xcii364-coefficient-parameters.md`,
  `src/bin/capture_outcome.rs`, `src/tools/arith_derive/expr.rs`,
  `src/tools/arith_derive/fold.rs`, `src/tools/arith_derive/positional.rs`,
  `src/tools/arith_derive/sum.rs` and the touched tests.
- Current repository state is generated, not typed: run `tools/receipt_state.sh`
  after the commit. The historical text above is unchanged (append-only).
