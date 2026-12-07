# XCII.306 — represent and thread the x86 positional offset in the outer index relation

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (base `8cd7b96`, the XCII.305b commit).
- **Task:** XCII.306, **model + thread only**. The x86 `bignum_madd` destination write lands at
  `r10 - 1` (the counter `inc r10` runs before the store and the pointer `add rsi, 0x8` runs after
  it), so the operand-index sum `r10 - 1` is the *destination* index, not the bare counter. Represent
  that as an explicit integer offset, accept the sum against `counter + offset`, propagate the
  offset into the weighted certificate, and refuse by name where the renderer cannot express it.
- **Result in one line:** `OuterIndexRelation::derive` for the live x86 `bignum_madd` now returns
  **`Ok`** with `positional_exponent = "r10"`, `positional_offset = -1`, `sum = r10 - 1`; the live
  x86 route refuses **later** than `IndexSumDoesNotMatchOuter` (at the per-pass carry pair), and a
  non-zero offset that reaches the weighted renderer returns the new named
  `OuterCompositionRefusal::PositionalOffsetUnsupported`. **No close; coverage 254/898. Target 255
  is NOT claimed.**

---

## 1. The offset model

The positional weight the outer loop applies is `B^(counter + offset)`:

| path | destination write | exponent | offset |
| --- | --- | --- | --- |
| ARM indexed `str` | `str x6, [x1, x9, lsl #3]` | `x9` | `0` |
| x86 role X (pointer-stride RMW) | `add qword ptr [rsi], r13`, `inc r10` before, `add rsi, 0x8` after | `r10` | `-1` |

Before this task the x86 branch stored the offset *inside the exponent string*
(`positional_exponent = "r10 - 1"`), while the derive stage compared the operand sum against the
bare counter `r10`. That made the two halves of the derivation disagree: the destination position
was `r10 - 1` but only `r10` was accepted.

`OuterIndexRelation` now carries the offset separately:

```rust
/// The positional exponent the weight is taken at, as the atomic outer
/// counter (`x9`, i.e. `B^x9`).  The full weight is
/// `B^(positional_exponent + positional_offset)`.
pub positional_exponent: String,
/// The integer offset of the destination limb and the diagonal relative to
/// the outer counter.  `0` for the ARM indexed store, `-1` for the x86
/// role-X pointer-stride RMW ...
pub positional_offset: i64,
```

`sum` is the derived `LimbIndex` (the operand-index sum), so for role X it is
`LimbIndex::symbol("r10").add(&LimbIndex::constant(-1))` (rendered `-1 + r10`).

## 2. Derive success

`OuterIndexRelation::derive` now computes the expected destination index once:

```rust
let expected_dest_index =
    LimbIndex::symbol(outer_counter.clone()).add(&LimbIndex::constant(positional_offset));
```

and accepts the base sum and the operand-index sum against it (`base_sum != expected_dest_index`
and `sum != expected_dest_index`). For ARM the offset is `0`, so the expected index is the plain
symbol and the path is unchanged.

The x86 unit test drives the live object (skips cleanly when `.bench` is absent) and asserts the
derivation succeeds:

```console
$ tools/cap.sh 12G -- cargo test --offline --lib eliminate::tests
running 17 tests
test tools::arith_derive::eliminate::tests::the_x86_madd_object_derives_the_offset_diagonal_if_the_bench_is_present ... ok
...
test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 491 filtered out; finished in 0.01s
```

Observed relation: `positional_exponent == "r10"`, `positional_offset == -1`,
`sum == "r10" - 1`.

## 3. The offset is threaded and checked

`WeightedSummationCertificate` now records `positional_offset: i64`, and its check is relaxed to

```rust
if self.positional_exponent != self.bound.counter { ... }
if self.positional_offset != expected_offset { ... }
```

`sum_weighted_bound` takes the relation's offset and passes it to `check`. ARM passes `0`, so the
ARM certificate is identical. `OuterCompositionCertificate::check` likewise compares `sum` to the
destination index `counter + offset` rather than `is_symbol(counter)`.

## 4. The new named refusal (verbatim)

The shared positional renderer weights each summand by `2 EXP (64 * binder)` and assumes a bare
counter binder, so it cannot express `B^(counter + offset)` for a non-zero offset. Rather than emit
a weight silently off by `offset` limbs, `sum_weighted_bound` refuses:

```rust
OuterCompositionRefusal::PositionalOffsetUnsupported { counter, offset }
```

Displayed verbatim (offset `-1`, counter `x9`, from the unit test):

```
the positional weight is taken at B^(x9 - 1); the renderer cannot express a non-zero positional offset safely
```

## 5. The live x86 route — the refusal moved later

The release/debug `emit_x86` route rebuilt from this source, capped:

```console
$ tools/cap.sh --timeout 600 12G -- target/debug/emit_x86 \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/xmadd_offset.tactic
...
REFUSED at close: ... the outer composition refuses: the per-pass outer transition is not covered:
expected two carried accumulator words, decoded accumulator ["r14", "r15"] carried ["r15"]. ...
cap.sh: group=… rc=1
```

- **rc=1; no `/tmp/xmadd_offset.tactic` is written.**
- The outer **contract** is no longer refused: `OuterIndexRelation::derive` succeeds, so the run
  reaches `compose_outer`. The refusal is now the per-pass carry pair
  (`expected two carried accumulator words, decoded accumulator ["r14", "r15"] carried ["r15"]`) —
  later than, and different from, `IndexSumDoesNotMatchOuter`.
- The old clause `the inner operand indices sum to `-1 + r10`, not the outer counter `r10`` no longer
  appears anywhere in the run (`grep -c 'inner operand indices sum' == 0`).

## 6. ARM regression — offset 0, goldens unchanged

- `the_outer_index_relationship_is_derived_from_the_decoded_addresses` now asserts
  `relation.positional_offset == 0` for the real decoded ARM `bignum_madd`.
- `the_arm_indexed_store_derives_a_zero_positional_offset` asserts the synthetic ARM indexed-store
  stream derives `positional_exponent == "x9"`, `positional_offset == 0`, `sum == x9`.

Goldens (the pins the tests use; strict is the reduced answer after XCII.301/XCII.304):

```console
$ target/debug/emit       --task arm.bignum_add.BIGNUM_ADD_CORRECT  --mode answer ...
8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14  /tmp/g_add.tactic   29473
$ target/debug/emit_x86   --task x86.bignum_add.BIGNUM_ADD_CORRECT  --mode answer ...
2b098f2228bb6b5b320326b0fbbfbfd838e95cf703c260b520cecd8ab600757d  /tmp/g_xadd.tactic  25663
```

The default ARM `madd` answer is unchanged at `123653 B / f6397ed4…`, pinned by
`the_default_madd_answer_is_byte_identical_without_the_baseline_flag` (passes). The
`TEKMERION_STRICT_ZT=1` variant is `123657 B / 760be05b…` as recorded in
`research/receipts/xcii301-dependency-assembly-default.md` §3 (the 470313 B `9b72b5a0…` anchor is
the historical full-bridge capture, superseded by the XCII.301/XCII.304 reduced default):

```console
$ TEKMERION_STRICT_ZT=1 target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer ...
wrote /tmp/g_madd_strict.tactic ... bytes=123657
760be05b84e6a44ba7dae6c059fa3b783ea8378312ffd8fa5d2121566e058717  /tmp/g_madd_strict.tactic  123657
```

Goldens are byte-identical to the current tree; the ARM code path is untouched (offset 0).

## 7. Tests

New tests:

- `src/tools/arith_derive/eliminate.rs`
  - `the_x86_madd_object_derives_the_offset_diagonal_if_the_bench_is_present` — live x86 object
    returns `Ok` with offset `-1`/sum `r10 - 1` (or, at minimum, not `IndexSumDoesNotMatchOuter`);
    skips cleanly when `.bench` is absent.
  - `the_arm_indexed_store_derives_a_zero_positional_offset` — ARM offset stays 0.
  - `an_inner_index_sum_that_misses_the_destination_is_refused` — perturbing the ARM pointer setup
    to sum to `2*x12 + x9` still refuses with `IndexSumDoesNotMatchOuter`.
- `tests/tools_arith_derive.rs`
  - `a_non_zero_positional_offset_refuses_the_weighted_render` — an offset `-1` contract is refused
    by name (`PositionalOffsetUnsupported`) with the exact Display line.
  - the ARM derivation test asserts `positional_offset == 0`.

Test count and suite (mechanically checked):

```console
$ tools/check_claims.sh src/tools/arith_derive/eliminate.rs 17
check_claims: OK src/tools/arith_derive/eliminate.rs: cited 17, actual 17

$ tools/cap.sh 12G -- cargo test --offline
... test result: ok. ...   (183 blocks)
183 pass, 0 FAILED; rc=0
```

## 8. Clippy

```console
$ tools/cap.sh 12G -- cargo build --offline
    Finished `dev` profile ... rc=0
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile ... rc=0
```

## 9. Resource record

`free -g` before the runs: total `125`, used `63`, free `52`, available `62` G — far above 3× the
12 G cap. No proof build; every command through `tools/cap.sh 12G`.

## 10. Status

`OuterIndexRelation::derive` succeeds for the x86 `madd` object; the offset is explicit, threaded
into the weighted certificate and checked; the shared renderer refuses a non-zero offset by name.
The live x86 route refuses later than `IndexSumDoesNotMatchOuter` (at the per-pass carry pair).

**No close; coverage 254/898.** Still blocking the x86 `madd` close: the per-pass outer transition
needs two carried accumulator words (decoded accumulator `["r14", "r15"]`, carried `["r15"]`), and a
positional renderer that can express `B^(counter + offset)` rather than only `B^counter`.
