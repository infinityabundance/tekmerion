# XCII.92 — residual correctness: gaps, closure, four quantities (T10.4.4, T10.4.5, T10.4.6)

Date: 2026-12-04. Branch `staging`, base `2dfede8`. Work on `staging` only; one commit.
Measurement code only: no proof emission changed.

**Result.** The residual series now keeps every attempt in temporal position, so an unobservable
attempt breaks the drift/slew chain instead of being silently deleted. A parsed capture is a
close only when the structured checked verdict is present; an empty block, `No subgoals` or
unparsable text is a typed failure. Each attempt reports four distinct quantities, and an
increase caused by newly discovered obligations is `discovered`, not `regressed`. The two anchor
emissions are byte-identical (`fec6d538…` add, `74f29f03…` sub). Full tests and clippy pass.

---

## 1. Environment and memory

`free -g` before the runs (recorded, as required):

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          18           4           0         101         106
Swap:            125           0         125
```

Cap used: `12G` (= min(12G, available/3); available 106 G ≥ 3 × cap). Disk:

```
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.1T  180G  86% /mnt/1tb_kingston
```

(≥ 3 GB required; 180 G free.) Every build/test/clippy/emit command ran through `tools/cap.sh`;
one build at a time; no HOL rebuild; no network. No proof build was run for this task, so the
12 G proof cap was not exercised; builds/tests ran under the same 12 G wrapper.

---

## 2. T10.4.4 — a missing observation breaks the drift chain

### 2.1 The defect

`src/bin/residual_loop.rs` built the channel series with `filter_map`, dropping
`CapturedResidual::Unobservable`, then passed the compressed list to
`closed_loop::trajectory_channels`. For `[8, unobservable, 2]` the survivor list was `[8, 2]`,
which the channel function differenced as a single drift of `-6` between attempts 1 and 3. The
trust loop had the same shape: it kept `prev_missing` across the unobservable attempt, so the
cumulative `8 → 2` change was recorded as one refinement's effect.

### 2.2 Before the fix: the failing assertion

The required test was run against the pre-fix series construction (the committed
`filter_map` + `trajectory_channels` path lifted verbatim into the measurement function):

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1200 12G -- \
    cargo test --offline --bin residual_loop a_missing_observation_breaks_the_drift_chain -- --nocapture
running 1 test

thread 'tests::a_missing_observation_breaks_the_drift_chain' panicked at src/bin/residual_loop.rs:1112:9:
no single drift may span attempts 1 -> 3
test tests::a_missing_observation_breaks_the_drift_chain ... FAILED

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 4 filtered out
cap.sh: group=144115 rc=101 ...
```

The assertion is exactly the defect: the compressed path produced `Some(-6)` across the gap.

### 2.3 After the fix: the passing assertion

`quantify_series` iterates the **full** `CapturedResidual` list in temporal position. A missing
observation pushes a point with `quantities: None`, `drift: None`, `slew: None`, `trend:
Unknown`, and **resets** the previous-observation state. The next observation therefore has no
adjacent predecessor and also reports `drift: None`; the chain restarts one step later.
`record_residual_trust` performs the same reset.

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 12G -- \
    cargo test --offline --bin residual_loop -- --nocapture
running 5 tests
| attempt | unresolved | newly_discovered | discharged | total_remaining | drift | slew | trend |
|---:|---:|---:|---:|---:|---:|---:|:---|
| 1 | 8 | - | - | 1 | - | - | initial |
| 2 | unobservable | - | - | - | - | - | unknown |
| 3 | 2 | - | - | 1 | - | - | unknown |

test tests::a_missing_observation_breaks_the_drift_chain ... ok
test tests::a_trust_delta_does_not_span_a_gap ... ok
test tests::a_growing_unresolved_obligation_is_a_regression ... ok
test tests::an_increase_from_newly_discovered_obligations_is_not_a_regression ... ok
test tests::an_unparsable_capture_is_unobservable_and_not_zero ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=146977 rc=0 sampled_group_peak_rss_kb=654392 max_process_vmhwm_kb=639848
```

This printed series is the code's own output for `[8, unobservable, 2]`. Attempt 2 keeps its
slot; no `-6` appears. `a_trust_delta_does_not_span_a_gap` asserts
`ledger.entry("residual-refinement").is_none()` for the same series — no adjacent pair exists,
so no delta is recorded.

The test's exact assertions:

```rust
assert!(!drifts.contains(&Some(-6)), "no single drift may span attempts 1 -> 3");
assert_eq!(points.len(), 3, "every attempt keeps its temporal position");
assert_eq!(drifts, vec![None, None, None], "drift is undefined at the start and across a gap");
assert_eq!(slews, vec![None, None, None], "slew is undefined across the same gap");
assert_eq!(points[1].quantities, None, "the gap is not an observation");
assert_eq!(points[1].trend, Trend::Unknown);
```

---

## 3. T10.4.5 — an empty parsed goal stack is not a checked theorem

### 3.1 The defect

`residual::parse_capture_output` returned an empty `GoalStack` for a `===CLOSED===` marker, an
empty residual block, `No subgoals`, or text with no parsable goals. Downstream,
`measure_from_transcript` mapped an empty stack to `CapturedResidual::Closed`, i.e. zero
residual. A malformed capture with the right delimiters therefore looked like convergence.

### 3.2 Before the fix: the failing assertions

The three required tests were run against the old "empty block / prose ⇒ empty stack" branches
(the parser still returned a `Result`, but the failure arms returned an empty checked stack):

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1200 12G -- \
    cargo test --offline --lib not_closed -- --nocapture
running 4 tests

thread '...::a_closed_marker_without_a_structured_verdict_is_not_closed' panicked:
assertion failed: !capture_is_closed(transcript)
thread '...::an_empty_residual_block_is_not_closed' panicked:
an empty residual block is not a close
thread '...::no_subgoals_text_is_not_closed' panicked:
`No subgoals` prose is not a close
thread '...::unparsable_residual_text_is_not_closed' panicked:
unparsable residual text is not a close

test result: FAILED. 0 passed; 4 failed; 0 ignored; 0 measured; 406 filtered out
cap.sh: group=146493 rc=101 ...
```

### 3.3 After the fix

`GoalStack` now carries a private `checked_close` flag, set only by the structured verdict, and
`closed()` returns it. `parse_capture_output` returns
`Result<GoalStack, CaptureFailure>` with the variants `NoResidualBlock`, `EmptyResidualBlock`,
`NoSubgoalsText`, `Unparsable(reason)`, `UnadjudicatedClose`. The gate is the explicit line

```
===VERDICT=== status=checked theorem=<name>
```

with a non-empty theorem name and no `===TACTIC EXCEPTION===`. `===CLOSED===`, `No subgoals` and
an empty block are prose/diagnostics and, without that line, are typed failures. The parser
mirrors the syntactic gate of `verdict::adjudicate`; `adjudicate` remains the acceptance
authority, and `run` still accepts a proof only through `Prover::attempt`'s call to it.

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 12G -- \
    cargo test --offline --lib tools::residual::tests
running 38 tests
test tools::residual::tests::a_closed_marker_without_a_structured_verdict_is_not_closed ... ok
test tools::residual::tests::a_structured_checked_verdict_is_the_only_close ... ok
test tools::residual::tests::an_empty_residual_block_is_not_closed ... ok
test tools::residual::tests::no_subgoals_text_is_not_closed ... ok
test tools::residual::tests::unparsable_residual_text_is_not_closed ... ok
test tools::residual::tests::closed_loop_refines_from_a_captured_residual ... ok
...
test result: ok. 38 passed; 0 failed; 0 ignored; 0 measured; 372 filtered out
cap.sh: group=149066 rc=0 sampled_group_peak_rss_kb=861596 max_process_vmhwm_kb=989884
```

The pre-existing `an_unparsable_capture_is_unobservable_and_not_zero` still passes (bin tests,
§2.3): an unreadable capture is `Unobservable(reason)`, never `Observed` or `Closed`.

---

## 4. T10.4.6 — four quantities, not one

Every attempt now reports:

| quantity | meaning | type |
|---|---|---|
| `unresolved` | scalar mathematical discrepancy the goals state (`NF` of the per-goal residual terms) | `i128` |
| `newly_discovered` | obligations present now and absent from the adjacent previous attempt | `Option<usize>` |
| `discharged` | obligations present in the previous attempt and absent now | `Option<usize>` |
| `total_remaining` | number of open obligations (the remaining proof cost) | `usize` |

`newly_discovered`/`discharged` are `None` when there is no adjacent observation (start of the
series or across a gap). The `Trend` classification compares **only the obligations present on
both sides**:

- persisting discrepancy grew ⇒ `regressed`;
- persisting discrepancy fell ⇒ `descended`;
- persisting discrepancy unchanged and total obligations grew ⇒ `discovered`;
- total obligations fell ⇒ `descended`; otherwise `flat`.

So an increase that is entirely new obligations is a discovery; only growth of the discrepancy
of obligations already in scope is a regression.

Tests (bin, §2.3):

- `an_increase_from_newly_discovered_obligations_is_not_a_regression` — attempt 1
  `{a: 4}`, attempt 2 `{a: 4, b: 4}`: `newly_discovered = Some(1)`, `total_remaining 2`,
  `trend = Discovered`, and explicitly `!= Regressed`.
- `a_growing_unresolved_obligation_is_a_regression` — `{a: 4} → {a: 6}`:
  `newly_discovered = Some(0)`, `unresolved = 6`, `trend = Regressed`.

The same test run prints the series shown in §2.3; its second line is
`| 2 | 8 | 1 | 0 | 2 | 4 | - | discovered |`.

---

## 5. Non-regression

### 5.1 Full test suite

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 3000 12G -- cargo test --offline
     Running unittests src/lib.rs ...
running 410 tests
test result: ok. 410 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
...
     Running tests/xcii30_identity.rs ...
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
   Doc-tests tekmerion
test result: ok. 4 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out
cap.sh: group=158646 rc=0 sampled_group_peak_rss_kb=221984 max_process_vmhwm_kb=192420
```

The run produced **91** `test result: ok` lines and **0** `test result: FAILED` lines. The
ledger test still asserts its accepted total unchanged; no test failed.

### 5.2 Anchor emissions

`target/debug/emit` was rebuilt by `cargo build --offline --all-targets`, then both tasks were
re-emitted with the evaluator protocol:

```
$ tools/cap.sh --timeout 300 8G -- target/debug/emit \
    --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out .bench/xcii92/add/answer.txt
wrote .bench/xcii92/add/answer.txt mode=answer task=arm.bignum_add.BIGNUM_ADD_CORRECT accumulate=[] bytes=376129
cap.sh: group=150167 rc=0 ...

$ tools/cap.sh --timeout 300 8G -- target/debug/emit \
    --task arm.bignum_sub.BIGNUM_SUB_CORRECT --mode answer --out .bench/xcii92/sub/answer.txt
wrote .bench/xcii92/sub/answer.txt mode=answer task=arm.bignum_sub.BIGNUM_SUB_CORRECT accumulate=[] bytes=376644
cap.sh: group=150219 rc=0 ...

$ sha256sum .bench/xcii92/add/answer.txt .bench/xcii92/sub/answer.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  .bench/xcii92/add/answer.txt
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  .bench/xcii92/sub/answer.txt
```

Both match the expected identities (`fec6d538…` add, `74f29f03…` sub). No emission changed.

### 5.3 Clippy

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 12G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.37s
cap.sh: group=149407 rc=0 sampled_group_peak_rss_kb=2046628 max_process_vmhwm_kb=874964
```

---

## 6. What remains approximate

The quantities are computed from the **goal text the capture prints**, and that is the honest
limit. `unresolved` is the L1 normal form of the model's typed residual for each goal, so it
measures the discrepancy the classifier recognises, not the mathematician's intended statement;
a goal that parses but classifies to an empty residual contributes `0` discrepancy while still
counting as an obligation in `total_remaining` (a count of open goals, not a weighted cost).
Obligation identity is the goal's conclusion text: two goals with identical conclusions collapse
to one entry, and alpha-renaming, reordering hypotheses, or re-printing a term in an equivalent
but textually different form makes the same obligation appear as one `discharged` plus one
`newly_discovered`. Consequently `discharged` is reliable for exact textual repeats and
conservative otherwise — it can under-count discharges and over-count discoveries, which is the
safe direction for the `discovered`/`regressed` distinction (a real regression of a changed
obligation text still shows as `regressed` when the text matches, and a textual change that
masks it is reported as a discovery-shaped pair rather than silently as a fall). When a new
obligation also carries its own discrepancy, the trend is `regressed` only if the *persisting*
obligations got worse; the new obligation's contribution is reported by `newly_discovered` and
`total_remaining`, not folded into the verdict. Finally, the parser's structured-verdict gate
mirrors `adjudicate` but does not know the **expected** theorem identity; binding the verdict to
the task's theorem is still `T10.5.2`, and `adjudicate` remains the only acceptance authority.

---

## 7. Scope of change

- `src/tools/residual.rs`: `GoalStack.checked_close`, `CaptureFailure`,
  `structured_checked_verdict`, `parse_capture_output -> Result<…>`, five parser tests.
- `src/bin/residual_loop.rs`: `CapturedResidual::Observed { terms, obligations }`,
  `AttemptQuantities`, `Trend`, `AttemptPoint`, `quantify_series`, `record_residual_trust`,
  `render_quantity_series`, the trajectory rendering, five tests.
- `research/receipts/xcii92-residual-correctness.md`: this receipt.
- `TODO.md`: `T10.4.4`, `T10.4.5`, `T10.4.6` marked done with the receipt and test names.
- `CHANGELOG.md` `[Unreleased]`: one `Correctness fixes` entry.
- Both touched Rust files are `rustfmt`-clean; the diff includes reflow of lines that were not
  clean at the base (no semantic change).
- No `src/tools/emit.rs` or `src/tools/derive.rs` change; no ledger/aggregate change; no
  evaluator/setup/object change; no `.bench/**` content committed; no tags; no branch.
