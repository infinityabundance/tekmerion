# XCII.291 — accept the x86 pointer-stride RMW in the outer index relation (derive/decode only)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (base `35107da`, `origin/staging` at the same commit; `XCII.289b` on top of the `XCII.290` reconciliation).
- **Task:** XCII.291, **derive/decode only**. Teach `OuterIndexRelation::derive` the
  x86 role-X pointer-stride RMW destination write (XCII.253 / XCII.288), so the outer
  composition refusal moves **past the store stage**.
- **Result in one line:** the role-X descriptor and decoder now live in
  `arith_derive::eliminate` (re-exported as `arith_derive::decode_x86_rmw_footprint`), and
  `OuterIndexRelation::derive` falls back to them for x86. The live route no longer refuses with
  `NoIndexedStore { counter: "r10" }`; it now refuses later, at
  `OuterCompositionRefusal::IndexSumNotConstant` (`expected two inner operand loads, decoded 0`),
  because the x86 operand loads are `mov …, qword ptr […]` and are not yet recognised by the inner
  operand-load role. **Derive only: no close, no theorem, no evaluator `OK`. Coverage stays at
  254/898; target 255 is NOT claimed.**

---

## 1. The move (no cycle)

`X86RmwFootprint` and `decode_x86_rmw_footprint` (and the private helpers
`base_only_x86_memory`, `x86_immediate`, `x86_writes_memory`) moved **out of**
`src/tools/emit.rs` **into** `src/tools/arith_derive/eliminate.rs`.

- `X86RmwFootprint` is now `pub` with `pub` fields; `decode_x86_rmw_footprint` is now `pub`.
  It is reachable as `arith_derive::decode_x86_rmw_footprint` through the module's existing
  `pub use eliminate::*;`.
- Both `Step` and `derive::is_general_register` are already imported in `eliminate.rs`
  (`use crate::tools::derive::{self, Step};`), so the move creates no new dependency edge and no
  cycle. `emit.rs` already depends on `arith_derive`.
- `emit.rs` now calls `arith_derive::decode_x86_rmw_footprint(&steps, &phase.counter)` at its one
  call site. The diagnostic line is **unchanged** (same fields, same text):
  `ROUTE_REASON reason=x86-rmw-footprint base={} value={} stride={} counter={} induction={} counter_step={}`.
- The decoder's selection logic and its fail-closed behaviour are byte-for-byte the XCII.288
  decoder — only its location and visibility changed.

```
$ git --no-pager diff --numstat
376     8       src/tools/arith_derive/eliminate.rs
3       242     src/tools/emit.rs
```

(`emit.rs`: the 148-line decoder block and the six moved tests are deleted; the one call site is
routed through the re-export. `eliminate.rs`: the decoder block is inserted and the fallback plus
eight tests are added.)

## 2. The role-X fallback in `OuterIndexRelation::derive`

The store search originally resolved a single `MemoryOperand` and refused with `NoIndexedStore`.
It now resolves a `(store_base, dest_index, positional_exponent)` triple:

```rust
let indexed_store = steps
    .iter()
    .enumerate()
    .filter(|(index, _)| {
        outer_loop.body.contains(&graph.block_of_step(*index))
            && !inner_loop.body.contains(&graph.block_of_step(*index))
    })
    .find_map(|(_, step)| { /* scaled `str` indexed by the outer counter */ });
let (store_base, dest_index, positional_exponent) = match indexed_store {
    Some(memory) => (
        memory.base,
        memory.index.unwrap_or_default(),
        outer_counter.clone(),
    ),
    None => {
        let footprint = if arch == "arm" {
            None
        } else {
            decode_x86_rmw_footprint(steps, &outer_counter)
        };
        match footprint {
            Some(footprint) => (
                footprint.base,
                footprint.counter,
                format!("{} - 1", outer_counter),
            ),
            None => {
                return Err(OuterCompositionRefusal::NoIndexedStore {
                    counter: outer_counter.clone(),
                })
            }
        }
    }
};
```

- On the indexed-`str` path the behaviour is identical to before (`store_base`, `dest_index =
index`, `positional_exponent = outer_counter`).
- On the x86 fallback: `store_base = footprint.base`, `dest_index = footprint.counter` (the outer
  counter), and `positional_exponent = "<outer_counter> - 1"`.
- The fallback is **x86-specific**. For `arch == "arm"` the decoder is never consulted, so an ARM
  stream with only a base-only store still refuses with `NoIndexedStore` (tested below).
- If the decoder returns `None`, the existing `NoIndexedStore { counter }` refusal is returned
  unchanged.
- The rest of the derivation (CFG loops, inner operand loads, index sum) is untouched.

### Why the destination position is `counter - 1`

Justification is `research/receipts/xcii253-x86-madd-transfer.md` §2.2: the outer counter is
incremented **before** the write (`inc r10`) and the destination pointer advances **after** it
(`add rsi, 0x8`). With `r10` starting at 0 and `rsi` at the destination base `p`:

| pass | `r10` after `inc` | store address `(%rsi)` | then `rsi += 8` |
|---|---:|---|---|
| 1 | 1 | `p + 0` | `p + 8` |
| 2 | 2 | `p + 8` | `p + 16` |
| k | k | `p + 8*(k−1)` | `p + 8*k` |

So at the store the destination limb index is `r10 − 1`, i.e. the effective address is
`p + 8*(r10 − 1)`. The positional weight is therefore taken at `r10 - 1`, which is a valid HOL
arithmetic expression; the live x86 route refuses at the inner-load stage before any weight is
rendered, so no downstream template is asked to consume `counter - 1` yet. The decoder is not
forced to emit a bare identifier.

## 3. Tests

The six XCII.288 tests moved with the code into `src/tools/arith_derive/eliminate.rs` (the
`dstep` helper is local to the new `#[cfg(test)] mod tests`). Two tests are added:

- `an_arm_stream_with_a_base_only_store_still_refuses_the_indexed_store` — a nested ARM
  `bignum_madd`-shaped decode whose only destination write is base-only (`str x6, [x1]`). It must
  still return `OuterCompositionRefusal::NoIndexedStore { counter: "x9" }`, proving the fallback is
  x86-specific and fails closed.
- `the_x86_madd_object_reaches_past_the_store_stage_if_the_bench_is_present` — disassembles
  `.bench/s2n-bignum/x86/generic/bignum_madd.o` when present (skips cleanly when absent), calls
  `OuterIndexRelation::derive(&steps, "x86", "r10", "rbx")`, and asserts the result is **not**
  `NoIndexedStore` (it is the later `IndexSumNotConstant`).

```console
$ tools/cap.sh 12G -- cargo test --offline --lib eliminate::tests -- --nocapture
running 8 tests
test tools::arith_derive::eliminate::tests::a_missing_pointer_induction_refuses_the_x86_rmw_role ... ok
test tools::arith_derive::eliminate::tests::a_mov_to_the_base_only_operand_is_not_an_rmw_add ... ok
test tools::arith_derive::eliminate::tests::a_second_memory_write_refuses_the_x86_rmw_role ... ok
test tools::arith_derive::eliminate::tests::an_indexed_arm_store_is_not_the_x86_rmw_role ... ok
test tools::arith_derive::eliminate::tests::the_x86_pointer_stride_rmw_footprint_is_decoded ... ok
test tools::arith_derive::eliminate::tests::an_arm_stream_with_a_base_only_store_still_refuses_the_indexed_store ... ok
test tools::arith_derive::eliminate::tests::the_x86_madd_object_decodes_if_the_bench_is_present ... ok
test tools::arith_derive::eliminate::tests::the_x86_madd_object_reaches_past_the_store_stage_if_the_bench_is_present ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 491 filtered out; finished in 0.01s
```

Test-count claims checked mechanically before citing:

```console
$ tools/check_claims.sh src/tools/arith_derive/eliminate.rs 8
check_claims: OK src/tools/arith_derive/eliminate.rs: cited 8, actual 8
$ tools/check_claims.sh src/tools/emit.rs 72
check_claims: OK src/tools/emit.rs: cited 72, actual 72
```

(`emit.rs` had 78 `#[test]` before the move and 72 after; `eliminate.rs` gains 8.)

## 4. The live route (release `emit_x86`, rebuilt from this source, capped)

```console
$ tools/cap.sh 12G -- target/release/emit_x86 \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/xmroff.tactic
ROUTE_REASON reason=variable-arith form=madd phases=2 direction=up counter=R10 head=0x1e test=0x7c ret=0x8e
ROUTE_REASON reason=principal-loop principal=1 head=0x1e tail=0x7f test=0x7c counter=R10 direction=up carry=R14:adc(["R15", "R13", "R14"]) nested=[1:R15:adc]
ROUTE_REASON reason=phase-detail idx=0 head=0x4c tail=0x65 test=0x65 counter=RBX dir=down loads=1 base=None
ROUTE_REASON reason=phase-detail idx=1 head=0x1e tail=0x7f test=0x7c counter=R10 dir=up loads=3 base=None
ROUTE_REASON reason=multitail-exits form=madd stated=0x84 decoded=0x8e
ROUTE_REASON reason=x86-exit-epilogue exit=0x84 ret=0x8e len=0xa steps=7
ROUTE_REASON reason=x86-rmw-footprint base=rsi value=r13 stride=8 counter=r10 induction=41 counter_step=15
REFUSED at close: "x86.bignum_madd.BIGNUM_MADD_CORRECT" parses as variable-length madd (phases=2 direction=up counter=R10 head=0x1e test=0x7c ret=0x8e); the typed product channel is established (T11.21.6), but the composed mechanism still cannot express the whole routine: the inner loop recurrence (counter ?) must be summed over its own bound before it can compose with the outer loop; the inner body (counter RBX) composes per iteration to `2 EXP 64^2*r15@1 + r13@1 + 2 EXP 64*r14@1 + 2 EXP 64^3*c4 = rax@0*qword ptr [r12] + r13@0 + 2 EXP 64*r14@0 + 2 EXP 64^2*r15@0 + 2 EXP 64^2*0x0` and sums over its decoded bound to `r13@N + 2 EXP 64*r14@N + 2 EXP 64^2*r15@N + 2 EXP 64^3*nsum {k | k < N} (\k. c4 k) = r13@0 + 2 EXP 64*r14@0 + 2 EXP 64^2*r15@0 + nsum {k | k < N} (\k. (rax k * qword ptr [r12] k)) + 2 EXP 64^2*nsum {k | k < N} (\k. 0x0 k)` (summed over the decoded counter RBX (down, 1 CFG block(s)): the register-window recurrence telescopes; the schoolbook positional weight and the outer composition are not part of this sum); the defect operator refuses: the relation is not a covered accumulator window: the recurrence must have exactly one negative contribution; the outer contract refuses: the two inner operand indices do not have a constant sum: expected two inner operand loads, decoded 0. The inner recurrence (counter RBX) is summed over its own decoded bound (T11.21.7); the outer composition is reported above (or its precise refusal). The 64x64->128 product is not the blocker. Target rows stay superseded (T11.7.1, T11.20.6).
cap.sh: group=… rc=1
```

- `rc=1`; **no `/tmp/xmroff.tactic` is written.**
- The exact clause that changed (verbatim):
  `the outer contract refuses: the two inner operand indices do not have a constant sum: expected two inner operand loads, decoded 0.`
  It is no longer
  `no destination store is indexed by the outer counter r10; the positional weight is not derived`.
- No panic, no non-proving tactic emission. The new `ROUTE_REASON reason=x86-rmw-footprint …` line is
  unchanged from XCII.288.

**What moved past the store stage:** `OuterIndexRelation::derive` now accepts the x86 base-only RMW
destination store as the destination write, resolving `store_base = rsi`, `dest_index = r10`, and
`positional_exponent = r10 - 1`.

**What now blocks:** the **inner operand-load role**. `derive` recognises inner operand loads only
by `ldr`; the x86 loads are `mov rax, qword ptr [r11]`-style, so zero inner loads are decoded and
the relation refuses at `IndexSumNotConstant` (`expected two inner operand loads, decoded 0`) before
it can check that their indices sum to the outer counter. That is the next named gap, not the store.

## 5. Validation

```console
$ tools/cap.sh 12G -- cargo build --offline
    Finished `dev` profile … rc=0
$ tools/cap.sh 12G -- cargo test --offline --no-fail-fast
RC=0
test result: ok blocks = 183
test result: FAILED blocks = 0
$ tools/cap.sh 12G -- cargo clippy --offline -- -D warnings
    Finished `dev` profile … rc=0
$ tools/cap.sh 12G -- cargo clippy --offline --tests -- -D warnings
    Finished `dev` profile … rc=0
```

Full suite: **183 `test result: ok` blocks, 0 FAILED** (baseline 183 or later).

### Goldens unchanged (same final binaries)

```console
$ TEKMERION_STRICT_ZT=1 target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/g_madd.tactic
$ target/debug/emit       --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/a_add.tactic
$ target/release/emit_x86 --task x86.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/x_add.tactic
9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0  /tmp/g_madd.tactic  470313
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  /tmp/a_add.tactic   376129
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  /tmp/x_add.tactic   372319
```

x86 madd still refuses (`rc=1`, no output file). The role-X fallback never fires for the ARM madd
or ARM add paths (`arch == "arm"`), and the x86 add path has no madd outer contract, so those
outputs are unchanged.

## 6. Scope — derive only

**What this does:** it moves the outer-index refusal past the store stage by accepting the decoded
x86 role-X pointer-stride RMW as the destination write, including the `counter - 1` positional
position justified by `xcii253` §2.2.

**What this does not do:** it does **not** attempt the proof, emit a proving tactic, or close x86
`bignum_madd`. The accepted ledger remains **254/898**; target 255 is not claimed.

**Remaining proof obligations before a close:**

1. **The x86 inner operand-load role.** `derive` must recognise `mov reg, qword ptr [base]` /
  indexed x86 loads as the two inner operand loads (and their indices' constant sum), so the
  relation advances past `IndexSumNotConstant`.
2. **The downstream weight consumer.** When a relation is finally constructed with
  `positional_exponent = "<counter> - 1"`, the weighted-telescope renderer must accept the
  arithmetic exponent `B^(counter - 1)` rather than only a bare counter identifier. This task does
  not force that path; it would be a named refusal if a consumer assumed a bare identifier.
3. **The store-conservation close over the pointer induction** (XCII.253/XCII.288 §6, unchanged):
  consume the pre-store limb as an input to the RMW `add`, render the limb from the induction, and
  re-check against the x86 register arrangement.

No HOL, no proof build, no evaluator.
