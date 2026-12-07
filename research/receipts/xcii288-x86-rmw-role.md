# XCII.288 — decode and type the x86 pointer-stride RMW destination role (T11.50.7.1, decode half)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (base `f2ade5f`, `XCII.287`).
- **Task:** T11.50.7.1, **decode/type half only**. Introduce a typed role X for the x86
  `bignum_madd` destination write, with tests, and record it in a route diagnostic.
- **Result in one line:** the x86 `madd` destination write is now decoded structurally as a
  base-only read-modify-write destination (`add qword ptr [rsi], r13`) whose position is
  carried by a pointer induction (`add rsi, 0x8`) and an outer-counter induction (`inc r10`),
  and the emitter prints
  `ROUTE_REASON reason=x86-rmw-footprint base=rsi value=r13 stride=8 counter=r10 induction=41 counter_step=15`
  before the unchanged refusal. **Decode only: no close, no theorem, no evaluator `OK`. Coverage
  stays at 254/898; target 255 is NOT claimed.**

---

## 1. The decoded pattern (structural, from the step stream)

The receipt `research/receipts/xcii253-x86-madd-transfer.md` established the x86 shape at the
instruction. The decoder here selects it from the decoded steps alone (no task id, routine name,
or hard-coded register). In the trimmed decode the three decisive steps are:

```text
 step 15   raw 0x25 (trim 0x21)   inc   r10                     ; outer counter, before the write
 step 36   raw 0x6b (trim 0x67)   add   qword ptr [rsi], r13     ; base-only RMW destination write
 step 41   raw 0x7c (trim 0x78)   add   rsi, 0x8                 ; pointer induction, after the write
```

(Numbers are `Step.index`, 1-based program order after `ENDBR64` is trimmed. Verified against
`llvm-objdump -d --no-show-raw-insn -M intel` of `.bench/s2n-bignum/x86/generic/bignum_madd.o`;
the integration test below asserts the same mapping.)

The outer counter `r10` never indexes a memory operand. At the store the destination limb index
is `r10 − 1`, because the counter increments before the store and the pointer increments after it;
the effective address is `rsi_entry + 8 * (r10 − 1)`. The role therefore lives in the pointer
induction, not in an index operand.

## 2. The typed descriptor and decoder

In `src/tools/emit.rs`, next to `WriteFootprint` / `decode_store_footprint` (the ARM close's
descriptor, which is untouched):

```rust
/// The x86 base-only read-modify-write destination write (role X, XCII.253).
#[derive(Debug, Clone, PartialEq, Eq)]
struct X86RmwFootprint {
    /// Destination base register of the base-only memory operand (`rsi`).
    base: String,
    /// The register added into memory (`r13`), the low accumulator word.
    value_register: String,
    /// Byte stride decoded from the pointer induction `add base, 0x8` (`8`).
    stride_bytes: usize,
    /// The outer counter advanced by `inc counter` before the write (`r10`).
    counter: String,
    /// Decoded step index of the pointer induction `add base, 0x8`.
    induction_step: usize,
    /// Decoded step index of the counter induction `inc counter`.
    counter_step: usize,
}

fn decode_x86_rmw_footprint(
    steps: &[derive::Step],
    outer_counter: &str,
) -> Option<X86RmwFootprint> { /* ... */ }
```

Selection is fail-closed; every condition must hold:

1. exactly one `add` whose destination is a **base-only** memory operand
   (`qword ptr [<base>]`, no displacement/index/scale) and whose other operand is a general
   register (the RMW add);
2. exactly one pointer induction `add <base>, <positive immediate>` on that same base, with
   `step.index` **after** the RMW;
3. exactly one `inc <outer_counter>`, with `step.index` **before** the RMW (case-insensitive
   match against the route's `outer_counter`);
4. **no other memory write** anywhere in the routine. The memory-write test treats operand 0 as
   the Intel-syntax destination and exempts the read-only `cmp`/`test`/`mul`/`imul`/`div`/
   `idiv`/`lea`/`nop` forms; an unknown mnemonic with a memory first operand counts as a write, so
   the decoder fails closed.

Helpers: `base_only_x86_memory` (parse `qword ptr [base]`), `x86_immediate` (`#0x8`/`0x8`),
`x86_writes_memory`.

## 3. The route diagnostic

In the `VarArith::Madd` route (after the partial-candidate early return), for `arch == "x86"` the
decoder is run over the outer phase's counter (`plan.nested` → `plan.phases[pair.outer].counter`).
On success it prints one line before the existing refusal. The refusal text and every emitted
artifact are unchanged.

Verbatim run (`target/release/emit_x86`, rebuilt from this source, capped):

```console
$ tools/cap.sh 12G -- target/release/emit_x86 \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/xm.tactic
ROUTE_REASON reason=variable-arith form=madd phases=2 direction=up counter=R10 head=0x1e test=0x7c ret=0x8e
ROUTE_REASON reason=principal-loop principal=1 head=0x1e tail=0x7f test=0x7c counter=R10 direction=up carry=R14:adc(["R15", "R13", "R14"]) nested=[1:R15:adc]
ROUTE_REASON reason=phase-detail idx=0 head=0x4c tail=0x65 test=0x65 counter=RBX dir=down loads=1 base=None
ROUTE_REASON reason=phase-detail idx=1 head=0x1e tail=0x7f test=0x7c counter=R10 dir=up loads=3 base=None
ROUTE_REASON reason=multitail-exits form=madd stated=0x84 decoded=0x8e
ROUTE_REASON reason=x86-exit-epilogue exit=0x84 ret=0x8e len=0xa steps=7
ROUTE_REASON reason=x86-rmw-footprint base=rsi value=r13 stride=8 counter=r10 induction=41 counter_step=15
REFUSED at close: "x86.bignum_madd.BIGNUM_MADD_CORRECT" parses as variable-length madd (phases=2 direction=up counter=R10 head=0x1e test=0x7c ret=0x8e); the typed product channel is established (T11.21.6), but the composed mechanism still cannot express the whole routine: the inner loop recurrence (counter ?) must be summed over its own bound before it can compose with the outer loop; the inner body (counter RBX) composes per iteration to `2 EXP 64^2*r15@1 + r13@1 + 2 EXP 64*r14@1 + 2 EXP 64^3*c4 = rax@0*qword ptr [r12] + r13@0 + 2 EXP 64*r14@0 + 2 EXP 64^2*r15@0 + 2 EXP 64^2*0x0` and sums over its decoded bound to `r13@N + 2 EXP 64*r14@N + 2 EXP 64^2*r15@N + 2 EXP 64^3*nsum {k | k < N} (\k. c4 k) = r13@0 + 2 EXP 64*r14@0 + 2 EXP 64^2*r15@0 + nsum {k | k < N} (\k. (rax k * qword ptr [r12] k)) + 2 EXP 64^2*nsum {k | k < N} (\k. 0x0 k)` (summed over the decoded counter RBX (down, 1 CFG block(s)): the register-window recurrence telescopes; the schoolbook positional weight and the outer composition are not part of this sum); the defect operator refuses: the relation is not a covered accumulator window: the recurrence must have exactly one negative contribution; the outer contract refuses: no destination store is indexed by the outer counter r10; the positional weight is not derived. The inner recurrence (counter RBX) is summed over its own decoded bound (T11.21.7); the outer composition is reported above (or its precise refusal). The 64x64->128 product is not the blocker. Target rows stay superseded (T11.7.1, T11.20.6).
cap.sh: group=2876821 rc=1 sampled_group_peak_rss_kb=65632 max_process_vmhwm_kb=70924
```

- `rc=1`; **no `/tmp/xm.tactic` is written** (`ls: cannot access '/tmp/xm.tactic': No such file or directory`).
- The refusal text is the same as before this change; the only new output is the preceding
  `ROUTE_REASON reason=x86-rmw-footprint …` line.

## 4. Tests (hermetic synthetic steps + optional live object)

Five hermetic tests build the step streams with `dstep` and never read `.bench`. One optional
integration test disassembles the live object and skips cleanly when it is absent.

```console
$ tools/cap.sh 12G -- cargo test --offline --lib rmw -- --nocapture
running 5 tests
test tools::emit::backend_tests::an_indexed_arm_store_is_not_the_x86_rmw_role ... ok
test tools::emit::backend_tests::a_missing_pointer_induction_refuses_the_x86_rmw_role ... ok
test tools::emit::backend_tests::a_second_memory_write_refuses_the_x86_rmw_role ... ok
test tools::emit::backend_tests::a_mov_to_the_base_only_operand_is_not_an_rmw_add ... ok
test tools::emit::backend_tests::the_x86_pointer_stride_rmw_footprint_is_decoded ... ok
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 490 filtered out; finished in 0.00s

$ tools/cap.sh 12G -- cargo test --offline --lib the_x86_madd_object_decodes_if_the_bench_is_present -- --nocapture
running 1 test
test tools::emit::backend_tests::the_x86_madd_object_decodes_if_the_bench_is_present ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 494 filtered out; finished in 0.92s
```

- positive: `base=rsi`, `value=r13`, `stride=8`, `counter=r10`, `induction_step=4`,
  `counter_step=1` on the synthetic stream (a load is included and is not mistaken for a write);
- ARM-shaped indexed store only → `None`;
- a second memory write → `None`;
- a missing pointer induction → `None`;
- a `mov` (overwrite) to the base-only operand instead of the RMW `add` → `None`;
- live object: decodes the real `.bench/s2n-bignum/x86/generic/bignum_madd.o` and asserts
  `base=rsi`, `value=r13`, `stride=8`, `counter=r10`, and that `steps[induction_step-1]` is
  `add rsi, 0x8` while `steps[counter_step-1]` is `inc r10` (skips when the file is absent).

## 5. Validation

```console
$ tools/cap.sh 12G -- cargo build --offline
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.47s
cap.sh: group=2873651 rc=0 …

$ tools/cap.sh 12G -- cargo test --offline --no-fail-fast
RC=0
test result: ok blocks = 183
test result: FAILED blocks = 0
failing tests = none
```

The full suite reports **183 `test result: ok` blocks and 0 FAILED** (baseline 182 or later).
The `#[test]` count in `src/tools/emit.rs` was checked mechanically before citing:
`tools/check_claims.sh src/tools/emit.rs 76` → `OK (cited 76, actual 76)`.

```console
$ tools/cap.sh 12G -- cargo clippy --offline -- -D warnings
    Finished `dev` profile … rc=0
$ tools/cap.sh 12G -- cargo clippy --offline --tests -- -D warnings
    Finished `dev` profile … rc=0
```

### Goldens unchanged (same final binaries)

```console
$ TEKMERION_STRICT_ZT=1 target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/g_madd.tactic
$ target/debug/emit       --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/a_add.tactic
$ target/release/emit_x86 --task x86.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/x_add.tactic
9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0  /tmp/g_madd.tactic  470313
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  /tmp/a_add.tactic   376129
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  /tmp/x_add.tactic   372319
```

`x86-rmw-footprint` appears 0 times in the ARM madd, ARM add and x86 add logs, so no other task's
output changes.

### Mechanical re-freeze (bookkeeping only)

The sealed-engine pin `research/sealed/frozen.json` had gone stale when the engine changed after
the last freeze (`XCII.282`), so `tests/xcii228_sealed_freeze.rs::the_freeze_is_deterministic`
was already failing before this task. Rebuilding both release engines and re-running the provided
`tools/freeze_sealed_engine.py` restores the pin to the current bytes; only the two
`engine_binaries` entries change. The **sealed manifest `research/sealed/targets.json`
(`manifest_sha256 4437f90f…`) is untouched.** The immediately-preceding freeze was preserved at
`research/sealed/frozen-superseded-2911712.json`.

```console
$ python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ python3 tools/freeze_sealed_engine.py --out /tmp/frozen2.json && cmp research/sealed/frozen.json /tmp/frozen2.json && echo IDENTICAL
IDENTICAL
  emit     release 6a1d3cbfc73370ed6a46c1921b947442ab1751ae764047bdbb87489538570c72  5334760
  emit_x86 release 3054b4b711308d90139f1a763299bf4c937c485a08f08b777b1ad696ac1887ab  5187944
$ git --no-optional-locks status --porcelain -- research/sealed/targets.json   # (empty)
```

## 6. Scope — decode only

**What is decoded:** the typed x86 pointer-stride RMW destination role — base, value register,
stride, outer counter, and the two decoded induction step indices — selected structurally from the
step stream and recorded in a route diagnostic.

**What this does not do:** it does **not** attempt the proof, emit a non-proving tactic, or close
x86 `bignum_madd`. The refusal is unchanged. The accepted ledger remains **254/898**; target 255
is not claimed.

**Remaining proof obligations before a close:**

1. **The store-conservation relation over the pointer induction.** The ARM close conserves one
   destination limb written at `[base, counter, lsl #3]`. On x86 the same limb is read and
   rewritten by the RMW `add qword ptr [base], value`, and its address is
   `base_entry + 8·(counter − 1)` via the pointer induction. The conservation step must consume
   the pre-store limb as an input to the `add` (not assume overwrite), render the limb index from
   the induction (`counter − 1`), and be re-checked against the x86 register arrangement
   (`r13`/`r14` carried words; the old limb is the `add`'s destination, not a prologue addend).
2. **The outer contract.** `OuterIndexRelation::derive` still refuses at
   `OuterCompositionRefusal::NoIndexedStore { counter: "r10" }` because it looks only for a
   scaled indexed `str`. A close must derive the positional weight `B^(r10−1)` from role X rather
   than from an index operand, and the x86 inner operand-load roles (currently recognised only by
   `ldr`) must be supplied too. Those are the facts this decode half does not establish.

No HOL, no proof build, no evaluator.
