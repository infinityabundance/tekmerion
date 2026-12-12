# XCII.531 (T11.89.16) — one flag-preservation predicate and CFG-aware reaching flag definitions

**Task.** Confirm the duplicated `preserves_flags` predicate has one implementation
on the typed instruction-effect model, and extend the flag lookup from a straight-line
adjacency scan to a CFG-aware backward dataflow that names the defining instruction(s)
of the flags a branch reads.

**Result in one line.** The conservative flag-preservation predicate remains a single
implementation in `src/tools/instruction_effect.rs`, and a new CFG-aware lookup walks
the decoded control-flow graph backwards through intervening blocks, returning the
per-flag defining instruction(s) with the compared operands' SSA/state versions at the
comparison point. The standard x86 `madd` answer is byte-identical
(`ac6c4c0e…ca927`, 169177 B) and all 100 sweep answers are byte-identical to
`.bench/xcii521/sweep.json` (`DIFFS: 0`).

Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging` (not switched, not
committed, not pushed). No HOL runs.

---

## 1. Path correction

The brief names `src/tools/arith_derive/shape.rs`; no such file exists. The structure
classifier is `src/tools/shape.rs` (declared as `emit::shape` by
`src/tools/emit.rs`). The edits below are on that file. `src/tools/arith_derive/sum.rs`
and `src/tools/instruction_effect.rs` are at the paths the brief names.

## 2. One flag-preservation implementation (deliverable 1)

XCII.500 had already moved the predicate onto the typed model. This task verified the
tree contains no second copy: the only definition of `preserves_flags` is
`src/tools/instruction_effect.rs`, built on `InstructionEffect::preserves_flags`
(`!writes_flags`), with `effect(...) == None` treated as "does not preserve". Both
callers import from that one module:

| caller | import |
| --- | --- |
| `src/tools/shape.rs` | `instruction_effect::reaching_flag_definition_in_cfg` |
| `src/tools/arith_derive/sum.rs` | `crate::tools::emit::shape::instruction_effect::reaching_flag_definition_in_cfg` |

The recognised mnemonic set and the refusal rule are unchanged: an unknown mnemonic has
no `effect` entry, so `preserves_flags` is `false` and a backward scan stops there.

## 3. CFG-aware reaching flag definitions (deliverable 2)

All new code is in `src/tools/instruction_effect.rs`; the callers pass the CFG they
already build.

* `reaching_flag_definitions(steps, cfg, branch, arch)` decodes the branch condition
  with `ConditionCode::from_mnemonic` and takes its read set (`ConditionCode::reads`:
  `CF`, `ZF`, `SF`, `OF`, `PF` as required by the condition).
* For each flag, `reaching_writers_for_flag` walks **blocks**, not just indices:
  * it scans the branch's own block from the branch down to its leader;
  * if the flag is not defined there, it follows every predecessor edge and scans each
    predecessor block in full (its terminator executes before the edge is taken);
  * a `(block, upper)` visited set bounds the walk across loop back edges;
  * the result is the sorted set of step indices that define the flag on some backward
    path.
* The per-flag write test `writes_flag` first honours the conservative
  `preserves_flags` set, then uses the authoritative `x86_flag_model` for x86. An
  instruction outside that model is a possible writer of **every** flag, so an unknown
  instruction still stops the scan. Non-x86 sets are not modelled and are treated the
  same way.
* `ReachingFlagDefinitions::unique_definition` returns a single definition only when
  every flag the branch reads resolves to the same instruction. Otherwise it returns
  `None`.
* `reaching_flag_definition_in_cfg(steps, cfg, branch, head, arch)` is the caller
  entry point: it uses the CFG result when a unique definition exists and otherwise
  falls back to the original straight-line `reaching_flag_definition`. The fallback is
  what preserves each call site's existing conservative behaviour on shapes the graph
  does not resolve single-valuedly.

### SSA/state version at the comparison

`ReachingFlagDefinition` now carries `operand_versions`, the SSA/state version of each
operand token counted at `index` (the number of earlier instructions that write that
token as a register destination). A flag-preserving instruction between the comparison
and the branch may rewrite a compared register, so its branch-time version differs. The
branch predicate must use `operands_at_comparison` and `operand_versions` — both
resolved at the comparison — never the branch-time tokens. Test (d) below pins this.

## 4. Tests (deliverable 3)

New unit tests in `src/tools/instruction_effect.rs` (run by `cargo test --lib`):

| test | control |
| --- | --- |
| `the_cfg_scan_agrees_with_the_straight_line_scan_on_existing_shapes` | (a) consolidation is behaviour-preserving: `cmp;mov;jb`, `cmp;lea;jb`, `cmp;add;jb`, `cmp;mystery;jb`, `dec;jne` all resolve identically under the CFG and straight-line scans |
| `a_flag_preserving_instruction_in_an_intervening_block_finds_the_compare` | (b) positive: `cmp; jmp L; mov; L: jb` finds the `cmp` across the intervening block |
| `a_flag_clobber_in_an_intervening_block_stops_the_scan` | (c) negative: `cmp; jmp L; add; L: jb` yields CF writers `{0,2}`, no unique definition, and the fallback stops at the `add` |
| `a_redefined_operand_keeps_the_comparison_version_not_the_branch_version` | (d) reordered dependency: `cmp r10,rdi; jmp L; mov r10,rbx; L: jb` names `r10@0,rdi@0` at the compare; the branch-time `r10` version is `1` |
| `per_flag_definitions_follow_the_branch_condition` | `jb` (CF) names the `cmp` while `jne` (ZF) names an interleaved `inc` |

The five existing XCII.500 tests remain.

## 5. Validation (verbatim)

Environment at validation time (`free -g`): **97 GiB available** (gate is ≥24 G).
Every cargo command ran through `tools/cap.sh --timeout 1200 8G`, sequentially.

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          27          96           0           2          97
Swap:            125          48          77
```

```
$ tools/cap.sh --timeout 1200 8G -- cargo test --offline --lib
test result: ok. 925 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.38s
cap.sh: group=3149407 rc=0 sampled_group_peak_rss_kb=2872420 max_process_vmhwm_kb=2911248
```

```
$ tools/cap.sh --timeout 1200 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 173 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.32s
cap.sh: group=3151139 rc=0 sampled_group_peak_rss_kb=5971908 max_process_vmhwm_kb=3357228
```

```
$ tools/cap.sh --timeout 1200 8G -- cargo clippy --offline --all-targets -- -D warnings
Checking tekmerion v0.5.1 (/mnt/1tb_kingston/Tekmerion)
Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.13s
cap.sh: group=3154202 rc=0 sampled_group_peak_rss_kb=2290288 max_process_vmhwm_kb=910444
```

The 12 instruction-effect tests:

```
$ tools/cap.sh --timeout 600 8G -- cargo test --offline --lib instruction_effect
test tools::emit::shape::instruction_effect::tests::the_conservative_x86_set_preserves_flags_and_unknowns_do_not ... ok
test tools::emit::shape::instruction_effect::tests::the_typed_effect_names_flags_memory_and_register ... ok
test tools::emit::shape::instruction_effect::tests::an_unknown_mnemonic_stops_the_scan ... ok
test tools::emit::shape::instruction_effect::tests::a_flag_writing_add_is_not_skipped ... ok
test tools::emit::shape::instruction_effect::tests::a_lea_between_compare_and_branch_finds_the_compare ... ok
test tools::emit::shape::instruction_effect::tests::operands_are_the_comparison_values_not_the_branch_values ... ok
test tools::emit::shape::instruction_effect::tests::a_reordered_mov_between_compare_and_branch_finds_the_compare ... ok
test tools::emit::shape::instruction_effect::tests::a_redefined_operand_keeps_the_comparison_version_not_the_branch_version ... ok
test tools::emit::shape::instruction_effect::tests::a_flag_clobber_in_an_intervening_block_stops_the_scan ... ok
test tools::emit::shape::instruction_effect::tests::per_flag_definitions_follow_the_branch_condition ... ok
test tools::emit::shape::instruction_effect::tests::a_flag_preserving_instruction_in_an_intervening_block_finds_the_compare ... ok
test tools::emit::shape::instruction_effect::tests::the_cfg_scan_agrees_with_the_straight_line_scan_on_existing_shapes ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 913 filtered out; finished in 0.00s
```

## 6. Non-regression (deliverable 4)

Standard x86 `madd` answer, built from this tree:

```
$ tools/cap.sh --timeout 600 8G -- ./target/debug/emit_x86 \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT \
    --query .bench/xcii339/x86madd/query.txt \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --mode answer --out /tmp/madd.flags.answer
madd_rc=0
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  /tmp/madd.flags.answer
169177 /tmp/madd.flags.answer
```

The required 100-variant sweep, compared digest-for-digest against
`.bench/xcii521/sweep.json`:

```
$ tools/cap.sh --timeout 1200 8G -- python3 .bench/xcii503/sweep.py \
    /mnt/1tb_kingston/Tekmerion/target/debug/emit_x86 /tmp/sweep.flags.json
cap.sh: group=3156173 rc=0 sampled_group_peak_rss_kb=36520 max_process_vmhwm_kb=22204

variants: 100
DIFFS: 0
```

## 7. Boundary

* **One implementation.** There is no second `preserves_flags`; the typed
  `InstructionEffect` is the only source.
* **Unknown still stops.** An unmodelled mnemonic writes every flag, so the backward
  scan stops at it; the callers keep their refusal.
* **CFG walk is added, not assumed.** The branch block is scanned first, then every
  predecessor edge. Ambiguous joins and unresolved flags return `None`, and the caller
  falls back to the old straight-line scan, so behaviour on existing shapes is
  unchanged.
* **Behaviour is unchanged.** `madd` and all 100 sweep answers are byte-identical;
  925 lib and 173 integration tests pass; clippy is clean.

## 8. Files and git state

Changed (allowed):

```
 M src/tools/arith_derive/sum.rs
 M src/tools/instruction_effect.rs
 M src/tools/shape.rs
```

`TODO.md` was already modified when this task began (it is on the forbidden list) and
was not touched here.

```
$ git --no-optional-locks status --short
 M TODO.md
 M src/tools/arith_derive/sum.rs
 M src/tools/instruction_effect.rs
 M src/tools/shape.rs

$ git --no-pager diff --stat
 TODO.md                         |  12 ++
 src/tools/arith_derive/sum.rs   |  16 ++-
 src/tools/instruction_effect.rs | 416 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++--
 src/tools/shape.rs              |  36 ++++--
 4 files changed, 450 insertions(+), 30 deletions(-)
```

No commit, no push, no branch switch. No HOL run.
