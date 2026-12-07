# XCII.249 — the exponential-ghost rule admits c = -1 in the reciprocal orientation

**Status: the ghost rule now accepts a negative unit step; no division frame is built.**
`ExponentialGhost::from_obstruction(direction, -1)` used to return `None` because the
forward transition `W' = B^{-1} * W` is not a polynomial in `B` over `Z[B]`. The reviewer's
fix is adopted: the same fact is admitted in the **reciprocal orientation**

```
W - B^{-step} * W' = 0        (step < 0)
```

with a **unit coefficient on the pre-state `W`**. For `step = -1` this is `W - B*W' = 0`.
Both coefficients are in `Z[B]`, so the existing solver can pivot on `W`.

Scope: this changes the **ghost rule only**. It does **not** construct the downward
division frame, does **not** run a division proof, and does **not** claim `divmod10` closes.
`madd_frame` still refuses `BoundDirection::Down`, now for a **frame-level** reason (its
`S' - S - W*P` / `B*C_{k+1} - C_k` frame is up-oriented), not the old representational
rejection of the ghost.

Branch `staging`, HEAD `8dcf29b` at start. No commit and no push (left for the orchestrator).
Files changed: `src/tools/arith_derive/ghost.rs`, `src/tools/arith_derive/remainder.rs`,
`tests/xcii249_ghost_reciprocal.rs` (new, 4 tests), this receipt. `emit.rs`, coverage, sealed
artifacts, HOL sources, the prelude, and `.bench/` are untouched. (`TODO.md` was already
modified in the working tree before this task and was not touched.)

## 1. What changed

### `src/tools/arith_derive/ghost.rs`

- `from_obstruction`: the `step < 0` early return is **removed**. It now returns `None`
  only when the direction is not a symbolic weighted atom or the atom is empty. A negative
  step is admitted and documented as the reciprocal orientation.
- `for_index_expression`: still rejects `step < 0` (unchanged behaviour). Documented why
  the distinction holds: a memory-index **expression** has no decoded two-state pre/post
  state variable whose unit update the reciprocal relation could pin; only a counter's
  decoded unit step gives that structure.
- `step_relation`:
  - `step >= 0` — byte-for-byte the previous form `W' - B^step * W = 0`.
  - `step < 0` — `W - B^{-step} * W' = 0`, built with the same
    `LinearEquation::add_term` / `BasePoly` primitives and `(-step) as usize` for the
    exponent.
- `defines_quantity` (new): the variable the relation pins with a unit coefficient:
  `W'` when `step >= 0`, `W` when `step < 0`. `quantity()`, `next_quantity()` and `step()`
  are unchanged.

### `src/tools/arith_derive/remainder.rs`

- `madd_frame`: an explicit early guard returns `None` when the outer direction is
  `BoundDirection::Down`, with a comment stating that the reciprocal ghost is now available
  but the division frame is a separate constructor (T11.46.5.2 follow-up). This prevents
  silently building an up-oriented frame for a downward loop. The `Up` path is unchanged.

### `tests/xcii249_ghost_reciprocal.rs` (new)

1. `a_negative_unit_step_is_admitted_in_the_reciprocal_orientation` — `Some`, `step() == -1`,
   `defines_quantity()` is the pre-state `W`, relation `W - B*W' = 0` asserted
   structurally (unit coefficient on `W`, `-B` on `W'`, and `same_as` the explicit
   construction).
2. `the_positive_arm_is_unchanged` — `step() == 1`, `defines_quantity()` is `W'`, relation
   `W' - B*W = 0`.
3. `an_index_expression_still_rejects_a_negative_step` — `for_index_expression("x9", -1)`
   is `None`; the `+1` case is still `Some`.
4. `a_reciprocal_and_a_forward_ghost_are_not_equal` — the two ghosts differ (step), their
   relations are not `same_as`, and each pins a different quantity with its unit pivot.

## 2. Acceptance — actual output

All commands run one at a time through `tools/cap.sh`, no network.

`free -g` before the runs: **79 GB available** (≥ 3 × the 12G cap).

### 2.1 New test

```
tools/cap.sh 12G -- cargo test --offline --test xcii249_ghost_reciprocal
```

```
running 4 tests
test a_reciprocal_and_a_forward_ghost_are_not_equal ... ok
test a_negative_unit_step_is_admitted_in_the_reciprocal_orientation ... ok
test an_index_expression_still_rejects_a_negative_step ... ok
test the_positive_arm_is_unchanged ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

### 2.2 Compatibility subset

```
tools/cap.sh 12G -- cargo test --offline --test xcii179_monomials_w --test xcii180_wired_invariant --test tools_arith_derive
```

```
Running tests/tools_arith_derive.rs
test result: ok. 127 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Running tests/xcii179_monomials_w.rs
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Running tests/xcii180_wired_invariant.rs
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

### 2.3 Full suite

```
tools/cap.sh 12G -- cargo test --offline
```

Whole-workspace tail (the run was also logged to `/tmp/xcii249_fulltest.log`, which is not
committed):

```
exit=0
ok-targets=168
failed-lines=0
FAILED-tokens=0
```

Verbatim tail:

```
     Running tests/xcii249_ghost_reciprocal.rs (target/debug/deps/xcii249_ghost_reciprocal-9809556e2b33e829)

running 4 tests
test a_reciprocal_and_a_forward_ghost_are_not_equal ... ok
test a_negative_unit_step_is_admitted_in_the_reciprocal_orientation ... ok
test an_index_expression_still_rejects_a_negative_step ... ok
test the_positive_arm_is_unchanged ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests tekmerion

running 9 tests
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.03s
```

Every one of the 168 test targets reported `test result: ok`; there were 0 `FAILED`
tokens and the process exited `0`. No existing test changed.

### 2.4 Clippy

```
tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
```

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.22s
```

`rc=0`, no warnings promoted to errors.

## 3. Backward compatibility

For every existing caller `step >= 0`, `step_relation()` emits the same
`W' - B^step * W = 0` with the same insertion order, and `quantity()` /
`next_quantity()` / `step()` are unchanged. The full suite passes with 0 failures and no
existing test was modified or weakened. `from_obstruction(..., 1)` is byte-for-byte
unchanged, as pinned by test 2 and by `xcii179`/`xcii180`.

## 4. Scope statement (do not overread)

- This makes the **ghost rule** accept `c = -1` in the reciprocal orientation.
- It does **not** build the downward division frame and does **not** claim `divmod10`
  closes or that any target is sealed.
- No kernel result is claimed; no HOL proof was run.
- `madd_frame` still returns `None` for `BoundDirection::Down`. That refusal is now
  **frame-level** (the constructor only knows how to build an up-oriented frame), not a
  representational limitation on the ghost.
