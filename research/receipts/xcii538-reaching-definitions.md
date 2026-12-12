# XCII.538 (T11.91.6 + T11.91.7) — typed reaching-definition outcomes and CFG-aware value definitions

**Task.** Replace the silent straight-line fallback in `reaching_flag_definition_in_cfg`
with explicit outcomes, and complete CFG-aware value definitions: a comparison operand
defined differently on two incoming paths is `PathDependent`, not a guessed value.

**Result in one line.** `reaching_flag_definition_in_cfg` now returns a typed
`ReachingDefinition` (`Unique` / `PathDependent` / `Undefined` / `Unsupported`) that every
call site matches; path-dependence is refused with a residual naming the incoming paths and
is never resolved by a linear scan; compared operands are resolved through the CFG with an
explicit `Merge` node and loop-safe `LoopCarried` back-edge contributions. The standard x86
`madd` answer is byte-identical (`ac6c4c0e…ca927`, 169177 B) and all 100 sweep answers are
byte-identical to `.bench/xcii521/sweep.json` (`DIFFS: 0`).

Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging` (not switched, not committed, not
pushed). No HOL run.

---

## 1. Typed outcomes (T11.91.6)

All new code is in `src/tools/instruction_effect.rs`; the three call sites pass the CFG they
already build.

```rust
pub(crate) enum ReachingDefinition {
    Unique(FlagDefinition),
    PathDependent(Vec<GuardedDefinition>),
    Undefined,
    Unsupported,
}
```

* `FlagDefinition` (renamed from `ReachingFlagDefinition`) carries `index`, `mnemonic`,
  `operands_at_comparison`, the new `value_definitions`, and `operand_versions`.
* `GuardedDefinition` records the incoming `path` (predecessor block), the `guard`
  (the predecessor's conditional terminator, when it has one) and the `definition` on it.
* `ReachingFlagDefinitions::outcome` classifies the branch:
  * a read flag with no backward writer → `Undefined`;
  * one distinct defining instruction for every flag → resolve its operands with
    `reaching_definition_at` (below);
  * more than one distinct defining instruction (a clobbered join, or flags read from
    different instructions) → `PathDependent`, one guarded definition per definition.
* `reaching_flag_definition_in_cfg(steps, cfg, branch, arch)` no longer takes `head` and no
  longer falls back. A branch condition the flag model does not decode (an ARM `b.ne`, an
  x86 `loop`) returns `Unsupported`.

A call site that needs a single definition must handle every variant. Path-dependence is
refused, never linearised:

* `src/tools/arith_derive/sum.rs::exit_predicate` returns
  `LoopDomainRefusal::NoConditionalExit` whose `detail` names the paths through
  `describe_paths` (e.g. ``block 0 defines `cmp`@0; block 1 defines `add`@2``).
* `src/tools/shape.rs::test_register` returns `None`; `::derive_phase` keeps the branch as
  the test rather than naming one incoming path's compare.

`Unsupported` is the only place a caller may opt into the straight-line scan, and the choice
is explicit and visible:

```rust
ReachingDefinition::Unsupported => reaching_flag_definition(steps, head, tail, arch),
```

This preserves the ARM loops (`b.ne` is not in `ConditionCode::from_mnemonic`, so the CFG
flag step is `Unsupported`), which previously reached the same scan only through the silent
fallback. The scan is documented as the non-CFG fallback and marked `#[allow(dead_code)]`.

## 2. CFG-aware value definitions (T11.91.7)

```rust
pub(crate) enum ValueDefinition {
    Written { index: usize },
    Entry,
    Merge(Vec<GuardedValueDefinition>),
    LoopCarried { path: usize, definition: Box<ValueDefinition> },
    Unsupported,
}
```

`reaching_value_definition` scans the operand's block backwards for the last write, then
follows predecessor edges:

* a join is an explicit `Merge`, one `GuardedValueDefinition` per incoming edge;
* a loop back-edge (`EdgeKind::BackEdge`) is recorded as `LoopCarried` and excluded from
  merge equality, so the walk terminates and a loop-carried counter is not mistaken for a
  divergent acyclic join;
* a DFS path stack bounds the walk.

`operand_versions` is derived from this resolution, not from counting earlier writes in
instruction order:

* `0` is the entry value, `index + 1` is the instruction at `index`;
* a merge whose acyclic incoming definitions agree has that shared version;
* a merge whose acyclic definitions disagree makes the whole result `PathDependent`;
* a loop-carried contribution is ignored for equality (the acyclic value is single-valued).

`reaching_definition_at` resolves every operand at the unique flag-defining instruction and
returns `Unique`, `PathDependent` (per-arm definitions substituted into the guarded record)
or `Unsupported`.

## 3. Tests (six controls)

In `src/tools/instruction_effect.rs`, plus one in `src/tools/shape.rs`:

| test | control |
| --- | --- |
| `a_diamond_with_one_reaching_value_is_unique_and_merge_equal` | (a) both arms carry the same pre-diamond `mov`; the join is an explicit `Merge` whose incoming versions are equal → `Unique` / merge-equal |
| `a_diamond_with_different_values_is_path_dependent` + `a_path_dependent_loop_test_is_refused_by_the_call_site` | (b) the arms write `r10` differently → `PathDependent` naming both arms; `test_register` returns `None` |
| `a_loop_carried_value_is_loop_safe_and_does_not_diverge` | (c) `mov; header: cmp; jae; add; jmp header` → `Unique`; the back edge is an explicit `LoopCarried`; a second walk is identical (terminates) |
| `a_flag_preserving_instruction_in_an_intervening_block_finds_the_compare` | (d) `cmp; jmp L; mov; L: jb` still finds the `cmp` |
| `a_flag_clobber_in_an_intervening_block_is_path_dependent` | (e) `cmp; jmp L; add; L: jb` → `PathDependent` naming `cmp@0` and `add@2` (not resolved to the `add`) |
| `a_redefined_operand_keeps_the_comparison_version_not_the_branch_version` | (f) `cmp; mov r10,rbx; jb` uses the compare-time entry version `0`, while the branch-time value is the `mov` at version `2` |
| `a_path_dependent_loop_test_is_refused_by_the_call_site` | (b) at the real call site: the divergent diamond is refused; the merge-equal diamond names `R10` |

The pre-existing `per_flag_definitions_follow_the_branch_condition` and the straight-line
controls remain. `the_cfg_scan_agrees_with_the_straight_line_scan_on_existing_shapes`
compares the observable fields, because the CFG result additionally carries value
definitions.

## 4. Validation (verbatim)

Environment (`free -g`): **104 GiB available** (gate is ≥24 G). Every cargo command ran
through `tools/cap.sh --timeout 1200 8G`, sequentially.

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          20          94           0          11         104
Swap:            125          28          96
```

```
$ tools/cap.sh --timeout 1200 8G -- cargo test --offline --lib
test result: ok. 947 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s
cap.sh: group=4072329 rc=0 sampled_group_peak_rss_kb=3399660 max_process_vmhwm_kb=3451808
```

```
$ tools/cap.sh --timeout 1200 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 176 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
cap.sh: group=4073967 rc=0 sampled_group_peak_rss_kb=6819760 max_process_vmhwm_kb=3415168
```

```
$ tools/cap.sh --timeout 1200 8G -- cargo clippy --offline --all-targets -- -D warnings
Checking tekmerion v0.5.1 (/mnt/1tb_kingston/Tekmerion)
Finished `dev` profile [unoptimized + debuginfo] target(s) in 6.55s
cap.sh: group=4076719 rc=0 sampled_group_peak_rss_kb=1988360 max_process_vmhwm_kb=1014988
```

The six controls:

```
$ tools/cap.sh --timeout 1200 8G -- cargo test --offline --lib instruction_effect
running 15 tests
test tools::emit::shape::instruction_effect::tests::a_diamond_with_different_values_is_path_dependent ... ok
test tools::emit::shape::instruction_effect::tests::a_diamond_with_one_reaching_value_is_unique_and_merge_equal ... ok
test tools::emit::shape::instruction_effect::tests::a_flag_preserving_instruction_in_an_intervening_block_finds_the_compare ... ok
test tools::emit::shape::instruction_effect::tests::a_flag_clobber_in_an_intervening_block_is_path_dependent ... ok
test tools::emit::shape::instruction_effect::tests::a_lea_between_compare_and_branch_finds_the_compare ... ok
test tools::emit::shape::instruction_effect::tests::a_flag_writing_add_is_not_skipped ... ok
test tools::emit::shape::instruction_effect::tests::a_reordered_mov_between_compare_and_branch_finds_the_compare ... ok
test tools::emit::shape::instruction_effect::tests::a_loop_carried_value_is_loop_safe_and_does_not_diverge ... ok
test tools::emit::shape::instruction_effect::tests::an_unknown_mnemonic_stops_the_scan ... ok
test tools::emit::shape::instruction_effect::tests::operands_are_the_comparison_values_not_the_branch_values ... ok
test tools::emit::shape::instruction_effect::tests::a_redefined_operand_keeps_the_comparison_version_not_the_branch_version ... ok
test tools::emit::shape::instruction_effect::tests::per_flag_definitions_follow_the_branch_condition ... ok
test tools::emit::shape::instruction_effect::tests::the_conservative_x86_set_preserves_flags_and_unknowns_do_not ... ok
test tools::emit::shape::instruction_effect::tests::the_cfg_scan_agrees_with_the_straight_line_scan_on_existing_shapes ... ok
test tools::emit::shape::instruction_effect::tests::the_typed_effect_names_flags_memory_and_register ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 932 filtered out; finished in 0.00s
```

```
$ tools/cap.sh --timeout 1200 8G -- cargo test --offline --lib a_path_dependent_loop_test_is_refused_by_the_call_site
test tools::emit::shape::tests::a_path_dependent_loop_test_is_refused_by_the_call_site ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 946 filtered out; finished in 0.00s
```

## 5. Non-regression (deliverable 4)

```
$ tools/cap.sh --timeout 600 8G -- ./target/debug/emit_x86 \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT \
    --query .bench/xcii339/x86madd/query.txt \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --mode answer --out /tmp/madd.t11916b.answer
madd_rc=0
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  /tmp/madd.t11916b.answer
169177 /tmp/madd.t11916b.answer
```

```
$ tools/cap.sh --timeout 1200 8G -- python3 .bench/xcii503/sweep.py \
    /mnt/1tb_kingston/Tekmerion/target/debug/emit_x86 /tmp/sweep.t11916b.json
$ python3 -c '... compare to .bench/xcii521/sweep.json ...'
variants: 100
DIFFS: 0
```

## 6. Boundary and honest interpretation

* **Path-dependence is surfaced, not linearised.** `PathDependent` is refused at every call
  site; the straight-line scan is reachable only from the explicit `Unsupported` arm.
* **ARM / unmodelled conditions.** `ConditionCode::from_mnemonic` is x86-only. ARM `b.ne`
  (and any unmodelled x86 condition) is `Unsupported`; the call sites opt into the labelled
  non-CFG scan, which is exactly the behaviour the old silent fallback produced, so the ARM
  answers are unchanged. This is the one legitimate fallback path and it is visible in the
  typed result.
* **Multi-flag divergence.** A branch that reads two flags defined by different instructions
  (e.g. CF from `cmp`, ZF from `inc`) is reported as `PathDependent` with one guarded
  definition per defining instruction; this is a scope note, not a claim that the two writes
  are on different predecessor blocks.
* **A path with no reaching definition is not separately flagged.** The per-flag writer set
  records the writers that exist; a path that reaches the entry with no writer does not add a
  sentinel. This is the pre-existing boundary of the backward writer walk and is unchanged
  here. It did not affect the 100-variant sweep or `madd`.
* **No formatting churn.** `src/tools/shape.rs` is edited in place (4 hunks); it was not
  reformatted wholesale.

## 7. Files and git state

Changed (allowed):

```
 M src/tools/arith_derive/sum.rs
 M src/tools/instruction_effect.rs
 M src/tools/shape.rs
```

New receipt: `research/receipts/xcii538-reaching-definitions.md`.

```
$ git --no-optional-locks status --short
 M src/tools/arith_derive/sum.rs
 M src/tools/instruction_effect.rs
 M src/tools/shape.rs

$ git --no-pager diff --stat
 src/tools/arith_derive/sum.rs   |  43 +++-
 src/tools/instruction_effect.rs | 778 ++++++++++++++++++++++++++++++++++++++++++++++++++++--------
 src/tools/shape.rs              |  82 +++++-
 3 files changed, 793 insertions(+), 110 deletions(-)
```

No commit, no push, no branch switch. `TODO.md` was not touched. No HOL run.
