# XCII.292 — recognise the x86 inner operand loads and post-increment (derive only)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (base `4173795`, the XCII.291 commit).
- **Task:** XCII.292, **derive stage only**. Teach the inner-operand-load scan of
  `OuterIndexRelation::derive` (`src/tools/arith_derive/eliminate.rs`) the x86 Intel forms
  `mov reg, qword ptr [...]` / `mul|imul qword ptr [...]` and the separate pointer post-increment
  (`add base, 0x8`), so the outer composition refuses *later* than the "decoded 0" inner-load gap.
- **Result in one line:** the live x86 `bignum_madd` route now decodes **both** inner operand loads
  and no longer says `expected two inner operand loads, decoded 0`; it refuses at the outer-index
  sum instead: `the inner operand indices sum to '-1 + r10', not the outer counter 'r10'`.
  **Derive only: no close, no theorem, no evaluator `OK`. Coverage stays at 254/898; target 255 is
  NOT claimed.**

---

## 1. What the x86 inner body is

From `research/receipts/xcii253-x86-madd-transfer.md` §2.1, the decoded (Intel, destination-first)
inner body is:

```
50: mov  rax, qword ptr [r11 + rbx*8]   ; operands ["rax", "qword ptr [r11 + rbx*8]"]
54: mul  qword ptr [r12]                ; operands ["qword ptr [r12]"]
58: add  r12, 0x8                       ; the pointer induction for the [r12] load
5c: add  r13, rax
5f: adc  r14, rdx
62: adc  r15, 0x0
66: dec  rbx
69: jne  0x50
```

One load is **indexed** (`[r11 + rbx*8]`, index `rbx`, scale 8 = one limb); the other is
**base-only with a separate post-increment** (`[r12]`, then `add r12, 0x8`). The registers are
whatever the disassembler emits (upper or lower case, `index*8` or `8*index`, spaces optional); the
parser normalises them.

## 2. The parser

Added to `src/tools/arith_derive/eliminate.rs`:

```rust
fn parse_x86_memory_operand(text: &str) -> Option<(String, Option<(String, usize)>)>
```

- Requires the `qword ptr [...]` prefix the disassembler emits (case-insensitive), lower-cases the
  result, and returns `(base, Some((index, scale_bytes)))` or `(base, None)`.
- Accepts `[base]`, `[base + index*scale]`, `[base + disp]` and
  `[base + index*scale + disp]`; either factor order (`rbx*8` / `8*rbx`) is accepted, and the two
  spacing styles `[r11+rbx*8]` (GNU) and `[r11 + 8*rbx]` (LLVM) both parse.
- A numeric displacement is accepted but **ignored for the limb index** (it does not name a limb).
- Rejects anything else: ARM memory syntax (`[x1, x9, lsl #3]`), a missing `qword ptr`, two bases
  (`[rax + rbx]`), two indices, a negative base/index, or a malformed address.

The core `parse_x86_memory_core` returns `X86Memory { base, index, displacement }`. A shared internal
parser also reads the address of an x86 `lea`, which carries no `qword ptr` prefix; that use keeps
the displacement because it is part of the pointer's definition (see §3).

## 3. The inner-load / post-increment rules

The inner-body scan keeps the **ARM path byte-for-byte unchanged** (`if arch == "arm"`: `ldr`, memory
`operands[1]`, post-increment when `operands[2]` starts with `#`). For x86 (`arch != "arm"`):

- **A load is** `mov reg, <memory>` where `operands[0]` is a general register and `operands[1]` is
  memory, **or** `mul` / `imul <memory>` where `operands[0]` is memory.
- **Indexed term:** a memory index with **scale 8** contributes one limb. If the index is the inner
  counter it is the binder (`LimbIndex::symbol(inner_counter)`); otherwise it is the tracked index
  (`tracker.index_of`). A scale other than 8 is not a limb index and the load is skipped.
- **Base-only term:** `LimbIndex::zero()`, plus the pointer's base limb from `tracker.pointers`
  (populated by the x86 `lea` setup, below).
- **Post-increment:** a later `add <base>, <imm>` in the inner body (after the load) with a positive
  multiple of 8; the stride is `imm / 8` limbs. It is treated exactly like the ARM post-increment:
  with a downward counter the passes so far are `entry - t`, so `base_limb += inner_entry * stride`
  and `inner_coefficient -= stride`.
- The existing filter (`post_increment || other_terms != 0 || inner_coefficient != 0`), the
  `loads.len() != 2` check, and the coefficient-sum cancellation check are **unchanged and not
  loosened**.

To make the pointer base limbs resolvable, two supporting pieces were added to `IndexTracker`:

- **`lea` setup:** `lea dest, [base + index*8 + disp]` records `pointers[dest] = (base, index + disp/8)`.
  `lea r12, [rcx + rax*8]` therefore gives `r12` base limb `rax`; `lea r11, [r9 + rdx*8 - 0x8]` gives
  `r11` base limb `rdx - 1`. A form the limb tracker cannot represent (scale ≠ 8, non-multiple-of-8
  displacement) clobbers the destination rather than guessing.
- **x86 two-operand `sub`:** `sub d, s` (and `sub d, imm`) is tracked as `d = d - s`, so the setup's
  `sub rdx, rbx` and `sub rbx, rax` relate the pointer bases to the outer counter. The ARM
  three-operand `sub`/`add` forms are untouched (an ARM stream never has a two-operand arithmetic
  form, so the ARM path's behaviour is unchanged).

Nothing about the ARM store search, the ARM load scan, or the accepted answers changes.

## 4. Tests

Five tests added in `src/tools/arith_derive/eliminate.rs` `#[cfg(test)] mod tests`:

- `the_x86_indexed_inner_load_exposes_its_base_index_and_scale` — `["rax","qword ptr [r11 + rbx*8]"]`
  gives base `r11`, index `rbx`, scale 8 (both factor orders).
- `the_x86_base_only_inner_load_has_no_index` — `qword ptr [r12]` gives base `r12`, no index.
- `the_x86_memory_parser_ignores_displacement_and_rejects_other_forms` — displacement ignored; ARM
  syntax and non-`qword ptr` forms rejected.
- `a_separate_add_is_recognised_as_the_x86_pointer_post_increment` — `add r12, 0x8` is stride 1;
  `add r13, rax` and `add r12, 0x4` are not.
- `the_arm_inner_loads_are_not_parsed_as_x86_memory` — the x86 parser rejects `[x14]`, and the ARM
  stream still refuses with `NoIndexedStore`.
- `the_x86_madd_object_recognises_the_two_inner_loads_if_the_bench_is_present` — disassembles
  `.bench/s2n-bignum/x86/generic/bignum_madd.o` when present (skips cleanly when absent) and asserts
  `OuterIndexRelation::derive("x86","r10","rbx")` is **not** `IndexSumNotConstant`.

```console
$ tools/cap.sh 12G -- cargo test --offline --lib eliminate::tests -- --nocapture
running 14 tests
… all ok …
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 491 filtered out; finished in 0.01s
```

Test-count claims checked mechanically before citing:

```console
$ tools/check_claims.sh src/tools/arith_derive/eliminate.rs 14
check_claims: OK src/tools/arith_derive/eliminate.rs: cited 14, actual 14
```

(`eliminate.rs` had 9 tests after XCII.291; XCII.292 adds 5.)

## 5. The live route — the new refusal

Release `emit_x86` rebuilt from this source, capped:

```console
$ tools/cap.sh 12G -- target/release/emit_x86 \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/xmload.tactic
ROUTE_REASON reason=variable-arith form=madd phases=2 direction=up counter=R10 head=0x1e test=0x7c ret=0x8e
ROUTE_REASON reason=principal-loop principal=1 head=0x1e tail=0x7f test=0x7c counter=R10 direction=up carry=R14:adc(["R15", "R13", "R14"]) nested=[1:R15:adc]
ROUTE_REASON reason=phase-detail idx=0 head=0x4c tail=0x65 test=0x65 counter=RBX dir=down loads=1 base=None
ROUTE_REASON reason=phase-detail idx=1 head=0x1e tail=0x7f test=0x7c counter=R10 dir=up loads=3 base=None
ROUTE_REASON reason=multitail-exits form=madd stated=0x84 decoded=0x8e
ROUTE_REASON reason=x86-exit-epilogue exit=0x84 ret=0x8e len=0xa steps=7
ROUTE_REASON reason=x86-rmw-footprint base=rsi value=r13 stride=8 counter=r10 induction=41 counter_step=15
REFUSED at close: "x86.bignum_madd.BIGNUM_MADD_CORRECT" parses as variable-length madd (phases=2 direction=up counter=R10 head=0x1e test=0x7c ret=0x8e); … the outer contract refuses: the inner operand indices sum to `-1 + r10`, not the outer counter `r10`, so the weight is not B^(i+j). …
cap.sh: group=… rc=1
```

- `rc=1`; **no `/tmp/xmload.tactic` is written.**
- The clause that changed (verbatim). It was:
  `the outer contract refuses: the two inner operand indices do not have a constant sum: expected two inner operand loads, decoded 0.`
  It now is:
  "the outer contract refuses: the inner operand indices sum to `-1 + r10`, not the outer counter
  `r10`, so the weight is not B^(i+j)."
- No `decoded 0` clause remains anywhere in the run (grep count 0).

**What is now decoded:** the two inner operand loads. The indexed load is base `r11` + index `rbx`
one limb (so its index is `rdx - 1 + t`), and the base-only `mul` is at `r12` with a one-limb
post-increment (so its index is `rax + (entry - t) = rbx - t`). The inner coefficient cancels
(`+1 - 1 = 0`), and the constant sum of the two indices is `r10 - 1` (rendered `-1 + r10`).

**What still blocks the close:** the sum `r10 - 1` is **not** the outer counter `r10`, so the strict
outer-counter check returns `IndexSumDoesNotMatchOuter` (the derive stage never reaches a weight
renderer). `r10 - 1` is exactly the destination index XCII.291 derived from the pointer-stride RMW
(`positional_exponent = "r10 - 1"`), so the operand diagonal and the destination position agree with
each other but not with the bare counter name. Accepting the relation would mean comparing the
operand sum against the *destination index* `r10 - 1` rather than the counter `r10`, and then the
downstream consumers (`OuterCompositionCertificate::check` at the `sum.is_symbol(outer)` test and
`WeightedSummationCertificate::check` at `positional_exponent == bound.counter`) would still need to
consume an arithmetic exponent `B^(r10 - 1)`. Per the brief, this task stops at the first named
refusal instead of forcing a bad expression; the `r10 - 1` consumer is the next named gap.

## 6. Validation

```console
$ tools/cap.sh 12G -- cargo build --offline
    Finished `dev` profile … rc=0
$ tools/cap.sh 12G -- cargo clippy --offline -- -D warnings
    Finished `dev` profile … rc=0
$ tools/cap.sh 12G -- cargo clippy --offline --tests -- -D warnings
    Finished `dev` profile … rc=0
```

### Goldens unchanged (byte-identical)

```console
$ TEKMERION_STRICT_ZT=1 target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/g_madd.tactic
$ target/debug/emit       --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/g_add.tactic
$ target/debug/emit_x86   --task x86.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/g_xadd.tactic
9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0  /tmp/g_madd.tactic  470313
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  /tmp/g_add.tactic   376129
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  /tmp/g_xadd.tactic  372319
```

x86 madd still refuses (`rc=1`, no output file). The ARM paths are untouched (`arch == "arm"`
branches verbatim), and the x86 `add` path has no madd outer contract, so those outputs are unchanged.

### Full suite — one pre-existing failure, unrelated to this change

```console
$ tools/cap.sh 12G -- cargo test --offline --no-fail-fast
RC=101
test result: ok      blocks = 182
test result: FAILED  blocks = 1
```

The only failing test is `tests/xcii228_sealed_freeze.rs::the_freeze_is_deterministic`
(`assertion left == right failed: the freezer must reproduce the committed frozen.json byte for
byte`). It is **pre-existing and independent of XCII.292**:

- `research/sealed/frozen.json` was last frozen at XCII.288 (`f94ca71`). It records
  `target/release/emit` = 5334760 B / `6a1d3cbf…` and `target/release/emit_x86` = 5187944 B /
  `3054b4b7…`.
- The release engine was rebuilt at 08:56 during XCII.291 (`4173795`, committed 08:57), before this
  task. The untouched `target/release/emit` is **5342568 B** (mtime 08:56:29) and already did not
  match the committed manifest; this task then rebuilt `emit_x86` for the live route.
- Every source change in this task is confined to `src/tools/arith_derive/eliminate.rs`; the sealed
  manifest is unchanged. Clearing this test requires re-freezing the sealed engine, which the brief
  forbids ("do not edit … the sealed manifest"), so it is reported, not fixed.

No failure is attributable to XCII.292: all 182 other `test result: ok` blocks pass, including the
14 `eliminate::tests` and every `shape`/sealed-spec/object-driven test.

## 7. Scope — derive only

**What this does:** it decodes the x86 inner operand loads and their pointer post-increment, so the
`bignum_madd` outer-index derivation moves past `expected two inner operand loads, decoded 0` to the
constant-sum stage.

**What this does not do:** it does **not** attempt the proof, emit a proving tactic, or close x86
`bignum_madd`. `IndexSumDoesNotMatchOuter` is returned, no relation is constructed, no accepted
answer changes, and **coverage stays at 254/898**; target 255 is not claimed.

**Remaining proof obligations before a close:**

1. **The `r10 - 1` operand diagonal.** Reconcile the operand sum `r10 - 1` with the destination
   index `r10 - 1` (XCII.291), rather than comparing against the bare outer counter `r10`, and make
   the weighted-telescope certificate accept an arithmetic exponent `B^(r10 - 1)`.
2. **The inner recurrence sum** (the pre-existing `counter ?` gap above) and the defect-operator
   window refusal, unchanged by this task.
3. **The store-conservation close over the pointer induction** (XCII.253/XCII.288 §6, unchanged).

No HOL, no proof build, no evaluator.

---

**derive only; no close; coverage 254/898.**

## 8. Diff and resources

```console
$ git --no-pager diff --stat
 src/tools/arith_derive/eliminate.rs | 376 +++++++++++++++++++++++++++++++++++++++++++++++++++++---
 1 file changed, 357 insertions(+), 19 deletions(-)
```

Only `src/tools/arith_derive/eliminate.rs` is modified (plus this receipt). `src/tools/emit.rs`,
`tools/bridge.ml`, `research/axis-a/*`, and the sealed manifest are untouched. `.bench/` is not
committed. `free -g` before the run: 68 GiB available (well above 3× the 12 G cap); all builds and
test runs went through `tools/cap.sh … 12G --`.
