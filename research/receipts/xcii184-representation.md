# xcii184 — representation provenance and typed constructors

Task: T11.40.5 (decoded relations carry a checkable derivation; the remainder's
provenance is machine-readable) and T11.40.6 (typed constructors; domain-partition
discovery with the preservation derived).

Branch: `staging`. All paths below are relative to the repository root.

## What changed

- `src/tools/arith_derive/remainder.rs`
  - `Derivation` (`Discovered`, `Fallback`, `Unchecked(String)`,
    `Unsupported(String)`) and `DerivationRecord`.
  - `DerivationRecord::check` applies the recorded relabelling to the decoded
    originals and compares with `LinearEquation::same_as`; it also checks
    `carrier_in - carrier_out - step = 0` and records
    `carrier_combination = [("carrier_in", 1), ("carrier_out", -1), ("step", -1)]`.
  - `relabel_relation` substitutes names and memory elements; a typed `PartialSum`
    keeps its structure, so the substitution cannot coerce it into a bare name.
  - `MaddRelations` gains `pub derivation: DerivationRecord`, computed inside
    `decoded_madd_relations`.
  - `RemainderGhost::construction()` returns `Discovered`/`Fallback`; `is_derived`
    is unchanged and the emitted text is unchanged.
- `src/tools/arith_derive/construct.rs` (new)
  - `Constructor` with exactly `WeightedSum`, `DomainPartition`, `FrozenValue`,
    `TransitionPotential`; each has `rule()` and `admissible()`.
  - `FrozenValue` refuses without a provenance.
  - `TransitionPotential::check_step` (exposed as `Constructor::check_step`)
    replays `Σ coefficients[i] * generator_term[i]` and rejects a mismatch.
  - `PreservationObligation`, `NonOverlapCertificate`,
    `DomainPartitionDiscovery`, `discover_domain_partition`.
- `src/tools/arith_derive/mod.rs`: `mod construct;` + `pub use construct::*;`.
- `tests/xcii184_representation.rs` (new): the seven required behaviours plus one
  test that runs the derivation check on the **real** decoded `madd` slice.

Design decision for the unsupported case: `DomainPartitionDiscovery::conclusion`
is `Option<LinearEquation>`. Without a valid `NonOverlapCertificate` it is `None`
and `construction` is `Unsupported(reason)`; the conclusion is not produced. This
is documented on the field and in `discover_domain_partition`.

## Derivation-check outcome (T11.40.5.1)

Positive result. On the real `madd` slice the recorded relabelling reproduces both
constructed relations exactly and the carrier identity holds. Captured with
`cargo test --test xcii184_representation -- --nocapture`:

```
madd derivation: DerivationRecord { relabelling: [("x6@0", "carried_in_low"), ("x7@0", "carried_in_high"), ("x6@1", "carried_out_low"), ("x7@1", "carried_out_high"), ("x6@N", "carried_sum_low"), ("x7@N", "carried_sum_high"), ("x1[x9]", "x1[x9]"), ("x1[x9]'", "x1[x9]'"), ("x8@0", "top_in"), ("x8@N", "carried_sum_top")], step_check: Ok(()), inner_check: Ok(()), carrier_check: Ok(()), carrier_combination: [("carrier_in", 1), ("carrier_out", -1), ("step", -1)], construction: Discovered }
```

No `Unchecked`/`Unsupported` reason applies to the real relations. Negative
results are exercised only as tests: a deliberately wrong relabelling is recorded
as `Unchecked` (`tests/xcii184_representation.rs`, test 7), and a missing
non-overlap certificate is recorded as `Unsupported` (test 2).

## Resource checks

Before the first build (`free -g`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          16          98           0          11         109
Swap:            125          23         101
```

Before the first build (`cat /proc/pressure/memory`):

```
some avg10=0.00 avg60=0.31 avg300=0.40 total=1042032909
full avg10=0.00 avg60=0.29 avg300=0.38 total=1033835286
```

After the final runs (`free -g`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          16          98           0          11         108
Swap:            125          23         101
```

After the final runs (`cat /proc/pressure/memory`):

```
some avg10=0.27 avg60=1.76 avg300=0.87 total=1044897693
full avg10=0.27 avg60=1.72 avg300=0.84 total=1036579914
```

Disk at start: `/dev/nvme1n1p1 1.3T 1.1T 161G 88% /mnt/1tb_kingston`.

## Commands and cap lines (verbatim)

Only one build ran at a time. Long commands ran through `tools/cap.sh`.

`cargo check --offline --lib` (success):

```
cap.sh: group=747959 rc=0 sampled_group_peak_rss_kb=25224 max_process_vmhwm_kb=25224
```

`cargo test --offline --test xcii184_representation` (first synthetic run):

```
cap.sh: group=750430 rc=0 sampled_group_peak_rss_kb=5640836 max_process_vmhwm_kb=2848368
```

`cargo test --offline --test xcii184_representation -- --nocapture` (real madd check):

```
cap.sh: group=753003 rc=0 sampled_group_peak_rss_kb=451296 max_process_vmhwm_kb=359060
```

Full suite, logged to `.bench/xcii184-test.log`:

```
cap.sh: group=763539 rc=0 sampled_group_peak_rss_kb=340036 max_process_vmhwm_kb=315180
```

Clippy:

```
cap.sh: group=767293 rc=0 sampled_group_peak_rss_kb=1783028 max_process_vmhwm_kb=881500
```

An earlier `cargo check --lib` failed with `E0277` because the relabelling used a
`Quantity` where a register string was required; the code now reads
`contract.accumulator.get(2)`. That failure is not part of the final state:

```
cap.sh: group=747719 rc=101 sampled_group_peak_rss_kb=755980 max_process_vmhwm_kb=732756
```

## Test results (verbatim)

`tests/xcii184_representation.rs`:

```
running 8 tests
test a_frozen_value_needs_provenance ... ok
test a_transition_potential_replays_its_step ... ok
test a_relabelling_is_checked_and_a_wrong_one_is_recorded ... ok
test the_four_constructors_have_distinct_admissible_rules ... ok
test the_domain_partition_concludes_the_whole_array_difference ... ok
test the_remainder_ghost_records_its_construction ... ok
test without_non_overlap_the_partition_is_unsupported ... ok
test the_real_madd_relations_carry_a_checked_derivation ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

Whole workspace (`cargo test --offline`): 117 test binaries reported
`test result: ok`, with

```
total_passed=1371 total_ignored=7
```

The doc-test binary:

```
running 9 tests
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.64s
```

No `FAILED`, no `failures:`, no panics in the log (the only line matching
`panicked` is the passing test name `hand_built_ill_typed_terms_are_refused_not_panicked`).

## Clippy (verbatim)

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 11.96s
```

`cargo clippy --offline --all-targets -- -D warnings` exit code: `0`.

## Formatting

```
rustfmt --edition 2021 --check src/tools/arith_derive/construct.rs \
  src/tools/arith_derive/remainder.rs src/tools/arith_derive/mod.rs \
  tests/xcii184_representation.rs
```

produced no diff (exit 0). No pre-existing code was reformatted.

## git diff --stat

```
 src/tools/arith_derive/mod.rs       |   2 +
 src/tools/arith_derive/remainder.rs | 241 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 2 files changed, 243 insertions(+)
```

Untracked additions (`git status --short`):

```
?? research/receipts/xcii184-representation.md
?? src/tools/arith_derive/construct.rs
?? tests/xcii184_representation.rs
```

All changes are additions; no existing test was weakened or deleted, and no file
outside the permitted list was touched.

## Not done / notes

- `partition.rs` was not modified; no change was needed.
- The `DerivationRecord` field set is the requested one plus
  `carrier_combination`, to record the exact coefficients of the carrier check.
- `Constructor::WeightedSum` and `Constructor::DomainPartition` carry the minimum
  fields needed to state their rule and side condition; the deliverable specified
  fields only for `FrozenValue` and `TransitionPotential`.
- No commit or push was made; the orchestrator owns git.

---

## Repository-state correction (T11.64.10, appended)

<!-- receipt-state-lint: corrected -->
The earlier sentence "No commit or push was made; the orchestrator owns git" is
historical and is superseded by this appended record. Checked with `git log` and
`git ls-files`:

- The receipt itself is tracked: it entered the repository in commit `8282e7c`
  ("XCII.184: derived decoded relations, typed constructors, and domain-partition
  discovery (T11.40.5, T11.40.6)").
- `git show --stat 8282e7c` lists the delivered files:
  `research/receipts/xcii184-representation.md`,
  `src/tools/arith_derive/construct.rs`, `src/tools/arith_derive/mod.rs`,
  `src/tools/arith_derive/remainder.rs`, `tests/xcii184_representation.rs`.
- Current repository state is generated, not typed: run `tools/receipt_state.sh`
  after the commit. The historical text above is unchanged (append-only).
