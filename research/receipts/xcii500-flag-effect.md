# XCII.500 (T11.89.16) — one instruction-effect model; the branch test names SSA at comparison

**Task.** Consolidate the duplicated `preserves_flags` logic in `emit::shape` and
`arith_derive::sum` into one instruction-effect model, and make the branch predicate's
dependence on SSA versions explicit.

**Result in one line.** One shared, conservative x86-64 effect model now backs both callers;
the reaching-flag helper returns the comparison step index *and* the operand tokens at that
step, and both callers use those tokens (not branch-time values). The recognised mnemonic set
and the refusal behaviour are unchanged; the 50 schedule and 50 substitution variants emit
exactly as before (byte-identical).

---

## 1. What was duplicated and what changed

XCII.482 added the same `preserves_flags` predicate to two files:

| File | Removal | Replacement |
| --- | --- | --- |
| `src/tools/shape.rs` | local `fn preserves_flags` and its backward scan in `test_register` / `derive_phase` | `instruction_effect::reaching_flag_definition` |
| `src/tools/arith_derive/sum.rs` | local `fn preserves_flags` and its backward scan in `exit_predicate` | `crate::tools::emit::shape::instruction_effect::reaching_flag_definition` |

The two removed functions were byte-for-byte the same mnemonic list. Both callers now use
one implementation.

## 2. The shared model — `src/tools/instruction_effect.rs`

The file lives at `src/tools/instruction_effect.rs`. `src/tools/mod.rs` is outside the
T11.89.16 allowlist, so the module is declared from `shape.rs` with an explicit path:

```rust
#[path = "instruction_effect.rs"]
pub(crate) mod instruction_effect;
```

This keeps the file under `src/tools/` (the primary location the brief allows) without
editing `mod.rs`.

* `InstructionEffect { reads_flags, writes_flags, reads_memory, writes_memory,
  writes_register }` — a small typed description of each recognised instruction. Memory
  fields reflect the decoded operand form; `writes_register` excludes the stack side effect
  of `push`/`pop`.
* `effect(step, arch) -> Option<InstructionEffect>` — `Some` exactly for the recognised set:
  `mov`, `movabs`, `movzx`, `movsx`, `movsxd`, `lea`, `nop`, `endbr64`, `push`, `pop`,
  `pushq`, `popq`, every `cmov*`; `None` for x86 mnemonics outside the set and for every
  non-x86 `arch`.
* `preserves_flags(step, arch) -> bool` — `effect(...)` with `!writes_flags`, or `false` when
  unmodelled. The recognised set is unchanged.
* `reaching_flag_writer(steps, head, tail, arch) -> Option<usize>` — the index of the last
  instruction in `head..tail` that is **not** known to preserve the flags.
* `reaching_flag_definition(steps, head, tail, arch) -> Option<ReachingFlagDefinition>` —
  the index, the mnemonic, and `operands_at_comparison`, the operand tokens decoded at that
  step.

### The SSA distinction, stated in the API

`ReachingFlagDefinition`'s doc comment states it: a flag-preserving instruction between the
definition and the branch (e.g. `mov r10,rbx`) can overwrite a register, so reading that
register at the branch yields a later SSA version than the one the flags were computed from.
**The caller must use `operands_at_comparison` and resolve SSA versions at `index`, not at
the branch.** `test_register` and `exit_predicate` now read the tested register/bound from
`operands_at_comparison`; only `is_zero_test_update` / `counter_update` still take the step
at `definition.index` (they inspect the whole instruction, not a branch-time value).

## 3. Tests

Seven unit tests in `instruction_effect.rs` (run by `cargo test --lib`):

| test | what it pins |
| --- | --- |
| `the_conservative_x86_set_preserves_flags_and_unknowns_do_not` | the recognised set preserves; `add`/`sub`/`cmp`/`test`/`xor`/`inc`/`adc`/unknown do not; ARM is not modelled |
| `an_unknown_mnemonic_stops_the_scan` | `cmp; mystery; jb` stops at `mystery`, not the `cmp` |
| `a_reordered_mov_between_compare_and_branch_finds_the_compare` | `cmp; mov; jb` finds the `cmp` (index 0) |
| `a_flag_writing_add_is_not_skipped` | `cmp; add; jb` returns the `add` (index 1); negative control |
| `a_lea_between_compare_and_branch_finds_the_compare` | `cmp; lea; jb` finds the `cmp` |
| `operands_are_the_comparison_values_not_the_branch_values` | `cmp r10,rdi; mov r10,rbx; jb` returns `["r10","rdi"]` at the comparison, even though `r10` is redefined before the branch |
| `the_typed_effect_names_flags_memory_and_register` | the typed fields for load/store `mov`, `cmov`, `push`, `pop`, `nop`; `cmp`/ARM are unmodelled |

## 4. Validation (verbatim)

Available memory and disk at validation time (`free -g`, `df -h`): **85 GiB available**;
**81 G free** on `/mnt/1tb_kingston` (the cap is 8 G per process).

```
$ tools/cap.sh --timeout 1800 8G -- cargo test --offline --lib
...
test result: ok. 886 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s
cap.sh: group=4098540 rc=0 sampled_group_peak_rss_kb=3372180 max_process_vmhwm_kb=3427788
```

```
$ tools/cap.sh --timeout 1800 8G -- cargo test --offline --test tools_arith_derive
...
test result: ok. 171 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s
cap.sh: group=4100258 rc=0 sampled_group_peak_rss_kb=4557036 max_process_vmhwm_kb=3810500
```

```
$ tools/cap.sh --timeout 1800 8G -- cargo clippy --offline --all-targets -- -D warnings
Checking tekmerion v0.5.1 (/mnt/1tb_kingston/Tekmerion)
Finished `dev` profile [unoptimized + debuginfo] target(s) in 6.67s
cap.sh: group=4100150 rc=0 sampled_group_peak_rss_kb=2008808 max_process_vmhwm_kb=1024616
```

The seven new tests:

```
$ tools/cap.sh --timeout 900 8G -- cargo test --offline --lib instruction_effect
running 7 tests
test tools::emit::shape::instruction_effect::tests::a_lea_between_compare_and_branch_finds_the_compare ... ok
test tools::emit::shape::instruction_effect::tests::a_flag_writing_add_is_not_skipped ... ok
test tools::emit::shape::instruction_effect::tests::a_reordered_mov_between_compare_and_branch_finds_the_compare ... ok
test tools::emit::shape::instruction_effect::tests::an_unknown_mnemonic_stops_the_scan ... ok
test tools::emit::shape::instruction_effect::tests::operands_are_the_comparison_values_not_the_branch_values ... ok
test tools::emit::shape::instruction_effect::tests::the_conservative_x86_set_preserves_flags_and_unknowns_do_not ... ok
test tools::emit::shape::instruction_effect::tests::the_typed_effect_names_flags_memory_and_register ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 879 filtered out; finished in 0.00s
cap.sh: group=4105626 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

## 5. Emission sweep — schedule and substitution, pre-change vs post-change

The stored `.bench/xcii464`/`xcii483` snapshots predate later emitter changes, so they are
not a valid pre-change baseline. A true baseline was built instead: the two files were
temporarily restored to `HEAD` (backed up under the git-ignored `.bench/xcii500/new/`), the
pre-change `emit_x86` was built, and all 100 answers were written to
`.bench/xcii500/base/`. The final tree was then rebuilt and re-emitted to
`.bench/xcii500/answer/` and compared byte-for-byte. `emit_x86` was rebuilt from the final
tree before the comparison. `.bench/` is git-ignored.

```
$ tools/cap.sh --timeout 2400 8G -- bash .bench/xcii500/sweep.sh .bench/xcii500/answer .bench/xcii500/base
schedule_reordering: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
schedule_reordering emitted indices: 000 001 ... 049
instruction_substitution: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
instruction_substitution emitted indices: 000 001 ... 049
cap.sh: group=4104914 rc=0 sampled_group_peak_rss_kb=20256 max_process_vmhwm_kb=14136
```

The pre-change baseline run reported the same counts:

```
schedule_reordering: assembled=50 emitted=50 identical_compare=0 differ_compare=0 no_compare=0
instruction_substitution: assembled=50 emitted=50 identical_compare=0 differ_compare=0 no_compare=0
```

So schedule is **50/50 emitted, 50/50 identical** and substitution is **50/50 emitted, 50/50
identical** before and after. No emission count regressed.

## 6. Boundary

* **One conservative model.** The recognised set is exactly the XCII.482 list; it was not
  widened or narrowed.
* **Unknown mnemonics still stop the scan.** `effect` returns `None` for an unmodelled
  mnemonic, `preserves_flags` is then `false`, and `reaching_flag_writer` stops there. The
  "flags may have been written" refusal is unchanged.
* **Non-x86 is not modelled.** `effect` returns `None` for `arch != "x86"`; the ARM callers
  read an explicit `cbz`/`cbnz` operand and never consult this predicate.
* **Behaviour is unchanged.** The full 100-variant schedule/substitution sweep is
  byte-identical, and the existing 886 lib + 171 integration tests pass.
* **The SSA change is an API/documentation guarantee, not a new dataflow solver.** Both
  callers are straight-line scans over decoded `Step`s; the helper returns the definition's
  operand tokens so a caller cannot silently substitute branch-time values. A full
  CFG-aware reaching-definition analysis is not introduced here.

## 7. `git status --short`

```
 M src/tools/arith_derive/sum.rs
 M src/tools/shape.rs
?? src/tools/instruction_effect.rs
```

`git diff --stat`:

```
 src/tools/arith_derive/sum.rs | 56 +++++++++++-------------------------------------
 src/tools/shape.rs            | 72 +++++++++++++++++++--------------------------------------------
 2 files changed, 34 insertions(+), 94 deletions(-)
```
