# XCII.450 / T11.77.18 — `x86.bignum_cmadd` two-phase composition

Date: 2026-12-10
Repo: `/mnt/1tb_kingston/Tekmerion`
Branch: `staging` (HEAD `c332664`; `main` and `staging` are the same commit)
Target: `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT`
Query: `.bench/xcii449/cmadd.query`, sha256 `080b3d2ebe19d1dae836d92e506ebead50be7f4b01a49271852a90907aafde25`
Object: `.bench/s2n-bignum/x86/generic/bignum_cmadd.o`, sha256 `88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1`

**Outcome: `different-residual`.** The original refusal was a *false* add/sub
form conflict raised by the versioned lift. A general extension of the lift
(operand-checked carry materialisation, plus a typed mask→carry channel in the
consuming equation) removes that conflict, and the **principal phase now
composes to an exact typed relation** (certificate replays). The emitter still
refuses, now with a *different and precise* residual: the second phase's
memory-destination carry propagation cannot be lifted (no memory SSA), and the
two sequential phases are not composed because they are disjoint CFG regions
(`nested=[]`), while the candidate assembler is gated on `plan.nested`. No
answer was emitted, so `PASS_CLOSE_TACTIC` was never reached and no HOL run was
made (0 of the 4-invocation budget used). See §6–§7.

---

## 1. Reproduction (before the change)

Command (exactly as briefed), run under the mandatory cap:

```
tools/cap.sh 8G -- ./target/debug/emit_x86 \
  --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
  --query .bench/xcii449/cmadd.query \
  --theorem BIGNUM_CMADD_CORRECT --op cmadd --mode answer \
  --out .bench/xcii450/cmadd.answer
```

stdout (route census):

```
ROUTE_REASON reason=variable-arith form=madd phases=2 direction=down counter=RCX head=0x2d test=0x4e ret=0x7f
ROUTE_REASON reason=principal-loop principal=0 head=0x2d tail=0x4e test=0x4e counter=RCX direction=down carry=RDX:sub(["R11", "RBX", "RDX"]) nested=[]
ROUTE_REASON reason=phase-detail idx=0 head=0x2d tail=0x4e test=0x4e counter=RCX dir=down loads=2 base=Some(1)
ROUTE_REASON reason=phase-detail idx=1 head=0x6b tail=0x75 test=0x75 counter=RDI dir=down loads=0 base=Some(1)
ROUTE_REASON reason=multitail-exits form=madd stated=0x7e decoded=0x7f
ROUTE_REASON reason=x86-exit-epilogue exit=0x7e ret=0x7f len=0x1 steps=2
```

stderr (the refusal; `cap.sh` line included verbatim):

```
REFUSED at close: "BIGNUM_CMADD_CORRECT" parses as variable-length madd (phases=2 direction=down counter=RCX head=0x2d test=0x4e ret=0x7f); the typed product channel is established (T11.21.6), but the composed mechanism still cannot express the whole routine: the versioned lift refused the body: the decoded body contains 2 add/sub-with-carry steps with conflicting forms; no inner phase is decoded. The missing composed facts are the inner-loop recurrence summed over its own bound (T11.21.7) and the register-carried accumulator words as channels across the two loops; the 64x64->128 product is no longer the blocker. Target rows stay superseded (T11.7.1, T11.20.6).
cap.sh: group=2160567 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

Exit code `1`; `.bench/xcii450/cmadd.answer` is **not** created. This matches the
XCII.449 record exactly.

## 2. Decoded body

`objdump -d -M intel .bench/s2n-bignum/x86/generic/bignum_cmadd.o`
(stored verbatim as `.bench/xcii450/cmadd.objdump.txt`):

```
   0: endbr64
   4: push   rbx
   5: cmp    rdi,rcx
   8: cmovb  rcx,rdi
   c: sub    rdi,rcx
   f: xor    r11,r11
  12: test   rcx,rcx
  15: je     7f <Lbignum_cmadd_end>
  17: mov    r9,rdx
  1a: mov    rax,QWORD PTR [r8]
  1d: mul    r9
  20: add    QWORD PTR [rsi],rax
  23: mov    r11,rdx
  26: mov    r10d,0x1
  2c: dec    rcx
  2f: je     54 <Lbignum_cmadd_hightail>
  31: adc    r11,QWORD PTR [rsi+r10*8]      <- principal-phase head (route 0x2d)
  35: sbb    rbx,rbx                        <- carry materialisation
  38: mov    rax,QWORD PTR [r8+r10*8]
  3c: mul    r9
  3f: sub    rdx,rbx                        <- folds the materialised carry back
  42: add    rax,r11
  45: mov    QWORD PTR [rsi+r10*8],rax
  49: mov    r11,rdx
  4c: inc    r10
  4f: dec    rcx
  52: jne    31 <Lbignum_cmadd_loop>        <- principal-phase tail (route 0x4e)
  54: adc    r11,0x0
  58: test   rdi,rdi
  5b: je     7f <Lbignum_cmadd_end>
  5d: add    QWORD PTR [rsi+r10*8],r11
  61: mov    r11d,0x0
  67: inc    r10
  6a: dec    rdi
  6d: je     7b <Lbignum_cmadd_highend>
  6f: adc    QWORD PTR [rsi+r10*8],r11      <- second-phase head (route 0x6b)
  73: inc    r10
  76: dec    rdi
  79: jne    6f <Lbignum_cmadd_tloop>        <- second-phase tail (route 0x75)
  7b: adc    r11,0x0
  7f: mov    rax,r11
  82: pop    rbx
  83: ret
```

The emitter strips the 4-byte `endbr64`, so its offsets are the `objdump`
offsets minus `0x4` (e.g. route head `0x2d` = `0x31`; route ret `0x7f` = `0x83`;
route `exit=0x7e` = the `pop rbx` at `0x82`). Both reported phases are the
decoded loops:

| route phase | head | tail/test | counter | direction | loads | semantic role |
|---|---|---|---|---|---|---|
| 0 (principal) | `0x2d` (`adc r11,[z+i]`) | `0x4e` (`jne`) | `RCX` | down | 2 | schoolbook multiply-accumulate `z += c*x` over `min(p,n)` limbs, carry-save in `R11`/`RDX` |
| 1 | `0x6b` (`adc [z+i],r11`) | `0x75` (`jne`) | `RDI` | down | 0 | tail carry-propagation: push the leftover carry through the remaining `p-n` destination limbs |

## 3. Why the original lift refused: a false form conflict

`lift_body_events` counted every `reads_carry` add/sub form in the principal
slice. The slice `0x31..0x4f` contains exactly two such steps:

* `adc r11,[z+i]` — `Form::Add`;
* `sbb rbx,rbx` — `Form::Sub`.

The check `if adds && subs { return Err(AmbiguousForm{candidates:2}) }` therefore
fired (hence "2 add/sub-with-carry steps with conflicting forms").

But `sbb r,r` is not a digit sum. `src/tools/derive.rs:239-241` installs the
x86 `sbb` semantics with `self_materialising`:

```
240:        always_link(writes_carry(reads_carry(self_materialising(sbb2)))),
```

and the doc comment is explicit: `sbb r,r` is `r - r - CF = -CF`, the all-ones
mask, i.e. a carry *encoding*. `lift_step` already excludes it from the
recurrence writers via `mask_materialisation`; the versioned body lifter did
not. The `sbb` is followed by `sub rdx,rbx`, which adds the encoded carry back
into the high product word. Thus the "conflict" is an artifact: one Add digit
step plus one carry-materialisation.

(The materialisation is applied only on x86: `self_materialising` has exactly
one call site, line 240, inside `x86_semantics`. `default_semantics` never sets
`self_carry_materialisation`, so ARM cannot enter the new branch — see §8.)

## 4. General extension of the versioned lift

All in `src/tools/arith_derive/lift.rs`. No routine-name branch, no proof text,
no edit to `pass_close.rs`.

1. **Operand-checked materialisation.** New `is_carry_materialisation(step, info)`
   accepts `sbb`/`sbc` only when every source operand equals the destination
   (`SBB r,r`); a real `SBB r,s` (`r != s`) remains an ordinary subtraction. This
   mirrors `mask_materialisation` in the single-step lifter.
2. **Materialised steps are not form conflicts.** The `adds && subs` pre-scan
   skips a true materialisation. It is still recorded as a typed `FlagWrite`
   effect, so the mask register gets a fresh SSA version.
3. **Mask→carry channel.** The reaching mask SSA version (`rbx@1`) is recorded
   against the carry label it encodes (`c1`, the carry reaching the
   materialisation). A later arithmetic step that reads that version folds `-c`
   into its own equation instead of leaving an unconstrained word:
   * `sub d, mask` (`d - (-c)`) becomes the **Add** recurrence `d + c = result + B*q`;
   * `add d, mask` (`d + (-c)`) becomes the **Sub** recurrence `d - c = result - B*q`.
   The rewrite is deliberately refused (`UnsupportedShape`) unless the step's own
   machine CF is dead (`!reads_carry && !carry_live[instruction]`), because the
   CF after `SUB d, mask` is the *complement* of the rewritten add's carry; a
   live CF would need the inverted encoding rather than a guess. It is also
   refused if both operands are materialised words.

The rewrite is algebraic, not a template: for `sub d,mask`,
`d + B*β = result + (B-1)c` is exactly `d + c = result + B*(c-β)`, and
`q = c-β ∈ {0,1}` is the new output carry. The mask word never appears again.

## 5. The principal phase now composes (Rust-level fact)

The emitter calls `arith_derive::compose_body(Arch::X86, principal_slice)`. It
now returns `BodyComposition::Composed`, printed verbatim in the refusal:

```
the principal body composes to
`2 EXP 64*rax@2 + 2 EXP 64^2*rdx@2 + 2 EXP 64^3*c2 + 2 EXP 64^2*c3
 = 2 EXP 64*rax@0*r9@0 + 2 EXP 64*r11@0
   + 2 EXP 64*qword ptr [rsi+r10*8] + 2 EXP 64*c0`
```

This is `B` times the per-iteration relation
`rax@2 + B*rdx@2 + B^2*c2 + B*c3 = rax@0*r9@0 + r11@0 + [z+i] + c0`
(the `B` factor is the lcm scaling from eliminating `c1` between the `adc`'s
`B*c1` and the rewritten `-c1`); it is an exact integer identity, and the
composition certificate replays from its own equations
(`composed.certificate.check()` in the regression test). `rax@0*r9@0` is the
typed 64×64→128 product channel from T11.21.6; the mask word (`rbx@1`) is gone;
`c2` is the carry out of the `rdx+c1` fold and `c3` the low-add carry.

**This is a Rust-level composed certificate, not a kernel theorem.** No
`hyps=0` line and no `mask`-tactic line exists for this run because no kernel
call was made (see §6). The mask semantics is the existing
`MaskThenNegate { width: 64 }` recorded by `derive::carry_encoding` for a
self-materialising writer (`src/tools/derive.rs:1728-1731`); the new channel
uses the carry *label* (`Quantity::CarryLabel`) so the typed linear system,
not a string, carries the fact.

## 6. Emitter after the change — no close reached

Same command, rebuilt binary. stdout is unchanged (same route census). stderr:

```
REFUSED at close: "BIGNUM_CMADD_CORRECT" parses as variable-length madd (phases=2 direction=down counter=RCX head=0x2d test=0x4e ret=0x7f); the typed product channel is established (T11.21.6), but the composed mechanism still cannot express the whole routine: the principal body composes to `2 EXP 64*rax@2 + 2 EXP 64^2*rdx@2 + 2 EXP 64^3*c2 + 2 EXP 64^2*c3 = 2 EXP 64*rax@0*r9@0 + 2 EXP 64*r11@0 + 2 EXP 64*qword ptr [rsi+r10*8] + 2 EXP 64*c0`; no inner phase is decoded. The missing composed facts are the inner-loop recurrence summed over its own bound (T11.21.7) and the register-carried accumulator words as channels across the two loops; the 64x64->128 product is no longer the blocker. Target rows stay superseded (T11.7.1, T11.20.6).
cap.sh: group=2190274 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

Exit code `1`; `.bench/xcii450/cmadd.answer` is still **not** created. Because
the emitter refuses inside `build_short`, `answer_tactic` is never set, so
`append_to_assembled_answer` / the **unmodified `PASS_CLOSE_TACTIC`** is never
invoked. There is no sealed candidate to run and no closing verdict to report:
the closing was not reached, not applied, and not defeated.

## 7. Named residual and exact failing step

Two facts remain, both precisely located:

1. **Second-phase lift refuses at a memory destination.** The second loop body
   (route `0x6b..0x75`, slice `adc qword ptr [z+i],r11; inc r10; dec rdi`) is the
   carry-propagation tail. `lift_body_events` hits
   `if !derive::is_general_register(&dest_operand) { return Err(UnsupportedShape) }`
   because the destination is `qword ptr [rsi+r10*8]`: the versioned lift has
   SSA symbols only for general registers, not for a stored limb. So the tail
   recurrence `z' + B*c_out = z + c_in` cannot be lifted, hence cannot be summed
   over its own bound. Regression:
   `tests/tools_arith_derive.rs::a_memory_destination_carry_propagation_is_the_named_two_phase_gap`.
2. **The two phases are sequential, not nested.** `analyze_loop` reports
   `nested=[]` (both `ROUTE_REASON` lines show it), which is correct: the loops
   are disjoint CFG regions, not an outer/inner pair. The `madd` candidate path
   in `src/tools/emit.rs` iterates `plan.nested` to build the inner sum and the
   outer composition, so with `nested=[]` it never builds an answer. A general
   *sequential* two-phase composition (principal transition + tail recurrence
   summed over `p-n`, channeling the principal's terminal `R11`/carry into the
   tail) is the missing mechanism; it is not a shape the current
   `compose_outer`/`KernelPlan` path expresses.

The 64×64→128 product is explicitly not the blocker (the product channel
composed), and the original "conflicting forms" blocker is removed.

## 8. Controls

**ARM byte-identity** (the lift is shared, so this is the decisive
non-regression control). `bignum_add.o` with the `arm.bignum_add` query, emitted
at HEAD (stash of the two changed files, rebuild) and at the changed tree:

```
8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14  .bench/xcii450/arm.before.answer
8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14  .bench/xcii450/arm.after.answer
29473 .bench/xcii450/arm.before.answer
29473 .bench/xcii450/arm.after.answer
```

`cmp` reported `ARM_BYTE_IDENTICAL`. (Structurally, the new branch requires
`self_carry_materialisation`, set only on x86 `sbb`; grep shows the sole
`self_materialising` call at `src/tools/derive.rs:240`.)

**Library tests** (`cargo test --offline --lib`, capped at 8G):

```
test result: ok. 867 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

**arith_derive integration tests** (`cargo test --offline --test tools_arith_derive`):

```
test result: ok. 154 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

including the two new tests:

* `the_x86_carry_materialisation_does_not_conflict_and_the_body_composes` —
  `lift_body` accepts the principal body, `compose_body` composes, `rbx@1` is
  absent, `rax@0*r9@0` survives, certificate replays;
* `a_memory_destination_carry_propagation_is_the_named_two_phase_gap` — the tail
  slice refuses with `LiftRefused { reason: UnsupportedShape }`.

**Downstream body tests** (`--test xcii210_body --test xcii213_body_conjuncts
--test xcii222_accumulator_algebra`): all passed (3 + 4 + 4).

**Kernel-library check:** not run. No candidate was emitted and no kernel
obligation was produced; running HOL would consume budget without a proof goal.
HOL budget used: **0 of 4**.

## 9. Files changed

```
 M src/tools/arith_derive/lift.rs
 M tests/tools_arith_derive.rs

 src/tools/arith_derive/lift.rs | 123 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++----
 tests/tools_arith_derive.rs    |  70 +++++++++++++++++++++++++++++++++++
 2 files changed, 186 insertions(+), 7 deletions(-)
```

Not touched: `pass_close.rs`, the kernel, `TODO.md`, `CLAIMS.md`, any target
`proofs/<base>.ml`, `.bench/ml_files/**`, and the blind holdout
`math/big` `mulAddVWW`. Nothing committed or pushed.

## 10. Reproduction of this result

```
tools/cap.sh --timeout 1200 8G -- cargo build --offline --bin emit_x86
tools/cap.sh 8G -- ./target/debug/emit_x86 \
  --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
  --query .bench/xcii449/cmadd.query \
  --theorem BIGNUM_CMADD_CORRECT --op cmadd --mode answer \
  --out .bench/xcii450/cmadd.answer
# exit 1, stderr as in §6, no answer file
tools/cap.sh --timeout 2400 8G -- cargo test --offline --test tools_arith_derive
```
