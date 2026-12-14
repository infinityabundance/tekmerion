# XCII.604 — preventative coefficient-bit checks and elimination/fill-in budgets for the linear certificate finder

Date: 2026-12-14
Repository: `/mnt/1tb_kingston/Tekmerion`
Branch: `staging` (not switched, nothing committed or pushed).

**Result in one line:** every rational operation on the elimination paths now
checks a cheap bit-length upper bound before allocating, `Budgets` gained
`max_eliminations` and `max_fill_in` (enforced before the update), and the new
budget and preventative-bound tests pass alongside the existing certificate
tests.

## 1. The defect

In the pre-change `src/tools/arith_derive/linear_certificate.rs`:

1. **Coefficient budgets were post-hoc.** `Budgets` was at line 317 and
   `BudgetKind` at line 289.  In `rank_rows_sparse` (line 523) the clearing
   loop did:

   ```rust
   let term = factor.mul(&value);
   check_fraction_bits(&term, budgets)?;      // after the multiply
   ...
   *entry = entry.sub(&term);
   check_fraction_bits(entry, budgets)?;      // after the subtraction
   ```

   The same post-allocation pattern was in `solve_linear_sparse` (line 591;
   clearing loop lines 636–651, pivot/rhs divisions lines 612 and 619) and in
   the divisions at line 542.  A single `mul`/`sub`/`div` could therefore
   allocate a value far above `max_coefficient_bits` before the check fired.

2. **Two budgets were missing.** There was no ceiling on the number of
   elimination update steps and no ceiling on sparse-row fill-in (new nonzero
   entries created while clearing rows).

## 2. What changed

Only `src/tools/arith_derive/linear_certificate.rs` changed in `src/`; the
re-exports in `src/tools/arith_derive/mod.rs` already included `BudgetKind`
and `Budgets` and needed no edit.

### 2a. Preventative coefficient-bit checks

Added private helpers near `bit_length` / `check_fraction_bits`:

- `product_bit_bound(a, b)` — a cheap upper bound on `bit_length(a * b)`:
  `0` when either operand is zero, the other operand's bit-length for
  multiplication by `+/-1`, and `bit_length(a) + bit_length(b)` otherwise
  (`|a| < 2^p`, `|b| < 2^q` implies `|a*b| < 2^(p+q)`).
- `Fraction::mul_bit_bounds`, `add_bit_bounds`, `div_bit_bounds` — compute
  `(numerator_bound, denominator_bound)` from the operands without performing
  the operation.  Add/sub use the cross-product terms
  `a.num*b.den` and `b.num*a.den` (sum bound `max + 1`) and the denominator
  product; division uses `a.num*b.den` and `a.den*b.num`.
- `check_bit_bound` / `check_fraction_bounds` — return
  `BudgetExceeded { kind: BudgetKind::MaxCoefficientBits, limit, observed: worst_bound }`
  before the allocating operation when the bound exceeds the budget.
- `Fraction::checked_mul`, `checked_add`, `checked_sub`, `checked_div` —
  check the bound first, then perform the exact rational operation and run
  `check_fraction_bits` on the actual result as a belt-and-braces check.
  Zero operands and division by `-1`/`1`/equal operands are handled with exact
  shortcuts so zero results and the existing `256/256` and `1/256` budget
  fixture are not refused unnecessarily.
- `lcm` now takes `budgets` and checks `product_bit_bound` on the reduced
  operands before multiplying; `common_denominator` uses this budgeted `lcm`.

`rank_rows_sparse` and `solve_linear_sparse` now use the checked helpers for
every pivot normalisation division, pivot-term multiplication, row
subtraction, right-hand-side division and right-hand-side subtraction.

### 2b. Two new budgets

- `Budgets` gained `pub max_eliminations: u64` (default `1_000_000`) and
  `pub max_fill_in: u64` (default `1_000_000`); `Budgets::unlimited()` sets
  all five fields to `u64::MAX`.
- `BudgetKind` gained `MaxEliminations` and `MaxFillIn`.
- `EliminationWork { eliminations, fill_in }` is created once in
  `find_certificate_with_budgets` and shared by both rank passes and the solve
  pass.  Each inner `(factor, pivot-term)` update calls `charge_elimination`
  before the multiply/subtract.  Before the update, if the row does not
  contain the column index and the pivot value is nonzero (so the updated
  entry is nonzero), `charge_fill_in` is called; exceeding either ceiling
  returns the typed `BudgetExceeded` with `observed` equal to the next count.
- In the test module, `budgeted(atoms, rows, bits)` keeps its three arguments
  and fills the two new fields from `Budgets::unlimited()`, preserving the
  meaning of the existing atom/row/coefficient tests.  A new helper
  `budgeted_work(eliminations, fill_in)` sets the two work ceilings and leaves
  the others unlimited.

## 3. New tests

Added to the `#[cfg(test)]` module of
`src/tools/arith_derive/linear_certificate.rs`:

| test | what it proves |
| --- | --- |
| `the_elimination_budget_admits_at_the_limit_and_refuses_past_it` | The two-fact fixture performs 14 elimination update steps: limit 14 is admitted, limit 13 refuses with `MaxEliminations { limit: 13, observed: 14 }`. |
| `the_fill_in_budget_admits_at_the_limit_and_refuses_past_it` | The same fixture creates 6 fill-in entries: limit 6 is admitted, limit 5 refuses with `MaxFillIn { limit: 5, observed: 6 }`. |
| `coefficient_bounds_are_checked_before_a_multiplication` | Asserts `mul_bit_bounds(2^25, 2^10) == (37, 1)` directly, and an end-to-end system where pivot normalisation yields `2^30/2^20 = 2^10` and clearing multiplies `2^25 * 2^10`: limit 35 (both operands fit) refuses with `MaxCoefficientBits { limit: 35, observed: 37 }` — the bound, not the actual product's bit length 36. |

The existing coefficient-budget test
`the_coefficient_bit_budget_admits_at_the_limit_and_refuses_past_it` is
unchanged and still passes at limits 8 and 9.

## 4. Command output (verbatim)

Resource check before the runs: `free -g` reported 125 total / 94 available GB,
at least 3× the 12 GB cap.

### 4a. Focused arith_derive tests

```text
$ cargo test --offline --lib arith_derive 2>&1 | tail -40
test tools::arith_derive::tests::conflicting_forms_are_refused ... ok
test tools::arith_derive::tests::the_square_of_two_to_the_thirty_two_is_exact ... ok
test tools::arith_derive::tests::a_chain_without_a_carry_is_refused ... ok
test tools::arith_derive::tests::unestablished_retains_c_0 ... ok
test tools::arith_derive::tests::the_composed_coefficient_b_minus_one_is_exact ... ok
test tools::arith_derive::tests::an_established_carry_names_its_discharge_and_omits_c_0 ... ok
test tools::arith_derive::weighted_sum::tests::a_non_unit_index_step_is_refused ... ok
test tools::arith_derive::weighted_sum::tests::a_nonzero_initial_index_and_a_non_unit_step_are_kept_apart ... ok
test tools::arith_derive::weighted_sum::tests::a_residual_without_the_weighted_shape_refuses ... ok
test tools::arith_derive::weighted_sum::tests::a_weighted_sum_separates_prefix_length_from_terminal_extent ... ok
test tools::arith_derive::weighted_sum::tests::a_varying_coefficient_is_refused_until_discharged ... ok
test tools::arith_derive::weighted_sum::tests::competing_weighted_monomials_are_refused ... ok
test tools::arith_derive::weighted_sum::tests::a_wrongly_claimed_sign_is_refused ... ok
test tools::arith_derive::weighted_sum::tests::the_accumulator_invariant_has_the_proposed_shape ... ok
test tools::arith_derive::weighted_sum::tests::the_factor_tri_state_gates_certified_extraction ... ok
test tools::arith_derive::weighted_sum::tests::the_cancellation_certificate_rejects_a_changed_scalar ... ok
test tools::arith_derive::weighted_sum::tests::the_ghost_telescopes_to_the_weighted_partial_sum ... ok
test tools::arith_derive::montgomery::tests::the_telescope_check_refuses_the_old_entry_carry_target ... ok
test tools::arith_derive::weighted_sum::tests::the_introduction_reads_the_coefficient_from_the_residual ... ok
test tools::arith_derive::weighted_sum::tests::the_boundary_shape_is_read_from_the_residual ... ok
test tools::arith_derive::weighted_sum::tests::the_introduction_preserves_the_residual_scalar ... ok
test tools::arith_derive::weighted_sum::tests::the_potential_sign_is_pinned_by_the_certificate ... ok
test tools::arith_derive::weighted_sum::tests::the_weighted_sum_coarsening_replays_exactly ... ok
test tools::arith_derive::weighted_sum::tests::the_weighted_sum_ghost_steps_by_the_weighted_contribution ... ok
test tools::arith_derive::weighted_sum::tests::the_refinement_exposes_the_remaining_residual ... ok
test tools::arith_derive::weighted_sum::tests::the_weighted_sum_ghost_unfolds_to_the_positional_sum ... ok
test tools::arith_derive::weighted_sum::tests::the_shift_invariant_is_weighted_value_minus_n_q ... ok
test tools::arith_derive::linear_certificate::tests::telescoped_recurrence_has_an_integer_certificate ... ok
test tools::arith_derive::eliminate::tests::the_x86_madd_object_reaches_past_the_store_stage_if_the_bench_is_present ... ok
test tools::arith_derive::eliminate::tests::the_x86_madd_decodes_the_three_word_accumulator_and_its_carried_pair_if_the_bench_is_present ... ok
test tools::arith_derive::eliminate::tests::the_x86_madd_object_derives_the_offset_diagonal_if_the_bench_is_present ... ok
test tools::arith_derive::eliminate::tests::the_two_operand_substitution_object_derives_the_diagonal_if_the_bench_is_present ... ok
test tools::arith_derive::eliminate::tests::the_x86_madd_object_recognises_the_two_inner_loads_if_the_bench_is_present ... ok
test tools::arith_derive::eliminate::tests::the_x86_madd_object_decodes_if_the_bench_is_present ... ok
test tools::arith_derive::eliminate::tests::the_x86_muladd10_object_decodes_if_the_bench_is_present ... ok
test tools::arith_derive::eliminate::tests::the_arm_montredc_object_decodes_if_the_bench_is_present ... ok
test tools::arith_derive::linear_certificate::tests::the_montmul_product_reduction_telescope_is_an_integer_certificate ... ok

test result: ok. 357 passed; 0 failed; 0 ignored; 0 measured; 643 filtered out; finished in 0.05s
```

### 4b. Clippy

```text
$ cargo clippy --offline --all-targets -- -D warnings 2>&1 | tail -20
Checking tekmerion v0.5.2 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 6.33s
```

### 4c. Full suite under the 12G cap

```text
$ tools/cap.sh 12G -- cargo test --offline 2>&1 | tail -30
independently_constructed: yes=0 no=45 unknown=227
statement_bound: yes=272 no=0 unknown=0
revoked: yes=0 no=272 unknown=0
currently_admissible: yes=271 no=1 unknown=0
evidence_key: available=0 unavailable=272
proof_key: available=0 unavailable=272
construction_key: available=0 unavailable=272
observation_key: available=0 unavailable=272
collection_key: unknown reason=unavailable-observation-key n=272 type=ordered-log
evidence_key_admitted 0 refused 272
inventory_policy undeclared
statement_unknown 0: -
certificate_unavailable 46 transplanted 44 sets_equal=False subset_of_transplanted=False
bound_observations: used=0 unavailable=0 current_artifact_superseded=0
freeze_authenticity: no
bindings: statement=272/272 executable=272/272 certificate=226/272 semantics=272/272 dependencies=272/272 target_manifest=272/272 kernel=0/272 engine=0/272 configuration=0/272 ledger=272/272 observation=272/272 transcript=0/272 verdict=272/272
  freeze engine_binaries target/release/emit: no digest-mismatch:recorded=9416aa4395b0ec844658f02b70225a90b09ab33de2f85685b4ea87c290322219:actual=775b747d06c0a110eaa534ce5c25486cb33a94a39edb00fbc5ab283f1e806536
  freeze engine_binaries target/release/emit_x86: no digest-mismatch:recorded=75bd01f222664c70e51d50b1e4c5e0758396bbe005597f3d3ccd181ae423dbfb:actual=5055a5ee000d5363d759205caab88c0de28e3435aea9b083a4eda345c0bb9243
  freeze cargo_lock Cargo.lock: no digest-mismatch:recorded=ceea1699a63f840fb4a1a88edf9223a4b29bfd9190692c78a8ece87adb60ccd3:actual=2e996d2f5b12528184546ed9e1119eb5a9d3b44d3b529c281a51f0daaf10542d

note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    regenerated_dimensions_reproduce_the_hand_guided_row

test result: FAILED. 24 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.62s

error: test failed, to rerun pass `--test evidence_lifecycle`
cap.sh: group=449861 rc=101 sampled_group_peak_rss_kb=9577768 max_process_vmhwm_kb=5430792
```

The only failing test reached by this command is the pre-existing
`evidence_lifecycle::regenerated_dimensions_reproduce_the_hand_guided_row`
named in the brief; the failure set is unchanged and no new failure appeared.
An additional `--no-fail-fast` run reaches `tests/xcii228_sealed_freeze.rs`,
whose two failing tests report missing stored artifacts under
`research/sealed/artifacts/sha256/` and the same recorded-vs-actual freeze
digests already seen in the `evidence_lifecycle` output; those failures are
pre-existing and unrelated to this change.

### 4d. Receipt-lint check

```text
$ python3 tools/receipt_lint.py 2>&1 | tail -12
334: [no-commit-claim] tactics plus `p256_alt.answer` / `madd.answer`, and the test log. No commit or push.
REFUSED receipts/xcii589-montmul-core.md
  361: [no-commit-claim] `residual-n4*.txt`, and `arm-manifest.json`. No commit or push.
receipt_lint: 7 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
receipt_lint: 5 offender(s), 7 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

The five offenders are the pre-existing set (`xcii572`, `xcii576`, `xcii582`,
`xcii583`, `xcii589`); the lint reports nothing for
`research/receipts/xcii604-certificate-budgets.md`.
