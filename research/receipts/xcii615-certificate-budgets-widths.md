# XCII.615 — certificate budgets and the montmul widths 4–9 (T11.104.4, P1)

Date: 2026-12-14
Repository: `/mnt/1tb_kingston/Tekmerion`
Branch: `staging` at `934870a` (checked out; the orchestrator owns git).
Writes: `src/tools/arith_derive/linear_certificate.rs` and this receipt;
scratch in git-ignored `.bench/xcii615/`. Nothing else was written; in
particular `research/axis-a/**` was not touched.

Repository state when this receipt was written:

```text
base=934870a663a25e849ad83246d1ee5eb27c4ef079 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 1. The reviewer's ask

> "The certificate budgets (limits on eliminations, fill-in and fraction
> bit-length, with typed refusals) are a sensible guard against blow-up. But
> the receipt doesn't say whether you hit one, or what they do at widths 4–9.
> Record that when the finder runs at the larger widths."

XCII.604 added `Budgets` (defaults 4096 atoms, 4096 rows, 65 536 coefficient
bits, 1 000 000 eliminations, 1 000 000 fill-in), `BudgetKind`,
`BudgetExceeded`, preventative `Fraction::checked_*`, and
`find_certificate_with_budgets`. The existing montmul test only ran width 4.

## 2. What was added

In `src/tools/arith_derive/linear_certificate.rs`:

- `Certificate` gained two read-only counters, `pub eliminations: u64` and
  `pub fill_in: u64`, populated from the existing internal
  `EliminationWork` on a completed search. `Certificate::from_budget` (used by
  the `find_certificate` wrapper on a budget stop) sets both to `0`, because no
  certificate is built from the partial work; this is documented on the fields.
  No existing field or signature changed.
- New sweep test in the `#[cfg(test)]` module:
  `tools::arith_derive::linear_certificate::tests::the_montmul_system_stays_within_default_budgets_at_widths_4_to_9`.
  It calls `montmul_system(n)` (the XCII.589 decoded corpus) for
  `n = 4..=9`, calls `find_certificate_with_budgets(&facts, &target, &Budgets::default())`,
  prints one summary line per width, and asserts `in_span()`, `is_certified()`,
  `budget_exceeded.is_none()`, and the XCII.589 rank pair
  (`rank_facts == rank_with_target == facts.len()`).

## 3. Observed per-width outcomes (default budgets)

All six widths completed without hitting any of the five budgets and the target
entered the span with an integer certificate at every width.

| width `n` | facts | atoms | cols (`atoms + const`) | rank facts / with target | in_span | certified | eliminations | fill_in | budget outcome |
|---|---|---|---|---|---|---|---|---|---|
| 4 | 124 | 224 | 224 | 124 / 124 | true | true | 5766 | 2974 | none |
| 5 | 185 | 340 | 340 | 185 / 185 | true | true | 10134 | 5363 | none |
| 6 | 258 | 480 | 480 | 258 / 258 | true | true | 16746 | 9011 | none |
| 7 | 343 | 644 | 644 | 343 / 343 | true | true | 25232 | 13765 | none |
| 8 | 440 | 832 | 832 | 440 / 440 | true | true | 37270 | 20496 | none |
| 9 | 549 | 1044 | 1044 | 549 / 549 | true | true | 54500 | 30056 | none |

Notes:

- `budget_exceeded` was `None` at every width; no `BudgetExceeded` was returned,
  so no `BudgetKind`, `limit` or `observed` fired. The closest approach is
  width 9: 54 500 eliminations against a 1 000 000 default (5.45 %), 30 056
  fill-in entries against 1 000 000 (3.01 %), 549 rows and 1044 columns against
  4096, and 549 facts / 1044 atoms against the 4096 atoms/rows ceilings. The
  coefficient-bit ceiling (65 536) did not fire.
- The decoded corpus in this test reproduces the XCII.589 numbers exactly:
  facts 124/185/258/343/440/549, atoms 224/340/480/644/832/1044, and rank pairs
  124/124, 185/185, 258/258, 343/343, 440/440, 549/549.
- `atoms` equals the distinct atoms of `facts ∪ target` via
  `LinearForm::ordered_atoms`; `cols` is `atoms + 1` when a constant column is
  present, and here `include_const` was false (`cols == atoms`).

## 4. Command output (verbatim)

Resource check before the runs (`free -g`): `total 125 used 22 free 81 shared 0
buff/cache 22 available 103`; disk `1.3T` used `1.2T` free `72G` (95 %).
`free -g` showed available memory far above 3× the 12G cap. Every cargo command
ran through `tools/cap.sh 12G --`.

### 4a. Focused linear_certificate tests (`.bench/xcii615/focused.log` not saved; output below)

Command:

```console
$ tools/cap.sh 12G -- cargo test --offline --lib linear_certificate -- --nocapture 2>&1 | tail -40
```

Verbatim output:

```text
Compiling tekmerion v0.5.2 (/mnt/1tb_kingston/Tekmerion)
    Finished `test` profile [optimized + debuginfo] target(s) in 1m 07s
     Running unittests src/lib.rs (target/debug/deps/tekmerion-964c4588c0abe3e1)

running 20 tests
test tools::arith_derive::linear_certificate::tests::a_fractional_solution_is_cleared_by_its_denominator ... ok
test tools::arith_derive::linear_certificate::tests::a_scaled_certificate_renders_its_form_and_conclusion ... ok
test tools::arith_derive::linear_certificate::tests::a_target_outside_the_span_is_refused ... ok
test tools::arith_derive::linear_certificate::tests::render_combination_uses_binary_minus_and_numerals ... ok
test tools::arith_derive::linear_certificate::tests::coefficient_bounds_are_checked_before_a_multiplication ... ok
test tools::arith_derive::linear_certificate::tests::the_coefficient_bit_budget_admits_at_the_limit_and_refuses_past_it ... ok
test tools::arith_derive::linear_certificate::tests::the_atom_budget_admits_at_the_limit_and_refuses_past_it ... ok
test tools::arith_derive::linear_certificate::tests::certificate_reproduces_the_target_exactly ... ok
test tools::arith_derive::linear_certificate::tests::bit_length_counts_the_top_bit ... ok
test tools::arith_derive::linear_certificate::tests::shift_atom_completes_a_target_that_was_out_of_span ... ok
test tools::arith_derive::linear_certificate::tests::the_elimination_budget_admits_at_the_limit_and_refuses_past_it ... ok
test tools::arith_derive::linear_certificate::tests::the_fill_in_budget_admits_at_the_limit_and_refuses_past_it ... ok
test tools::arith_derive::linear_certificate::tests::the_required_two_fact_fixture_is_certified ... ok
test tools::arith_derive::linear_certificate::tests::the_row_budget_admits_at_the_limit_and_refuses_past_it ... ok
test tools::arith_derive::linear_certificate::tests::zero_is_an_integer ... ok
test tools::arith_derive::linear_certificate::tests::per_round_identity_of_the_special_form_fold_is_certified ... ok
test tools::arith_derive::linear_certificate::tests::dropping_the_terminal_carry_atom_drops_out_of_span ... ok
test tools::arith_derive::linear_certificate::tests::telescoped_recurrence_has_an_integer_certificate ... ok
width=4 facts=124 atoms=224 cols=224 rank=124/124 in_span=true certified=true eliminations=5766 fill_in=2974 budget_exceeded=none
test tools::arith_derive::linear_certificate::tests::the_montmul_product_reduction_telescope_is_an_integer_certificate ... ok
width=5 facts=185 atoms=340 cols=340 rank=185/185 in_span=true certified=true eliminations=10134 fill_in=5363 budget_exceeded=none
width=6 facts=258 atoms=480 cols=480 rank=258/258 in_span=true certified=true eliminations=16746 fill_in=9011 budget_exceeded=none
width=7 facts=343 atoms=644 cols=644 rank=343/343 in_span=true certified=true eliminations=25232 fill_in=13765 budget_exceeded=none
width=8 facts=440 atoms=832 cols=832 rank=440/440 in_span=true certified=true eliminations=37270 fill_in=20496 budget_exceeded=none
width=9 facts=549 atoms=1044 cols=1044 rank=549/549 in_span=true certified=true eliminations=54500 fill_in=30056 budget_exceeded=none
test tools::arith_derive::linear_certificate::tests::the_montmul_system_stays_within_default_budgets_at_widths_4_to_9 ... ok

test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 983 filtered out; finished in 0.75s

cap.sh: group=1156958 rc=0 sampled_group_peak_rss_kb=4277788 max_process_vmhwm_kb=4616448
```

(The harness interleaves `--nocapture` output with test-status lines; the six
`width=` lines above are verbatim and unedited.)

### 4b. Library tests

Command:

```console
$ tools/cap.sh 12G -- cargo test --offline --lib 2>&1 | tail -10
```

Verbatim output:

```text
test tools::proof_object::tests::frontier_releases_theorems_on_their_last_consumer ... ok
test tools::arith_derive::linear_certificate::tests::the_montmul_product_reduction_telescope_is_an_integer_certificate ... ok
test tools::proof_object::tests::alpha_eq_oracle_generated_corpus ... ok
test tools::emit::backend_tests::the_madd_query_declares_the_trimmed_code_span ... ok
test tools::emit::backend_tests::the_default_madd_answer_is_byte_identical_without_the_baseline_flag ... ok
test tools::arith_derive::linear_certificate::tests::the_montmul_system_stays_within_default_budgets_at_widths_4_to_9 ... ok

test result: ok. 1003 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.76s

cap.sh: group=1158522 rc=0 sampled_group_peak_rss_kb=71108 max_process_vmhwm_kb=397984
```

### 4c. Full suite under the 12G cap (saved to `.bench/xcii615/full.log`)

Command:

```console
$ tools/cap.sh 12G -- cargo test --offline --no-fail-fast > .bench/xcii615/full.log 2>&1; tail -20 .bench/xcii615/full.log
```

Verbatim output:

```text
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests tekmerion

running 9 tests
test src/tools/holes.rs - tools::holes::Search (line 1022) ... ignored
test src/tools/dropin.rs - tools::dropin::IdentityBoundComparison (line 2987) - compile ... ok
test src/tools/arith_derive/lift.rs - tools::arith_derive::lift::ZeroCarryWitness (line 313) - compile fail ... ok
test src/tools/dropin.rs - tools::dropin::IdentityBoundComparison (line 2977) - compile fail ... ok
test src/tools/arith_derive/sum.rs - tools::arith_derive::sum::Evidence (line 1856) - compile fail ... ok
test src/tools/arith_derive/sum.rs - tools::arith_derive::sum::DischargedObligation (line 2008) - compile fail ... ok
test src/tools/arith_derive/lift.rs - tools::arith_derive::lift::InitialCarry (line 480) - compile fail ... ok
test src/tools/dropin.rs - tools::dropin::DiagnosticComparison (line 2914) - compile fail ... ok
test src/tools/verdict.rs - tools::verdict (line 18) - compile fail ... ok

test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.03s

error: 1 target failed:
    `--test evidence_lifecycle`
cap.sh: group=1180050 rc=101 sampled_group_peak_rss_kb=528512 max_process_vmhwm_kb=406272
```

The only failing test in the log:

```text
1678:test regenerated_dimensions_reproduce_the_hand_guided_row ... FAILED
1727:test result: FAILED. 24 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.61s
1729:error: test failed, to rerun pass `--test evidence_lifecycle`
```

The two `xcii228_sealed_freeze` tests remained ignored as documented:

```text
3229:test the_freeze_is_deterministic ... ignored, expected-red until the next release/freeze refresh (2026-12-14): frozen.json pins the 0.5.1 engine and Cargo.lock
3230:test the_frozen_artifacts_are_preserved_by_content_id ... ignored, expected-red until the next release/freeze refresh (2026-12-14): artifact store lacks the current descriptor's engine digests
```

**Why `evidence_lifecycle` failed.** This is the emitter-source census
staleness caused by editing any `src/**/*.rs` file, not a certificate failure.
`tools/evidence_dimensions.py` hashes `Cargo.toml`, `Cargo.lock` and every
`src/**/*.rs` into `emitter_source_identity()`; the census records
`emitter_source_sha256 = ec896dea9ef3b8dd21e19a4bfede48dfd6cb9e87d745cdeb3ada064b699f2848`
in `research/axis-a/current-emission.csv`, while the current tree reports:

```text
current_source 483b4d4a6a800b12f19701d9984676442c5d7826d4d7bc33508c7bc95ecce43f
```

so the 226 rows become `unknown` instead of `yes=226 no=46 unknown=0` and the
test's assertion at `tests/evidence_lifecycle.rs:194` fails. The census refresh
(`tools/emission_census.py`, as done in XCII.613) is outside this brief —
`research/axis-a/**` is explicitly forbidden — so the stale census is left
unrefreshed and recorded here. The same failure was recorded in
`research/receipts/xcii604-certificate-budgets.md` after that `src/` edit.

### 4d. Clippy

Command:

```console
$ cargo clippy --offline --all-targets -- -D warnings 2>&1 | tail -10
```

Verbatim output:

```text
Checking tekmerion v0.5.2 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.55s
```

### 4e. Receipt lint

Command:

```console
$ python3 tools/receipt_lint.py 2>&1 | tail -5
```

Verbatim output (after writing this receipt):

```text
  corrected xcii576-p384-witness.md
  corrected xcii582-dev-recurrence.md
  corrected xcii583-benchmark-folds.md
  corrected xcii589-montmul-core.md
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

### 4f. Working-tree status

```console
$ git --no-optional-locks status --short
 M src/tools/arith_derive/linear_certificate.rs
?? research/receipts/xcii615-certificate-budgets-widths.md
$ git --no-pager diff --stat
 src/tools/arith_derive/linear_certificate.rs | 83 ++++++++++++++++++++++++++++++++++++++++++++++++
 1 file changed, 83 insertions(+)
```

(The untracked receipt is this new file; `git diff --stat` does not include it
until it is added/committed by the orchestrator.)

## 5. Files changed

- `src/tools/arith_derive/linear_certificate.rs`: added `Certificate::eliminations`
  and `Certificate::fill_in` read-only counters (zero on a budget stop) and the
  width 4–9 default-budget sweep test.
- `research/receipts/xcii615-certificate-budgets-widths.md`: this receipt.

## 6. Unverified / limits

- Only the default `Budgets` were exercised across widths 4–9. No reduced or
  raised budget was swept at these widths, so where exactly a refusal would fire
  at widths 4–9 was not measured beyond the observed counts vs ceiling ratios.
- `Certificate::eliminations` and `Certificate::fill_in` count completed work on
  a successful search; on a budget stop `find_certificate_*` returns `Err`, and
  the `find_certificate` wrapper's `from_budget` certificate reports `0`/`0` for
  both counters rather than the partial work. No attempt was made to expose
  partial-work counts on refusal.
- The maximum intermediate coefficient bit-length reached during the width 4–9
  runs was not separately measured/exposed; we only know the
  `MaxCoefficientBits` budget (65 536) did not fire.
- No proof build or kernel step was run; this task only runs the Rust linear
  certificate finder.
- `evidence_lifecycle` remains red solely because the emitter-source census is
  stale after the `src/` edit and `research/axis-a/**` was forbidden; the other
  24 tests in that target and all other targets passed.
