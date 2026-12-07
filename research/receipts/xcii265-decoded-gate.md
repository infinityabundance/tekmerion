# XCII.265 — the decoded `adds`/`adcs` carry-chain gate (T11.49.2.2)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; **no commit, no push** — the orchestrator commits)
- Base HEAD: `777581818121d073ca067d40a545a78bb14aac85`
- Scope: replace the literal
  `prologue_accumulated == vec![2, 3] && prologue_len >= 4` gate at the two
  prologue/zero-trip close sites with a predicate derived from the decoded step
  stream, **without changing any emitted byte**.
- **Result, in one line: the madd answer is byte-identical**
  (`sha256 9b72b5a0…c5f2d0`, `470313` bytes), the fence tests and the full suite
  pass (`1639` passed, `0` failed), and clippy is clean with `-D warnings`.

Only `src/tools/emit.rs` was modified (plus this receipt). The madd answer, the
freeze, coverage, kernel files, `arith_derive`, sealed artifacts, HOL sources,
the prelude and `.bench/` were not touched.

## 1. The defect

`src/tools/emit.rs` selected both the prologue accumulator close and the
zero-trip close on the literal gate

```
prologue_accumulated == vec![2, 3] && prologue_len >= 4
```

at the prologue site (`inner_padown_close_checked`, `acc_close`) and the
zero-trip site (`prologue_shaped_for_accumulator_close`).  The `[2, 3]`/`4`
constants are a step-shape literal: they encode "the accumulating prologue steps
are a consecutive `adds`/`adcs` pair and a plain top `adc` follows".  The audit
`research/audits/xcii251-madd-template-audit.md` §5.2 (item 2) requires that gate
to be derived from the decoded steps.

## 2. The decoded rule and the predicate

The predicate `decoded_pair_carry_gate` is true iff:

1. the prologue's accumulating steps — the decoded
   `BodyDecomposition::accumulate` set, expressed in prologue-relative indices
   and with the plain `adc xN, xzr, xzr` removed — have a consecutive first two
   steps, and
2. those two steps decode to mnemonic `adds` followed by `adcs`, and
3. the prologue step immediately after the pair decodes to a plain top-carry
   `adc` with **three** operands whose last two are both `xzr`.

Every input is the decoded `Step.mnemonic` / `Step.operands` stream and the
decoded prologue range (`body.prologue`, `body.inner`); no step index is
hard-coded.  The trailing `adc` need not appear in `accumulate`: the accumulator
deliberately skips it (its written value is just the incoming carry flag).

Source (`src/tools/emit.rs`, immediately before `inner_padown_close_checked`):

```rust
/// XCII.265 (T11.49.2.2): the decoded `adds`/`adcs` carry-chain gate.
///
/// The prologue accumulator close and the zero-trip close both consume the carry
/// ghosts the prologue's `adds`/`adcs` pair leaves, and both assume the trailing
/// plain top-carry `adc xN, xzr, xzr`.  This predicate replaces the literal
/// `prologue_accumulated == vec![2, 3] && prologue_len >= 4` gate: it is true iff
///
///   * the first two accumulating prologue steps are consecutive and decode to
///     `adds` then `adcs`, and
///   * the prologue step immediately after them decodes to a plain top-carry
///     `adc` with three operands whose last two are both `xzr`.
///
/// `prologue_acc_steps` is the decoded `BodyDecomposition::accumulate` set
/// expressed in prologue-relative indices (the `relative(body.prologue)` set).
/// The trailing `adc` need not be in that set: the accumulator skips it (its
/// written value is just the incoming carry flag).  Everything is read from the
/// decoded mnemonics/operands and the prologue range; no step index is
/// hard-coded.
fn decoded_pair_carry_gate(
    steps: &[derive::Step],
    body: &arith_derive::BodyDecomposition,
    prologue_acc_steps: &[usize],
) -> bool {
    let prologue_len = body.inner.0.saturating_sub(body.prologue.0);
    // The decoded step at prologue-relative index `k` (1-based), if in range.
    let prologue_step = |k: usize| -> Option<&derive::Step> {
        if k == 0 || k > prologue_len {
            return None;
        }
        let abs = body.prologue.0 + k - 1;
        steps.get(abs.saturating_sub(1))
    };
    // The plain top-carry `adc xN, xzr, xzr` adds no addend, only the incoming
    // carry, so it is not one of the accumulating steps.
    let is_plain_adc = |step: &derive::Step| -> bool {
        step.mnemonic.eq_ignore_ascii_case("adc")
            && step.operands.len() == 3
            && step.operands[1].eq_ignore_ascii_case("xzr")
            && step.operands[2].eq_ignore_ascii_case("xzr")
    };
    let mut accumulating: Vec<usize> = prologue_acc_steps
        .iter()
        .copied()
        .filter(|&k| (1..=prologue_len).contains(&k))
        .filter(|&k| prologue_step(k).is_some_and(|s| !is_plain_adc(s)))
        .collect();
    accumulating.sort_unstable();
    accumulating.dedup();
    let first = match accumulating.first() {
        Some(&k) => k,
        None => return false,
    };
    let second = match accumulating.get(1) {
        Some(&k) => k,
        None => return false,
    };
    // The first two accumulating steps must be consecutive `adds` then `adcs`.
    if second != first + 1 {
        return false;
    }
    let adds = match prologue_step(first) {
        Some(step) => step,
        None => return false,
    };
    let adcs = match prologue_step(second) {
        Some(step) => step,
        None => return false,
    };
    if !adds.mnemonic.eq_ignore_ascii_case("adds") || !adcs.mnemonic.eq_ignore_ascii_case("adcs") {
        return false;
    }
    // The next prologue step must be the plain top-carry `adc xN, xzr, xzr`.
    prologue_step(second + 1).is_some_and(is_plain_adc)
}
```

At both sites the literal gate is replaced by the predicate; the zero-trip site
keeps its existing `AND` with the decoded write footprint
(`decode_store_footprint`):

```rust
// prologue accumulator close (inside the decoded b.ls split)
let acc_close = if decoded_pair_carry_gate(steps, body, &prologue_acc_steps) { … };

// zero-trip close
let prologue_shaped_for_accumulator_close =
    decoded_pair_carry_gate(steps, body, &prologue_acc_steps);
let zero_tail = match (prologue_shaped_for_accumulator_close, store_footprint) { … };
```

The now-redundant per-site `prologue_accumulated` recomputation (and its inline
`plain_adc` closure) was removed; the decision logic lives in the one predicate.

On the real `bignum_madd` slice the decoded prologue is
`prologue = (5, 20)`, `inner = (21, 29)`, `accumulate = [6, 7, 8, 22, 23, 24]`.
In prologue-relative indices that is `[2, 3, 4]`; relative `2` is
`adds x6, x6, x8`, `3` is `adcs x7, x7, xzr`, and `4` is the plain
`adc x8, xzr, xzr` — so the predicate is true and selects exactly the closes it
selected before.

## 3. Byte-identity evidence

```
$ tools/cap.sh 12G -- cargo build --offline --bin emit
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.06s
cap.sh: group=1797547 rc=0 sampled_group_peak_rss_kb=899328 max_process_vmhwm_kb=970356

$ TEKMERION_STRICT_ZT=1 target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/x245d.tactic
wrote /tmp/x245d.tactic mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=470313

$ sha256sum /tmp/x245d.tactic
9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0  /tmp/x245d.tactic

$ wc -c /tmp/x245d.tactic
470313 /tmp/x245d.tactic
```

Both the digest and the byte count match the brief's expected values
(`9b72b5a0…c5f2d0`, `470313` bytes).  The change is therefore emission-neutral on
the madd plan.

## 4. Fence evidence

The fence (`tests/xcii251_madd_fence.rs`) exercises three plans through the
public `inner_padown_close_checked`:

| plan | `prologue` | `accumulate` | predicate | expected |
|---|---|---|---|---|
| real `madd` | `(5, 20)` | `[6, 7, 8, 22, 23, 24]` | true | close emitted |
| non-pair | `(5, 20)` | `[8, 22, 23, 24]` | false | no close |
| short prologue | `(18, 20)` | `[19, 20, 22, 23, 24]` | false | no close |

The non-pair plan leaves one prologue-relative accumulate step (the plain
`adc`), and the short-prologue plan's first two prologue-relative accumulate
steps decode to `lsl`/`add`, not `adds`/`adcs`; both fail the predicate, so both
still receive no close.  The targeted command:

```
$ tools/cap.sh 12G -- cargo test --offline \
    --test xcii245_zero_trip --test xcii251_madd_fence \
    --test xcii175_remainder --test xcii205_pointwise_run --test tools_emit
...
     Running tests/tools_emit.rs
running 15 tests … test result: ok. 15 passed; 0 failed
     Running tests/xcii175_remainder.rs
running 3 tests … test result: ok. 3 passed; 0 failed
     Running tests/xcii205_pointwise_run.rs
running 5 tests … test result: ok. 5 passed; 0 failed
     Running tests/xcii245_zero_trip.rs
running 5 tests … test result: ok. 5 passed; 0 failed
     Running tests/xcii251_madd_fence.rs
running 3 tests … test result: ok. 3 passed; 0 failed
cap.sh: group=1711846 rc=0 sampled_group_peak_rss_kb=5804636 max_process_vmhwm_kb=2948272
```

## 5. New unit tests

`src/tools/emit.rs` gained a `#[cfg(test)] mod decoded_pair_carry_gate_tests`
with three tests over the decoded slice:

- `the_madd_shape_is_true` — true for `[2, 3, 4]` and for `[2, 3]` (the trailing
  plain `adc` is read from the stream, not required in the set).
- `a_non_adds_adcs_pair_is_false` — false for `[1, 2, 3]` (the first two
  accumulating steps are `ldr`/`adds`), for `[4]` (only the trailing plain
  `adc`), and for `[2]` (no consecutive partner).
- `a_non_plain_top_adc_is_false` — a three-step prologue where the top step is
  `adc x8, xzr, xzr` is true, and where it is `adc x8, x8, xzr` is false.

```
$ tools/cap.sh 12G -- cargo test --offline --lib decoded_pair_carry_gate_tests
running 3 tests
test tools::emit::decoded_pair_carry_gate_tests::a_non_plain_top_adc_is_false ... ok
test tools::emit::decoded_pair_carry_gate_tests::a_non_adds_adcs_pair_is_false ... ok
test tools::emit::decoded_pair_carry_gate_tests::the_madd_shape_is_true ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 453 filtered out
```

The test scans in `tests/tools_arith_derive.rs::the_emit_path_uses_the_shared_close`
assert `!emit.rs.contains("fn madd_")`; the helpers here are named
`decoded_slice`/`decoded_body`, so that assertion still holds (and the test
passes).

## 6. Full suite and clippy

```
$ tools/cap.sh 12G -- cargo test --offline    # final tree
test result: FAILED  → 0 occurrences
non-"0 failed" result lines → 0
total_passed = 1639
```

```
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.66s
cap.sh: group=1797955 rc=0 sampled_group_peak_rss_kb=1673616 max_process_vmhwm_kb=726204
```

## 7. Diff

```
$ git --no-pager diff --stat
 src/tools/emit.rs | 234 +++++++++++++++++++++++++++++++++++++++-------------
 1 file changed, 195 insertions(+), 39 deletions(-)
```

No other tracked file changed.  The receipt is added under
`research/receipts/`.  Nothing was committed or pushed.
