# XCII.309 — reindex the positional sum for the x86 counter offset

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (base `33595cc`, the XCII.308 re-freeze commit).
- **Task:** XCII.309. The x86 `bignum_madd` outer sum is taken at
  `B^(r10 - 1)` because `inc r10` runs before the store and `add rsi, 8` runs
  after it. The old renderer assumed a bare counter binder (`2 EXP (64 * k)`),
  so the route refused at `PositionalOffsetUnsupported`. Teach the shared
  positional renderer the change of variable `j = r10 - 1` and remove that
  refusal for the supported offset.
- **Result in one line:** a `PositionalSum` with `exponent_offset = -1` now
  renders `nsum {j | j < P} (\j. 2 EXP (64 * j) * body[j])` (binder `j`, weight
  `B^j`, extent `P` unchanged); the live x86 `madd` route **no longer refuses at
  `PositionalOffsetUnsupported`** and instead composes the outer loop and reaches
  the shared emitter, then still refuses at the inner defect operator / the
  close. **No close; coverage 254/898. Target 255 is NOT claimed.**

---

## 1. The change of variable

For the x86 role-X pointer-stride RMW destination write (`add qword ptr [rsi], r13`,
with `inc r10` before and `add rsi, 0x8` after):

| quantity | value |
| --- | --- |
| outer counter `k` | `r10`, running `1..=P` |
| written limb | `z[k - 1]` |
| change of variable | `j = k - 1`, running `0..P-1` |
| invariant | `Σ_{j<P} B^j · z[j]` |
| operand diagonal index | `j` (the derivation already computes `r10 - 1`) |

ARM is the `offset = 0` case: `k = j`, it is untouched.

## 2. The renderer

`PositionalSum` gains

```rust
pub exponent_offset: i64, // default 0; -1 for the x86 pre-increment
```

`PositionalRelation::from_outer` sets it from `contract.index.positional_offset`
on every outer positional sum (destination, source, contributions). Only offsets
`0` and `-1` are accepted there; anything else returns

```rust
PositionalRefusal::UnsupportedExponentOffset { offset }
```

before any body is built.

`PositionalSum::try_render` (and the infallible `render`, which delegates to it):

- `offset == 0`: unchanged — `fresh_binder(exponent)`, `rename_ident` the body
  to the binder, weight `2 EXP (64 * binder)`.
- `offset == -1`: choose a fresh binder `j` avoiding the bound and the body's
  identifiers, rewrite the body under `k = j + 1`, and weight it by `B^j`.
  The rewrite is whole-identifier only:
  - `k - 1` (optional whitespace) → `j`,
  - any remaining bare `k` in an index position → `j + 1`,
  - names that merely contain `k` (`r100`, `xr10`) are never touched.
  The weight is the caller's `2 EXP (64 * j)`; it is never present in the body,
  so it is never rewritten.

## 3. The rendered sum

Unit test (`offset = -1`, exponent `r10`, bound `P`, body `z[r10 - 1]`,
coefficient `1`), asserted verbatim:

```
nsum {j | j < P} (\j. 2 EXP (64 * j) * z[j])
```

A bare-counter body reindexes to `j + 1`:

```
nsum {j | j < P} (\j. 2 EXP (64 * j) * z[j + 1])
```

On the live x86 route the transition supplied by `compose_outer` spells the
destination/source memory element at the bare counter (`rsi[r10]`; the
transition itself is built from the bare counter, a separate `compose_outer`
model choice outside this renderer task). The renderer therefore emits the sound
image under `k = j + 1`:

```
invariant:
  nsum {j | j < P} (\j. 2 EXP (64 * j) * rsi[j + 1]') + 2 EXP (3 * 64)*nsum {j | j < P} (\j. 2 EXP (64 * j) * nsum {k | k < N} (\k. c4 k)) = nsum {j | j < P} (\j. 2 EXP (64 * j) * rsi[j + 1]) + nsum {j | j < P} (\j. 2 EXP (64 * j) * nsum {k | k < N} (\k. (rax k * qword ptr [r12] k))) + 2 EXP (2 * 64)*nsum {j | j < P} (\j. 2 EXP (64 * j) * nsum {k | k < N} (\k. 0x0 k)) + 2 EXP 64*r15@0 + r14@0
```

The `(counter - 1) → j` branch is the one the task models and is unit-tested;
the live bare-counter body goes through the `bare counter → j + 1` branch.

## 4. `sum_weighted_bound`

The old hard refusal was

```rust
if positional_offset != 0 { /* PositionalOffsetUnsupported */ }
```

It now allows `-1` (the supported change of variable) and keeps a named refusal
only for offsets the renderer cannot express:

```rust
if positional_offset != 0 && positional_offset != -1 {
    return Err(OuterCompositionRefusal::PositionalOffsetUnsupported {
        counter: bound.counter.clone(),
        offset: positional_offset,
    });
}
```

## 5. The new refusal (verbatim)

The new named `PositionalRefusal` for an unexpressible offset, asserted by the
unit test:

```
the positional sum carries exponent offset -2; the renderer can reindex only offset 0 or -1
```

## 6. The live x86 route — the positional-offset refusal is gone

Debug binary rebuilt from this source:

```console
$ tools/cap.sh 12G -- target/debug/emit_x86 \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/xcii309_after.tactic
...
the inner summary composes into the outer loop (counter R10) with the derived
positional weight B^r10 (operand indices `-1 + r10`, so `B^(i+j)`); ...
the shared positional emitter renders the accumulated relation and its
obligations from typed terms:
invariant:
  nsum {j | j < P} (\j. 2 EXP (64 * j) * rsi[j + 1]') + ...
...
REFUSED at close: ... the defect operator refuses: the relation is not a covered
accumulator window: the recurrence must have exactly one negative contribution; ...
route_rc=1, no output file
```

- `grep -c "positional offset"` on stdout and stderr = **0 / 0**. The old clause
  “the positional weight is taken at B^(r10 - 1); the renderer cannot express a
  non-zero positional offset safely” no longer appears anywhere.
- The route still refuses (rc=1) and writes no output file. The remaining named
  gaps are the inner defect operator (“the relation is not a covered accumulator
  window: the recurrence must have exactly one negative contribution”) and the
  close.

## 7. Tests

New renderer unit tests in `src/tools/arith_derive/positional.rs`
(`mod reindex_tests`):

| test | asserts |
| --- | --- |
| `the_minus_one_offset_reindexes_the_positional_sum` | `z[r10 - 1]` renders `nsum {j \| j < P} (\j. 2 EXP (64 * j) * z[j])` |
| `the_minus_one_offset_shifts_a_bare_counter_index` | `z[r10]` → `z[j + 1]`; the array name `r100` is not rewritten |
| `the_zero_offset_renders_the_bare_counter` | offset `0` golden: `nsum {x9 \| x9 < P} (\x9. 2 EXP (64 * x9) * x1[x9]')` (ARM pinned) |
| `an_unsupported_offset_is_refused` | offset `-2` returns `UnsupportedExponentOffset { offset: -2 }` with the exact Display line |

Changed / new integration tests in `tests/tools_arith_derive.rs`:

| test | asserts |
| --- | --- |
| `a_minus_one_positional_offset_no_longer_refuses_at_the_renderer` | the forced `-1` synthetic contract no longer returns `PositionalOffsetUnsupported`; it refuses later at the destination-index check (`PositionalWeightNotDerived`) |
| `the_live_x86_madd_route_moves_past_the_positional_offset_refusal` | runs `CARGO_BIN_EXE_emit_x86` on the `.bench` object (skips cleanly if absent): no “cannot express this positional offset safely”, rc≠0, no output file, a later named gap present |

Claim counts (mechanically checked with `tools/check_claims.sh`, which counts
`#[test]` in the named file):

```console
$ tools/check_claims.sh src/tools/arith_derive/positional.rs 4
check_claims: OK src/tools/arith_derive/positional.rs: cited 4, actual 4
$ tools/check_claims.sh tests/tools_arith_derive.rs 129
check_claims: OK tests/tools_arith_derive.rs: cited 129, actual 129
$ tools/check_claims.sh src/tools/arith_derive/eliminate.rs 22
check_claims: OK src/tools/arith_derive/eliminate.rs: cited 22, actual 22
```

Focused runs:

```console
$ tools/cap.sh 12G -- cargo test --offline --lib reindex_tests
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 513 filtered out
$ tools/cap.sh 12G -- cargo test --offline --test tools_arith_derive a_minus_one_positional_offset_no_longer_refuses_at_the_renderer
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 128 filtered out
$ tools/cap.sh 12G -- cargo test --offline --test tools_arith_derive the_live_x86_madd_route_moves_past_the_positional_offset_refusal
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 128 filtered out
```

Full suite:

```console
$ tools/cap.sh 12G -- cargo test --offline
183 test-result blocks, 1737 tests passed, 0 FAILED; rc=0
```

## 8. Emission goldens — byte-identical

Debug binaries, emission untouched on the ARM path (`offset = 0`):

```console
$ target/debug/emit     --task arm.bignum_add.BIGNUM_ADD_CORRECT    --mode answer ...
8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14   29473

$ target/debug/emit     --task arm.bignum_madd.BIGNUM_MADD_CORRECT  --mode answer ...
f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05  123653

$ target/debug/emit_x86 --task x86.bignum_add.BIGNUM_ADD_CORRECT    --mode answer ...
2b098f2228bb6b5b320326b0fbbfbfd838e95cf703c260b520cecd8ab600757d   25663
```

All three match the pinned values. The x86 `madd` answer is still refused and
writes no file, so there is no new accepted answer.

## 9. Build and clippy

```console
$ tools/cap.sh 12G -- cargo build --offline
    Finished `dev` profile ... rc=0
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile ... rc=0
```

## 10. Resource record

`free -g` before the runs: total `125`, used `45`, free `54`, available `79` G —
far above 3× the 12 G cap. No HOL/proof build and no `.ml` proof was opened;
every build/test/run went through `tools/cap.sh 12G`.

## 11. Status

The shared positional renderer now expresses the x86 pre-increment as the change
of variable `j = counter - 1`: binder `j`, weight `B^j`, body index `j`, extent
unchanged. The live x86 `madd` route composes the outer loop and reaches the
shared emitter instead of refusing at `PositionalOffsetUnsupported`, and still
refuses (rc=1, no output) at the inner defect operator / the close.

**No close; coverage 254/898.** Still blocking the x86 `madd` close: the inner
defect operator reports the recurrence “is not a covered accumulator window: the
recurrence must have exactly one negative contribution”, and the transition
itself still spells the destination at the bare counter (`compose_outer`), a
separate model gap from this renderer task.
