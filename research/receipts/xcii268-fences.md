# XCII.268 — the two remaining §5.2 fences (T11.49.2.3 / T11.49.2.4)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; **no commit, no push** — the orchestrator commits)
- Base HEAD: `a07c26425a06bb9c0be1e37b89ccc9096b9ea4bd`
  (`XCII.267: accumulator significance from the carry dependency graph`)
- Scope: apply audit item 3 (register fallbacks) and audit item 1 (the
  `csel`/`b.ls` idiom shape gate) from
  `research/audits/xcii251-madd-template-audit.md` §5.2, **without changing any
  emitted byte for `bignum_madd`**.
- **Result, in one line: the madd answer is byte-identical**
  (`sha256 9b72b5a0…c5f2d0`, `470313` bytes), the `bignum_add` anchor is
  unchanged (`fec6d538…ef51e5`, `376129` bytes), the targeted tests pass, the
  full suite is `1663` passed / `0` failed, and clippy is clean with
  `-D warnings`.

Only `src/tools/emit.rs` was modified (plus the new test file and this
receipt). The madd answer, the freeze, coverage, `arith_derive`, sealed
artifacts, HOL sources, the prelude and `.bench/` were not touched.

## 1. FENCE 1 (T11.49.2.4) — refuse instead of defaulting

The accumulator close selected its low/mid/high words with `unwrap_or_else`
fallbacks to `X6`/`X7`/`X8`, so a body whose role map did not expose three
ordered `RegisterRole::Word` entries silently received a `madd`-shaped close
over registers it never decoded (audit §5.2 row 16).  `inner_padown_close_checked`
already returns `Result<String, EmitError>`, so the fallbacks are replaced by a
typed refusal via `ok_or_else(...)?`:

```rust
    // XCII.268 (T11.49.2.4): the accumulator close needs three ordered word
    // roles.  Refuse rather than default to `X6`/`X7`/`X8` when the role map
    // does not expose them: the old fallbacks let a non-`madd` body emit a
    // `madd`-shaped close over registers it never decoded (5.2 row 16).
    let low_reg = ordered
        .first()
        .cloned()
        .ok_or_else(|| {
            EmitError::Other(format!(
                "the accumulator close needs three word roles; decoded {}",
                ordered.len()
            ))
        })?;
    let mid_reg = ordered
        .get(1)
        .cloned()
        .ok_or_else(|| {
            EmitError::Other(format!(
                "the accumulator close needs three word roles; decoded {}",
                ordered.len()
            ))
        })?;
    let high_reg = ordered
        .get(2)
        .cloned()
        .ok_or_else(|| {
            EmitError::Other(format!(
                "the accumulator close needs three word roles; decoded {}",
                ordered.len()
            ))
        })?;
```

The unrelated fallbacks at the *other* close (`carried`, once around
`emit.rs:14780`/`14790`) were **not** touched.  On the real `bignum_madd` role
map there are exactly three `Word` entries (`X6`, `X7`, `X8`), so `ordered.len()
== 3` and no refusal fires; emission is unchanged.

## 2. FENCE 2 (T11.49.2.3) — shape-fence the `csel`/`b.ls` idiom

### 2.1 The predicate

`decoded_padown_idiom(steps, body)` (new, `pub`, immediately before
`prologue_branch_decision`) is true iff the decoded preamble immediately ahead
of the inner head is exactly the clamp-and-skip idiom.  It is derived from:

- the decoded inner-head position `body.inner.0` (1-based, while `steps` is
  0-based),
- the last `is_control_branch` step strictly before the inner head, which must
  be `b.ls`, and
- the five steps immediately before it, which must be `cmp`, `csel … lo`,
  `subs`, `csel … hs`, `subs` (the `lo`/`hs` conditions are the `csel`
  condition operand, i.e. the last operand).

No routine name and no literal step number is used.

```rust
pub fn decoded_padown_idiom(
    steps: &[derive::Step],
    body: &arith_derive::BodyDecomposition,
) -> bool {
    let inner_head = body.inner.0;
    if inner_head == 0 {
        return false;
    }
    // The last control branch whose 1-based position is strictly before the
    // inner head.  `steps` is 0-based; the decomposition is 1-based.
    let branch = (0..inner_head.saturating_sub(1))
        .rev()
        .find(|&i| steps.get(i).is_some_and(|step| is_control_branch(&step.mnemonic)));
    let Some(branch) = branch else {
        return false;
    };
    if !steps[branch].mnemonic.eq_ignore_ascii_case("b.ls") || branch < 5 {
        return false;
    }
    let pre = &steps[branch - 5..branch];
    let is_csel = |step: &derive::Step, cond: &str| {
        step.mnemonic.eq_ignore_ascii_case("csel")
            && step
                .operands
                .last()
                .is_some_and(|operand| operand.eq_ignore_ascii_case(cond))
    };
    pre[0].mnemonic.eq_ignore_ascii_case("cmp")
        && is_csel(&pre[1], "lo")
        && pre[2].mnemonic.eq_ignore_ascii_case("subs")
        && is_csel(&pre[3], "hs")
        && pre[4].mnemonic.eq_ignore_ascii_case("subs")
}
```

For the real `bignum_madd` slice (`0x24` `cmp`, `0x28` `csel … lo`, `0x2c`
`subs`, `0x30` `csel … hs`, `0x34` `subs`, `0x38` `b.ls`, inner head `0x50`)
the predicate is true.

### 2.2 The gate (choice: **omit the arm**)

The brief allowed either a typed error or omitting the arm when the idiom is
absent.  This change **omits the arm**: `prologue_split` and `zero_attempt` each
return `None` up front unless `decoded_padown_idiom(steps, body)` holds.  Both
closures are the only callers of `prologue_branch_decision` (and therefore the
only producers of the `MADD_VAL_CSEL_MIN` / `MADD_VAL_CSEL_SUB` /
`MADD_LS_PURE` *applications*), so a non-matching plan falls through to the
existing generic `ARM_ACCSIM_TAC` arm and the observable `ALL_TAC` zero-trip arm.
No `madd`-shaped branch decision is emitted under `TRY` for a non-matching plan.

```rust
    let prologue_split = (|| -> Option<usize> {
        // XCII.268 (T11.49.2.3): only split and emit the `b.ls` decision when
        // the decoded preamble is the `cmp;csel lo;subs;csel hs;subs;b.ls`
        // clamp-and-skip idiom. …
        if !decoded_padown_idiom(steps, body) {
            return None;
        }
        …
    })();

    let zero_attempt = (|| -> Option<String> {
        // XCII.268 (T11.49.2.3): the taken `b.ls` decision is emitted only for
        // the decoded clamp-and-skip idiom; otherwise the zero-trip goal is left
        // observable (the `ALL_TAC` arm) …
        if !decoded_padown_idiom(steps, body) {
            return None;
        }
        …
    })();
```

The helper *definitions* (`let MADD_VAL_CSEL_MIN = prove`, …) are still inlined
as before; only their *application* inside `prologue_branch_decision` is gated.
On the real `bignum_madd` plan the predicate is true, so both arms are emitted
byte-for-byte as before.

## 3. Tests

New file `tests/xcii268_fences.rs` (four tests, all passing):

- `the_real_madd_preamble_is_the_padown_idiom` — true for the real decoded
  `bignum_madd` slice and `body = { prologue:(5,20), inner:(21,29), … }`.
- `a_preamble_missing_an_idiom_element_is_rejected` — false when the `cmp` is
  changed to `cmn`, when the `csel lo` condition is changed to `ne`, when the
  `csel hs` condition is changed to `ne`, and when the guard is changed to
  `b.ne` (still a control branch).
- `the_branch_decision_is_emitted_only_for_the_idiom` — the real plan contains
  the branch-decision application `REWRITE_TAC[MADD_LS_PURE]`; a plan whose
  guard is `b.ne` still renders but does not contain it.
- `fewer_than_three_word_roles_refuses_the_close` — with only `X6`/`X7` word
  roles, `inner_padown_close_checked` returns
  `EmitError::Other("the accumulator close needs three word roles; decoded 2")`.

The existing `tests/xcii251_madd_fence.rs` (real plan gets both closes; the
non-pair and short-prologue plans get no close) was not modified and still
passes.  The new-fence test file deliberately does **not** weaken those
assertions.

```
$ tools/cap.sh 12G -- cargo test --offline \
    --test xcii268_fences --test xcii251_madd_fence --test xcii175_remainder \
    --test xcii205_pointwise_run --test xcii245_zero_trip --test tools_emit
     Running tests/tools_emit.rs
running 15 tests … test result: ok. 15 passed; 0 failed; 0 ignored
     Running tests/xcii175_remainder.rs
running 3 tests … test result: ok. 3 passed; 0 failed; 0 ignored
     Running tests/xcii205_pointwise_run.rs
running 5 tests … test result: ok. 5 passed; 0 failed; 0 ignored
     Running tests/xcii245_zero_trip.rs
running 5 tests … test result: ok. 5 passed; 0 failed; 0 ignored
     Running tests/xcii251_madd_fence.rs
running 3 tests … test result: ok. 3 passed; 0 failed; 0 ignored
     Running tests/xcii268_fences.rs
running 4 tests … test result: ok. 4 passed; 0 failed; 0 ignored
cap.sh: group=2101888 rc=0 sampled_group_peak_rss_kb=5141352 max_process_vmhwm_kb=2992020
```

Full suite (log `/tmp/xcii268-full-test.log`):

```
$ tools/cap.sh 12G -- cargo test --offline
… 178 `test result: ok` blocks …
$ grep -E "test result:" /tmp/xcii268-full-test.log | awk '{p+=$4; f+=$6} END {print "passed="p" failed="f}'
passed=1663 failed=0
$ grep -cE "FAILED|test result: FAILED|panicked" /tmp/xcii268-full-test.log
1        # only the test *name* `hand_built_ill_typed_terms_are_refused_not_panicked … ok`
$ grep -n "cap.sh:" /tmp/xcii268-full-test.log
2743:cap.sh: group=2135168 rc=0 sampled_group_peak_rss_kb=1117600 max_process_vmhwm_kb=236456
```

Clippy:

```
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 9.86s
cap.sh: group=2139288 rc=0 sampled_group_peak_rss_kb=3106120 max_process_vmhwm_kb=812072
```

## 4. Byte-identity evidence

```
$ tools/cap.sh 12G -- cargo build --offline --bin emit
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.23s
cap.sh: group=2101468 rc=0 sampled_group_peak_rss_kb=1067868 max_process_vmhwm_kb=1198100

$ TEKMERION_STRICT_ZT=1 target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/x245g.tactic
wrote /tmp/x245g.tactic mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=470313

$ sha256sum /tmp/x245g.tactic
9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0  /tmp/x245g.tactic

$ wc -c /tmp/x245g.tactic
470313 /tmp/x245g.tactic

$ target/debug/emit --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/xcii268-add.tactic
wrote /tmp/xcii268-add.tactic mode=answer task=arm.bignum_add.BIGNUM_ADD_CORRECT accumulate=[] bytes=376129

$ sha256sum /tmp/xcii268-add.tactic
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  /tmp/xcii268-add.tactic

$ wc -c /tmp/xcii268-add.tactic
376129 /tmp/xcii268-add.tactic
```

Both digests and byte counts match the brief's expected values, so the change is
emission-neutral on the `madd` plan and leaves the `add` anchor fixed.

## 5. Diff

```
$ git --no-pager diff --stat
 src/tools/emit.rs | 89 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++-----
 1 file changed, 84 insertions(+), 5 deletions(-)
```

`git status` reports only `M src/tools/emit.rs` and `?? tests/xcii268_fences.rs`
(plus this receipt).  Nothing was committed or pushed.

> Splicing note: an early editor pass reflowed the whole file (1044/679).  It was
> reverted and the change re-applied byte-exactly, giving the small diff above.
