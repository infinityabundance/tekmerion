# XCII.258 (T11.46.3.1) — the reusable store-conservation constructor

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- HEAD at task start and end: `5082248ab4563a4ca43dc9788224773da51b1594`
- **Result, in one line: the zero-trip store-conservation close is now a named
  constructor selected from the decoded destination write footprint, the refactor
  is byte-identical for the `madd` plan (`9b72b5a0…`, 470313 B), all six
  published anchors are byte-identical, the full suite is `0 FAILED`, and clippy
  is clean.**

The hard acceptance held, so the refactor landed and this receipt is the positive
result. Nothing in `arith_derive`, coverage, the freeze, the sealed artifacts, the
HOL sources, the prelude, or `.bench/` changed.

## 1. What changed (only `src/tools/emit.rs`)

The fixed [`MADD_ZERO_TRIP_CLOSE_TEMPLATE`] text is unchanged. Around it:

- **`WriteFootprint`** — the typed decoded write the close conserves:

  ```rust
  struct WriteFootprint {
      base: String,           // destination array base register (x1)
      index_register: String, // register indexing the stored limb (x9, the outer counter)
      index_expr: String,     // loop-body index expression the close renders (i)
      stride_bytes: usize,    // byte stride decoded from the store's lsl #3 (8)
  }
  ```

- **`StoreConservation<'a>`** — the render inputs:

  ```rust
  struct StoreConservation<'a> {
      dest_pointer: &'a str,      // "word z"
      dest_index_expr: &'a str,   // "i"
      store_state: &'a str,       // s11
      post_state: &'a str,        // s15
      entry_state: &'a str,       // z0
      limb_ghost_expr: &'a str,   // Rghost definition
      low_reg: &'a str,           // decoded accumulator low word
      mid_reg: &'a str,           // decoded accumulator mid word
      write_footprint: &'a WriteFootprint,
  }
  ```

- **`decode_store_footprint(kernel, steps, outer) -> Option<WriteFootprint>`** —
  the decoded selection predicate (see §2), with the helper
  `indexed_store_operand` parsing `[base, index, lsl #n]`.
- **`store_conservation_close(plan, roles, footprint, conservation) -> String`** —
  the reusable renderer. It is the old substitution body moved out of the
  wrapper; the replacement order and every substituted value are identical.
- **`zero_trip_conservation_close`** is now a thin wrapper that builds a
  `StoreConservation` from the decoded plan and the selected `WriteFootprint`
  and calls `store_conservation_close`.
- **Call site** (`inner_padown_close_checked`): the old
  `let zero_close_available = prologue_accumulated == vec![2, 3] && prologue_len >= 4;`
  is replaced by

  ```rust
  let prologue_shaped_for_accumulator_close =
      prologue_accumulated == vec![2, 3] && prologue_len >= 4;
  let store_footprint = decode_store_footprint(kernel, steps, outer);
  let zero_tail = match (prologue_shaped_for_accumulator_close, store_footprint) {
      (true, Some(footprint)) => { /* build the close */ }
      _ => format!("{zero_conserv} THEN ASM_REWRITE_TAC[]"),
  };
  ```

## 2. The decoded write-footprint selection

`decode_store_footprint` reads the `OuterIndexRelation` the outer composition
already derived from the CFG (`outer.certificate.contract.index`) and the decoded
step stream, and returns a footprint only when:

1. the destination store is pinned to the outer counter
   (`index.dest_index == index.outer_counter`);
2. exactly one decoded `str` writes the destination base at that index
   (`base == index.store_base && index_register == index.dest_index`);
3. that store is a scaled limb store (`lsl #n`, `stride_bytes = 1 << n > 0`).

A second destination store, a missing store, or an unindexed/unscaled store
returns `None`. In the `madd` slice the single store is
`str x6, [x1, x9, lsl #3]`, so the footprint decodes to base `x1`, index register
`x9`, index expression `i`, stride `8`.

The legacy prologue gate is **retained as a necessary condition** and ANDed with
the footprint check; it was not loosened:

```text
zero close  <=>  prologue_accumulated == [2,3] && prologue_len >= 4
                 && decode_store_footprint(..).is_some()
```

Thus a plan without the destination-limb store cannot get the close, and the
near-miss fence tests (`xcii251_madd_fence`) still suppress it.

## 3. Hard acceptance 1 — the `madd` bytes are identical

```text
$ TEKMERION_STRICT_ZT=1 target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/x245.tactic
...
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=88494 outer_composed=true summed=["X10"]
wrote /tmp/x245.tactic mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=470313
$ sha256sum /tmp/x245.tactic
9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0  /tmp/x245.tactic
$ wc -c /tmp/x245.tactic
470313 /tmp/x245.tactic
```

The SHA and size are exactly the required `9b72b5a0…` / 470313 B.

## 4. Hard acceptance 2 — the six published anchors

The anchor commands from `research/receipts/xcii105-live-adjudication.md` §6.1 and
`xcii109-derive-correctness.md` §5.2 were run against the rebuilt bins:

```text
$ target/debug/emit     --task arm.bignum_add.BIGNUM_ADD_CORRECT        --mode answer --out ...
$ target/debug/emit     --task arm.bignum_sub.BIGNUM_SUB_CORRECT        --mode answer --out ...
$ target/debug/emit_x86 --task x86.bignum_add.BIGNUM_ADD_CORRECT        --mode answer --out ...
$ target/debug/emit_x86 --task x86.bignum_sub.BIGNUM_SUB_CORRECT        --mode answer --out ...
$ target/debug/emit_x86 --task x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT --mode answer --out ...
$ target/debug/emit_x86 --task x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT --mode answer --out ...
$ sha256sum /tmp/xcii258_anchor_*.tactic
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.tactic          (376129 B)
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.tactic          (376644 B)
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.tactic          (372319 B)
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.tactic          (376452 B)
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.tactic  (373177 B)
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.tactic  (377206 B)
```

All six match the published identities and byte counts.

## 5. Hard acceptance 3 — targeted regression tests

```text
$ tools/cap.sh 12G -- cargo test --offline --test xcii245_zero_trip --test xcii251_madd_fence --test xcii175_remainder --test xcii205_pointwise_run
...
     Running tests/xcii175_remainder.rs (...)
running 3 tests
test the_hand_written_ghost_is_no_longer_used_on_the_madd_path ... ok
test the_remainder_and_the_weighted_recurrence_are_derived ... ok
test the_discovered_decomposition_replays_exactly ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/xcii205_pointwise_run.rs (...)
running 5 tests
test the_decomposition_dispatches_nsum_delete_on_the_beta_redex ... ok
test the_outer_witness_remains_goal_derived ... ok
test the_three_direct_conjuncts_remain_emitted ... ok
test the_decomposition_instantiates_only_remaining_type_variables ... ok
test the_pre_store_limb_literal_survives_the_guard ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

     Running tests/xcii245_zero_trip.rs (...)
running 5 tests
test the_recorded_capture_closes_and_the_evaluator_admits_it ... ok
test the_strict_and_break_flags_default_off ... ok
test strict_zero_trip_is_unguarded ... ok
test the_zero_trip_close_is_ghosted_and_guarded ... ok
test the_noop_control_breaks_the_final_step ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

     Running tests/xcii251_madd_fence.rs (...)
running 3 tests
test the_real_madd_plan_gets_the_decoded_closes ... ok
test a_short_prologue_does_not_get_the_close ... ok
test a_non_pair_prologue_does_not_get_the_close ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=1441857 rc=0 sampled_group_peak_rss_kb=6098992 max_process_vmhwm_kb=3291096
```

`tools/cap.sh 12G -- cargo test --offline --test tools_emit` (the pin that includes
`arm_answers_are_byte_identical`):

```text
running 15 tests
...
test arm_answers_are_byte_identical ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.37s

cap.sh: group=1444709 rc=0 sampled_group_peak_rss_kb=277648 max_process_vmhwm_kb=255892
```

## 6. Hard acceptance 4 — the full suite

```text
$ tools/cap.sh 12G -- cargo test --offline
...
--- FAILED count ---
0
--- ok count ---
172
--- cap line ---
cap.sh: group=1474481 rc=0 sampled_group_peak_rss_kb=267832 max_process_vmhwm_kb=236296
```

`rc=0`, `0` `test result: FAILED` lines, `172` `test result: ok` lines. (An
earlier identical run before the counting re-run reported `cap.sh: group=1444951
rc=0 …`.)

## 7. Hard acceptance 5 — clippy

```text
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 5.84s
cap.sh: group=1478480 rc=0 sampled_group_peak_rss_kb=3039308 max_process_vmhwm_kb=1140380
```

Clean, `rc=0`.

## 8. Hard acceptance 6 — the diff is small

```text
$ git --no-pager diff --stat
 src/tools/emit.rs | 212 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++---------
 1 file changed, 186 insertions(+), 26 deletions(-)
```

The edit was spliced programmatically with anchored `str.replace` after the
documented whole-file reflow was reverted (`git checkout -- src/tools/emit.rs`);
the final diff is 186/26, not a whole-file reflow.

## 9. Resources (`AGENTS.md` §7a)

At task start:

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          45          37           0          41          79
Swap:            125          53          72
```

Before the final validation runs:

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          40          60           0          24          84
Swap:            125          61          64
```

Every build/test/clippy command ran through `tools/cap.sh 12G`, one process at a
time. The highest sampled group peak was the first full-suite run
(`sampled_group_peak_rss_kb=10233252`, under the 12 G cap); no cap fired.

## 10. Files changed

```text
 M src/tools/emit.rs                              (structs, constructor, selection)
?? research/receipts/xcii258-store-constructor.md (this file)
```

No commit and no push were made; the tree is left for the orchestrator.

## 11. Stop condition

The byte-identical emission was achieved, so the refactor was kept. The `madd`
artifact, all six anchors, the targeted pins, the full suite, and clippy all pass
with the numbers above. No test, coverage, freeze, kernel, HOL source, prelude or
`.bench/` artifact was changed.
