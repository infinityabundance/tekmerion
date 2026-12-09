# XCII.259 — accumulator words ordered by decoded significance (T11.44.8.1)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- HEAD at start: `04baa32` ("XCII.258: extract the reusable store-conservation
  constructor")
- Deliverable: order the three accumulator words (`low`, `mid`, `high`) by the
  decoded carry chain rather than by the `StateRoleMap::registers` `BTreeMap`
  key, prove the ARM `bignum_madd` answer is byte-identical, and add a permuted
  regression test.
- **Result, in one line: the emitter now sorts the accumulator words by their
  first write in the decoded body; the ARM `bignum_madd` tactic is byte-identical
  (`sha256 9b72b5a0…c5f2d0`, `470313` bytes), the permuted test fails on the
  pre-fix tree and passes on the fixed tree, and the full suite and clippy are
  clean.**

## 1. The defect

`inner_padown_close_checked` collected the three `RegisterRole::Word` roles by
iterating `roles.registers`, a `BTreeMap` keyed by the lowercase register token
(`x6`, `x7`, `x8`).  It then took `word_writes.first()`, `.get(1)` and `.get(2)`
to be `low_reg`, `mid_reg`, `high_reg`.  On ARM `madd` the key order
(`x6 < x7 < x8`) coincides with the significance order of the
`adds`/`adcs`/`adc` chain, so the bug was invisible.  A compiler that allocated
the low word to `x19` and the high word to `x3` would have had the emitter read
the accumulator back-to-front (`X19, X3, X7` by key instead of `X19, X7, X3` by
significance).

## 2. The change (`src/tools/emit.rs`, +15/−1)

`first_write(token)` already returns the position of the token's first write in
the decoded inner body (`body_start..body.inner.1`), with `body_len + 1` for a
word never written.  The fix sorts the collected pairs by that position, using
the register token only as a deterministic tie-break, before assigning
`low`/`mid`/`high`:

```diff
-    let word_writes: Vec<(String, usize)> = roles
+    let mut word_writes: Vec<(String, usize)> = roles
         .registers
         .iter()
         .filter_map(|(token, role)| match role {
             arith_derive::RegisterRole::Word { register } => {
                 Some((register.clone(), first_write(token)))
             }
             _ => None,
         })
         .collect();
+    // XCII.259 (T11.44.8.1): the accumulator words are ordered by *significance*
+    // -- the carry chain's low/mid/high words -- which is a decoded fact, not a
+    // property of the register token.  That order is the order in which the
+    // body's `adds`/`adcs`/`adc` sequence first writes each word (the same chain
+    // the prologue fixes).  The previous code read `roles.registers` in its
+    // `BTreeMap` key order; on ARM `madd` that happens to coincide with the
+    // significance order (`x6 < x7 < x8`), but it is a latent bug: a compiler
+    // that put the low word in `x19` and the high word in `x3` would have been
+    // read back-to-front.  Sort on the decoded first-write position; the
+    // register token is only a deterministic tie-break for two words first
+    // written at the same step.
+    word_writes.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
+    // These fallbacks are only for a *missing* word role (a non-`madd` body),
+    // never for reordering a complete set of three.
     let low_reg = word_writes
```

The `X6`/`X7`/`X8` defaults are unchanged and still fire only when fewer than
three word roles exist.  No other emitter surface was touched: the madd answer,
the zero-trip freeze, coverage, kernels, `arith_derive`, sealed artefacts, HOL
sources, the prelude and `.bench/` are untouched.

## 3. The decoded-order rule

For each `RegisterRole::Word`, the significance key is

```text
first_write(token) = the 1-based index within the decoded inner body of the
                     first step whose destination operand is `token`,
                     or body_len + 1 if the body never writes it.
```

The three words are sorted ascending by that key; ties (including the
never-written case) break on the register token.  This is the order in which the
carry chain (`adds` -> low, `adcs` -> mid, `adc` -> high) first writes the
words, so the rendered `low`/`mid`/`high` follow encoded significance, not
register names.  On the real ARM `madd` body the first writes are `x6` at step 5,
`x7` at step 6 and `x8` at step 7, so the sorted result is `X6, X7, X8`, exactly
the previous key order.

## 4. The permuted regression test (`tests/xcii259_semantic_ordering.rs`)

The test reuses the scaffolding of `tests/xcii245_zero_trip.rs` and
`tests/xcii251_madd_fence.rs`: the same decoded `bignum_madd` disassembly, the
same composed `outer`/`summation`, and the same `KernelPlan`/`BodyDecomposition`.
It then rewrites the decoded accumulate destinations so significance and name
order disagree:

- prologue `0x14 adds x6, x6, x8` -> `adds x19, x19, x8`;
- prologue `0x1c adc x8, xzr, xzr` -> `adc x3, xzr, xzr`;
- inner `0x60 adds x6, x6, x13` -> `adds x19, x19, x13`;
- inner `0x68 adc x8, x8, xzr` -> `adc x3, x3, xzr`;
- `0x64 adcs x7, x7, x11` stays the middle word.

The roles are `x19 -> X19` (low), `x7 -> X7` (middle), `x3 -> X3` (high).  The
`BTreeMap` key order is `x19 < x3 < x7`, so a name-ordered emitter emits
`X19, X3, X7`; decoded significance emits `X19, X7, X3`.  Three assertions pin
the prologue register list, the zero-trip register list, and the 192-bit
accumulator close (the `s1` hypothesis and the `EXISTS_TAC` witness list).

Negative control: with the pre-fix `src/tools/emit.rs` restored, all three
tests fail with

```text
test the_accumulator_close_uses_the_significance_order ... FAILED
test the_prologue_regs_follow_the_decoded_significance ... FAILED
test the_zero_trip_regs_follow_the_decoded_significance ... FAILED

test result: FAILED. 0 passed; 3 failed; 0 ignored; 0 measured; 0 filtered out
```

The fix was then re-applied and the tests pass.

## 5. Acceptance evidence

### 5.1 Byte-identical madd

```text
$ tools/cap.sh 12G -- cargo build --offline --bin emit
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.84s
cap.sh: group=1530067 rc=0 sampled_group_peak_rss_kb=783260 max_process_vmhwm_kb=868740

$ TEKMERION_STRICT_ZT=1 target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/x245b.tactic
wrote /tmp/x245b.tactic mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=470313

$ sha256sum /tmp/x245b.tactic
9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0  /tmp/x245b.tactic
```

Matches the required `9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0`
at `470313` bytes.

### 5.2 Required test set

```text
$ tools/cap.sh 12G -- cargo test --offline --test xcii259_semantic_ordering \
    --test xcii245_zero_trip --test xcii251_madd_fence --test tools_emit
     Running tests/tools_emit.rs (target/debug/deps/tools_emit-44a3c087a55bd137)
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.20s

     Running tests/xcii245_zero_trip.rs (target/debug/deps/xcii245_zero_trip-d302b390ad71346e)
test the_strict_and_break_flags_default_off ... ok
test the_recorded_capture_closes_and_the_evaluator_admits_it ... ok
test the_noop_control_breaks_the_final_step ... ok
test strict_zero_trip_is_unguarded ... ok
test the_zero_trip_close_is_ghosted_and_guarded ... ok
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/xcii251_madd_fence.rs (target/debug/deps/xcii251_madd_fence-540b986e47d99455)
test a_short_prologue_does_not_get_the_close ... ok
test a_non_pair_prologue_does_not_get_the_close ... ok
test the_real_madd_plan_gets_the_decoded_closes ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/xcii259_semantic_ordering.rs (target/debug/deps/xcii259_semantic_ordering-65aa1c26d351c1de)
test the_prologue_regs_follow_the_decoded_significance ... ok
test the_zero_trip_regs_follow_the_decoded_significance ... ok
test the_accumulator_close_uses_the_significance_order ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=1533964 rc=0 sampled_group_peak_rss_kb=26572 max_process_vmhwm_kb=26572
```

### 5.3 Full suite

```text
$ tools/cap.sh 12G -- cargo test --offline   # rc=0
$ grep -c '^test result: ok' /tmp/xcii259_full_test.log
173
$ grep -c 'FAILED' /tmp/xcii259_full_test.log
0
```

Every `test result:` line reports `0 failed`; the run exited `rc=0`.

### 5.4 Clippy

```text
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 12.23s
cap.sh: group=1528782 rc=0 sampled_group_peak_rss_kb=1578848 max_process_vmhwm_kb=781120
```

### 5.5 Diff

```text
$ git --no-pager diff --stat
 TODO.md           |  8 ++++++--
 src/tools/emit.rs | 16 +++++++++++++++-
 2 files changed, 21 insertions(+), 3 deletions(-)
```

`TODO.md` was already modified in the working tree before this task began (it
was `M` at the first `git status`, at `04baa32`); it is not part of this change
and was left untouched.  This change is `src/tools/emit.rs` only, plus the new
`tests/xcii259_semantic_ordering.rs` (untracked).

---

## Repository-state correction (T11.64.10, appended)

<!-- receipt-state-lint: corrected -->
The earlier sentence calling `tests/xcii259_semantic_ordering.rs` untracked is
historical and is superseded by this appended record. Checked with `git log` and
`git ls-files`:

- `git ls-files tests/xcii259_semantic_ordering.rs` lists the file: it is tracked.
- It entered the repository in commit `33e0264` ("XCII.259: accumulator
  significance from the decoded carry chain, not register names"), the same commit
  that added this receipt.
- Current repository state is generated, not typed: run `tools/receipt_state.sh`
  after the commit. The historical text above is unchanged (append-only).
